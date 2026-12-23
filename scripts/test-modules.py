#!/usr/bin/env python3
"""Checks that a crate's integration tests are linked as one binary and that none is left out of it.

Usage: test-modules.py [--write] [<repository dir>...]
The repositories default to this checkout alone. --write adds the test files a list lacks.

Every test binary is linked, checked by the system at its first start and kept on disk on its own,
so a crate with several test files names them as modules of one, `tests/all.rs`, with
`autotests = false` in its manifest. A test that has to be a program of its own (its own allocator,
its own `main`, a wasm test) has a [[test]] entry. The check fails when:

- a test file is neither a module of `tests/all.rs` nor a [[test]] of the manifest, since cargo then
  never compiles it;
- a crate links more than two of its test files as binaries of their own because cargo finds them.

Prints one line per finding and exits 1 when there is any.
"""

import re
import subprocess
import sys
import tomllib
from pathlib import Path

LIST = "tests/all.rs"
MODULE = re.compile(r'^(?:#\[path = "([^"]+)"\]\n)?(?:pub )?mod (\w+);$', re.M)
FOUND_BY_CARGO = 2


def test_files(crate: Path) -> dict[str, Path]:
    """The test files cargo would find, by the name it would give each."""
    files = {p.stem: p for p in (crate / "tests").glob("*.rs") if p.name != Path(LIST).name}
    return files | {p.parent.name: p for p in (crate / "tests").glob("*/main.rs")}


def entry_files(entry: dict) -> list[str]:
    """The file of a [[test]] entry; cargo infers one its `path` leaves out from its name."""
    return [entry["path"]] if "path" in entry else [f"tests/{entry['name']}.rs", f"tests/{entry['name']}/main.rs"]


def listed(crate: Path) -> set[Path]:
    """The files `tests/all.rs` names as modules."""
    tests, out = crate / "tests", set()
    for path, name in MODULE.findall((crate / LIST).read_text()):
        out |= {(tests / p).resolve() for p in ([path] if path else [f"{name}.rs", f"{name}/mod.rs"])}
    return out


def version_key(name: str) -> list:
    """The order rustfmt gives module names: digits by their number."""
    return [(1, int(p), p) if p.isdigit() else (0, 0, p) for p in re.split(r"(\d+)", name) if p]


def add(crate: Path, missing: dict[str, Path]) -> None:
    """Adds modules to the last group of the list, in rustfmt's order."""
    path = crate / LIST
    head, _, group = path.read_text().rstrip("\n").rpartition("\n\n")
    rows = re.findall(r'(?:#\[[^\n]*\]\n)*(?:pub )?mod \w+;', group)
    for name, file in missing.items():
        rows.append(f'#[path = "{name}/main.rs"]\nmod {name};' if file.name == "main.rs" else f"mod {name};")
    rows.sort(key=lambda row: version_key(re.search(r"mod (\w+);", row)[1]))
    path.write_text(head + "\n\n" + "\n".join(rows) + "\n")


def check(repository: Path, write: bool) -> list[str]:
    findings = []
    manifests = subprocess.run(
        ["git", "-C", str(repository), "ls-files", "Cargo.toml", "*/Cargo.toml"], capture_output=True, text=True, check=True
    ).stdout.split()
    for manifest in manifests:
        crate = (repository / manifest).parent
        table = tomllib.loads((repository / manifest).read_text())
        if "package" not in table or not (crate / "tests").is_dir():
            continue
        where, files = crate.relative_to(repository), test_files(crate)
        own = {(crate / p).resolve() for t in table.get("test", []) for p in entry_files(t)}
        rest = {n: p for n, p in files.items() if p.resolve() not in own}
        if table["package"].get("autotests", True):
            if len(rest) > FOUND_BY_CARGO:
                findings.append(f"{where}: {len(rest)} test binaries; name the files as modules of {LIST}")
            continue
        known = listed(crate) if (crate / LIST).exists() else set()
        missing = {n: p for n, p in rest.items() if p.resolve() not in known}
        if missing and write:
            add(crate, missing)
            print(f"{where}: added {', '.join(sorted(missing))} to {LIST}")
            continue
        findings += [f"{where}: {p.relative_to(crate)} is in neither {LIST} nor a [[test]]" for p in missing.values()]
    return findings


def main() -> int:
    arguments = sys.argv[1:]
    write = "--write" in arguments
    repositories = [Path(a) for a in arguments if a != "--write"] or [Path(__file__).resolve().parent.parent]
    findings = [f"{r.resolve().name}/{f}" for r in repositories for f in check(r.resolve(), write)]
    print("\n".join(findings) or f"every test file of {len(repositories)} repositories is linked")
    return bool(findings)


if __name__ == "__main__":
    sys.exit(main())
