use crate::model::{QueryItem, QueryResult, RiskLevel, ScanReport};

#[derive(Debug, Clone, Default)]
pub struct QueryOptions {
    pub min_score: Option<f64>,
    pub min_loc: Option<u32>,
    pub min_risk: Option<RiskLevel>,
    pub module: Option<String>,
    pub path_contains: Option<String>,
    pub in_cycle: bool,
    pub has_layer_violation: bool,
    pub sort: QuerySort,
    pub limit: usize,
}

#[derive(Debug, Clone, Copy, Default)]
pub enum QuerySort {
    #[default]
    Score,
    Hotspot,
    Loc,
    FanIn,
    FanOut,
    Churn,
}

pub fn query(report: &ScanReport, options: &QueryOptions) -> QueryResult {
    let path_query = options.path_contains.as_ref().map(|value| value.to_lowercase());
    let mut files = report
        .files
        .iter()
        .filter(|file| {
            options.min_score.is_none_or(|value| file.god_score >= value)
                && options.min_loc.is_none_or(|value| file.loc >= value)
                && options
                    .min_risk
                    .is_none_or(|value| file.risk.rank() >= value.rank())
                && options
                    .module
                    .as_ref()
                    .is_none_or(|value| file.module == *value)
                && path_query
                    .as_ref()
                    .is_none_or(|value| file.path.to_lowercase().contains(value))
                && (!options.in_cycle || file.cycle_size > 0)
                && (!options.has_layer_violation || file.layer_violations > 0)
        })
        .collect::<Vec<_>>();

    match options.sort {
        QuerySort::Score => files.sort_by(|a, b| b.god_score.total_cmp(&a.god_score)),
        QuerySort::Hotspot => {
            files.sort_by(|a, b| b.hotspot_score.total_cmp(&a.hotspot_score));
        }
        QuerySort::Loc => files.sort_by(|a, b| b.loc.cmp(&a.loc)),
        QuerySort::FanIn => files.sort_by(|a, b| b.fan_in.cmp(&a.fan_in)),
        QuerySort::FanOut => files.sort_by(|a, b| b.fan_out.cmp(&a.fan_out)),
        QuerySort::Churn => files.sort_by(|a, b| b.git_churn.cmp(&a.git_churn)),
    }

    let matched = files.len() as u32;
    let files = files
        .into_iter()
        .take(options.limit.max(1))
        .map(QueryItem::from)
        .collect::<Vec<_>>();
    QueryResult {
        matched,
        returned: files.len() as u32,
        files,
    }
}
