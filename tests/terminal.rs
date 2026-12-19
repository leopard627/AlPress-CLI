#![cfg(unix)]
use std::{
    fs,
    io::Write,
    os::unix::fs::PermissionsExt,
    path::PathBuf,
    process::{Command, Output, Stdio},
};
struct Temp(PathBuf);
impl Temp {
    fn new() -> Self {
        let home = std::env::temp_dir().join(format!(
            "alpress-{}-{}",
            std::process::id(),
            std::thread::current().name().unwrap()
        ));
        fs::create_dir(&home).unwrap();
        fs::create_dir(home.join("elsewhere")).unwrap();
        Self(home)
    }
    fn command(&self) -> Command {
        let mut c = Command::new(env!("CARGO_BIN_EXE_alpress"));
        c.env("HOME", &self.0)
            .env_remove("ALPRESS_NO_STORE")
            .env_remove("ALPRESS_COMMANDS")
            .current_dir(&self.0);
        c
    }
    fn feed(&self, args: &[&str], raw: &[u8]) -> Output {
        let mut child = self
            .command()
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut stdin = child.stdin.take().unwrap();
        let bytes = raw.to_owned();
        let writer = std::thread::spawn(move || stdin.write_all(&bytes).unwrap());
        let out = child.wait_with_output().unwrap();
        writer.join().unwrap();
        out
    }
    fn ok(&self, args: &[&str], raw: &str) -> String {
        let out = self.feed(args, raw.as_bytes());
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8(out.stdout).unwrap()
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn id(s: &str) -> &str {
    s.strip_prefix("[alpress original ")
        .unwrap()
        .split_once(']')
        .unwrap()
        .0
}
#[test]
fn exact_original_net_usage_and_isolation() {
    let dir = Temp::new();
    let line = "\x1b[32m✓ src/결제.test.ts (7 tests) 21ms\x1b[0m\r\n";
    let input = line.repeat(50) + "FAIL billing.test.ts\nexpected 19, got 23\n";
    let out = dir.ok(&["pack", "tests"], &input);
    assert!(
        out.len() < input.len()
            && out.contains("50 passing")
            && out.ends_with("FAIL billing.test.ts\nexpected 19, got 23\n")
    );
    let key = id(&out);
    let previous_key = format!("{:016x}", key.parse::<u64>().unwrap());
    assert_eq!(dir.ok(&["original", &previous_key], ""), input);
    assert!(
        !dir.feed(&["original", "99999999999999999999"], &[])
            .status
            .success()
    );
    assert!(
        !dir.command()
            .current_dir(dir.0.join("elsewhere"))
            .args(["original", key])
            .output()
            .unwrap()
            .status
            .success()
    );
    assert_eq!(dir.ok(&["original", key, "2", "3"], ""), line.repeat(2));
    assert_eq!(dir.ok(&["original", key], ""), input);
    let savings = dir.ok(&["savings", "--json"], "");
    assert!(savings.contains("\"reads\":3") && savings.contains("\"estimatedNetTokens\":-"));
    assert!(!dir.feed(&["original", "../../other"], &[]).status.success());
    let folder = dir.0.join(".alpress-output-v1");
    assert_eq!(folder.metadata().unwrap().permissions().mode() & 0o077, 0);
    dir.ok(&["clear"], "");
    assert!(!dir.feed(&["original", key], &[]).status.success());
}
#[test]
fn run_keeps_stderr_and_exit_code_and_raw_does_not_evaluate_arguments() {
    let dir = Temp::new();
    let src = "test src::user::passes ... ok\n".repeat(60);
    let out = dir.feed(
        &[
            "run",
            "--kind",
            "tests",
            "--",
            "sh",
            "-c",
            "cat; echo failed >&2; exit 17",
        ],
        src.as_bytes(),
    );
    assert_eq!(out.status.code(), Some(17));
    assert_eq!(out.stderr, b"failed\n");
    assert!(out.stdout.len() < src.len());
    for sub in ["run", "raw"] {
        assert_eq!(
            dir.ok(&[sub, "--", "printf", "%s", "$(echo this) *"], ""),
            "$(echo this) *"
        );
    }
    assert!(
        !dir.feed(&["run", "--", "does-not-exist-alpress"], &[])
            .status
            .success()
    );
}
#[test]
fn patch_binary_non_utf8_json_and_unavailable_storage_pass_through() {
    let dir = Temp::new();
    let base = "test src::user::passes ... ok\n".repeat(35);
    for v in [
        b"\xff\xfe".to_vec(),
        b"text\0".repeat(60),
        b"x".repeat(4194305),
        format!("diff --git a/a b/a\n{base}").into_bytes(),
        format!("[\n{base}]\n").into_bytes(),
        format!("watch\r{base}").into_bytes(),
    ] {
        let r = dir.feed(&["pack", "tests"], &v);
        assert!(r.status.success());
        assert!(r.stdout == v);
    }
    std::os::unix::fs::symlink(dir.0.join("elsewhere"), dir.0.join(".alpress-output-v1")).unwrap();
    assert_eq!(dir.ok(&["pack", "tests"], &base), base);
    assert_eq!(fs::read_dir(dir.0.join("elsewhere")).unwrap().count(), 0);
}
#[test]
fn selected_formats_keep_distinct_records() {
    let dir = Temp::new();
    let build = "├ ƒ /v1/products/detail\n".repeat(50) + "error at ./orders.ts:3\n";
    let lint=(1..15).map(|n|format!("src/catalog/index.ts({n},7): error TS2322: Type 'string' is not assignable to type 'number'.\n")).collect::<String>();
    let git = String::from("diff --git a/a b/a\n@@ -1,20 +1,20 @@\n")
        + &" line of source context\n".repeat(18)
        + "-old\n+new\n";
    let log = "INFO unchanged status\n".repeat(99) + "WARN UNIQUE_REF_7\n";
    let matches = (1..25)
        .map(|i| format!("src/organization/handlers/record.ts:{i}:match #{i}\n"))
        .collect::<String>();
    for (kind, raw, terms) in [
        ("build", build, ["routine build", "error at ./orders.ts:3"]),
        ("lint", lint, ["(14,7)", "TS2322"]),
        ("git", git, ["-old\n+new", "@@ -1,20 +1,20 @@"]),
        ("logs", log, ["98 more times", "UNIQUE_REF_7"]),
        ("search", matches, ["24:match #24", "1:match #1"]),
    ] {
        let shown = dir.ok(&["pack", kind], &raw);
        assert!(shown.len() < raw.len(), "{kind}");
        for t in terms {
            assert!(shown.contains(t), "{kind} {t}")
        }
        assert_eq!(dir.ok(&["original", id(&shown)], ""), raw);
    }
}
#[test]
fn help_version_and_invalid_arguments() {
    let dir = Temp::new();
    assert_eq!(
        dir.ok(&["--version"], ""),
        format!("alpress {}\n", env!("CARGO_PKG_VERSION"))
    );
    let help = dir.ok(&["--help"], "");
    assert!(help.contains("alpress pack") && help.contains("plaintext"));
    let unsupported = dir.feed(&["80"], b"");
    assert!(!unsupported.status.success());
    assert!(unsupported.stdout.is_empty());
    assert!(!dir.0.join(".alpress-output-v1").exists());
}

#[test]
fn git_filter_safety() {
    let dir = Temp::new();
    let fake = dir.0.join("git");
    fs::write(&fake,"#!/bin/sh\nfor i in 1 2 3 4 5 6 7 8;do echo 'commit 0123456789012345678901234567890123456789';echo 'Author: example';echo 'Date: now';echo;echo '    subject';done\n").unwrap();
    fs::set_permissions(&fake, fs::Permissions::from_mode(0o700)).unwrap();
    let full = dir.ok(&["raw", "--", "./git", "log"], "");
    let compact = dir.ok(&["run", "--", "./git", "log"], "");
    assert!(compact.len() < full.len() && compact.contains("0123456 subject"));
    assert_eq!(
        dir.ok(&["run", "--", "./git", "log", "--format=json"], ""),
        full
    );
    let r = dir
        .command()
        .env("ALPRESS_NO_STORE", "1")
        .args(["run", "--", "./git", "log"])
        .output()
        .unwrap();
    assert_eq!(r.stdout, full.as_bytes());
}
#[test]
fn expired_originals_are_not_retrievable() {
    let dir = Temp::new();
    let shown = dir.ok(&["pack", "logs"], &"INFO repeated status line\n".repeat(80));
    let path = fs::read_dir(dir.0.join(".alpress-output-v1"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    fs::OpenOptions::new()
        .write(true)
        .open(&path)
        .unwrap()
        .write_all(&0u64.to_le_bytes())
        .unwrap();
    assert!(!dir.feed(&["original", id(&shown)], &[]).status.success());
    assert!(!path.exists());
}

#[test]
fn stable_by_content_count_emissions_and_scoped_find() {
    let d = Temp::new();
    let raw = "INFO ok\n".repeat(100) + "경고 원인.*\n경고 원인.*\n후속 기록\n";
    let out = d.ok(&["pack", "logs"], &raw);
    let key = id(&out);
    for _ in 0..4 {
        assert_eq!(out, d.ok(&["pack", "logs"], &raw));
    }
    assert_eq!(
        d.ok(&["original", key, "--find", "원인.*"], ""),
        "100:INFO ok\n101:경고 원인.*\n102:경고 원인.*\n103:후속 기록\n"
    );
    assert_eq!(d.ok(&["original", key, "--find", "no match"], ""), "");
    assert!(
        !d.feed(&["original", key, "--find", ""], b"")
            .status
            .success()
    );
    let savings = d.ok(&["savings", "--json"], "");
    for part in [
        String::from("\"compressed\":5"),
        String::from("\"uniqueOriginals\":1"),
        format!("\"originalBytes\":{}", raw.len() * 5),
        format!("\"deliveredBytes\":{}", out.len() * 5),
    ] {
        assert!(savings.contains(&part));
    }
    let path = fs::read_dir(d.0.join(".alpress-output-v1"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let mut bytes = fs::read(&path).unwrap();
    *bytes.last_mut().unwrap() = b'!';
    fs::write(&path, bytes).unwrap();
    assert_eq!(d.ok(&["pack", "logs"], &raw), raw);
}
#[test]
fn focus_preserves_individual_lines_and_totals() {
    let d = Temp::new();
    let raw = (0..80)
        .map(|i| format!("test payment::dispatch_{i} ... ok\n"))
        .collect::<String>();
    let compressed = d.ok(&["pack", "tests"], &raw);
    let focus = d.ok(&["pack", "tests", "--keep", "dispatch_37"], &raw);
    assert!(
        focus.contains("80 passing tests")
            && focus.contains("38: test payment::dispatch_37 ... ok")
    );
    assert!(!compressed.contains("dispatch_37"));
    assert_eq!(id(&focus), id(&compressed));
    assert_eq!(
        focus,
        d.ok(
            &[
                "run",
                "--kind",
                "tests",
                "--keep",
                "dispatch_37",
                "--",
                "cat"
            ],
            &raw
        )
    );
    assert_eq!(raw, d.ok(&["pack", "tests", "--keep", "dispatch"], &raw));
    assert_eq!(raw, d.ok(&["original", id(&focus)], ""));
}
#[test]
fn normal_files_and_irregular_diagnostics_are_not_lost() {
    let d = Temp::new();
    let raw = "On branch local\nChanges not staged for commit:\n".to_owned()
        + &[
            "design", "account", "user", "billing", "note", "transfer", "research", "cart",
        ]
        .iter()
        .map(|name| format!("\tmodified:   packages/app/pages/route/{name}.tsx\n"))
        .collect::<String>();
    let output = d.ok(&["pack", "git"], &raw);
    assert!(
        output.contains("M packages/app/pages/route/[design.tsx account.tsx")
            && output.contains("cart.tsx]")
    );
    let raw = [1, 2, 3, 7, 10, 19, 20, 33, 71, 89]
        .iter()
        .map(|n| format!("src/core/db.ts({n},4): error TS42: invalid assignment\n"))
        .collect::<String>();
    let out = d.ok(&["pack", "lint"], &raw);
    assert!(
        out.contains("(7,4)")
            && out.contains("(20,4)")
            && out.contains("(89,4)")
            && !out.contains("step")
    );
}
#[test]
fn legacy_originals_remain_readable() {
    let d = Temp::new();
    let raw = "INFO another status\n".repeat(60);
    let out = d.ok(&["pack", "logs"], &raw);
    let path = fs::read_dir(d.0.join(".alpress-output-v1"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let mut bytes = fs::read(&path).unwrap();
    bytes.drain(32..40);
    fs::write(&path, bytes).unwrap();
    fs::rename(&path, path.with_extension("out")).unwrap();
    assert_eq!(d.ok(&["original", id(&out)], ""), raw);
    d.ok(&["clear"], "");
    assert!(!path.with_extension("out").exists());
}

#[test]
fn keeps_cargo_failure_boundaries_and_partial_suites() {
    let d = Temp::new();
    let raw = "running 44 tests\n".to_owned()
        + &"test orders::basic ... ok\n".repeat(40)
        + "test orders::alpha ... FAILED\ntest orders::beta ... FAILED\ntest slow ... ignored\ntest cold ... ignored\n\nfailures:\n---- orders::alpha stdout ----\nreason 123\n---- orders::beta stdout ----\nreason 456\n\nfailures:\n    orders::alpha\n    orders::beta\ntest result: FAILED. 40 passed; 2 failed; 2 ignored; 0 measured; 5 filtered out; finished in 12.76s\nrunning 5 tests\nerror: incomplete suite\n";
    let shown = d.ok(&["pack", "tests"], &raw);
    assert!(shown.len() < raw.len());
    for t in [
        "---- orders::alpha stdout ----\nreason 123",
        "---- orders::beta stdout ----\nreason 456",
        "40 passed",
        "2 failed",
        "2 ignored",
        "5 filtered out",
        "12.76s",
        "error: incomplete suite",
    ] {
        assert!(shown.contains(t), "{t}");
    }
    assert_eq!(d.ok(&["original", id(&shown)], ""), raw);
}

#[test]
fn internal_frames_fold_but_causes_local_frames_and_last_frames_stay() {
    let d = Temp::new();
    let internal =
        "  File \"/env/site-packages/_pytest/run.py\", line 30, in caller\n    plugin_entry()\n";
    let raw = format!(
        "========== FAILURES ==========\n________ test_author ________\nTraceback (most recent call last):\n{}  File \"app/계정.py\", line 33, in check\n    assert user_id\nValueError: 사용자 미확인\nTraceback (most recent call last):\n{}  File \"/env/site-packages/pluggy/end.py\", line 3, in dispatch\n    raise AssertionError(\"misconfigured plugin\")\nAssertionError: misconfigured plugin\n--------- Captured stderr call ---------\nE not an exception\n1 failed in 0.2s\n",
        internal.repeat(20),
        internal.repeat(15)
    );
    let shown = d.ok(&["pack", "tests"], &raw);
    assert!(shown.len() * 2 < raw.len());
    for t in [
        "app/계정.py",
        "line 33",
        "ValueError: 사용자 미확인",
        "end.py",
        "misconfigured plugin",
        "E not an exception",
        "1 failed",
    ] {
        assert!(shown.contains(t));
    }
    assert_eq!(d.ok(&["original", id(&shown)], ""), raw);
    let simple = "F                                                  [100%]\n============================ FAILURES ===========================\n__________________________ test_user __________________________\nE   AssertionError: user missing\n1 failed in 0.2s\n";
    assert_eq!(d.ok(&["pack", "tests"], simple), simple)
}

#[test]
fn patches_keep_every_edit_even_if_it_looks_like_metadata() {
    let d = Temp::new();
    let content = "diff --git a/deep/user/order.txt b/deep/user/order.txt\nindex abcdef12..beef1234 100644\n--- a/deep/user/order.txt\n+++ b/deep/user/order.txt\n@@ -1,2 +1,2 @@\n--- a/deep/user/order.txt\n+++ b/deep/user/order.txt\n-index 0000..ffff\n+index 0000..beef\n";
    let raw = content.repeat(8);
    let shown = d.ok(&["pack", "git"], &raw);
    assert_eq!(
        shown
            .matches("--- a/deep/user/order.txt\n+++ b/deep/user/order.txt")
            .count(),
        8
    );
    assert_eq!(
        shown
            .matches("-index 0000..ffff\n+index 0000..beef")
            .count(),
        8
    );
    assert_eq!(d.ok(&["original", id(&shown)], ""), raw);
}
#[test]
fn log_prefix_collisions_expand_only_where_needed() {
    let d = Temp::new();
    let hashes = [
        "abcdef0123451111111111111111111111111111",
        "abcdef0123452222222222222222222222222222",
        "abcdef0999992222222222222222222222222222",
        "fedcba9999992222222222222222222222222222",
    ];
    let raw=hashes.iter().enumerate().map(|(i,h)|format!("commit {h}\nAuthor: commit author\nDate:   Thu Nov 12 13:43:11 2026 +0000\n\n    change {i}\n\n")).collect::<String>();
    let shown = d.ok(&["pack", "git"], &raw);
    for h in &hashes[..2] {
        assert!(shown.contains(h));
    }
    assert!(shown.contains("abcdef099999 change 2") && shown.contains("fedcba9 change 3"));
    assert_eq!(d.ok(&["original", id(&shown)], ""), raw);
}
#[test]
fn repeated_search_hits_and_irregular_log_values_include_tail() {
    let d = Temp::new();
    let find = (1..35)
        .map(|i| {
            format!(
                "src/payments/accounting/order.rs:{}:return id.is_some();\n",
                i * i
            )
        })
        .collect::<String>()
        + "src/payments/accounting/order.rs:1409:ERROR not found ORDER_A\n";
    let shown = d.ok(&["pack", "search"], &find);
    assert!(
        shown.len() * 2 < find.len()
            && shown.contains("1,4,9,16,25")
            && shown.contains("1156")
            && shown.contains("src/payments/accounting/order.rs:1409:ERROR not found ORDER_A")
    );
    let logs = (1..60)
        .map(|n| {
            format!(
                "INFO payment processing complete for invoice_{:03} at cashier_{:03}\n",
                n * n,
                (n * 17) % 13
            )
        })
        .collect::<String>()
        + "WARN invoice_6201 missing\nCaused by: closing account\n";
    let output = d.ok(&["pack", "logs"], &logs);
    assert!(
        output.len() * 2 < logs.len()
            && output.contains("invoice_3481")
            && output.contains("WARN invoice_6201 missing\nCaused by: closing account")
    );
    assert_eq!(d.ok(&["original", id(&output)], ""), logs);
}

#[test]
fn detect_does_not_run_commands_or_interpret_scripts() {
    let d = Temp::new();
    for (mode, cases) in [
        (
            "tests",
            &[
                "go test -v",
                "node --test",
                "pnpm exec vitest",
                "python3 -m pytest",
                "uv run pytest",
                "pytest",
                "mvn test",
                "./gradlew :app:testDebugUnitTest",
                "swift test",
                "ctest --output-on-failure",
                "bundle exec rspec",
                "vendor/bin/phpunit",
                "php artisan test",
                "rebar3 eunit",
                "mix test",
                "cabal v2-test",
                "stack test",
                "bats spec",
                "npx jest",
            ][..],
        ),
        (
            "build",
            &[
                "cmake --build build",
                "xcodebuild -scheme Demo build",
                "gradle assembleDebug",
                "npx react-native build-android",
                "swift build",
                "ghc --make Demo.hs",
                "go build ./...",
            ],
        ),
        (
            "lint",
            &[
                "tsc",
                "shellcheck batch.sh",
                "clang++ -fsyntax-only main.cpp",
                "swiftlint",
                "ruby -c file.rb",
            ],
        ),
        (
            "infra",
            &[
                "terraform plan",
                "tofu validate",
                "docker pull repo",
                "docker compose build",
                "aws s3 sync src dst",
                "az storage blob upload",
                "apt-get install docker-ce",
                "pip install example",
            ],
        ),
        (
            "ml",
            &[
                "nvidia-smi",
                "hf download sample",
                "ollama pull demo",
                "llama-bench -m example.gguf",
                "nvcc --compile a.cu",
            ],
        ),
        (
            "raw",
            &[
                "sh -c echo",
                "bash check.sh",
                "unknown",
                "ruby app.rb",
                "react-native start",
                "cargo test --message-format=json",
                "eslint -f json",
                "go test -json",
                "git diff --word-diff",
                "pytest --junitxml=o",
                "ctest --show-only=json-v1",
                "swift test --list-tests",
                "docker login",
                "terraform show",
                "terraform plan -json",
                "terraform apply",
                "aws configure",
                "aws s3 sync src dst --output json",
                "az account show",
                "nvidia-smi -l 1",
                "vllm serve model",
                "ollama run demo",
                "node --test --test-reporter=json",
            ],
        ),
    ] {
        for cmd in cases {
            let mut args = vec!["detect", "--"];
            args.extend(cmd.split_ascii_whitespace());
            assert_eq!(d.ok(&args, "").trim(), mode, "{cmd}");
        }
    }
    assert_eq!(d.ok(&["detect", "--", "touch", "marker"], ""), "raw\n");
    assert!(!d.0.join("marker").exists());
}

#[test]
fn compatibility_never_drops_failed_or_interrupted_tests() {
    let d = Temp::new();
    for (pass, problem) in [
        (
            "=== RUN   TestCart\n--- PASS: TestCart (0.03s)\n",
            "=== RUN   TestDB\n--- FAIL: TestDB (0.01s)\n",
        ),
        (
            "Test Case 'check' started.\nTest Case 'check' passed (0.05 seconds).\n",
            "Test Case 'charge' started.\nnetwork lost\n",
        ),
        (
            " Start 1: foo\n1/1 Test #1: foo ..... Passed 0.03 sec\n",
            " Start 2: bar\n2/2 Test #2: bar ***Failed\n",
        ),
        (
            "ok 7 - paid\n",
            "not ok 8 - unpaid\nok 9 - broken # SKIP ticket\n",
        ),
        (
            "org.billing.CartTest > fee PASSED\n",
            "org.billing.CartTest > sum FAILED\n  at CartTest.kt:11\n",
        ),
        (
            "billing_tests: amount_test...ok\n",
            "billing_tests: charge_test...*failed*\n",
        ),
        (
            "Invoice#test_amount = 0.01 s = .\n",
            "Invoice#test_total = 0.03 s = F\n",
        ),
        ("invoice: OK\n", "total: FAIL\n"),
        ("✓ discount 20ms\n", "⨯ charge was rejected\n"),
    ] {
        let raw = pass.repeat(28) + problem;
        let out = d.ok(&["pack", "tests"], &raw);
        assert!(
            out.ends_with(problem) && out.contains("28 passing tests"),
            "{out}"
        );
        assert_eq!(d.ok(&["original", id(&out)], ""), raw);
    }
}

#[test]
fn maven_success_requires_matching_test_class_and_all_counters() {
    let d = Temp::new();
    let raw="[INFO] Running org.Foo\n[INFO] Tests run: 4, Failures: 0, Errors: 0, Skipped: 0, Time elapsed: 1.2 s -- in org.Foo\n".repeat(20)+
    "[INFO] Running org.Bar\n[ERROR] Tests run: 1, Failures: 1, Errors: 0, Skipped: 0, Time elapsed: 1.0 s -- in org.Bar\n";
    let out = d.ok(&["pack", "tests"], &raw);
    assert_eq!(out.matches("org.Foo 4 passed 1.2s").count(), 20);
    assert!(out.contains("Failures: 1") && out.contains("org.Bar"));
}

#[test]
fn concise_patch_keeps_both_files_actual_edits_and_word_diff() {
    let d = Temp::new();
    let patch = |name: &str| {
        format!(
            "diff --git a/{name} b/{name}\nindex abcd123..aaaa222 100644\n--- a/{name}\n+++ b/{name}\n@@ -1,2 +1,2 @@\n line\n-old\n+new\n"
        )
    };
    let src = patch("src/alpha.rs") + &patch("src/beta.rs");
    let out = d.ok(&["pack", "git"], &src);
    assert!(
        out.contains("2 files:")
            && out.contains("src/alpha.rs")
            && out.contains("src/beta.rs")
            && out.contains("-old\n+new")
    );
    assert_eq!(d.ok(&["original", id(&out)], ""), src);
    let words = src.replace("-old\n+new", " [-old-]{+new+}");
    assert_eq!(d.ok(&["pack", "git"], &words), words);
    let changed = src.replacen("+new", "+other", 1);
    let both = d.ok(&["pack", "git"], &changed);
    assert!(both.contains("+other") && both.contains("+new") && !both.contains("2 files:"));
}

#[test]
fn progress_keeps_terminal_states_rollbacks_and_measurements() {
    let d = Temp::new();
    let aws = (0..55)
        .map(|i| format!("Completed {i} MiB/120 MiB with 1 file(s) remaining\r"))
        .collect::<String>()
        + "AccessDenied: charge\n";
    let ml = (0..35)
        .map(|i| format!("Loading checkpoint shards: {i}%|█| {i}/100\n"))
        .collect::<String>()
        + "CUDA out of memory\nloss=0.041\n";
    let terraform = (0..30)
        .map(|i| format!("aws_instance.pool[{i}]: Refreshing state... [id=i-{i}]\n"))
        .collect::<String>()
        + "-/+ resource \"db\" # must be replaced\nPlan: 1 to add, 0 to change, 1 to destroy.\n";
    for (kind, raw, markers) in [
        (
            "infra",
            aws,
            ["Completed 0 ", "Completed 54 ", "AccessDenied: charge"],
        ),
        ("ml", ml, ["34%|", "CUDA out of memory", "loss=0.041"]),
        (
            "infra",
            terraform,
            ["pool[25]", "must be replaced", "1 to destroy"],
        ),
    ] {
        let shown = d.ok(&["pack", kind], &raw);
        assert_eq!(d.ok(&["pack", "auto"], &raw), shown);
        for t in markers {
            assert!(shown.contains(t), "{t}");
        }
        assert_eq!(d.ok(&["original", id(&shown)], ""), raw);
    }
    let unknown = "terminal\rrepaint\r".repeat(90);
    let secret = "deadbeef: Pull complete\n".repeat(30) + "Authorization: [redacted]\n";
    for text in [&unknown, &secret] {
        assert_eq!(d.ok(&["pack", "infra"], text), *text);
    }
}

#[test]
fn shared_search_never_assumes_a_matching_tail_or_cycle() {
    let d = Temp::new();
    let hits = |name: &str| {
        (1..100)
            .map(|i| format!("{name}:{i}:call(var_{}, {});\n", i * i, i % 5))
            .collect::<String>()
    };
    let pair = hits("a.rs") + &hits("b.rs");
    let out = d.ok(&["pack", "search"], &pair);
    assert!(
        out.contains("same hits in 2 files") && out.contains("cycle ") && out.contains("var_9801")
    );
    let changed = pair.replacen("var_9801, 4", "var_9801, 9001", 1);
    let result = d.ok(&["pack", "search"], &changed);
    assert!(result.contains("9001") && !result.contains("same hits in 2 files"));
    assert_eq!(d.ok(&["original", id(&result)], ""), changed);
}

#[test]
fn pytest_separates_captured_text_and_keeps_the_actual_diagnostic() {
    let d = Temp::new();
    let raw="================= FAILURES =================\n________________ test_invoice _________________\nsmall tests/invoice.py:27: in test_invoice\n".to_owned()+&"    helper(x)\n".repeat(55)+"E   AssertionError: expected 15, got 3\n----------- Captured stderr call -----------\nE this is stderr\n1 failed in 0.03s\n";
    let out = d.ok(&["pack", "tests"], &raw);
    assert!(
        out.contains("small tests/invoice.py:27")
            && out.contains("AssertionError: expected 15, got 3")
            && out.contains("stderr:\nE this is stderr")
            && out.contains("1 failed")
    );
    assert_eq!(d.ok(&["original", id(&out)], ""), raw);
}

#[test]
fn command_routes_are_literal_and_do_not_spawn_programs() {
    use std::ffi::OsString;
    for line in include_str!("commands.txt").lines() {
        let (expected, rest) = line.split_once(' ').unwrap();
        let args = rest
            .split_ascii_whitespace()
            .map(OsString::from)
            .collect::<Vec<_>>();
        let kind = alpress::Kind::detect(&args);
        assert_eq!(kind.map_or("raw", alpress::Kind::label), expected, "{rest}");
    }
}

#[test]
fn project_commands_take_the_longest_explicit_prefix() {
    let dir = Temp::new();
    let rules = "build=team,tests=team check,build=pytest,logs=sh,build=touch";
    for (args, label) in [
        (&["team", "check", "unit"][..], "tests"),
        (&["team", "checklist"], "build"),
        (&["team", "check", "--json"], "raw"),
        (&["pytest", "-v"], "tests"),
        (&["sh", "-c", "true"], "raw"),
        (&["touch", "marker"], "build"),
        (&["teammate", "check"], "raw"),
    ] {
        let result = dir
            .command()
            .env("ALPRESS_COMMANDS", rules)
            .args(["detect", "--"])
            .args(args)
            .output()
            .unwrap();
        assert!(result.status.success());
        assert_eq!(
            String::from_utf8(result.stdout).unwrap().trim(),
            label,
            "{args:?}"
        );
    }
    assert!(!dir.0.join("marker").exists());
    let script = dir.0.join("team");
    fs::write(&script, "#!/bin/sh\ncat log\necho note >&2\nexit 9\n").unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o700)).unwrap();
    let input = "test sample ... ok\n".repeat(100) + "test checkout ... FAILED\n";
    fs::write(dir.0.join("log"), &input).unwrap();
    let result = dir
        .command()
        .env("ALPRESS_COMMANDS", rules)
        .args(["run", "--", "./team", "check"])
        .output()
        .unwrap();
    assert_eq!(result.status.code(), Some(9));
    assert_eq!(result.stderr, b"note\n");
    let shown = String::from_utf8(result.stdout).unwrap();
    assert!(shown.contains("checkout ... FAILED"));
    assert_eq!(dir.ok(&["original", id(&shown)], ""), input);
}

#[test]
fn build_metadata_never_hides_module_failures_or_focused_rows() {
    let dir = Temp::new();
    let mut src = String::from("[INFO] Scanning for projects...\n");
    for i in 1..=20 {
        src.push_str(&format!("[INFO] ------------------------------------------------------------------------\n[INFO] Building 작업-{i}                 [{i}/20]\n[INFO] --- compile:1.2:run (run) @ 작업-{i} ---\n[INFO] \n"));
    }
    src.push_str("[INFO] 경고: 설정 오류\n[ERROR] app/Main.java:94\n    at service.run(App.java:10)\n[INFO] BUILD FAILURE\n");
    let packed = dir.ok(&["pack", "build", "--keep", "작업-17"], &src);
    for needle in [
        "[INFO] Building 작업-17                 [17/20]",
        "compile:1.2:run (run) @ 작업-1",
        "작업-20 [20/20]",
        "[INFO] 경고: 설정 오류",
        "[ERROR] app/Main.java:94",
        "    at service.run(App.java:10)",
        "[INFO] BUILD FAILURE",
    ] {
        assert!(packed.contains(needle), "{needle}");
    }
    assert_eq!(dir.ok(&["original", id(&packed)], ""), src);
    let success = src.replace("[INFO] BUILD FAILURE", "[INFO] BUILD SUCCESS");
    let view = dir.ok(&["pack", "build"], &success);
    assert!(view.ends_with("[INFO] BUILD SUCCESS\n"));
    let partial = src.replace("[INFO] BUILD FAILURE\n", "");
    assert_eq!(dir.ok(&["pack", "build"], &partial), partial);
    let patch = src + "diff --git a/x b/x\n+code\n";
    assert_eq!(dir.ok(&["pack", "tests"], &patch), patch);
}

#[test]
fn preserve_gradle_failure_stream_and_instrumentation_codes() {
    let dir = Temp::new();
    let tasks = (0..60)
        .map(|i| format!("> Task :core:task{i} UP-TO-DATE\n"))
        .collect::<String>();
    let src = format!(
        "{tasks}> Task :app:warnCache FROM-CACHE\n> Task :app:lint FAILED\nINSTRUMENTATION_STATUS: class=app.Cart\nINSTRUMENTATION_STATUS: stream=stack\nINSTRUMENTATION_STATUS_CODE: -2\nApp.kt:12: warning: connection lost\n{tasks}BUILD FAILED in 45s\n"
    );
    for kind in ["tests", "lint", "build"] {
        let out = dir.ok(&["pack", kind], &src);
        for value in [
            "> Task :app:warnCache FROM-CACHE",
            "> Task :app:lint FAILED",
            "class=app.Cart",
            "INSTRUMENTATION_STATUS: stream=stack",
            "INSTRUMENTATION_STATUS_CODE: -2",
            "App.kt:12: warning: connection lost",
            "BUILD FAILED in 45s",
        ] {
            assert!(out.contains(value), "{kind} {value}");
        }
        assert_eq!(dir.ok(&["original", id(&out)], ""), src);
    }
}

#[test]
fn ctest_keeps_failure_retries_and_nested_output() {
    let dir = Temp::new();
    let events = (1..=80)
        .map(|i| format!("update sequence {i}\n"))
        .collect::<String>();
    let src = format!(
        "Test project /work\nStart 9: calculation\n1/1 Test #9: calculation ...***Failed 0.01 sec\n{events}경고 guard #45\n100% tests passed, 0 tests failed out of 1\nERROR math.cpp:42\nStart 9: calculation\nTest #9: calculation ... Passed 0.02 sec\n100% tests passed, 0 tests failed out of 1\nTotal Test time (real) = 0.03 sec\n"
    );
    let out = dir.ok(&["pack", "tests", "--keep", "sequence 29"], &src);
    for value in [
        "sequence 29",
        "경고 guard #45",
        "math.cpp:42",
        "calculation ...***Failed",
        "calculation ... Passed",
    ] {
        assert!(out.contains(value), "{value}");
    }
    assert_eq!(out.matches("Start 9: calculation").count(), 2);
    assert_eq!(out.matches("100% tests passed").count(), 2);
    assert_eq!(dir.ok(&["original", id(&out)], ""), src);
}

#[test]
fn pytest_only_elides_same_diagnostic_in_the_same_case() {
    let dir = Temp::new();
    let src="================= FAILURES =================\n________________ test_total _________________\n".to_string()+&"    compute(10)\n".repeat(30)+"E  AssertionError: invalid total\nlib/cost.py:18: AssertionError: invalid total\n________________ test_quantity _________________\nlib/cart.py:19: AssertionError: invalid total\n2 failed in 1.20s\n";
    let out = dir.ok(&["pack", "tests"], &src);
    assert_eq!(out.matches("AssertionError: invalid total").count(), 2);
    assert!(
        out.contains("lib/cost.py:18\n")
            && out.contains("lib/cart.py:19: AssertionError: invalid total")
    );
    assert_eq!(dir.ok(&["original", id(&out)], ""), src);
}

#[test]
fn search_outline_keeps_locations_diagnostics_and_replay() {
    let dir = Temp::new();
    let mut source = String::new();
    for i in 1..=35 {
        let value = if i == 15 {
            "error in payload"
        } else {
            "archived message"
        };
        source += &format!(
            "ui/labels.ts:{}:export const label_{i} = \"{value} {}\";\n",
            i * 3,
            i * i
        );
    }
    source += "ui/labels.ts:204:export const cost = lookup('pending');\n";
    source += "ui/labels.ts:205:export const link = \"next\"; // not a literal-only line\n";
    source += "cart.ts:5:export const region = '서울';\n";
    let view = dir.ok(
        &["pack", "search", "--outline", "--keep", "message 529"],
        &source,
    );
    assert!(view.contains("[export const names only]"), "{view}");
    assert!(view.contains("ui/labels.ts:45:export const label_15 = \"error in payload 225\";"));
    assert!(view.contains("ui/labels.ts:69:export const label_23 = \"archived message 529\";"));
    assert!(view.contains("cost = lookup('pending')"));
    assert!(view.contains("not a literal-only line"));
    assert!(view.contains("region = '서울'"));
    assert!(!view.contains("archived message 324"));
    for i in 1..=35 {
        if i != 15 {
            assert!(view.lines().any(|l| l == format!("{} label_{i}", i * 3)));
        }
    }
    assert_eq!(dir.ok(&["original", id(&view)], ""), source);
    let full = dir.ok(&["pack", "search"], &source);
    assert!(!full.contains("names only"));
    let raw = dir.ok(
        &["run", "--outline", "--kind", "search", "--", "cat"],
        &source,
    );
    assert!(raw.contains("names only") && raw.contains("error in payload 225"));
    assert_eq!(dir.ok(&["original", id(&raw)], ""), source);
    assert_eq!(
        dir.ok(&["raw", "--", "printf", "%s", "--outline"], ""),
        "--outline"
    );
}

#[test]
fn git_outline_retains_each_subject_and_falls_back_for_bodies() {
    let d = Temp::new();
    let raw = (1..=18)
        .map(|i| {
            format!(
                "commit {i:07x}{}\nAuthor: Example\nDate:   Today\n\n    change in package {i}\n\n",
                "a".repeat(33)
            )
        })
        .collect::<String>();
    let display = d.ok(&["pack", "git", "--outline"], &raw);
    assert!(display.contains("[subjects only]"), "{display}");
    assert_eq!(display.matches("change in package ").count(), 18);
    assert_eq!(d.ok(&["original", id(&display)], ""), raw);
    let kept = d.ok(&["pack", "git", "--outline", "--keep", "0000002"], &raw);
    assert!(kept.contains("0000002"));
    let multi = raw.replacen("package 3\n", "package 3\n\n    Another note here\n", 1);
    let fallback = d.ok(&["pack", "git", "--outline"], &multi);
    assert!(fallback.contains("Another note here") && !fallback.contains("[subjects only]"));
    assert!(
        d.ok(&["pack", "git"], &raw)
            .contains("0000003 change in package 3")
    );
}
