#!/usr/bin/env python3
"""Build a Cargo binary and print the executable path reported by Cargo."""

import argparse
import json
import subprocess
import sys


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", help="Cargo binary target name")
    parser.add_argument("command", nargs=argparse.REMAINDER, help="Cargo build command")
    args = parser.parse_args()
    if not args.command:
        parser.error("a Cargo build command is required")

    command = [*args.command, "--message-format=json-render-diagnostics"]
    executables: set[str] = set()
    try:
        build = subprocess.Popen(command, stdout=subprocess.PIPE, encoding="utf-8")
    except OSError as error:
        parser.exit(1, f"Could not run Cargo: {error}\n")
    with build:
        assert build.stdout is not None
        for line in build.stdout:
            try:
                message = json.loads(line)
            except json.JSONDecodeError:
                sys.stderr.write(line)
                continue
            if not isinstance(message, dict) or "reason" not in message:
                sys.stderr.write(line)
                continue
            if message.get("reason") == "compiler-artifact":
                target = message.get("target")
                executable = message.get("executable")
                if (
                    isinstance(target, dict) and target.get("name") == args.binary
                    and isinstance(target.get("kind"), list) and "bin" in target["kind"]
                    and isinstance(executable, str) and executable
                ):
                    executables.add(executable)
    if build.returncode < 0:
        return 128 - build.returncode
    if build.returncode:
        return build.returncode
    if len(executables) != 1:
        parser.exit(1, f"Expected one Cargo executable for {args.binary}, found {len(executables)}.\n")
    print(executables.pop())
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
