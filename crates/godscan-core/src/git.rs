use std::{collections::{HashMap, HashSet}, path::Path, process::Command};

use chrono::Utc;

use crate::model::{CochangePeer, FileMetrics};

#[derive(Default)]
struct GitFileStats {
    commits: u32,
    churn: u32,
    authors: HashMap<String, u32>,
    last_timestamp: Option<i64>,
    cochange: HashMap<String, u32>,
}

pub fn enrich_git(root: &Path, files: &mut [FileMetrics], days: u32, max_commit_files: usize) -> Vec<String> {
    let output = Command::new("git")
        .current_dir(root)
        .args(["log", &format!("--since={days}.days"), "--date=unix", "--numstat", "--format=__GODSCAN_COMMIT__%H%x09%ae%x09%at", "--", "."])
        .output();
    let Ok(output) = output else { return vec!["git executable unavailable; maintenance history skipped".into()]; };
    if !output.status.success() { return vec![format!("git history skipped: {}", String::from_utf8_lossy(&output.stderr).trim())]; }

    let known: HashSet<String> = files.iter().map(|file| file.path.clone()).collect();
    let text = String::from_utf8_lossy(&output.stdout);
    let mut stats: HashMap<String, GitFileStats> = HashMap::new();
    let mut current_author = String::new();
    let mut current_timestamp = 0_i64;
    let mut current_files: Vec<String> = Vec::new();

    let flush_commit = |paths: &mut Vec<String>, stats: &mut HashMap<String, GitFileStats>| {
        paths.sort(); paths.dedup();
        if paths.len() <= max_commit_files {
            for left in paths.iter() {
                let entry = stats.entry(left.clone()).or_default();
                for right in paths.iter().filter(|right| *right != left) { *entry.cochange.entry(right.clone()).or_insert(0) += 1; }
            }
        }
        paths.clear();
    };

    for line in text.lines() {
        if let Some(header) = line.strip_prefix("__GODSCAN_COMMIT__") {
            flush_commit(&mut current_files, &mut stats);
            let mut parts = header.split('\t');
            let _hash = parts.next();
            current_author = parts.next().unwrap_or("unknown").to_owned();
            current_timestamp = parts.next().and_then(|value| value.parse().ok()).unwrap_or(0);
            continue;
        }
        let mut parts = line.split('\t');
        let Some(added) = parts.next() else { continue; };
        let Some(deleted) = parts.next() else { continue; };
        let Some(path) = parts.next() else { continue; };
        let normalized = path.replace('\\', "/");
        if !known.contains(&normalized) { continue; }
        let churn = added.parse::<u32>().unwrap_or(0).saturating_add(deleted.parse::<u32>().unwrap_or(0));
        let entry = stats.entry(normalized.clone()).or_default();
        entry.commits += 1;
        entry.churn = entry.churn.saturating_add(churn);
        *entry.authors.entry(current_author.clone()).or_insert(0) += 1;
        entry.last_timestamp = Some(entry.last_timestamp.unwrap_or(0).max(current_timestamp));
        current_files.push(normalized);
    }
    flush_commit(&mut current_files, &mut stats);

    let now = Utc::now().timestamp();
    for file in files {
        let Some(item) = stats.remove(&file.path) else { continue; };
        file.git_commits = item.commits;
        file.git_churn = item.churn;
        file.git_authors = item.authors.len() as u32;
        file.author_entropy = entropy(&item.authors);
        file.days_since_change = item.last_timestamp.map(|time| ((now - time).max(0) / 86_400) as u32);
        let mut peers: Vec<CochangePeer> = item.cochange.into_iter().map(|(path, commits_together)| CochangePeer { path, commits_together }).collect();
        peers.sort_by(|a, b| b.commits_together.cmp(&a.commits_together).then_with(|| a.path.cmp(&b.path)));
        file.cochange_degree = peers.len() as u32;
        peers.truncate(8);
        file.cochange_peers = peers;
    }
    Vec::new()
}

fn entropy(authors: &HashMap<String, u32>) -> f64 {
    let total: u32 = authors.values().sum();
    if total == 0 { return 0.0; }
    authors.values().map(|count| { let probability = *count as f64 / total as f64; -probability * probability.log2() }).sum()
}

