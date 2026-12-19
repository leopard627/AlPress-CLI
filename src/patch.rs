//! A read-only patch view. Work on a complete file at a time. Hunk grammar,
//! not the first three characters, distinguishes path headers from edits.
use super::index;
use std::{
    collections::{HashMap, HashSet},
    fmt::Write,
};

fn start(line: &str) -> Option<(&str, bool)> {
    if let Some(p) = line.strip_prefix("diff --git ") {
        return Some((p, false));
    }
    line.strip_prefix("diff --cc ")
        .or_else(|| line.strip_prefix("diff --combined "))
        .map(|p| (p, true))
}

// Equal halves handle spaces and --no-prefix without splitting on whitespace.
// Never remove a path component just because it happens to be named a or b.
fn path(pair: &str) -> &str {
    let n = pair.len() / 2;
    if pair.len().is_multiple_of(2) || pair.as_bytes()[n] != b' ' {
        return pair;
    }
    let (a, b) = (&pair[..n], &pair[n + 1..]);
    if a == b {
        return a;
    }
    for (x, y) in [
        ("a/", "b/"),
        ("i/", "w/"),
        ("c/", "w/"),
        ("c/", "i/"),
        ("1/", "2/"),
    ] {
        if let Some(v) = a.strip_prefix(x)
            && b.strip_prefix(y) == Some(v)
        {
            return v;
        }
        if let Some(v) = a.strip_prefix('"').and_then(|s| s.strip_prefix(x))
            && b.strip_prefix('"').and_then(|s| s.strip_prefix(y)) == Some(v)
        {
            // Keep the complete quoted name rather than decoding escapes.
            return b;
        }
    }
    pair
}
fn range(s: &str, sign: char) -> Option<(u32, u32)> {
    let s = s.strip_prefix(sign)?;
    let (start, len) = s.split_once(',').unwrap_or((s, "1"));
    Some((start.parse().ok()?, len.parse().ok()?))
}
fn hunk(lines: &[&str], out: &mut String, combined: bool, conflict: bool) -> Option<()> {
    let head = *lines.first()?;
    let n = head.bytes().take_while(|b| *b == b'@').count();
    if !(2..=16).contains(&n) || combined != (n > 2) {
        return None;
    }
    let (coords, _) = head[n..].split_once(&head[..n])?;
    let mut fields = coords.split_ascii_whitespace();
    let old = (1..n)
        .map(|_| range(fields.next()?, '-'))
        .collect::<Option<Vec<_>>>()?;
    let new = range(fields.next()?, '+')?;
    if fields.next().is_some() {
        return None;
    }
    let mut before = 0u32;
    let mut after = 0u32;
    let mut edit = false;
    let mut first = true;
    if combined {
        writeln!(out, "{head}").ok()?;
    }
    for &line in &lines[1..] {
        if line == r"\ No newline at end of file" {
            out.push_str("\\ no EOL\n");
            continue;
        }
        if combined {
            let columns = line.get(..n - 1)?;
            if !columns.bytes().all(|v| b"+- ".contains(&v)) {
                return None;
            }
            if !columns.trim().is_empty() {
                edit = true;
            }
            writeln!(out, "{line}").ok()?;
            continue;
        }
        let sign = *line.as_bytes().first()?;
        if sign == b' ' && (line.contains("[-") || line.contains("{+")) {
            return None;
        }
        if sign == b' ' && !conflict && !crate::policy::sensitive(line) {
            first = true;
        } else {
            if first {
                let left = old[0].0.checked_add(before)?;
                let right = new.0.checked_add(after)?;
                if left == right {
                    writeln!(out, "@{left}").ok()?;
                } else {
                    writeln!(out, "@{left}>{right}").ok()?;
                }
                first = false;
            }
            writeln!(out, "{line}").ok()?;
        }
        match sign {
            b' ' => {
                before += 1;
                after += 1;
            }
            b'-' => {
                before += 1;
                edit = true;
            }
            b'+' => {
                after += 1;
                edit = true;
            }
            _ => return None,
        }
    }
    (edit && (combined || before == old[0].1 && after == new.1)).then_some(())
}

fn describe(lines: &[&str], pair: &str, combined: bool) -> Option<(String, String)> {
    let mut title = if combined {
        format!("merge {pair}")
    } else {
        path(pair).to_owned()
    };
    let mut body = String::new();
    let mut i = 0;
    let mut has_paths = false;
    let mut has_edits = false;
    let mut action = false;
    let conflict = lines
        .iter()
        .any(|l| l.starts_with("+<<<<<<<") || l.starts_with(" <<<<<<<"));
    while let Some(&line) = lines.get(i) {
        if index(line) {
            i += 1;
            continue;
        }
        if let Some(left) = line.strip_prefix("--- ") {
            let right = lines.get(i + 1)?.strip_prefix("+++ ")?;
            if has_paths
                || (!action
                    && !combined
                    && format!(
                        "{} {}",
                        left.trim_end_matches('\t'),
                        right.trim_end_matches('\t')
                    ) != pair)
            {
                return None;
            }
            has_paths = true;
            i += 2;
            continue;
        }
        if line.starts_with("@@") {
            if !has_paths {
                return None;
            }
            let end = lines[i + 1..]
                .iter()
                .position(|v| v.starts_with("@@") || v.starts_with("Submodule "))
                .map_or(lines.len(), |j| i + j + 1);
            hunk(&lines[i..end], &mut body, combined, conflict)?;
            has_edits = true;
            i = end;
            continue;
        }
        if line.starts_with("Binary files ") && line.ends_with(" differ") {
            body.push_str("binary\n");
        } else if let Some(mode) = line.strip_prefix("new file mode ") {
            action = true;
            writeln!(body, "new {mode}").ok()?;
        } else if let Some(mode) = line.strip_prefix("deleted file mode ") {
            action = true;
            writeln!(body, "deleted {mode}").ok()?;
        } else if let Some(from) = line
            .strip_prefix("rename from ")
            .or_else(|| line.strip_prefix("copy from "))
        {
            let op = line.split_once(' ')?.0;
            let to = lines.get(i + 1)?.strip_prefix(&format!("{op} to "))?;
            if from.is_empty() || to.is_empty() {
                return None;
            }
            title = format!("{op} {from} -> {to}");
            action = true;
            i += 1;
        } else if let Some(percent) = line.strip_prefix("similarity index ") {
            writeln!(body, "{percent}").ok()?;
        } else if line.starts_with("old mode ")
            || line.starts_with("new mode ")
            || line.starts_with("Submodule ")
            || line.starts_with("  > ")
            || line.starts_with("  < ")
        {
            writeln!(body, "{line}").ok()?;
        } else {
            return None;
        }
        i += 1;
    }
    (!body.is_empty() && has_paths == has_edits).then_some((title, body))
}

pub(super) fn compact(text: &str) -> Option<String> {
    let lines = text
        .trim_start_matches('\u{feff}')
        .lines()
        .collect::<Vec<_>>();
    let mut out = String::new();
    let mut i = 0;
    let mut files = Vec::new();
    let mut distinct = HashSet::new();
    let mut share = true;
    let mut pending = false;
    while let Some(&line) = lines.get(i) {
        if let Some(name) = line.strip_prefix("* Unmerged path ") {
            // Git's unmerged notice prints raw paths, even embedded newlines.
            // Do not parse a second line as part of the following hunk.
            i += 1;
            let mut raw_path = name.to_owned();
            while let Some(&extra) = lines.get(i) {
                if start(extra).is_some() || extra.starts_with("* Unmerged path ") {
                    break;
                }
                if extra.starts_with(['+', '-', '@']) {
                    return None;
                }
                raw_path.push('\n');
                raw_path.push_str(extra);
                i += 1;
            }
            if let Some((pair, false)) = lines.get(i).and_then(|l| start(l))
                && path(pair) == raw_path
            {
                // Mark the next file explicitly instead of repeating its name.
                pending = true;
            } else {
                writeln!(out, "unmerged {raw_path:?}").ok()?;
            }
            continue;
        }
        if i == 0 && matches!(line.len(), 40 | 64) && line.bytes().all(|b| b.is_ascii_hexdigit()) {
            writeln!(out, "{line}").ok()?;
            i += 1;
            continue;
        }
        let (pair, combined) = start(line)?;
        if pair.is_empty() {
            return None;
        }
        let first = i + 1;
        i = first;
        while i < lines.len()
            && start(lines[i]).is_none()
            && !lines[i].starts_with("* Unmerged path ")
        {
            i += 1;
        }
        let (title, body) = describe(&lines[first..i], pair, combined)?;
        share &= distinct.insert(title.clone());
        files.push((
            if pending {
                format!("unmerged {title}")
            } else {
                title
            },
            body,
        ));
        pending = false;
    }
    if files.is_empty() {
        return None;
    }
    // Coalesce identical views only for distinct files. Keep their names
    // explicit. Repeated edits inside one file are never deduplicated.
    let mut seen = HashMap::new();
    let mut groups: Vec<(Vec<&str>, &str)> = Vec::new();
    for (name, body) in &files {
        if share && let Some(&id) = seen.get(body) {
            let g: &mut (Vec<&str>, &str) = groups.get_mut(id)?;
            g.0.push(name);
        } else {
            seen.insert(body, groups.len());
            groups.push((vec![name], body));
        }
    }
    for (names, body) in groups {
        let common = if names.len() > 1 {
            ["merge ", "unmerged "]
                .into_iter()
                .find(|prefix| names.iter().all(|name| name.starts_with(prefix)))
                .unwrap_or("")
        } else {
            ""
        };
        if names.len() > 1 {
            writeln!(out, "{}{} files:", common, names.len()).ok()?;
        }
        if names.len() == 1
            && !body.starts_with("@@")
            && let Some(location) = body.strip_prefix('@')
        {
            write!(out, "{}:{location}", names[0]).ok()?;
        } else {
            for name in names {
                writeln!(out, "{}", &name[common.len()..]).ok()?;
            }
            out.push_str(body);
        }
    }
    Some(out)
}
