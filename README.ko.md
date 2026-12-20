<picture>
  <source media="(prefers-color-scheme: dark)" srcset="./brand/alpress-wordmark-dark.svg">
  <img src="./brand/alpress-wordmark.svg" alt="AlPress" width="258">
</picture>

[English](README.md) · [명령어 가이드](CLI.md) · [실행 예제 30개](examples/README.md) · [기여하기](CONTRIBUTING.md)

# 빌드 로그 40줄 뒤에 숨은 오류, AI에게는 몇 줄이면 충분합니다

**AlPress(알프레스)**는 터미널 출력을 내 컴퓨터에서 압축합니다. 코딩 에이전트에는 실패한 테스트와 오류 위치, 변경한 코드가 보입니다. 앞뒤 맥락이 더 필요할 때는 저장된 원문을 같은 작업 폴더에서 다시 열 수 있습니다.

**Rust · 외부 런타임 의존성 0개 · 오프라인 실행 · Apache-2.0**

[Homebrew](https://github.com/leopard627/homebrew-tap) · [crates.io](https://crates.io/crates/alpress) · [사용 가이드](https://alprouter.com/docs/alpress#cli)

## 설치

아래 방법 중 하나만 선택하세요. AlPress는 macOS와 Linux에서 가입이나 API 키 없이 실행됩니다. Windows에서는 WSL을 사용할 수 있습니다.

**Homebrew**

```sh
brew install leopard627/tap/alpress
```

**Cargo** (Rust 1.89 이상)

```sh
cargo install alpress --locked
```

**설치 확인**

```sh
alpress --version
alpress detect -- cargo test
```

두 번째 명령은 실제 테스트를 실행하지 않고 `tests`를 출력합니다. 이전 버전이 보이면 `type -a alpress`로 실행 경로를 확인하세요. Homebrew로 설치했다면 `brew update && brew upgrade leopard627/tap/alpress`로 업데이트하고, Cargo로 설치했다면 같은 설치 명령을 다시 실행하세요.

<details>
<summary>소스 빌드와 macOS 직접 다운로드</summary>

```sh
git clone --branch v0.3.0 --depth 1 https://github.com/leopard627/AlPress-CLI.git
cd AlPress-CLI
cargo install --path . --locked --offline
```

[macOS ZIP과 체크섬](https://github.com/leopard627/AlPress-CLI/releases/tag/v0.3.0)은 Apple Silicon과 Intel 공용입니다. ZIP에 담긴 실행 파일은 임시 서명한 빌드로 Apple 공증을 받지 않아 실행이 차단될 수 있습니다.

</details>

## 작업별 토큰 절감률

[전체 결과](https://github.com/leopard627/AlPress-benchmarks/blob/v0.3.0/README.ko.md) · [명령별 측정 자료](https://github.com/leopard627/AlPress-benchmarks/blob/v0.3.0/results/commands.csv) · [재현 방법](https://github.com/leopard627/AlPress-benchmarks/blob/v0.3.0/REPRODUCE.md)

| AlPress CLI 0.3.0 | 건수 | 원문 → 첫 출력 토큰 | 절감률 | 검사 결과 |
|---|---:|---:|---:|---|
| 명령 실행 · 기본 | 60 | 70,888 → 23,504 | **66.84%** | 60/60건 |
| 동일 명령 · `--outline` | 60 | 70,888 → 17,797 | **74.89%** | 60/60건 |
| [고정 출력](https://github.com/leopard627/AlPress-benchmarks/blob/v0.3.0/results/fixtures.csv) | 100 | 26,919 → 14,526 | **46.04%** | 지정 문구 586/586개 |
| [합성 예제](examples/README.md) | 30 | 18,217 → 3,197 | **82.45%** | 지정 문구 81/81개 |

테스트 프로젝트 12개에서 Git, grep, Cargo를 실행해 지정 문구와 종료 코드를 확인했습니다. outline은 일부 문자열 값과 Git 커밋 ID를 생략할 수 있습니다. 고정 출력 100개 중 92개에 검사 문구가 있었습니다. 압축한 85개는 바이트 단위로 정확하게 복원했고 15개는 그대로 전달했습니다. 문구 확인은 지정한 항목에 한정됩니다. `o200k_base`로 복원 ID를 포함한 첫 출력을 셌습니다. 원문을 다시 읽으면 토큰이 추가됩니다.

## 안드로이드 빌드가 왜 실패했는지 다섯 줄로 확인하세요

Gradle 작업 40개가 최신 상태였고 Kotlin 파일 하나에서 오류가 났습니다. [이 합성 예제](examples/README.md)에서 첫 전달량은 **627토큰에서 45토큰으로** 줄었습니다. 아래 `<ID>` 자리에는 실제 실행 시 복원 번호가 표시됩니다.

```text
[alpress original <ID>]
[40 routine tasks]
> Task :store:compileKotlin FAILED
e: Receipt.kt:8 Unresolved reference
BUILD FAILED in 3s
```

## 내 컴퓨터에서 바로 실행하기

실제 프로젝트 없이도 아래 예제를 복사해 압축을 확인할 수 있습니다.

```sh
{ for i in $(seq 1 40); do echo "test cart::price_$i ... ok"; done
  echo 'test cart::refund ... FAILED'
  echo 'assertion failed at src/cart.rs:87'
} | alpress pack tests
```

```text
[alpress original <ID>]
[40 passing tests]
test cart::refund ... FAILED
assertion failed at src/cart.rs:87
```

터미널 첫 줄 대괄호 안의 `alpress original` 명령을 복사해 실행하면 전체 원문이 나옵니다. 뒤에 `--find refund`를 붙이면 일치한 줄과 앞뒤 한 줄만, `37 42`를 붙이면 37~42번째 줄만 읽습니다. 다시 읽기 전후에 `alpress savings`를 실행해 보세요. 원문을 다시 읽은 만큼 절감량에서 빠집니다.

## Git에서 GPU까지, 무엇을 남길까요?

아래는 대부분 반복 행 40개를 넣은 **합성 로그**입니다. 복원 번호를 포함해 처음 전달한 토큰 수를 측정했습니다. 클라우드 작업, GPU 학습, 유료 모델 호출은 없었습니다.

| 작업 | 압축 후 확인할 수 있는 정보 | 입력 → 첫 출력 | 감소율 |
|---|---|---:|---:|
| Python · pytest | 실패한 테스트와 검증식 | 498 → 36 | 92.77% |
| Swift · XCTest | 실패한 테스트와 Swift 파일 위치 | 941 → 39 | 95.86% |
| TypeScript | 반복 오류의 위치 범위와 별도 오류 | 1,179 → 73 | 93.81% |
| Git diff | 파일, 변경 위치, 수정 전후 코드 | 329 → 33 | 89.97% |
| 소스 검색 | 반복되는 결과와 예외적인 한 줄 | 575 → 68 | 88.17% |
| Docker 빌드 | 진행 범위와 디스크 부족 오류 | 930 → 74 | 92.04% |
| Terraform | 리소스 ID와 삭제·교체 계획 | 672 → 451 | 32.89% |
| AWS S3 | 전송 진행 범위와 접근 거부 오류 | 703 → 58 | 91.75% |
| vLLM | 체크포인트 로딩, GPU 오류, 손실값 | 611 → 59 | 90.34% |
| CUDA | 빌드 대상과 컴파일 오류 | 568 → 80 | 85.92% |
| 학습 지표 | 계속 바뀌는 측정값 전체 | 600 → 600 | 0.00% |

**합성 예제 30개에서 18,217 → 3,197토큰으로 82.45% 줄었습니다.** 미리 지정한 문구 81개를 모두 확인했습니다. 압축한 27개는 원문과 바이트 단위로 일치하게 복원했고 3개는 그대로 전달했습니다. [전체 결과와 재현 방법](examples/README.md)을 확인하세요. `o200k_base`로 첫 출력만 계산했습니다. 로그의 반복 정도와 재조회에 따라 효과가 달라지며 요금과 구독 한도는 제공사 정책에 따릅니다.

<details>
<summary>한국어 주문 처리 로그에서 경고와 오류 찾기</summary>

```text
[alpress original <ID>]
INFO 결제 대기열 확인 중
[same line repeated 39 more times]
경고 주문 42 재시도
오류 결제 시간 초과
```

```sh
python3 examples/showcase.py --show Korean
```
</details>

<details>
<summary>vLLM 체크포인트 로딩 중 GPU 메모리 부족 확인하기</summary>

```text
[alpress original <ID>]
Loading checkpoint shards: 1%|█ | 1/100
[38 progress updates]
Loading checkpoint shards: 40%|█ | 40/100
CUDA out of memory
loss=0.041
```

```sh
python3 examples/showcase.py --show vLLM
```
</details>

## 긴 검색 결과에서 코드 위치부터 찾기

코드 위치나 커밋 제목부터 훑어볼 때는 `--outline`을 사용하세요. 단순한 문자열 선언이 반복되면 줄 번호와 변수명을 먼저 보여 주고, Git 이력에서는 커밋 제목을 모아 보여 줍니다. 대입한 문자열이나 커밋 ID가 중요하면 기본 모드를 쓰세요.

```sh
alpress run --outline -- rg -n 'export const' src
alpress run --outline -- git log -n 40
alpress pack search --outline --keep checkout < matches.txt
```

`[export const names only]`가 보이면 대입한 문자열은 원문에 남아 있습니다. 수정하기 전에 출력 첫 줄의 복원 명령에 `--find checkout`을 붙여 해당 부분을 확인하세요. [생략 조건과 복원 방법](CLI.md#outline)을 참고하세요.

## 내 작업에 맞는 명령 고르기

| 작업 | 명령 |
|---|---|
| 실행 전 필터만 확인 | `alpress detect -- terraform plan` |
| 스테이징한 코드 확인 | `alpress run -- git diff --cached` |
| 특정 테스트 이름 유지 | `alpress run --keep checkout -- cargo test` |
| 저장소에서 문자열 검색 | `alpress run -- rg -n checkout src` |
| 저장해 둔 빌드 로그 확인 | `alpress pack build < build.log` |
| 인프라 변경 계획에서 삭제 문구 유지 | `alpress pack infra --keep 'destroy' < plan.log` |
| 모델 로딩 로그 확인 | `alpress pack ml < model.log` |
| 가공 없이 실행 | `alpress raw -- git status --porcelain` |
| 다시 읽은 양을 반영한 절감량 확인 | `alpress savings --json` |

[212개 명령 조합](tests/commands.txt)으로 필터 선택 173건과 원문 통과 39건을 검사합니다. 명령의 인자를 인식하는 테스트이며 실제 도구와 출력 형식별 검증 범위는 [가이드](CLI.md)에 정리했습니다.

**Claude Code와 Codex**에서는 프로젝트의 `CLAUDE.md`나 `AGENTS.md`에 아래 지침을 추가해 보세요.

> 민감정보가 없고 실행이 끝나는 테스트·검색·빌드 결과를 검토할 때 AlPress를 사용한다. 생략한 맥락이 판단에 필요하면 같은 작업 폴더에서 출력 첫 줄의 원문 복원 명령을 실행한다. 패치·구조화 데이터·대화형 작업은 원래 명령을 직접 사용한다.

## 내 로그는 어디에 남을까요?

- `detect`는 명령을 실행하지 않습니다. `run`은 실제 프로그램을 실행하므로 파일을 바꾸거나 네트워크를 사용할 수 있습니다. AlPress는 표준 출력만 가공하고 표준 오류와 종료 코드를 유지합니다.
- 압축한 원문은 `~/.alpress-output-v1`에 **평문**으로 저장합니다. 처음 저장한 뒤 24시간이 지나면 만료되고 조회나 목록 검사 시 정리합니다. `alpress clear`로 현재 작업 폴더의 기록을 바로 삭제할 수 있습니다.
- 민감한 로그에는 사용하지 마세요. `ALPRESS_NO_STORE=1`은 압축과 저장을 함께 건너뜁니다. 코딩 에이전트가 읽은 출력은 에이전트의 설정에 따라 외부로 전송될 수 있습니다.
- 짧거나 인식하지 못하는 출력, 4 MiB 초과 입력, 저장이 불가능한 상황에서는 원문을 그대로 전달할 수 있습니다. `savings`는 4바이트당 1토큰을 기준으로 재조회량까지 반영해 추정합니다.

## 필터에 기여하기

자주 쓰는 도구의 오류 한 줄이 사라졌다면 그 현상을 재현할 수 있는 작은 합성 예제부터 만들어 주세요. [기여 가이드](CONTRIBUTING.md)에 원문 복원과 필터 예외를 검증하는 방법을 담았습니다.

[AlpRouter](https://alprouter.com/addons/alpress)에서 만든 프로젝트입니다. 이 저장소의 소스와 테스트에는 [Apache-2.0](LICENSE)이 적용됩니다.
