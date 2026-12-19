//! Optional first-pass index. Keep names and locations visible even for
//! high-entropy results. Only the caller can opt into omitting string bodies.
use crate::policy::sensitive;
use std::fmt::Write;

/// Recognize a complete, single-line declaration with a simple string literal.
/// No expressions, escaping, template strings, comments or trailing source.
fn declaration(line: &str) -> Option<(&str, &str, &str)> {
    let (number, code) = line.strip_prefix("  ")?.split_once(':')?;
    if number.is_empty() || !number.bytes().all(|b| b.is_ascii_digit()) || sensitive(code) {
        return None;
    }
    let (lhs, rhs) = code.trim().split_once(" = ")?;
    let (kind, name) = lhs.rsplit_once(' ')?;
    if !matches!(
        kind,
        "const" | "let" | "var" | "export const" | "export let" | "export var"
    ) || !name.starts_with(|ch: char| ch.is_alphabetic() || matches!(ch, '_' | '$'))
        || !name
            .chars()
            .all(|ch| ch.is_alphanumeric() || matches!(ch, '_' | '$'))
    {
        return None;
    }
    let literal = rhs.strip_suffix(';').unwrap_or(rhs);
    let quote = literal.chars().next()?;
    if !matches!(quote, '"' | '\'') {
        return None;
    }
    let body = literal.strip_prefix(quote)?.strip_suffix(quote)?;
    if body.is_empty() || body.contains([quote, '\\']) || body.contains(char::is_control) {
        return None;
    }
    Some((kind, number, name))
}

/// Consume file-scoped rows produced by search_view. A diagnostic, another
/// file or any different syntax ends the group. Keep nonmatching rows verbatim.
pub(super) fn symbols(input: &str) -> Option<String> {
    let mut text = String::new();
    let mut changed = false;
    let mut offset = 0;
    let mut lines = input.split_inclusive('\n').peekable();
    while let Some(line) = lines.next() {
        let Some((kind, n, name)) = declaration(line) else {
            text.push_str(line);
            offset += line.len();
            continue;
        };
        let start = text.len();
        writeln!(text, "[{kind} names only]").ok()?;
        writeln!(text, "{n} {name}").ok()?;
        let mut size = line.len();
        let mut count = 1;
        while let Some(&row) = lines.peek()
            && let Some((next, number, symbol)) = declaration(row)
            && next == kind
        {
            writeln!(text, "{number} {symbol}").ok()?;
            size += row.len();
            lines.next();
            count += 1;
        }
        if count < 8 || text.len() - start >= size {
            text.truncate(start);
            text.push_str(&input[offset..offset + size]);
        } else {
            changed = true;
        }
        offset += size;
    }
    changed.then_some(text)
}

/// Only remove the short IDs if the input consists entirely of unambiguous
/// records with one subject line each. Merges and multi-line bodies fall back.
pub(super) fn subjects(raw: &str, basic: &str) -> Option<String> {
    let mut source = raw.lines().peekable();
    let mut output = String::from("[subjects only]\n");
    let mut count = 0;
    for row in basic.lines().filter(|row| !row.is_empty()) {
        let hash = source.next()?.strip_prefix("commit ")?;
        let (short, title) = row.split_once(' ')?;
        if !matches!(hash.len(), 40 | 64)
            || !hash.bytes().all(|c| c.is_ascii_hexdigit())
            || !matches!(short.len(), 7 | 12)
            || !hash.starts_with(short)
            || !source.next()?.starts_with("Author: ")
            || !source.next()?.starts_with("Date: ")
            || !source.next()?.is_empty()
            || title.trim().is_empty()
            || source.next()?.strip_prefix("    ")? != title
        {
            return None;
        }
        if source.peek() == Some(&"") {
            source.next();
        }
        writeln!(output, "{title}").ok()?;
        count += 1;
    }
    (source.next().is_none() && count >= 4).then_some(output)
}
