use std::collections::{HashMap, HashSet};

use petgraph::{Direction, algo::kosaraju_scc, graph::DiGraph, visit::EdgeRef};

use crate::{config::GodscanConfig, model::FileMetrics};

pub fn enrich_graph(files: &mut [FileMetrics], config: &GodscanConfig) -> Vec<Vec<String>> {
    let mut graph = DiGraph::<String, ()>::new();
    let mut nodes = HashMap::new();
    for file in files.iter() {
        let index = graph.add_node(file.path.clone());
        nodes.insert(file.path.clone(), index);
    }
    for file in files.iter() {
        let Some(&from) = nodes.get(&file.path) else { continue; };
        for target in &file.internal_imports {
            if let Some(&to) = nodes.get(target) { graph.add_edge(from, to, ()); }
        }
    }

    let ranks = page_rank(&graph, 0.85, 30);
    let components = kosaraju_scc(&graph);
    let mut cycles = components
        .into_iter()
        .filter_map(|component| {
            let is_self_loop = component.len() == 1
                && graph.find_edge(component[0], component[0]).is_some();
            if component.len() <= 1 && !is_self_loop {
                return None;
            }
            let mut paths: Vec<String> = component
                .iter()
                .map(|index| graph[*index].clone())
                .collect();
            paths.sort();
            Some(paths)
        })
        .collect::<Vec<_>>();
    cycles.sort_by(|left, right| left.first().cmp(&right.first()));
    let mut cycle_by_path = HashMap::<String, (u32, u32)>::new();
    for (index, paths) in cycles.iter().enumerate() {
        let id = index as u32 + 1;
        for path in paths {
            cycle_by_path.insert(path.clone(), (id, paths.len() as u32));
        }
    }

    for file in files.iter_mut() {
        let index = nodes[&file.path];
        file.fan_in = graph.neighbors_directed(index, Direction::Incoming).count() as u32;
        file.fan_out = graph.neighbors_directed(index, Direction::Outgoing).count() as u32;
        let denominator = file.fan_in + file.fan_out;
        file.instability = if denominator == 0 { 0.0 } else { file.fan_out as f64 / denominator as f64 };
        file.pagerank = ranks.get(index.index()).copied().unwrap_or_default();
        if let Some(&(id, size)) = cycle_by_path.get(&file.path) { file.cycle_id = Some(id); file.cycle_size = size; }
        file.layer_violations = count_layer_violations(file, config);
    }
    cycles
}

fn page_rank(graph: &DiGraph<String, ()>, damping: f64, iterations: usize) -> Vec<f64> {
    let n = graph.node_count();
    if n == 0 { return Vec::new(); }
    let mut rank = vec![1.0 / n as f64; n];
    for _ in 0..iterations {
        let dangling: f64 = graph.node_indices().filter(|node| graph.neighbors_directed(*node, Direction::Outgoing).next().is_none()).map(|node| rank[node.index()]).sum();
        let mut next = vec![(1.0 - damping) / n as f64 + damping * dangling / n as f64; n];
        for node in graph.node_indices() {
            let outgoing: Vec<_> = graph.edges_directed(node, Direction::Outgoing).map(|edge| edge.target()).collect();
            if outgoing.is_empty() { continue; }
            let share = damping * rank[node.index()] / outgoing.len() as f64;
            for target in outgoing { next[target.index()] += share; }
        }
        rank = next;
    }
    rank
}

fn count_layer_violations(file: &FileMetrics, config: &GodscanConfig) -> u32 {
    if config.architecture.is_empty() { return 0; }
    let Some(rule) = config.architecture.iter().find(|rule| rule.patterns.iter().any(|pattern| glob_like(&file.path, pattern))) else { return 0; };
    let allowed: HashSet<&str> = rule.may_import.iter().map(String::as_str).collect();
    file.internal_imports.iter().filter(|target| {
        let target_layer = config.architecture.iter().find(|candidate| candidate.patterns.iter().any(|pattern| glob_like(target, pattern))).map(|candidate| candidate.name.as_str());
        target_layer.is_some_and(|layer| layer != rule.name.as_str() && !allowed.contains(layer))
    }).count() as u32
}

fn glob_like(path: &str, pattern: &str) -> bool {
    let cleaned = pattern.trim_matches('*');
    if pattern.starts_with('*') && pattern.ends_with('*') { path.contains(cleaned) }
    else if pattern.starts_with('*') { path.ends_with(cleaned) }
    else if pattern.ends_with('*') { path.starts_with(cleaned) }
    else { path == pattern }
}
