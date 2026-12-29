use typecore_draw::NodeKey;

use super::*;

fn at(paragraph: usize, offset: usize) -> TextPos {
    TextPos::new(paragraph, offset)
}

fn span(start: TextPos, end: TextPos) -> TextSpan {
    TextSpan { start, end }
}

fn caret(pos: TextPos) -> Selected {
    Selected {
        caret: pos,
        anchor: pos,
    }
}

/// The edit writing `text` over `range`, asked for with `before` selected.
fn edit(range: TextSpan, text: &str, before: Selected) -> Waiting {
    Waiting {
        edit: Unsettled {
            key: NodeKey::new("shape").expect("a key"),
            cell: None,
            range,
            text: text.to_owned(),
            steps: None,
        },
        before: Some(before),
    }
}

/// `text` typed over what `before` selects.
fn typed(text: &str, before: Selected) -> Waiting {
    edit(before.span(), text, before)
}

/// `text` typed at `pos`, nothing selected.
fn typed_at(text: &str, pos: TextPos) -> Waiting {
    typed(text, caret(pos))
}

#[test]
fn what_was_typed_over_is_selected_again_with_the_caret_at_the_same_end() {
    for before in [
        Selected {
            caret: at(0, 6),
            anchor: at(0, 2),
        },
        Selected {
            caret: at(0, 2),
            anchor: at(0, 6),
        },
    ] {
        let refused = typed("a", before);
        let back = TakenBack::new(&refused);
        assert_eq!(back.selected(caret(at(0, 3))), before);
        // A caret moved since goes where it stands without the letter.
        assert_eq!(back.selected(caret(at(0, 1))), caret(at(0, 1)));
        assert_eq!(back.selected(caret(at(0, 9))), caret(at(0, 12)));
        // So does what was selected since, the place the letter left the caret at among it.
        assert_eq!(
            back.selected(Selected {
                caret: at(0, 9),
                anchor: at(0, 3),
            }),
            Selected {
                caret: at(0, 12),
                anchor: at(0, 6),
            }
        );
    }
}

#[test]
fn letters_typed_after_a_refused_one_are_typed_over_what_it_was_typed_over() {
    let before = Selected {
        caret: at(0, 2),
        anchor: at(0, 6),
    };
    let first = typed("a", before);
    let mut second = typed_at("b", at(0, 3));
    let mut third = typed_at("c", at(0, 4));
    let mut back = TakenBack::new(&first);
    back.put_back(&mut second);
    back.put_back(&mut third);
    assert_eq!(second, typed("b", before));
    assert_eq!(third, typed_at("c", at(0, 3)));
    assert_eq!(back.selected(caret(at(0, 5))), caret(at(0, 4)));
    // The caret put before the letters stands before them still.
    assert_eq!(back.selected(caret(at(0, 3))), caret(at(0, 2)));
    // The second refused in its turn, the third is typed over the same words.
    let mut back = TakenBack::new(&second);
    back.put_back(&mut third);
    assert_eq!(third, typed("c", before));
    assert_eq!(back.selected(caret(at(0, 4))), caret(at(0, 3)));
}

#[test]
fn the_caret_goes_back_to_the_side_a_refused_deletion_was_asked_from() {
    // Backspace after a run it takes whole, and a letter typed before the answer came.
    let backspace = edit(span(at(0, 0), at(0, 5)), "", caret(at(0, 5)));
    let mut back = TakenBack::new(&backspace);
    assert_eq!(back.selected(caret(at(0, 0))), caret(at(0, 5)));
    let mut letter = typed_at("x", at(0, 0));
    back.put_back(&mut letter);
    assert_eq!(letter, typed_at("x", at(0, 5)));
    assert_eq!(back.selected(caret(at(0, 1))), caret(at(0, 6)));

    // Delete takes what is after the caret, which stays before it and before what is typed.
    let delete = edit(span(at(0, 3), at(0, 4)), "", caret(at(0, 3)));
    let mut back = TakenBack::new(&delete);
    assert_eq!(back.selected(caret(at(0, 3))), caret(at(0, 3)));
    let (mut x, mut y) = (typed_at("x", at(0, 3)), typed_at("y", at(0, 4)));
    back.put_back(&mut x);
    back.put_back(&mut y);
    assert_eq!(x, typed_at("x", at(0, 3)));
    assert_eq!(y, typed_at("y", at(0, 4)));
    assert_eq!(back.selected(caret(at(0, 5))), caret(at(0, 5)));
}

#[test]
fn an_edit_made_elsewhere_goes_where_it_stands_without_the_refused_one() {
    let refused = typed(
        "a",
        Selected {
            caret: at(0, 6),
            anchor: at(0, 2),
        },
    );
    let mut back = TakenBack::new(&refused);
    // The caret moved before the letter: two more, the second where the first left it.
    let (mut x, mut y) = (typed_at("x", at(0, 2)), typed_at("y", at(0, 3)));
    back.put_back(&mut x);
    back.put_back(&mut y);
    assert_eq!(x, typed_at("x", at(0, 2)));
    assert_eq!(y, typed_at("y", at(0, 3)));
    // One character behind the words typed over, which stand again and two letters further on.
    let mut z = typed_at("z", at(0, 6));
    back.put_back(&mut z);
    assert_eq!(z, typed_at("z", at(0, 9)));
    // A Backspace of the letter refused takes the words it was typed over.
    let mut back = TakenBack::new(&refused);
    let mut backspace = edit(span(at(0, 2), at(0, 3)), "", caret(at(0, 3)));
    back.put_back(&mut backspace);
    assert_eq!(backspace.edit.range, span(at(0, 2), at(0, 6)));
}

#[test]
fn paragraphs_a_refused_edit_joined_or_parted_are_counted_again() {
    // Return over the end of one paragraph and the start of the next.
    let before = Selected {
        caret: at(1, 2),
        anchor: at(0, 3),
    };
    let refused = typed("\n", before);
    let mut back = TakenBack::new(&refused);
    assert_eq!(back.selected(caret(at(1, 0))), before);
    assert_eq!(back.selected(caret(at(1, 4))), caret(at(1, 6)));
    assert_eq!(back.selected(caret(at(2, 4))), caret(at(2, 4)));
    let (mut x, mut y) = (typed_at("x", at(1, 0)), typed_at("y", at(1, 1)));
    back.put_back(&mut x);
    back.put_back(&mut y);
    assert_eq!(x, typed("x", before));
    assert_eq!(y, typed_at("y", at(0, 4)));
    assert_eq!(back.selected(caret(at(1, 2))), caret(at(0, 5)));
    assert_eq!(back.selected(caret(at(2, 4))), caret(at(1, 4)));
}

/// An edit whose words were left, or that no words asked for, says nothing of what was selected.
#[test]
fn an_edit_that_knows_no_selection_puts_the_caret_after_what_it_replaced() {
    let mut refused = typed_at("ab", at(0, 2));
    refused.edit.range = span(at(0, 2), at(0, 6));
    refused.before = None;
    let mut back = TakenBack::new(&refused);
    assert_eq!(back.selected(caret(at(0, 4))), caret(at(0, 6)));
    let mut next = typed_at("c", at(0, 4));
    next.before = None;
    back.put_back(&mut next);
    assert_eq!(next.edit.range, span(at(0, 6), at(0, 6)));
}
