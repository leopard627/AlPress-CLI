//! Only shorten recognized build metadata. Keep third-party output and
//! diagnostic rows intact, including indentation in stack traces.
use crate::policy::sensitive;
use std::fmt::Write;

pub(super) fn maven(input: &str) -> Option<String> {
    if !input.trim_start().starts_with("[INFO] ")
        || !input.lines().any(|s| {
            matches!(
                s.trim_end(),
                "[INFO] BUILD SUCCESS" | "[INFO] BUILD FAILURE"
            )
        })
        || !(input.contains("[INFO] Scanning for projects...") || input.contains("[INFO] --- "))
    {
        return None;
    }
    let mut out = String::with_capacity(input.len());
    for row in input.split_inclusive('\n') {
        let s = row.trim_end();
        if s == "[INFO]" {
            continue;
        }
        let Some(info) = s.strip_prefix("[INFO] ") else {
            out.push_str(row);
            continue;
        };
        if info.starts_with("BUILD ") || sensitive(info) {
            out.push_str(row);
            continue;
        }
        if info.len() >= 8 && info.bytes().all(|b| b == b'-') {
            continue;
        }
        // Keep plugin coordinates, versions, execution and module together.
        let mut value = info;
        if let Some(goal) = info
            .strip_prefix("--- ")
            .and_then(|x| x.strip_suffix(" ---"))
            && goal.contains(" @ ")
            && goal.contains(':')
        {
            value = goal;
        } else if info.starts_with("----") && info.ends_with("----") {
            let middle = info.trim_matches('-');
            if (middle.starts_with("< ") && middle.ends_with(" >"))
                || (middle.starts_with("[ ") && middle.ends_with(" ]"))
            {
                value = middle;
            }
        }
        if let Some((label, tail)) = value.rsplit_once("    [")
            && tail.ends_with(']')
            && tail
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"/-]".contains(&b))
        {
            writeln!(out, "{} [{tail}", label.trim_end()).ok()?;
        } else {
            writeln!(out, "{value}").ok()?;
        }
    }
    Some(out)
}

pub(super) fn gradle(input: &str) -> bool {
    input.contains("> Task :")
        && input
            .lines()
            .any(|s| s.starts_with("BUILD SUCCESSFUL in ") || s.starts_with("BUILD FAILED in "))
}

pub(super) fn gradle_cached(line: &str) -> bool {
    let Some((name, state)) = line
        .trim_end()
        .strip_prefix("> Task :")
        .and_then(|s| s.rsplit_once(' '))
    else {
        return false;
    };
    matches!(state, "UP-TO-DATE" | "FROM-CACHE" | "NO-SOURCE")
        && !name.is_empty()
        && !name.contains(char::is_whitespace)
        && !sensitive(name)
}

// Android instrumentation includes arbitrary plugin output. Never shorten
// the stream itself, the status codes, or anything except known fields.
pub(super) fn instrumentation(line: &str) -> Option<&str> {
    let pair = line.strip_prefix("INSTRUMENTATION_STATUS: ")?;
    let (field, value) = pair.split_once('=')?;
    (matches!(field, "class" | "current" | "id" | "numtests" | "test")
        && !value.trim().is_empty()
        && !sensitive(value))
    .then_some(pair)
}

pub(crate) fn ctest(input: &str) -> bool {
    input.trim_start().starts_with("Test project ")
        && input.contains(" tests failed out of ")
        && input.contains("Total Test time (real)")
}

/// A completed CTest run can have many interleaved starts. Abbreviate only
/// unique start/result pairs. Repeated test IDs, retries, nested runs and
/// unfinished tests keep their framing.
pub(crate) fn ctest_view(input: &str) -> Option<String> {
    use std::collections::HashMap;
    if !ctest(input)
        || input
            .lines()
            .filter(|s| s.starts_with("Test project "))
            .count()
            != 1
        || input
            .lines()
            .filter(|s| s.contains(" tests failed out of "))
            .count()
            != 1
    {
        return None;
    }

    fn start(line: &str) -> Option<(&str, &str)> {
        let (id, name) = line
            .trim()
            .strip_prefix("Start ")?
            .trim_start()
            .split_once(": ")?;
        (!name.is_empty() && id.parse::<u32>().is_ok()).then_some((id, name))
    }

    fn result(line: &str) -> Option<(&str, &str)> {
        let (counter, row) = line.trim().split_once(" Test ")?;
        let (n, total) = counter.split_once('/')?;
        if !(1..=total.parse::<u32>().ok()?).contains(&n.parse().ok()?) {
            return None;
        }
        let (id, details) = row.trim_start().strip_prefix('#')?.split_once(": ")?;
        id.parse::<u32>().ok()?;
        let (name, state) = details.split_once(" ...")?;
        let state = state.trim_start_matches('.').trim_start();
        (state.starts_with("***") || state.starts_with("Passed ")).then_some((id, name))
    }

    let mut pending = HashMap::new();
    let mut occurrences = HashMap::new();
    let rows: Vec<_> = input.split_inclusive('\n').collect();
    let mut skip = vec![false; rows.len()];
    for (i, line) in rows.iter().enumerate() {
        if let Some((id, name)) = start(line) {
            *occurrences.entry(id).or_insert(0) += 1;
            pending.insert(id, (i, name));
        } else if let Some((id, name)) = result(line) {
            *occurrences.entry(id).or_insert(0) += 1;
            if let Some((at, expected)) = pending.remove(id)
                && expected == name
                && !sensitive(name)
            {
                skip[at] = true;
            }
        }
    }
    let mut out = String::new();
    let mut i = 0;
    while i < rows.len() {
        let line = rows[i];
        i += 1;
        if skip[i - 1] && start(line).is_some_and(|(id, _)| occurrences[&id] == 2) {
            continue;
        }
        out.push_str(line);
        if line.trim() == "Looked in the following places:" {
            // Some generators check each configuration twice. Retain each
            // path, its order, and the multiplicity of every identical pair.
            let mut end = i;
            while end + 1 < rows.len()
                && rows[end] == rows[end + 1]
                && !rows[end].trim().is_empty()
                && !rows[end].trim_end().contains(char::is_whitespace)
                && !sensitive(rows[end])
            {
                end += 2;
            }
            if end - i >= 6 {
                out.push_str("[each path twice]\n");
                for path in rows[i..end].iter().step_by(2) {
                    out.push_str(path);
                }
                i = end;
            }
        }
    }
    (out.len() < input.len()).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::ctest_view;

    #[test]
    fn concurrent_cases_keep_each_result_and_ambiguous_start() {
        let source = "Test project demo\n Start 3: red\n Start 4: blue\n Start 5: pending\n Start 6: mismatch\n 1/4 Test #4: blue .... Passed 0.01 sec\n 2/4 Test #3: red ....***Failed 0.04 sec\nERROR red.cpp:5\n 3/4 Test #6: another .... Passed 0.03 sec\n50% tests passed, 2 tests failed out of 4\nTotal Test time (real) = 0.2 sec\n";
        let view = ctest_view(source).unwrap();
        assert!(!view.contains("Start 3:") && !view.contains("Start 4:"));
        for needle in [
            "Start 5: pending",
            "Start 6: mismatch",
            "#4: blue",
            "#3: red",
            "ERROR red.cpp:5",
            "2 tests failed",
        ] {
            assert!(view.contains(needle));
        }
        assert!(ctest_view(&source.replace("ERROR", "Test project nested\nERROR")).is_none());
        assert!(ctest_view(&source.replace("Total Test time (real)", "interrupted")).is_none());
    }

    #[test]
    fn preserve_retry_and_unmatched_paths() {
        let source = "Test project builds\n Start 1: retry\n1/2 Test #1: retry ...***Failed 0.01 sec\n Start 1: retry\n Test #1: retry ... Passed 0.01 sec\nLooked in the following places:\napp\napp\nbin/app\nbin/app\nlib/app\nlib/app\nother\nERROR abort\n100% tests passed, 0 tests failed out of 2\nTotal Test time (real) = 0.1 sec\n";
        let view = ctest_view(source).unwrap();
        assert_eq!(view.matches("Start 1: retry").count(), 2);
        assert!(view.contains("[each path twice]\napp\nbin/app\nlib/app\nother\nERROR abort"));
    }
}
