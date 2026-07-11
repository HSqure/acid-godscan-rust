mod output;
mod tui;

use std::{path::PathBuf, process::ExitCode, sync::{Arc, Mutex}};

use anyhow::{Context, Result};
use clap::{Args, Parser, Subcommand, ValueEnum};
use godscan_core::{
    AgentContract, CancellationToken, ExplainResult, QueryOptions, QuerySort, RiskLevel, ScanEvent, ScanOptions,
    agent_contract, explain, load_report, query, save_report, scan_project, silent_sink,
};
use schemars::schema_for;

use crate::output::{OutputFormat, print_explain, print_query, print_report};

#[derive(Parser, Debug)]
#[command(name = "godscan", version, about = "Acid-neon architecture diagnostics for TypeScript/React repositories")]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand, Debug)]
enum Command {
    /// Launch the interactive acid-neon terminal UI.
    Tui(ScanArgs),
    /// Scan a repository and emit deterministic machine-readable output.
    Scan {
        #[command(flatten)] scan: ScanArgs,
        #[arg(long, value_enum, default_value = "summary")] output: OutputFormat,
        #[arg(long)] report: Option<PathBuf>,
    },
    /// Apply a CI/agent quality gate to a fresh scan.
    Check {
        #[command(flatten)] scan: ScanArgs,
        #[arg(long, value_enum, default_value = "high")] fail_on: RiskArg,
        #[arg(long)] max_god_components: Option<u32>,
        #[arg(long)] max_cycles: Option<u32>,
        #[arg(long)] report: Option<PathBuf>,
    },
    /// Retrieve a bounded priority set from a saved report.
    Query(QueryArgs),
    /// Explain one file in agent-ready refactor language.
    Explain {
        #[arg(long)] report: PathBuf,
        path: String,
        #[arg(long, value_enum, default_value = "json")] output: OutputFormat,
    },
    /// Print a versioned JSON Schema for reports, events and agent contracts.
    Schema { #[arg(value_enum)] kind: SchemaKind },
    /// Print or export the bundled Agent Skill contract.
    Agent {
        #[arg(long)] contract: bool,
        #[arg(long, alias = "install", value_name = "DIR_OR_FILE")] export: Option<PathBuf>,
    },
}

#[derive(Args, Debug, Clone)]
struct ScanArgs {
    #[arg(long, default_value = ".")] root: PathBuf,
    #[arg(long, default_value = "src")] src: PathBuf,
    #[arg(long, default_value_t = 1000)] threshold: u32,
    #[arg(long, default_value_t = 180)] git_days: u32,
    #[arg(long)] no_git: bool,
    #[arg(long)] jobs: Option<usize>,
    #[arg(long)] no_cache: bool,
    #[arg(long, default_value = ".godscan/cache")] cache_dir: PathBuf,
    #[arg(long, default_value_t = 8 * 1024 * 1024)] max_file_bytes: u64,
    #[arg(long)] config: Option<PathBuf>,
}

impl ScanArgs {
    fn options(&self) -> ScanOptions {
        ScanOptions {
            root: self.root.clone(), source: self.src.clone(), threshold: self.threshold,
            git_days: self.git_days, use_git: !self.no_git, jobs: self.jobs,
            use_cache: !self.no_cache, cache_dir: self.cache_dir.clone(),
            max_file_bytes: self.max_file_bytes, config_path: self.config.clone(),
            cancellation: CancellationToken::default(),
        }
    }
}

#[derive(Args, Debug)]
struct QueryArgs {
    #[arg(long)] report: PathBuf,
    #[arg(long)] min_score: Option<f64>,
    #[arg(long)] min_loc: Option<u32>,
    #[arg(long, value_enum)] min_risk: Option<RiskArg>,
    #[arg(long)] module: Option<String>,
    #[arg(long)] path: Option<String>,
    #[arg(long)] in_cycle: bool,
    #[arg(long)] layer_violation: bool,
    #[arg(long, value_enum, default_value = "score")] sort: SortArg,
    #[arg(long, default_value_t = 20)] limit: usize,
    #[arg(long, value_enum, default_value = "json")] output: OutputFormat,
}

#[derive(ValueEnum, Debug, Clone, Copy)]
enum RiskArg { Low, Elevated, High, Critical }
impl From<RiskArg> for RiskLevel {
    fn from(value: RiskArg) -> Self { match value { RiskArg::Low => Self::Low, RiskArg::Elevated => Self::Elevated, RiskArg::High => Self::High, RiskArg::Critical => Self::Critical } }
}

#[derive(ValueEnum, Debug, Clone, Copy)]
enum SortArg { Score, Hotspot, Loc, FanIn, FanOut, Churn }
impl From<SortArg> for QuerySort {
    fn from(value: SortArg) -> Self { match value { SortArg::Score => Self::Score, SortArg::Hotspot => Self::Hotspot, SortArg::Loc => Self::Loc, SortArg::FanIn => Self::FanIn, SortArg::FanOut => Self::FanOut, SortArg::Churn => Self::Churn } }
}

#[derive(ValueEnum, Debug, Clone, Copy)]
enum SchemaKind { Report, Event, Query, Explain, Contract }

fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(cli) {
        Ok(code) => ExitCode::from(code as u8),
        Err(error) => { eprintln!("godscan: {error:#}"); ExitCode::from(3) }
    }
}

fn run(cli: Cli) -> Result<i32> {
    match cli.command.unwrap_or_else(|| Command::Tui(ScanArgs {
        root: PathBuf::from("."), src: PathBuf::from("src"), threshold: 1000,
        git_days: 180, no_git: false, jobs: None, no_cache: false,
        cache_dir: PathBuf::from(".godscan/cache"), max_file_bytes: 8 * 1024 * 1024, config: None,
    })) {
        Command::Tui(scan) => { tui::run(scan.options())?; Ok(0) }
        Command::Scan { scan, output, report } => run_scan(scan, output, report),
        Command::Check { scan, fail_on, max_god_components, max_cycles, report } => run_check(scan, fail_on.into(), max_god_components, max_cycles, report),
        Command::Query(args) => run_query(args),
        Command::Explain { report, path, output } => {
            let report = load_report(&report)?;
            match explain(&report, &path) {
                Ok(result) => {
                    print_explain(&result, output)?;
                    Ok(0)
                }
                Err(error) => {
                    eprintln!("godscan: explain failed: {error}");
                    Ok(5)
                }
            }
        }
        Command::Schema { kind } => { print_schema(kind)?; Ok(0) }
        Command::Agent { contract, export } => { run_agent(contract, export)?; Ok(0) }
    }
}

fn run_scan(scan: ScanArgs, output: OutputFormat, report_path: Option<PathBuf>) -> Result<i32> {
    if output == OutputFormat::Jsonl {
        let writer = Arc::new(Mutex::new(std::io::BufWriter::new(std::io::stdout())));
        let sink = {
            let writer = writer.clone();
            Arc::new(move |event: ScanEvent| {
                if let Ok(mut guard) = writer.lock() { let _ = serde_json::to_writer(&mut *guard, &event); use std::io::Write; let _ = writeln!(&mut *guard); let _ = guard.flush(); }
            })
        };
        let report = match scan_project(scan.options(), sink) {
            Ok(report) => report,
            Err(error) => {
                if let Ok(mut guard) = writer.lock() {
                    use std::io::Write;
                    let event = ScanEvent::Failed {
                        code: "SCAN_FAILED".into(),
                        message: format!("{error:#}"),
                    };
                    let _ = serde_json::to_writer(&mut *guard, &event);
                    let _ = writeln!(&mut *guard);
                    let _ = guard.flush();
                }
                return Err(error);
            }
        };
        if let Some(path) = report_path { save_report(&path, &report)?; }
        return Ok(0);
    }
    let report = scan_project(scan.options(), silent_sink())?;
    if let Some(path) = report_path { save_report(&path, &report)?; }
    print_report(&report, output)?;
    Ok(0)
}

fn run_check(scan: ScanArgs, fail_on: RiskLevel, max_god_components: Option<u32>, max_cycles: Option<u32>, report_path: Option<PathBuf>) -> Result<i32> {
    let report = scan_project(scan.options(), silent_sink())?;
    if let Some(path) = report_path { save_report(&path, &report)?; }
    print_report(&report, OutputFormat::Summary)?;
    let risk_failed = report.files.iter().any(|file| file.risk.rank() >= fail_on.rank());
    let count_failed = max_god_components.is_some_and(|limit| report.summary.god_components > limit);
    let cycles_failed = max_cycles.is_some_and(|limit| report.summary.cycles > limit);
    Ok(if risk_failed || count_failed || cycles_failed { 4 } else { 0 })
}

fn run_query(args: QueryArgs) -> Result<i32> {
    let report = load_report(&args.report)?;
    let options = QueryOptions {
        min_score: args.min_score, min_loc: args.min_loc, min_risk: args.min_risk.map(Into::into),
        module: args.module, path_contains: args.path, in_cycle: args.in_cycle,
        has_layer_violation: args.layer_violation, sort: args.sort.into(), limit: args.limit,
    };
    let result = query(&report, &options);
    print_query(&result, args.output)?;
    Ok(0)
}

fn print_schema(kind: SchemaKind) -> Result<()> {
    let schema = match kind {
        SchemaKind::Report => serde_json::to_value(schema_for!(godscan_core::ScanReport))?,
        SchemaKind::Event => serde_json::to_value(schema_for!(godscan_core::ScanEvent))?,
        SchemaKind::Query => serde_json::to_value(schema_for!(godscan_core::QueryResult))?,
        SchemaKind::Explain => serde_json::to_value(schema_for!(ExplainResult))?,
        SchemaKind::Contract => serde_json::to_value(schema_for!(AgentContract))?,
    };
    println!("{}", serde_json::to_string_pretty(&schema)?);
    Ok(())
}

fn run_agent(show_contract: bool, export: Option<PathBuf>) -> Result<()> {
    if let Some(path) = export.as_ref() {
        let destination = if path.extension().is_some() {
            path.clone()
        } else {
            path.join("SKILL.md")
        };
        if let Some(parent) = destination.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&destination, godscan_core::AGENT_SKILL)
            .with_context(|| format!("failed to export {}", destination.display()))?;
        eprintln!("exported Agent Skill: {}", destination.display());
    }
    if show_contract {
        println!("{}", serde_json::to_string_pretty(&agent_contract())?);
    } else if export.is_none() {
        print!("{}", godscan_core::AGENT_SKILL);
    }
    Ok(())
}
