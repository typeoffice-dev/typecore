"""Verifies the schema files against the SHA-256 values README.md records.

Usage: python3 verify.py [<schemas-dir>]

Every directory below <schemas-dir> has a README section named after it (`## `ecma-376/`: ...`).
The tables in that section record each file under the directory:

- a table whose first column is `File` and which has a `SHA-256` column records the file's hash;
- a table whose first column is `File` and whose last column is `Not a copy` lists a file with no
  published original (a note or a script written here), which has no hash to check.

The run fails on a changed byte, on a recorded file that is missing, on a file under a directory
that no table records, and on a directory with no README section. The coverage table and the
schema instance generator call `require` on the directories they read, so a changed schema never
reaches a result.
"""
import hashlib
import os
import re
import sys

README = "README.md"
IGNORED = {"__pycache__", ".DS_Store"}
SECTION = re.compile(r"^## `([^`/]+)/`")
CELL = re.compile(r"`([^`]+)`")
SHA = re.compile(r"[0-9a-f]{64}")


def cells(line):
    return [c.strip() for c in line.strip().strip("|").split("|")]


def parse(text):
    """The README's records: ({path: sha256}, {path of a file that is not a copy}, [problems]).

    Paths are relative to the schemas directory (`ecma-376/pml.xsd`)."""
    hashed, exempt, problems = {}, set(), []
    section, header = None, None
    for number, line in enumerate(text.splitlines(), 1):
        if line.startswith("#"):
            m = SECTION.match(line)
            section, header = (m.group(1) if m else None), None
            continue
        if not line.startswith("|"):
            header = None
            continue
        row = cells(line)
        if header is None:
            header = row
            continue
        if all(re.fullmatch(r":?-+:?", c) for c in row):
            continue
        if section is None or header[0] != "File":
            continue
        name = CELL.search(row[0])
        if not name:
            problems.append(f"{README}:{number}: a File cell without a file name")
            continue
        path = f"{section}/{name.group(1)}"
        if path in hashed or path in exempt:
            problems.append(f"{README}:{number}: {path} is recorded twice")
        if "SHA-256" in header:
            digest = CELL.search(row[header.index("SHA-256")]) if len(row) == len(header) else None
            if not digest or not SHA.fullmatch(digest.group(1)):
                problems.append(f"{README}:{number}: {path} has no SHA-256")
                continue
            hashed[path] = digest.group(1)
        elif header[-1] == "Not a copy":
            exempt.add(path)
    return hashed, exempt, problems


def digest(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for block in iter(lambda: f.read(1 << 20), b""):
            h.update(block)
    return h.hexdigest()


def files_under(root, directory):
    for base, dirs, names in os.walk(os.path.join(root, directory)):
        dirs[:] = sorted(d for d in dirs if d not in IGNORED)
        for name in sorted(names):
            if name not in IGNORED:
                yield os.path.relpath(os.path.join(base, name), root).replace(os.sep, "/")


def verify(root, directories=None):
    """What differs between the files under `root` and the README there; empty when they agree.

    `directories` limits the check to those subdirectories of `root`."""
    try:
        with open(os.path.join(root, README), encoding="utf-8") as f:
            hashed, exempt, problems = parse(f.read())
    except FileNotFoundError:
        return [f"{os.path.join(root, README)} is missing"]
    sections = {p.split("/", 1)[0] for p in list(hashed) + list(exempt)}
    if directories is None:
        directories = sorted(d for d in os.listdir(root)
                             if os.path.isdir(os.path.join(root, d)) and d not in IGNORED)
    for directory in directories:
        if directory not in sections:
            problems.append(f"{directory}/ has no README section recording its files")
    for directory in directories:
        on_disk = set(files_under(root, directory))
        for path in sorted(on_disk):
            if path not in hashed and path not in exempt:
                problems.append(f"{path} is on disk and recorded in no README table")
        for path in sorted(p for p in list(hashed) + sorted(exempt) if p.startswith(directory + "/")):
            if path not in on_disk:
                problems.append(f"{path} is recorded and missing")
            elif path in hashed:
                actual = digest(os.path.join(root, path))
                if actual != hashed[path]:
                    problems.append(f"{path}: SHA-256 {actual} differs from the recorded {hashed[path]}")
    return problems


def require(directory):
    """Exits with the problems unless the files under `directory` match the README beside it."""
    directory = os.path.abspath(directory)
    problems = verify(os.path.dirname(directory), [os.path.basename(directory)])
    if problems:
        sys.exit("schema files differ from their recorded SHA-256:\n  " + "\n  ".join(problems))


def main(argv):
    root = os.path.abspath(argv[0] if argv else os.path.dirname(os.path.abspath(__file__)))
    problems = verify(root)
    if problems:
        print("\n".join(problems), file=sys.stderr)
        return 1
    hashed, exempt, _ = parse(open(os.path.join(root, README), encoding="utf-8").read())
    print(f"{len(hashed)} files match their recorded SHA-256, {len(exempt)} listed as not a copy")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
