use anyhow::{Result, bail};

use crate::model::{ExplainResult, FileMetrics, ScanReport};

pub fn explain(report: &ScanReport, path: &str) -> Result<ExplainResult> {
    let normalized = path.replace('\\', "/");
    let candidates: Vec<&FileMetrics> = report.files.iter().filter(|file| file.path == normalized || file.path.ends_with(&normalized) || file.path.contains(&normalized)).collect();
    if candidates.is_empty() { bail!("no analyzed file matches '{path}'"); }
    if candidates.len() > 1 { bail!("ambiguous path '{path}'; matches: {}", candidates.iter().take(8).map(|file| file.path.as_str()).collect::<Vec<_>>().join(", ")); }
    let file = (*candidates[0]).clone();
    let headline = format!("{} is {} at {:.1}/100; hotspot {:.1}/100", file.path, file.risk, file.god_score, file.hotspot_score);
    let suggested_slices = slices(&file);
    let agent_context = vec![
        format!("Prioritize boundaries around the highest score dimensions: size {:.0}, structure {:.0}, state {:.0}, coupling {:.0}, maintenance {:.0}, responsibility {:.0}.", file.scores.size * 100.0, file.scores.structure * 100.0, file.scores.react_state * 100.0, file.scores.coupling * 100.0, file.scores.maintenance * 100.0, file.scores.responsibility * 100.0),
        format!("Preserve behavior while reducing fan-out {} and effect surface {}.", file.fan_out, file.effect_surface),
        if file.cycle_size > 0 { format!("Break dependency cycle {} before broad extraction.", file.cycle_id.unwrap_or_default()) } else { "No dependency cycle constrains the first extraction step.".into() },
        if file.test_proximity { "Nearby tests detected; use them as refactor guards.".into() } else { "Create characterization tests before moving side effects.".into() },
    ];
    Ok(ExplainResult { path: file.path.clone(), risk: file.risk, god_score: file.god_score, hotspot_score: file.hotspot_score, headline, reasons: file.reasons.clone(), metrics: file, suggested_slices, agent_context })
}

fn slices(file: &FileMetrics) -> Vec<String> {
    let mut out = Vec::new();
    if file.effect_hooks > 0 || file.effect_surface > 4 { out.push("Extract side-effect orchestration into focused hooks/services with explicit inputs and cleanup.".into()); }
    if file.responsibilities.canvas > 0 { out.push("Separate canvas rendering/gesture adapters from domain state and page composition.".into()); }
    if file.responsibilities.network > 0 || file.responsibilities.storage > 0 { out.push("Move network and persistence operations behind typed repository interfaces.".into()); }
    if file.max_function_lines > 100 { out.push("Split the longest functions by phase: derive state, execute commands, then render.".into()); }
    if file.props_fields > 20 { out.push("Replace broad prop surfaces with cohesive view models or context boundaries.".into()); }
    if file.fan_out > 15 { out.push("Introduce a local facade so the component imports one domain boundary instead of many implementation modules.".into()); }
    if file.cycle_size > 0 { out.push("Move shared contracts downward and inject callbacks upward to remove the cycle.".into()); }
    if out.is_empty() { out.push("No mandatory split detected; monitor change coupling and keep responsibilities stable.".into()); }
    out.truncate(6);
    out
}
