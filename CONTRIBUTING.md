# Contributing to AlPress

[English](README.md) · [한국어](README.ko.md) · [Command guide](CLI.md)

## Start with a small failure

A useful first contribution is a synthetic example of output a filter mishandles. Explain the command, the expected review text, and the line you would need to fix the failure. Reduce it to the smallest useful case. Include the platform and `alpress --version`.

Write your own examples. Replace project identifiers, names, file paths and addresses with fictional values. Please keep customer data, private transcripts, credentials, real build archives and local history out of issues, commits and pull requests.

## Add or update a filter

1. Run `alpress detect -- PROGRAM ARG`. This checks routing without launching the program. Add a positive case and a pass-through case to [tests/commands.txt](tests/commands.txt) for new command routes.
2. Check [src/filters.rs](src/filters.rs) for command families, [src/commands.rs](src/commands.rs) for argument handling and [src/policy.rs](src/policy.rs) for shared checks. Keep changes specific to the observed output format. Preserve actionable lines, literal `--keep` matches and the order of changes.
3. Add a test in [tests/terminal.rs](tests/terminal.rs). Include a failure or warning, a nearby line with an irregular value, and a case that must pass through. For compressed text, assert that the ID replays the exact input. Include the ID when comparing sizes.
4. Optional examples live in [examples/cases.py](examples/cases.py). Define meaningful markers before measuring, including exceptions that appear late. Separate any first-delivery counts from later rereads.
5. Update the English and Korean guides if the user-facing behavior changes.

## Local checks

Rust 1.89 or newer, rustfmt and Clippy are required for the complete checks. Python 3.10+ runs the optional example suite. The tests create temporary local workspaces.

```sh
cargo fmt --all -- --check
cargo clippy --offline --locked --all-targets -- -D warnings
cargo test --offline --locked
cargo build --release --offline --locked
python3 examples/showcase.py
```

## Source and licensing

Contribute work you have permission to distribute under [Apache-2.0](LICENSE). Identify the source and license of any third-party material, including fixtures, and preserve applicable attribution and notices. Explain changes to externally sourced files. If permission is unclear, describe the behavior and submit an original example first.

## 한국어 기여 안내

잘못 압축되는 상황을 짧은 예제로 만들어 주세요. 사용한 명령, 운영체제, 버전, 사라지면 안 되는 진단 문구를 적어 주세요. 실제 로그·고객 정보·인증정보·로컬 저장 기록은 올리지 마세요.

명령 추가 시 필터를 고르는 경우와 원문을 통과시키는 경우를 모두 검사합니다. 실패 문구, 불규칙한 값, `--keep`으로 지정한 줄과 원문 복원을 확인하세요. 위 명령으로 테스트를 실행하고 사용법이 바뀌면 한국어와 영어 안내를 함께 갱신해 주세요.

Apache-2.0으로 제공할 권리가 있는 자료만 기여해 주세요. 외부 코드와 예제는 출처와 라이선스를 알리고 요구되는 고지를 유지하세요. 권한이 명확하지 않으면 문제 상황과 직접 만든 예제부터 공유해 주세요.
