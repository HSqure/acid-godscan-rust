use std::{path::Path, sync::OnceLock};

use anyhow::{Context, Result};
use oxc_allocator::Allocator;
use oxc_ast::ast_kind::{AstKind, AstType};
use oxc_ast_visit::Visit;
use oxc_parser::Parser;
use oxc_span::{GetSpan, SourceType, Span};
use regex::Regex;

use crate::model::FileMetrics;

fn regex(pattern: &'static str, slot: &'static OnceLock<Regex>) -> &'static Regex {
    slot.get_or_init(|| Regex::new(pattern).expect("valid built-in regex"))
}

static IMPORT_RE: OnceLock<Regex> = OnceLock::new();
static DYNAMIC_IMPORT_RE: OnceLock<Regex> = OnceLock::new();
static REQUIRE_RE: OnceLock<Regex> = OnceLock::new();
static COMPONENT_RE: OnceLock<Regex> = OnceLock::new();
static PROPS_RE: OnceLock<Regex> = OnceLock::new();
static PROP_FIELD_RE: OnceLock<Regex> = OnceLock::new();
static TODO_RE: OnceLock<Regex> = OnceLock::new();
static TS_SUPPRESSION_RE: OnceLock<Regex> = OnceLock::new();
static ESLINT_RE: OnceLock<Regex> = OnceLock::new();
static HOOK_CALL_RE: OnceLock<Regex> = OnceLock::new();

#[derive(Debug)]
struct LineIndex {
    starts: Vec<usize>,
}

impl LineIndex {
    fn new(source: &str) -> Self {
        let mut starts = vec![0];
        for (index, byte) in source.bytes().enumerate() {
            if byte == b'\n' {
                starts.push(index + 1);
            }
        }
        Self { starts }
    }

    fn line_of(&self, offset: u32) -> u32 {
        self.starts.partition_point(|start| *start <= offset as usize) as u32
    }

    fn lines_in(&self, span: Span) -> u32 {
        self.line_of(span.end).saturating_sub(self.line_of(span.start)) + 1
    }
}

struct AstMetricsVisitor<'s> {
    source: &'s str,
    line_index: LineIndex,
    metrics: &'s mut FileMetrics,
    jsx_depth: u32,
    control_depth: u32,
    large_effect_lines: u32,
}

impl<'s> AstMetricsVisitor<'s> {
    fn source_slice(&self, span: Span) -> &'s str {
        let start = span.start as usize;
        let end = span.end as usize;
        self.source.get(start..end).unwrap_or("")
    }

    fn on_call(&mut self, span: Span) {
        let snippet = self.source_slice(span);
        let hook_re = regex(
            r"(?m)^\s*(?:[A-Za-z_$][\w$]*\.)*(use[A-Z][A-Za-z0-9_$]*)\s*(?:<[^;>{}]*>)?\s*\(",
            &HOOK_CALL_RE,
        );
        let Some(captures) = hook_re.captures(snippet) else { return; };
        let Some(name) = captures.get(1).map(|value| value.as_str()) else { return; };

        self.metrics.hooks += 1;
        match name {
            "useState" | "useReducer" | "useRef" | "useSyncExternalStore" => {
                self.metrics.state_hooks += 1;
            }
            "useEffect" | "useLayoutEffect" | "useInsertionEffect" => {
                self.metrics.effect_hooks += 1;
                if self.line_index.lines_in(span) >= self.large_effect_lines {
                    self.metrics.large_effects += 1;
                }
            }
            "useContext" => self.metrics.context_hooks += 1,
            "useMemo" | "useCallback" => self.metrics.memo_hooks += 1,
            _ => {}
        }
    }
}

impl<'a, 's> Visit<'a> for AstMetricsVisitor<'s> {
    fn enter_node(&mut self, kind: AstKind<'a>) {
        let ty = kind.ty();
        let span = kind.span();
        match ty {
            AstType::Function | AstType::ArrowFunctionExpression => {
                self.metrics.functions += 1;
                self.metrics.max_function_lines = self
                    .metrics
                    .max_function_lines
                    .max(self.line_index.lines_in(span));
            }
            AstType::JSXElement | AstType::JSXFragment => {
                self.jsx_depth += 1;
                self.metrics.jsx_nodes += 1;
                self.metrics.max_jsx_depth = self.metrics.max_jsx_depth.max(self.jsx_depth);
            }
            AstType::IfStatement
            | AstType::ForStatement
            | AstType::ForInStatement
            | AstType::ForOfStatement
            | AstType::WhileStatement
            | AstType::DoWhileStatement
            | AstType::SwitchCase
            | AstType::CatchClause
            | AstType::ConditionalExpression => {
                self.metrics.branch_points += 1;
                self.metrics.cognitive_proxy += 1 + self.control_depth;
                self.control_depth += 1;
            }
            AstType::LogicalExpression => {
                self.metrics.branch_points += 1;
                self.metrics.cognitive_proxy += 1;
            }
            AstType::CallExpression => self.on_call(span),
            AstType::ExportNamedDeclaration
            | AstType::ExportDefaultDeclaration
            | AstType::ExportAllDeclaration => self.metrics.exports += 1,
            AstType::TSAnyKeyword => self.metrics.any_uses += 1,
            _ => {}
        }
    }

    fn leave_node(&mut self, kind: AstKind<'a>) {
        match kind.ty() {
            AstType::JSXElement | AstType::JSXFragment => {
                self.jsx_depth = self.jsx_depth.saturating_sub(1);
            }
            AstType::IfStatement
            | AstType::ForStatement
            | AstType::ForInStatement
            | AstType::ForOfStatement
            | AstType::WhileStatement
            | AstType::DoWhileStatement
            | AstType::SwitchCase
            | AstType::CatchClause
            | AstType::ConditionalExpression => {
                self.control_depth = self.control_depth.saturating_sub(1);
            }
            _ => {}
        }
    }
}

pub fn analyze_source(
    path: &Path,
    relative: String,
    module: String,
    max_bytes: u64,
    large_effect_lines: u32,
) -> Result<FileMetrics> {
    let metadata = std::fs::metadata(path)
        .with_context(|| format!("failed to stat {}", path.display()))?;
    if metadata.len() > max_bytes {
        anyhow::bail!(
            "file exceeds --max-file-bytes ({} > {}): {}",
            metadata.len(),
            max_bytes,
            path.display()
        );
    }

    let bytes = std::fs::read(path)
        .with_context(|| format!("failed to read {}", path.display()))?;
    let source = String::from_utf8_lossy(&bytes).into_owned();
    let content_hash = blake3::hash(source.as_bytes()).to_hex().to_string();
    let extension = path.extension().and_then(|value| value.to_str()).unwrap_or("").to_owned();
    let mut metrics = FileMetrics::empty(relative, module, extension, content_hash);

    populate_text_metrics(&source, &mut metrics);

    let allocator = Allocator::default();
    let source_type = SourceType::from_path(path).unwrap_or_else(|_| {
        if path.extension().and_then(|v| v.to_str()) == Some("tsx") {
            SourceType::tsx()
        } else {
            SourceType::ts()
        }
    });
    let parsed = Parser::new(&allocator, &source, source_type).parse();
    metrics.parser_errors = parsed.diagnostics.len() as u32;

    let mut visitor = AstMetricsVisitor {
        source: &source,
        line_index: LineIndex::new(&source),
        metrics: &mut metrics,
        jsx_depth: 0,
        control_depth: 0,
        large_effect_lines,
    };
    visitor.visit_program(&parsed.program);

    metrics.responsibilities.state = metrics.state_hooks;
    metrics.responsibilities.effects = metrics.effect_hooks;
    metrics.responsibility_count = metrics.responsibilities.active_count();
    metrics.effect_surface = metrics.responsibilities.effect_surface();
    Ok(metrics)
}

fn populate_text_metrics(source: &str, metrics: &mut FileMetrics) {
    let mut in_block_comment = false;
    for line in source.lines() {
        metrics.loc += 1;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            metrics.blank_lines += 1;
            continue;
        }
        let comment_only = in_block_comment || trimmed.starts_with("//") || trimmed.starts_with("/*") || trimmed.starts_with('*');
        if trimmed.contains("/*") && !trimmed.contains("*/") {
            in_block_comment = true;
        }
        if trimmed.contains("*/") {
            in_block_comment = false;
        }
        if comment_only {
            metrics.comment_lines += 1;
        } else {
            metrics.sloc += 1;
        }
    }

    let import_re = regex(
        r#"(?m)(?:import|export)\s+(?:type\s+)?(?:[^;\n]*?\s+from\s+)?["']([^"']+)["']"#,
        &IMPORT_RE,
    );
    let dynamic_re = regex(r#"\bimport\s*\(\s*["']([^"']+)["']\s*\)"#, &DYNAMIC_IMPORT_RE);
    let require_re = regex(r#"\brequire\s*\(\s*["']([^"']+)["']\s*\)"#, &REQUIRE_RE);
    let mut imports = import_re
        .captures_iter(source)
        .chain(dynamic_re.captures_iter(source))
        .chain(require_re.captures_iter(source))
        .filter_map(|captures| captures.get(1).map(|value| value.as_str().to_owned()))
        .collect::<Vec<_>>();
    imports.sort();
    imports.dedup();
    metrics.import_sources = imports;

    let component_re = regex(
        r"(?m)(?:export\s+)?(?:default\s+)?(?:function\s+([A-Z][A-Za-z0-9_$]*)|(?:const|let|var)\s+([A-Z][A-Za-z0-9_$]*)\s*(?::[^=;\n]+)?=)",
        &COMPONENT_RE,
    );
    let mut names = std::collections::BTreeSet::new();
    for captures in component_re.captures_iter(source) {
        if let Some(name) = captures.get(1).or_else(|| captures.get(2)) {
            names.insert(name.as_str());
        }
    }
    metrics.components = names.len() as u32;

    let props_re = regex(
        r"(?s)(?:interface|type)\s+[A-Za-z0-9_$]*Props[A-Za-z0-9_$]*\s*(?:=\s*)?\{(.*?)\n\}",
        &PROPS_RE,
    );
    let field_re = regex(r"(?m)^\s*(?:readonly\s+)?[A-Za-z_$][\w$]*\??\s*:", &PROP_FIELD_RE);
    metrics.props_fields = props_re
        .captures_iter(source)
        .filter_map(|captures| captures.get(1))
        .map(|block| field_re.find_iter(block.as_str()).count() as u32)
        .sum();

    metrics.todo_markers = regex(r"(?i)\b(?:TODO|FIXME|HACK|XXX)\b", &TODO_RE).find_iter(source).count() as u32;
    metrics.ts_suppressions = regex(r"@ts-(?:ignore|expect-error|nocheck)", &TS_SUPPRESSION_RE)
        .find_iter(source)
        .count() as u32;
    metrics.eslint_disables = regex(r"eslint-disable", &ESLINT_RE).find_iter(source).count() as u32;

    metrics.responsibilities.network = count(source, r"\b(?:fetch|axios\.|graphql\(|useQuery\(|useMutation\(|WebSocket\s*\()");
    metrics.responsibilities.storage = count(source, r"\b(?:localStorage|sessionStorage|indexedDB|IDBDatabase|OPFS|showDirectoryPicker)\b");
    metrics.responsibilities.routing = count(source, r"\b(?:useNavigate|useRouter|navigate\(|history\.|location\.|redirect\()");
    metrics.responsibilities.canvas = count(source, r"\b(?:CanvasRenderingContext2D|WebGLRenderingContext|WebGL2RenderingContext|THREE\.|ReactFlow|Excalidraw|tldraw)\b");
    metrics.responsibilities.workers = count(source, r"\b(?:new\s+Worker|postMessage\(|MessageChannel|Comlink\.)");
    metrics.responsibilities.dom = count(source, r"\b(?:document\.|window\.|querySelector\(|getBoundingClientRect\(|MutationObserver|ResizeObserver)\b");
    metrics.responsibilities.keyboard = count(source, r#"\b(?:keydown|keyup|KeyboardEvent|addEventListener\s*\(\s*['"]key)"#);
    metrics.responsibilities.timers = count(source, r"\b(?:setTimeout|setInterval|requestAnimationFrame|queueMicrotask)\s*\(");
}

fn count(source: &str, pattern: &str) -> u32 {
    Regex::new(pattern)
        .expect("valid built-in responsibility regex")
        .find_iter(source)
        .count() as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_index_counts_spans() {
        let index = LineIndex::new("a\nb\nc\n");
        assert_eq!(index.lines_in(Span::new(0, 3)), 2);
    }

    #[test]
    fn text_metrics_find_imports_and_responsibilities() {
        let mut metrics = FileMetrics::empty("a.tsx".into(), "root".into(), "tsx".into(), "x".into());
        populate_text_metrics(
            "import x from './x';\nconst A = () => fetch('/api');\nwindow.addEventListener('keydown', f);",
            &mut metrics,
        );
        assert_eq!(metrics.import_sources, vec!["./x"]);
        assert!(metrics.responsibilities.network > 0);
        assert!(metrics.responsibilities.keyboard > 0);
    }
}
