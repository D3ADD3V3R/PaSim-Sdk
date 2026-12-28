"""Regression tests for the CI gate, including real Git diff hunks."""

from pathlib import Path
import subprocess
import tempfile
import unittest

from check_diff_coverage import changed_lines, evaluate, is_product_source, read_lcov


class DiffCoverageTests(unittest.TestCase):
    def test_exact_threshold(self):
        changes = {"src/lib.rs": set(range(1, 6))}
        for hits, expected in [(4, True), (3, False)]:
            counts = {n: int(n <= hits) for n in range(1, 6)}
            with self.subTest(hits=hits):
                self.assertEqual(evaluate(changes, {"src/lib.rs": counts}).passed, expected)

    def test_no_rounding_up(self):
        counts = {n: int(n < 79999) for n in range(1, 100000)}
        self.assertFalse(evaluate({"src/lib.rs": set(counts)}, {"src/lib.rs": counts}).passed)

    def test_only_changed_instrumentable_lines_count(self):
        result = evaluate({"src/lib.rs": {2, 3, 5}}, {"src/lib.rs": {1: 0, 3: 1, 5: 0}})
        self.assertEqual((result.covered, result.total), (1, 2))
        self.assertEqual(result.uncovered, {"src/lib.rs": [5]})

    def test_missing_source_fails_closed(self):
        self.assertFalse(evaluate({"src/new.rs": {1}}, {"src/lib.rs": {1: 1}}).passed)
        self.assertFalse(evaluate({"src/new.rs": {1}}, {"src/new.rs": {}}).passed)

    def test_no_instrumentable_changes(self):
        self.assertTrue(evaluate({}, {"src/lib.rs": {1: 0}}).passed)
        self.assertTrue(evaluate({"src/lib.rs": {7}}, {"src/lib.rs": {1: 0}}).passed)

    def test_test_and_benchmark_sources_excluded(self):
        for path in ["tests/regression.rs", "crates/a/src/tests.rs", "crates/a/src/tests/a.rs",
                     "benchmarks/kernel.rs", "src/foo_tests.rs", "build.rs", "README.md"]:
            self.assertFalse(is_product_source(path), path)
        self.assertTrue(is_product_source("apps/mcp-server/src/main.rs"))

    def test_lcov_combines_records_and_ignores_external_sources(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory).resolve()
            report = root / "coverage.lcov"
            report.write_text(
                f"SF:{root}/src/lib.rs\nDA:1,0\nDA:3,2\nend_of_record\n"
                "SF:src/lib.rs\nDA:1,1\nDA:2,0\nend_of_record\n"
                "SF:/external/dependency.rs\nDA:1,9\nend_of_record\n",
                encoding="utf-8",
            )
            self.assertEqual(read_lcov(report, root), {"src/lib.rs": {1: 1, 2: 0, 3: 2}})

    def test_empty_and_malformed_report_rejected(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory).resolve()
            report = root / "coverage.lcov"
            for contents in ("", "SF:src/lib.rs\nDA:1,1\n", "DA:1,1\nend_of_record\n"):
                report.write_text(contents, encoding="utf-8")
                with self.assertRaises(ValueError):
                    read_lcov(report, root)

    def test_git_diff_real_added_modified_deleted_and_test_lines(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)

            def git(*args):
                return subprocess.check_output(["git", "-C", str(root), *args], text=True)

            git("init", "-q")
            git("config", "user.email", "test@example.invalid")
            git("config", "user.name", "Coverage Test")
            (root / "src").mkdir()
            (root / "tests").mkdir()
            source = root / "src" / "lib.rs"
            source.write_text("first\nold\nkeep\nremove\nlast\n")
            git("add", ".")
            git("commit", "-qm", "base")
            base = git("rev-parse", "HEAD").strip()
            source.write_text("first\nnew\nadded\nkeep\nlast\n")
            (root / "src" / "new file.rs").write_text("new\nsource\n")
            (root / "tests" / "regression.rs").write_text("test\n")
            git("add", ".")
            git("commit", "-qm", "change")
            self.assertEqual(changed_lines(root, base),
                             {"src/lib.rs": {2, 3}, "src/new file.rs": {1, 2}})


if __name__ == "__main__":
    unittest.main()
