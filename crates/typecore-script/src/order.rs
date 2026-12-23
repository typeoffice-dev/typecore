//! The order a document's modules are run in, one at a time, so an evaluation gives its owner the
//! frame back between them.
//!
//! An engine asked for the entry runs every module it reaches in one go: each module once, after
//! the modules it imports, in the order the imports are written, and a module of a cycle where the
//! walk leaves it. Run one by one in that order, the modules give what the one go gives. A cycle's
//! modules import one another, so asking for any of them runs them all: they are left to the one
//! the walk entered first, and with them every module left after one of them and before it.

use std::collections::HashMap;

/// A module the walk entered and has not left.
struct Entered {
    path: String,
    imports: Vec<String>,
    /// The next of the imports to enter.
    next: usize,
    /// When the walk entered it, and the earliest entered module it reaches, both counted from 0.
    index: usize,
    low: usize,
    /// How many modules left before it was entered still wait for a cycle's first.
    waiting: usize,
}

/// The modules to run one by one so that every module `starts` reaches has run, in the order an
/// engine asked for each of `starts` in turn runs them. `imports` answers the modules the one at a
/// path imports that have not run, in the order it imports them.
pub(crate) fn order<E>(
    starts: &[String],
    mut imports: impl FnMut(&str) -> Result<Vec<String>, E>,
) -> Result<Vec<String>, E> {
    let mut out = Vec::new();
    // When each module was entered; none once its cycle is closed.
    let mut seen: HashMap<String, Option<usize>> = HashMap::new();
    // The modules of the cycles still open, in the order entered.
    let mut open: Vec<String> = Vec::new();
    let mut count = 0;
    let mut waiting = 0;
    for start in starts {
        if seen.contains_key(start) {
            continue;
        }
        let mut path: Vec<Entered> = Vec::new();
        let mut enter = Some(start.clone());
        loop {
            if let Some(module) = enter.take() {
                seen.insert(module.clone(), Some(count));
                open.push(module.clone());
                path.push(Entered {
                    imports: imports(&module)?,
                    path: module,
                    next: 0,
                    index: count,
                    low: count,
                    waiting,
                });
                count += 1;
            }
            let Some(top) = path.last_mut() else {
                break;
            };
            if let Some(import) = top.imports.get(top.next) {
                top.next += 1;
                match seen.get(import) {
                    None => enter = Some(import.clone()),
                    Some(Some(index)) => top.low = top.low.min(*index),
                    Some(None) => {}
                }
                continue;
            }
            let Some(left) = path.pop() else {
                break;
            };
            if let Some(importer) = path.last_mut() {
                importer.low = importer.low.min(left.low);
            }
            if left.low < left.index {
                // A cycle's first is entered still.
                waiting += 1;
                continue;
            }
            while let Some(member) = open.pop() {
                let last = member == left.path;
                seen.insert(member, None);
                if last {
                    break;
                }
            }
            if left.waiting == 0 {
                // It runs what waits, all of which it reaches, then itself.
                waiting = 0;
                out.push(left.path);
            } else {
                waiting += 1;
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use std::convert::Infallible;

    use super::*;

    /// The order of the modules reached from `start` in `graph`, each with its imports.
    fn ordered(graph: &[(&str, &[&str])], start: &[&str]) -> Vec<String> {
        let imports: HashMap<&str, Vec<String>> = graph
            .iter()
            .map(|(m, i)| (*m, i.iter().map(|i| i.to_string()).collect()))
            .collect();
        let starts: Vec<String> = start.iter().map(|s| s.to_string()).collect();
        let Ok(out) = order(&starts, |path| {
            Ok::<_, Infallible>(imports.get(path).cloned().unwrap_or_default())
        });
        out
    }

    /// The order an engine asked for each of `starts` runs the modules of `graph` in.
    fn walked(graph: &[(&str, &[&str])], starts: &[&str]) -> Vec<String> {
        fn enter(
            graph: &[(&str, &[&str])],
            at: &str,
            seen: &mut Vec<String>,
            out: &mut Vec<String>,
        ) {
            if seen.iter().any(|s| s == at) {
                return;
            }
            seen.push(at.to_string());
            for import in graph
                .iter()
                .find(|(m, _)| *m == at)
                .map_or(&[][..], |(_, i)| i)
            {
                enter(graph, import, seen, out);
            }
            out.push(at.to_string());
        }
        let (mut seen, mut out) = (Vec::new(), Vec::new());
        for start in starts {
            enter(graph, start, &mut seen, &mut out);
        }
        out
    }

    /// What an engine runs asked for each module of `order` in turn: a module runs once.
    fn run(graph: &[(&str, &[&str])], order: &[String]) -> Vec<String> {
        walked(graph, &order.iter().map(String::as_str).collect::<Vec<_>>())
    }

    #[test]
    fn each_module_runs_after_the_ones_it_imports() {
        let graph: &[(&str, &[&str])] = &[
            ("deck", &["a", "b", "theme"]),
            ("a", &["theme", "card"]),
            ("b", &["card", "a"]),
            ("card", &["theme"]),
        ];
        assert_eq!(
            ordered(graph, &["deck"]),
            ["theme", "card", "a", "b", "deck"]
        );
        assert_eq!(ordered(graph, &["b", "a"]), ["theme", "card", "a", "b"]);
    }

    #[test]
    fn the_modules_of_a_cycle_are_left_to_the_one_entered_first() {
        let graph: &[(&str, &[&str])] = &[
            ("deck", &["x", "a", "y"]),
            ("a", &["b", "c"]),
            ("b", &["a", "d"]),
        ];
        let order = ordered(graph, &["deck"]);
        assert_eq!(order, ["x", "d", "a", "y", "deck"]);
        assert_eq!(
            run(graph, &order),
            ["x", "d", "b", "c", "a", "y", "deck"],
            "what the cycle's first runs before itself, with what is left after `b`"
        );
    }

    #[test]
    fn the_modules_run_one_by_one_in_the_order_of_one_go() {
        const NAMES: [&str; 7] = ["m0", "m1", "m2", "m3", "m4", "m5", "m6"];
        // Every pattern of imports a linear congruence gives, cycles and shared modules among them.
        let mut state = 1u32;
        for _ in 0..500 {
            let mut lists: Vec<Vec<&str>> = Vec::new();
            for _ in NAMES {
                let mut list = Vec::new();
                for name in NAMES {
                    state = state.wrapping_mul(1_103_515_245).wrapping_add(12_345);
                    if (state >> 16).is_multiple_of(4) {
                        list.push(name);
                    }
                }
                lists.push(list);
            }
            let graph: Vec<(&str, &[&str])> = NAMES
                .into_iter()
                .zip(lists.iter().map(Vec::as_slice))
                .collect();
            let order = ordered(&graph, &["m0"]);
            assert_eq!(run(&graph, &order), walked(&graph, &["m0"]), "{graph:?}");
            let last: Vec<Vec<String>> = order
                .iter()
                .scan(Vec::new(), |before: &mut Vec<String>, m| {
                    before.push(m.clone());
                    Some(run(&graph, before))
                })
                .collect();
            assert!(
                last.windows(2).all(|w| w[0].len() < w[1].len()),
                "each module asked for has not run before: {order:?} {graph:?}"
            );
        }
    }
}
