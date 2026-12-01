# TypeCORE

TypeCORE is the shared library of the TypeOffice document apps: the document model and its
package codec, fonts, text measurement and layout, the display list and its raster, SVG and PDF
backends, the authoring layer (TSX transform, evaluation, building, queries, language server),
the editing session, and the app layer the apps' windows are built from (the look, the canvas,
the panels, localization, commands, and the desktop, web and embedded shells). Each product
(TypeSlides first) adds its own crates on top of it and pins this repository by commit.

The crates hold no product notion. `scripts/crate-boundaries.py` checks that every crate here
depends on TypeCORE crates only; the design of the shared layer and its contracts with the
products are in `docs/design/` (Korean).

## Building

- Rust: the toolchain `rust-toolchain.toml` names, with the `wasm32-unknown-unknown` target.
- The app font set the text tests measure with: `python3 scripts/fetch-fonts.py` fetches the
  faces `fonts/fonts.lock` pins into `target/fonts`; `SLIDEGLANCE_FONTS` names another folder.

```
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo clippy --workspace --target wasm32-unknown-unknown -- -D warnings
cargo test --workspace
python3 -I scripts/crate-boundaries.py
```

## Layout

| Folder | Holds |
| --- | --- |
| `crates/` | the TypeCORE crates |
| `vendor/` | patched copies of published crates every dependent patches the same way |
| `fonts/` | the app font set's lock, its coverage table and the metric sources |
| `testing/` | the test tools the crates take as dev-dependencies, the shared fixtures and the PowerPoint readings the tests compare with |
| `tools/model-gen/`, `testing/schemas/` | the OOXML schema model generator and the schemas it reads |
| `scripts/` | font fetching, generators and the crate boundary check |

## License

MIT (`LICENSE-MIT`); third-party material is listed in `NOTICE`.
