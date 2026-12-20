# Changelog

## [Unreleased]

### QUEUED BREAKING CHANGES

- `PsdMetadata` adds `pub merged_alpha: Option<bool>` for the resolved extra-plane transparency state, and `PsdInfo` adds `used_channels`, `has_alpha`, and `output_descriptor` (`PsdHeader` retains its wire-only fields).

- Requires zencodec `>=0.2.0`: `PsdDecodeJob` implements `with_pulse`.

### Fixed

- Keep saved masks and spot channels out of merged transparency. Honor layer counts, transparency tags and channel records, retaining the single unlabelled alpha fallback for flat images.

- `capabilities().stop()` was false although the decode polls its stop (when it starts, every 64th scanline of an RLE image or each ZIP chunk, and before interleaving); it is now true.

## 0.1.0

- Initial release: PSD (v1) and PSB (v2) merged-render decoder with `zencodec` and structural `inventory` support.
