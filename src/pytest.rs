//! Recognize a complete terminal report, not arbitrary lines that look like
//! assertions. A test's captured output is a separate channel.
use super::{heading, internal_source, py_frame, runner_frame};
use std::fmt::Write;

fn footer(line: &str) -> Option<&str> {
    let line = heading(line, '=').unwrap_or(line);
    let (result, timing) = line.rsplit_once(" in ")?;
    let secs = timing.strip_suffix('s')?.parse::<f64>().ok()?;
    if !secs.is_finite()
        || !result.split(", ").all(|field| {
            field.split_once(' ').is_some_and(|(n, v)| {
                n.parse::<usize>().is_ok()
                    && matches!(
                        v,
                        "passed"
                            | "failed"
                            | "warning"
                            | "warnings"
                            | "error"
                            | "errors"
                            | "skipped"
                            | "xpassed"
                            | "xfailed"
                            | "deselected"
                            | "rerun"
                            | "reruns"
                    )
            })
        })
    {
        return None;
    }
    Some(result)
}

fn frame(line: &str) -> Option<(&str, &str)> {
    let (path, tail) = line.rsplit_once(".py:")?;
    let width = tail.bytes().take_while(u8::is_ascii_digit).count();
    if width == 0 || path.is_empty() {
        return None;
    }
    let rest = &tail[width..];
    if !rest.is_empty() && !rest.starts_with(':') {
        return None;
    }
    Some((
        &line[..path.len() + 4 + width],
        rest.trim_start_matches(':').trim(),
    ))
}

fn progress(line: &str) -> bool {
    line.split_once("  ").is_some_and(|(symbols, bar)| {
        !symbols.is_empty()
            && symbols.bytes().all(|c| b".FExXs".contains(&c))
            && bar.trim() == "[100%]"
    })
}
fn divider(s: &str) -> bool {
    s.len() > 8 && s.bytes().all(|b| b"_ ".contains(&b))
}
#[derive(PartialEq)]
enum Section {
    Intro,
    Problem,
    Captured,
    Other,
}

pub(super) fn compact(text: &str) -> Option<String> {
    use Section::*;
    let lines = text.trim_end().lines().collect::<Vec<_>>();
    let (last, lines) = lines.split_last()?;
    let counts = footer(last)?;
    let mut state = Intro;
    let mut out = String::new();
    let mut has_location = false;
    let mut case = "";
    let mut diagnostic = false;
    let mut last_detail = None;
    let mut has_issue = false;
    let mut trace = false;
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];
        let s = line.trim();
        i += 1;
        if s.is_empty() || state == Intro && progress(line) {
            continue;
        }
        if let Some(section) = heading(line, '=') {
            trace = false;
            match section {
                "FAILURES" | "ERRORS" => {
                    has_issue = true;
                    state = Problem;
                    continue;
                }
                "test session starts" => continue,
                "short test summary info" | "warnings summary" => {
                    state = Other;
                    continue;
                }
                _ => {
                    state = Other;
                    writeln!(out, "{section}").ok()?;
                    continue;
                }
            }
        }
        if let Some(name) = heading(line, '_')
            && (state == Problem || state == Captured)
        {
            if !case.is_empty() && !diagnostic {
                return None;
            }
            diagnostic = false;
            last_detail = None;
            state = Problem;
            trace = false;
            case = name;
            writeln!(out, "{case}").ok()?;
            continue;
        }
        if let Some(channel) = heading(line, '-').and_then(|s| s.strip_prefix("Captured ")) {
            state = Captured;
            writeln!(out, "{}:", channel.strip_suffix(" call").unwrap_or(channel)).ok()?;
            continue;
        }
        if state == Captured {
            writeln!(out, "{line}").ok()?;
            continue;
        }
        if state == Other
            && line == "-- Docs: https://docs.pytest.org/en/stable/how-to/capture-warnings.html"
        {
            continue;
        }
        if state == Intro && super::super::filters::passing(line) {
            continue;
        }
        if state != Problem {
            writeln!(out, "{s}").ok()?;
            continue;
        }
        if line == "Traceback (most recent call last):" {
            trace = true;
            continue;
        }
        if trace && runner_frame(line) {
            let mut next = i;
            while next < lines.len()
                && internal_source(lines[next])
                && !lines[next].contains(".py:")
            {
                next += 1;
            }
            if next < lines.len() && py_frame(lines[next]) {
                i = next;
                continue;
            }
        }
        if py_frame(line) {
            has_location = true;
            writeln!(out, "{s}").ok()?;
            continue;
        }
        if let Some(message) = line
            .strip_prefix('E')
            .filter(|v| v.starts_with(char::is_whitespace))
        {
            let value = message.trim();
            if !value.is_empty() {
                writeln!(out, "{value}").ok()?;
                last_detail = Some(value);
                diagnostic = true;
            }
            continue;
        }
        if trace {
            if !line.starts_with(' ') {
                diagnostic = true;
            }
            if line.starts_with(' ')
                && !s.contains(".py:")
                && (s.bytes().all(|c| b"^~ ".contains(&c))
                    || s.starts_with("raise ")
                    || s.starts_with("assert "))
            {
                continue;
            }
            writeln!(out, "{s}").ok()?;
            continue;
        }
        if !line.starts_with([' ', '>'])
            && let Some((site, detail)) = frame(s)
        {
            has_location = true;
            if last_detail.take() == Some(detail)
                || detail.starts_with("in ")
                || detail.is_empty()
                || (diagnostic && detail.ends_with("Error") && !detail.contains(' '))
            {
                writeln!(out, "{site}").ok()?;
            } else {
                writeln!(out, "{s}").ok()?;
                diagnostic = true;
            }
            continue;
        }
        if let Some(msg) = heading(line, '!') {
            writeln!(out, "{msg}").ok()?;
            continue;
        }
        if !case.is_empty()
            && !s.contains(".py:")
            && !s.to_ascii_lowercase().contains("warning")
            && !s.to_ascii_lowercase().contains("caused by")
            && (line.starts_with("    ")
                || line.starts_with("> ")
                || line.starts_with("<frozen importlib.")
                || divider(line))
        {
            // Omit echoed source only in a named pytest case. The expanded
            // diagnostic is recorded independently and is required below.
            continue;
        }
        writeln!(out, "{s}").ok()?;
    }
    if !(has_issue && has_location && diagnostic) {
        return None;
    }
    writeln!(out, "{counts}").ok()?;
    Some(out)
}
