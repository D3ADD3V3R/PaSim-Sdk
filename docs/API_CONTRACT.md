# Public backend contract, version 1

The [SDK](../src/lib.rs) is a Rust source-level interface. Rebuild consumers against compatible sources; Rust trait objects are not a stable ABI. No C ABI, WASM, RPC or dynamic loading contract is published in 0.1.

1. Read backend identity and implementation version, then negotiate the exact contract version and optional determinism requirement. Version 1 accepts only version 1. A maximum duration is expressed in nanoseconds.
2. Open the backend with immutable, backend-defined configuration. The host owns the run state. Construct step requests from the committed timestamp, the exact target and an optional borrowed input due at that target. Elapsed time is checked and never wraps; a same-time request must have input.
3. Ask the backend for owned candidate state and output. It must not alter committed state, input or configuration through aliases or publish external side effects. Check the reached time before the host installs the candidate. A backend failure or horizon mismatch must not publish the proposal. Dropping run state closes the run; reopening initializes it at zero.

The input and output types are specified by each backend adapter. Each physical adapter must document the units of its quantities; the SDK does not assume that arbitrary values carry SI units. The provided test adapter processes synthetic pulse counts and makes no physical or cross-platform floating-point accuracy claims.

The serialized JSON component package contract lives with PaSim-Components. This SDK does not serialize backend traits, configuration or run state. Snapshots, rollback, coupling and future binary interfaces have no v1 contract.

The [downstream fixtures](../tests/source_contract.rs) check accepted and rejected negotiation, duration bounds at maximum virtual time, typed errors, validation before commit, and exact repeated execution. Run `cargo test --locked --offline` in this repository alone.
