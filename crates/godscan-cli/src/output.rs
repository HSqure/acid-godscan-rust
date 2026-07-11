use anyhow::{Result, bail};
use clap::ValueEnum;
use godscan_core::{ExplainResult, QueryResult, ScanReport};
use serde::Serialize;

#[derive(ValueEnum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputFormat { Summary, Json, Jsonl, Markdown }

pub fn print_report(report: &ScanReport, format: OutputFormat) -> Result<()> {
    match format {
        OutputFormat::Json => print_json(report),
        OutputFormat::Summary => { print_report_summary(report); Ok(()) }
        OutputFormat::Markdown => { print_report_markdown(report); Ok(()) }
        OutputFormat::Jsonl => bail!("jsonl is only valid for live scan output"),
    }
}

pub fn print_query(result: &QueryResult, format: OutputFormat) -> Result<()> {
    match format {
        OutputFormat::Json => print_json(result),
        OutputFormat::Summary => {
            println!("matched={} returned={}", result.matched, result.returned);
            for file in &result.files { println!("{:<9} {:>5.1} {:>6} LOC  in={:<3} out={:<3}  {}", file.risk, file.god_score, file.loc, file.fan_in, file.fan_out, file.path); }
            Ok(())
        }
        OutputFormat::Markdown => {
            println!("| Risk | Score | LOC | Fan-in | Fan-out | File |");
            println!("|---|---:|---:|---:|---:|---|");
            for file in &result.files { println!("| {} | {:.1} | {} | {} | {} | `{}` |", file.risk, file.god_score, file.loc, file.fan_in, file.fan_out, file.path); }
            Ok(())
        }
        OutputFormat::Jsonl => { for file in &result.files { println!("{}", serde_json::to_string(file)?); } Ok(()) }
    }
}

pub fn print_explain(result: &ExplainResult, format: OutputFormat) -> Result<()> {
    match format {
        OutputFormat::Json => print_json(result),
        OutputFormat::Jsonl => { println!("{}", serde_json::to_string(result)?); Ok(()) }
        OutputFormat::Summary => {
            println!("{}", result.headline);
            for reason in &result.reasons { println!("- {reason}"); }
            println!("Suggested slices:");
            for slice in &result.suggested_slices { println!("- {slice}"); }
            Ok(())
        }
        OutputFormat::Markdown => {
            println!("# `{}`\n\n{}\n", result.path, result.headline);
            println!("## Evidence"); for reason in &result.reasons { println!("- {reason}"); }
            println!("\n## Suggested slices"); for slice in &result.suggested_slices { println!("- {slice}"); }
            println!("\n## Agent context"); for item in &result.agent_context { println!("- {item}"); }
            Ok(())
        }
    }
}

fn print_json<T: Serialize>(value: &T) -> Result<()> { println!("{}", serde_json::to_string_pretty(value)?); Ok(()) }

fn print_report_summary(report: &ScanReport) {
    let s = &report.summary;
    println!("ACID GODSCAN {} | {} files | {} LOC | {} ms", report.tool_version, s.files, s.total_loc, s.elapsed_ms);
    println!("risk: critical={} high={} elevated={} low={}", s.critical, s.high, s.elevated, s.low);
    println!("architecture: god_components={} cycles={} layer_violations={} cross_module={:.1}% top10_loc={:.1}%", s.god_components, s.cycles, s.layer_violations, s.cross_module_ratio * 100.0, s.top10_loc_share * 100.0);
    println!("top priorities:");
    for file in report.files.iter().take(10) { println!("  {:<9} {:>5.1} {:>6} LOC  {}", file.risk, file.god_score, file.loc, file.path); }
}

fn print_report_markdown(report: &ScanReport) {
    let s = &report.summary;
    println!("# ACID GODSCAN\n\nGenerated: {}\n", report.generated_at);
    println!("- Files: **{}**", s.files); println!("- LOC: **{}**", s.total_loc); println!("- God components: **{}**", s.god_components); println!("- Dependency cycles: **{}**", s.cycles);
    println!("\n| Risk | Score | Hotspot | LOC | Fan-in | Fan-out | File |");
    println!("|---|---:|---:|---:|---:|---:|---|");
    for file in report.files.iter().take(30) { println!("| {} | {:.1} | {:.1} | {} | {} | {} | `{}` |", file.risk, file.god_score, file.hotspot_score, file.loc, file.fan_in, file.fan_out, file.path); }
}
