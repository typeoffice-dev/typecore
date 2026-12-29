//! The order an element that was read, then edited, is written in.

use super::*;

/// The order [`reconcile`] gives, each child the record lacks looked for a place on its own.
fn one_by_one(order: &[u16], counts: &[usize]) -> (Vec<usize>, Vec<usize>) {
    let mut left = counts.to_vec();
    let mut entries: Vec<(usize, Option<usize>)> = Vec::new();
    for (at, field) in order.iter().map(|&f| usize::from(f)).enumerate() {
        if left.get(field).is_some_and(|left| *left > 0) {
            left[field] -= 1;
            entries.push((field, Some(at)));
        }
    }
    for (field, lacks) in left.into_iter().enumerate() {
        for _ in 0..lacks {
            let at = entries.iter().position(|(other, _)| *other > field);
            entries.insert(at.unwrap_or(entries.len()), (field, None));
        }
    }
    let boundary = |before: usize| {
        let after = |(_, at): &(usize, Option<usize>)| at.is_some_and(|at| at >= before);
        entries.iter().position(after).unwrap_or(entries.len())
    };
    let moved = (0..=order.len()).map(boundary).collect();
    (entries.iter().map(|(field, _)| *field).collect(), moved)
}

/// The children of an element that was edited stand where each of them is put on its own, for orders
/// and counts that look random and are the same in every run.
#[test]
fn an_edited_element_keeps_its_order_and_takes_what_the_order_lacks() {
    let mut state = 11_u64;
    let mut below = |sides: u64| {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        (state >> 33) % sides
    };
    for _ in 0..4_000 {
        let entries = 1 + below(12);
        let order: Vec<u16> = (0..entries).map(|_| below(7) as u16).collect();
        let counts: Vec<usize> = (0..1 + below(6)).map(|_| below(5) as usize).collect();
        let expected = one_by_one(&order, &counts);
        assert_eq!(reconcile(&order, &counts), expected, "{order:?} {counts:?}");
    }
}

/// Neither a child the record lacks nor an entry it has too many of is looked for among the others.
#[test]
fn a_long_element_is_put_in_order_in_one_pass() {
    let many = 400_000;
    let added = reconcile(&[2, 0], &[many, many, 1]);
    assert_eq!(added.0.len(), 2 * many + 1);
    assert_eq!(added.1, [2 * many - 1, 2 * many, 2 * many + 1]);
    let dropped = reconcile(&vec![1; many], &[0, 1]);
    assert_eq!(dropped.0, [1]);
    assert!(dropped.1[1..].iter().all(|at| *at == 1) && dropped.1[0] == 0);
}
