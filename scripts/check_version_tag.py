from __future__ import annotations

import os
import re
import sys
from pathlib import Path


def read_project_version(pyproject_path: Path) -> str:
    content = pyproject_path.read_text(encoding="utf-8")
    match = re.search(r'^version\s*=\s*"([^"]+)"', content, flags=re.MULTILINE)
    if not match:
        raise ValueError("Could not find project version in pyproject.toml")
    return match.group(1)


def main() -> int:
    tag = os.environ.get("GITHUB_REF_NAME", "")
    if not tag:
        print("GITHUB_REF_NAME is not set", file=sys.stderr)
        return 1

    if not tag.startswith("v"):
        print(f"Release tags must start with 'v', got: {tag}", file=sys.stderr)
        return 1

    version = read_project_version(Path("pyproject.toml"))
    expected_tag = f"v{version}"
    if tag != expected_tag:
        print(
            f"Tag/version mismatch: tag is '{tag}' but pyproject.toml version is '{version}'",
            file=sys.stderr,
        )
        return 1

    print(f"Tag/version check passed: {tag}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
