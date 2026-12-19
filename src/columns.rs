//! Factor repeated source syntax in search matches without truncating the tail.
//! Split values only at syntax boundaries, never inside an identifier.
use crate::{Kind, policy::sensitive};
use std::fmt::Write;

struct Match<'a> {
    number: &'a str,
    words: Vec<&'a str>,
    gaps: Vec<&'a str>,
}
impl<'a> Match<'a> {
    fn read(line: &'a str, kind: Kind) -> Option<Self> {
        let text = line.trim_end_matches(['\r', '\n']);
        let (number, mut rest) = match kind {
            Kind::Search => {
                let (n, msg) = text.strip_prefix("  ")?.split_once(':')?;
                if n.is_empty() || !n.bytes().all(|b| b.is_ascii_digit()) {
                    return None;
                }
                (n, msg)
            }
            Kind::Logs => {
                // A data line must announce a low severity. Never parse bare
                // stack text or command output as a log entry.
                let has_level = text.split_ascii_whitespace().take(3).any(|part| {
                    matches!(
                        part,
                        "INFO" | "[INFO]" | "DEBUG" | "[DEBUG]" | "TRACE" | "[TRACE]"
                    )
                });
                if !has_level {
                    return None;
                }
                ("", text)
            }
            _ => return None,
        };
        if rest.len() > 2048 || rest.contains(['⟨', '⟩']) || sensitive(rest) {
            return None;
        }
        let mut words = Vec::new();
        let mut gaps = Vec::new();
        let word = |c: char| c.is_alphanumeric() || matches!(c, '_' | '$' | '-');
        while let Some(start) = rest.find(word) {
            if words.len() == 24 {
                return None;
            }
            gaps.push(&rest[..start]);
            let tail = &rest[start..];
            let end = tail.find(|c| !word(c)).unwrap_or(tail.len());
            words.push(&tail[..end]);
            rest = &tail[end..];
        }
        if words.len() < 2 {
            return None;
        }
        gaps.push(rest);
        Some(Self {
            number,
            words,
            gaps,
        })
    }
}

fn table(rows: &[Match]) -> Option<String> {
    if rows.len() < 6 {
        return None;
    }
    let first = &rows[0];
    let mut varying = Vec::new();
    let mut body = if first.number.is_empty() {
        format!("[{} log rows", rows.len())
    } else {
        String::from("  [line")
    };
    let mut form = String::new();
    for (j, &field) in first.words.iter().enumerate() {
        form.push_str(first.gaps[j]);
        if rows.iter().all(|r| r.words[j] == field) {
            form.push_str(field);
        } else {
            // A periodic field need not be repeated alongside every irregular
            // value. Require three full periods and validate even the tail.
            if !first.number.is_empty()
                && rows.len() >= 36
                && let Some(period) = (2..=16.min(rows.len() / 3)).find(|&p| {
                    rows[p..]
                        .iter()
                        .enumerate()
                        .all(|(i, r)| r.words[j] == rows[i % p].words[j])
                })
            {
                form.push_str("⟨cycle ");
                for (i, r) in rows[..period].iter().enumerate() {
                    if i != 0 {
                        form.push(',');
                    }
                    form.push_str(r.words[j]);
                }
                form.push('⟩');
                continue;
            }
            if varying.len() >= 5 {
                return None;
            }
            varying.push(j);
            let id = varying.len();
            if first.number.is_empty() || first.gaps.iter().any(|g| g.contains(['{', '}'])) {
                write!(form, "⟨{id}⟩").ok()?;
                if !first.number.is_empty() {
                    write!(body, " ⟨{id}⟩").ok()?;
                }
            } else {
                let key = char::from(b'A' + id as u8 - 1);
                write!(form, "{{{key}}}").ok()?;
                write!(body, " {key}").ok()?;
            }
        }
    }
    if varying.is_empty() {
        if first.number.is_empty() {
            return None;
        }
        writeln!(body, "] {form}{}", first.gaps.last()?).ok()?;
        for (i, row) in rows.iter().enumerate() {
            if i > 0 {
                body.push(',');
            }
            body.push_str(row.number);
        }
        body.push('\n');
        return Some(body);
    }
    if first.number.is_empty() {
        // Repeated English words may each be a single model token. Require a
        // margin for the original header, table label and each numbered slot
        // within this group. Never borrow savings across a warning boundary.
        let repeated = (rows.len() - 1) * (first.words.len() - varying.len());
        let overhead = 28 + 8 * varying.len() + rows.len();
        if repeated <= overhead {
            return None;
        }
    }
    writeln!(body, "] {form}{}", first.gaps.last()?).ok()?;
    for row in rows {
        body.push_str(row.number);
        for (idx, &j) in varying.iter().enumerate() {
            if idx != 0 || !row.number.is_empty() {
                body.push(' ');
            }
            body.push_str(row.words[j]);
        }
        body.push('\n');
    }
    Some(body)
}

pub fn compact(input: &str, kind: Kind) -> Option<String> {
    let mut changed = false;
    let mut result = String::new();
    let mut lines = input.split_inclusive('\n').peekable();
    while let Some(line) = lines.next() {
        let Some(m) = Match::read(line, kind) else {
            result.push_str(line);
            continue;
        };
        let mut group = vec![m];
        let mut original = vec![line];
        while let Some(&next) = lines.peek()
            && let Some(r) = Match::read(next, kind)
            && r.gaps == group[0].gaps
        {
            group.push(r);
            original.push(next);
            lines.next();
        }
        if let Some(compact) = table(&group)
            && compact.len() < original.iter().map(|s| s.len()).sum()
        {
            changed = true;
            result.push_str(&compact);
        } else {
            for s in original {
                result.push_str(s);
            }
        }
    }
    changed.then_some(result)
}

/// Reuse a complete sequence of numbered matches across files. Check the
/// whole block for equality, not a digest or just the first line.
pub(super) fn shared(input: &str) -> Option<String> {
    use std::collections::HashSet;
    let mut seen = HashSet::new();
    let mut blocks = Vec::new();
    let mut it = input.split_inclusive('\n').peekable();
    let mut offset = 0;
    while let Some(header) = it.next() {
        let name = header.strip_suffix(":\n")?;
        if name.is_empty() || name.starts_with(' ') || name.contains(':') || !seen.insert(name) {
            return None;
        }
        let mut bytes = 0;
        offset += header.len();
        while let Some(&row) = it.peek()
            && row.starts_with("  ")
        {
            let (n, _) = row[2..].split_once(':')?;
            if n.is_empty() || !n.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            bytes += row.len();
            it.next();
        }
        if bytes == 0 {
            return None;
        }
        blocks.push((name, &input[offset..offset + bytes]));
        offset += bytes;
    }
    if !blocks.windows(2).any(|b| b[0].1 == b[1].1)
        || blocks.iter().any(|(_, rows)| sensitive(rows))
    {
        return None;
    }
    let mut out = String::new();
    let mut i = 0;
    let mut changed = false;
    while i < blocks.len() {
        let first = i;
        i += 1;
        while i < blocks.len() && blocks[first].1 == blocks[i].1 {
            i += 1;
        }
        if i - first > 1 {
            changed = true;
            writeln!(out, "[same hits in {} files]", i - first).ok()?;
        }
        for (path, _) in &blocks[first..i] {
            writeln!(out, "{path}:").ok()?;
        }
        let data = blocks[first].1;
        if let Some(table) = compact(data, Kind::Search) {
            out.push_str(&table);
        } else {
            out.push_str(data);
        }
    }
    changed.then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn short_groups_pay_their_own_header_cost() {
        let part = (0..9)
            .map(|n| format!("INFO worker {n:04} completed part {} on queue\n", n % 7))
            .collect::<String>();
        let text = format!("{part}ERROR job stopped\nCaused by: full queue\n{part}");
        assert!(compact(&text, Kind::Logs).is_none());
        let larger = part.repeat(4);
        let rendered = compact(&larger, Kind::Logs).unwrap();
        assert_eq!(rendered.matches("⟨1⟩").count(), 1);
        assert!(rendered.contains("\n0000 0\n"));
    }
    #[test]
    fn keeps_values_and_irregular_locations() {
        let text = (3..60)
            .map(|i| {
                format!(
                    "  {}:let value_{} = read_item(\"사건_{}\");\n",
                    i * i,
                    i,
                    61 - i
                )
            })
            .collect::<String>();
        let text = text + "  5000:ERROR case_493\n";
        let compact = compact(&text, Kind::Search).unwrap();
        assert!(compact.contains("let {A} = read_item(\"{B}\");"));
        for i in 3..60 {
            assert!(compact.contains(&format!("{} value_{i} 사건_{}\n", i * i, 61 - i)))
        }
        assert!(compact.ends_with("  5000:ERROR case_493\n"));
    }
}
