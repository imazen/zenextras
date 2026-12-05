# Shared contract dependency graph

The workspace and standalone fuzz manifests use registry requirements for the
shared interfaces. The root patches select zencodec and zencodec-testkit 0.2.0
and the 0.1.0 companions at `57620c6a`, plus zenpixels and zenpixels-convert
0.5.0 at `08f3753f`. The TIFF JPEG backend shares these contracts through
zenjpeg at `0a2d8858`.

A downstream application must provide its own patches while these versions are
unpublished. Dependency-root patches do not propagate. This includes the chosen
TIFF and PDF backend forks when the application needs those behaviors; copying
only the interface patches does not select the native forks.

Run `just contract-graphs RECEIPTS` from an isolated export outside inherited
workspace path overrides. It preserves full metadata and before/after locks,
checks the root, all five standalone fuzz graphs and the EXR benchmark tool,
and rejects duplicates or unexpected dependency sources.

## October 28 qualification

The old TIFF CICP-only P3 control expected the compact `DISPLAY_P3_V4` constant.
The current `icc-db` synthesizer deliberately emits a canonical CICP-tagged
profile; the compatibility constant remains exported for explicit callers.
The integration control keeps exact generated-carrier equality and adds an
independent Display-P3 tag check and exact sample equality. Production TIFF
encoding code is unchanged by this migration.

Six independently resolved graphs contain one source per present shared crate.
The initial lock conflict and the old-profile assertion failure remain in the
qualification receipts. Native performance, codec workspace bounds and release
readiness are separate from dependency identity.

Default and all-feature workspace tests, no-default compilation, strict
all-target/all-feature Clippy, all five fuzz-graph target compilations and
unchanged public API snapshots pass on the
paired graph. [Qualification receipt](../benchmarks/shared_contract_graph_2026-10-28.json)
records exact source identities, counts and all initial failures. These are local
validation results; platform CI follows the push.
