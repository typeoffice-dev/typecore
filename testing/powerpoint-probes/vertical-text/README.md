# Vertical text probe

Settles where PowerPoint for macOS stands the columns of a turned body (`vert`, `vert270`),
which vertical forms each face draws for a character standing upright (`eaVert`), which slot
(`<a:latin>` or `<a:ea>`) draws a mark under each run language, and which marks an upright body
stands and which it turns.

```bash
./run.sh ~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/<work-dir>
```

`make_decks.py` writes six decks over `kinsoku-strict.pptx`'s masters (read from commit
`f2cc0b84deaabf1144b6834ca70392c7f9a88b5e`) and `boxes.json`; `run.sh` has PowerPoint draw them
through `testing/reference render`, one deck per call, and `read.py` (PyMuPDF, numpy, fontTools)
writes `readings.json`. `make_decks.py` reads Arial Unicode MS (`/Library/Fonts`), Times New
Roman (PowerPoint's `DFonts`) and Noto Sans CJK JP (`~/Library/Fonts/NotoSansCJK.ttc`) for the
marks of the sweep.

| Deck | Boxes | What is read |
| --- | --- | --- |
| `turned` | `vert` boxes with no insets, anchored at the top, three columns each, at 14, 16, 18, 22, 24, 32 and 40 pt in Noto Sans CJK KR, Malgun Gothic, Yu Gothic, Microsoft YaHei, Microsoft JhengHei and Calibri, wrapped from one paragraph and in three paragraphs of one line; `vert270` boxes of the first three faces at 16, 18, 24 and 32 pt; the feature deck's `text/vertical` `vert` box as written there (6 pt insets), and the same with Noto alone | each column's baseline from the box's leading edge, from the PDF's character origins |
| `forms` | an `eaVert` box per face of `日「日」日、日。日，日ー日（日）日『日』日【日】日〈日〉日！日？日～日` at 14 pt, in Malgun Gothic, Yu Gothic, Noto Sans CJK KR and JP, Batang, Microsoft YaHei, Meiryo, MS Gothic, MS Mincho, SimSun, Microsoft JhengHei, Gulim, Yu Mincho, DengXian, Noto Serif CJK KR, Hiragino Sans, Apple SD Gothic Neo and PingFang SC; one slide per run language (Japanese, Korean, Simplified Chinese); then on slides of their own the same text and `日‘日’日“日”日《日》日〔日〕日…日：日；日` in a box each in Noto Sans CJK SC and TC, Noto Serif CJK SC and TC and Noto Sans SC and TC, and the second text in Noto Sans CJK KR and JP, one slide per run language; then one slide in a Japanese run of `日〈日〈日〉日〉日〜日～日` typed with U+3008 and U+2329, U+3009 and U+232A, U+301C and U+FF5E in Hiragino Sans, Hiragino Kaku Gothic ProN, Hiragino Mincho ProN and Noto Sans CJK JP, and of `日…日` in Noto Sans CJK KR and SC, Noto Sans KR and SC, Noto Serif SC, Source Han Sans VF, NanumSquare Neo variable, Malgun Gothic, Meiryo, Microsoft YaHei, MS Gothic, Yu Gothic UI, Apple SD Gothic Neo and Hiragino Sans, and once with Calibri in the Latin slot and Noto Sans SC in the East Asian one; then one slide per run language (English, Korean, Japanese, Simplified and Traditional Chinese) of `日ˇ日˫日―日⋯日⎱日￣日🈀日`, the marks outside the East Asian blocks the variable Noto faces' lookups substitute, in Noto Sans KR, JP, SC and TC, Noto Serif KR and SC, Source Han Sans VF, Noto Sans CJK KR, JP, SC and TC, Malgun Gothic, Microsoft YaHei and MS Gothic | each mark's ink between the ideographs around it, from the page drawn at 576 dpi: its width, height and centre in em, and the form of the face's own glyphs it matches; each mark's name in the PDF and whether it names the glyph the forms rule predicts; for the last slides each mark's advance down the column, from the origins of the ideographs around it, and the direction of its line |
| `slots` | one box per mark of 139 (ASCII and Latin-1 punctuation, the General Punctuation marks, letterlike symbols, arrows, mathematical operators, enclosed alphanumerics, box drawing, shapes, Greek, Cyrillic, spacing modifiers, CJK radicals, the vertical, compatibility and small forms, the fullwidth signs and East Asian controls), Arial Unicode MS in the Latin slot and Noto Sans CJK JP in the East Asian one, between ideographs and between Latin letters, lying and standing, and lying with Malgun Gothic in the East Asian slot; one slide per run language (`en-US`, `ko-KR`, `ja-JP`, `zh-CN`, `zh-TW`, and `en-US` with `altLang` `ko-KR`) and variant | each mark's slot, from the font the PDF names for it, and standing, whether its line runs across (upright) or down (turned) |
| `bullets` | a character bullet `§` with `buFont` Wingdings and Arial, `■` with Arial, and both with no `buFont`, beside a run naming Arial Unicode MS and Noto Sans CJK JP, under `en-US` and `ja-JP` | the font the PDF names for each bullet |
| `cells` | an `eaVert` box of `日“日’日` under `en-US` per Latin face (Arial, Calibri, Times New Roman, Verdana, Arial Unicode MS), Noto Sans CJK JP in the East Asian slot | each quotation mark's cell down the column, from the origins of the ideographs around it |
| `sweep` | every mark Arial Unicode MS and Noto Sans CJK JP both carry outside the ideographs, Hangul, the Private Use Area and the supplementary planes, twenty to an `eaVert` column between ideographs under each of the five languages and twenty-five to a line under `en-US` and `ja-JP`; and every mark Times New Roman and Noto Sans CJK JP both carry under `ja-JP` with Times New Roman in the Latin slot, lying and standing | the same, one letter per mark: `L` or `E` for the slot (`o` and the font for another face), `u` or `t` for upright or turned |

PowerPoint names a glyph in the PDF by one of the code points the face's `cmap` maps to it, the
same one for every occurrence in a face but not the same rule in every face: Noto and Yu Gothic
name `日` U+2F47 and Noto Sans CJK JP names `〈` U+2329 and `～` U+301C (the lowest), Hiragino
Sans and Hiragino Mincho ProN name `〈` U+3008 and `～` U+FF5E, whichever of the two the text
holds. A glyph the face maps nothing to is named by a code point of no relation to it (Noto Sans
CJK JP's vertical `：` U+FFAE). So a name tells which glyph was drawn where that glyph has a code
point of its own and otherwise only that it is not the nominal glyph. The ink tells the vertical `、` from the vertical `。` no better than a few hundredths of
an em, so for the Noto faces the names decide. `read.py` reads a face from the first font
folder holding it and, where that folder holds two versions, from the newer:
`~/Library/Fonts` holds Noto Sans CJK KR 1.004 as OTF files and 2.004 in `NotoSansCJK.ttc`, and
PowerPoint drew 2.004 (the PDF names `‘` U+02BB, which only 2.004 maps to its glyph).

## Results

PowerPoint 16.113.4 (build 16.113.26100421), macOS 26.1, for the `turned` deck and the first
slides of `forms`, which took 195 s in PowerPoint with the reference tool's build; PowerPoint
16.114 for `slots` (13 s), `sweep` (12 s) and the whole `forms` deck (14 s), whose earlier
slides read the same ink, form and name in every mark as on 16.113.4.

- **Turned columns**: all 96 `vert` and `vert270` boxes stand their three columns on the whole
  point nearest the first baseline plus the exact steps, as a horizontal body's lines stand: the
  first baseline 1.2 of the size split by the face's Windows ascent and descent, each step 1.2 of
  the size (Noto Sans CJK KR at 16 pt: 15, 35 and 54 pt). Wrapped lines and paragraphs of one
  line read the same. A rule pitching the columns by a phase of a tenth of the size (17 and 17 pt
  apart at 14 pt whatever the face) fits 62 of the 96. The feature deck's box stands at 21, 41 and
  60 pt from its edge, its 6 pt inset and the same three.
- **Vertical forms**: PowerPoint reads the `vert` lookups the `DFLT` script's default language
  system names (every `vert` lookup in a face with no `DFLT` script), whatever the run's language:
  the three languages drew alike in every face. A lookup whose coverage lists glyphs substitutes
  as the specification says; one whose coverage is glyph ranges substitutes only each range's last
  glyph, with the substitute of the range's first. So Malgun Gothic, Batang, Gulim, Microsoft
  YaHei, Microsoft JhengHei, DengXian, SimSun, Meiryo, MS Gothic, MS Mincho and Apple SD Gothic
  Neo (glyph lists) draw every mark their lookups cover in its vertical form; Yu Gothic, Yu Mincho
  and Hiragino Sans (ranges) draw every mark as it lies but `】`, which they draw as the vertical
  `〜` leading its range; Noto Sans and Serif CJK draw `。` as the vertical `、`, `）` as the
  vertical `（` and `】` as the vertical `〈`, `，` in its own form, and the rest as they lie, and
  the KR face draws `！` and `？` in their forms from a glyph-list lookup its default system names,
  which the JP face's leaves out. Against each face's own glyphs, the rule gives the width,
  height and centre of 263 of the 269 marks read (16 faces; PingFang SC drew in Malgun Gothic and
  Apple SD Gothic Neo wrapped into two columns); the other six (Yu Gothic `ー` and `？`, Hiragino
  Sans `『`, `』`, `！` and `？`) stand in the same form and centre with ink a few hundredths of
  an em apart. Hiragino Sans draws `〈`, `〉` and `～` as they lie, as the rule reads its
  lookups; the PDF names them U+3008, U+3009 and U+FF5E, code points of the same glyphs as the
  lowest ones, U+2329, U+232A and U+301C, and typed as those they draw the same glyphs (the
  angle brackets turned, below).
- **Chinese Noto faces**: the forms rule names every mark of the first text in Noto Sans CJK SC
  and TC, Noto Serif CJK SC and TC and Noto Sans SC and TC (the variable faces of
  `~/Library/Fonts`), 270 marks over the three run languages. The SC faces draw `。` as the
  vertical `、`, `，`, `！` in their forms, `？` as the vertical `：` leading its range (named
  U+FE13), `）` as the vertical `（` and `】` as the vertical `〈`; the TC faces draw `）` and `】`
  so and every other mark, `。` and `，` included, as it lies. Of the second text, every Chinese
  face draws `”` in its vertical form, Noto Sans CJK KR draws `：` and `；` in theirs and Noto
  Sans CJK JP `：`, and the other quotation marks and brackets lie, as the rule names them. `…`
  is turned sideways with the line, not stood upright: the OTF and OTC faces draw its own glyph
  turned (named U+2026), the variable faces the vertical `‥` (U+FE30) turned.
- **Turned `…`**: every face turns `…` with the line, and only a variable face draws it in the
  glyph its lookups substitute as the forms rule reads them. Noto Sans KR and SC, Noto Serif SC
  (TrueType outlines) and Source Han Sans VF (CFF2 outlines) draw the vertical `‥` (U+FE30)
  turned; Noto Sans CJK KR and SC, Malgun Gothic, Meiryo, Microsoft YaHei, MS Gothic, Yu Gothic UI
  and Apple SD Gothic Neo, static faces whose lookups substitute `…` as well, draw its own glyph
  turned, and so does Hiragino Sans, whose lookups leave it. With Calibri in the Latin slot the
  box draws Calibri's `…`: the Latin face draws it. NanumSquare Neo variable and Hiragino Kaku
  Gothic ProN were drawn in other faces (the PDF names Malgun Gothic and Calibri, and Cambria Math,
  Malgun Gothic and Noto Sans KR), so they read nothing. A typed `〈` (U+2329) is turned with the
  line where `〈` (U+3008) stands upright, in each of the three names faces drawn as named.
- **Names**: 1461 of the 1506 marks the PDF names in every face of the deck are named as the rule
  predicts; the others are 18 `…` of the extra boxes and 10 of the ellipsis boxes, turned in a
  glyph the rule does not name, the two faces read apart above (PingFang SC drawn in Malgun
  Gothic, Apple SD Gothic Neo wrapped) and Hiragino Kaku Gothic ProN drawn in other faces. The
  forms deck took 71 s with the reference tool's build (77 s before the names and ellipsis slide
  was added), and the marks of every earlier slide read the same ink and names in the two runs,
  mark for mark.

- **Slots**: a mark's slot does not depend on its neighbours (ideographs or Latin letters), on
  the body (lying or standing), or on the Latin face (Times New Roman gave each of its marks the
  slot Arial Unicode MS gave it). Under `en-US` the East Asian face draws, beyond the East Asian
  blocks, `§ ¨ ° ± ´ × ÷ ‼ ⁇ ⁈ ⁉ ™`, `⸺ ⸻`, `↔` to `↙`, the enclosed alphanumerics, every
  geometric shape, miscellaneous symbol and dingbat read, the CJK radicals and ideographic
  description characters, the vertical and CJK compatibility forms, `￠` to `￮` and `🈀`; the
  Latin face draws `←` to `↓`, the box drawing, the mathematical operators, `¶ · ※ ‰ ′ ℃ №`,
  Greek, Cyrillic, the small form variants and the rest of the Latin blocks. Under `ko-KR`,
  `ja-JP`, `zh-CN` and `zh-TW` the same, but `‘ ’ ‚ “ ” „`, which the East Asian face draws; with
  `lang="en-US" altLang="ko-KR"` the Latin face draws them. Nothing the East Asian blocks hold was
  drawn in the Latin face.
- **Bullets**: a `buFont` draws its bullet in both slots: `§` in Wingdings and in Arial, `■`
  in Arial. With no `buFont` both are drawn in the run's East Asian face, under `en-US` as under
  `ja-JP` (`bullets`, 16 s).
- **Upright cells from a Latin face**: `“` and `’` standing from a Latin face with no `vmtx`
  table step the face's typographic ascender less its descender: 0.937 em in Arial and Arial
  Unicode MS (typographic 0.938, `hhea` 1.117 and 1.340), 1.006 in Calibri (1.000), 0.903 and
  0.920 in Times New Roman (0.909) and 0.971 and 0.989 in Verdana (0.971), to the PDF's 0.24 pt
  (`cells`, 8 s; two earlier exports of the deck timed out while PowerPoint answered no
  AppleEvent). Noto Sans CJK JP steps them 1.000 em, its `vmtx` advance.
- **Upright or turned**: the five languages stood every mark alike. An upright body stands what
  the East Asian face draws but `¨ ° ± ´ × ÷ ™`, `↔` to `↙`, `☜` to `☟`, `➡`, `⸺ ⸻`, the halfwidth
  katakana and Hangul and `￨` to `￮`, which it turns; it stands `‘ ’ “ ”` from either face and
  turns `‚ „`.
- **Turned marks**: the variable faces (Noto Sans KR, JP, SC and TC, Noto Serif KR and SC,
  Source Han Sans VF) turn `―`, `⋯`, `⎱`, `ˇ` and `˫` in the glyphs their lookups give them as
  the forms rule reads them (the PDF names `―` U+FE31 and `⋯` U+FE30; `ˇ` and `˫`, drawn as
  combining marks, have no character in it), each at that glyph's own advance: the ideograph
  after `ˇ` or `˫` follows one em after the one before, its ink over the mark. The static Noto
  Sans CJK faces turn all five in their own glyphs (`ˇ` 0.594 em). `￣` and `🈀` stand upright in
  their vertical forms in every face, as East Asian characters.

`readings.json` holds every reading. `crate::shaping::vertical` in `slideglance-font` reads a
face by the forms rule, `data/extract-metrics.py` records each Office face's forms for the faces
drawing in their stead, `split_run_by_script` and `stands_upright` in `slideglance-font` give a
mark its slot and its orientation, and `slideglance-text`'s `line_boxes` stands turned columns as
horizontal lines; the tests `each_face_stands_the_marks_powerpoint_drew_in_vertical_forms`,
`the_noto_faces_stand_the_quotes_and_colons_as_powerpoint_drew_them`,
`a_turned_ellipsis_takes_its_vertical_form_in_a_variable_face` and
`a_turned_substitute_steps_by_its_own_advance` (`upright_glyphs`), the slot and orientation
tests of `east_asian_slot` (every reading of `slots` and `sweep`),
`a_body_stands_upright_the_characters_powerpoint_stood` and
`a_bullet_font_draws_its_character_in_either_slot` and
`a_latin_face_without_vertical_metrics_stands_a_mark_in_its_typographic_cell` (`slideglance-text`),
`powerpoint_reads_a_range_coverage_by_its_last_glyphs` and
`turned_columns_stand_where_powerpoint_drew_them_for_every_script` pin the readings.
