# AlPress CLI · Command guide / 명령어 가이드

[English quick start](README.md) · [한국어 빠른 시작](README.ko.md) · [Runnable examples](examples/README.md)

터미널 출력이 AI 코딩 도구에 들어가기 전에 반복을 줄입니다. 알프레스 자체는 모델 호출, 가입, API 키와 네트워크가 필요 없습니다. 실행하는 프로그램이 사용하는 서버와 비용은 별개입니다. 이 도구는 자동으로 셸이나 코딩 도구의 설정을 바꾸지 않습니다.

## 사용법

```sh
alpress run -- git status
alpress run -- git diff
alpress run -- cargo test
alpress run -- pytest
alpress run --keep checkout -- cargo test
alpress run -- rg -n 'checkout' src
alpress run -- pnpm test
alpress savings
alpress savings --json
```

- `run`은 프로그램과 인자를 그대로 실행하고 표준 출력만 검사합니다. 표준 오류와 자식 프로세스 종료 코드는 유지합니다. 프로그램이나 형식을 알 수 없으면 원문을 보냅니다.
- `pack`은 표준 입력을 받습니다. 종류는 `tests`, `build`, `lint`, `logs`, `git`, `search`, `infra`, `ml`입니다. `auto`는 익숙한 형식일 때만 필터를 고릅니다. `next-build`도 지원합니다.
- 표준 오류를 함께 처리하려면 bash 또는 zsh에서 `set -o pipefail`을 먼저 사용하고 `pnpm build 2>&1 | alpress pack build`처럼 연결합니다.
- `alpress raw -- git diff`는 가공하지 않습니다. 패치 적용, 파일 생성, 기계가 읽을 JSON, 대화형 실행, 계속 갱신되는 로그에는 원래 명령 또는 `alpress raw`를 사용하세요.
- 출력을 줄인 경우 첫 줄에 `alpress original` 명령과 참조 ID가 나타납니다. **같은 작업 디렉터리**에서 표시된 명령을 그대로 실행하면 원문을 복원합니다. 끝에 `10 30`을 추가하면 10~30번째 줄만 읽습니다.
- `alpress pack logs --keep '주문번호'`처럼 지정하면 일치하는 줄을 별도로 남깁니다. `alpress original ID --find '주문번호'`는 같은 문자열이 있는 줄과 앞뒤 한 줄만 줄 번호와 함께 보여줍니다. 대소문자를 구분합니다. 명령행에는 키나 비밀을 입력하지 마세요.
- 검색 결과의 `[line A B]`에서 A, B는 각 행에 대응하는 `{A}`, `{B}` 값입니다. `⟨cycle …⟩`은 적힌 순서대로 반복합니다. 검색 결과에서 `[line ⟨1⟩ ⟨2⟩]`가 보이면 줄 번호 다음의 값 두 개를 위 구문의 ⟨1⟩, ⟨2⟩ 자리에 순서대로 대입합니다. 일정한 숫자열은 시작과 끝, 증가 폭으로 표시합니다. 불규칙한 값은 생략하지 않습니다.
- `alpress savings`는 현재 폴더에 남아 있는 원문의 압축 횟수를 합산합니다. 같은 작업 폴더에 같은 원문이 반복되면 원본 한 건과 참조 ID를 재사용합니다. `compressed`는 압축 횟수이고 `uniqueOriginals`는 저장된 원문 수입니다. 원문 크기에서 전달한 크기와 재조회한 크기를 빼고 4바이트당 1토큰으로 환산한 추정치입니다. 모델 요금과 구독 한도 절약을 보장하지 않습니다.
- 이 CLI는 터미널 출력 전용입니다. 0.2.x 버전에서 문서를 처리하던 숫자 인자 방식은 지원하지 않습니다.

## Outline

`--outline`은 선택 사항입니다. `run` 바로 뒤 또는 `pack`의 출력 종류 뒤에 놓습니다. `--keep`을 지정하면 일치하는 원문 줄도 유지합니다.

```sh
alpress run --outline -- git log -n 40
alpress run --outline --kind search --keep invoice -- rg -n 'export const' src
alpress pack search --outline < matches.txt
```

- 같은 파일에 같은 종류의 단순 문자열 선언이 여덟 건 이상 이어질 때는 `[export const names only]`처럼 표시하고 줄 번호와 변수명을 나열할 수 있습니다. 문자열 값은 원문에서 확인하세요. 식, 주석, 진단 문구와 다른 파일은 묶음을 끊습니다.
- 단일 행 제목으로 구성된 기본 Git 이력 네 건 이상에서는 `[subjects only]`와 함께 제목을 순서대로 보여 줄 수 있습니다. 커밋 ID가 필요하면 기본 모드 또는 원문으로 돌아가세요.
- CTest의 중복 시작 행과 반복되는 탐색 경로 정리, Git의 변경 상태 제목 단축은 기본 모드에서도 동작합니다.

Use the optional flag immediately after `run` or the `pack` kind and before `--keep`. The planner can still choose a smaller ordinary review or pass the input through.

- A group of at least eight matching single-line `const`, `let` or `var` string declarations can become a list of source line numbers and identifiers. Simple exported declarations are included. The heading marks the omitted string values. A file boundary, expression, comment or diagnostic ends the group.
- A plain Git log with four or more single-line subjects can become a subject list without commit hashes. Use the default view for IDs and the replay command for the complete log.
- Both modes shorten common Git status headings and redundant CTest starts. Retries and unmatched starts keep their framing. The Rust library exposes the optional view as `plan_outline`. Library callers must provide their own original storage.

## 명령별 지원 범위 · Command coverage

`alpress detect -- PROGRAM ARG`는 명령을 실행하지 않고 예상 필터를 보여줍니다. `raw`는 자동 필터가 꺼져 있다는 뜻입니다. 인식한 명령도 결과가 짧거나 형식이 낯설면 원문으로 보냅니다. 사용하는 언어와 도구가 같아도 실행 옵션과 출력 형식에 따라 결과가 달라집니다.

| 대상 / Toolchain | 명령 예시 / Example commands |
|---|---|
| Go, Rust, Python | `go test -v`, `cargo test`, `python3 -m pytest`, `python3 -m unittest` |
| JavaScript, TypeScript, React Native | `node --test`, `npx jest`, `pnpm exec vitest`, `tsc`, `npx react-native build-android` |
| JVM, Android, Swift | `mvn test`, `./gradlew :app:testDebugUnitTest`, `swift build`, `swift test`, `xcodebuild test` |
| C, C++ | `cmake --build build`, `ctest --output-on-failure`, `clang++ -fsyntax-only file.cpp` |
| Ruby, PHP, shell | `bundle exec rspec`, `php artisan test`, `vendor/bin/phpunit`, `bats tests`, `shellcheck check.sh` |
| Erlang, Elixir, Haskell | `rebar3 eunit`, `mix test`, `cabal test`, `stack test` |
| 설치, 컨테이너 / Packages and containers | `apt-get install`, `pip install`, `docker pull`, `docker compose build` |
| 인프라 / Infrastructure | `terraform plan`, `tofu plan`, `aws s3 sync`, `az storage blob upload`, `az acr build` |
| GPU, AI | `nvidia-smi` (단발 조회), `nvcc --compile`, `hf download`, `ollama pull`, `llama-bench -m` |

인프라 작업을 실행할 필요 없이 저장한 텍스트로 먼저 검토하세요. `infra`는 레이어와 전송 진행률, Terraform 상태 갱신을 묶습니다. `ml`은 모델 다운로드, 체크포인트 로딩, 반복되는 CUDA 레이어 배정, NVIDIA 표의 중복 머릿글을 처리합니다. 학습 지표, GPU 측정값, 변경 계획과 경고는 검토용 출력에서 확인합니다. 전체 계획은 원본으로 검토하세요. `run`은 전달한 명령을 실제로 실행하므로 배포·권한 변경·인증이나 장시간 실행되는 서버에는 사용하지 마세요. 셸 스크립트 본문을 해석하지 않습니다.

```sh
alpress detect -- docker pull demo
alpress detect -- terraform plan
alpress detect -- aws s3 sync src dst
alpress detect -- az storage blob upload
alpress pack auto < build.log
alpress pack tests < check.tap
alpress pack infra --keep 'destroy' < plan.log
alpress pack ml --keep 'CUDA' < model.log
```

`detect` prints the proposed filter without running the program. `run` executes the requested command, with its normal permissions and side effects. A matched command may still produce raw output. Use `pack auto` on finite plain text or pick a specific filter. For shell scripts, use saved TAP output. For vLLM, llama.cpp and CUDA, review non-sensitive logs with `pack ml`. Numeric GPU measurements and loss values stay visible. Use the original for deployment decisions. Interactive sessions, streaming servers and machine-readable data need raw output. Some tools write to stderr, which `run` passes through. The CLI stores compacted originals in plaintext on this computer with a 24-hour expiry. Deletion is lazy. Never send credentials or confidential logs into this workflow.

### 프로젝트 전용 명령 · Project commands

```sh
alpress detect -- uv run --frozen python3 -m pytest -q
alpress detect -- pnpm --filter api exec vitest run
ALPRESS_COMMANDS='tests=team check,build=team bundle' alpress detect -- team check unit
```

`ALPRESS_COMMANDS`에 `필터=실행파일명 인자`를 쉼표로 구분해 적습니다. 실행 파일은 경로를 뺀 이름으로 적으세요. 기본 규칙이 없는 명령에서 공백 단위로 정확히 일치하는 가장 긴 앞부분을 선택합니다. 위 예시에서 `team check unit`은 `tests`가 되고 `team checklist`는 일치하지 않습니다. `detect`로 확인하고 같은 환경 변수를 지정해 `run`을 쓰세요. 와일드카드, 따옴표 해석, 셸 코드는 지원하지 않습니다. JSON이나 대화형 실행 등 보호 대상 옵션은 사용자 규칙에 우선합니다.

Set `ALPRESS_COMMANDS` to a comma-separated list of `filter=program arguments` entries. Use the program basename and literal, space-separated tokens. The longest matching prefix wins for unrecognized commands. Keep the same variable set for `run`. Built-in routes and safety checks take priority. No globbing or shell expansion takes place. For a saved log, choose `pack auto` or a specific filter. To reopen an unexpired record from a previous version, use `alpress original ID` in its original directory.

### What we test · 검증 범위

[명령 조합 212개](tests/commands.txt)로 필터 선택 173건과 원문 전달 39건을 검사합니다. 인자 해석을 확인하는 테스트라서 해당 도구를 실행하지 않습니다. [출력 예제](examples/README.md)는 직접 생성한 텍스트를 실제 CLI에 전달해 결과와 복원 여부를 확인합니다. 특정 클라우드, GPU 또는 개발 환경 전체의 지원을 보장하지 않습니다.

The [routing matrix](tests/commands.txt) checks 173 filter selections and 39 pass-throughs without launching the named programs. The [example suite](examples/README.md) feeds synthetic captures to the actual CLI and checks the output and replay. A recognized command can still produce a format the CLI leaves alone.

## 압축 후에 남는 정보

- Cargo 테스트는 실패한 테스트 이름, 진단 내용, 결과별 개수를 남깁니다. pytest는 테스트 도구 내부의 반복 호출을 줄이고 사용자 코드의 오류 위치와 예외, 마지막 호출을 남깁니다. 중간 호출 전체를 확인하려면 `original`을 사용하세요.
- Git 로그는 명령이 반환한 커밋을 순서대로 보여줍니다. 같은 출력 안에서 앞 7자리가 겹치면 12자리까지 늘리고 필요하면 전체 해시를 표시합니다. Git diff는 중복된 파일 경로와 인덱스 정보를 줄입니다. `파일:줄`은 첫 변경 위치를, `@이전>이후`는 다음 변경 위치를 나타냅니다. 여러 파일에서 같은 변경이 반복되면 파일 목록 아래에 한 번만 표시합니다. 패치 적용에는 원문을 사용하세요.
- 일치하는 내용이 반복되는 검색 결과는 줄 번호들을 함께 표시합니다. 경고가 있는 줄은 경로와 함께 남깁니다. 반복 로그의 표에는 달라진 값을 순서대로 표시합니다.
- 짧은 출력은 복원 안내를 추가하는 것만으로 커질 수 있습니다. AlPress는 이 비용과 반복 구분 기호를 고려해 원문을 그대로 보낼 수 있습니다. 실제 토큰 수는 사용하는 모델에 따라 달라집니다.

## 저장과 삭제

압축이 성공하면 원문을 사용자 홈의 `~/.alpress-output-v1`에 평문으로 보관합니다. 원문을 외부에 보내지 않습니다. 사용자 전용 폴더와 파일 권한을 사용합니다. 같은 OS 계정의 프로그램은 원문을 읽을 수 있습니다. 민감한 로그에는 기본 명령이나 `ALPRESS_NO_STORE=1 alpress run -- …`을 사용하세요. 이때 출력도 그대로 통과합니다.

원문은 최초 저장 24시간 뒤 만료됩니다. 같은 내용을 다시 줄여도 보관 기간은 늘어나지 않습니다. 만료된 내용은 해당 기록을 조회하거나 새 원문을 저장하거나 `savings` 또는 `clear`를 실행할 때 정리됩니다. 즉시 지우려면 같은 디렉터리에서 `alpress clear`를 실행하세요. 캐시 전체는 최대 64 MiB, 512건입니다. 저장 불가, 잘못된 UTF-8, 바이너리, 4 MiB 초과 또는 줄바꿈 80,000개 이상 입력은 그대로 통과합니다.

## 코딩 에이전트

필요하면 프로젝트의 코딩 지침에 다음 문장을 추가하세요. 자동 실행이나 훅 등록은 필요 없습니다.

> 터미널 결과를 사람이 검토할 때만 alpress run -- 으로 지원되는 테스트·검색·Git 명령을 실행한다. 패치 적용, 파이프 입력, 비밀이 담긴 자료는 원래 명령을 사용한다. 원문이 필요하면 출력 첫 줄의 alpress original 명령으로 확인한다. 이미 압축된 출력에는 다른 필터를 덧씌우지 않는다.

## English command reference

The public CLI handles terminal output. The numeric document budget argument from 0.2.x is unavailable.

Use `alpress run -- PROGRAM ARGS` to run a supported command. The wrapper reduces standard output for human review, leaves stderr alone and preserves the process exit status. Use `alpress pack KIND` for piped data. Known formats include passing test rows, build entries, repeated diagnostic messages, consecutive identical log lines, Git context and file-grouped search matches. Keep raw output for machine consumption.

Use `--keep TEXT` before the program separator or after the pack kind to keep literal matches visible. Use `alpress original ID --find TEXT` to read just matching lines with one neighbor on either side. In search tables, substitute each row's values into the labeled slots. A cycle repeats in order. A shared change applies to all listed files. Do not pass secrets in arguments. An exact repeat in the same working directory reuses its reference. `compressed` counts emissions while `uniqueOriginals` counts stored originals.

Test output keeps failure details and folds routine Cargo entries and internal pytest frames. Use `alpress original ID` to inspect the full call chain. Git history preserves the requested commit list and lengthens ambiguous hash prefixes within that output. Changes and diagnostics stay visible. Repeated search hits can share a list of line numbers. Log tables keep the variable fields in order. Very short outputs may pass through unchanged to avoid the cost of a retrieval reference.

The CLI makes no model calls. A child program may still access the network. No hooks or global command rewrites are installed. Reopen the original from the same working directory using `alpress original ID` or add inclusive line numbers. `alpress savings --json` counts bytes read back against gross savings. Estimates use four bytes per token.

Compressed outputs leave a private, unencrypted local copy under `~/.alpress-output-v1`. Records expire 24 hours after first storage. The next lookup of an expired record, new snapshot or inventory operation removes it. Run `alpress clear` to delete this folder's saved outputs immediately. Use `alpress raw -- PROGRAM ARGS` or set `ALPRESS_NO_STORE=1` to pass output through without storage.
