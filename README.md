# PaSim SDK

**Public Rust contracts for independent simulation backend adapters.**

[![Build & tests](https://github.com/D3ADD3V3R/PaSim-Sdk/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/D3ADD3V3R/PaSim-Sdk/actions/workflows/ci.yml)
[![Coverage workflow](https://github.com/D3ADD3V3R/PaSim-Sdk/actions/workflows/coverage.yml/badge.svg?branch=main)](https://github.com/D3ADD3V3R/PaSim-Sdk/actions/workflows/coverage.yml)
[![Line coverage](https://raw.githubusercontent.com/D3ADD3V3R/PaSim-Sdk/coverage-badge/coverage.svg)](https://github.com/D3ADD3V3R/PaSim-Sdk/actions/workflows/coverage.yml)
[![Rust 1.101.0](https://img.shields.io/badge/Rust-1.101.0-dea584?logo=rust)](rust-toolchain.toml)
[![License: Apache 2.0](https://img.shields.io/badge/License-Apache%202.0-blue)](LICENSE)

PaSim — Virtual Hardware Studio is being developed as a high-performance hardware and multiphysics simulation environment. This repository provides its open source-level backend contract: a small, dependency-free library that can be built and tested independently of the proprietary host.

> **Development status:** v0.1.0, backend contract v1. The interface is a Rust source contract, not a released binary plugin ABI or a physical simulator.

## What the SDK provides

- **Backend identity and negotiation:** explicit contract version, implementation identity, determinism requirement and maximum step duration.
- **Checked virtual time:** unsigned nanoseconds, explicit target horizons and rejection of reversed or unbounded steps.
- **Transactional proposals:** borrow committed state, propose owned next state and output, then validate the reached time before the host commits.
- **Typed diagnostics:** backend-specific errors and shared contract validation errors.
- **Independent compatibility fixtures:** a synthetic downstream adapter and mock host test repeatability, time boundaries and rejection of invalid proposals.

## Architecture

~~~mermaid
flowchart LR
    H["Independent host"] --> N["Negotiate v1"]
    N --> B["Backend adapter"]
    H --> S["Committed run state"]
    S --> B
    B --> P["Candidate state + output"]
    P --> V{"Valid target?"}
    V -->|Yes| C["Commit"]
    V -->|No| R["Reject proposal"]
~~~

The host owns simulation time and run state. Backend implementations must not mutate committed state through aliases or publish external side effects while proposing a step. See the [API contract](docs/API_CONTRACT.md) for precise obligations and compatibility rules.

## Quick start

Install [Rustup](https://rustup.rs/). The checked-in toolchain file selects Rust 1.101.0.

~~~sh
git clone https://github.com/D3ADD3V3R/PaSim-Sdk.git
cd PaSim-Sdk
cargo test --locked --offline
~~~

No sibling checkout or external Cargo dependency is needed. The SDK is not currently advertised as a crates.io release; build it directly from this repository.

### Negotiate a bounded step

~~~rust
use pasim_sdk::{
    BackendInfo, CONTRACT_V1, HostRequirements, VirtualTime, negotiate,
};

fn main() -> Result<(), pasim_sdk::ContractError> {
    let backend = BackendInfo {
        id: "example.tally",
        implementation_version: "0.1.0",
        contract_version: CONTRACT_V1,
        deterministic: true,
        max_step_ns: std::num::NonZeroU64::new(10),
    };
    let requirements = HostRequirements {
        contract_version: CONTRACT_V1,
        require_determinism: true,
    };
    let agreement = negotiate(backend, requirements)?;
    let input = 3_u32;
    let request = agreement.request(
        VirtualTime::ZERO,
        VirtualTime::from_nanos(5),
        Some(&input),
    )?;
    assert_eq!(request.elapsed_ns(), 5);
    Ok(())
}
~~~

For a complete implementing adapter and a caller that checks a proposal before committing, see [the downstream test fixture](tests/source_contract.rs).

## Verification

Native CI runs the same locked build, formatting, Clippy, tests and Rustdoc checks on Windows x64 (MSVC), Linux x64 and macOS ARM64 (Apple Silicon).

~~~sh
cargo fmt --all -- --check
cargo build --locked --offline
cargo clippy --all-targets --locked --offline -- -D warnings
cargo test --locked --offline
cargo doc --no-deps --locked --offline
~~~

Coverage is measured separately on Linux x64 using [cargo-llvm-cov](https://github.com/taiki-e/cargo-llvm-cov). The badge represents the last published successful measurement on main, not a target or an estimate. JSON and HTML reports are available from the Coverage workflow artifacts for 30 days. Rustdoc tests run in regular CI but are not included in the stable coverage measurement. Coverage is not evidence of physical correctness or a formal proof.

To reproduce the measurement locally:

~~~sh
rustup component add llvm-tools-preview
cargo install cargo-llvm-cov --version '=0.9.4' --locked
cargo llvm-cov --locked --offline --html
~~~

## Scope and compatibility

| Available in contract v1 | Not provided in v1 |
| --- | --- |
| Rust source API and mock host | Stable binary ABI or dynamic plugin loader |
| Exact virtual time and bounded candidate steps | Multiphysics coupling, rollback or snapshots |
| Capability negotiation and typed errors | Physical solvers or MCU models |
| Native CI on three platforms | Proprietary host or application internals |

## Related project

[PaSim Components](https://github.com/D3ADD3V3R/PaSim-Components) defines the independent JSON component manifest and validation tools. Neither public repository depends on the other or the proprietary host.

## Contributing

Issues and focused pull requests are welcome. Keep public contracts explicit, readable and documented. Include reproducible tests for changes, preserve existing compatibility or clearly propose a versioned change, and do not include proprietary source, third-party material without redistribution rights, secrets or private graph data. See [AGENTS.md](AGENTS.md).

## License

[Apache License 2.0](LICENSE) applies to the SDK's original code and documentation. No proprietary PaSim application or solver is distributed in this repository.
