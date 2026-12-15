# <img src="https://raw.githubusercontent.com/imazen/zenextras/main/assets/icon.svg" width="32" height="32" align="absmiddle" alt=""> zenextras

Format crates for the zen image ecosystem: PDF, SVG, JPEG 2000, OpenEXR and
Photoshop files, plus experimental video containers and codecs. Each crate wraps a
Rust decoder (or our own code) behind the `zencodec` and `zenpixels` interfaces, so
these formats work in the same pipelines as zenjpeg, zenpng and zenwebp.

| Crate | What it does | License |
|:--|:--|:--|
| [zenpdf](zenpdf/) | PDF page rendering (via hayro), with page selection and render bounds | AGPL-3.0 or commercial |
| [zensvg](zensvg/) | SVG rendering and lossless optimization | MIT or Apache-2.0 |
| [zenjp2](zenjp2/) | JPEG 2000 decoding (via hayro-jpeg2000) | MIT or Apache-2.0 |
| [zenexr](zenexr/) | OpenEXR reading (via exr) | MIT or Apache-2.0 |
| [zenpsd](zenpsd/) | Photoshop PSD/PSB merged-image decoding | MIT or Apache-2.0 |

Each crate has a README with usage and features.
[Zentiff](https://github.com/imazen/zentiff) provides TIFF decoding and encoding in its own repository.

Experimental and not published: [zenivf](zenivf/) and [zenwebm](zenwebm/)
(sans-I/O container demuxers and muxers), [zenvp8](zenvp8/) (VP8 codec) and
[zenvp9](zenvp9/) (VP9 parsing and sessions).

## Building

This is a Cargo workspace. Build or test one crate with `cargo test -p zenpdf`;
the `justfile` has the common tasks.

## License & Support

Licenses are per crate (see the table and each crate's `Cargo.toml`). The
AGPL-3.0 crates are also available under a commercial license from
[Imazen](https://www.imazen.io/pricing).
