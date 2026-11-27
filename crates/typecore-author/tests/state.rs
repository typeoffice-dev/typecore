//! `module_state`: the writes that can change what another module's evaluation reads, and the
//! ones that cannot.

use typecore_author::module_state;

fn what(source: &str) -> Option<&'static str> {
    module_state("m.tsx", source).map(|w| w.what)
}

#[test]
fn writes_that_outlive_the_evaluation_are_found() {
    let stateful = [
        // A module binding a function another module calls changes.
        "let n = 0;\nexport function next() { n += 1; return n; }",
        // A counter a returned closure keeps.
        "function counter() { let n = 0; return () => ++n; }\nexport const next = counter();",
        // An imported object changed at the top level.
        "import { list } from './list';\nlist.push(1);",
        // A module object changed by a function.
        "const cache = {};\nexport function get(k) { cache[k] = 1; return cache[k]; }",
        // A parameter changed: the caller may hand in another module's object.
        "export function mark(item) { item.done = true; return item; }",
        // A property deleted from an imported object.
        "import { o } from './o';\ndelete o.a;",
        // An element of a fresh array changed: the element is someone else's.
        "import { list } from './list';\nconst copy = [...list];\ncopy[0].x = 1;",
        "import { list } from './list';\nfor (const item of list) { item.seen = true; }",
        // Object and Reflect changing an argument.
        "import { o } from './o';\nObject.assign(o, { a: 1 });",
        "import { o } from './o';\nReflect.set(o, 'a', 1);",
        // A global changed.
        "globalThis.shared = 1;",
        "Array.prototype.first = function () { return this[0]; };",
        // A method this way or a method by a computed name.
        "import { list } from './list';\nArray.prototype.push.call(list, 1);",
        "import { list } from './list';\nconst m = 'push';\nlist[m](1);",
        // `this` outside a constructor.
        "export class Tally { constructor() { this.n = 0; } add() { this.n += 1; } }",
        // A variable reassigned to another module's object before it is changed.
        "import { list } from './list';\nlet a = [];\na = list;\na.push(1);",
        // What the source does not show.
        "export const here = import.meta.url;",
        "export const v = eval('1');",
        "export const f = new Function('return 1');",
    ];
    for source in stateful {
        assert!(what(source).is_some(), "stateful: {source}");
    }
}

#[test]
fn the_write_is_located() {
    let w = module_state(
        "m.ts",
        "const a = 1;\nlet n = 0;\nexport const f = () => { n = a; };",
    )
    .unwrap();
    assert_eq!((w.line, w.column), (3, 26));
}

#[test]
fn a_source_that_does_not_parse_is_left_to_the_transform() {
    assert_eq!(module_state("m.tsx", "export default (;"), None);
    assert!(module_state("m.txt", "x").is_some());
}

#[test]
fn writes_to_what_the_evaluation_created_are_not() {
    let stateless = [
        "export const a = 1;\nexport function f(x) { return x + a; }",
        // A module's own literal changed while the module evaluates.
        "const styles = {};\nstyles.title = { sz: 2000 };\nexport default styles;",
        "let mode = 'a';\nmode = 'b';\nexport const m = mode;",
        // A function's own locals.
        "export function sum(xs) { let t = 0; for (let i = 0; i < xs.length; i++) { t += xs[i]; } return t; }",
        "export function pair(a, b) { const out = []; out.push(a, b); out.sort(); return out; }",
        "export function index(xs) { const m = new Map(); for (const x of xs) { m.set(x.k, x); } return m; }",
        // A class constructor setting up its instance.
        "export class Point { constructor(x) { this.x = x; } get double() { return this.x * 2; } }",
        // Methods that copy.
        "import { list } from './list';\nexport const sorted = [...list].sort();\nexport const doubled = list.map((x) => x * 2).filter(Boolean);",
        // Shadowing a global name with a local of the same name.
        "export function f() { let globalThis = {}; globalThis = { a: 1 }; return globalThis; }",
    ];
    for source in stateless {
        assert_eq!(what(source), None, "stateless: {source}");
    }
}
