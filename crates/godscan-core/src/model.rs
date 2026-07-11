use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RiskLevel {
    Low,
    Elevated,
    High,
    Critical,
}

impl RiskLevel {
    pub fn rank(self) -> u8 {
        match self {
            Self::Low => 0,
            Self::Elevated => 1,
            Self::High => 2,
            Self::Critical => 3,
        }
    }
}

impl std::fmt::Display for RiskLevel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let value = match self {
            Self::Low => "LOW",
            Self::Elevated => "ELEVATED",
            Self::High => "HIGH",
            Self::Critical => "CRITICAL",
        };
        f.write_str(value)
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
pub struct ResponsibilitySignals {
    pub state: u32,
    pub effects: u32,
    pub network: u32,
    pub storage: u32,
    pub routing: u32,
    pub canvas: u32,
    pub workers: u32,
    pub dom: u32,
    pub keyboard: u32,
    pub timers: u32,
}

impl ResponsibilitySignals {
    pub fn active_count(&self) -> u32 {
        [
            self.state,
            self.effects,
            self.network,
            self.storage,
            self.routing,
            self.canvas,
            self.workers,
            self.dom,
            self.keyboard,
            self.timers,
        ]
        .into_iter()
        .filter(|value| *value > 0)
        .count() as u32
    }

    pub fn effect_surface(&self) -> u32 {
        self.effects
            + self.network
            + self.storage
            + self.workers
            + self.dom
            + self.keyboard
            + self.timers
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
pub struct ScoreBreakdown {
    pub size: f64,
    pub structure: f64,
    pub react_state: f64,
    pub coupling: f64,
    pub maintenance: f64,
    pub responsibility: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct CochangePeer {
    pub path: String,
    pub commits_together: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct FileMetrics {
    pub path: String,
    pub module: String,
    pub extension: String,
    pub content_hash: String,

    pub loc: u32,
    pub sloc: u32,
    pub blank_lines: u32,
    pub comment_lines: u32,

    pub import_sources: Vec<String>,
    pub internal_imports: Vec<String>,
    pub external_imports: u32,
    pub fan_in: u32,
    pub fan_out: u32,
    pub cross_module_imports: u32,
    pub exports: u32,

    pub functions: u32,
    pub components: u32,
    pub max_function_lines: u32,
    pub hooks: u32,
    pub state_hooks: u32,
    pub effect_hooks: u32,
    pub large_effects: u32,
    pub context_hooks: u32,
    pub memo_hooks: u32,
    pub jsx_nodes: u32,
    pub max_jsx_depth: u32,
    pub props_fields: u32,
    pub branch_points: u32,
    pub cognitive_proxy: u32,

    pub todo_markers: u32,
    pub any_uses: u32,
    pub ts_suppressions: u32,
    pub eslint_disables: u32,
    pub parser_errors: u32,

    pub responsibilities: ResponsibilitySignals,
    pub responsibility_count: u32,
    pub effect_surface: u32,
    pub test_proximity: bool,

    pub cycle_id: Option<u32>,
    pub cycle_size: u32,
    pub pagerank: f64,
    pub instability: f64,
    pub layer_violations: u32,

    pub git_commits: u32,
    pub git_churn: u32,
    pub git_authors: u32,
    pub author_entropy: f64,
    pub days_since_change: Option<u32>,
    pub cochange_degree: u32,
    pub cochange_peers: Vec<CochangePeer>,

    pub scores: ScoreBreakdown,
    pub god_score: f64,
    pub hotspot_score: f64,
    pub risk: RiskLevel,
    pub reasons: Vec<String>,
}

impl FileMetrics {
    pub fn empty(path: String, module: String, extension: String, content_hash: String) -> Self {
        Self {
            path,
            module,
            extension,
            content_hash,
            loc: 0,
            sloc: 0,
            blank_lines: 0,
            comment_lines: 0,
            import_sources: Vec::new(),
            internal_imports: Vec::new(),
            external_imports: 0,
            fan_in: 0,
            fan_out: 0,
            cross_module_imports: 0,
            exports: 0,
            functions: 0,
            components: 0,
            max_function_lines: 0,
            hooks: 0,
            state_hooks: 0,
            effect_hooks: 0,
            large_effects: 0,
            context_hooks: 0,
            memo_hooks: 0,
            jsx_nodes: 0,
            max_jsx_depth: 0,
            props_fields: 0,
            branch_points: 0,
            cognitive_proxy: 0,
            todo_markers: 0,
            any_uses: 0,
            ts_suppressions: 0,
            eslint_disables: 0,
            parser_errors: 0,
            responsibilities: ResponsibilitySignals::default(),
            responsibility_count: 0,
            effect_surface: 0,
            test_proximity: false,
            cycle_id: None,
            cycle_size: 0,
            pagerank: 0.0,
            instability: 0.0,
            layer_violations: 0,
            git_commits: 0,
            git_churn: 0,
            git_authors: 0,
            author_entropy: 0.0,
            days_since_change: None,
            cochange_degree: 0,
            cochange_peers: Vec::new(),
            scores: ScoreBreakdown::default(),
            god_score: 0.0,
            hotspot_score: 0.0,
            risk: RiskLevel::Low,
            reasons: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ProjectSummary {
    pub files: u32,
    pub total_loc: u64,
    pub total_sloc: u64,
    pub total_edges: u32,
    pub cross_module_edges: u32,
    pub cross_module_ratio: f64,
    pub parse_error_files: u32,
    pub top10_loc_share: f64,
    pub god_components: u32,
    pub critical: u32,
    pub high: u32,
    pub elevated: u32,
    pub low: u32,
    pub cycles: u32,
    pub layer_violations: u32,
    pub cache_hits: u32,
    pub elapsed_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ScanReport {
    pub schema_version: String,
    pub tool_version: String,
    pub root: String,
    pub source_dir: String,
    pub generated_at: DateTime<Utc>,
    pub threshold: u32,
    pub git_days: u32,
    pub summary: ProjectSummary,
    pub files: Vec<FileMetrics>,
    pub cycles: Vec<Vec<String>>,
    pub module_loc: BTreeMap<String, u64>,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum ScanEvent {
    Started {
        protocol_version: String,
        tool_version: String,
        root: String,
        source_dir: String,
    },
    Phase {
        name: String,
        detail: Option<String>,
    },
    Discovered {
        files: u32,
    },
    Progress {
        phase: String,
        done: u32,
        total: u32,
        path: Option<String>,
        cache_hit: bool,
    },
    FileAnalyzed {
        file: FileMetrics,
        provisional: bool,
    },
    Warning {
        code: String,
        message: String,
        path: Option<String>,
    },
    Completed {
        report: ScanReport,
    },
    Failed {
        code: String,
        message: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ExplainResult {
    pub path: String,
    pub risk: RiskLevel,
    pub god_score: f64,
    pub hotspot_score: f64,
    pub headline: String,
    pub reasons: Vec<String>,
    pub metrics: FileMetrics,
    pub suggested_slices: Vec<String>,
    pub agent_context: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct QueryItem {
    pub path: String,
    pub module: String,
    pub risk: RiskLevel,
    pub god_score: f64,
    pub hotspot_score: f64,
    pub loc: u32,
    pub max_function_lines: u32,
    pub hooks: u32,
    pub effect_hooks: u32,
    pub fan_in: u32,
    pub fan_out: u32,
    pub cycle_size: u32,
    pub layer_violations: u32,
    pub responsibility_count: u32,
    pub effect_surface: u32,
    pub git_churn: u32,
    pub test_proximity: bool,
    pub top_reasons: Vec<String>,
}

impl From<&FileMetrics> for QueryItem {
    fn from(file: &FileMetrics) -> Self {
        Self {
            path: file.path.clone(),
            module: file.module.clone(),
            risk: file.risk,
            god_score: file.god_score,
            hotspot_score: file.hotspot_score,
            loc: file.loc,
            max_function_lines: file.max_function_lines,
            hooks: file.hooks,
            effect_hooks: file.effect_hooks,
            fan_in: file.fan_in,
            fan_out: file.fan_out,
            cycle_size: file.cycle_size,
            layer_violations: file.layer_violations,
            responsibility_count: file.responsibility_count,
            effect_surface: file.effect_surface,
            git_churn: file.git_churn,
            test_proximity: file.test_proximity,
            top_reasons: file.reasons.iter().take(4).cloned().collect(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct QueryResult {
    pub matched: u32,
    pub returned: u32,
    pub files: Vec<QueryItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct AgentContract {
    pub name: String,
    pub version: String,
    pub purpose: String,
    pub human_surface: String,
    pub agent_surfaces: Vec<String>,
    pub deterministic_outputs: Vec<String>,
    pub exit_codes: BTreeMap<String, String>,
    pub recommended_workflow: Vec<String>,
    pub context_budget_guidance: Vec<String>,
}
