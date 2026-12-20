#!/usr/bin/env python3
"""Charter check for crates/log_nsh/src (ADR 0048 R14; ticket log-nsh-layout/11). Stdlib only.

1. every folder's mod.rs starts with the three `//!` lines:
     //! <Feature> — <CONTEXT.md term(s)>
     //! Belongs here: ...
     //! Not here: ... → `folder/` ...
2. no CONTEXT.md term is claimed by two charters (line 1 or Belongs here). A term shows in
   other charters as prose only when exactly one claimant folder is named after it (a note)
   (terms in scripts/layout_allowlist.txt as `term: <Term>  # ticket` are skipped),
3. every folder named after "→" exists (`log_core...` targets and `Type::` paths are skipped).
"""
import re, sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SRC = ROOT / "crates/log_nsh/src"


def main():
    bad = 0
    folders = sorted(d.name for d in SRC.iterdir() if d.is_dir())
    terms = set(re.findall(r"^\*\*([^*\n]+)\*\*:", (ROOT / "CONTEXT.md").read_text(), re.M))
    skip = set()
    al = ROOT / "scripts/layout_allowlist.txt"
    if al.exists():
        for l in al.read_text().splitlines():
            l = l.split("#")[0].strip()
            if l.startswith("term:"):
                skip.add(l[5:].strip())
    belongs, headers = {}, {}
    for f in folders:
        mod = SRC / f / "mod.rs"
        if not mod.exists():
            print(f"FAIL: {f}/ has no mod.rs"); bad += 1; continue
        head = []
        for line in mod.read_text().splitlines():
            if line.startswith("//!") and line.strip() != "//!":
                head.append(line[3:].strip())
            else:
                break
            if len(head) == 3:
                break
        ok = (len(head) == 3 and re.match(r"\S.* — \S", head[0]) and head[1].startswith("Belongs here:")
              and head[2].startswith("Not here:"))
        if not ok:
            print(f"FAIL: {f}/mod.rs has no charter (R14: `//! X — terms`, `//! Belongs here:`, `//! Not here:`)")
            bad += 1; continue
        belongs[f] = head[1]
        headers[f] = head[0].split(" — ", 1)[1]
        for t in re.findall(r"→\s*`([^`]+)`", head[2]):
            if t.startswith("log_core") or "::" in t.split("/")[0]:
                continue
            if t.split("/")[0] not in folders:
                print(f"FAIL: {f}/mod.rs sends to `{t}`, which is not a folder"); bad += 1
    def found(text):
        """Terms in text, longest first, each match blanked so `Static Log Space` does not also give `Log Space`."""
        out = set()
        for t in sorted(terms - skip, key=len, reverse=True):
            pat = re.compile(r"(?<![\w-])" + re.escape(t) + r"s?(?![\w-])")
            if pat.search(text):
                out.add(t)
                text = pat.sub(" ", text)
        return out

    stem = lambda w: w.lower().rstrip("s")
    mine = {f: found(headers[f]) | found(belongs[f]) for f in belongs}
    for t in sorted(set().union(*mine.values()) if mine else ()):
        fs = [f for f in mine if t in mine[f]]
        if len(fs) < 2:
            continue
        namesake = [f for f in fs if stem(f) in {stem(w) for w in t.split()}]
        if len(namesake) == 1:
            print(f"note: '{t}' is owned by {namesake[0]}/, mentioned by {', '.join(f for f in fs if f != namesake[0])}")
        else:
            print(f"FAIL: term '{t}' is claimed by the charters of {', '.join(fs)} (none, or several, is named after it)")
            bad += 1
    print(f"check_charters: {'FAIL' if bad else 'ok'} ({len(folders)} folders, {bad} problems)")
    return 1 if bad else 0


sys.exit(main())
