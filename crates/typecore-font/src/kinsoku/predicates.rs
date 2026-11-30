//! The character predicates the kinsoku rules are written from.

/// Characters that may never begin a line, at either level.
pub(super) fn is_no_start(ch: char) -> bool {
    matches!(
        ch,
        // Closing brackets and parentheses, halfwidth and fullwidth, and
        // the vertical and small forms the Chinese sets list.
        ')' | ']' | '}' | '〉' | '》' | '」' | '』' | '】' | '〕' | '）' | '］' | '｝'
        | '〗' | '〙' | '〛' | '｠' | '⟩' | '｣'
        | '︶' | '︸' | '︺' | '︼' | '︾' | '﹀' | '﹂' | '﹄' | '﹚' | '﹜' | '﹞'
        // Closing quotes, and the closing angle of a quoted term. The
        // ASCII straight quotes stay out: `'tis` and `"quoted` open a
        // Latin token, and Latin word boundaries are left alone; their
        // fullwidth forms are CJK punctuation and stay in.
        | '”' | '’' | '>' | '＞' | '›' | '〞' | '＂' | '＇' | '｀'
        // Sentence punctuation, halfwidth and fullwidth, and the small
        // forms.
        | '.' | ',' | '!' | '?' | ';' | ':' | '、' | '。' | '，' | '．' | '！' | '？'
        | '；' | '：' | '｡' | '､' | '∶' | '︰'
        | '﹐' | '﹑' | '﹒' | '﹔' | '﹕' | '﹖' | '﹗'
        // Middle dots, ellipses, dashes and the bullet.
        | '·' | '・' | '･' | '…' | '‥' | '⋯' | '‧' | '•'
        | '–' | '—' | '―' | '‖' | '︱' | '︳' | '︴' | '﹏' | '╴' | '｜' | '～'
        // Primes and the spacing accents and sound marks that attach to
        // the character before them.
        | '′' | '″' | '¨' | 'ˇ' | 'ˉ' | '゛' | '゜' | 'ﾞ' | 'ﾟ'
        // Repeat marks and the ditto mark.
        | 'ゝ' | 'ゞ' | 'ヽ' | 'ヾ' | '々' | '〻' | '〳' | '〴' | '〵' | '〃'
        // The cent sign, halfwidth and fullwidth, which every set lists
        // without a digit condition.
        | '¢' | '￠'
    )
}

/// Characters that may never begin a line at [`KinsokuLevel::Strict`]
/// and may at [`KinsokuLevel::Standard`].
///
/// The small kana and the prolonged sound mark belong to the syllable in
/// front of them, so the strict set holds them back with it. They are the
/// whole of the difference between the two documented sets.
pub(super) fn is_no_start_strict_only(ch: char) -> bool {
    matches!(
        ch,
        // Small hiragana.
        'ぁ' | 'ぃ' | 'ぅ' | 'ぇ' | 'ぉ' | 'っ' | 'ゃ' | 'ゅ' | 'ょ' | 'ゎ' | 'ゕ' | 'ゖ'
        // Small katakana, fullwidth and halfwidth.
        | 'ァ' | 'ィ' | 'ゥ' | 'ェ' | 'ォ' | 'ッ' | 'ャ' | 'ュ' | 'ョ' | 'ヮ' | 'ヵ' | 'ヶ'
        | 'ｧ' | 'ｨ' | 'ｩ' | 'ｪ' | 'ｫ' | 'ｬ' | 'ｭ' | 'ｮ' | 'ｯ'
        // The prolonged sound mark, fullwidth and halfwidth.
        | 'ー' | 'ｰ'
    )
}

/// Characters that may never begin a line when they follow a digit.
///
/// A unit sign belongs to the number it measures, so `50` / `%` is
/// wrong while a bare `%` opening a line (a column header, say) is not
/// worth moving a word for.
pub(super) fn is_no_start_after_digit(ch: char) -> bool {
    matches!(ch, '%' | '％' | '‰' | '℃' | '℉' | '°')
}

/// Characters that may never end a line, unconditionally.
pub(super) fn is_no_end(ch: char) -> bool {
    matches!(
        ch,
        // Opening brackets and parentheses, halfwidth and fullwidth, and
        // the vertical and small forms the Chinese sets list.
        '(' | '[' | '{' | '〈' | '《' | '「' | '『' | '【' | '〔' | '（' | '［' | '｛'
        | '〖' | '〘' | '〚' | '｟' | '⟨' | '｢'
        | '︵' | '︷' | '︹' | '︻' | '︽' | '︿' | '﹁' | '﹃' | '﹙' | '﹛' | '﹝'
        // Opening quotes.
        | '“' | '‘' | '〝' | '‵'
        // The middle dot, which the Simplified Chinese set lists at both
        // ends: it joins the names either side of it.
        | '·'
    )
}

/// Characters that may never end a line when a digit follows.
pub(super) fn is_no_end_before_digit(ch: char) -> bool {
    matches!(
        ch,
        // The backslash is the yen sign of JIS X 0201, which is how the
        // Japanese and Korean sets come to list it. The won signs are not
        // here: the Korean set names the fullwidth `￦` alone, which
        // `forbids_break_for` holds for a Korean run only. Measured in
        // PowerPoint 16.113 for Mac: `ja-JP`, `zh-CN` and `zh-TW` runs
        // ended a line on the `￦` of `￦１２００`, and a `ko-KR` run
        // ended one on the halfwidth `₩` of `₩ 300`.
        '#' | '＃' | '$' | '＄' | '¥' | '￥' | '\\' | '£' | '￡' | '€' | '¢' | '₽' | '₹'
    )
}

/// Whether `ch` counts as a digit for the conditional classes above.
pub(super) fn is_digit(ch: char) -> bool {
    ch.is_ascii_digit() || ('０'..='９').contains(&ch)
}
