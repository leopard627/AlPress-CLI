# What AlPress keeps · 압축 결과 직접 확인하기

[English](../README.md) · [한국어](../README.ko.md) · [Input generator](cases.py) · [Verification script](showcase.py)

## Reproduce from the repository root

Use Python 3.10+ for the examples. The Rust CLI itself runs without Python. The default check uses the standard library and measures bytes.

```sh
cargo build --release --locked --offline
python3 examples/showcase.py
python3 examples/showcase.py --show Gradle
python3 examples/showcase.py --show Korean
python3 examples/showcase.py --show vLLM
```

To reproduce the token counts, install the optional tokenizer in a disposable environment. Installation and the tokenizer's first vocabulary download require network access unless already cached.

```sh
python3 -m venv .venv
.venv/bin/python -m pip install tiktoken==0.14.0
.venv/bin/python examples/showcase.py --tokens
```

Each example generates a finite UTF-8 stream and pipes it into the actual `alpress pack` binary. No commands named in the data are executed. For each changed result, the script asks `alpress original` to recover the bytes and checks the reply against the input. The temporary workspace is deleted on exit, so IDs from `--show` work only during the check. Use the [shell example](../README.md) to keep a replayable ID.

## Results on an Intel Mac · Intel Mac 측정 결과

AlPress CLI 0.3.0 · Rust 1.100.1 · Python 3.13.1 · tiktoken 0.14.0 · 2026-12-20 KST

[All benchmark suites](https://github.com/leopard627/AlPress-benchmarks/blob/v0.3.0/README.md) · [전체 벤치마크 결과](https://github.com/leopard627/AlPress-benchmarks/blob/v0.3.0/README.ko.md)

| Case | Filter | Input | First output | Reduction |
|---|---|---:|---:|---:|
| Cargo | tests | 377 | 35 | 90.72% |
| Go | tests | 777 | 35 | 95.50% |
| Jest | tests | 377 | 35 | 90.72% |
| XCTest | tests | 941 | 39 | 95.86% |
| CTest | tests | 1058 | 36 | 96.60% |
| TAP | tests | 294 | 32 | 89.12% |
| EUnit | tests | 416 | 34 | 91.83% |
| Ruby | tests | 579 | 37 | 93.61% |
| PHP | tests | 370 | 28 | 92.43% |
| Haskell | tests | 290 | 28 | 90.34% |
| pytest | tests | 498 | 36 | 92.77% |
| Maven | tests | 2016 | 549 | 72.77% |
| Gradle | build | 627 | 45 | 92.82% |
| TypeScript | lint | 1179 | 73 | 93.81% |
| Git | git | 329 | 33 | 89.97% |
| Search | search | 575 | 68 | 88.17% |
| Korean | logs | 377 | 48 | 87.27% |
| Docker | infra | 930 | 74 | 92.04% |
| Install | infra | 373 | 192 | 48.53% |
| Terraform | infra | 672 | 451 | 32.89% |
| S3 | infra | 703 | 58 | 91.75% |
| Azure | infra | 326 | 40 | 87.73% |
| vLLM | ml | 611 | 59 | 90.34% |
| CUDA | ml | 568 | 80 | 85.92% |
| llama.cpp | ml | 533 | 77 | 85.55% |
| Ollama | ml | 885 | 67 | 92.43% |
| Weights | ml | 687 | 59 | 91.41% |
| Metrics | ml | 600 | 600 | 0.00% |
| JSON | logs | 243 | 243 | 0.00% |
| Short | tests | 6 | 6 | 0.00% |
| Total | 30 cases | 18217 | 3197 | 82.45% |

81 markers checked, 27 exact replays, 3 unchanged.

**Reading the numbers.** Each count uses `o200k_base.encode_ordinary` on the full text. The first output includes the retrieval command and its ID. Total reduction is one minus the sum of output tokens divided by the sum of input tokens. Verification reads happen afterwards and are excluded. The live `savings` command instead estimates net tokens at four bytes per token, charging rereads back to the total.

**Scope.** These synthetic examples emphasize repetition. They include a few intentionally unchanged inputs. The 81 checks verify predefined literal substrings. A successful replay guarantees the original was available in this run. Neither check scores answer quality or predicts billing.

## 한국어 안내

저장소 루트에서 위 명령을 실행하세요. 기본 실행은 바이트 단위입니다. 표를 재현하려면 선택 사항인 `tiktoken`을 설치하고 `--tokens`를 붙이세요. 최초 설치와 어휘 파일을 내려받을 때 네트워크가 필요할 수 있습니다.

실제 터미널 프로그램 대신 직접 생성한 출력 30개를 `alpress pack`에 넣었습니다. 원문 복원 번호를 포함한 첫 전달 토큰의 합계를 입력 합계와 비교했습니다. 지정 문구 81개가 남았고, 바뀐 출력 27개는 테스트 안에서 원문과 바이트 단위로 대조했습니다. `--show`에 표시된 번호는 임시 폴더가 지워지면 만료됩니다.

반복적인 상황을 보여 주기 위한 예제입니다. 3개는 그대로 전달했습니다. 검증 중 원문을 다시 읽은 양은 첫 출력 집계에서 제외했습니다. 실제 `savings`는 재조회한 양을 차감합니다. 이 표로 답변 정확도나 요금 절감률을 판단할 수는 없습니다.
