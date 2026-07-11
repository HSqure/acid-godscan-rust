use std::collections::BTreeMap;

use crate::model::AgentContract;

pub const AGENT_SKILL: &str = include_str!("../../../AGENT_SKILL.md");

pub fn contract() -> AgentContract {
    AgentContract {
        name: "acid-godscan".into(),
        version: env!("CARGO_PKG_VERSION").into(),
        purpose: "Deterministic structural diagnostics for TypeScript/TSX repositories, optimized for human TUI use and agent tool invocation.".into(),
        human_surface: "godscan tui --root <repo> --src src".into(),
        agent_surfaces: vec![
            "godscan scan --output json --report <path>".into(),
            "godscan scan --output jsonl (streamed versioned events)".into(),
            "godscan query --report <path> --min-risk high --limit 20 --output json".into(),
            "godscan explain --report <path> <file>".into(),
            "godscan schema report|event|query|explain|contract".into(),
            "godscan check --fail-on high".into(),
        ],
        deterministic_outputs: vec!["json".into(), "jsonl".into(), "summary".into(), "markdown".into()],
        exit_codes: BTreeMap::from([
            ("0".into(), "success; check threshold not exceeded".into()),
            ("2".into(), "invalid command or CLI argument".into()),
            ("3".into(), "scan failed".into()),
            ("4".into(), "quality gate exceeded".into()),
            ("5".into(), "requested report entity not found or ambiguous".into()),
        ]),
        recommended_workflow: vec![
            "Run scan once and save the report.".into(),
            "Use query to retrieve a bounded priority set rather than injecting the full report into context.".into(),
            "Call explain for one candidate before editing.".into(),
            "After changes, run check or scan again and compare stable metrics.".into(),
        ],
        context_budget_guidance: vec![
            "Use summary for orientation (<2 KB typical).".into(),
            "Use query --limit 10 for planning.".into(),
            "Use explain for a single-file refactor handoff.".into(),
            "Avoid passing the complete files array unless performing portfolio-wide analysis.".into(),
        ],
    }
}
