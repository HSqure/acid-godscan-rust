use crate::model::{FileMetrics, RiskLevel};

pub fn score_files(files: &mut [FileMetrics], threshold: u32) {
    let max_commits = files.iter().map(|f| f.git_commits).max().unwrap_or(0).max(1) as f64;
    let max_churn = files.iter().map(|f| f.git_churn).max().unwrap_or(0).max(1) as f64;
    let max_rank = files.iter().map(|f| f.pagerank).fold(0.0_f64, f64::max).max(0.000_001);
    for file in files.iter_mut() {
        file.scores.size = weighted(&[(file.loc as f64 / threshold as f64, 0.58), (file.max_function_lines as f64 / 150.0, 0.30), (file.functions as f64 / 45.0, 0.12)]);
        file.scores.structure = weighted(&[(file.cognitive_proxy as f64 / 180.0, 0.35), (file.max_jsx_depth as f64 / 12.0, 0.22), (file.props_fields as f64 / 30.0, 0.17), (file.branch_points as f64 / 80.0, 0.16), (file.components as f64 / 8.0, 0.10)]);
        file.scores.react_state = weighted(&[(file.hooks as f64 / 35.0, 0.30), (file.state_hooks as f64 / 15.0, 0.22), (file.effect_hooks as f64 / 12.0, 0.25), (file.large_effects as f64 / 4.0, 0.23)]);
        file.scores.coupling = weighted(&[(file.fan_out as f64 / 28.0, 0.23), (file.fan_in as f64 / 35.0, 0.19), (file.cross_module_imports as f64 / 15.0, 0.18), (file.cycle_size as f64 / 8.0, 0.18), (file.pagerank / max_rank, 0.12), (file.layer_violations as f64 / 5.0, 0.10)]);
        file.scores.maintenance = weighted(&[(file.git_commits as f64 / max_commits, 0.27), (file.git_churn as f64 / max_churn, 0.25), (file.git_authors as f64 / 8.0, 0.12), (file.author_entropy / 3.0, 0.10), (file.cochange_degree as f64 / 15.0, 0.11), (file.todo_markers as f64 / 8.0, 0.05), (file.any_uses as f64 / 20.0, 0.04), ((file.ts_suppressions + file.eslint_disables + file.parser_errors) as f64 / 8.0, 0.06)]);
        file.scores.responsibility = weighted(&[(file.responsibility_count as f64 / 7.0, 0.55), (file.effect_surface as f64 / 25.0, 0.30), ((!file.test_proximity) as u8 as f64, 0.15)]);

        file.god_score = 100.0 * (0.27 * file.scores.size + 0.19 * file.scores.structure + 0.16 * file.scores.react_state + 0.18 * file.scores.coupling + 0.12 * file.scores.maintenance + 0.08 * file.scores.responsibility);
        file.hotspot_score = (file.god_score * (1.0 + file.scores.maintenance)).min(100.0);
        file.risk = match file.god_score { value if value >= 80.0 => RiskLevel::Critical, value if value >= 65.0 => RiskLevel::High, value if value >= 45.0 => RiskLevel::Elevated, _ => RiskLevel::Low };
        file.reasons = reasons(file, threshold);
    }
    files.sort_by(|a, b| b.god_score.total_cmp(&a.god_score).then_with(|| b.loc.cmp(&a.loc)));
}

fn weighted(items: &[(f64, f64)]) -> f64 { items.iter().map(|(value, weight)| value.clamp(0.0, 1.0) * weight).sum::<f64>().clamp(0.0, 1.0) }

fn reasons(file: &FileMetrics, threshold: u32) -> Vec<String> {
    let mut out = Vec::new();
    if file.loc >= threshold { out.push(format!("{} LOC exceeds the {}-line god-component threshold", file.loc, threshold)); }
    if file.max_function_lines >= 120 { out.push(format!("largest function spans {} lines", file.max_function_lines)); }
    if file.cognitive_proxy >= 100 { out.push(format!("cognitive complexity proxy is {}", file.cognitive_proxy)); }
    if file.hooks >= 20 { out.push(format!("{} React hooks concentrate state and orchestration", file.hooks)); }
    if file.effect_hooks >= 8 || file.large_effects > 0 { out.push(format!("{} effects, including {} large effects", file.effect_hooks, file.large_effects)); }
    if file.fan_out >= 20 { out.push(format!("fan-out is {} internal dependencies", file.fan_out)); }
    if file.fan_in >= 25 { out.push(format!("fan-in is {}, making this a high-blast-radius hub", file.fan_in)); }
    if file.cycle_size > 0 { out.push(format!("participates in a dependency cycle of {} files", file.cycle_size)); }
    if file.layer_violations > 0 { out.push(format!("{} configured architecture-layer violations", file.layer_violations)); }
    if file.responsibility_count >= 5 { out.push(format!("mixes {} responsibility classes", file.responsibility_count)); }
    if file.git_commits >= 20 { out.push(format!("changed in {} commits during the analysis window", file.git_commits)); }
    if !file.test_proximity && file.god_score >= 45.0 { out.push("no colocated or nearby test file detected".into()); }
    if out.is_empty() { out.push("no dominant structural risk signal".into()); }
    out.truncate(8);
    out
}
