//! `<a:bodyPr @anchorCtr>`: a block narrower than its column centred in it
//! by narrowing the column to the block (SlideGlance 1's `centre_block`
//! tests).

use slideglance_font::ADVANCE_GRID_PX;

use crate::drawn::layout::centre_block;

#[test]
fn a_block_narrower_than_its_column_is_centred_in_it() {
    let (mut left, mut right) = (10.0, 20.0);
    let width = centre_block(&mut left, &mut right, 100.0, 40.0);
    assert!((left - 40.0).abs() < f64::EPSILON, "left={left}");
    assert!((right - 50.0).abs() < f64::EPSILON, "right={right}");
    assert!((width - 40.0).abs() < f64::EPSILON, "width={width}");
}

#[test]
fn a_block_that_fills_its_column_moves_nothing() {
    let (mut left, mut right) = (10.0, 20.0);
    let width = centre_block(&mut left, &mut right, 100.0, 100.0);
    assert!((left - 10.0).abs() < f64::EPSILON);
    assert!((right - 20.0).abs() < f64::EPSILON);
    assert!((width - 100.0).abs() < f64::EPSILON);
}

/// The narrowed column is the block's width to the bit, so its widest line
/// fits it again: with a column of 775.5858880277833 px and a block of
/// 205.27724657909667 px, taking the slack off twice leaves a column
/// narrower than the block, and a title with no inset room broke as `Nam` /
/// `e` in it.
#[test]
fn the_narrowed_column_is_the_blocks_width_exactly() {
    let (mut left, mut right) = (0.0, 0.0);
    let block = 205.277_246_579_096_67;
    let width = centre_block(&mut left, &mut right, 775.585_888_027_783_3, block);
    assert!(width >= block, "{width} < {block}");
}

/// A kerned block's width lies off the advance grid; the narrowed column is
/// the grid step above it, so the line room the wrap takes from it still
/// holds the block's widest line.
#[test]
fn the_narrowed_column_rounds_up_to_the_advance_grid() {
    let (mut left, mut right) = (0.0, 0.0);
    let block = 1000.25 * ADVANCE_GRID_PX;
    let width = centre_block(&mut left, &mut right, 2000.0 * ADVANCE_GRID_PX, block);
    assert!((width - 1001.0 * ADVANCE_GRID_PX).abs() < 1e-9, "{width}");
    let column = centre_block(&mut left, &mut right, 100.05, 100.05);
    assert!(
        (column - 100.05).abs() < 1e-9,
        "a full column stays: {column}"
    );
}

#[test]
fn a_block_wider_than_its_column_is_not_pulled_in() {
    let (mut left, mut right) = (10.0, 20.0);
    let width = centre_block(&mut left, &mut right, 100.0, 180.0);
    assert!((left - 10.0).abs() < f64::EPSILON);
    assert!((right - 20.0).abs() < f64::EPSILON);
    assert!((width - 100.0).abs() < f64::EPSILON);
}
