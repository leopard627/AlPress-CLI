//! Bounded progress streams. Every non-progress record is a barrier, including
//! diagnostics, plans, metrics, layer digests and model configuration.
use super::Kind;
use crate::{Keywords, policy::sensitive};
use std::fmt::Write;

pub(super) fn detect(exe: &str, args: &[&str]) -> Option<Kind> {
    use Kind::*;
    if args.iter().any(|s| {
        s.starts_with("--query")
            || s.starts_with("--debug")
            || s.starts_with("-out=")
            || s.starts_with("-loop")
            || s.starts_with("--loop")
            || s.starts_with("--secret")
            || s.starts_with("--password")
            || s.starts_with("--auth")
            || s.starts_with("--account-key")
            || s.starts_with("--sas-token")
            || s.starts_with("-l=")
            || s.starts_with("--progress=rawjson")
            || matches!(
                *s,
                "-l" | "-lms"
                    | "-c"
                    | "--stream"
                    | "-d"
                    | "--detach"
                    | "--watch"
                    | "--quiet"
                    | "--no-progress"
            )
    }) {
        return None;
    }
    match (exe, args) {
        ("docker" | "podman", ["build" | "pull" | "push", ..])
        | ("docker" | "podman", ["image", "build" | "pull" | "push", ..])
        | ("buildctl", ["build", ..])
        | ("nerdctl", ["build" | "pull" | "push", ..])
        | ("helm", ["dependency", "build" | "update", ..])
        | ("gcloud", ["storage", "cp" | "rsync", ..])
        | ("az", ["acr", "import", ..])
        | ("docker" | "podman", ["compose", "pull" | "build", ..])
        | ("docker", ["buildx", "build", ..])
        | ("docker-compose", ["pull" | "build", ..])
        | ("terraform" | "tofu", ["plan" | "validate" | "init", ..])
        | (
            "apt" | "apt-get" | "dnf" | "yum" | "brew" | "pip" | "pip3" | "npm" | "pnpm" | "yarn",
            ["install" | "ci" | "add", ..],
        )
        | ("python3" | "python", ["-m", "pip", "install", ..])
        | ("aws", ["s3", "sync" | "cp" | "mv", ..])
        | ("az", ["acr", "build", ..])
        | (
            "az",
            [
                "storage",
                "blob",
                "upload" | "upload-batch" | "download" | "download-batch",
                ..,
            ],
        )
        | ("gcloud", ["builds", "submit", ..]) => Some(Infra),
        ("nvidia-smi", [])
        | ("ollama", ["pull", ..])
        | ("hf" | "huggingface-cli", ["download", ..])
        | ("llama-bench", [] | ["-m", _, ..])
        | ("nvcc", ["--compile" | "-dc", ..]) => Some(Ml),
        ("trtexec", _) if !args.iter().any(|s| s.starts_with("--export")) => Some(Ml),
        _ => None,
    }
}
fn protected(s: &str) -> bool {
    if sensitive(s) {
        return true;
    }
    static WORDS: Keywords = Keywords::new(&[
        "oom",
        "out of memory",
        "outofmemory",
        "destroy",
        "replace",
        "delete",
        "deprecated",
        "unable",
        "unauthorized",
        "rejected",
        "forbidden",
        "throttle",
        "retry",
        "cancel",
        "not found",
        "not authorized",
        "insufficient",
        "no space",
        "not permitted",
        "does not exist",
        "nan ",
        "security:",
        "unhealthy",
        "interrupt",
        "disconnect",
        "mismatch",
        "aborted",
        "invalid",
        "rollback",
        "rate limit",
        "quotas",
        "critical",
        "corrupt",
        "exit code",
        "xid",
        "nan",
        "overflow",
        "cuda error",
        "loss=",
        "loss:",
        "learning_rate",
        "grad_norm",
        "perplexity",
        "tokens/s",
    ]);
    WORDS.matches(s)
}

fn secret(s: &str) -> bool {
    static WORDS: Keywords = Keywords::new(&[
        "authorization:",
        "bearer ",
        "secret_key",
        "secret_access",
        "client_secret",
        "token=",
        "credentials=",
        "accesskeyid",
        "x-goog-signature",
        "password=",
        "api_key",
        "access_token",
        "private key",
        "sharedaccesssignature",
        "&sig=",
        "x-amz-signature",
    ]);
    WORDS.matches(s)
}

fn percent(s: &str) -> bool {
    s.split_once('%').is_some_and(|(p, _)| {
        let last = p.rsplit(|c: char| !c.is_ascii_digit()).next().unwrap_or("");
        last.parse::<u8>().is_ok_and(|n| n <= 100)
    })
}

fn layer(s: &str) -> Option<(&str, &str)> {
    let (id, v) = s.split_once(": ")?;
    if !(6..=64).contains(&id.len()) || !id.bytes().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    Some((id, v))
}

// A key is a stable identifier plus an operation. Changing either starts
// another run. Never treat every line containing a percentage as progress.
fn key(line: &str, mode: Kind) -> Option<&str> {
    let s = line.trim();
    if s.len() > 2048 || protected(s) {
        return None;
    }
    if mode == Kind::Infra {
        if let Some((id, action)) = layer(s) {
            for v in ["Downloading ", "Extracting ", "Pushing "] {
                if let Some(bar) = action.strip_prefix(v)
                    && bar.trim_start().starts_with('[')
                    && bar.contains(']')
                {
                    return Some(&s[..id.len() + 2 + v.len()]);
                }
            }
        }
        if s.starts_with("Completed ")
            && s.contains(" with ")
            && s.ends_with(" remaining")
            && s.contains("/")
        {
            return Some("aws s3");
        }
        if (s.starts_with("Finished[") || s.starts_with("In Progress[") || s.starts_with("Alive["))
            && percent(s)
        {
            return Some("az transfer");
        }
        for marker in [
            ": Still creating...",
            ": Still modifying...",
            ": Still reading...",
        ] {
            if let Some((id, elapsed)) = s.split_once(marker)
                && elapsed.ends_with(" elapsed]")
            {
                return Some(&s[..id.len() + marker.len()]);
            }
        }
        if let Some((prefix, row)) = s.split_once(' ')
            && prefix.starts_with('#')
            && prefix[1..].parse::<u32>().is_ok()
            && row.starts_with("sha256:")
            && let Some((digest, progress)) = row.split_once(' ')
            && progress.contains('/')
            && !progress.contains("done")
            && !progress.contains("complete")
        {
            return Some(&s[..prefix.len() + 1 + digest.len()]);
        }
        if s.starts_with("(Reading database ... ") && percent(s) {
            return Some("dpkg");
        }
    }
    if mode == Kind::Ml {
        if let Some((name, bar)) = s.split_once(':')
            && ([
                "Loading checkpoint shards",
                "Loading safetensors checkpoint shards",
                "Fetching ",
                "Downloading shards",
                "Loading weights",
                "Loading model shards",
                "Loading model",
                "Processing prompts",
            ]
            .iter()
            .any(|p| name.starts_with(p))
                || name.ends_with(".safetensors")
                || name.ends_with(".gguf"))
            && percent(bar)
            && bar.contains('|')
        {
            return Some(name);
        }
        if s.starts_with("pulling ")
            && percent(s)
            && let Some(name) = s.split_whitespace().nth(1)
        {
            return Some(name);
        }
    }
    None
}

pub(crate) fn numeric(line: &str, kind: Kind) -> bool {
    let line = line.trim();
    let candidate = match kind {
        Kind::Ml => {
            [
                "load_tensors: layer ",
                "llm_load_tensors: layer ",
                "llama_model_loader: - tensor ",
                "ptxas info    : Used ",
            ]
            .iter()
            .any(|s| line.starts_with(s))
                || (line.starts_with('[') && line.contains("] Building CUDA object "))
        }
        Kind::Infra => {
            line.starts_with("Get:")
                || line.starts_with("Selecting previously unselected package ")
                || line.starts_with("Unpacking ")
                || line.starts_with("Setting up ")
        }
        _ => false,
    };
    candidate && !protected(line)
}

pub(crate) fn normalize(data: &str, mode: Kind) -> Option<String> {
    let mut out = String::new();
    let mut total = 0;
    for line in data.split_inclusive(['\n', '\r']) {
        total += 1;
        if total >= 80000 {
            return None;
        }
        if let Some(s) = line.strip_suffix('\r') {
            if !s.is_empty() {
                key(s, mode)?;
                out.push_str(s);
                out.push('\n');
            }
        } else {
            out.push_str(line);
        }
    }
    Some(out)
}

pub(crate) fn infer(input: &str) -> Option<Kind> {
    use Kind::*;
    if input.trim_start().starts_with('{') || secret(input) {
        return None;
    }
    let mut guess = None;
    for line in input.split(['\n', '\r']).take(256) {
        let s = line.trim();
        if s.is_empty() {
            continue;
        }
        let kind = if s.starts_with("diff --git ") || s.starts_with("diff --cc ") {
            Git
        } else if super::diagnostic(s).is_some() {
            Lint
        } else if s.starts_with("[ RUN      ] ")
            || s.starts_with("test result: ")
            || s.starts_with("=== RUN ")
            || s.starts_with("===")
                && ["FAILURES", "ERRORS", "test session starts"]
                    .iter()
                    .any(|k| s.contains(k))
            || s.starts_with("TAP version ")
            || s.starts_with("Test project ")
            || s.starts_with("Test Suite '")
            || super::passing(s)
            || super::toolchains::pass(s)
        {
            Tests
        } else if key(s, Ml).is_some()
            || numeric(s, Ml)
            || s.starts_with("llama_model_loader:")
            || s.starts_with("| NVIDIA-SMI")
        {
            Ml
        } else if key(s, Infra).is_some()
            || numeric(s, Infra)
            || package(s).is_some()
            || layer(s).is_some()
            || s.contains(": Refreshing state...")
        {
            Infra
        } else if [
            "INFO ", "DEBUG ", "TRACE ", "[INFO] ", "[DEBUG] ", "[TRACE] ",
        ]
        .iter()
        .any(|v| s.starts_with(v))
        {
            Logs
        } else if super::toolchains::build(s) {
            Build
        } else {
            continue;
        };
        if guess.is_some_and(|k| k != kind) {
            return None;
        }
        guess = Some(kind);
    }
    if guess.is_none()
        && input.lines().take(3).count() >= 3
        && input.lines().all(|l| {
            l.split_once(':').is_some_and(|(name, rest)| {
                name.contains(['.', '/'])
                    && rest
                        .split_once(':')
                        .is_some_and(|(n, _)| n.parse::<u64>().is_ok())
            })
        })
    {
        return Some(Search);
    }
    guess
}

fn refresh(s: &str) -> Option<(&str, &str)> {
    let (address, id) = s.split_once(": Refreshing state... [id=")?;
    let id = id.strip_suffix(']')?;
    if address.is_empty() || id.is_empty() || protected(s) {
        return None;
    }
    Some((address, id))
}

fn package(line: &str) -> Option<(&str, &str)> {
    for label in [
        "Setting up ",
        "Unpacking ",
        "Selecting previously unselected package ",
        "Preparing to unpack ",
        "Requirement already satisfied: ",
        "Collecting ",
        "==> Installing ",
        "Downloading ",
    ] {
        if let Some(item) = line.strip_prefix(label)
            && !item.is_empty()
            && !protected(line)
        {
            return Some((label.trim_end(), item));
        }
    }
    None
}

pub(super) fn render(data: &str, mode: Kind) -> Option<String> {
    if secret(data) || data.trim_start().starts_with('{') || data.trim_start().starts_with("[{") {
        return None;
    }
    let mut out = String::new();
    let lines = data.lines().collect::<Vec<_>>();
    let mut headings = std::collections::HashSet::new();
    let nvidia = mode == Kind::Ml && data.lines().any(|s| s.starts_with("| NVIDIA-SMI "));
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];
        // Remove duplicate separators and legends only. Every timestamp,
        // driver version, measurement, process and status remains literal.
        if nvidia
            && line.len() < 512
            && (line.starts_with('+')
                && line.len() >= 10
                && line.bytes().all(|c| b"+-=".contains(&c))
                || ["| GPU  Name ", "| Fan  Temp ", "| Processes:"]
                    .iter()
                    .any(|p| line.starts_with(p))
                    && !line.bytes().any(|c| c.is_ascii_digit())
                    && !protected(line))
            && !headings.insert(line)
        {
            i += 1;
            continue;
        }
        if mode == Kind::Infra
            && let Some((label, _)) = package(line)
        {
            let first = i;
            while i < lines.len() && package(lines[i]).is_some_and(|(a, _)| a == label) {
                i += 1;
            }
            if i - first >= 4 {
                writeln!(out, "{label}").ok()?;
                for row in &lines[first..i] {
                    writeln!(out, "{}", package(row)?.1).ok()?;
                }
            } else {
                for row in &lines[first..i] {
                    writeln!(out, "{row}").ok()?;
                }
            }
            continue;
        }
        if mode == Kind::Infra
            && let Some((addr, id)) = refresh(line)
        {
            let start = i;
            i += 1;
            let mark = out.len();
            writeln!(out, "Refreshing state [address id]\n{addr} {id}").ok()?;
            while let Some((addr, id)) = lines.get(i).and_then(|row| refresh(row)) {
                writeln!(out, "{addr} {id}").ok()?;
                i += 1;
            }
            if i - start < 3 {
                out.truncate(mark);
                for row in &lines[start..i] {
                    writeln!(out, "{row}").ok()?;
                }
            }
            continue;
        }
        if mode == Kind::Infra
            && let Some((_, state)) = layer(line)
            && matches!(
                state,
                "Already exists"
                    | "Pull complete"
                    | "Waiting"
                    | "Pulling fs layer"
                    | "Download complete"
            )
        {
            let start = i;
            while i < lines.len() && layer(lines[i]).is_some_and(|(_, s)| s == state) {
                i += 1;
            }
            if i - start >= 3 {
                write!(out, "{state}:").ok()?;
                for row in &lines[start..i] {
                    write!(out, " {}", layer(row)?.0).ok()?;
                }
                out.push('\n');
            } else {
                for row in &lines[start..i] {
                    writeln!(out, "{row}").ok()?;
                }
            }
            continue;
        }
        let start = i;
        i += 1;
        writeln!(out, "{line}").ok()?;
        if let Some(op) = key(line, mode) {
            while i < lines.len() && key(lines[i], mode) == Some(op) {
                i += 1;
            }
            if i - start > 2 {
                writeln!(out, "[{} progress updates]", i - start - 2).ok()?;
            }
            if i - start > 1 {
                writeln!(out, "{}", lines[i - 1]).ok()?;
            }
        }
    }
    Some(out)
}
