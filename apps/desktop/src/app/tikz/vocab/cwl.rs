//! Parser and atomic config-directory storage for user-supplied TeXstudio `.cwl` files.

use super::super::catalog::TikzCompletionItem;
use super::extract::ExtractedSymbols;
use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

const CWL_DIR_NAME: &str = "cwl";
const MAX_CWL_FILE_BYTES: usize = 2 * 1024 * 1024;
const MAX_CWL_COMMANDS: usize = 1_500;
const MAX_CWL_ENVIRONMENTS: usize = 200;
const MAX_CWL_KEYS: usize = 800;

/// Cached parsed symbols for one `.cwl` file on disk.
#[derive(Clone, Debug)]
pub(super) struct CachedCwlFile {
    modified: Option<SystemTime>,
    symbols: ExtractedSymbols,
}

/// One managed `.cwl` file listed in the inline CWL manager.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::app::tikz) struct CwlFileEntry {
    /// Display file name (e.g. `tkz-tab.cwl`).
    pub(in crate::app::tikz) name: String,
    /// Full path inside the managed CWL directory.
    pub(in crate::app::tikz) path: PathBuf,
}

/// Complete snapshot of managed `.cwl` files and parsed symbols built off the UI thread.
#[derive(Clone, Debug, Default)]
pub(super) struct CwlSnapshot {
    /// Sorted managed `.cwl` file entries.
    pub(super) files: Vec<CwlFileEntry>,
    /// Merged parsed completion symbols from all managed `.cwl` files.
    pub(super) symbols: ExtractedSymbols,
    /// Timestamp-indexed parse cache for incremental reloads.
    pub(super) cache: HashMap<PathBuf, CachedCwlFile>,
}

/// Returns the default user `.cwl` directory under EqnTide's config directory.
pub(super) fn default_cwl_dir() -> Option<PathBuf> {
    eqntide::config::config_dir().map(|dir| dir.join(CWL_DIR_NAME))
}

/// Imports user-selected `.cwl` files atomically into `dir` and returns the imported count.
pub(super) fn import_cwl_files_into(dir: &Path, sources: &[PathBuf]) -> io::Result<usize> {
    if sources.is_empty() {
        return Ok(0);
    }
    fs::create_dir_all(dir)?;
    let mut imported = 0usize;
    for source in sources {
        let file_name = sanitize_cwl_filename(source)?;
        let bytes = read_bounded_cwl(source)?;
        let destination = dir.join(file_name);
        let mut staged = tempfile::NamedTempFile::new_in(dir)?;
        staged.write_all(&bytes)?;
        staged.flush()?;
        staged.persist(&destination).map_err(|error| error.error)?;
        imported += 1;
    }
    Ok(imported)
}

/// Removes one managed `.cwl` file inside `dir`, rejecting paths outside `dir`.
pub(super) fn remove_cwl_file_in(dir: &Path, path: &Path) -> io::Result<()> {
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .filter(|name| !name.is_empty() && !name.contains(['/', '\\', '\0']))
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "invalid CWL file path"))?;
    if path.parent() != Some(dir) || dir.join(file_name) != path {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "refused to remove CWL file outside managed directory",
        ));
    }
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

/// Loads all `*.cwl` files in `dir` in a single directory scan, reusing cached parses when timestamps match.
pub(super) fn load_cwl_snapshot(
    dir: &Path,
    mut cache: HashMap<PathBuf, CachedCwlFile>,
) -> CwlSnapshot {
    let Ok(entries) = fs::read_dir(dir) else {
        return CwlSnapshot::default();
    };
    let mut files: Vec<CwlFileEntry> = entries
        .filter_map(|entry| entry.ok().map(|item| item.path()))
        .filter(|path| {
            path.is_file()
                && path
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("cwl"))
        })
        .filter_map(|path| {
            let name = path.file_name()?.to_str()?.to_owned();
            Some(CwlFileEntry { name, path })
        })
        .collect();
    files.sort_by(|left, right| left.name.cmp(&right.name));

    let present: HashSet<&Path> = files.iter().map(|entry| entry.path.as_path()).collect();
    cache.retain(|path, _| present.contains(path.as_path()));

    let mut symbols = ExtractedSymbols::default();
    for entry in &files {
        let modified = fs::metadata(&entry.path)
            .ok()
            .and_then(|meta| meta.modified().ok());
        let needs_parse = cache
            .get(&entry.path)
            .is_none_or(|cached| cached.modified != modified);
        if needs_parse {
            let parsed = read_bounded_cwl(&entry.path)
                .ok()
                .map(|bytes| parse_cwl(&String::from_utf8_lossy(&bytes)))
                .unwrap_or_default();
            cache.insert(
                entry.path.clone(),
                CachedCwlFile {
                    modified,
                    symbols: parsed,
                },
            );
        }
        if let Some(cached) = cache.get(&entry.path) {
            symbols.extend_unique(cached.symbols.clone());
        }
    }

    CwlSnapshot {
        files,
        symbols,
        cache,
    }
}

/// Parses one TeXstudio `.cwl` document into commands, environments, and option keys.
pub(super) fn parse_cwl(content: &str) -> ExtractedSymbols {
    let mut commands = Vec::new();
    let mut environments = Vec::new();
    let mut option_keys = Vec::new();
    let mut seen_commands = HashSet::new();
    let mut seen_environments = HashSet::new();
    let mut seen_keys = HashSet::new();
    let mut in_keyvals = false;
    let mut accept_keyvals = false;

    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        if let Some(directive) = line.strip_prefix('#') {
            if let Some(targets) = directive.strip_prefix("keyvals:") {
                in_keyvals = true;
                accept_keyvals = is_tikz_option_keyvals_target(targets);
            } else if directive == "endkeyvals" {
                in_keyvals = false;
                accept_keyvals = false;
            }
            continue;
        }

        let (body, classifier) = split_cwl_classifier(line);
        if classifier.contains('S') {
            continue;
        }
        let body = body.trim();
        if body.is_empty() {
            continue;
        }

        if in_keyvals {
            if accept_keyvals && option_keys.len() < MAX_CWL_KEYS {
                if let Some((key_name, takes_equals)) = parse_keyval_entry(body) {
                    if seen_keys.insert(key_name.clone()) {
                        option_keys.push(TikzCompletionItem::dynamic_option_key(
                            key_name,
                            takes_equals,
                        ));
                    }
                }
            }
            continue;
        }

        if let Some(env_name) = parse_begin_environment(body) {
            if environments.len() < MAX_CWL_ENVIRONMENTS
                && seen_environments.insert(env_name.clone())
            {
                environments.push(TikzCompletionItem::dynamic_environment(env_name));
            }
            continue;
        }
        if body.starts_with(r"\end{") {
            continue;
        }

        if commands.len() < MAX_CWL_COMMANDS {
            if let Some((command_name, arg_count)) = parse_command_line(body) {
                if seen_commands.insert(command_name.clone()) {
                    commands.push(TikzCompletionItem::dynamic_command(command_name, arg_count));
                }
            }
        }
    }

    ExtractedSymbols {
        commands,
        environments,
        option_keys,
    }
}

fn sanitize_cwl_filename(source: &Path) -> io::Result<String> {
    let raw_name = source
        .file_name()
        .and_then(|name| name.to_str())
        .map(str::trim)
        .filter(|name| !name.is_empty() && !name.contains(['/', '\\', '\0']))
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "invalid CWL file name"))?;
    if Path::new(raw_name)
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("cwl"))
    {
        Ok(raw_name.to_owned())
    } else {
        Ok(format!("{raw_name}.cwl"))
    }
}

fn read_bounded_cwl(path: &Path) -> io::Result<Vec<u8>> {
    let file = File::open(path)?;
    let mut bytes = Vec::new();
    file.take((MAX_CWL_FILE_BYTES + 1) as u64)
        .read_to_end(&mut bytes)?;
    if bytes.len() > MAX_CWL_FILE_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "CWL file exceeds 2 MiB size limit",
        ));
    }
    Ok(bytes)
}

fn split_cwl_classifier(line: &str) -> (&str, &str) {
    let bytes = line.as_bytes();
    let mut pos = 0;
    while pos < bytes.len() {
        if bytes[pos] == b'\\' && pos + 1 < bytes.len() {
            pos += 2;
            continue;
        }
        if bytes[pos] == b'#' {
            return (&line[..pos], &line[pos + 1..]);
        }
        pos += 1;
    }
    (line, "")
}

fn is_tikz_option_keyvals_target(targets: &str) -> bool {
    let mut saw_any = false;
    for target in targets.split(',') {
        let trimmed = target.trim();
        if trimmed.is_empty() {
            continue;
        }
        saw_any = true;
        let is_non_option_value_list = matches!(
            trimmed,
            r"\documentclass"
                | r"\usepackage"
                | r"\RequirePackage"
                | r"\usetikzlibrary"
                | r"\usepgfplotslibrary"
                | r"\usepgflibrary"
                | r"\bibliographystyle"
                | r"\color"
                | r"\definecolor"
                | r"\pagecolor"
        ) || trimmed.starts_with(r"\usepackage")
            || trimmed.starts_with(r"\documentclass");
        if !is_non_option_value_list {
            return true;
        }
    }
    !saw_any
}

fn parse_keyval_entry(body: &str) -> Option<(String, bool)> {
    let (raw_key, takes_equals) = match body.split_once('=') {
        Some((lhs, _)) => (lhs.trim(), true),
        None => (body.trim(), false),
    };
    let stripped = raw_key
        .strip_prefix("/tikz/")
        .or_else(|| raw_key.strip_prefix("/pgfplots/"))
        .or_else(|| raw_key.strip_prefix("/pgf/"))
        .or_else(|| raw_key.strip_prefix("/circuitikz/"))
        .or_else(|| raw_key.strip_prefix("/tikzcd/"))
        .unwrap_or(raw_key);
    let normalized = stripped.split_whitespace().collect::<Vec<_>>().join(" ");
    if normalized.is_empty()
        || normalized.len() > 48
        || normalized.starts_with(['/', '.', '%', '#'])
        || normalized.contains(['@', '\\', '{', '}', '#', '%', '=', ',', '|', '<', '>'])
    {
        return None;
    }
    Some((normalized, takes_equals))
}

fn parse_begin_environment(body: &str) -> Option<String> {
    let rest = body.strip_prefix(r"\begin{")?;
    let end = rest.find('}')?;
    let name = rest[..end].trim();
    if name.is_empty()
        || name.contains(['@', '\\', '{', '}', ' ', '\t', '%', '#'])
        || !name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'*' | b'-' | b'_'))
    {
        return None;
    }
    Some(name.to_owned())
}

fn parse_command_line(body: &str) -> Option<(String, usize)> {
    let bytes = body.as_bytes();
    if bytes.first() != Some(&b'\\') {
        return None;
    }
    let mut end = 1;
    while end < bytes.len() && bytes[end].is_ascii_alphabetic() {
        end += 1;
    }
    if end == 1 {
        return None;
    }
    // Skip starred duplicates or internal/l3 macros containing `@`, `_`, `:`.
    if let Some(&next) = bytes.get(end) {
        if matches!(next, b'@' | b'_' | b':' | b'*') {
            return None;
        }
    }
    let name = &body[..end];
    let arg_count = count_mandatory_brace_args(&body[end..]);
    Some((name.to_owned(), arg_count))
}

fn count_mandatory_brace_args(rest: &str) -> usize {
    let bytes = rest.as_bytes();
    let mut pos = 0;
    let mut count = 0;
    while pos < bytes.len() {
        match bytes[pos] {
            b'{' => {
                if let Some(after) = skip_balanced(bytes, pos, b'{', b'}') {
                    count += 1;
                    pos = after;
                } else {
                    break;
                }
            }
            b'[' => {
                if let Some(after) = skip_balanced(bytes, pos, b'[', b']') {
                    pos = after;
                } else {
                    break;
                }
            }
            b'(' => {
                if let Some(after) = skip_balanced(bytes, pos, b'(', b')') {
                    pos = after;
                } else {
                    break;
                }
            }
            b'<' => {
                if let Some(after) = skip_balanced(bytes, pos, b'<', b'>') {
                    pos = after;
                } else {
                    break;
                }
            }
            byte if byte.is_ascii_whitespace() => pos += 1,
            _ => break,
        }
    }
    count
}

fn skip_balanced(bytes: &[u8], start: usize, open: u8, close: u8) -> Option<usize> {
    if bytes.get(start) != Some(&open) {
        return None;
    }
    let mut depth = 1usize;
    let mut pos = start + 1;
    while pos < bytes.len() {
        if bytes[pos] == b'\\' && pos + 1 < bytes.len() {
            pos += 2;
            continue;
        }
        if bytes[pos] == open {
            depth += 1;
        } else if bytes[pos] == close {
            depth -= 1;
            if depth == 0 {
                return Some(pos + 1);
            }
        }
        pos += 1;
    }
    None
}
