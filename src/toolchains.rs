//! Match tool invocations, never source extensions or arbitrary shell scripts.
//! This only inspects argv. It never inserts flags, resolves dependencies or
//! spawns a different command. Unrecognized output remains visible.
use super::Kind;

pub(super) fn detect(exe: &str, args: &[&str]) -> Option<Kind> {
    use Kind::*;
    let sub = args.first().copied().unwrap_or("");
    let mode = match exe {
        "composer" if sub == "install" => Infra,
        // Only known tools and actions. For scripts use a specific task name.
        "npm" | "pnpm" | "yarn" | "bun" | "turbo" | "nx" | "lerna" | "composer" => {
            let task = match args {
                ["run" | "run-script" | "run-many", task, ..] => *task,
                _ => sub,
            };
            let action = task.strip_prefix("--target=").unwrap_or(task);
            let family = action.split(':').next()?;
            if action
                .split(':')
                .any(|s| matches!(s, "watch" | "live" | "serve" | "ui" | "dev" | "interactive"))
            {
                return None;
            }
            match family {
                "t" | "test" | "tests" | "spec" | "e2e" | "unit" | "integration" | "jest"
                | "vitest" | "phpunit" | "pest" => Tests,
                "build" | "compile" | "bundle" | "dist" => Build,
                "typecheck" | "type-check" | "check" | "lint" | "tsc" | "eslint" | "phpstan"
                | "analyse" => Lint,
                _ => return None,
            }
        }
        "jest" | "vitest" | "mocha" | "ava" | "jasmine" | "tap" | "qunit" => Tests,
        "node" | "tsx" if sub == "--test" => Tests,
        "node" if sub == "--check" => Lint,
        "playwright" | "ng" | "deno" | "react-scripts" if sub == "test" => Tests,
        "cypress" if sub == "run" => Tests,
        "deno" if matches!(sub, "check" | "lint") => Lint,
        "deno" if sub == "compile" => Build,
        "vite" | "next" | "ng" | "nuxt" | "astro" | "react-scripts" | "vue-cli-service"
        | "webpack"
            if sub == "build" =>
        {
            Build
        }
        "next" | "ng" | "astro" if matches!(sub, "lint" | "check" | "typegen") => Lint,
        "react-native"
            if matches!(sub, "build-ios" | "build-android")
                || matches!(sub, "run-ios" | "run-android") && args.contains(&"--no-packager") =>
        {
            Build
        }
        "biome" if matches!(sub, "ci" | "check" | "lint") => Lint,
        "prettier" if args.contains(&"--check") || args.contains(&"--list-different") => Lint,
        "eslint" | "tsc" | "vue-tsc" | "svelte-check" | "stylelint" | "oxlint" | "tslint" => Lint,

        "cargo"
            if matches!(
                sub,
                "test" | "t" | "bench" | "nextest" | "tarpaulin" | "llvm-cov"
            ) =>
        {
            if sub == "nextest" && args.get(1) != Some(&"run") {
                return None;
            }
            Tests
        }
        "cargo" if matches!(sub, "build" | "b" | "check" | "c" | "doc" | "rustc") => Build,
        "cargo" if sub == "clippy" || sub == "fmt" && args.contains(&"--check") => Lint,
        "cargo-nextest" if sub == "run" => Tests,
        "go" if sub == "test" => Tests,
        "go" if matches!(sub, "build" | "install") => Build,
        "go" if sub == "vet" => Lint,
        "gotestsum" => Tests,
        "golangci-lint" if sub == "run" => Lint,
        "staticcheck" => Lint,
        "pytest" | "unittest" | "nose" | "nose2" | "nosetests" | "tox" | "nox" | "behave" => Tests,
        "django" | "django-admin" if sub == "test" => Tests,
        "coverage"
            if args.starts_with(&["run", "-m", "pytest"])
                || args.starts_with(&["run", "-m", "unittest"]) =>
        {
            Tests
        }
        "ruff" if sub == "check" || sub == "format" && args.contains(&"--check") => Lint,
        "mypy" | "pyright" | "basedpyright" | "pylint" | "flake8" | "pytype" | "pyflakes" => Lint,
        "black" | "isort" | "ruff"
            if args.contains(&"--check") || args.contains(&"--check-only") =>
        {
            Lint
        }
        "python:build" | "python:compileall" => Build,

        "mvn" | "mvnw" | "mvnd"
            if args.iter().any(|a| {
                matches!(
                    *a,
                    "test"
                        | "verify"
                        | "integration-test"
                        | "surefire:test"
                        | "failsafe:integration-test"
                )
            }) =>
        {
            Tests
        }
        "mvn" | "mvnw" | "mvnd"
            if args.iter().any(|a| {
                matches!(
                    *a,
                    "compile" | "test-compile" | "package" | "install" | "clean" | "validate"
                )
            }) =>
        {
            Build
        }
        "gradle" | "gradlew" => gradle(args)?,
        "sbt" | "mill"
            if args
                .iter()
                .any(|v| matches!(*v, "test" | "it:test" | "testOnly") || v.ends_with(".test")) =>
        {
            Tests
        }
        "sbt" | "mill"
            if args.iter().any(|v| {
                matches!(*v, "compile" | "package" | "assembly") || v.ends_with(".compile")
            }) =>
        {
            Build
        }
        "ktlint" | "detekt" | "checkstyle" => Lint,
        "swift" | "mix" | "stack" | "cabal" | "rake" | "rails" | "artisan" | "flutter" | "dart"
        | "zig" | "dune" | "lein"
            if matches!(
                sub,
                "test" | "v2-test" | "new-test" | "runtest" | "spec" | "test:all" | "test:system"
            ) || sub.starts_with("test:") =>
        {
            Tests
        }
        "stack" if sub == "build" && args.contains(&"--test") => Tests,
        "swift" | "mix" | "stack" | "cabal" | "flutter" | "dart" | "zig" | "dune" | "lein"
            if matches!(
                sub,
                "build"
                    | "compile"
                    | "v2-build"
                    | "new-build"
                    | "uberjar"
                    | "build-exe"
                    | "build-lib"
            ) =>
        {
            Build
        }
        "swift" if args.starts_with(&["package", "diagnose-api-breaking-changes"]) => Lint,
        "swiftlint" | "hlint" | "dialyzer" | "swift-format" | "shellcheck" | "hadolint" => Lint,
        "xcodebuild" if args.contains(&"test") || args.contains(&"test-without-building") => Tests,
        "xcodebuild"
            if args.contains(&"build")
                || args.contains(&"build-for-testing")
                || args.contains(&"archive") =>
        {
            Build
        }
        "flutter" | "dart" if sub == "analyze" => Lint,
        "dotnet" if sub == "test" => Tests,
        "dotnet" if matches!(sub, "build" | "msbuild" | "restore" | "pack") => Build,
        "dotnet" if sub == "format" && args.contains(&"--verify-no-changes") => Lint,
        "msbuild" | "xbuild" => Build,
        "bazel" | "bazelisk" | "buck" | "buck2" | "meson" if sub == "test" => Tests,
        "bazel" | "bazelisk" | "buck" | "buck2" | "meson"
            if matches!(sub, "build" | "compile" | "setup") =>
        {
            Build
        }
        "cmake" if sub == "--build" || sub == "--preset" || args.contains(&"-S") => Build,
        "ctest" | "catch2" | "bats" | "shellspec" | "prove" | "rspec" | "cucumber" | "phpunit"
        | "pest" | "codecept" => Tests,
        "make" | "gmake" | "ninja" | "just" | "task"
            if args
                .iter()
                .any(|v| matches!(*v, "test" | "tests" | "check" | "unit-test" | "test-unit")) =>
        {
            Tests
        }
        "make" | "gmake" | "ninja" | "just" | "task"
            if args
                .iter()
                .any(|v| matches!(*v, "build" | "all" | "compile" | "release")) =>
        {
            Build
        }
        "make" | "gmake" | "ninja" | "just" | "task" if args.contains(&"lint") => Lint,
        "gcc" | "g++" | "clang" | "clang++" | "cc" | "c++" if args.contains(&"-fsyntax-only") => {
            Lint
        }
        "gcc" | "g++" | "clang" | "clang++" | "cc" | "c++"
            if args.contains(&"-c") && !args.contains(&"-") =>
        {
            Build
        }
        "clang-tidy" | "cppcheck" | "phpstan" | "psalm" | "phpcs" | "rubocop" | "standardrb" => {
            Lint
        }
        "ruby" if args.contains(&"-c") => Lint,
        "ruby"
            if !sub.starts_with('-')
                && (sub.ends_with("_test.rb")
                    || sub.starts_with("test/") && sub.ends_with(".rb")) =>
        {
            Tests
        }
        "mix"
            if matches!(sub, "credo" | "dialyzer")
                || sub == "format" && args.contains(&"--check-formatted") =>
        {
            Lint
        }
        "rebar3" if matches!(sub, "eunit" | "ct" | "proper") => Tests,
        "rebar3" if matches!(sub, "dialyzer" | "xref") => Lint,
        "rebar3" if matches!(sub, "compile" | "release") => Build,
        "ghc" if args.contains(&"--make") => Build,
        "shfmt" if args.contains(&"-l") => Lint,
        "rg" | "grep" | "ggrep"
            if args.iter().any(|s| {
                *s == "--line-number"
                    || s.starts_with('-')
                        && !s.starts_with("--")
                        && s[1..].contains('n')
                        && s[1..].bytes().all(|b| b"nriRHFIEsw".contains(&b))
            }) =>
        {
            Search
        }
        "docker" | "podman" if args.starts_with(&["compose", "logs"]) && !args.contains(&"-f") => {
            Logs
        }
        "docker" | "podman" | "kubectl" | "docker-compose"
            if sub == "logs" && !args.contains(&"-f") =>
        {
            Logs
        }
        "helm" if sub == "lint" => Lint,
        "uv" if matches!(sub, "sync" | "add") || args.starts_with(&["pip", "install"]) => Infra,
        "bundle" | "gem" if sub == "install" => Infra,
        "conda" | "mamba" if matches!(sub, "install" | "create") => Infra,
        _ => return None,
    };
    Some(mode)
}

fn gradle(args: &[&str]) -> Option<Kind> {
    let tasks = args
        .iter()
        .filter(|s| !s.starts_with('-'))
        .filter_map(|v| v.rsplit(':').next());
    if tasks.clone().any(|g| {
        g == "test"
            || g.starts_with("test") && g.ends_with("UnitTest")
            || g.ends_with("AndroidTest")
            || matches!(g, "integrationTest" | "connectedCheck" | "unitTest")
    }) {
        Some(Kind::Tests)
    } else if tasks.clone().any(|g| {
        matches!(g, "build" | "check" | "classes" | "jar" | "bootJar")
            || ["assemble", "compile", "bundle"]
                .iter()
                .any(|p| g.starts_with(p))
    }) {
        Some(Kind::Build)
    } else if tasks.clone().any(|g| {
        ["lint", "detekt", "ktlint", "checkstyle"]
            .iter()
            .any(|p| g.starts_with(p))
    }) {
        Some(Kind::Lint)
    } else {
        None
    }
}

fn tap_pass(line: &str) -> bool {
    line.strip_prefix("ok ").is_some_and(|s| {
        !s.contains('#')
            && s.split_ascii_whitespace()
                .next()
                .is_some_and(|n| n.parse::<u64>().is_ok())
    })
}

pub(super) fn pass(s: &str) -> bool {
    tap_pass(s)
        || (s.starts_with("Passed ") && s.ends_with(" ms]") && s.contains(" ["))
        || (s.starts_with("✓ ")
            && s.ends_with("s")
            && s.split_whitespace()
                .last()
                .and_then(|v| v.strip_suffix('s'))
                .is_some_and(|v| v.parse::<f64>().is_ok_and(f64::is_finite)))
        || (s.starts_with("ok")
            && s.as_bytes().get(2).is_some_and(|b| b.is_ascii_whitespace())
            && s.split_whitespace()
                .nth(2)
                .is_some_and(|v| v == "(cached)" || duration(v)))
        || (s.contains(" > ") && s.ends_with(" PASSED"))
        || (s.starts_with("test") && s.contains(" (") && s.ends_with(") ... ok"))
        || (s.starts_with("✔ ") && (s.ends_with("ms)") || s.contains(" passed after ")))
        || (s.starts_with("✓ ") && s.ends_with("ms"))
        || (s.starts_with("test ") && s.ends_with(" [ok]"))
        || ((s.ends_with("...ok") || s.ends_with("... ok")) && s.contains("_tests:"))
        || (s.ends_with(": OK") && s.len() > 4)
        || (s.contains("#test_") && s.ends_with(" s = ."))
}

fn duration(s: &str) -> bool {
    s.strip_suffix('s')
        .and_then(|v| v.parse::<f64>().ok())
        .is_some_and(f64::is_finite)
}

/// Consume only complete adjacent records. Never skip across an intervening
/// stdout, skip, failure, warning, unrelated name or diagnostic trailer.
fn pair(a: &str, b: &str) -> bool {
    if let (Some(name), Some(done)) = (
        a.strip_prefix("[ RUN      ] "),
        b.strip_prefix("[       OK ] "),
    ) && let Some((name2, ms)) = done.split_once(" (")
    {
        return !name.is_empty()
            && name == name2
            && ms
                .strip_suffix(" ms)")
                .is_some_and(|n| n.parse::<u64>().is_ok());
    }
    if let (Some(name), Some(pass)) = (a.strip_prefix("=== RUN"), b.strip_prefix("--- PASS: ")) {
        return !name.trim().is_empty()
            && pass.split_once(" (").is_some_and(|(test, time)| {
                test == name.trim() && time.strip_suffix(')').is_some_and(duration)
            });
    }
    if let Some(name) = a.strip_prefix("Test Case '").and_then(|s| {
        s.strip_suffix("' started.")
            .or_else(|| s.strip_suffix("' started"))
    }) {
        return b
            .strip_prefix("Test Case '")
            .and_then(|s| s.strip_prefix(name))
            .is_some_and(|s| {
                s.starts_with("' passed (")
                    && (s.ends_with(" seconds).") || s.ends_with(" seconds)"))
            });
    }
    if let Some(test) = a.strip_prefix("Start ").map(str::trim_start)
        && let Some((_, details)) = b.split_once("Test ")
        && let Some(timing) = details
            .trim_start()
            .strip_prefix('#')
            .and_then(|d| d.strip_prefix(test))
        && let Some((dots, secs)) = timing.split_once("Passed")
    {
        return dots.trim().bytes().all(|c| c == b'.')
            && secs
                .trim()
                .strip_suffix(" sec")
                .and_then(|s| s.parse::<f64>().ok())
                .is_some_and(f64::is_finite);
    }
    if let Some(name) = a.strip_prefix("# Subtest: ")
        && tap_pass(b)
    {
        return b.split_once(" - ").is_some_and(|(_, t)| t == name);
    }
    false
}

pub(super) fn success_run(lines: &[&str], start: usize) -> Option<(usize, usize)> {
    let mut i = start;
    let mut count = 0;
    while i + 1 < lines.len() {
        let a = lines[i].trim();
        let b = lines[i + 1].trim();
        if !pair(a, b) || crate::policy::sensitive(a) || crate::policy::sensitive(b) {
            break;
        }
        i += 2;
        if a.starts_with("# Subtest: ") && lines.get(i).is_some_and(|l| l.trim() == "---") {
            let mut end = i + 1;
            while end < lines.len()
                && end - i <= 3
                && lines[end].trim().split_once(": ").is_some_and(|(k, v)| {
                    (k == "duration_ms" && v.parse::<f64>().is_ok())
                        || (k == "type" && v == "'test'")
                })
            {
                end += 1;
            }
            if lines.get(end).is_none_or(|l| l.trim() != "...") {
                i -= 2;
                break;
            }
            i = end + 1;
        }
        count += 1;
    }
    (count >= 2).then_some((i, count))
}

pub(super) fn build(s: &str) -> bool {
    if s.starts_with("Compiling ")
        && s.ends_with(" files (.ex)")
        && s.split_whitespace()
            .nth(1)
            .is_some_and(|n| n.parse::<usize>().is_ok())
    {
        return true;
    }
    if let Some(task) = s.strip_prefix("> Task ") {
        return task.starts_with(':')
            && [" UP-TO-DATE", " NO-SOURCE", " FROM-CACHE"]
                .iter()
                .any(|v| task.ends_with(v));
    }
    if let Some((step, action)) = s.strip_prefix('[').and_then(|v| v.split_once("] ")) {
        let step = step.trim();
        if step
            .strip_suffix('%')
            .is_some_and(|s| s.parse::<u8>().is_ok())
            || step
                .split_once('/')
                .or_else(|| step.split_once(" of "))
                .is_some_and(|(i, n)| {
                    i.trim().parse::<u32>().is_ok() && n.trim().parse::<u32>().is_ok()
                })
        {
            return [
                "Building C object ",
                "Building CXX object ",
                "Compiling ",
                "Emitting module ",
                "Linking ",
                "Writing sources",
            ]
            .iter()
            .any(|p| action.starts_with(p));
        }
    }
    [
        "CompileC ",
        "CompileSwift ",
        "SwiftCompile ",
        "CompileAssetCatalog ",
        "CopySwiftLibs ",
    ]
    .iter()
    .any(|p| s.starts_with(p))
        || s.starts_with("===> Compiling ")
        || s.starts_with("[INFO] Downloaded from ") && s.contains(" (") && s.ends_with(')')
}
