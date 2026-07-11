use std::{collections::{BTreeMap, HashMap, HashSet}, path::{Component, Path, PathBuf}};

use anyhow::{Context, Result};
use ignore::WalkBuilder;
use serde_json::Value;

use crate::{config::GodscanConfig, model::FileMetrics};

#[derive(Debug, Clone)]
pub struct SourceFile {
    pub absolute: PathBuf,
    pub relative: String,
    pub module: String,
}

pub fn discover_files(root: &Path, source: &Path, config: &GodscanConfig) -> Result<Vec<SourceFile>> {
    let extensions: HashSet<String> = config.extensions.iter().cloned().collect();
    let excluded: HashSet<String> = config.excluded_dirs.iter().cloned().collect();
    let mut files = Vec::new();

    let mut builder = WalkBuilder::new(source);
    builder.hidden(false).git_ignore(true).git_global(true).git_exclude(true).parents(true);
    builder.filter_entry(move |entry| {
        if entry.depth() == 0 { return true; }
        let name = entry.file_name().to_string_lossy();
        !excluded.contains(name.as_ref())
    });

    for entry in builder.build() {
        let entry = entry.with_context(|| format!("failed while walking {}", source.display()))?;
        if !entry.file_type().is_some_and(|kind| kind.is_file()) { continue; }
        let path = entry.into_path();
        let extension = path.extension().and_then(|value| value.to_str()).unwrap_or("");
        if !extensions.contains(extension) { continue; }
        let relative_path = path.strip_prefix(root).unwrap_or(&path);
        let relative = normalize_path(relative_path);
        let source_relative = source.strip_prefix(root).unwrap_or(source);
        let within_source = relative_path.strip_prefix(source_relative).unwrap_or(relative_path);
        let module = module_for(within_source);
        files.push(SourceFile { absolute: path, relative, module });
    }
    files.sort_by(|a, b| a.relative.cmp(&b.relative));
    Ok(files)
}

pub fn resolve_all(root: &Path, source: &Path, files: &mut [FileMetrics]) -> Result<()> {
    let aliases = read_aliases(root, source);
    let known: HashSet<String> = files.iter().map(|file| file.path.clone()).collect();
    let module_map: HashMap<String, String> = files.iter().map(|file| (file.path.clone(), file.module.clone())).collect();
    let mut test_bases = HashSet::new();
    for path in &known {
        if is_test_path(path) {
            test_bases.insert(test_base(path));
        }
    }

    for file in files.iter_mut() {
        let mut internal = Vec::new();
        let mut external = 0;
        for specifier in &file.import_sources {
            if let Some(target) = resolve_specifier(root, source, &file.path, specifier, &known, &aliases) {
                if target != file.path { internal.push(target); }
            } else {
                external += 1;
            }
        }
        internal.sort();
        internal.dedup();
        file.fan_out = internal.len() as u32;
        file.cross_module_imports = internal.iter().filter(|target| module_map.get(*target).is_some_and(|module| module != &file.module)).count() as u32;
        file.internal_imports = internal;
        file.external_imports = external;
        file.test_proximity = test_bases.contains(&test_base(&file.path));
    }
    Ok(())
}

fn resolve_specifier(
    root: &Path,
    source: &Path,
    importer: &str,
    specifier: &str,
    known: &HashSet<String>,
    aliases: &BTreeMap<String, PathBuf>,
) -> Option<String> {
    let base = if specifier.starts_with('.') {
        root.join(importer).parent()?.join(specifier)
    } else if let Some(rest) = specifier.strip_prefix("@/").or_else(|| specifier.strip_prefix("~/")) {
        source.join(rest)
    } else if let Some(rest) = specifier.strip_prefix("src/") {
        source.join(rest)
    } else {
        aliases
            .iter()
            .filter_map(|(prefix, target)| {
                specifier
                    .strip_prefix(prefix)
                    .map(|rest| (prefix.len(), target.join(rest.trim_start_matches('/'))))
            })
            .max_by_key(|(prefix_len, _)| *prefix_len)
            .map(|(_, target)| target)?
    };

    candidate_paths(&base).into_iter().find_map(|candidate| {
        let relative = normalize_path(candidate.strip_prefix(root).ok()?);
        known.contains(&relative).then_some(relative)
    })
}

fn candidate_paths(base: &Path) -> Vec<PathBuf> {
    const EXTENSIONS: [&str; 8] = ["ts", "tsx", "js", "jsx", "mts", "cts", "mjs", "cjs"];
    let mut candidates = Vec::new();
    if base.extension().is_some() { candidates.push(base.to_path_buf()); }
    for extension in EXTENSIONS { candidates.push(base.with_extension(extension)); }
    for extension in EXTENSIONS { candidates.push(base.join(format!("index.{extension}"))); }
    candidates
}

fn read_aliases(root: &Path, source: &Path) -> BTreeMap<String, PathBuf> {
    let mut aliases = BTreeMap::new();
    aliases.insert("@/".into(), source.to_path_buf());
    aliases.insert("~/".into(), source.to_path_buf());
    for name in ["tsconfig.json", "tsconfig.app.json", "tsconfig.base.json"] {
        let path = root.join(name);
        let Ok(text) = std::fs::read_to_string(path) else { continue; };
        let stripped = strip_trailing_commas(&strip_json_comments(&text));
        let Ok(value) = serde_json::from_str::<Value>(&stripped) else { continue; };
        let Some(options) = value.get("compilerOptions") else { continue; };
        let base_url = options.get("baseUrl").and_then(Value::as_str).unwrap_or(".");
        let base_dir = root.join(base_url);
        let Some(paths) = options.get("paths").and_then(Value::as_object) else { continue; };
        for (key, values) in paths {
            let Some(target) = values.as_array().and_then(|items| items.first()).and_then(Value::as_str) else { continue; };
            let prefix = key.trim_end_matches('*').to_owned();
            let target = target.trim_end_matches('*');
            aliases.insert(prefix, base_dir.join(target));
        }
    }
    aliases
}

fn strip_json_comments(input: &str) -> String {
    let mut output = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    let mut in_string = false;
    let mut escaped = false;
    while let Some(ch) = chars.next() {
        if in_string {
            output.push(ch);
            if escaped { escaped = false; }
            else if ch == '\\' { escaped = true; }
            else if ch == '"' { in_string = false; }
            continue;
        }
        if ch == '"' { in_string = true; output.push(ch); continue; }
        if ch == '/' && chars.peek() == Some(&'/') {
            chars.next();
            for next in chars.by_ref() { if next == '\n' { output.push('\n'); break; } }
            continue;
        }
        if ch == '/' && chars.peek() == Some(&'*') {
            chars.next();
            let mut previous = '\0';
            for next in chars.by_ref() { if previous == '*' && next == '/' { break; } previous = next; }
            continue;
        }
        output.push(ch);
    }
    output
}

fn strip_trailing_commas(input: &str) -> String {
    let mut output = String::with_capacity(input.len());
    let chars: Vec<char> = input.chars().collect();
    let mut index = 0;
    let mut in_string = false;
    let mut escaped = false;
    while index < chars.len() {
        let ch = chars[index];
        if in_string {
            output.push(ch);
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_string = false;
            }
            index += 1;
            continue;
        }
        if ch == '"' {
            in_string = true;
            output.push(ch);
            index += 1;
            continue;
        }
        if ch == ',' {
            let mut lookahead = index + 1;
            while lookahead < chars.len() && chars[lookahead].is_whitespace() {
                lookahead += 1;
            }
            if lookahead < chars.len() && matches!(chars[lookahead], '}' | ']') {
                index += 1;
                continue;
            }
        }
        output.push(ch);
        index += 1;
    }
    output
}

fn is_test_path(path: &str) -> bool {
    path.contains("/__tests__/") || path.ends_with(".test.ts") || path.ends_with(".test.tsx") || path.ends_with(".spec.ts") || path.ends_with(".spec.tsx")
}

fn test_base(path: &str) -> String {
    path.replace("/__tests__/", "/")
        .replace(".test.tsx", "").replace(".test.ts", "")
        .replace(".spec.tsx", "").replace(".spec.ts", "")
        .replace(".tsx", "").replace(".ts", "")
}

pub fn module_for(path: &Path) -> String {
    let parts: Vec<String> = path.components().filter_map(|part| match part {
        Component::Normal(value) => Some(value.to_string_lossy().into_owned()),
        _ => None,
    }).collect();
    match parts.as_slice() {
        [first, second, ..] if ["features", "modules", "packages", "apps"].contains(&first.as_str()) => format!("{first}/{second}"),
        [first, ..] => first.clone(),
        [] => "root".into(),
    }
}

pub fn normalize_path(path: &Path) -> String { path.to_string_lossy().replace('\\', "/") }
