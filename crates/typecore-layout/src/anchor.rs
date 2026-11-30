//! Nodes placed against another element: an out-of-flow node whose inset is measured
//! from an anchor rather than from its containing block.
//!
//! taffy places an out-of-flow node against its containing block. An anchored node keeps
//! that offset and takes the anchor's final origin in place of the containing block's,
//! and its descendants move with it. An anchor is followed to its own final origin first, so a
//! node may be anchored to a node that is itself anchored.

use std::collections::BTreeMap;

use crate::{Entry, LayoutError};

#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    Pending,
    Visiting,
    Done,
}

/// Replaces each origin in `origin` (computed without anchors) by its final origin.
pub(crate) fn resolve<K: Ord + Clone, C, E>(
    entries: &[Entry<'_, K, C>],
    by_key: &BTreeMap<&K, usize>,
    origin: &mut [(f64, f64)],
) -> Result<(), LayoutError<K, E>> {
    for e in entries {
        if let Some(anchor) = e.anchor {
            if !e.out_of_flow {
                return Err(LayoutError::AnchorInFlow(e.key.clone()));
            }
            if !by_key.contains_key(anchor) {
                return Err(LayoutError::UnknownAnchor {
                    node: e.key.clone(),
                    anchor: anchor.clone(),
                });
            }
        }
    }
    let raw = origin.to_vec();
    let mut state = vec![State::Pending; entries.len()];
    let mut path = Vec::new();
    for i in 0..entries.len() {
        settle(i, entries, by_key, &raw, origin, &mut state, &mut path)?;
    }
    Ok(())
}

/// Settles node `i`'s final origin, settling what it is placed against first.
fn settle<K: Ord + Clone, C, E>(
    i: usize,
    entries: &[Entry<'_, K, C>],
    by_key: &BTreeMap<&K, usize>,
    raw: &[(f64, f64)],
    origin: &mut [(f64, f64)],
    state: &mut [State],
    path: &mut Vec<usize>,
) -> Result<(), LayoutError<K, E>> {
    match state[i] {
        State::Done => return Ok(()),
        State::Visiting => {
            let start = path.iter().position(|&p| p == i).unwrap_or(0);
            let mut cycle: Vec<K> = path[start..]
                .iter()
                .map(|&p| entries[p].key.clone())
                .collect();
            cycle.push(entries[i].key.clone());
            return Err(LayoutError::AnchorCycle(cycle));
        }
        State::Pending => {}
    }
    state[i] = State::Visiting;
    path.push(i);
    let e = &entries[i];
    if let Some(from) = e.origin_from {
        let offset = (raw[i].0 - raw[from].0, raw[i].1 - raw[from].1);
        let base = match e.anchor.and_then(|a| by_key.get(a).copied()) {
            Some(anchor) => anchor,
            None => from,
        };
        settle(base, entries, by_key, raw, origin, state, path)?;
        // An anchored node's descendants follow it through what they are measured from, and its
        // anchor's own final origin is settled above, so both are final here.
        origin[i] = (origin[base].0 + offset.0, origin[base].1 + offset.1);
    }
    path.pop();
    state[i] = State::Done;
    Ok(())
}
