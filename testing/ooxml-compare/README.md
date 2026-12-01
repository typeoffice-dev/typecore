# typecore-ooxml-compare

Compares OOXML parts and packages as normalized XML infosets, for the round trips in
`docs/design/coverage.md`.

```bash
cargo run --release -- <a.pptx> <b.pptx>   # prints each part difference, exit 1 when any
cargo test
```

Normalizations: names compare by namespace URI, never by prefix; attribute order and `xmlns`
declarations are ignored; whitespace-only text is dropped inside an element with element children;
attribute values compare in their value space (`true`/`1`, `50%`/`50000`, `1in`/`914400`, `05`/`5`);
an `r:` attribute compares by its relationship's type and target; `[Content_Types].xml` compares as a
set of entries; binary parts compare by bytes. Any other difference is reported with the element
path where it occurs.
