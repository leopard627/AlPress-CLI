"""Small, synthetic terminal captures. No tool, cloud account or GPU required."""
from dataclasses import dataclass


@dataclass(frozen=True)
class Sample:
    name: str
    kind: str
    text: str
    keep: tuple[str, ...]
    passthrough: bool = False


def lines(pattern, count=40):
    return "".join(pattern.format(i=i) + "\n" for i in range(1, count + 1))


def samples():
    # A failed check at the end of an otherwise green test suite.
    checks = [
        ("Cargo", "test cart::price_{i} ... ok",
         "test cart::refund ... FAILED\nassertion failed at src/cart.rs:87"),
        ("Go", "=== RUN   TestTax{i}\n--- PASS: TestTax{i} (0.01s)",
         "=== RUN   TestDecimal\n--- FAIL: TestDecimal (0.02s)"),
        ("Jest", "PASS screens/Order{i}.test.tsx",
         "FAIL screens/EmptyBasket.test.tsx\nExpected 0, received -1"),
        ("XCTest", "Test Case 'Tax.line{i}' started.\nTest Case 'Tax.line{i}' passed (0.01 seconds).",
         "Test Case 'Tax.rounding' started.\nTaxTests.swift:41: error: expected 3"),
        ("CTest", "    Start {i}: parser{i}\n{i}/41 Test #{i}: parser{i} ..... Passed  0.01 sec",
         "    Start 41: serial\n41/41 Test #41: serial ***Failed"),
        ("TAP", "ok {i} - emits record",
         "not ok 41 - missing record\n  expected 41 records"),
        ("EUnit", "parse_tests: sample_{i}_test...ok",
         "parse_tests: emoji_test...*failed*\n  expected valid UTF-8"),
        ("Ruby", "Cart#test_total_{i} = 0.01 s = .",
         "Cart#test_credit = 0.01 s = F\nFailure: balance below zero"),
        ("PHP", "✓ parses basket {i} 20ms",
         "⨯ malformed quantity\nExpected an integer"),
        ("Haskell", "parse item {i}: OK",
         "parse empty: FAIL\nUnexpected end of input"),
    ]
    for name, ok, failure in checks:
        yield Sample(name, "tests", lines(ok) + failure + "\n", tuple(failure.splitlines()))
    yield Sample("pytest", "tests",
                 lines("tests/test_cart_{i}.py::test_total PASSED")
                 + "FAILED tests/test_order.py::test_count\nE   assert 3 == 4\n",
                 ("tests/test_order.py::test_count", "assert 3 == 4"))
    yield Sample("Maven", "tests",
                 lines("[INFO] Running demo.Tax{i}\n[INFO] Tests run: 4, Failures: 0, Errors: 0, "
                       "Skipped: 0, Time elapsed: 1.2 s -- in demo.Tax{i}")
                 + "[ERROR] InvoiceTest.java:67 expected 12 but got 10\n",
                 ("demo.Tax1", "demo.Tax40", "InvoiceTest.java:67 expected 12 but got 10"))
    yield Sample("Gradle", "build",
                 lines("> Task :feature{i}:compileKotlin UP-TO-DATE")
                 + "> Task :store:compileKotlin FAILED\ne: Receipt.kt:8 Unresolved reference\n"
                   "BUILD FAILED in 3s\n", ("compileKotlin FAILED", "Receipt.kt:8", "BUILD FAILED"))
    yield Sample("TypeScript", "lint",
                 lines("src/screens/Order.tsx({i},7): error TS2322: Type 'string' is not assignable to type 'number'.")
                 + "src/cart.ts(96,13): error TS2304: Cannot find name 'cart'.\n",
                 ("TS2322", "src/cart.ts", "TS2304", "Cannot find name 'cart'"))
    yield Sample("Git", "git",
                 "diff --git a/src/cart.ts b/src/cart.ts\n--- a/src/cart.ts\n+++ b/src/cart.ts\n"
                 "@@ -1,41 +1,41 @@\n" + lines(" const label{i} = 'cart';")
                 + "-const fee = 99;\n+const fee = 12;\n",
                 ("src/cart.ts", "-const fee = 99;", "+const fee = 12;"))
    yield Sample("Search", "search",
                 lines("src/cart/totals.rs:{i}:    apply_tax(item);")
                 + "src/cart/totals.rs:74:    apply_tax(refund);\n",
                 ("src/cart/totals.rs", "apply_tax(item)", "74", "apply_tax(refund)"))
    yield Sample("Korean", "logs", "INFO 결제 대기열 확인 중\n" * 40
                 + "경고 주문 42 재시도\n오류 결제 시간 초과\n",
                 ("경고 주문 42 재시도", "오류 결제 시간 초과"))
    yield Sample("Docker", "infra", lines("#4 sha256:abc123abc123abc1 {i}MB/80MB {i}.1s")
                 + "#4 ERROR: no space left on device\n",
                 ("1MB/80MB", "40MB/80MB", "ERROR: no space left on device"))
    yield Sample("Install", "infra", lines("Selecting previously unselected package compiler-{i}.")
                 + "Setting up compiler (4.0)\nWARNING: restart required\n",
                 ("compiler-19", "compiler (4.0)", "restart required"))
    yield Sample("Terraform", "infra",
                 lines("aws_instance.worker[{i}]: Refreshing state... [id=i-{i}]")
                 + '# node must be replaced\n-/+ resource "worker" "old"\n'
                   "Plan: 1 to add, 0 to change, 1 to destroy.\n",
                 ("worker[17]", "i-40", "must be replaced", "-/+ resource", "1 to destroy"))
    yield Sample("S3", "infra",
                 "".join(f"Completed {i} MiB/80 MiB with 1 file(s) remaining\r" for i in range(41))
                 + "AccessDenied: upload blocked\n",
                 ("Completed 0 MiB", "Completed 40 MiB", "AccessDenied: upload blocked"))
    yield Sample("Azure", "infra", lines("In Progress[##### ] {i}%")
                 + "AuthorizationFailure: upload refused\n",
                 ("1%", "40%", "AuthorizationFailure: upload refused"))
    yield Sample("vLLM", "ml", lines("Loading checkpoint shards: {i}%|█ | {i}/100")
                 + "CUDA out of memory\nloss=0.041\n",
                 ("1%|", "40%|", "CUDA out of memory", "loss=0.041"))
    yield Sample("CUDA", "ml", lines("[{i}/100] Building CUDA object decoder{i}.cu.o")
                 + "ptxas fatal : register spill\n", ("decoder1.cu", "decoder40.cu", "register spill"))
    yield Sample("llama.cpp", "ml", lines("load_tensors: layer {i} assigned to device CUDA0")
                 + "llama_perf_context_print: 36.1 tokens/s\n",
                 ("layer 1 assigned", "layer 40 assigned", "CUDA0", "36.1 tokens/s"))
    yield Sample("Ollama", "ml", lines("pulling 1ab23c {i}% ███████  {i} MB/ 250 MB")
                 + "Error: manifest unavailable\n", ("1%", "40%", "manifest unavailable"))
    yield Sample("Weights", "ml", lines("model.safetensors: {i}%|▎| {i}/100")
                 + "retry #3\nSHA mismatch\n", ("1%|", "40%|", "retry #3", "SHA mismatch"))
    # Unusual measurements, tiny inputs and machine-readable streams stay intact.
    yield Sample("Metrics", "ml", lines("Epoch {i}: loss=0.{i}, grad_norm={i}"),
                 ("loss=0.17", "grad_norm=40"), True)
    yield Sample("JSON", "logs", '{"rows":[' + ','.join(map(str, range(120))) + ']}\n',
                 ('"rows"', "118,119"), True)
    yield Sample("Short", "tests", "FAILED cart.py:7\n", ("cart.py:7",), True)
