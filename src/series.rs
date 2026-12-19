//! Fold an entire run only when each varying decimal field has an exact,
//! human-readable progression. Never interpolate or sample irregular fields.
use std::fmt::Write;
const FIELDS: usize = 8;
const MIN_RUN: usize = 8;

struct Row<'a> {
    segments: Vec<&'a str>,
    numbers: Vec<&'a str>,
}
impl<'a> Row<'a> {
    fn parse(mut rest: &'a str) -> Option<Self> {
        if rest.len() > 4096 || rest.contains(['{', '}']) {
            return None;
        }
        let mut segments = Vec::new();
        let mut numbers = Vec::new();
        while let Some(n) = rest.find(|c: char| c.is_ascii_digit()) {
            if numbers.len() == FIELDS {
                return None;
            }
            let (p, r) = rest.split_at(n);
            let len = r.bytes().take_while(u8::is_ascii_digit).count();
            if len > 18 {
                return None;
            }
            segments.push(p);
            numbers.push(&r[..len]);
            rest = &r[len..];
        }
        if numbers.is_empty() {
            return None;
        }
        segments.push(rest);
        Some(Self { segments, numbers })
    }
}

fn field(rows: &[Row], j: usize, out: &mut String) -> Option<bool> {
    let val = |i: usize| rows[i].numbers[j];
    let first = val(0);
    if (1..rows.len()).all(|i| val(i) == first) {
        out.push_str(first);
        return Some(false);
    }
    let number = |i: usize| val(i).parse::<i64>().ok();
    let mut previous = number(0)?;
    let d = number(1)? - previous;
    let mut fixed_width = true;
    let mut unpadded = true;
    let mut linear = d != 0;
    for i in 0..rows.len() {
        let new = number(i)?;
        fixed_width &= val(i).len() == first.len();
        unpadded &= val(i).len() == 1 || !val(i).starts_with('0');
        linear &= i == 0 || new - previous == d;
        previous = new;
    }
    if linear && (fixed_width || unpadded) {
        write!(out, "{{{first}..{} step {d}}}", val(rows.len() - 1)).ok()?;
        return Some(true);
    }
    // Exact cycle, including any partial final period. Check every position.
    for p in 2..=16.min(rows.len() / 2) {
        if (p..rows.len()).all(|i| val(i) == val(i % p)) {
            out.push_str("{cycle ");
            for i in 0..p {
                if i > 0 {
                    out.push(',')
                }
                out.push_str(val(i));
            }
            out.push('}');
            return Some(true);
        }
    }
    None
}

fn render(rows: &[Row]) -> Option<String> {
    let row = rows.first()?;
    let mut out = format!("[{} rows in order] ", rows.len());
    let mut changed = false;
    let (suffix, prefixes) = row.segments.split_last()?;
    for (j, prefix) in prefixes.iter().enumerate() {
        out.push_str(prefix);
        changed |= field(rows, j, &mut out)?;
    }
    out.push_str(suffix);
    changed.then_some(out)
}

// Caller decides which types of records may be compacted. The first and last
// examples stay literal, and the intervening template describes just the middle.
pub fn fold(input: &str, eligible: impl Fn(&str) -> bool) -> Option<String> {
    let mut lines = input.split_inclusive('\n').peekable();
    let mut result = String::new();
    let mut changed = false;
    while let Some(line) = lines.next() {
        let Some(row) = eligible(line).then(|| Row::parse(line)).flatten() else {
            result.push_str(line);
            continue;
        };
        let mut group = vec![row];
        let mut originals = vec![line];
        while let Some(&next) = lines.peek() {
            if !eligible(next) {
                break;
            }
            let Some(r) = Row::parse(next) else {
                break;
            };
            if r.segments != group[0].segments {
                break;
            }
            originals.push(next);
            group.push(r);
            lines.next();
        }
        if group.len() >= MIN_RUN
            && let Some(summary) = render(&group[1..group.len() - 1])
            && summary.len() < originals[1..group.len() - 1].iter().map(|s| s.len()).sum()
        {
            result.push_str(line);
            result.push_str(&summary);
            result.push_str(originals.last()?);
            changed = true;
        } else {
            for original in originals {
                result.push_str(original);
            }
        }
    }
    changed.then_some(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn progressions_are_exact() {
        let lines = (3..40)
            .map(|i| format!("x {i:03} y {} z {}\n", i % 3, 100 - 2 * i))
            .collect::<String>();
        let result = fold(&lines, |_| true).unwrap();
        assert!(
            result.contains(
                "[35 rows in order] x {004..038 step 1} y {cycle 1,2,0} z {92..24 step -2}"
            )
        );
        for anomaly in ["0109", "103", "001", "1000000000000000000000"] {
            let raw = lines.replace("x 019", &format!("x {anomaly}"));
            let result = fold(&raw, |_| true).unwrap_or(raw);
            assert!(result.lines().any(|l| l == format!("x {anomaly} y 1 z 62")));
        }
    }
}
