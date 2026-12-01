# typecore-cambria-trials

The harness of the trials that set equations in Cambria Math and compare them with what
PowerPoint 16.113 for Mac drew: where Cambria is looked for (`testing/fixtures/fonts`, then
`$SLIDEGLANCE_FONTS` or `target/fonts`, then where Office or the system installs it), the
`libtest-mimic` runner that lists every trial and ignores it with the reason where the face
is absent (`SLIDEGLANCE_REQUIRE_FONTS` turns the absence into a failure), and the OMML
builders the trials write their equations with.

Used as a dev-dependency by `typecore-math` (`tests/cambria_measured`) and
`slideglance-text` (`tests/cambria_lines`). It keeps its own workspace, like
`testing/ooxml-compare`.
