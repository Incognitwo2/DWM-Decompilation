#!/usr/bin/env python3
"""Print a bounded symbol outline for a Rust/Python file or list large workspace files."""

from __future__ import annotations

import argparse
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
RUST_SYMBOL_RE = re.compile(
    r'^\s*(?:pub(?:\([^)]*\))?\s+)?(?:(?:async|const|unsafe)\s+)*'
    r'(?:extern(?:\s+"[^"]+")?\s+)?'
    r'(?:fn|struct|union|enum|trait|impl|const|static|mod|type|macro_rules)\b'
)
PY_SYMBOL_RE = re.compile(r"^\s*(?:async\s+)?(def|class)\s+(.*)$")
SCAN_DIRS = ("src", "tools", "tests", "docs")
SCAN_ROOT_FILES = ("README.md", "AGENTS.md", "Makefile", "build.rs", "Cargo.toml")


def extract_symbols(path: Path, filter_substr: str | None, limit: int) -> tuple[list[str], int]:
    suffix = path.suffix.lower()
    pattern = RUST_SYMBOL_RE if suffix == ".rs" else PY_SYMBOL_RE if suffix == ".py" else None
    if pattern is None:
        raise ValueError(f"Unsupported file extension for symbol indexing: {path}")

    needle = filter_substr.lower() if filter_substr else None
    matches: list[str] = []
    total = 0
    with path.open(encoding="utf-8") as source:
        for idx, line in enumerate(source, start=1):
            if not pattern.match(line):
                continue
            signature = line.strip()
            if needle and needle not in signature.lower():
                continue
            total += 1
            if total > limit:
                continue
            if len(signature) > 120:
                signature = signature[:117] + "..."
            matches.append(f"L{idx}: {signature}")
    return matches, total


def list_large_files(root: Path, min_lines: int) -> list[tuple[int, int, str]]:
    candidates: list[Path] = []
    for name in SCAN_ROOT_FILES:
        path = root / name
        if path.is_file():
            candidates.append(path)
    for directory in SCAN_DIRS:
        dir_path = root / directory
        if not dir_path.is_dir():
            continue
        for path in dir_path.rglob("*"):
            if not path.is_file():
                continue
            if "__pycache__" in path.parts or "fixtures" in path.parts:
                continue
            if path.suffix in {".rs", ".py", ".md"}:
                candidates.append(path)

    rows: list[tuple[int, int, str]] = []
    for path in candidates:
        with path.open("rb") as source:
            line_count = 0
            last_byte = b""
            for block in iter(lambda: source.read(64 * 1024), b""):
                line_count += block.count(b"\n")
                last_byte = block[-1:]
            if last_byte and last_byte != b"\n":
                line_count += 1
            byte_count = source.tell()
        if line_count >= min_lines:
            rows.append((line_count, byte_count, str(path.relative_to(root))))
    rows.sort(reverse=True)
    return rows


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("file", nargs="?", type=Path, help="Rust or Python file to outline")
    parser.add_argument("--filter", metavar="SUBSTR", help="Case-insensitive symbol substring")
    parser.add_argument(
        "--large",
        nargs="?",
        const=400,
        type=int,
        metavar="MIN_LINES",
        help="List source/test/doc files with at least MIN_LINES lines (default 400)",
    )
    parser.add_argument("--limit", type=int, default=120, help="Maximum matches to include (default 120)")
    args = parser.parse_args()

    limit = args.limit
    if limit < 0:
        parser.error("--limit must be non-negative")
    if args.large is not None:
        try:
            rows = list_large_files(ROOT, args.large)
        except OSError as error:
            parser.error(str(error))
        for line_count, byte_count, rel in rows[:limit]:
            print(f"{line_count:5d} lines | {byte_count:7d} B | {rel}")
        if len(rows) > limit:
            print(f"... truncated ({len(rows) - limit} more files)")
        return 0

    if args.file is None:
        parser.error("provide a FILE path or --large [MIN_LINES]")
    if not args.file.is_file():
        parser.error(f"file not found: {args.file}")

    try:
        symbols, total = extract_symbols(args.file, args.filter, limit)
    except (OSError, ValueError) as error:
        parser.error(str(error))
    for line in symbols:
        print(line)
    if total > limit:
        print(f"... truncated ({total - limit} more symbols)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
