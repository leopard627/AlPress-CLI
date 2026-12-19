//! Conservative offline filters. Never interpret a command string or a patch as a test log.
use std::{borrow::Cow, ffi::OsString, path::Path};

#[path = "buildlog.rs"]
pub(super) mod buildlog;
#[path = "commands.rs"]
mod commands;
#[path = "progress.rs"]
pub(super) mod progress;
#[path = "toolchains.rs"]
mod toolchains;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    Tests,
    Build,
    Lint,
    Logs,
    Git,
    Search,
    Infra,
    Ml,
    Auto,
}
impl Kind {
    pub fn named(s: &str) -> Option<Self> {
        Some(match s {
            "tests" => Self::Tests,
            "build" | "next-build" => Self::Build,
            "lint" => Self::Lint,
            "logs" => Self::Logs,
            "git" => Self::Git,
            "search" => Self::Search,
            "infra" => Self::Infra,
            "ml" => Self::Ml,
            "auto" => Self::Auto,
            _ => return None,
        })
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Tests => "tests",
            Self::Build => "build",
            Self::Lint => "lint",
            Self::Logs => "logs",
            Self::Git => "git",
            Self::Search => "search",
            Self::Infra => "infra",
            Self::Ml => "ml",
            Self::Auto => "auto",
        }
    }

    // Exact program/subcommand pairs only. Unknown commands are executed unchanged.
    pub fn detect(args: &[OsString]) -> Option<Self> {
        Self::detect_with_rules(args, "")
    }

    /// Extra rules are explicit argv prefixes for commands without a built-in route.
    pub fn detect_with_rules(args: &[OsString], rules: &str) -> Option<Self> {
        let program = Path::new(args.first()?).file_name()?.to_str()?;
        let original = args[1..]
            .iter()
            .map(|s| s.to_str())
            .collect::<Option<Vec<_>>>()?;
        let (exe, opts) = commands::resolve(program, &original)?;
        if commands::skip(exe, &original, opts) {
            return None;
        }
        let sub = opts.first().copied().unwrap_or("");
        match exe {
            "git"
                if matches!(sub, "diff" | "log" | "show" | "status")
                    && opts[1..].iter().all(|s| {
                        !s.starts_with('-')
                            || *s == "--"
                            || matches!(
                                *s,
                                "--cached"
                                    | "--staged"
                                    | "--no-color"
                                    | "--no-ext-diff"
                                    | "--stat"
                                    | "--oneline"
                                    | "-n"
                            )
                            || s.starts_with("--max-count=")
                            || s.starts_with("--unified=")
                    }) =>
            {
                Some(Self::Git)
            }
            _ => toolchains::detect(exe, opts)
                .or_else(|| progress::detect(exe, opts))
                .or_else(|| commands::custom(rules, program, &original)),
        }
    }
}

pub(super) fn strip_sgr(text: &str) -> Option<Cow<'_, str>> {
    if !text.contains('\x1b') {
        return Some(Cow::Borrowed(text));
    }
    let mut rest = text;
    let mut out = String::new();
    while let Some((head, tail)) = rest.split_once('\x1b') {
        let tail = tail.strip_prefix('[')?;
        let n = tail
            .bytes()
            .take_while(|b| b.is_ascii_digit() || *b == b';')
            .count();
        rest = tail[n..].strip_prefix('m')?;
        out.push_str(head);
    }
    out.push_str(rest);
    Some(Cow::Owned(out))
}

pub(super) fn passing(s: &str) -> bool {
    let v = s.trim();
    (v.starts_with("test ") && v.ends_with(" ... ok"))
        || (v.starts_with("ok \t") && v.split_whitespace().count() >= 3)
        || (v.starts_with("PASS ") && (v.contains(".test.") || v.contains(".spec.")))
        || (v.starts_with("✓ ")
            && (v.contains(".test.") || v.contains(".spec."))
            && (v.contains(" tests)") || v.contains(" test)")))
        || (v.contains(".py::")
            && (v.ends_with(" PASSED") || (v.contains(" PASSED ") && v.ends_with("%]"))))
}
fn routine(s: &str, kind: Kind) -> bool {
    if !matches!(kind, Kind::Tests | Kind::Build) {
        return false;
    }
    let s = s.trim();
    if s.is_empty() || crate::policy::sensitive(s) {
        return false;
    }
    match kind {
        Kind::Tests => passing(s) || toolchains::pass(s),
        Kind::Build => {
            toolchains::build(s)
                || [
                    "├ ○ /",
                    "├ ƒ /",
                    "├ ● /",
                    "└ ○ /",
                    "└ ƒ /",
                    "└ ● /",
                    "┌ ○ /",
                    "┌ ƒ /",
                    "┌ ● /",
                ]
                .iter()
                .any(|prefix| s.starts_with(prefix) && s.split_whitespace().count() == 3)
                || (["Compiling ", "Checking ", "Fresh "]
                    .iter()
                    .any(|prefix| s.starts_with(prefix))
                    && s.split_whitespace().nth(2).is_some_and(|v| {
                        v.starts_with('v') && v.as_bytes().get(1).is_some_and(u8::is_ascii_digit)
                    }))
        }
        _ => false,
    }
}
fn patch(s: &str) -> bool {
    s.starts_with("diff --git ")
        || s.starts_with("@@ ")
        || s.starts_with("--- ")
        || s.starts_with("+++ ")
}

// A review view. Hunk boundaries and every change are independently verified.
// Only the restored bytes are a patch.
fn git_view(lines: &[&str]) -> String {
    let mut i = 0;
    let mut result = String::new();
    let status = lines
        .first()
        .is_some_and(|l| l.starts_with("On branch ") || l.starts_with("HEAD detached "));
    let mut abbreviations = std::collections::HashMap::<&str, Option<&str>>::new();
    for hash in lines
        .iter()
        .filter_map(|l| l.trim_end().strip_prefix("commit "))
        .filter(|h| matches!(h.len(), 40 | 64) && h.bytes().all(|b| b.is_ascii_hexdigit()))
    {
        for width in [7, 12] {
            let entry = abbreviations.entry(&hash[..width]).or_insert(Some(hash));
            if *entry != Some(hash) {
                *entry = None;
            }
        }
    }
    let mut hunk = false;
    let mut in_diff = false;
    while i < lines.len() {
        let line = lines[i];
        if line.starts_with("diff --git ") {
            hunk = false;
            in_diff = true;
        }
        if in_diff && line.starts_with("@@ ") {
            hunk = true;
        }
        if hunk && line.starts_with(' ') {
            let first = i;
            while i < lines.len() && lines[i].starts_with(' ') {
                i += 1;
            }
            if i - first >= 2 {
                result.push_str(&format!("[{} unchanged lines]\n", i - first));
            } else {
                for l in &lines[first..i] {
                    result.push_str(l);
                }
            }
            continue;
        }
        if !in_diff {
            if status {
                let heading = match line.trim_end() {
                    "Changes not staged for commit:" => Some("Unstaged:"),
                    "Changes to be committed:" => Some("Staged:"),
                    "Untracked files:" => Some("Untracked:"),
                    _ => None,
                };
                if let Some(heading) = heading {
                    result.push_str(heading);
                    result.push('\n');
                    i += 1;
                    continue;
                }
                if line.starts_with("  (use \"git ") && line.trim_end().ends_with(')')
                    || line.trim_end()
                        == r#"no changes added to commit (use "git add" and/or "git commit -a")"#
                {
                    i += 1;
                    continue;
                }
            }
            if let Some(hash) = line.trim_end().strip_prefix("commit ")
                && matches!(hash.len(), 40 | 64)
                && hash.bytes().all(|c| c.is_ascii_hexdigit())
                && lines.get(i + 1).is_some_and(|l| l.starts_with("Author: "))
                && lines.get(i + 2).is_some_and(|l| l.starts_with("Date: "))
                && lines.get(i + 3).is_some_and(|l| l.trim().is_empty())
                && let Some(title) = lines.get(i + 4).and_then(|v| v.strip_prefix("    "))
            {
                // Abbreviate only if unique within the full requested history.
                let width = if abbreviations[&hash[..7]].is_some() {
                    7
                } else if abbreviations[&hash[..12]].is_some() {
                    12
                } else {
                    hash.len()
                };
                result.push_str(&hash[..width]);
                result.push(' ');
                result.push_str(title);
                i += 5;
                if lines.get(i).is_some_and(|l| l.trim().is_empty())
                    && lines.get(i + 1).is_some_and(|l| l.starts_with("commit "))
                {
                    i += 1;
                }
                continue;
            }
            if let Some((tag, file)) = line.strip_prefix('\t').and_then(|v| v.split_once(':'))
                && let Some(code) = match tag {
                    "modified" => Some("M"),
                    "new file" => Some("A"),
                    "deleted" => Some("D"),
                    "renamed" => Some("R"),
                    _ => None,
                }
            {
                result.push_str(code);
                result.push(' ');
                result.push_str(file.trim_start_matches(' '));
                i += 1;
                continue;
            }
        }
        result.push_str(line);
        i += 1;
    }
    result
}

// Fold adjacent status entries with the same directory and state. Keep every
// basename in order. Quoted paths, renames and unusual names stay literal.
pub(super) fn status_paths(input: &str) -> Option<String> {
    if !input.starts_with("On branch ") && !input.starts_with("HEAD detached ") {
        return None;
    }
    fn split(line: &str) -> Option<(&str, &str)> {
        let (state, name) = line.trim_end_matches(['\r', '\n']).split_once(' ')?;
        if !matches!(state, "A" | "M" | "D")
            || name.contains(char::is_whitespace)
            || name.contains(['"', '\\', '[', ']'])
        {
            return None;
        }
        let (_, base) = name.rsplit_once('/')?;
        Some((&line[..state.len() + 1 + name.len() - base.len()], base))
    }
    let mut rows = input.split_inclusive('\n').peekable();
    let mut changed = false;
    let mut out = String::new();
    while let Some(line) = rows.next() {
        let Some((prefix, basename)) = split(line) else {
            out.push_str(line);
            continue;
        };
        let mut files = vec![basename];
        while let Some(&next) = rows.peek()
            && let Some((p, b)) = split(next)
            && p == prefix
        {
            files.push(b);
            rows.next();
        }
        if files.len() > 1 {
            changed = true;
            out.push_str(prefix);
            out.push('[');
            out.push_str(&files.join(" "));
            out.push_str("]\n");
        } else {
            out.push_str(line);
        }
    }
    changed.then_some(out)
}

// TypeScript's plain diagnostic format. Keep every location and code. Distinct
// messages, source excerpts, notes and unrecognized formats remain verbatim.
pub(super) fn diagnostic(line: &str) -> Option<(&str, &str)> {
    let (file, tail) = line.split_once("): error TS")?;
    let (_, loc) = file.rsplit_once('(')?;
    let (row, col) = loc.split_once(',')?;
    if ![row, col]
        .iter()
        .all(|v| !v.is_empty() && v.bytes().all(|c| c.is_ascii_digit()))
    {
        return None;
    }
    let (code, _) = tail.split_once(": ")?;
    if code.is_empty() || !code.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let split = file.len() + 1;
    Some((&line[..split], &line[split..]))
}

// Compress locations only after every row and column has been checked.
fn row_step(locations: &[&str]) -> Option<i64> {
    if locations.len() < 6 {
        return None;
    }
    let at = |s: &str| {
        let (row, col) = s.strip_prefix('(')?.strip_suffix(')')?.split_once(',')?;
        if row.starts_with('0') || row.len() > 16 {
            return None;
        }
        Some((row.parse::<i64>().ok()?, col.parse::<u32>().ok()?))
    };
    let (mut prev, column) = at(locations[0])?;
    let delta = at(locations[1])?.0 - prev;
    for location in &locations[1..] {
        let (row, col) = at(location)?;
        if col != column || row - prev != delta {
            return None;
        }
        prev = row;
    }
    (delta != 0).then_some(delta)
}

fn search_view(lines: &[&str]) -> Option<String> {
    let mut previous = "";
    let mut output = String::new();
    for line in lines {
        let (file, suffix) = line.split_once(':')?;
        let (n, _) = suffix.split_once(':')?;
        if file.is_empty() || n.is_empty() || !n.bytes().all(|c| c.is_ascii_digit()) {
            return None;
        }
        // Keep the complete file:line:message for a diagnostic. One warning
        // must not disable grouping of all unrelated matches.
        if crate::policy::sensitive(line) {
            output.push_str(line);
            previous = "";
            continue;
        }
        if file != previous {
            output.push_str(file);
            output.push_str(":\n");
            previous = file;
        }
        output.push_str("  ");
        output.push_str(suffix);
    }
    Some(output)
}

pub(super) fn render(plain: &str, kind: Kind) -> Option<String> {
    if matches!(kind, Kind::Infra | Kind::Ml) {
        return progress::render(plain, kind);
    }
    let lines = plain.split_inclusive('\n').collect::<Vec<_>>();
    if kind == Kind::Search {
        return search_view(&lines);
    }
    if kind == Kind::Git {
        return Some(git_view(&lines));
    }
    if lines.iter().any(|line| {
        patch(line)
            && !(kind == Kind::Tests
                && ["--- PASS: ", "--- FAIL: ", "--- SKIP: "]
                    .iter()
                    .any(|p| line.trim_start().starts_with(p)))
    }) {
        return None;
    }
    // Structured output and progress control sequences should not be rewritten.
    let first = plain.trim_start();
    let text_header = first.starts_with("[INFO]")
        || (kind == Kind::Tests && first.starts_with("[ RUN      ] "))
        || (kind == Kind::Build && lines.first().is_some_and(|s| toolchains::build(s.trim())));
    if first.starts_with(['{', '[']) && !text_header {
        return None;
    }
    let build_output = matches!(kind, Kind::Tests | Kind::Build | Kind::Lint);
    if build_output && let Some(view) = buildlog::maven(plain) {
        return Some(view);
    }
    let gradle = build_output && buildlog::gradle(plain);
    let mut i = 0;
    let mut result = String::new();
    while i < lines.len() {
        if gradle && let Some(msg) = buildlog::instrumentation(lines[i]) {
            result.push_str("status ");
            result.push_str(msg);
            i += 1;
            continue;
        }
        if gradle && buildlog::gradle_cached(lines[i]) {
            let start = i;
            i += 1;
            while i < lines.len() && buildlog::gradle_cached(lines[i]) {
                i += 1;
            }
            if i - start >= 3 {
                result.push_str(&format!("[{} routine tasks]\n", i - start));
            } else {
                for task in &lines[start..i] {
                    result.push_str(task);
                }
            }
            continue;
        }
        if kind == Kind::Tests
            && let Some((next, count)) = toolchains::success_run(&lines, i)
        {
            result.push_str(&format!("[{count} passing tests]\n"));
            i = next;
            continue;
        }
        let start = i;
        let line = lines[i];
        if routine(line, kind) {
            i += 1;
            while i < lines.len() && routine(lines[i], kind) {
                i += 1;
            }
            if i - start >= 3 {
                let label = if kind == Kind::Tests {
                    "passing tests"
                } else {
                    "routine build entries"
                };
                result.push_str(&format!("[{} {label}]\n", i - start));
            } else {
                for l in &lines[start..i] {
                    result.push_str(l);
                }
            }
            continue;
        }
        if kind == Kind::Lint
            && let Some((_path, message)) = diagnostic(line)
        {
            while i < lines.len() && diagnostic(lines[i]).is_some_and(|(_, m)| m == message) {
                i += 1;
            }
            let mut group = start;
            while group < i {
                let (position, _) = diagnostic(lines[group])?;
                let (file, _) = position.rsplit_once('(')?;
                if group != start {
                    result.push_str(", ");
                }
                result.push_str(file);
                let mut locs = Vec::new();
                while group < i {
                    let loc = diagnostic(lines[group])?.0;
                    if loc.rsplit_once('(')?.0 != file {
                        break;
                    }
                    locs.push(&loc[file.len()..]);
                    group += 1;
                }
                if let Some(delta) = row_step(&locs) {
                    result.push_str(&format!(
                        "{}..{} [{} rows step {}]",
                        locs[0],
                        locs.last()?,
                        locs.len(),
                        delta
                    ));
                } else {
                    result.push_str(&locs.join(","));
                }
            }
            result.push_str(message);
            continue;
        }
        result.push_str(line);
        i += 1;
        if matches!(kind, Kind::Logs | Kind::Build | Kind::Lint) && !line.trim().is_empty() {
            while i < lines.len() && lines[i] == line {
                i += 1
            }
            if i - start >= 3 {
                result.push_str(&format!(
                    "[same line repeated {} more times]\n",
                    i - start - 1
                ));
            } else if i - start == 2 {
                result.push_str(line);
            }
        }
    }
    Some(result)
}
