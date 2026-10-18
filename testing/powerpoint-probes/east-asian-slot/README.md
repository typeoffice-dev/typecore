# East Asian slot probe

Settles what the `vertical-text` probe's slot readings left open: the slot of the East Asian code
points Arial Unicode MS does not carry, which language a run stating none gives its quotation
marks, and where PowerPoint for macOS breaks a line around the symbols it draws in the East Asian
slot and around the vertical, compatibility and small forms.

```bash
./run.sh ~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/<work-dir>
```

`make_decks.py` writes ten decks over `kinsoku-strict.pptx`'s masters (read from commit
`f2cc0b84deaabf1144b6834ca70392c7f9a88b5e`) and `boxes.json`; `run.sh` has PowerPoint draw them
through `testing/reference render`, one deck per call, and `read.py` (PyMuPDF) writes
`readings.json`. `make_decks.py` reads Noto Sans CJK KR and JP (`~/Library/Fonts/NotoSansCJK.ttc`)
and Arial Unicode MS (`/Library/Fonts`) for the marks and the column widths.

| Deck | Boxes | What is read |
| --- | --- | --- |
| `residue` | every code point of U+24EB-24FF, U+2E80-2FFF and U+FE45-FE48 Noto Sans CJK KR and JP both carry (366), twenty-five to a line between ideographs after the controls `① ■ ← ¶`, Noto Sans CJK KR in the Latin slot and Noto Sans CJK JP in the East Asian one, under `en-US`, `ko-KR` and `ja-JP`, and under `en-US` with Yu Gothic in the Latin slot | each mark's slot, from the font the PDF names for it |
| `langs` | `日‘日`, `日’日`, `日‚日`, `日“日`, `日”日`, `日„日` and the controls `①` and `←`, Arial Unicode MS in the Latin slot and Noto Sans CJK JP in the East Asian one, the run stating `ko-KR`, `en-US` or no language, beside a list style stating `ko-KR`, `ja-JP` or `zh-CN`, a paragraph `defRPr` stating `ko-KR`, or `altLang` `ko-KR` alone, over masters and a presentation stating `en-US` | each mark's slot |
| `nolang` | the same boxes over masters, layouts and a presentation stating no language anywhere: the run stating none, `altLang` alone (`ko-KR`, `en-US`), a list style stating `ko-KR` or `en-US`, the run stating `en-US` or `ko-KR` | each mark's slot |
| `breaks` | `xx aaaa`, `xx 1234` and `日日日日`, then a mark, then `bbbb`, `5678` and `日日日日`, for the symbols the East Asian slot draws (`§ ° ± × ÷ ™ ‼ ⁉ ↔ ① ⑴ ⒈ ⓫ ■ □ ▲ ○ ● ◎ ★ ☆ ♪ ✓ ➡ ⸺ ⺀ ⽇ ⿰ ︐ ︰ ﹁ ﹅ ￠ ￡ ￥ ￨ 🈀`), Latin-slot marks beside them (`¶ · ← → ※ ℃ − α`), `‘ ’ “ ”` and `、「」`, Arial Unicode MS and Noto Sans CJK JP at 20 pt, in a column 1 pt wider than the text through the mark and in one 1 pt wider than the text before it, `eaLnBrk="1"`, `latinLnBrk="0"`, `hangingPunct="1"`, under `en-US`, `ja-JP`, `zh-CN` and `ko-KR` | each box's lines, a mark hanging past the column included |
| `kinsoku` | the same boxes, between Latin letters and between ideographs, for every vertical form U+FE10-FE19, compatibility form U+FE30-FE4F and small form U+FE50-FE6B Noto Sans CJK JP carries and `° ℃ ℉ ￠ ￡ ￥ ¢ £ ¥ % ％ ‰ ′ ″ $ ＄`, under `en-US`, `ja-JP`, `zh-CN` and `zh-TW` | each box's lines |
| `hangul` | the boxes of `breaks` for the marks of `kinsoku` plus `‘’“”、。「」『』（）［］！？：；，．…·ー々`, with Arial Unicode MS in both slots (the machine had no Noto Sans CJK installed) and boxes 236 pt apart: `가나다 라마바` + mark + `사아 자차` (touching both words), `가나다 라마바 ` + mark + ` 사아 자차` (alone between spaces), `가나다라마바사아` + mark + `자차카타파하` (one word wider than the column) and `가나다 1234` + mark + `5678 라마`, under `ko-KR`, `ja-JP`, `zh-CN` and `zh-TW` | each box's lines |
| `spaced` | the same marks alone between two spaces after `日日日 日日日`, after `日日日 60` and after `xx aaaa`, the same face and spacing, under the four languages | each box's lines |
| `korean` | every other character of the kinsoku tables, with `₩ ￦ £`, alone between two spaces after `가나다 라마바`, under `ko-KR` | each box's lines |
| `glued` | `% ％ ℃ ° ‰ $ ＄ ￡ ￥ ￦ ₩` after a space with the next word touching them, after `日日日 日日日`, `日日日 60` and `xx aaaa`, under the four languages | each box's lines |
| `paragraph` | `日‘日“日 Ab` in a paragraph whose `defRPr` states 32 pt and bold, Times New Roman, `ko-KR` over a list style stating `en-US` and the reverse, 32 pt over a list style's 10 pt, and 32 pt under a run stating 10 pt | each character's font and height |

## Results

PowerPoint 16.114 (build 16.114.26101123), macOS 26.1, system and Office language Korean
(`AppleLanguages` `ko-KR`, PowerPoint `OSLocale` `ko_KR`), with the reference tool's build:
`residue` 8 s, `langs` 4 s, `nolang` 4 s, `breaks` 21 s, `kinsoku` 31 s, `paragraph` 20 s.

- **Residue**: all 366 marks drew in the East Asian face in each of the four tables, `①` and `■`
  too, and `←` and `¶` in the Latin face, Noto Sans CJK KR or Yu Gothic. U+2E9A, U+2EF4-2EFF and
  U+2FD6-2FEF (unassigned) and U+2FFC-2FFF (Unicode 15.1) are carried by neither Noto face and
  were not read.
- **Language**: the quotation marks follow the language the run's chain states, whichever stage
  states it: the run's own `lang`, its paragraph's `defRPr`, its body's list style or the master.
  A run stating `en-US` over a list style stating `ko-KR` drew them in the Latin face. With no
  stage stating a language they drew in the Latin face although the machine's languages are
  Korean, and `altLang` alone (`ko-KR` or `en-US`) moved nothing.
- **Paragraph `defRPr`**: a run stating no size, typeface or language takes its paragraph's
  `defRPr`, over the body's list style; a run's own size wins over it. The 32 pt runs stood 46.3
  pt (ideographs) and 42.9 pt (Latin) tall in the PDF against 26.1 and 24.1 at the 18 pt default
  and 14.5 and 13.4 at 10 pt.
- **Break opportunities**: under `en-US`, `ja-JP`, `zh-CN` and `zh-TW` a line ended after and
  opened on the enclosed alphanumerics (`① ⑴ ⒈ ⓫`) and every compatibility form U+FE30-FE4F
  between Latin letters and digits, where the kinsoku rules let it, as around an ideograph. Every
  other mark read joined the word beside it: `§ ° ± × ÷ ™ ‼ ⁉ ↔ ■ □ ▲ ○ ● ◎ ★ ☆ ♪ ✓ ➡ ⸺ ⺀ ⽇ ⿰
  ￠ ￡ ￥ ￨ 🈀`, the vertical forms U+FE10-FE19, the small forms U+FE50-FE6B, the Latin signs and
  the quotation marks. A `ko-KR` run kept every word whole.
- **Kinsoku between ideographs**: `ja-JP` and `zh-CN` runs opened a line on the closing vertical
  and small forms the Chinese no-start sets list (`︰︱︳︴︶︸︺︼︾﹀﹂﹄﹏﹐﹑﹒﹔﹕﹖﹗﹚﹜﹞`) and
  ended one on the opening forms (`︵︷︹︻︽︿﹁﹃﹙﹛﹝`); a `zh-TW` run held both. `ja-JP` took the
  ideograph before `° ℃ ％ ‰ % ′ ″ ￠` down with it and the one after `$ ＄ ￡ ￥` with them;
  `zh-CN` opened lines on `′ ″ ￠ ¢`, `zh-TW` on `″ ￠ ¢` and held `′`; every language opened on
  `¢ ℉` and ended on `£ ¥`.

- **Hangul and spaced marks**: in a `ja-JP` or `zh` run a Hangul word breaks between its
  syllables as ideographs do, and the marks of the `kinsoku` deck opened and held lines as they
  did between ideographs. A `ko-KR` run kept every word whole, so its kinsoku read only at a
  space or inside a word wider than the column; inside such a word no mark was held (a
  closing mark opened the next line, an opening one ended the line), as the 16.113 readings
  found. At a space, with the mark alone between two spaces after Hangul, ideographs, digits or
  Latin letters alike:
  - the mark opened the next line, with no word taken down, for the vertical, compatibility
    and small forms, `¢ ‰ ′ ″ ℉`, `… ‥ ⋯ ‧ •`, `– — ― ‖ ｜ ～ ╴`, `ー ｰ` and the small kana,
    `ゝ ゞ ヽ ヾ 々 〻 〳 〴 〵 〃`, `゛ ゜ ﾞ ﾟ`, `¨ ˇ ˉ`, `・ ･ ｡ ､ ∶`, `＞ › 〙 〛 ｣ 〞 ＂ ＇ ｀` and
    `·`;
  - the closing marks `) ] } 〉 》 】 〕 ｝ 〗 . , ! ? ; :` and `’ ” 、 。 」 』 ） ］ ！ ？ ： ； ， ．` hung past
    the column;
  - `> ° ℃ ￠ % ％` took the word before them down with them, whatever stood before the space
    (a number or not);
  - the opening marks `( [ { 〈 《 【 〔 ｛ ‘ “ 「 『 （ ［ \ € ￦` and the signs `$ ＄ ￡ ￥` took the word after
    them down, a number after them or not; the line ended on the opening vertical and small
    forms, `〖 〘 〚 ｢ 〝 ‵ # ＃ ₩ £ ¥ ₽ ₹ ¢`.

  In `ja-JP` runs the signs `% ％ ‰ ° ℃` took the word before them down and `$ ＄ ￡ ￥` the word
  after them, with a space beside the sign or not, after ideographs, digits, Latin letters and
  Hangul alike, and the ellipsis `…` opened a line. In `zh-CN` runs a line did not end on the
  fullwidth full stop `．`, in `zh-TW` runs it ended on `［` and `］` hung past the column when it
  stood alone between two spaces (it opened the next line when it touched the word before),
  and in both a line opened on `％` after a number (`℃` already did) and ended on `＄` before one.

  CJK equality for the same characters, from this reading and the `kinsoku` deck: the closing
  vertical and small forms open a line in `ko-KR`, `ja-JP` and `zh-CN` and are held in `zh-TW`;
  `¢` opens a line in all four; `° ℃ % ％` are held by `ko-KR` and `ja-JP` and opened on by
  `zh-CN` and `zh-TW`; `‰` is held by `ja-JP` only; `′ ″ ￠` are held by `ja-JP`, opened on by
  `zh-CN`, and `ko-KR` opens on `′ ″` and holds `￠`.

`readings.json` holds every reading. `EAST_ASIAN_SYMBOLS` and `split_run_by_script` in
`slideglance-font` give a mark its slot, `crate::resolve` in `slideglance-model` reads a paragraph's
`defRPr` into a run's chain, `breaks_like_ideograph` in `slideglance-text`'s `text_wrap` and
`EastAsianBreaking` in `slideglance-font`'s `kinsoku` break the lines; the tests
`the_unread_east_asian_blocks_take_the_slot_powerpoint_gave_their_marks` and
`a_quote_takes_the_slot_of_the_language_its_chain_gives_the_run` (`east_asian_slot`),
`a_paragraphs_default_run_properties_stand_between_the_run_and_the_list_style`
(`slideglance-model`) and `lines_break_around_east_asian_symbols_where_powerpoint_broke_them`
(`slideglance-text`) pin the readings.
