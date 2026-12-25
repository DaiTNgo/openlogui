#!/usr/bin/env python3
"""Mac key signs in what the app shows (ticket nsh-platform-hardcodes/18).

A string with ⌘ ⌥ ⌃ ⇧ in it reads as a Mac's on Windows and Linux too: write
the key with `kit::key_label("mod+k")`, or the Keymap's label. Fails for one in
crates/log_nsh/src and crates/log_core/src outside comments, `#[cfg(test)]`
items and the Widget Book. A line that needs the sign (it reads or writes the
signs themselves) says `// key-sign-ok: <reason>` on it or on the line above.
"""
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SIGNS = re.compile("[⌘⌥⌃⇧]")
TOKEN = re.compile(
    r"""(?P<line>//[^\n]*)|(?P<block>/\*.*?\*/)|(?P<raw>\bb?r(?P<h>\#*)".*?"(?P=h))|(?P<str>"(?:\\.|[^"\\])*")|(?P<chr>'(?:\\[^\n]{1,10}?|[^'\\\n])')""",
    re.S,
)


def blank(text: str) -> str:
    return re.sub(r"[^\n]", " ", text)


def test_spans(code: str):
    """The items under `#[cfg(test)]`, in `code` with its strings blanked."""
    for m in re.finditer(r"#\[cfg\(test\)\]", code):
        start, depth = m.start(), 0
        for i in range(m.end(), len(code)):
            c = code[i]
            if c == "{":
                depth += 1
            elif c == "}":
                depth -= 1
                if depth == 0:
                    yield start, i
                    break
            elif c == ";" and depth == 0:
                yield start, i
                break


def main() -> int:
    found = 0
    for crate in ("log_nsh", "log_core"):
        src = ROOT / "crates" / crate / "src"
        for f in sorted(src.rglob("*.rs")):
            rel = f.relative_to(src).as_posix()
            if rel.startswith("kit/book/") or rel.endswith("tests.rs"):
                continue
            text = f.read_text(encoding="utf-8")
            if not SIGNS.search(text):
                continue
            lines = text.split("\n")
            strings, code = [], []
            at = 0
            for m in TOKEN.finditer(text):
                code.append(text[at : m.start()])
                code.append(blank(m.group()))
                at = m.end()
                if not (m.group("line") or m.group("block")) and SIGNS.search(m.group()):
                    strings.append(m)
            code.append(text[at:])
            spans = list(test_spans("".join(code)))
            for m in strings:
                if any(a <= m.start() <= b for a, b in spans):
                    continue
                n = text.count("\n", 0, m.start() + SIGNS.search(m.group()).start())
                if any("key-sign-ok: " in l for l in lines[max(0, n - 1) : n + 1]):
                    continue
                print(f"FAIL: {f.relative_to(ROOT)}:{n + 1}: a Mac key sign in {m.group()[:70]!r} (kit::key_label writes it for each platform)")
                found += 1
    print("check_key_signs: " + ("ok" if not found else f"{found} found"))
    return 1 if found else 0


sys.exit(main())
