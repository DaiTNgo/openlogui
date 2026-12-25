#!/usr/bin/env python3
"""Module order of crates/log_core/src (ticket solid-review-2026-12-25/02).

Reads which module at the top of `src/` (a file or a folder) uses which: `crate::<module>`, `crate::{...}`, and
`super::` that reaches the crate. Comments, strings, tests and `testing` helpers are left out. Fails on

- a file of a pure module that uses a module that does I/O (IO below), and
- a cycle of modules.

What there is today is in scripts/layout_allowlist.txt, so it can only get shorter:
`core-io: <file>-><module>  # ticket`, the file relative to crates/log_core/src, and
`core-cycle: a,b,c  # ticket`: any cycle inside that set is known, so a module that joins it is not.
A line there that is no longer needed is said, to take it out; that is no failure.
`--list` prints every module and what it uses.
"""
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SRC = ROOT / "crates/log_core/src"
ALLOW = ROOT / "scripts/layout_allowlist.txt"
IO = {"adb", "cdp", "device", "live", "live_space", "remote", "terminal"}
# Files that are only built for tests: their `mod` line has the `#[cfg]`, not they.
TEST_FILE = re.compile(r"(^|_)tests\.rs$|^fake(_\w+)?\.rs$")
TOKEN = re.compile(
    r"""//[^\n]*|/\*.*?\*/|\bb?r(?P<h>\#*)".*?"(?P=h)|"(?:\\.|[^"\\])*"|'(?:\\[^\n]{1,10}?|[^'\\\n])'""",
    re.S,
)
CFG_TEST = re.compile(r"#\[cfg\((?!not\b)[^\]]*\btest\b[^\]]*\)\]")
ITEM = re.compile(r"\s*(?:#\[[^\]]*\]\s*)*(?:pub|mod|use|fn|impl|struct|enum|trait|type|const|static|unsafe|async|extern|thread_local)\b")


def blank(text):
    return re.sub(r"[^\n]", " ", text)


def item_end(code, at):
    """Where the item that starts at `at` ends: its closing brace, or its `;`."""
    depth = 0
    for i in range(at, len(code)):
        c = code[i]
        if c in "([{":
            depth += 1
        elif c in ")]}":
            depth -= 1
            if c == "}" and depth <= 0:
                return i + 1
        elif c == ";" and depth == 0:
            return i + 1
    return len(code)


def shipped(text):
    """The code of `text` with no comment, string or test in it."""
    code = TOKEN.sub(lambda m: blank(m.group()), text)
    at = 0
    while m := CFG_TEST.search(code, at):
        at = m.end()
        if ITEM.match(code, at):
            end = item_end(code, at)
            code = code[: m.start()] + blank(code[m.start() : end]) + code[end:]
    return code


def heads(code, at):
    """The first names of the `{...}` list that starts at `at`: `{a::{b, c}, d}` gives a and d."""
    depth, first = 0, True
    for m in re.compile(r"[{}]|,|\w+").finditer(code, at):
        t = m.group()
        if t == "{":
            depth += 1
        elif t == "}":
            depth -= 1
            if depth == 0:
                return
        elif t == ",":
            first = first or depth == 1
        elif first and depth == 1:
            yield t
            first = False


def uses(code, depth):
    """The names `code` takes from the crate's root; its file is a module `depth` levels below it."""
    for m in re.finditer(r"\bcrate::|\b(?:super::)+", code):
        if m.group() != "crate::" and m.group().count("super") != depth:
            continue
        if code.startswith("{", m.end()):
            yield from heads(code, m.end())
        elif name := re.compile(r"\w+").match(code, m.end()):
            yield name.group()


def build():
    """{module: {module it uses: files}}."""
    modules = {p.stem for p in SRC.iterdir() if p.is_dir() or p.suffix == ".rs"} - {"lib"}
    graph = {m: {} for m in sorted(modules)}
    for p in sorted(SRC.rglob("*.rs")):
        rel = p.relative_to(SRC)
        if rel.as_posix() == "lib.rs" or TEST_FILE.search(p.name):
            continue
        own = rel.parts[0].removesuffix(".rs")
        depth = len(rel.parts) - (p.name == "mod.rs")
        for name in uses(shipped(p.read_text(encoding="utf-8")), depth):
            if name in modules and name != own:
                graph[own].setdefault(name, set()).add(rel.as_posix())
    return graph


def cycles(graph):
    """The sets of modules that reach each other, of two or more."""
    def reach(a):
        seen, todo = set(), [a]
        while todo:
            for b in graph[todo.pop()]:
                if b not in seen:
                    seen.add(b)
                    todo.append(b)
        return seen

    far = {m: reach(m) for m in graph}
    return sorted({tuple(sorted({a, *(b for b in far[a] if a in far[b])})) for a in graph if a in far[a]})


def allowlist():
    io, known = set(), []
    for line in ALLOW.read_text(encoding="utf-8").splitlines():
        kind, _, value = line.split("#")[0].partition(":")
        value = value.replace(" ", "").strip()
        if kind == "core-io":
            io.add(value)
        elif kind == "core-cycle":
            known.append(set(value.split(",")))
    return io, known


def main():
    graph = build()
    if "--list" in sys.argv:
        for m, to in graph.items():
            print(f"{m:18} -> {', '.join(sorted(to)) or '-'}")
        return 0
    io, known = allowlist()
    bad = 0
    found = {f"{f}->{b}" for a, to in graph.items() if a not in IO for b in to if b in IO for f in to[b]}
    for edge in sorted(found - io):
        f, b = edge.split("->")
        print(f"FAIL: {f} uses {b}, which does I/O, from a pure module: move the small type it needs to a pure module")
        bad += 1
    rings = [set(c) for c in cycles(graph)]
    for ring in rings:
        if any(ring <= k for k in known):
            continue
        near = max(known, key=lambda k: len(k & ring), default=set())
        joined = sorted(ring - near) if near & ring else sorted(ring)
        print(f"FAIL: a cycle of {len(ring)} modules that is not known; new in it: {', '.join(joined)}")
        for a in joined:
            for b in sorted(set(graph[a]) & ring):
                print(f"  {a} -> {b}: {', '.join(sorted(graph[a][b]))}")
            for b in sorted(ring - set(joined)):
                if a in graph[b]:
                    print(f"  {b} -> {a}: {', '.join(sorted(graph[b][a]))}")
        bad += 1
    for edge in sorted(io - found):
        print(f"note: core-io: {edge} is gone, take its line out of scripts/layout_allowlist.txt")
    for k in known:
        if gone := k.difference(*rings):
            print(f"note: no longer in a cycle, take them out of its core-cycle line: {', '.join(sorted(gone))}")
    print(f"check_core_layers: {'FAIL' if bad else 'ok'} ({len(found)} uses of I/O in pure modules; cycles of {', '.join(str(len(r)) for r in rings) or 'none'})")
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
