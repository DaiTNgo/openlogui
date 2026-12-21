#!/usr/bin/env python3
"""Feature graph of crates/log_nsh/src (ADR 0048 R1, R11; ticket log-nsh-layout/08).

Reads `crate::<folder>` per top-level folder, prints folder -> folders, exits 1 on a
cycle between features or a layer break. Layers, low to high: kit, ws, command, the features,
shell. `kit/`, `ws/` and `command/` import no feature (R1, R13): every such file import is a
LAYER error, known only with a line in the allowlist. The one exception is the composition of
the window, which names every feature by design: `ws/mod.rs` (the fields of `Ws`) and `ws/undo.rs`
(one `Undo` variant per feature, R6). Those two are printed as COMPOSITION and left out of the
cycle check. `crate::<old>` shim names declared in lib.rs
(`pub use files::reading as file;`) are mapped to their folder.
Known cycles/breaks go in scripts/layout_allowlist.txt (`cycle: a,b,c  # ticket` (any cycle inside that set is known),
`layer: from->to  # ticket`, `to` may be `*`, `from` a folder or a file under it, `ws/toast.rs->*`). `--dot` prints Graphviz instead.
"""
import re, sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SRC = ROOT / "crates/log_nsh/src"
SHELL, WS, KIT, COMMAND = "shell", "ws", "kit", "command"
COMPOSITION = {"ws/mod.rs", "ws/undo.rs"}


def allowlist():
    out = set()
    p = ROOT / "scripts/layout_allowlist.txt"
    if p.exists():
        for line in p.read_text().splitlines():
            line = line.split("#")[0].strip()
            if line.startswith(("cycle:", "layer:")):
                k, v = line.split(":", 1)
                out.add((k, v.replace(" ", "")))
    return out


def strip_comments(t):
    return re.sub(r"//[^\n]*", "", t)


def build():
    folders = sorted(d.name for d in SRC.iterdir() if d.is_dir())
    alias = {f: f for f in folders}
    lib = strip_comments((SRC / "lib.rs").read_text())
    for m in re.finditer(r"(?:pub(?:\([a-z]+\))?\s+)?use\s+(\w+)::[\w:]+\s+as\s+(\w+)\s*;", lib):
        if m.group(1) in folders:
            alias.setdefault(m.group(2), m.group(1))
    edges, layer_files, file_edges, comp = {f: set() for f in folders}, [], [], {}
    for f in folders:
        for p in (SRC / f).rglob("*.rs"):
            rel = p.relative_to(SRC).as_posix()
            t = strip_comments(p.read_text())
            used = set(re.findall(r"\bcrate::(\w+)", t))
            for blk in re.findall(r"\bcrate::\{([^}]*)\}", t):
                used |= set(re.findall(r"(?:^|,)\s*(\w+)", blk))
            for u in used:
                g = alias.get(u)
                if g and g != f:
                    if rel in COMPOSITION:
                        if g != KIT:
                            comp.setdefault(rel, set()).add(g)
                        continue
                    edges[f].add(g)
                    file_edges.append((f, rel, g))
                    if g == WS and (p.name == "state.rs" or f == KIT):
                        layer_files.append((f, rel))
    return folders, edges, layer_files, file_edges, comp


def sccs(nodes, edges):
    idx, low, st, on, out, n = {}, {}, [], set(), [], [0]

    def go(v):
        idx[v] = low[v] = n[0]; n[0] += 1; st.append(v); on.add(v)
        for w in sorted(edges[v]):
            if w not in idx:
                go(w); low[v] = min(low[v], low[w])
            elif w in on:
                low[v] = min(low[v], idx[w])
        if low[v] == idx[v]:
            c = []
            while True:
                w = st.pop(); on.discard(w); c.append(w)
                if w == v:
                    break
            out.append(sorted(c))

    sys.setrecursionlimit(10000)
    for v in nodes:
        if v not in idx:
            go(v)
    return out


def layer(f):
    return {KIT: 0, WS: 1, COMMAND: 2, SHELL: 4}.get(f, 3)


def main():
    folders, edges, layer_files, file_edges, comp = build()
    if "--dot" in sys.argv:
        print("digraph log_nsh {\n  rankdir=LR;")
        for f in folders:
            for g in sorted(edges[f]):
                print(f'  "{f}" -> "{g}";')
        print("}")
        return 0
    allow, bad = allowlist(), 0
    for f in folders:
        print(f"{f:12} -> {', '.join(sorted(edges[f])) or '-'}")
    print()
    for c in sccs(folders, edges):
        if len(c) > 1:
            ok = any(k == "cycle" and set(c) <= set(v.split(",")) for k, v in allow)
            print(f"{'known ' if ok else ''}CYCLE: {', '.join(c)}")
            bad += not ok
    for f, rel, g in sorted(set(file_edges)):
        if layer(g) > layer(f):
            keys = {f"{f}->{g}", f"{f}->*", f"{rel}->{g}", f"{rel}->*"}
            ok = any(("layer", k) in allow for k in keys)
            print(f"{'known ' if ok else ''}LAYER (R1): {rel} imports {g}")
            bad += not ok
    for rel, gs in sorted(comp.items()):
        print(f"COMPOSITION (R6, R13): {rel} names {len(gs)} features ({', '.join(sorted(gs))})")
    for f, p in layer_files:
        key = ("layer", f"{p}->ws")
        ok = key in allow
        print(f"{'known ' if ok else ''}LAYER (R1): {p} imports crate::ws")
        bad += not ok
    print(f"\nfeature_graph: {'FAIL' if bad else 'ok'} ({bad} new)")
    return 1 if bad else 0


sys.exit(main())
