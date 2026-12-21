#!/usr/bin/env python3
"""Feature -> feature `use` edges that go against ORDER (high -> low), counted in files.

Run from the repo root: python3 .scratch/log-nsh-layout/back_edges.py [source-folder ...]
An edge a -> b is fine when a comes before b in ORDER. Every other edge keeps the cycle alive.
"""
import contextlib, io, sys
from collections import Counter

ORDER = ["shell", "compare", "inspector", "mcp", "view", "search", "focus", "settings", "marks", "bottom",
         "otel", "palette", "live", "commands", "terminal", "spaces", "filter", "highlight",
         "devices", "files", "formats", "diagnostics",
         "command", "ws", "kit"]  # shell on top; command, ws, kit below every feature

src = open("scripts/feature_graph.py").read().replace("if __name__", "if False and __name__")
fg = type(sys)("fg")
fg.__file__ = "scripts/feature_graph.py"
with contextlib.redirect_stdout(io.StringIO()):
    try:
        exec(compile(src, "scripts/feature_graph.py", "exec"), fg.__dict__)
    except SystemExit:
        pass
_, _, _, file_edges, _ = fg.build()
pos = {n: i for i, n in enumerate(ORDER)}
only = set(sys.argv[1:])
back = Counter()
where = {}
for a, rel, b in file_edges:
    if a in pos and b in pos and pos[a] > pos[b] and (not only or a in only):
        back[(a, b)] += 1
        where.setdefault((a, b), []).append(rel)
for (a, b), n in back.most_common():
    print(f"{n:3d}  {a} -> {b}: {', '.join(sorted(where[(a, b)]))}")
print(f"back edges: {sum(back.values())} files in {len(back)} pairs")
