use super::{MAX_BYTES, history};
use alpress::{Kind, plan_outline, plan_with_focus};
use std::{
    env,
    ffi::OsString,
    io::{self, Read, Write},
    os::unix::process::{CommandExt, ExitStatusExt},
    process::{Command, ExitCode, Stdio},
};
const HELP: &str = "AlPress · offline Rust CLI
  alpress run [--outline] [--kind KIND] [--keep TEXT] -- PROGRAM [ARG ...]
  alpress detect -- PROGRAM [ARG ...]    show filter without running
  alpress pack KIND [--outline] [--keep TEXT] < output
  alpress original ID [FIRST LAST]    one-based inclusive lines
  alpress original ID --find TEXT     literal matches with one line of context
  alpress savings [--json]             estimates after rereads
  alpress clear                     remove this directory's saved originals
  alpress raw -- PROGRAM [ARG ...]
Kinds: auto, tests, build, lint, logs, git, search, infra, ml.
--outline may omit string values in search hits and IDs in Git history.
Use pack auto for recorded plain text. Only stdout is filtered. Filtered
Git output is for review only. Use raw for scripts, redirects or patches.
Compressed output leaves a plaintext original in ~/.alpress-output-v1 for 24 hours,
pruned on lookup, new content or inventory. Set ALPRESS_NO_STORE=1 for unfiltered passthrough.
Custom commands: ALPRESS_COMMANDS=\"tests=team check,build=team bundle\".\nAlPress runs offline. Programs launched by run or raw may use the network.";

fn pack(mut source: impl Read, kind: Kind, focus: Option<&str>, outline: bool) -> io::Result<()> {
    let mut out = io::stdout().lock();
    if env::var_os("ALPRESS_NO_STORE").is_some() {
        io::copy(&mut source, &mut out)?;
        return Ok(());
    }
    let mut data = Vec::new();
    source
        .by_ref()
        .take((MAX_BYTES + 1) as u64)
        .read_to_end(&mut data)?;
    if data.len() > MAX_BYTES {
        out.write_all(&data)?;
        io::copy(&mut source, &mut out)?;
        return Ok(());
    }
    let planner = if outline {
        plan_outline
    } else {
        plan_with_focus
    };
    if data.len() >= 64
        && let Some(body) = planner(&data, kind, focus)
        && let Ok(Some(saved)) = history::save(&data, &body)
    {
        return out.write_all(saved.as_bytes());
    }
    out.write_all(&data)
}

fn usage() -> io::Error {
    io::Error::other("Invalid arguments. Run alpress --help")
}
fn literal(term: &OsString) -> io::Result<&str> {
    term.to_str()
        .filter(|s| !s.is_empty() && s.len() <= 1024 && !s.contains(['\n', '\r']))
        .ok_or_else(usage)
}

fn detect(args: &[OsString]) -> Option<Kind> {
    match env::var("ALPRESS_COMMANDS") {
        Ok(rules) => Kind::detect_with_rules(args, &rules),
        Err(_) => Kind::detect(args),
    }
}

fn take_outline(args: &[OsString]) -> (bool, &[OsString]) {
    match args {
        [flag, rest @ ..] if flag == "--outline" => (true, rest),
        _ => (false, args),
    }
}

fn run(args: &[OsString], raw: bool) -> io::Result<u8> {
    let (outline, mut args) = if raw {
        (false, args)
    } else {
        take_outline(args)
    };
    let forced = if !raw && args.first().is_some_and(|v| v == "--kind") {
        let value = args
            .get(1)
            .and_then(|s| s.to_str())
            .and_then(Kind::named)
            .ok_or_else(usage)?;
        args = &args[2..];
        Some(value)
    } else {
        None
    };
    let focus = if !raw && args.first().is_some_and(|v| v == "--keep") {
        let term = literal(args.get(1).ok_or_else(usage)?)?;
        args = &args[2..];
        Some(term)
    } else {
        None
    };
    if args.first().is_some_and(|v| v == "--") {
        args = &args[1..];
    }
    let (program, rest) = args.split_first().ok_or_else(usage)?;
    let mut command = Command::new(program);
    command.args(rest);
    let kind = forced.or_else(|| detect(args));
    if raw || kind.is_none() || env::var_os("ALPRESS_NO_STORE").is_some() {
        return Err(command.exec());
    }
    let mut child = command.stdout(Stdio::piped()).spawn()?;
    let result = pack(child.stdout.take().unwrap(), kind.unwrap(), focus, outline);
    let status = child.wait()?;
    if !status.success() {
        return Ok(status
            .code()
            .unwrap_or_else(|| 128 + status.signal().unwrap_or(1)) as u8);
    }
    result.map(|_| 0)
}

fn handle(command: &str, args: &[OsString]) -> io::Result<u8> {
    match (command, args) {
        ("--help" | "-h" | "help", []) => println!("{HELP}"),
        ("--version", []) => println!("alpress {}", env!("CARGO_PKG_VERSION")),
        ("detect", [sep, cmd @ ..]) if sep == "--" && !cmd.is_empty() => {
            println!("{}", detect(cmd).map_or("raw", Kind::label));
        }
        ("pack", [kind, options @ ..]) => {
            let (outline, options) = take_outline(options);
            let focus = match options {
                [] => None,
                [flag, term] if flag == "--keep" => Some(literal(term)?),
                _ => return Err(usage()),
            };
            pack(
                io::stdin().lock(),
                kind.to_str().and_then(Kind::named).ok_or_else(usage)?,
                focus,
                outline,
            )?;
        }
        ("run" | "raw", _) => return run(args, command == "raw"),
        ("savings", []) => history::savings(false)?,
        ("savings", [v]) if v == "--json" => history::savings(true)?,
        ("clear", []) => history::clear()?,
        ("original", [id]) => {
            history::original(id.to_str().ok_or_else(usage)?, history::View::Full)?
        }
        ("original", [id, flag, term]) if flag == "--find" => {
            let term = literal(term)?;
            history::original(id.to_str().ok_or_else(usage)?, history::View::Find(term))?;
        }
        ("original", [id, a, b]) => {
            let parse = |s: &OsString| {
                s.to_str()
                    .and_then(|t| t.parse::<usize>().ok())
                    .ok_or_else(usage)
            };
            history::original(
                id.to_str().ok_or_else(usage)?,
                history::View::Range(parse(a)?, parse(b)?),
            )?;
        }
        _ => return Err(usage()),
    }
    Ok(0)
}
pub fn dispatch() -> ExitCode {
    let args = env::args_os().skip(1).collect::<Vec<_>>();
    let cmd = args.first().and_then(|v| v.to_str()).unwrap_or("");
    match handle(cmd, args.get(1..).unwrap_or_default()) {
        Ok(n) => ExitCode::from(n),
        Err(e) => {
            if e.kind() != io::ErrorKind::BrokenPipe {
                eprintln!("AlPress: {e}");
            }
            ExitCode::from(match e.kind() {
                io::ErrorKind::NotFound => 127,
                io::ErrorKind::PermissionDenied => 126,
                io::ErrorKind::BrokenPipe => 141,
                _ => 1,
            })
        }
    }
}
