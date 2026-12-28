# Agent rules
Readable documented code; public-only dependencies; no private PaSim source, graphs or secrets. Validate schemas and tests, record provenance. Use local scoped knowledge graph and refresh after changes. Do not claim compatibility without tests.

## Repository governance and quality gates

- `main` contains only owner-accepted versions. Never push directly to it.
  Develop each minor version on `release/<major>.<minor>.0`; use scoped
  `feature/*` or `fix/*` branches and target the version branch as needed.
  Use `hotfix/<version>` for fixes to a released version.
- Open a PR into the version branch for feature work and a final PR into
  `main` for the whole version. Commit and push only to the working branch,
  report exact revisions, update the scoped knowledge graph locally, and
  wait for independent review and explicit owner acceptance. Only the owner
  authorizes merging, tagging and publishing; never auto-merge.
- Every PR requires at least **80% line coverage of newly added or modified
  instrumentable Rust product-code lines**, measured against the actual target
  branch at the tested integration commit. A failure blocks merge; compare
  the exact counts without rounding. No executable changes means N/A.
  Missing or invalid coverage evidence must fail, not pass silently.
- Use the existing pinned Rust toolchain, cargo-llvm-cov and the repository's
  GitHub Actions workflow. Overall coverage is informational and does not
  replace diff coverage. Test fixtures, examples, benchmarks and build scripts
  are not product code; put new unit/integration tests in separate test files
  (e.g. `tests/`, `src/tests.rs`, `src/tests/`, `*_tests.rs`) so tests cannot
  inflate product coverage. Do not move product code into excluded paths.
- Tests must verify meaningful behavior, edge cases and failure conditions.
  Extra review is required for code not instrumented on Linux x64 (other
  targets/features, uninstantiated generics and macros); do not claim those
  lines are covered. Never weaken the gate, change exclusions or alter tests
  just to achieve the target. Changes to the gate, workflow or exclusions
  require explicit owner review. Keep all existing native CI checks green.
- Configure `main` to require a pull request, all native matrix checks and
  the coverage check, an up-to-date branch and resolved review conversations.
  Prevent force pushes, deletion and bypass where the repository plan allows.
  Do not require a second-account approval until a reviewer is available.
  See [repository governance](docs/REPOSITORY_GOVERNANCE.md).
