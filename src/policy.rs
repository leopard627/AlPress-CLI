//! Selection policy shared by native callers. Proposals may be lossy review
//! views. The caller must retain the original for exact replay.
use crate::{
    Keywords, MAX_OUTPUT_BYTES,
    filters::{self, Kind},
    series,
};
use std::collections::HashSet;

pub(super) fn sensitive(line: &str) -> bool {
    static DIAGNOSTICS: Keywords = Keywords::new(&[
        "warn",
        "error",
        "fail",
        "panic",
        "exception",
        "traceback",
        "fatal",
        "skipped",
        "ignored",
        "timeout",
        "assert",
        "expected",
        "caused by",
        "root cause",
        "denied",
        "오류",
        "실패",
        "경고",
        "원인",
    ]);
    DIAGNOSTICS.matches(line)
}

fn patch_record(s: &str) -> bool {
    s.starts_with(['+', '-']) || s.starts_with("@@") || s.starts_with("diff --git ")
}

// Check hunk records in order with multiplicity. For human diagnostics the same
// message may occur several times. Repeated locations are handled in render().
fn preserves(source: &str, proposal: &str, kind: Kind) -> bool {
    if kind == Kind::Git
        && source.lines().any(|l| l.starts_with("diff --git "))
        && !source
            .lines()
            .filter(|l| patch_record(l))
            .eq(proposal.lines().filter(|l| patch_record(l)))
    {
        return false;
    }
    let mut required = HashSet::new();
    for line in source.lines() {
        if !sensitive(line) {
            continue;
        }
        if kind == Kind::Lint
            && let Some((_, msg)) = filters::diagnostic(line)
        {
            required.insert(msg);
        } else {
            required.insert(line.trim());
        }
    }
    if required.is_empty() {
        return true;
    }
    for line in proposal.lines() {
        let trimmed = line.trim();
        required.remove(trimmed);
        match kind {
            Kind::Lint => {
                if let Some(offset) = line.find(": error TS") {
                    required.remove(&line[offset..]);
                }
            }
            Kind::Git => {
                if let Some((id, title)) = trimmed.split_once(' ')
                    && matches!(id.len(), 7 | 8 | 12 | 40 | 64)
                    && id.bytes().all(|b| b.is_ascii_hexdigit())
                {
                    required.remove(title);
                }
            }
            _ => {}
        }
    }
    required.is_empty()
}

fn supports_series(kind: Kind, line: &str) -> bool {
    if matches!(kind, Kind::Infra | Kind::Ml) {
        return filters::progress::numeric(line, kind);
    }
    if sensitive(line) {
        return false;
    }
    match kind {
        Kind::Logs => [
            "INFO ", "DEBUG ", "TRACE ", "[INFO] ", "[DEBUG] ", "[TRACE] ",
        ]
        .iter()
        .any(|s| line.trim_start().starts_with(s)),
        // CTest may include large numbered debug streams inside one failure.
        // Exclude the test framing and runner metadata from numeric folding.
        Kind::Tests => {
            line.starts_with(char::is_alphabetic)
                && !line.contains("Test #")
                && !["Start ", "Test project ", "Total Test time"]
                    .iter()
                    .any(|prefix| line.starts_with(prefix))
        }
        Kind::Git => ["M ", "A ", "D "].iter().any(|s| line.starts_with(s)),
        Kind::Search => {
            line.starts_with("  ")
                && line
                    .trim_start()
                    .as_bytes()
                    .first()
                    .is_some_and(u8::is_ascii_digit)
        }
        _ => false,
    }
}

// Lightweight proxy for ranking proposals only. This is not a model tokenizer.
// Account for whitespace, punctuation and numbers separately from text bytes.
fn cost(text: &str) -> usize {
    let mut score = 0;
    let (mut class, mut run) = (0, 0);
    let mut repeated = None;
    let mut span = 0;
    for b in text.bytes() {
        // BPE tokenizers commonly merge long rulers and padding. Counting
        // each character made test banners appear much costlier than they are.
        if matches!(b, b'=' | b'_' | b'-' | b' ' | b'.' | b'*') {
            if repeated != Some(b) {
                span = 0;
            }
            repeated = Some(b);
            if span == 0 {
                score += 1;
            }
            span = (span + 1) % 64;
            class = 0;
            continue;
        }
        repeated = None;
        let next = if b.is_ascii_digit() {
            3
        } else if b.is_ascii_alphabetic() || b >= 128 {
            4
        } else {
            1
        };
        if next != class || run == next {
            class = next;
            run = 0;
        }
        if run == 0 {
            score += 1;
        }
        run += 1;
    }
    score
}

/// Return a validated review body or None to keep the input. Reserves space
/// for a local original marker. No shell, model, storage or network operations.
pub fn plan_output(data: &[u8], kind: Kind) -> Option<String> {
    plan_with_focus(data, kind, None)
}

/// Keep every literal match visible, including rows otherwise hidden in a
/// passing-test count or a numeric series. Only an explicit caller supplies it.
pub fn plan_with_focus(data: &[u8], kind: Kind, focus: Option<&str>) -> Option<String> {
    plan(data, kind, focus, false)
}

/// Request a symbol or commit-subject index. This may hide assigned values
/// and commit IDs. Keep the source for exact recovery.
pub fn plan_outline(data: &[u8], kind: Kind, focus: Option<&str>) -> Option<String> {
    plan(data, kind, focus, true)
}

fn plan(data: &[u8], kind: Kind, focus: Option<&str>, outline: bool) -> Option<String> {
    if focus.is_some_and(|term| term.is_empty() || term.len() > 1024 || term.contains(['\n', '\r']))
    {
        return None;
    }
    const HEADER: &str = "[alpress original 01234567890123456789]\n";
    if data.len() < 64 || data.len() > MAX_OUTPUT_BYTES {
        return None;
    }
    let raw = std::str::from_utf8(data).ok()?;
    if raw.contains('\0') || raw.bytes().filter(|&b| b == b'\n').count() >= 80_000 {
        return None;
    }
    let mut plain = filters::strip_sgr(raw)?;
    let kind = if kind == Kind::Auto {
        filters::progress::infer(&plain)?
    } else {
        kind
    };
    if plain.contains('\r') {
        let normalized = plain.replace("\r\n", "\n");
        if normalized.contains('\r') {
            if !matches!(kind, Kind::Infra | Kind::Ml) {
                return None;
            }
            plain = filters::progress::normalize(&normalized, kind)?.into();
        }
    }
    // Porcelain or inline word diffs do not obey the line-based patch grammar.
    if kind == Kind::Git
        && plain.contains("diff --git ")
        && (plain.contains("[-")
            || plain.contains("{+")
            || plain.lines().any(|s| s == "~" || s == "GIT binary patch"))
    {
        return None;
    }
    let prepared = crate::review::prepare(&plain, kind);
    let basic = filters::render(&prepared, kind)?;
    let folded = (matches!(
        kind,
        Kind::Search | Kind::Logs | Kind::Git | Kind::Infra | Kind::Ml
    ) || (kind == Kind::Tests && filters::buildlog::ctest(&basic)))
    .then(|| series::fold(&basic, |l| supports_series(kind, l)))
    .flatten();
    let grouped = (kind == Kind::Git)
        .then(|| filters::status_paths(&basic))
        .flatten();
    // Columns can also factor the irregular rows around an exact numeric run.
    // A series header is a barrier; do not tokenize the original run twice.
    let columns = matches!(kind, Kind::Search | Kind::Logs)
        .then(|| crate::columns::compact(folded.as_deref().unwrap_or(&basic), kind))
        .flatten();
    let shared = (kind == Kind::Search)
        .then(|| crate::columns::shared(&basic))
        .flatten();
    let index = match kind {
        Kind::Search if outline => crate::outline::symbols(&basic),
        Kind::Git if outline => crate::outline::subjects(&plain, &basic),
        _ => None,
    };
    let test_summary = (kind == Kind::Tests)
        .then(|| filters::buildlog::ctest_view(folded.as_deref().unwrap_or(&basic)))
        .flatten();
    let mut proposals = Vec::with_capacity(7);
    let budget = cost(raw);
    let overhead = cost(HEADER) + 1;
    for mut body in folded
        .into_iter()
        .chain(grouped)
        .chain(columns)
        .chain(shared)
        .chain(index)
        .chain(test_summary)
        .chain(std::iter::once(basic))
    {
        if let Some(term) = focus {
            let seen = body.lines().collect::<HashSet<_>>();
            let mut extra = String::new();
            for (i, row) in plain.lines().enumerate() {
                if row.contains(term) && !seen.contains(row) {
                    if extra.is_empty() {
                        extra.push_str("\n[matched source lines]\n");
                    }
                    extra.push_str(&format!("{}: {}\n", i + 1, row));
                }
            }
            body.push_str(&extra);
        }
        if body.is_empty() || body.len() + HEADER.len() >= data.len() {
            continue;
        }
        let score = cost(&body) + overhead;
        if score < budget {
            proposals.push((score, body));
        }
    }
    // Preserve tie order and try the smallest candidate first. Most inputs
    // then need just one complete check of the source and its diagnostics.
    proposals.sort_by_key(|(score, _)| *score);
    proposals
        .into_iter()
        .map(|(_, body)| body)
        .find(|body| preserves(&prepared, body, kind))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn indexed_literals_match_ascii_fold_even_at_unicode_boundaries() {
        const LITERALS: &[&str] = &[
            "error",
            "err",
            "ERRATA",
            "에러",
            "실패",
            "fatal",
            "fact",
            "caused by",
        ];
        let words = Keywords::new(LITERALS);
        for w in LITERALS {
            for n in 0..=w.chars().count() {
                let part = w.chars().take(n).collect::<String>();
                for text in [
                    part.clone(),
                    format!("한글 {}🚚", part.to_ascii_uppercase()),
                    format!("\u{05}2{part}"),
                ] {
                    assert_eq!(
                        words.matches(&text),
                        LITERALS
                            .iter()
                            .any(|v| text.to_ascii_lowercase().contains(&v.to_ascii_lowercase()))
                    );
                }
            }
        }
        assert!(sensitive("job #2: CaUsEd By: timeout"));
        assert!(sensitive("진행도 99%경고"));
        assert!(!sensitive("result OK"));
    }
    #[test]
    fn never_sacrifice_a_cause_or_a_change() {
        assert!(!preserves(
            "ERROR x\nCaused by: network\n",
            "ERROR x\n",
            Kind::Logs
        ));
        assert!(!preserves(
            "diff --git a/a b/a\n+x\n+x\n",
            "diff --git a/a b/a\n+x\n",
            Kind::Git
        ));
        assert!(!preserves("오류 원인 9\n", "ok", Kind::Logs));
    }
}
