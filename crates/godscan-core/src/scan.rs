use std::{collections::BTreeMap, fs, panic::{AssertUnwindSafe, catch_unwind}, path::Path, sync::{Arc, atomic::{AtomicU32, Ordering}}, time::{Instant, UNIX_EPOCH}};

use anyhow::{Context, Result};
use chrono::Utc;
use rayon::prelude::*;

use crate::{
    config::{GodscanConfig, ScanOptions},
    git::enrich_git,
    graph::enrich_graph,
    model::{FileMetrics, ProjectSummary, RiskLevel, ScanEvent, ScanReport},
    parser::analyze_source,
    resolver::{SourceFile, discover_files, resolve_all},
    score::score_files,
};

pub type EventSink = Arc<dyn Fn(ScanEvent) + Send + Sync + 'static>;

pub fn silent_sink() -> EventSink { Arc::new(|_| {}) }

pub fn scan_project(options: ScanOptions, sink: EventSink) -> Result<ScanReport> {
    let started = Instant::now();
    let options = options.normalized()?;
    let config = GodscanConfig::load(&options.root, options.config_path.as_deref())?;
    ensure_not_cancelled(&options)?;
    sink(ScanEvent::Started { protocol_version: "2.0.0".into(), tool_version: env!("CARGO_PKG_VERSION").into(), root: options.root.display().to_string(), source_dir: options.source.display().to_string() });
    sink(ScanEvent::Phase { name: "discover".into(), detail: Some("walking source tree with gitignore awareness".into()) });
    let sources = discover_files(&options.root, &options.source, &config)?;
    sink(ScanEvent::Discovered { files: sources.len() as u32 });

    let pool = rayon::ThreadPoolBuilder::new().num_threads(options.jobs.unwrap_or_else(default_jobs)).thread_name(|index| format!("godscan-{index}")).build().context("failed to create analysis thread pool")?;
    let done = AtomicU32::new(0);
    let cache_hits = AtomicU32::new(0);
    let total = sources.len() as u32;
    let cache_dir = options.cache_dir.join("v2");
    if options.use_cache { fs::create_dir_all(&cache_dir).with_context(|| format!("failed to create cache {}", cache_dir.display()))?; }
    sink(ScanEvent::Phase { name: "parse".into(), detail: Some(format!("Oxc AST analysis on {} workers", pool.current_num_threads())) });

    let results: Vec<(String, Result<FileMetrics>)> = pool.install(|| {
        sources.par_iter().map(|source| {
            if options.cancellation.is_cancelled() {
                return (source.relative.clone(), Err(anyhow::anyhow!("scan cancelled")));
            }
            let cache_key = cache_key(source);
            let cache_path = cache_dir.join(format!("{cache_key}.json"));
            let mut hit = false;
            let cached = if options.use_cache && cache_path.exists() {
                fs::read(&cache_path)
                    .ok()
                    .and_then(|bytes| serde_json::from_slice::<FileMetrics>(&bytes).ok())
            } else {
                None
            };
            let result = if let Some(metrics) = cached {
                hit = true;
                Ok(metrics)
            } else {
                analyze_guarded(source, options.max_file_bytes, config.large_effect_lines)
            };
            if let Ok(metrics) = &result {
                if hit { cache_hits.fetch_add(1, Ordering::Relaxed); }
                else if options.use_cache {
                    if let Ok(bytes) = serde_json::to_vec(metrics) { let _ = atomic_write(&cache_path, &bytes); }
                }
                sink(ScanEvent::FileAnalyzed { file: metrics.clone(), provisional: true });
            }
            let current = done.fetch_add(1, Ordering::Relaxed) + 1;
            sink(ScanEvent::Progress { phase: "parse".into(), done: current, total, path: Some(source.relative.clone()), cache_hit: hit });
            (source.relative.clone(), result)
        }).collect()
    });

    ensure_not_cancelled(&options)?;
    let mut files = Vec::with_capacity(results.len());
    let mut notes = Vec::new();
    for (path, result) in results {
        match result {
            Ok(metrics) => files.push(metrics),
            Err(error) => {
                let message = format!("{error:#}");
                sink(ScanEvent::Warning { code: "FILE_ANALYSIS_FAILED".into(), message: message.clone(), path: Some(path.clone()) });
                notes.push(format!("analysis skipped for {path}: {message}"));
            }
        }
    }

    ensure_not_cancelled(&options)?;
    sink(ScanEvent::Phase { name: "resolve".into(), detail: Some("resolving internal imports and aliases".into()) });
    resolve_all(&options.root, &options.source, &mut files)?;
    sink(ScanEvent::Phase { name: "graph".into(), detail: Some("computing fan-in, fan-out, PageRank and dependency cycles".into()) });
    let cycles = enrich_graph(&mut files, &config);
    if options.use_git {
        ensure_not_cancelled(&options)?;
        sink(ScanEvent::Phase { name: "git".into(), detail: Some(format!("reading {} days of churn and co-change history", options.git_days)) });
        notes.extend(enrich_git(&options.root, &mut files, options.git_days, config.max_cochange_commit_files));
    }
    sink(ScanEvent::Phase { name: "score".into(), detail: Some("normalizing structural and maintenance risk".into()) });
    score_files(&mut files, options.threshold);

    let source_dir = options.source.strip_prefix(&options.root).unwrap_or(&options.source).to_string_lossy().replace('\\', "/");
    let summary = summarize(&files, &cycles, options.threshold, cache_hits.load(Ordering::Relaxed), started.elapsed().as_millis() as u64);
    let mut module_loc = BTreeMap::<String, u64>::new();
    for file in &files { *module_loc.entry(file.module.clone()).or_insert(0) += file.loc as u64; }
    let report = ScanReport {
        schema_version: "2.0.0".into(), tool_version: env!("CARGO_PKG_VERSION").into(), root: options.root.display().to_string(), source_dir,
        generated_at: Utc::now(), threshold: options.threshold, git_days: options.git_days, summary, files, cycles, module_loc, notes,
    };
    sink(ScanEvent::Completed { report: report.clone() });
    Ok(report)
}


fn ensure_not_cancelled(options: &ScanOptions) -> Result<()> {
    if options.cancellation.is_cancelled() {
        anyhow::bail!("scan cancelled");
    }
    Ok(())
}

fn analyze_guarded(
    source: &SourceFile,
    max_file_bytes: u64,
    large_effect_lines: u32,
) -> Result<FileMetrics> {
    match catch_unwind(AssertUnwindSafe(|| {
        analyze_source(
            &source.absolute,
            source.relative.clone(),
            source.module.clone(),
            max_file_bytes,
            large_effect_lines,
        )
    })) {
        Ok(result) => result,
        Err(_) => anyhow::bail!("Oxc analysis panicked; file isolated without terminating the scan"),
    }
}

fn cache_key(source: &SourceFile) -> String {
    let metadata = fs::metadata(&source.absolute).ok();
    let size = metadata.as_ref().map_or(0, |item| item.len());
    let modified = metadata.and_then(|item| item.modified().ok()).and_then(|time| time.duration_since(UNIX_EPOCH).ok()).map_or(0, |value| value.as_nanos());
    blake3::hash(format!("{}:{size}:{modified}:{}", source.relative, env!("CARGO_PKG_VERSION")).as_bytes()).to_hex().to_string()
}

fn atomic_write(path: &Path, bytes: &[u8]) -> Result<()> {
    let temporary = path.with_extension("tmp");
    fs::write(&temporary, bytes)?;
    if path.exists() {
        fs::remove_file(path)?;
    }
    fs::rename(temporary, path)?;
    Ok(())
}

fn default_jobs() -> usize { std::thread::available_parallelism().map_or(1, usize::from).max(1) }

fn summarize(files: &[FileMetrics], cycles: &[Vec<String>], threshold: u32, cache_hits: u32, elapsed_ms: u64) -> ProjectSummary {
    let total_loc: u64 = files.iter().map(|f| f.loc as u64).sum();
    let total_sloc: u64 = files.iter().map(|f| f.sloc as u64).sum();
    let total_edges: u32 = files.iter().map(|f| f.fan_out).sum();
    let cross_module_edges: u32 = files.iter().map(|f| f.cross_module_imports).sum();
    let mut locs: Vec<u32> = files.iter().map(|f| f.loc).collect();
    locs.sort_by(|a, b| b.cmp(a));
    let top10: u64 = locs.into_iter().take(10).map(u64::from).sum();
    ProjectSummary {
        files: files.len() as u32, total_loc, total_sloc, total_edges, cross_module_edges,
        cross_module_ratio: if total_edges == 0 { 0.0 } else { cross_module_edges as f64 / total_edges as f64 },
        parse_error_files: files.iter().filter(|f| f.parser_errors > 0).count() as u32,
        top10_loc_share: if total_loc == 0 { 0.0 } else { top10 as f64 / total_loc as f64 },
        god_components: files.iter().filter(|f| f.loc >= threshold).count() as u32,
        critical: files.iter().filter(|f| f.risk == RiskLevel::Critical).count() as u32,
        high: files.iter().filter(|f| f.risk == RiskLevel::High).count() as u32,
        elevated: files.iter().filter(|f| f.risk == RiskLevel::Elevated).count() as u32,
        low: files.iter().filter(|f| f.risk == RiskLevel::Low).count() as u32,
        cycles: cycles.len() as u32,
        layer_violations: files.iter().map(|f| f.layer_violations).sum(),
        cache_hits, elapsed_ms,
    }
}

pub fn save_report(path: &Path, report: &ScanReport) -> Result<()> {
    let bytes = serde_json::to_vec_pretty(report)?;
    if let Some(parent) = path.parent() { if !parent.as_os_str().is_empty() { fs::create_dir_all(parent)?; } }
    atomic_write(path, &bytes).with_context(|| format!("failed to save report {}", path.display()))
}

pub fn load_report(path: &Path) -> Result<ScanReport> {
    let bytes = fs::read(path).with_context(|| format!("failed to read report {}", path.display()))?;
    serde_json::from_slice(&bytes).with_context(|| format!("invalid report {}", path.display()))
}
