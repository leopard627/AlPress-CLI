//! Interpret argv only for routing. Never reconstitute or execute a shell
//! command. Wrapper arguments are removed from this borrowed view only.
use super::Kind;

fn basename(tool: &str) -> &str {
    tool.rsplit('/').next().unwrap_or(tool)
}

fn executable(name: &str) -> &str {
    let name = basename(name);
    for base in [
        "python", "pytest", "pip", "ruby", "php", "clang", "clang++", "gcc", "g++", "node",
    ] {
        if let Some(version) = name.strip_prefix(base) {
            let version = version.strip_prefix('-').unwrap_or(version);
            if !version.is_empty()
                && version
                    .split('.')
                    .all(|p| !p.is_empty() && p.bytes().all(|c| c.is_ascii_digit()))
            {
                return base;
            }
        }
    }
    name
}

fn options<'a>(mut args: &'a [&'a str], flags: &[&str], values: &[&str]) -> Option<&'a [&'a str]> {
    while let Some((first, rest)) = args.split_first() {
        if flags.contains(first) {
            args = rest;
        } else if values.contains(first) {
            args = rest.get(1..)?;
        } else if first
            .split_once('=')
            .is_some_and(|(k, v)| values.contains(&k) && !v.is_empty())
        {
            args = rest;
        } else {
            break;
        }
    }
    Some(args)
}

// Unwrap only launchers with known argument boundaries. Opaque scripts and
// arbitrary expressions (including "sh -c") have no automatic route.
pub(super) fn resolve<'a>(
    mut exe: &'a str,
    mut args: &'a [&'a str],
) -> Option<(&'a str, &'a [&'a str])> {
    for _ in 0..8 {
        exe = executable(exe);
        let next = match (exe, args) {
            ("env", _) => {
                let i = args
                    .iter()
                    .take_while(|s| {
                        s.split_once('=').is_some_and(|(key, _)| {
                            !key.is_empty()
                                && key.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
                        })
                    })
                    .count();
                args.get(i..)?
            }
            ("corepack", _) => args,
            ("xcrun", _) => options(args, &[], &["--sdk", "--toolchain"])?,
            ("npm" | "pnpm" | "bun" | "yarn", _) => {
                args = options(
                    args,
                    &[
                        "-r",
                        "--recursive",
                        "--parallel",
                        "--workspace-root",
                        "--offline",
                    ],
                    &[
                        "--filter",
                        "-F",
                        "-C",
                        "--dir",
                        "--workspace",
                        "--cwd",
                        "--prefix",
                        "-w",
                    ],
                )?;
                match args {
                    ["exec" | "dlx" | "x", args @ ..] => args.strip_prefix(&["--"]).unwrap_or(args),
                    ["workspace", _, args @ ..] if exe == "yarn" => return Some(("yarn", args)),
                    _ => return Some((exe, args)),
                }
            }
            ("npx" | "bunx" | "uvx" | "pipx", _) => {
                let rest = if exe == "pipx" {
                    args.strip_prefix(&["run"])?
                } else {
                    args
                };
                let rest = options(
                    rest,
                    &["--yes", "-y", "--no-install", "--offline", "--quiet"],
                    &["--from", "--package"],
                )?;
                rest.strip_prefix(&["--"]).unwrap_or(rest)
            }
            (
                "poetry" | "pdm" | "pipenv" | "hatch" | "uv" | "conda" | "micromamba" | "pixi",
                ["run", rest @ ..],
            ) => {
                let rest = options(
                    rest,
                    &[
                        "--no-sync",
                        "--no-project",
                        "--frozen",
                        "--offline",
                        "--locked",
                        "--no-capture-output",
                        "--live-stream",
                    ],
                    &[
                        "-n",
                        "--name",
                        "-p",
                        "--prefix",
                        "--project",
                        "--python",
                        "--directory",
                        "--with",
                        "--group",
                        "--extra",
                    ],
                )?;
                if let ["-m", module, tail @ ..] = rest
                    && exe == "uv"
                {
                    return Some((python_module(module)?, tail));
                }
                rest.strip_prefix(&["--"]).unwrap_or(rest)
            }
            ("python" | "pypy" | "pypy3", _) => {
                let rest = options(
                    args,
                    &["-B", "-E", "-I", "-O", "-OO", "-s", "-u", "-Xdev"],
                    &["-W", "-X"],
                )?;
                return match rest {
                    ["-m", module, tail @ ..] => Some((python_module(module)?, tail)),
                    ["manage.py", "test", tail @ ..] => Some(("pytest", tail)),
                    _ => None,
                };
            }
            ("bundle" | "bundler", ["exec", rest @ ..]) => rest,
            ("php", [tool, rest @ ..])
                if matches!(
                    basename(tool),
                    "phpunit" | "pest" | "phpstan" | "artisan" | "phpcs" | "psalm" | "php-cs-fixer"
                ) =>
            {
                return Some((basename(tool), rest));
            }
            ("node", [tool, rest @ ..])
                if tool.contains("/node_modules/") || tool.starts_with("node_modules/") =>
            {
                let cmd = basename(tool).strip_suffix(".js").unwrap_or(basename(tool));
                return matches!(cmd, "tsc" | "jest" | "eslint" | "vitest" | "mocha" | "next")
                    .then_some((cmd, rest));
            }
            ("cargo", [toolchain, rest @ ..]) if toolchain.starts_with('+') => {
                return Some((exe, rest));
            }
            ("git", _) => {
                return Some((
                    exe,
                    options(
                        args,
                        &["--no-pager", "--no-optional-locks"],
                        &["-C", "--git-dir", "--work-tree"],
                    )?,
                ));
            }
            ("go", [dir, rest @ ..]) if dir.starts_with("-C=") => return Some((exe, rest)),
            ("go", ["-C", _, rest @ ..]) => return Some((exe, rest)),
            ("rebar3", ["as", _, rest @ ..]) => return Some((exe, rest)),
            ("docker" | "podman", _) => {
                return Some((exe, options(args, &[], &["--context", "--host", "-H"])?));
            }
            ("aws", _) => {
                return Some((
                    exe,
                    options(args, &["--no-cli-pager"], &["--profile", "--region"])?,
                ));
            }
            ("terraform" | "tofu", [dir, rest @ ..]) if dir.starts_with("-chdir=") => {
                return Some((exe, rest));
            }
            _ => return Some((exe, args)),
        };
        (exe, args) = next.split_first().map(|(k, v)| (*k, v))?;
    }
    None
}

fn python_module(module: &str) -> Option<&str> {
    match module {
        "pytest" | "unittest" | "nose" | "nose2" | "tox" | "pip" | "ruff" | "mypy" | "pylint"
        | "pyright" | "flake8" | "black" | "isort" | "coverage" | "django" => Some(module),
        "build" => Some("python:build"),
        "compileall" => Some("python:compileall"),
        _ => None,
    }
}

/// Optional project-specific prefixes, supplied explicitly by the user.
/// Grammar: "tests=tools/check unit,build=workspace bundle". Each token must
/// match literally. Longer prefixes win. No files, interpolation or shell.
pub(super) fn custom(config: &str, program: &str, args: &[&str]) -> Option<Kind> {
    if config.len() > 4096
        || matches!(
            program,
            "bash" | "sh" | "zsh" | "fish" | "sudo" | "env" | "ssh" | "pwsh" | "cmd" | "powershell"
        )
    {
        return None;
    }
    let mut choice = None;
    for rule in config.split(',') {
        let (kind, pattern) = rule.trim().split_once('=')?;
        let kind = Kind::named(kind)?;
        let mut tokens = pattern.split_ascii_whitespace();
        if tokens.next()? != program {
            continue;
        }
        let mut n = 0;
        if tokens.all(|t| {
            n += 1;
            args.get(n - 1) == Some(&t)
        }) && choice.is_none_or(|(len, _)| n > len)
        {
            choice = Some((n, kind));
        }
    }
    choice.map(|(_, kind)| kind)
}

// Inspect the whole invocation, including options consumed by launchers.
// A switch can have different meanings in different tools (e.g. -f).
pub(super) fn skip(exe: &str, raw: &[&str], args: &[&str]) -> bool {
    const RESERVED: &[&str] = &[
        "--porcelain",
        "--dry-run",
        "--test-reporter",
        "--print",
        "--diagnostic-format",
        "--errorformat",
        "--logformat",
        "--report=",
        "--query-gpu",
        "--shell",
        "--tracefile",
        "--logger",
        "--test_reporter",
        "--outFile",
        "--junitxml",
        "--color=json",
        "--config-json",
        "--logfile",
        "--report-",
        "--log-",
        "--show-only",
        "--xml",
        "--tap",
        "--sarif",
        "--emit",
        "--watch",
        "--silent",
        "--no-run",
        "--continuous",
        "--machine",
        "--coverage",
        "--info-plist",
        "--show-sdk",
        "--build-plan",
        "--format",
        "--json",
        "--message-format",
        "--raw",
        "--numstat",
        "--binary",
        "--word-diff",
        "--no-patch",
        "--pretty",
        "--name-",
        "--quiet",
        "--list",
        "--patch",
        "--short",
        "--reporter",
        "--junit",
        "--collect-only",
        "--follow",
        "--null",
        "--vimgrep",
        "--out-file",
        "--save",
        "--profile-json",
        "--error-format",
        "--test-output",
        "--debug=",
        "--secret",
        "--token",
        "--password",
        "--access-key",
        "--auth",
        "--inspect",
        "--pdb",
        "--interactive",
        "--stdin",
        "--query",
        "--ui=",
        "--no-capture=",
        "--yaml",
        "--debug-jvm",
        "--wait-for-client",
        "--stream",
        "--serve",
        "--no-tty",
        "--ndjson",
        "--loop",
        "-json",
        "-o=",
        "-fdiagnostics-format",
        "-Doutput",
        "-Dmaven.test.redirectTestOutputToFile",
        "-Dstyle.color",
    ];
    if raw.iter().any(|s| {
        matches!(
            *s,
            "-z" | "-p0"
                | "-0"
                | "-i"
                | "-it"
                | "-ti"
                | "--ui"
                | "--tui"
                | "--debug-brk"
                | "--trace"
                | "--stdio"
                | "-junit"
                | "-V"
                | "-xml"
                | "-o"
                | "-N"
                | "-h"
                | "--help"
                | "--version"
                | "--debug"
                | "--repl"
                | "--live"
                | "--detach"
        ) || (s.starts_with("--output") && *s != "--output-on-failure")
            || RESERVED.iter().any(|p| s.starts_with(p))
    }) {
        return true;
    }
    if matches!(exe, "docker" | "docker-compose" | "podman" | "kubectl")
        && args.contains(&"logs")
        && args.iter().any(|v| v.starts_with("-f") || *v == "--follow")
    {
        return true;
    }
    if !matches!(exe, "git" | "rg" | "grep")
        && args.iter().any(|s| {
            matches!(
                *s,
                "watch"
                    | "serve"
                    | "repl"
                    | "console"
                    | "login"
                    | "logout"
                    | "publish"
                    | "deploy"
                    | "apply"
                    | "destroy"
                    | "start"
                    | "dev"
            )
        })
    {
        return true;
    }
    args.iter().any(|s| match *s {
        "--" => !matches!(
            exe,
            "npm"
                | "bun"
                | "pnpm"
                | "yarn"
                | "pytest"
                | "unittest"
                | "cargo"
                | "jest"
                | "vitest"
                | "rustc"
                | "go"
                | "git"
                | "eslint"
                | "tsc"
                | "next"
                | "rg"
                | "grep"
                | "clippy"
        ),
        "-q" => !matches!(
            exe,
            "pytest" | "mvn" | "mvnw" | "cargo" | "unittest" | "go" | "gradle" | "gradlew" | "ruff"
        ),
        "-w" => true,
        "-S" => exe != "cmake",
        "-f" => !matches!(
            exe,
            "docker" | "podman" | "mvn" | "mvnw" | "make" | "gmake" | "docker-compose"
        ),
        "-E" => !matches!(exe, "grep" | "rg" | "pytest" | "unittest"),
        "-e" => !matches!(exe, "grep" | "rg" | "ruby"),
        _ => {
            s.starts_with("-f")
                && matches!(
                    exe,
                    "eslint"
                        | "phpstan"
                        | "shellcheck"
                        | "ruff"
                        | "rubocop"
                        | "rspec"
                        | "jest"
                        | "bats"
                )
                || matches!(exe, "grep" | "rg")
                    && s.starts_with('-')
                    && !s.starts_with("--")
                    && s[1..].contains(['0', 'z', 'q', 'l', 'L', 'c', 'o'])
                || matches!(exe, "cargo" | "rustc") && s.starts_with("--message-format")
        }
    })
}
