"""Publish complete text files and read reusable JSON caches."""

import json
import stat
from argparse import ArgumentParser
from pathlib import Path
from tempfile import NamedTemporaryFile
from typing import Any


def validate_output_path(parser: ArgumentParser, output: Path, *inputs: Path) -> None:
    try:
        destination = output.resolve()
        try:
            mode = destination.stat().st_mode
        except FileNotFoundError:
            pass
        else:
            if not stat.S_ISREG(mode):
                parser.error(f"--output must be a regular file: {output}")
        for source in inputs:
            if source.resolve() == destination:
                parser.error(f"--output points to an input file: {source}")
    except (OSError, RuntimeError) as error:
        parser.error(f"Could not resolve output or input paths: {error}")


def write_text_atomic(path: Path, text: str) -> None:
    # Keep an output symlink in place and stage beside its destination.
    path = path.resolve()
    path.parent.mkdir(parents=True, exist_ok=True)
    try:
        mode = path.stat().st_mode
    except FileNotFoundError:
        permissions = None
    else:
        if not stat.S_ISREG(mode):
            raise ValueError(f"Output path must be a regular file: {path}")
        permissions = stat.S_IMODE(mode)
    stage: Path | None = None
    try:
        # A concurrent reader keeps seeing the previous file until it is replaced.
        with NamedTemporaryFile(
            mode="w", encoding="utf-8", dir=path.parent,
            prefix=".dwm-data-", suffix=".tmp", delete=False,
        ) as output:
            stage = Path(output.name)
            output.write(text)
        if permissions is not None:
            stage.chmod(permissions)
        stage.replace(path)
    finally:
        if stage is not None:
            stage.unlink(missing_ok=True)


def read_json_object(path: Path) -> dict[str, Any] | None:
    if not path.is_file():
        return None
    try:
        value = json.loads(path.read_text(encoding="utf-8"))
    except (FileNotFoundError, ValueError, RecursionError):
        return None
    return value if isinstance(value, dict) else None


def read_cache(path: Path, key: str, **fields: type) -> dict[str, Any] | None:
    value = read_json_object(path)
    if value is None or value.get("key") != key:
        return None
    if any(not isinstance(value.get(name), kind) for name, kind in fields.items()):
        return None
    return value
