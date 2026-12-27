# SDK CI

The workflow builds this checkout independently on native Windows x64, Linux x64 and macOS ARM64. It checks formatting, Clippy, tests and Rustdoc with locked offline Cargo commands. The integration fixtures exercise the public source API and do not require a separate host application or any sibling checkout.

The native matrix also runs `cargo build --release --locked --offline` and `cargo test --release --locked --offline`. The separate Linux coverage workflow retains the README badge and reports; it is not a release or a formal correctness gate.
