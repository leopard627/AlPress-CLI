//! Format-aware reduction before generic ranking. Only discard recognized
//! framework scaffolding. Unknown lines, including diagnostics, stay literal.
use crate::{Kind, policy::sensitive};
use std::{borrow::Cow, collections::HashSet, fmt::Write};

#[path = "patch.rs"]
mod patch;
#[path = "pytest.rs"]
mod pytest;

pub(super) fn prepare(text: &str, kind: Kind) -> Cow<'_, str> {
    match kind {
        Kind::Build if text.contains(" Compiling ") || text.contains(" Emitting module ") => {
            if let Some(short) = swift_diagnostics(text) {
                return Cow::Owned(short);
            }
        }
        Kind::Tests if text.contains("[INFO] Tests run: ") => {
            if let Some(short) = surefire(text) {
                return Cow::Owned(short);
            }
        }
        Kind::Tests
            if !text.trim_start().starts_with(['{', '['])
                && !text.lines().any(|l| l.starts_with("diff --git ")) =>
        {
            if let Some(s) = cargo(text) {
                return Cow::Owned(s);
            }
            if let Some(s) = pytest::compact(text).or_else(|| python(text)) {
                return Cow::Owned(s);
            }
        }
        Kind::Git
            if text.contains("diff --git ")
                || text.contains("diff --cc ")
                || text.contains("diff --combined ") =>
        {
            return Cow::Owned(patch::compact(text).unwrap_or_else(|| diff(text)));
        }
        _ => {}
    }
    Cow::Borrowed(text)
}

// Swift's batch driver can repeat a complete compiler diagnostic for each
// primary input. Only reuse a byte-identical block, never a matching prefix.
fn swift_diagnostics(text: &str) -> Option<String> {
    let lines = text.split_inclusive('\n').collect::<Vec<_>>();
    let mut known = std::collections::HashMap::new();
    let mut result = String::new();
    let mut i = 0;
    let mut changed = false;
    while let Some(&line) = lines.get(i) {
        if !line.contains(".swift:")
            || !(line.contains(": error: ") || line.contains(": warning: "))
        {
            result.push_str(line);
            i += 1;
            continue;
        }
        let start = i;
        i += 1;
        while i < lines.len()
            && lines[i]
                .split_once('|')
                .is_some_and(|(num, _)| num.trim().is_empty() || num.trim().parse::<u32>().is_ok())
        {
            i += 1;
        }
        let block = &lines[start..i];
        if let Some(first) = known.get(block) {
            writeln!(result, "[same diagnostic as line {first}]").ok()?;
            changed = true;
        } else {
            known.insert(block, start + 1);
            result.extend(block.iter().copied());
        }
    }
    changed.then_some(result)
}

fn surefire(text: &str) -> Option<String> {
    let mut result = String::new();
    let mut lines = text.split_inclusive('\n').peekable();
    let mut changed = false;
    while let Some(row) = lines.next() {
        if let Some(suite) = row.trim_end().strip_prefix("[INFO] Running ")
            && !suite.is_empty()
            && !sensitive(suite)
            && let Some(counts) = lines
                .peek()
                .and_then(|line| line.trim_end().strip_prefix("[INFO] Tests run: "))
            && let Some((count, tail)) =
                counts.split_once(", Failures: 0, Errors: 0, Skipped: 0, Time elapsed: ")
            && let Ok(count) = count.parse::<u32>()
            && let Some((time, owner)) = tail.split_once(" s -- in ")
            && owner == suite
            && time.parse::<f64>().is_ok_and(f64::is_finite)
        {
            lines.next();
            writeln!(result, "{suite} {count} passed {time}s").ok()?;
            changed = true;
        } else {
            result.push_str(row);
        }
    }
    changed.then_some(result)
}

fn test_result(line: &str) -> Option<String> {
    let (state, counts) = line.strip_prefix("test result: ")?.split_once(". ")?;
    if !matches!(state, "ok" | "FAILED") {
        return None;
    }
    let mut result = String::new();
    let mut fields = counts.split("; ");
    for label in ["passed", "failed", "ignored", "measured", "filtered out"] {
        let (n, word) = fields.next()?.split_once(' ')?;
        if word != label || !n.bytes().all(|c| c.is_ascii_digit()) {
            return None;
        }
        let count = n.parse::<u64>().ok()?;
        if (label == "failed" && (state == "ok") != (count == 0)) || count > 1_000_000_000 {
            return None;
        }
        if count != 0 || label == "passed" {
            write!(result, " {n} {word}").ok()?;
        }
    }
    let duration = fields
        .next()?
        .strip_prefix("finished in ")?
        .strip_suffix('s')?;
    if fields.next().is_some() || !duration.parse::<f64>().ok()?.is_finite() {
        return None;
    }
    if duration != "0.00" {
        write!(result, " ({duration}s)").ok()?;
    }
    Some(result.trim_start().to_owned())
}

fn panic_location(line: &str) -> Option<(&str, &str)> {
    let (name, rest) = line.strip_prefix("thread '")?.split_once("' ")?;
    let rest = if let Some(pid) = rest.strip_prefix('(') {
        let (id, rest) = pid.split_once(") ")?;
        id.parse::<u64>().ok()?;
        rest
    } else {
        rest
    };
    let site = rest.strip_prefix("panicked at ")?;
    (!site.is_empty()).then_some((name, site))
}

fn cargo(text: &str) -> Option<String> {
    if !text.contains("test result: ") {
        return None;
    }
    let mut out = String::new();
    let mut start = 0;
    let mut changed = false;
    // Finish a suite only at a well-formed libtest footer. Unfinished and
    // malformed suites keep their original lines.
    for (end, fragment) in text.match_indices("test result: ") {
        if end != 0 && text.as_bytes()[end - 1] != b'\n' {
            continue;
        }
        let rest = &text[end + fragment.len()..];
        let after = end + fragment.len() + rest.find('\n').unwrap_or(rest.len());
        let Some(summary) = test_result(text[end..after].trim_end()) else {
            continue;
        };
        let body = &text[start..end];
        let failed = body
            .lines()
            .filter_map(|line| line.strip_prefix("test ")?.strip_suffix(" ... FAILED"))
            .collect::<HashSet<_>>();
        let panics = body
            .lines()
            .filter_map(panic_location)
            .filter(|(name, _)| failed.contains(name))
            .map(|(name, _)| name)
            .collect::<HashSet<_>>();
        let mut details = false;
        for line in body.lines() {
            if line == "failures:" && !failed.is_empty() {
                details = true;
                continue;
            }
            if line.trim().is_empty() {
                continue;
            }
            if !details
                && (line
                    .strip_prefix("running ")
                    .and_then(|l| l.split_once(' '))
                    .is_some_and(|(n, s)| {
                        n.parse::<usize>().is_ok() && matches!(s, "test" | "tests")
                    })
                    || line.starts_with("test ") && line.ends_with(" ... ok") && !sensitive(line))
            {
                continue;
            }
            if !details
                && line
                    .strip_prefix("test ")
                    .and_then(|s| s.strip_suffix(" ... FAILED"))
                    .is_some_and(|name| panics.contains(name))
            {
                continue;
            }
            if details
                && let Some((name, site)) = panic_location(line)
                && panics.contains(name)
            {
                writeln!(out, "{name} panic {site}").ok()?;
                continue;
            }
            if details
                && (line
                    .strip_prefix("    ")
                    .is_some_and(|name| failed.contains(name))
                    || failed.len() == 1
                        && line
                            .strip_prefix("---- ")
                            .and_then(|v| v.strip_suffix(" stdout ----"))
                            .is_some_and(|name| failed.contains(name)))
            {
                continue;
            }
            if details
                && line
                    == "note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace"
            {
                continue;
            }
            writeln!(out, "{line}").ok()?;
        }
        writeln!(out, "{summary}").ok()?;
        changed = true;
        start = (after + 1).min(text.len());
    }
    out.push_str(&text[start..]);
    changed.then_some(out)
}

fn heading(line: &str, decorator: char) -> Option<&str> {
    let left = line.trim_start_matches(decorator);
    let right = left.trim_end_matches(decorator);
    if line.len() - left.len() < 3
        || left.len() - right.len() < 3
        || !right.starts_with(' ')
        || !right.ends_with(' ')
    {
        return None;
    }
    Some(right.trim())
}

fn py_frame(line: &str) -> bool {
    line.starts_with("  File \"") && line.contains("\", line ")
}
fn runner_frame(line: &str) -> bool {
    py_frame(line)
        && (line.contains("/site-packages/_pytest/") || line.contains("/site-packages/pluggy/"))
}

// Forwarding an existing exception through pytest/pluggy machinery is
// different from constructing one. Keep custom messages, warnings, terminal
// frames, and every frame outside those two libraries.
fn internal_source(line: &str) -> bool {
    if !line.starts_with("    ") {
        return false;
    }
    let statement = line.trim();
    !sensitive(statement)
        || matches!(statement, "raise exception" | "raise exc" | "raise")
        || statement
            .strip_suffix(".throw(exception)")
            .is_some_and(|receiver| {
                !receiver.is_empty()
                    && receiver
                        .chars()
                        .all(|c| c.is_alphanumeric() || matches!(c, '_' | '.'))
            })
}

fn python(text: &str) -> Option<String> {
    let headers = [
        "FAILURES",
        "ERRORS",
        "warnings summary",
        "short test summary info",
        "test session starts",
    ];
    if !text
        .lines()
        .any(|l| heading(l, '=').is_some_and(|m| headers.contains(&m)))
    {
        return None;
    }
    let lines = text.lines().collect::<Vec<_>>();
    let mut result = String::new();
    let mut i = 0;
    let mut captured = false;
    let mut last_type = None;
    let mut traceback = false;
    while i < lines.len() {
        let line = lines[i];
        if let Some(title) = heading(line, '=')
            && (headers.contains(&title)
                || (title.contains(" in ")
                    && title.chars().next().is_some_and(|c| c.is_ascii_digit())))
        {
            captured = false;
            traceback = false;
            last_type = Some(title);
            if !matches!(title, "test session starts" | "short test summary info") {
                writeln!(result, "{title}").ok()?;
            }
        } else if let Some(title) = heading(line, '-')
            && title.starts_with("Captured ")
        {
            captured = true;
            writeln!(result, "{title}").ok()?;
        } else if captured {
            writeln!(result, "{line}").ok()?;
        } else if let Some(title) = heading(line, '_')
            && last_type.is_some()
        {
            writeln!(result, "{title}").ok()?;
        } else if line == "Traceback (most recent call last):" {
            traceback = true;
            writeln!(result, "{line}").ok()?;
        } else if traceback && runner_frame(line) {
            // Reduce only a run with an actual following frame. The innermost
            // frame always remains visible, including a pytest/pluggy fault.
            let mut j = i;
            let mut hidden = 0;
            while j < lines.len() && runner_frame(lines[j]) {
                let mut next = j + 1;
                while next < lines.len() && internal_source(lines[next]) {
                    next += 1;
                }
                if next == lines.len() || !py_frame(lines[next]) {
                    break;
                }
                hidden += 1;
                j = next;
            }
            if hidden > 0 {
                writeln!(result, "[{hidden} pytest frames]").ok()?;
                i = j;
                continue;
            }
            writeln!(result, "{line}").ok()?;
        } else if !line.trim().is_empty() {
            if !line.starts_with(' ') {
                traceback = false;
            }
            let progress = line.split_once("  ").is_some_and(|(s, t)| {
                !s.is_empty() && s.bytes().all(|b| b".FExXs".contains(&b)) && t.trim() == "[100%]"
            });
            if progress
                || line == "-- Docs: https://docs.pytest.org/en/stable/how-to/capture-warnings.html"
            {
                i += 1;
                continue;
            }
            writeln!(result, "{line}").ok()?;
        }
        i += 1;
    }
    Some(result)
}

fn index(line: &str) -> bool {
    let Some(rest) = line.strip_prefix("index ") else {
        return false;
    };
    let mut words = rest.split_whitespace();
    let Some((before, after)) = words.next().and_then(|w| w.split_once("..")) else {
        return false;
    };
    let oid =
        |part: &str| (4..=64).contains(&part.len()) && part.bytes().all(|b| b.is_ascii_hexdigit());
    if !oid(after) || !before.split(',').all(oid) {
        return false;
    }
    matches!(words.next(), None | Some("100644" | "100755")) && words.next().is_none()
}

fn diff(text: &str) -> String {
    let mut result = String::new();
    let mut lines = text.split_inclusive('\n').peekable();
    let mut header = None;
    while let Some(line) = lines.next() {
        if let Some(pair) = line.strip_prefix("diff --git ") {
            header = Some(pair.trim_end_matches(['\r', '\n']));
        } else if line.starts_with("diff --cc ") || line.starts_with("diff --combined ") {
            header = Some("");
        } else if let Some(pair) = header {
            if line.starts_with("@@") {
                header = None;
            } else if index(line.trim_end()) {
                continue;
            } else if let Some(before) = line.strip_prefix("--- ")
                && let Some(after) = lines.peek().and_then(|line| line.strip_prefix("+++ "))
                && !pair.is_empty()
                && pair
                    .strip_prefix(before.trim_end())
                    .and_then(|s| s.strip_prefix(' '))
                    == Some(after.trim_end())
            {
                // A duplicate file preamble is only valid before the first
                // hunk. Later --- or +++ prefixes may be actual source edits.
                lines.next();
                header = None;
                continue;
            }
        }
        result.push_str(line);
    }
    result
}
