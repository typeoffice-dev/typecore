#!/usr/bin/env python3
"""Checks where the crates of the SlideGlance repositories may depend, by their place after
TypeCORE is cut out of them.

Usage: crate-boundaries.py [<repository dir>...]
The repositories default to this checkout and its siblings slideglance-viewer and
slideglance-editor where they exist.

Each repository's scripts/crate-boundaries.toml classes every SlideGlance crate its workspace
holds or names:

    public = true                      # the repository is public
    git_owners = ["SlideGlance"]       # the GitHub owners whose repositories hold sibling crates
    neutral = ["typecore-model", ...]  # crates TypeCORE takes
    product = ["slideglance-pptx", ...] # crates that stay in the product
    private = ["slideglance-edit", ...] # crates of a private repository

    [pending]                          # crates TypeCORE takes once a later cut is made,
    "slideglance-raster" = ["slideglance-text"]  # with the product crates each still names

A SlideGlance crate is a workspace member or a dependency read from a path or from a git
repository of one of the table's `git_owners`. The check fails when:

- a member or such a dependency is in no class, or in two;
- two repositories class one crate differently;
- a neutral member depends (normal, build or dev) on a crate that is not neutral;
- a pending member depends on a product crate its row does not list, or its row lists a crate
  it no longer names;
- a member of a public repository depends on a private crate.

Prints one line per finding and exits 1 when there is any.
"""
import json, pathlib, subprocess, sys, tomllib

HERE = pathlib.Path(__file__).resolve().parent.parent
DEFAULT = [HERE] + [HERE.parent / n for n in ("slideglance-viewer", "slideglance-editor")]
CLASSES = ("neutral", "pending", "product", "private")


def table(repo):
    """(public, classes, pending rows, git owners, findings) of a repository's table."""
    path = repo / "scripts" / "crate-boundaries.toml"
    if not path.is_file():
        sys.exit(f"crate-boundaries: {path} is missing")
    data = tomllib.loads(path.read_text())
    classes = {}
    findings = []
    allowed = {name: set(deps) for name, deps in data.get("pending", {}).items()}
    for c in CLASSES:
        for name in data.get(c, []):
            if name in classes:
                findings.append(f"{repo.name}: {name} is both {classes[name]} and {c}")
            classes[name] = c
    owners = data.get("git_owners", [])
    if not owners:
        findings.append(f"{repo.name}: the table names no git_owners")
    return bool(data.get("public", False)), classes, allowed, owners, findings


def metadata(repo):
    out = subprocess.run(
        ["cargo", "metadata", "--no-deps", "--format-version", "1", "--offline",
         "--manifest-path", str(repo / "Cargo.toml")],
        check=True, capture_output=True, text=True,
    ).stdout
    return json.loads(out)


def sibling(dep, owners):
    """Whether a dependency is a sibling crate: read from a path or from a git repository of one
    of `owners`."""
    if dep.get("path"):
        return True
    source = dep.get("source") or ""
    return source.startswith("git+") and any(f"/{owner}/" in source for owner in owners)


def check(repo, public, classes, allowed, owners, seen):
    findings = []
    meta = metadata(repo)
    members = {p["id"] for p in meta["packages"]}
    for pkg in meta["packages"]:
        if pkg["id"] not in members:
            continue
        name = pkg["name"]
        own = classes.get(name)
        named = set()
        if own is None:
            findings.append(f"{repo.name}: member {name} is in no class")
        for dep in pkg["dependencies"]:
            if not sibling(dep, owners):
                continue
            target = classes.get(dep["name"])
            kind = dep.get("kind") or "normal"
            if target is None:
                findings.append(f"{repo.name}: {name} names {dep['name']}, which is in no class")
                continue
            if own == "neutral" and target != "neutral":
                findings.append(f"{repo.name}: neutral {name} depends ({kind}) on {target} {dep['name']}")
            if own == "pending" and target not in ("neutral", "pending"):
                if dep["name"] in allowed.get(name, ()):
                    named.add(dep["name"])
                else:
                    findings.append(f"{repo.name}: pending {name} depends ({kind}) on {target} {dep['name']}, which its row does not list")
            if public and target == "private":
                findings.append(f"{repo.name}: {name} of a public repository depends ({kind}) on private {dep['name']}")
        for stale in sorted(allowed.get(name, set()) - named):
            findings.append(f"{repo.name}: pending {name} lists {stale}, which it no longer names")
    for name, c in classes.items():
        other = seen.setdefault(name, (c, repo.name))
        if other[0] != c:
            findings.append(f"{repo.name}: {name} is {c}, but {other[1]} classes it {other[0]}")
    return findings


def main():
    repos = [pathlib.Path(p).resolve() for p in sys.argv[1:]] or [p for p in DEFAULT if p.is_dir()]
    seen = {}
    findings = []
    for repo in repos:
        public, classes, allowed, owners, own = table(repo)
        findings += own
        findings += check(repo, public, classes, allowed, owners, seen)
    for f in findings:
        print(f)
    print(f"crate-boundaries: {len(findings)} findings in {len(repos)} repositories")
    sys.exit(1 if findings else 0)


if __name__ == "__main__":
    main()
