# Repository governance (M5.1)

## Branches and merge process

`main` is the accepted baseline; no direct pushes. Branch each new minor from
the approved baseline as `release/0.2.0`, `release/0.3.0`, etc. Feature and
fix branches target the current version branch; the owner reviews the final
version PR into main. Use `hotfix/<version>` for released-version fixes.
The owner alone authorizes merges, version tags and publication.
Maintain the local scoped engineering knowledge graph and record revision,
tool version and checks at handoff. Never publish private graph artifacts.

## Required status checks

In Settings > Branches (branch protection) or Settings > Rules > Rulesets
(target *only* `main`), require PRs and resolved conversations. Require the
following exact job names as status checks after they have run, with branches
up-to-date before merging:

- `check (windows-2025, x86_64-pc-windows-msvc)`
- `check (ubuntu-24.04, x86_64-unknown-linux-gnu)`
- `check (macos-15, aarch64-apple-darwin)`
- `Rust line and diff coverage (Linux x64)`

Disallow force pushes and deletion; apply the rules to admins where possible.
For a solo owner, do not require a second GitHub approval that would block
their own PRs. Owner review remains mandatory. Do not protect the
`coverage-badge` branch with these PR rules (the existing badge job writes
there on public projects). If the repository plan or permissions prevent
enforcement, report that explicitly and require manual compliance; do not
claim the branch is protected.

## Coverage

The existing pinned cargo-llvm-cov tool measures Linux x64 unit/integration
tests. The workflow retains summary, HTML and full LCOV reports; the public
badge continues to represent total line coverage on main, not diff coverage.
The private repository does not publish a coverage badge.

On each pull_request to any target branch, checkout the merge revision with
full history. Compare it to the event's target commit (the merge's first
parent). The Python standard-library checker intersects added/modified
post-image Git lines with executable line entries (DA) in LCOV. If at least
80% were executed the check passes. The exact integer comparison cannot
round 79.99% up. Deleted lines do not count, and renames are conservatively
treated as additions. A documentation-only PR or no instrumentable changes
is N/A, not 100%. A changed source file missing all line data is a failure:
investigate compilation/instrumentation, rather than automatically exclude it.

The denominator is Rust product-source files. Excluded paths: test, example,
bench and benchmark directories, tests.rs, *_tests.rs and build.rs. Put new
tests in dedicated test files/modules; existing inline test code can be
instrumented as part of a source file and must not be used to inflate the
metric. Check that conditional code, macro expansions, generics and target
specific code were actually instrumented; LLVM cannot measure uncompiled
code. This is line coverage, not branch coverage, proof of correctness,
or physical validation. Owner review of gate/workflow/exclusion changes is
mandatory because a PR can modify its own workflow.

Run the checker regressions with:

```sh
python -m unittest discover -s scripts -p 'test_diff_coverage.py' -v
```

For a local simulation of the PR gate, obtain a full LCOV report on a merge
revision and invoke:

```sh
python scripts/check_diff_coverage.py --base <target-parent-sha> --lcov coverage.lcov
```

No external coverage service, additional package dependency or public
disclosure of the private project's source/coverage is required.
