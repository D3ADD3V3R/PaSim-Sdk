"""Enforce 80% line coverage of added/modified, instrumentable Rust code.

The PR merge commit is measured, not an earlier branch snapshot. LCOV provides
the executable lines and their hit counts; Git provides the changed line
numbers. No extra service or Python dependency is needed.
"""

from __future__ import annotations

import argparse
from dataclasses import dataclass
import os
from pathlib import Path, PurePosixPath
import re
import subprocess
import sys

MIN_PERCENT = 80
HUNK = re.compile(r"^@@ -\d+(?:,\d+)? \+(\d+)(?:,(\d+))? @@")
NON_PRODUCT_DIRS = {"tests", "benches", "benchmarks", "examples"}


def git(root: Path, *args: str) -> str:
    """Read Git output without invoking a shell or external diff drivers."""
    return subprocess.check_output(
        ["git", "-C", str(root), *args], encoding="utf-8"
    )


def is_product_source(filename: str) -> bool:
    """Keep test/benchmark/example files out of the product-code denominator."""
    path = PurePosixPath(filename)
    return (
        path.suffix == ".rs"
        and not NON_PRODUCT_DIRS.intersection(path.parts[:-1])
        and path.name not in {"tests.rs", "build.rs"}
        and not path.stem.endswith("_tests")
    )


def changed_lines(root: Path, base: str) -> dict[str, set[int]]:
    """Collect post-image line numbers; deleted lines never enter the gate."""
    options = ["--no-ext-diff", "--no-textconv", "--no-renames", base, "HEAD"]
    paths = git(
        root, "diff", "--name-only", "-z", "--diff-filter=AMT",
        *options, "--", "*.rs"
    ).split("\0")
    result = {}
    for filename in paths:
        if not filename or not is_product_source(filename):
            continue
        patch = git(root, "diff", "--text", "--unified=0", *options, "--", f":(literal){filename}")
        numbers = set()
        for line in patch.splitlines():
            match = HUNK.match(line)
            if match:
                start = int(match[1])
                count = int(match[2]) if match[2] is not None else 1
                numbers.update(range(start, start + count))
        if numbers:
            result[filename] = numbers
    return result


def read_lcov(report: Path, root: Path) -> dict[str, dict[int, int]]:
    """Map repository-relative paths to executable line hit counts.

    Multiple records for a file (e.g. distinct instrumented targets) are
    merged: one hit in any target is sufficient to cover that line.
    """
    coverage: dict[str, dict[int, int]] = {}
    current = None
    in_record = False
    for line in report.read_text(encoding="utf-8").splitlines():
        if line.startswith("SF:"):
            if in_record:
                raise ValueError("LCOV record missing end_of_record")
            in_record = True
            path = (root / line[3:]).resolve()
            current = None
            if path.is_relative_to(root):
                current = path.relative_to(root).as_posix()
                coverage.setdefault(current, {})
        elif line.startswith("DA:"):
            if not in_record:
                raise ValueError("LCOV line counts appear outside a source record")
            number, hits, *_ = line[3:].split(",")
            number, hits = int(number), int(hits)
            if number <= 0 or hits < 0:
                raise ValueError("Invalid LCOV line number or hit count")
            if current is not None:
                counts = coverage[current]
                counts[number] = max(counts.get(number, 0), hits)
        elif line == "end_of_record":
            if not in_record:
                raise ValueError("Unexpected LCOV end_of_record")
            current = None
            in_record = False
    if in_record:
        raise ValueError("Incomplete LCOV source record")
    if not any(counts for path, counts in coverage.items() if is_product_source(path)):
        raise ValueError("LCOV contains no instrumented repository product code")
    return coverage


@dataclass
class Result:
    covered: int
    total: int
    uncovered: dict[str, list[int]]
    missing: list[str]

    @property
    def passed(self) -> bool:
        # Exact integer comparison prevents rounding up a failing result.
        return not self.missing and (
            self.total == 0 or self.covered * 100 >= self.total * MIN_PERCENT
        )


def evaluate(changes: dict[str, set[int]], coverage: dict[str, dict[int, int]]) -> Result:
    covered = total = 0
    uncovered = {}
    missing = []
    for path, numbers in sorted(changes.items()):
        if path not in coverage or not coverage[path]:
            # Do not silently interpret an entirely missing source file as N/A.
            missing.append(path)
            continue
        counts = coverage[path]
        executable = numbers.intersection(counts)
        missed = sorted(number for number in executable if counts[number] == 0)
        total += len(executable)
        covered += len(executable) - len(missed)
        if missed:
            uncovered[path] = missed
    return Result(covered, total, uncovered, missing)


def format_result(result: Result) -> str:
    lines = ["## Diff coverage (minimum 80%)"]
    if result.total:
        percent = 100 * result.covered / result.total
        lines.append(f"{result.covered}/{result.total} instrumentable changed lines: {percent:.2f}%")
    elif not result.missing:
        lines.append("Not applicable: no instrumentable product-code additions or modifications.")
    else:
        lines.append("No measurable changed lines; missing source coverage must be resolved.")
    lines.append(f"**{'PASS' if result.passed else 'FAIL'}**")
    if result.missing:
        lines.append("Changed product source files missing from LCOV (or without line counts):")
        lines.extend(f"- `{path}`" for path in result.missing)
    if result.uncovered:
        lines.append("Uncovered changed lines:")
        for path, numbers in result.uncovered.items():
            lines.append(f"- `{path}`: " + ", ".join(map(str, numbers)))
    return "\n".join(lines) + "\n"


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--base", required=True, help="PR target commit SHA")
    parser.add_argument("--lcov", required=True, type=Path, help="Full LCOV line report")
    args = parser.parse_args()
    root = Path(git(Path.cwd(), "rev-parse", "--show-toplevel").strip()).resolve()
    # Actions checks out the synthetic merge commit for pull_request.
    # Comparing it with its first parent measures exactly the integrated PR.
    try:
        if git(root, "rev-parse", "HEAD^1").strip() != git(root, "rev-parse", args.base).strip():
            raise ValueError("Checked-out merge commit does not match the PR base SHA")
        result = evaluate(changed_lines(root, args.base), read_lcov(args.lcov, root))
    except (OSError, ValueError, subprocess.CalledProcessError) as error:
        print(f"Diff coverage cannot be verified: {error}", file=sys.stderr)
        return 1
    summary = format_result(result)
    print(summary)
    if os.environ.get("GITHUB_STEP_SUMMARY"):
        with open(os.environ["GITHUB_STEP_SUMMARY"], "a", encoding="utf-8") as file:
            file.write(summary)
    return 0 if result.passed else 1


if __name__ == "__main__":
    sys.exit(main())
