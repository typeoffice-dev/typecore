# Word boundaries probe

Reads PowerPoint's own word boundaries without touching the screen: the words of a shape's
text range (`words of text range of text frame`) through AppleScript, on one deck of Korean,
Japanese, Simplified and Traditional Chinese, mixed and Latin texts, each in a run stating its
language. `typeslides-text`'s editing operations (`word_at`, word movement) follow these
readings, and `editing::tests::words` checks every case against `readings.json`.

```bash
testing/powerpoint-probes/word-boundaries/run.sh \
  ~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/typeslides-powerpoint/<name>
```

`run.sh` writes the deck (`make_deck.py`, one text box per case named by it), reads it under the
PowerPoint lock (`read_words.applescript`, which finds the deck by its name among the open
presentations and closes it by that name), and writes `readings.json` (`read.py`): each case's
text, language, PowerPoint's character count and its words as PowerPoint gives them.

What PowerPoint 16.114 reads:

- A run in Japanese or Chinese (`ja-JP`, `zh-CN`, `zh-TW`) makes every character a word, Latin
  letters, digits and Hangul too: `日|本 |語 |a|b|c`.
- In any other language there is no dictionary. East Asian letters (Hangul, Han and kana alike)
  run together (`한글日本語カナ漢字`), Latin letters with digits (`abc123`, `10km`), and a run of
  punctuation is one word (`!?`, `...`, `」·`); a change between those classes ends a word
  (`TypeSlides|로`, `2024|년`). Fullwidth letters and fullwidth digits are classes of their own.
- `'`, `’` and `-` between two letters join them (`don't`, `O’Neil`, `e-mail`), `.` and `,` between
  two digits (`3.14`, `1,000`); `a.b.c`, `x_y`, `a/b` and dashes divide.
- The white space after a word, an ideographic space included, is part of it.

What Backspace removes after a committed Hangul syllable, and where the caret and an input
method's composition underline stand at a line break, can only be read by typing into a
PowerPoint window in front, which this probe does not do.
