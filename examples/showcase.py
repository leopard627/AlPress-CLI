"""Exercise the actual AlPress binary in an isolated temporary directory."""
from pathlib import Path
import argparse
import os
import re
import subprocess
import tempfile

from cases import samples


def check(binary, case, tmp):
    def run(*args, data=b""):
        return subprocess.run([binary, *args], input=data, cwd=tmp, capture_output=True,
                              check=True, timeout=10, env={"HOME": tmp, "PATH": os.defpath}).stdout

    source = case.text.encode()
    view = run("pack", case.kind, data=source)
    for marker in case.keep:
        if marker.encode() not in source or marker.encode() not in view:
            raise ValueError(f"{case.name} missing {marker!r}")
    if view == source and not case.passthrough:
        raise ValueError(f"Expected a compact view in {case.name}")
    if view != source:
        match = re.match(rb"\[alpress original (\d{20})\]\n", view)
        if not match or len(view) >= len(source) or case.passthrough:
            raise ValueError(f"Unexpected rewrite in {case.name}")
        if run("original", match[1].decode()) != source:
            raise ValueError(f"Replay differs in {case.name}")
    return source, view


def main():
    cases = list(samples())
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, default=Path("target/release/alpress"))
    parser.add_argument("--tokens", action="store_true", help="Use optional tiktoken instead of bytes")
    parser.add_argument("--show", choices=[case.name for case in cases],
                        help="Print the full input and first output of a single example")
    args = parser.parse_args()
    if args.tokens:
        import tiktoken
        encode = tiktoken.get_encoding("o200k_base").encode_ordinary

        def size(data):
            return len(encode(data.decode()))
    else:
        size = len
    raw_total = sent_total = replays = markers = 0
    if not args.show:
        print("o200k_base tokens" if args.tokens else "UTF-8 bytes")
        print("| Case | Filter | Input | First output | Reduction |")
        print("|---|---|---:|---:|---:|")
    with tempfile.TemporaryDirectory(prefix="alpress-example-") as tmp:
        for case in cases:
            if args.show and case.name != args.show:
                continue
            source, view = check(args.binary.resolve(), case, tmp)
            if args.show:
                print("Input\n" + source.decode(), end="")
                print("\nFirst output (temporary replay ID)\n" + view.decode(), end="")
                return
            before, after = size(source), size(view)
            print(f"| {case.name} | {case.kind} | {before} | {after} | {1-after/before:.2%} |")
            raw_total += before
            sent_total += after
            replays += int(view != source)
            markers += len(case.keep)
    print(f"| Total | {len(cases)} cases | {raw_total} | {sent_total} | {1-sent_total/raw_total:.2%} |")
    print(f"\n{markers} markers checked, {replays} exact replays, {len(cases)-replays} unchanged.")


if __name__ == "__main__":
    main()
