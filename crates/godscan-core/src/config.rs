use std::{fs, path::{Path, PathBuf}, sync::{Arc, atomic::{AtomicBool, Ordering}}};

use anyhow::{Context, Result};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ArchitectureRule {
    pub name: String,
    #[serde(default)]
    pub patterns: Vec<String>,
    #[serde(default)]
    pub may_import: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct GodscanConfig {
    #[serde(default = "default_extensions")]
    pub extensions: Vec<String>,
    #[serde(default = "default_excluded")]
    pub excluded_dirs: Vec<String>,
    #[serde(default)]
    pub architecture: Vec<ArchitectureRule>,
    #[serde(default = "default_large_effect_lines")]
    pub large_effect_lines: u32,
    #[serde(default = "default_max_cochange_commit_files")]
    pub max_cochange_commit_files: usize,
}

fn default_extensions() -> Vec<String> {
    vec!["ts".into(), "tsx".into(), "js".into(), "jsx".into(), "mts".into(), "cts".into()]
}

fn default_excluded() -> Vec<String> {
    [
        "node_modules", "dist", "build", ".git", ".next", "coverage", "out", ".turbo",
        ".cache", ".godscan", "storybook-static",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect()
}

const fn default_large_effect_lines() -> u32 { 40 }
const fn default_max_cochange_commit_files() -> usize { 80 }

impl Default for GodscanConfig {
    fn default() -> Self {
        Self {
            extensions: default_extensions(),
            excluded_dirs: default_excluded(),
            architecture: Vec::new(),
            large_effect_lines: default_large_effect_lines(),
            max_cochange_commit_files: default_max_cochange_commit_files(),
        }
    }
}

impl GodscanConfig {
    pub fn load(root: &Path, explicit: Option<&Path>) -> Result<Self> {
        let path = explicit.map(Path::to_path_buf).unwrap_or_else(|| root.join("godscan.toml"));
        if !path.exists() {
            return Ok(Self::default());
        }
        let text = fs::read_to_string(&path)
            .with_context(|| format!("failed to read config {}", path.display()))?;
        let mut config: Self = toml::from_str(&text)
            .with_context(|| format!("failed to parse config {}", path.display()))?;
        if config.extensions.is_empty() {
            config.extensions = default_extensions();
        }
        if config.excluded_dirs.is_empty() {
            config.excluded_dirs = default_excluded();
        }
        Ok(config)
    }
}

#[derive(Debug, Clone, Default)]
pub struct CancellationToken {
    cancelled: Arc<AtomicBool>,
}

impl CancellationToken {
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Release);
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Acquire)
    }
}

#[derive(Debug, Clone)]
pub struct ScanOptions {
    pub root: PathBuf,
    pub source: PathBuf,
    pub threshold: u32,
    pub git_days: u32,
    pub use_git: bool,
    pub jobs: Option<usize>,
    pub use_cache: bool,
    pub cache_dir: PathBuf,
    pub max_file_bytes: u64,
    pub config_path: Option<PathBuf>,
    pub cancellation: CancellationToken,
}

impl ScanOptions {
    pub fn normalized(mut self) -> Result<Self> {
        self.root = self.root.canonicalize().with_context(|| {
            format!("repository root does not exist: {}", self.root.display())
        })?;
        if self.source.is_relative() {
            self.source = self.root.join(&self.source);
        }
        self.source = self.source.canonicalize().with_context(|| {
            format!("source directory does not exist: {}", self.source.display())
        })?;
        if self.cache_dir.is_relative() {
            self.cache_dir = self.root.join(&self.cache_dir);
        }
        if self.config_path.as_ref().is_some_and(|path| path.is_relative()) {
            self.config_path = self.config_path.take().map(|path| self.root.join(path));
        }
        self.threshold = self.threshold.max(100);
        self.git_days = self.git_days.max(1);
        self.max_file_bytes = self.max_file_bytes.max(256 * 1024);
        Ok(self)
    }
}
