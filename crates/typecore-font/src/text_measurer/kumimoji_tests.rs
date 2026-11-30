use super::{KumimojiPiece, kumimoji_pieces, kumimoji_rows};

/// Digit runs are cut from the letters around them and paired from
/// their own first digit, as PowerPoint pairs `1`, `12`, `12|3`,
/// `12|34|5` and `12|34|56`.
#[test]
fn digit_runs_are_cut_out_and_paired_from_their_first_digit() {
    assert_eq!(
        kumimoji_pieces("AB12x345"),
        [
            KumimojiPiece::Turned("AB"),
            KumimojiPiece::Digits("12"),
            KumimojiPiece::Turned("x"),
            KumimojiPiece::Digits("345"),
        ]
    );
    assert_eq!(
        kumimoji_pieces("한1"),
        [KumimojiPiece::Turned("한"), KumimojiPiece::Digits("1")]
    );
    assert!(kumimoji_pieces("").is_empty());
    for (digits, rows) in [
        ("1", 1.0),
        ("12", 1.0),
        ("123", 2.0),
        ("12345", 3.0),
        ("123456", 3.0),
    ] {
        assert_eq!(kumimoji_rows(digits), rows, "{digits}");
    }
}
