# Changelog

[![commits since latest release](https://img.shields.io/github/commits-since/imazen/zenextras/latest?style=flat-square)](https://github.com/imazen/zenextras/releases)

Workspace-level changes and cross-crate notes. Per-crate history lives in each
member's own changelog (e.g. [`zentiff/CHANGELOG.md`](zentiff/CHANGELOG.md));
member entries here reference those files.

## Workspace

### [Unreleased]

- Moved `zenivf`, `zenwebm`, `zenvp8`, and `zenvp9` with full git history to [`imazen/zenvideo`](https://github.com/imazen/zenvideo). `zenextras` now focuses on image format crates (`zensvg`, `zenjp2`, `zenpdf`, `zenexr`, `zenpsd`).

- Update the workspace and its standalone fuzz crates to the shared zencodec
  operating-point contract. The TIFF encoder supports checked effort,
  decode-complexity, and native settings through concrete and erased jobs.

- Bump `enough` to `0.4.5`, `zenbench` to `0.1.11`, and `zenutils-apidoc` to `0.1.1` across workspace members, standalone fuzz crates, `apidoc`, and `tools/exr-decode-bench`; refresh root and fuzz `Cargo.lock` files while preserving the shared `zencodec`/`zenpixels`/`ultrahdr-core` contract pins.
- Remove `macos-26-intel` from inert member workflow matrices (`zenpdf/.github/workflows/ci.yml`, `zentiff/.github/workflows/ci.yml`) and align matrix platform count comments.
- Merge `research/media-codec-qualification` (0f3026d3): the media-codec
  qualification lane lands under [`research/media-codecs/`](research/media-codecs/README.md)
  — H.264/audio/VP8/VP9 candidate audits, probes and evidence, port briefs,
  and `zenvp8`, a safe-Rust VP8 **video** decoder (byte-exact vs libvpx;
  experimental encoder behind the `encoder` feature). `zenvp8` is a
  standalone workspace under `research/`, not a member crate; it is not
  built by workspace or CI commands.
- TIFF typed conversion buffers and TIFF/SVG/PDF/JP2 zero-byte helpers request allocator-zeroed storage with their existing failure policies. Typed TIFF buffers require Zeroable rather than assuming Default is zero.

### Fixed

- Bound `zensvg` internal XML entity amplification and reject cyclic/lasso `href` and paint/resource `url(#id)` graphs before `usvg` parsing; see [`zensvg/CHANGELOG.md`](zensvg/CHANGELOG.md).
- Pass `--security-opt seccomp=unconfined` in `CROSS_CONTAINER_OPTS` for the `test-i686` CI job.
- Resolve the host TIFF corpus cache to an absolute workspace path before Cargo runs integration tests from a member directory.

### Tooling

- `tools/exr-decode-bench` (standalone, never built by the workspace or CI): decode speed of B44/B44A/DWAA/DWAB (NONE/ZIP/PIZ as references) in zenexr and `exr` against OpenEXR C++, same bytes in, bit-identical pixels out, same threads. Results for 1 and 8 threads in [`benchmarks/exr_decode_2026-10-22.md`](benchmarks/exr_decode_2026-10-22.md) (95118e4f).

### Dependency integration

- Move root and standalone fuzz graphs to the verified zencodec main family
  `f02a17ec` and paired pixels `283655c5`. Replace direct shared git edges in
  TIFF/IVF/WebM with registry requirements so consumers can select one family
  through root patches. Keep existing floors and current-plus-next ceilings.
  Add six-graph identity receipts and align the TIFF P3 synthesis test with the
  canonical CICP-tagged carrier, preserving exact bytes and samples. See
  [graph contract](docs/shared-contract-graph.md).

- Every member is on one zencodec 0.2 core family, zenpipe's `6214c93c` (zencodec PR 168), superseding the `f73a7e0e` and `d327434b` pins below. zencodec, zencodec-testkit and zenmeta come through the workspace patch; zentiff, zenivf and zenwebm name the same revision directly. zenjpeg moves from `cf7b051b` to zenpipe's `d099267c` (its decoder is unchanged), and ultrahdr-core is patched to zenpipe's `61097504`, because crates.io 0.6.0 is on zencodec 0.1. The root lock and every fuzz lock hold one zencodec, one family source each (run 53b). The zenpdf and zentiff fuzz manifests had drifted from the parent's hayro-syntax and image-tiff forks, so the PDF fuzzer built registry hayro-syntax without the resource-limit fork; both now name the parent's forks.
- The zencodec adapters keep the job's `SharedPulse` (zencodec 0.2 `with_pulse`). Each crate's `tests/pulse.rs` installs the pulse four ways: a pulse that cannot report, one that can, the deprecated `with_stop`, and the erased job's `set_pulse`. A stop at entry is refused with its reason, and a one-shot stop at every poll ends the operation with its reason. Each crate polls an exact set of checkpoints. An unstopped pulse changes no output byte against the native API, and zentiff's JPEG pages also match libtiff's recorded hashes. The tests also tell cooperative cancellation between native calls from interruption inside one. Measured with every arm alike (run 53b):
  - PDF: 3 polls at 595x841 and at 2381x3367.
  - SVG: 3 polls at 40x30 and at 400x300.
  - TIFF strip pages: decode 2 and encode 2, at 64x48 and at 512x384.
  - PSD: 6 polls at 16x70 and 9 at 16x140. One is between native calls; the rest are inside the merged-image decode.
  - TIFF JPEG pages: `quad-jpeg.tif` 482 polls, of which 26 are between native calls (zentiff: 2 plus one per chunk) and 456 inside zenjpeg; `tiled-jpeg-ycbcr.tif` 514 polls, 34 between and 480 inside.
- Move `zenivf` and `zenwebm` to zencodec review revision `f73a7e0e`: their demuxers and muxers take `&dyn zencodec::Pulse` and name `InputRequest`; tests and examples use `NoPulse` and `MuxFinish::apply_to` (`apply_finish` is deprecated there), and neither crate depends on `enough` directly. The other members stay on `d327434b` until they migrate.
- zenjpeg 0.9.0 (git `a2a128ab`) and zenanalyze 0.2.0 (git `8ca647c5`) patched in for zentiff's new `zenjpeg` feature; drop the patches once both are on crates.io.
- tiff (lilith/image-tiff fork) `da9f8647` → `0219e709` in the workspace and zentiff fuzz manifests: CCITT, YCbCr, tiled-planar and predictor fixes from an inventory of open upstream issues (fork `docs/UPSTREAM_GAPS.md`), fax 0.3.0. The fuzz manifest drops its local `fax` path patch. zentiff changes in [`zentiff/CHANGELOG.md`](zentiff/CHANGELOG.md).
- tiff (lilith/image-tiff fork) `ad468f42` → `da9f8647` in the workspace and zentiff fuzz manifests: upstream image-rs/image-tiff through PR 415, kept at the 0.11.3 public API. zentiff changes in [`zentiff/CHANGELOG.md`](zentiff/CHANGELOG.md).

- Use zencodec/zenmeta/testkit/media `d327434b` in the workspace and standalone fuzz manifests, matching streaming consumers. Workspace lint/checks, shared policy/inventory tests in both feature states and TIFF inventory fuzz compilation pass; every standalone fuzz lock is refreshed (`just contract-pin-check`, `just contract-pin-resolve`).

- Move the temporary zencodec/testkit pins to `fa49f7ce` (zencodec's `WholeFileIncremental`, PR 148).

### Added (incremental decode)

- zentiff, zenjp2, zensvg and zenpdf return `WholeFileIncremental` from `dyn_incremental_decoder` and declare `incremental`: `HeaderReady` as soon as a prefix probes, rows once the whole file is offered. Each has a `tests/sansio.rs` running the testkit's incremental contract (TIFF: encoder-written RGB8/RGBA8/gray/RGB16; JP2 and J2K fixtures; two SVG documents; the PDF fixture), wired into the host and i686 CI steps. zenexr has no zencodec decoder adapter.
- Align temporary zencodec/zenmeta/testkit pins with the checked fidelity and operation-matrix contracts (`4fda4391`). Replace coordinated git pins with released versions before publication.
- Pins move to zencodec `44c2ccaf` (zencodec PR 152: the media contracts), a descendant of `4fda4391`; root and fuzz locks re-resolved (the zenpdf and zensvg fuzz locks had drifted to crates.io zencodec 0.1.26, which lacks `inventory`).
- Pins move to zencodec `a8b35aa0` (PR 152 head: `Packet::discard`, inlined driver cursors); root and every fuzz lock re-resolved to that one copy.


### Added

- `zenwebm` (new member, unpublished): WebM and Matroska as a sans-I/O `zencodec-media` `Demuxer` and a pull-output `Muxer`. The demuxer reads one element per step and skips what it does not need with requests; known- and unknown-size Segments and Clusters; SimpleBlocks and BlockGroups with all three lacings (later frames of a lace keep no timestamp); track numbers mapped to indices; random access from the keyframe bit or a missing ReferenceBlock; BlockDuration, DiscardPadding (as `Packet::discard`) and BlockAdditions (as `PacketAddition`s); CodecPrivate, CodecDelay, SeekPreRoll, display size and Colour CICP on tracks. Compressed or encrypted tracks and non-unit TrackTimestampScale are refused. The muxer writes the live profile (unknown-size Segment, clusters closed at video random-access points or 5 s / 8 MiB, no patches), picks the longest tick every track clock divides (else 1 ms, rounding counted in `MuxReport`, or refused with `with_exact_timestamps`), and writes `matroska` as DocType when a codec is not a WebM one. Passes the media testkit's demuxer and muxer checks; `scripts/ffmpeg-oracle.sh` cross-checks FFmpeg-written files both ways (packet lists against ffprobe, stream copies decoding to identical framemd5).
- `zenwebm`: seeking by time (`Demuxer::seek`). The first seek indexes every block's header with range requests (payloads are not read; BlockGroups are, for ReferenceBlock): track, timestamp, key flag and per-track ordinal. Demuxing resumes at the chosen block with exact ordinals; later seeks reuse the index. Tests: the testkit seek check, a straight-demux comparison after seeking, and no landing past the last random-access point. `scripts/ffmpeg-oracle.sh` gains 30 seek checks against ffprobe's key frames (VP9, AV1, alpha, live, and H.264 Matroska).
- `zenwebm`: AV1 blocks drop a leading temporal delimiter (the Matroska AV1 mapping says it SHOULD NOT be in a Block; zenavif's encoder emits temporal units that start with one). Only a real delimiter is dropped: type 2, size 0, forbidden bit clear.
- `zenivf` (new member, unpublished): IVF as a sans-I/O `zencodec-media` `Demuxer` and pull-output `Muxer`. Fourccs map to `CodecId` (AV1, VP9, VP8, H.264, HEVC); extended headers are skipped; a frame count of 0 or all ones is unknown and a declared count must match; signed timestamps; empty, truncated and over-limit packets are typed errors. Packets carry `RandomAccess::Unknown` (IVF records none), so only `SeekScope::Any` seeks are supported, by an index scan with range requests. The muxer streams with an unknown count, or patches the count at `finish` for seekable destinations. Passes the media testkit's demuxer, seek and muxer checks.
- TIFF, JPEG 2000, SVG and PDF exercise checked policy admission and inventory through the shared testkit with inventory enabled and disabled. TIFF includes strided pixel input. EXR retains native-only inventory tests because it has no zencodec decoder adapter.

- PDF inventory oracle CI now supplies an absolute fixture directory; Cargo
  runs the test with the package directory as its working directory.

#### Changed

- Dependencies: compatible floors and locks refreshed (root and fuzz locks); hayro 0.8 held (zenpdf's hayro-syntax patch is a pinned 0.7 fork), hayro-jpeg2000 0.4 held (needs Rust 1.92) (8d2da23).
- CI: checkout v7, upload-artifact v7 (d367ded).
- **Third-party dependency pass.** Refreshed `Cargo.lock` within the existing requirements, third-party only (6d54aa2): every zen-family crate the refresh wanted to move was pinned back to what the lock already held (`archmage`/`archmage-macros` 0.9.26, `magetypes` 0.9.26, `zenpixels` 0.2.14, `zenpixels-convert` 0.2.13), verified by a package-by-package lock diff reporting 43 moved packages and zero zen-family ones. The two `[patch.crates-io]` git forks are untouched, as they must be — both carry security fixes pinned to a rev. Movers include `cc` 1.2.64 → 1.4.4, `flate2` 1.1.9 → 1.1.10, `zlib-rs` 0.6.6 → 0.6.7, `bytemuck` 1.25.0 → 1.25.2, `thiserror` 2.0.18 → 2.0.20, `getrandom` 0.3.4 → 0.4.3, `r-efi` 5.3.0 → 6.0.0, `pic-scale` 0.7.10 → 0.7.11, `zune-core` 0.5.1 → 0.5.3.
- **`resvg`/`usvg` 0.47.0 → 0.48.1 and `quick-xml` 0.39.2 → 0.42.0 in `zensvg`** (740ac6c). resvg/usvg needed no source change (`tiny-skia` stays 0.12.0). quick-xml 0.42 exposes names and text as `str` rather than `[u8]`, which took three mechanical edits in `zensvg/src/optimize.rs` — `METADATA_ELEMENTS` becomes `&[&str]`, the `<?xml` declaration guard compares string literals, and the whitespace-collapse test iterates `text.bytes()`. Same predicates and same three element names, so the optimizer strips and rewrites exactly what it did before; zensvg's 47-test suite covers it. Also de-truncated `zenjp2`'s `thiserror` `"2.0"` → `"2.0.20"` (same resolved version, lock unchanged).
- **`hayro-jpeg2000` held at 0.3.4** (latest 0.4.0). Not a drop-in: 0.4 restructures decoding so `Image::decode()` takes a `&mut DecoderContext` and returns a `DecodedImage<'_>` of per-component channel data, where 0.3 returned the interleaved `Vec<u8>` that `zenjp2/src/codec.rs` hands to `PixelBuffer::from_vec`. Adapting means new component-interleaving and bit-depth-scaling code inside a JPEG 2000 decoder, which needs verification against real JP2 conformance files rather than a compile check.
- **All four member crates' `zencodec` / `zencodec-testkit` / `zenpixels` /
  `zenpixels-convert` requirements now span the published minor and the next
  one** (13 requirement lines across `zentiff`, `zensvg`, `zenjp2`, `zenpdf`):
  `zencodec >=0.1.26, <0.3.0`, `zencodec-testkit >=0.1.0, <0.3.0`, `zenpixels
  >=0.2.10, <0.4.0`, `zenpixels-convert >=0.2.13, <0.4.0`. For a `0.x` crate
  Cargo treats the minor as the major, so a plain `"0.1.26"` meant `^0.1.26` =
  `>=0.1.26, <0.2.0` and a `zencodec 0.2.0` release would have been invisible
  until all four manifests were hand-edited — the coordinated wave the 0.1.26
  rollout already cost this repo. Floors are unchanged (each crate keeps its own
  minimum) and nothing newer is published, so resolution is identical: `cargo
  metadata --all-features` still yields exactly one copy of each. Partial
  widening is what creates the two-copies trap — a `0.1.26` and a `0.2.0` in one
  graph whose types do not unify — so the sweep was uniform. The standing
  current-plus-next rule is documented in the zencodec repo's `CLAUDE.md`.
  `[patch.crates-io]` is untouched: a patch replaces the source regardless of
  the requirement.

#### Fixed

- **Pushes to `main` now cancel their superseded CI runs.** `.github/workflows/ci.yml`
  keyed its concurrency group on `${{ github.head_ref || github.run_id }}`.
  `github.head_ref` is populated only for `pull_request` events, so on a push it
  was empty and the group fell through to `github.run_id` — unique per run, so no
  two pushes ever shared a group and `cancel-in-progress` could never fire. Every
  push started a full matrix that ran to completion even when several commits
  landed seconds apart. Now keyed on `${{ github.ref }}`, which is set for both
  event types, so PR cancellation is unchanged and consecutive pushes supersede
  each other. The same edit was applied to `zenpdf/.github/workflows/ci.yml` and
  `zentiff/.github/workflows/ci.yml`, which are **inert** (Actions only reads
  workflows from the repository root) but would carry the broken pattern forward
  if either crate were split back out.

#### Added

- **`zenexr`**: optional structural inventory from PR 37 (`6a047c5`) and first-stop
  preservation across parser I/O; see [crate history](zenexr/CHANGELOG.md).

- **`zenpdf`**: default-off PDF inventory and reused PR 33 regression/oracle
  coverage (`5621438`); see [crate history](zenpdf/CHANGELOG.md).

- **`zensvg`**: default-off configured inventory, shared render checks,
  typed error causes and reused PR33 validation. See
  [crate history](zensvg/CHANGELOG.md).

- **`zenexr`**: OpenEXR wrapper around the Rust `exr` crate, with zen pixel
  buffers, source metadata, limits and cancellation. See
  [crate history](zenexr/CHANGELOG.md) and
  [pixel validation](benchmarks/zenexr_validation_2026-09-08.md).

- GitHub Actions CI (`.github/workflows/ci.yml`): 6-platform test matrix
  (Linux x64/aarch64, macOS arm64/x64, Windows x64/arm64), i686 via `cross`
  (QEMU), wasm32-wasip1 check of zentiff's `no_std` core, clippy
  (`--all-features -D warnings`), rustfmt, and MSRV (1.93) jobs. Tests run
  with default features and `--all-features`; `--no-default-features` cores
  are checked. Previously the only workflow was scheduled fuzzing
  (`fuzz-r2.yml`) — pushes ran no tests.

#### Changed

- deps: `zencodec` moved to the published `0.1.26` and `zencodec-testkit` to
  the published `0.1.0` (crates.io) in every member; the workspace-root
  `[patch.crates-io] zencodec = { git, rev = "44ca7927" }` pre-release pin and
  the matching git-rev testkit dev-deps are removed. The `hayro-syntax` and
  `tiff` security-fork patches are unchanged. No source changes were needed —
  all members already implement the two-level `ErrorCategory` taxonomy that
  0.1.26 ships.

## zentiff

### [Unreleased]

#### Fixed (2026-08-27, zenextras#3)

- Sub-byte unpackers (`unpack_subbyte`, `unpack_palette_indices`) index-panicked
  when the strip buffer was shorter than the IFD dims implied; they now return
  `TiffError::Truncated` (regressions in `decode::tests`, mutation-verified).
- `probe()` now runs the image-tiff decoder under the default
  `TiffDecodeConfig` limits, so IFD-value / intermediate-buffer caps apply to
  metadata reads on untrusted input (they already applied to `decode`).
- EXIF scalar-list writer reserved `count` elements before checking the bytes
  were present; the check now precedes the allocation.
- Public-API snapshots (`docs/public-api/zentiff*.txt`) via the new
  workspace `apidoc/` runner (`just api-doc`).

#### Added

- `tests/fuzz_regression.rs` — the four committed crash seeds under
  `fuzz/regression/` had no harness anywhere in the crate and were never
  replayed. They now run through all three fuzz entry points (4 x 3 = 12
  invocations, all passing), with a pinned seed count and a hard failure on a
  missing corpus so the gate cannot pass vacuously. See
  [`zentiff/CHANGELOG.md`](zentiff/CHANGELOG.md).
- `InternalParams` cross-codec bundle (`__expert`). `zentiff::internal_params::InternalParams`
  (`compression` + `predictor` + `big_tiff`, all `Option<_>`) +
  `TiffEncodeConfig::with_internal_params`, gated behind the new pure-visibility
  `__expert` feature — mirrors `zenjpeg`'s bundle so one picker model drives every
  zen codec with the same Option-bundle shape. The three fields are exactly the
  `sweep::SweepVariant` axes (compression/predictor/BigTIFF). No new tunables
  (fields route through existing public builder setters).
- `sweep` module: variant-generation playbook adoption — all-trial-class
  axes (compression × predictor × BigTIFF, ≤16 cells), build-feature
  liveness structural (uncompiled lzw/deflate ids rejected),
  `tiff-<method>[-hpred][-big]` grammar + parser + totality test.
  `tests/sweep_validate.rs` gates decodability + exact roundtrip +
  liveness; its first run proved `Predictor::Horizontal` gate-shadowed
  under `Uncompressed` (now structurally excluded, pattern 10) and
  documented PackBits' byte-level-RLE loss on RGB band content.
  Adoption record: `zentiff/docs/VARIANT_GENERATION.md`.
- `sweep`: trained-scalar-head + compute-budget surface (VARIANT_GENERATION
  patterns 17–18), all additive/public. `compute_tier(&SweepVariant) -> u8`
  is an ordinal compute-cost proxy: TIFF has no continuous effort dial, so
  the tier is the compression-**method** ladder by ascending CPU cost
  (Uncompressed=0, PackBits=1, Lzw=2, Deflate=3; predictor folds in as +0).
  `SweepAxes::scalar_dense()` densely covers that compute axis — every
  compiled method at the default predictor/layout — since there is no scalar
  knob to ladder. `plan_constrained(axes, compute_limit, max_deviations)`
  adds an optional compute-tier ceiling (dropped ids reported in the new
  `SweepPlan::compute_tier_skipped`, never silently capped) and a deviation
  scope (present for cross-codec API uniformity); `plan()` now delegates to
  `plan_constrained(axes, None, None)` — signature unchanged. 3 new tests.

#### Changed

- deps: `zencodec = "0.1.26"` / `zencodec-testkit = "0.1.0"` from crates.io;
  the 44ca7927 git-rev pin is dropped (see Workspace).
- zencodec floor bumped 0.1.21 → 0.1.22; the adapter's local `hint_bakes`
  shim (inlined while 0.1.21 was the published ceiling) is replaced by the
  real `OrientationHint::bakes()` at all call sites, per the shim's own
  removal note. No behavior change.
- Docs: README overhaul — CI badge retargeted to the `zenextras` workflow;
  split a CI-badge-only `README.crates.md` (`readme = "README.crates.md"`) with
  absolute links + a refreshed crosslink footer; `repository` set to the
  `zenextras` monorepo; corrected README prose that lagged the code (GrayAlpha
  encode is Gray + `ExtraSamples`, not RGBA-widened; `with_max_memory` bounds the
  combined decode peak) and documented `__expert`, the `sweep` module, and
  Fidelity-resolves-to-`Lossless`.

#### Fixed

- GrayAlpha encode no longer widens to RGBA (2× raw bloat). A GrayAlpha
  image is now written as a Gray colortype + one `ExtraSamples` alpha channel
  (2 samples/pixel) and round-trips byte-identically as 2-channel GrayAlpha,
  not 4-channel RGBA (#1). Horizontal prediction is force-disabled for
  GrayAlpha (the `tiff 0.11.3` encoder/decoder disagree on the predictor
  stride when extra samples are present); the decode side's `Multiband`
  float mapping was corrected so f32 GrayAlpha decodes as GRAYAF32.

## zensvg

### [Unreleased]

#### Fixed (2026-08-27, zenextras#15, #16)

- **Untrusted SVG can no longer take the process down through a third-party
  panic.** The fuzz farm found `transform-origin` values that index-panic in
  svgtypes 0.16.1 (`transform_origin.rs:184`) and degenerate paths that trip
  tiny-skia 0.12.0 assertions (`scan/path.rs:221`, `alpha_runs.rs:189`,
  `pipeline/mod.rs:181`); no newer release of either crate exists. `parse_svg`
  and `render_tree` now run usvg/resvg behind a `catch_unwind` boundary and
  surface a new `SvgError::RendererPanicked(String)` (category
  `Internal(Dependency)`). Stable replay gate `tests/fuzz_regression.rs` over
  `fuzz/regression/{fuzz_render,fuzz_parse}/` with the five minimized farm
  artifacts (all ≤ 3.4 KB); mutation-verified (guard off → 4 seeds escape).
  Consumers built with `panic = "abort"` still need a sandbox.

#### Added

- `zencodec::CategorizedError` impl for `SvgError` — maps every variant to the
  origin-first, two-level `ErrorCategory` (`Image`/`Request`/`Resource`/`Policy`/
  `Lifecycle`/`Io`/`Internal`, zencodec PR #116, unreleased). Full Pattern-B
  migration: the `zencodec` decode trait boundary (`SvgDecoderConfig`/
  `SvgDecodeJob`/`SvgDecoder`) now returns `whereat::At<zencodec::CodecError>`
  instead of the bare native `SvgError`, via a new `From<SvgError> for
  At<CodecError>` bridge (new `whereat` dependency). `usvg::Error` is now
  mapped per-variant (`ElementsLimitReached` → `Resource::Limits(Scans)`;
  every other variant → `Image::Malformed`) instead of blanket-stringified.
  The former `SvgError::Render(String)` grab-bag (three distinct origins in
  one variant) is split into `ZeroOutputDimensions` (Request, caller-fixable
  render options), `AllocationFailed` (Resource::OutOfMemory, tiny-skia raster
  alloc), `PixelBufferMismatch` (Internal::Bug, zensvg's own invariant), `Sink`
  (Internal::Dependency, opaque caller sink failure), and `XmlWrite`
  (Internal::Dependency, `optimize` feature). `SvgError::LimitExceeded(String)`
  is replaced by `Limit(zencodec::LimitExceeded)` (typed, preserves
  `LimitKind`) plus a new `DecompressionBomb { actual, max }` for the SVGZ
  decompression-bomb guard (no `LimitExceeded` variant carries that shape).
  `zencodec-testkit`'s `check_decode_truncation_series` now gates SVG
  truncation handling in CI. Adds a `zencodec-testkit` dev-dependency and a
  workspace-root `[patch.crates-io]` pin to the unreleased zencodec commit;
  drop both once zencodec 0.1.26 publishes. zencodec floor bumped
  0.1.24 → 0.1.25.
- `DecoderConfig::estimate_decode_resources` — a conservative, uncalibrated
  render estimate (output RGBA8 raster as a firm floor + a generous
  content-dependent working-set multiple for the parsed `usvg` tree / tiny-skia
  render context, SERIAL, `at_cores`). Additive trait method only.
- `zencodec::AllocPreference` boundary plumbing: the decode boundary lowers the
  3-mode preference (`ResourceLimits::prefer_fallible_allocations`) onto a
  crate-local `AllocPref` threaded to the renderer, plus a tested 3-mode
  `alloc_util` helper for parity with the sibling codecs. zensvg's raster is
  allocated inside `tiny-skia` (`Pixmap::new`), a transitive allocation the
  crate does not own, so there is **no** zensvg-owned untrusted render
  allocation to convert today — the preference is a no-op for output pixels
  (and `tiny-skia` already fails gracefully on oversized rasters). A 3-mode
  byte-identity render test proves the plumbing never perturbs output.
- zencodec floor bumped 0.1.13 → 0.1.24 (for `AllocPreference` + the
  `estimate` module).

#### Changed

- deps: `zencodec = "0.1.26"` / `zencodec-testkit = "0.1.0"` from crates.io;
  the 44ca7927 git-rev pin is dropped (see Workspace).
- Docs: README overhaul — added the full badge row (CI badge → the `zenextras`
  workflow), a Quick start, and the crosslink footer; split a CI-badge-only
  `README.crates.md` (`readme = "README.crates.md"`) with absolute links; and
  fixed `repository` (was the non-existent `imazen/zensvg`) to the `zenextras`
  monorepo.

#### Fixed

- README "SVG Optimization" doctest failed under default features (it uses
  the non-default `optimize` feature). The README block is now `rust,ignore`
  with a feature note, and the same example was added as a real doctest on
  the `optimize` module so it compiles and runs under `--features optimize`
  (exercised by CI's `--all-features` test pass).

## zenjp2

### [Unreleased]

#### Added

- Migrated from a native `type Error = At<Jp2Error>` (Pattern A) to
  `type Error = At<zencodec::CodecError>` (Pattern B) across all three
  zencodec decode trait impls in `codec.rs`, and implemented
  `zencodec::CategorizedError` for `Jp2Error` against the new two-level
  origin-first `ErrorCategory` (zencodec PR #116, unpublished, patched via
  the workspace-root `[patch.crates-io]` git-rev
  `2427387f86c77fdf773ae2fa219926a49cd32d99`). `hayro_jpeg2000::DecodeError`
  is matched variant-by-variant (not stringified): `DecodingError::UnexpectedEof`
  → `Image(UnexpectedEof)`, `FormatError::Unsupported` →
  `Image(Unsupported(Type))`, `MarkerError::Unsupported` →
  `Image(Unsupported(Feature))`, everything else → `Image(Malformed)`. All 6
  resource-cap sites (width/height/pixels/memory/input-size, previously one
  stringified `LimitExceeded(String)`) now construct typed
  `zencodec::LimitExceeded` variants so the `LimitKind` survives into the
  category; the 2 genuine allocation-failure sites in `alloc_util.rs` (which
  stay zencodec-feature-agnostic) are now `Jp2Error::OutOfMemory(String)` →
  `Resource(OutOfMemory)`, distinct from a configured cap. The dead
  `Unsupported(String)` variant (unused) was removed. Wired
  `zencodec-testkit::check_decode_truncation_series` +
  `check_decode_error_envelope` (dev-dep, same git rev) into
  `tests/zencodec_truncation.rs` against tiny in-tree `test.jp2`/`test.j2k`
  fixtures (16x16 gradient, both the JP2 container and raw J2K codestream
  forms) — both passed on the first run against both fixtures, confirming
  the envelope migration correctly survives the dyn-erased decode boundary
  and every truncation offset categorizes inside the accepted `Image(_)` arm.
  `zenjp2` has never been published, so this is not a break of any released
  API.
- `DecoderConfig::estimate_decode_resources` — an uncalibrated structural
  decode estimate (full output pixel plane + wavelet/tile working set + fixed
  overhead, ~60 Mpix/s, SERIAL, `at_cores`). Additive trait method only.
- `zencodec::AllocPreference` boundary plumbing: the decode boundary lowers the
  3-mode preference (`ResourceLimits::prefer_fallible_allocations`) onto a
  crate-local `AllocPref` threaded to the decoder, plus a tested 3-mode
  `alloc_util` helper for parity with the sibling codecs. zenjp2's output
  buffer is allocated inside `hayro_jpeg2000` (`Image::decode`), a transitive
  allocation the crate does not own, so there is **no** zenjp2-owned untrusted
  decode allocation to convert today — the preference is a no-op for output
  pixels. The 3-mode boundary plumbing is tested (a real byte-identity decode
  needs a JP2 fixture, which is not available in-tree — zenjp2 is decode-only
  and there is no JP2 encoder in the workspace; helper-level byte identity is
  covered by `alloc_util`'s tests).
- zencodec floor bumped 0.1.13 → 0.1.24 (for `AllocPreference` + the
  `estimate` module).

#### Changed

- deps: `zencodec = "0.1.26"` / `zencodec-testkit = "0.1.0"` from crates.io;
  the 44ca7927 git-rev pin is dropped (see Workspace).
- Docs: added a README (the crate had none) with the full badge row (CI badge →
  the `zenextras` workflow), a Quick start, an output-format table, and the
  crosslink footer; split a CI-badge-only `README.crates.md`
  (`readme = "README.crates.md"`); and fixed `repository` (was the non-existent
  `imazen/zenjp2`) to the `zenextras` monorepo.

## zenpdf

### [Unreleased]

#### Fixed (2026-08-27, zenextras#2, #13, #14)

- `PageSelection::All` is bounded by `max_pages` BEFORE the index list is
  materialized (a document declaring millions of pages no longer allocates
  them just to be rejected). Unit test, mutation-verified.
- Farm OOM (#13) and slow-unit (#14) artifacts verified fixed on current main
  (hayro 0.7 + the `lilith/hayro` decompression cap): all four run in < 1 ms at
  ~200 MB peak. Committed as `fuzz/regression/fuzz_render/` seeds replayed by
  the new stable `tests/fuzz_regression.rs` (panic + 5 s wall budget gate).
- Residual from #2: hayro-interpret still allocates embedded images at their
  declared dimensions (CLAUDE.md item 4) — documented, not fixable in zenpdf.

#### Added

- `DecoderConfig::estimate_decode_resources` — a conservative, uncalibrated
  render estimate (output RGBA8 raster as a firm floor, ~2× during
  pixmap→buffer conversion, + a generous content-dependent working-set multiple
  for the parsed document / interpreter / embedded resources, SERIAL,
  `at_cores`). Additive trait method only.
- `zencodec::AllocPreference` boundary plumbing: the decode boundary lowers the
  3-mode preference (`ResourceLimits::prefer_fallible_allocations`) onto a
  crate-local `AllocPref` threaded to the decoder, plus a tested 3-mode
  `alloc_util` helper (gated behind `zencodec`) for parity with the sibling
  codecs. zenpdf's raster is produced inside `hayro` (`hayro::render`), a
  transitive allocation the crate does not own, so there is **no** zenpdf-owned
  untrusted render allocation to convert today — the preference is a no-op for
  output pixels (and zenpdf already gates requested dimensions against limits
  before hayro allocates). A 3-mode byte-identity render test proves the
  plumbing never perturbs output.
- zencodec floor bumped 0.1.13 → 0.1.24 (for `AllocPreference` + the
  `estimate` module).

#### Changed

- deps: `zencodec = "0.1.26"` / `zencodec-testkit = "0.1.0"` from crates.io;
  the 44ca7927 git-rev pin is dropped (see Workspace).
- Docs: README overhaul — CI badge retargeted to the `zenextras` workflow;
  refreshed crosslink footer; split a CI-badge-only `README.crates.md`
  (`readme = "README.crates.md"`, `README.md` retained for the `include_str!`
  docs path) with absolute license links; and `repository` set to the
  `zenextras` monorepo.
