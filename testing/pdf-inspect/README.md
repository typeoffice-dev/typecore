# testing/pdf-inspect

Test support for `slideglance-pdf`: byte searches over a written file, its indirect objects and
inflated Flate streams, PDF syntax as tokens, the text objects of a page's content stream, and
glyph ids read back to text through a font's `ToUnicode` map.

It reads the files `slideglance-pdf` writes, with as much of the grammar as those streams and
dictionaries need; it is not a PDF parser. `read_glyphs` is the exception: it interprets any
page's content stream (PowerPoint's Quartz export included) into each glyph's origin, font, size
and text, and reports malformed input as a `GlyphError` instead of panicking.

```rust
use slideglance_pdf_inspect::{document_text, objects, page_stream, text_objects};

let pages = document_text(&pdf);           // one line of extracted text per page
let objects = objects(&pdf);               // indirect objects in file order
let texts = text_objects(&page_stream(&objects));
```

Moved from SlideGlance 1 (`crates/slideglance-pdf-inspect` at 9acafe0), unchanged but for its
manifest. Standalone, like `testing/ooxml-compare`: `slideglance-pdf` takes it as a
dev-dependency and it is excluded from the workspace.

```bash
cargo test --manifest-path testing/pdf-inspect/Cargo.toml
```
