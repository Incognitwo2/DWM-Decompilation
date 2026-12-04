"""Run the Python suite with a disposable working directory for its probes."""

import os
import unittest
from pathlib import Path
from tempfile import TemporaryDirectory


def main() -> int:
    tests_dir = Path(__file__).resolve().parent
    original_directory = Path.cwd()
    probe = os.environ.get("DWM_COMBAT_PROBE")
    with TemporaryDirectory(prefix="dwm-python-tests-") as directory:
        try:
            if probe:
                os.environ["DWM_COMBAT_PROBE"] = str(Path(probe).absolute())
            os.chdir(directory)
            suite = unittest.defaultTestLoader.discover(str(tests_dir), pattern="test_*.py")
            return 0 if unittest.TextTestRunner().run(suite).wasSuccessful() else 1
        finally:
            if probe:
                os.environ["DWM_COMBAT_PROBE"] = probe
            os.chdir(original_directory)


if __name__ == "__main__":
    raise SystemExit(main())
