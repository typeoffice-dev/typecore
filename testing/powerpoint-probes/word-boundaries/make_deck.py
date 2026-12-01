"""Write the word-boundary probe deck: one text box per case, named by its case, its run
stating the case's language.

    python3 -I make_deck.py <out.pptx> <cases.json>

PowerPoint's own word boundaries are read back through AppleScript (`words of` a text range)
by read_words.applescript, so the deck holds nothing but the texts and their languages.
"""
import json
import sys

from pptx import Presentation
from pptx.util import Emu, Pt

# (case, language, text). The same texts under en-US tell whether the run's language moves
# a boundary.
CASES = [
    ("ko_spaced", "ko-KR", "한국어 문장을 단어로 나눕니다."),
    ("ko_unspaced", "ko-KR", "대한민국국회의사당에서회의합니다"),
    ("ko_latin", "ko-KR", "SlideGlance로 PPTX를 만든다"),
    ("ko_digits", "ko-KR", "2024년 3월 15일, 슬라이드 12장"),
    ("ko_punct", "ko-KR", "「제목」·부제(설명) 끝."),
    ("ko_as_en", "en-US", "한국어 문장을 단어로 나눕니다."),
    ("ja_mixed", "ja-JP", "日本語の文章を単語に分けます。"),
    ("ja_kana", "ja-JP", "カタカナとひらがなと漢字の境目"),
    ("ja_latin", "ja-JP", "PowerPointで2024年のスライドを作る"),
    ("ja_punct", "ja-JP", "「引用」と、句読点。・中黒"),
    ("ja_as_en", "en-US", "日本語の文章を単語に分けます。"),
    ("zh_hans", "zh-CN", "我们使用简体中文编辑幻灯片。"),
    ("zh_hans_latin", "zh-CN", "用PowerPoint编辑2024年的幻灯片"),
    ("zh_hant", "zh-TW", "我們使用繁體中文編輯投影片。"),
    ("zh_hant_latin", "zh-TW", "用PowerPoint編輯2024年的投影片"),
    ("zh_as_en", "en-US", "我们使用简体中文编辑幻灯片。"),
    ("mixed_all", "ko-KR", "한글 日本語 中文 English 123"),
    ("en_plain", "en-US", "Hello, world. It's 3.14 apples and e-mail."),
    ("ja_spaces", "ja-JP", "日本 語 abc def"),
    ("ja_hangul", "ja-JP", "한국어 문장"),
    ("zh_spaces", "zh-CN", "中文 abc 中文"),
    ("ko_han_kana", "ko-KR", "한글日本語カナ漢字"),
    ("en_han_kana", "en-US", "漢字ひらがなカタカナ漢字"),
    ("en_hangul_han", "en-US", "한글漢字abc"),
    ("en_fullwidth", "en-US", "ＡＢＣ１２３ａｂｃ　ｄｅｆ"),
    ("en_alnum", "en-US", "abc123 v2.0 x_y a/b a.b.c 1,000"),
    ("en_punct_runs", "en-US", "Wow!? Yes... (ok) [no] \"q\" end"),
    ("en_apostrophe", "en-US", "don't rock'n'roll O\u2019Neil"),
    ("en_dashes", "en-US", "well-known a\u2013b c\u2014d"),
    ("en_spaces", "en-US", "a  b   c"),
    ("ko_symbols", "ko-KR", "가①나■다§라"),
    ("ko_no_spaces_punct", "ko-KR", "가.나,다!라?마"),
    ("ko_units", "ko-KR", "1,000원 3.5% 10km"),
    ("en_url", "en-US", "www.example.com/path?q=1"),
    ("zh_hant_punct", "zh-TW", "「投影片」，編輯。"),
    ("ko_kana_lang_ko", "ko-KR", "カタカナひらがな"),
]


def main(out, cases_json):
    prs = Presentation()
    prs.slide_width = Emu(12192000)
    prs.slide_height = Emu(6858000)
    per_slide = 6
    for start in range(0, len(CASES), per_slide):
        slide = prs.slides.add_slide(prs.slide_layouts[6])
        for i, (case, lang, text) in enumerate(CASES[start:start + per_slide]):
            box = slide.shapes.add_textbox(Emu(300000), Emu(300000 + i * 1000000), Emu(11500000), Emu(800000))
            box.name = case
            frame = box.text_frame
            frame.word_wrap = False
            run = frame.paragraphs[0].add_run()
            run.text = text
            run.font.size = Pt(24)
            run.font._rPr.set("lang", lang)
    prs.save(out)
    with open(cases_json, "w", encoding="utf-8") as f:
        json.dump([{"case": c, "lang": l, "text": t} for c, l, t in CASES], f, ensure_ascii=False, indent=1)


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2])
