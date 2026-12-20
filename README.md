<picture>
  <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/leopard627/AlPress-CLI/main/brand/alpress-wordmark-dark.svg">
  <img src="https://raw.githubusercontent.com/leopard627/AlPress-CLI/main/brand/alpress-wordmark.svg" alt="AlPress" width="258">
</picture>

[한국어](https://github.com/leopard627/AlPress-CLI/blob/main/README.ko.md) · [Command guide](https://github.com/leopard627/AlPress-CLI/blob/main/CLI.md) · [30 runnable examples](https://github.com/leopard627/AlPress-CLI/blob/main/examples/README.md) · [Contribute a filter](https://github.com/leopard627/AlPress-CLI/blob/main/CONTRIBUTING.md)

# Give your coding agent the failure, skip the repetition

**AlPress** compresses terminal output on your machine. Give an agent the exact build error, the line that changed or the failed upload. Reopen the original locally when you need more context.

**Rust · Zero runtime dependencies · Works offline · Apache-2.0**

[Homebrew](https://github.com/leopard627/homebrew-tap) · [crates.io](https://crates.io/crates/alpress) · [CLI guide](https://alprouter.com/en/docs/alpress#cli)

## Install

Choose one method. AlPress runs locally on macOS and Linux without an account or API key. Windows users can use WSL.

**Homebrew**

```sh
brew install leopard627/tap/alpress
```

**Cargo** with Rust 1.89 or newer

```sh
cargo install alpress --locked
```

**Check the installation**

```sh
alpress --version
alpress detect -- cargo test
```

The second command prints `tests` without running Cargo. If the version looks old, run `type -a alpress` to find an earlier copy on your PATH. To update, run `brew update && brew upgrade leopard627/tap/alpress` or repeat the Cargo command with the same install method.

<details>
<summary>Source build and direct macOS download</summary>

```sh
git clone --branch v0.3.0 --depth 1 https://github.com/leopard627/AlPress-CLI.git
cd AlPress-CLI
cargo install --path . --locked --offline
```

The [macOS ZIP and checksum](https://github.com/leopard627/AlPress-CLI/releases/tag/v0.3.0) cover Apple Silicon and Intel. The ZIP includes an ad hoc signed binary without Apple notarization. macOS may block it.

</details>

## Token savings by workload

[Full results](https://github.com/leopard627/AlPress-benchmarks/blob/v0.3.0/README.md) · [Per-command rows](https://github.com/leopard627/AlPress-benchmarks/blob/v0.3.0/results/commands.csv) · [Reproduce](https://github.com/leopard627/AlPress-benchmarks/blob/v0.3.0/REPRODUCE.md)

| AlPress CLI 0.3.0 | Cases | Original → first output | Reduction | Selected checks |
|---|---:|---:|---:|---:|
| Commands · default | 60 | 70,888 → 23,504 | **66.84%** | 60/60 cases |
| Same commands · `--outline` | 60 | 70,888 → 17,797 | **74.89%** | 60/60 cases |
| [Fixed outputs](https://github.com/leopard627/AlPress-benchmarks/blob/v0.3.0/results/fixtures.csv) | 100 | 26,919 → 14,526 | **46.04%** | 586/586 markers |
| [Synthetic examples](https://github.com/leopard627/AlPress-CLI/blob/main/examples/README.md) | 30 | 18,217 → 3,197 | **82.45%** | 81/81 markers |

We ran Git, grep and Cargo in 12 generated projects and checked literal markers and exit codes. Outline can omit string values and Git commit IDs. Across 100 fixed outputs, 92 files had designated markers, all 85 changed outputs replayed byte for byte and 15 passed through unchanged. The marker check covers selected text. Token counts use `o200k_base` and include replay IDs. Later reads add tokens.

## A broken Android build in five lines

Forty up-to-date Gradle tasks, one broken Kotlin file. The first output takes **45 tokens instead of 627** on this [synthetic build](https://github.com/leopard627/AlPress-CLI/blob/main/examples/README.md). Replay IDs below stand in for the ID your terminal prints.

```text
[alpress original <ID>]
[40 routine tasks]
> Task :store:compileKotlin FAILED
e: Receipt.kt:8 Unresolved reference
BUILD FAILED in 3s
```

## Try it in a minute

Try a self-contained example before using your own logs. This only pipes generated text to AlPress.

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

Copy the `alpress original` command inside the brackets from your terminal. Append `--find refund` to see the match and its neighbors, or `37 42` for a line range. Run `alpress savings` before and after a replay to see how many bytes you actually saved.

## From a Git patch to a model checkpoint

These are **first-output token counts** from generated examples with 40 routine rows in most cases. The ID is included. No cloud services, training jobs or model APIs were used.

| Where | What stays visible | Input → output | Reduction |
|---|---|---:|---:|
| Python · pytest | Failure location and assertion | 498 → 36 | 92.77% |
| Swift · XCTest | Failing case and Swift source line | 941 → 39 | 95.86% |
| TypeScript | Repeating diagnostic locations and a distinct error | 1,179 → 73 | 93.81% |
| Git diff | File, edit location and both sides of the change | 329 → 33 | 89.97% |
| Source search | Repeated hits and an exceptional match | 575 → 68 | 88.17% |
| Docker build | Transfer endpoints and disk error | 930 → 74 | 92.04% |
| Terraform | Resource IDs and the planned replacement | 672 → 451 | 32.89% |
| S3 transfer | Progress range and access error | 703 → 58 | 91.75% |
| vLLM | Checkpoint range, GPU failure and loss value | 611 → 59 | 90.34% |
| CUDA | Object names and compiler failure | 568 → 80 | 85.92% |
| Training metrics | Every changing measurement | 600 → 600 | 0.00% |

**30 synthetic cases · 18,217 → 3,197 tokens · 82.45% less input.** All 81 designated markers remained visible. All 27 changed outputs replayed byte for byte. Three passed through unchanged. Results depend on repetition and rereads. [Reproduce the measurements](https://github.com/leopard627/AlPress-CLI/blob/main/examples/README.md) with `o200k_base`. This measures the first delivery only. Billing and subscription limits depend on your provider.

<details>
<summary>Inspect a vLLM startup failure</summary>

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

<details>
<summary>Inspect a one-line code change</summary>

```text
[alpress original <ID>]
src/cart.ts:41
-const fee = 99;
+const fee = 12;
```

Use this view for review. For a patch file, run `git diff` directly.

```sh
python3 examples/showcase.py --show Git
```
</details>

## Find a symbol before opening the matching code

When you need a location or a commit subject first, use `--outline`. It can show line numbers and variable names for groups of simple string declarations, or a list of Git subjects. The default view is better when the actual values or commit IDs matter.

```sh
alpress run --outline -- rg -n 'export const' src
alpress run --outline -- git log -n 40
alpress pack search --outline --keep checkout < matches.txt
```

A heading such as `[export const names only]` means values are in the original. Use the displayed `alpress original` command with `--find checkout` to read a specific match before editing. See [what can be omitted](https://github.com/leopard627/AlPress-CLI/blob/main/CLI.md#outline).

## Choose when to filter

| Task | Command |
|---|---|
| Preview without executing | `alpress detect -- terraform plan` |
| Review staged code | `alpress run -- git diff --cached` |
| Keep a specific test visible | `alpress run --keep checkout -- cargo test` |
| Search the workspace | `alpress run -- rg -n checkout src` |
| Read a saved CI log | `alpress pack build < build.log` |
| Inspect a deployment plan | `alpress pack infra --keep 'destroy' < plan.log` |
| Read a model loading log | `alpress pack ml < model.log` |
| Turn off filtering | `alpress raw -- git status --porcelain` |
| Count savings after rereads | `alpress savings --json` |

The [212 command cases](https://github.com/leopard627/AlPress-CLI/blob/main/tests/commands.txt) cover 173 filter choices and 39 intentional pass-throughs. These checks verify argument recognition. Each tool has its own output formats. Inspect the [coverage guide](https://github.com/leopard627/AlPress-CLI/blob/main/CLI.md) for limits.

**For coding agents** add this instruction to your project's `AGENTS.md` or `CLAUDE.md` if desired.

> Use AlPress for finite, non-sensitive test, search and build output. If a decision depends on omitted context, run the displayed original command in the same directory. Use the underlying tool directly for patches, structured data and interactive commands.

## What happens to my logs?

- `detect` only inspects arguments. `run` launches the actual program, which can modify files or use the network. AlPress filters stdout only and preserves stderr and the child's exit code.
- A compacted result leaves a **plaintext original** under `~/.alpress-output-v1`. References are scoped to the working directory. They expire 24 hours after the first save. Cleanup happens on access or inventory. `alpress clear` removes this directory's saved outputs.
- Keep sensitive data out. `ALPRESS_NO_STORE=1` passes output through unfiltered and skips saving it. Your coding agent may still send what it reads to its provider.
- Short or unrecognized output, streams over 4 MiB and unavailable storage can all result in the original being delivered. Estimates in `savings` use four bytes per token and account for rereads.

## Build a filter

A good contribution starts with one reproducible failure that should never disappear. See [Contributing](https://github.com/leopard627/AlPress-CLI/blob/main/CONTRIBUTING.md) for how to add a case, test replay and check the pass-through path.

An [AlpRouter](https://alprouter.com/en/addons/alpress) project. The source and tests in this repository are licensed under [Apache-2.0](https://github.com/leopard627/AlPress-CLI/blob/main/LICENSE).
