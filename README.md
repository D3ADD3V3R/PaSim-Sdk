# PaSim-SDK

Public Rust source contracts for simulation backend adapters, with an independent mock host. No private dependencies or proprietary algorithms.

M4 introduces contract version 1 for backend identity, capability negotiation and bounded candidate steps. It is not a binary plugin ABI, loader or physical solver. See the [API contract](docs/API_CONTRACT.md) for ownership and compatibility.

Clone this repository on its own and run `cargo test --locked --offline` after installing the pinned Rust toolchain. The [compatibility fixtures](tests/source_contract.rs) exercise the public crate as a downstream consumer.

The versioned component manifest is a separate JSON contract owned by PaSim-Components; the SDK neither loads components nor depends on that repository. License: [Apache-2.0](LICENSE).
