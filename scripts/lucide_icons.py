#!/usr/bin/env python3
"""Regenerate the icon paths of `kit::ic` from a Lucide checkout.

    python3 -I scripts/lucide_icons.py <lucide icons dir> [--sheet FILE] [--check]

* Reads `<dir>/<name>.svg` for every constant in TABLE, flattens the shapes
  (path, circle, rect incl. rx/ry, line, polyline, polygon, ellipse) into one
  `d` string and rewrites the `pub const NAME: &str = "...";` lines inside
  `pub(crate) mod ic` of crates/log_nsh/src/kit.rs. Names and doc comments stay;
  each line ends in `// lucide: <name>` (or `// own` when TABLE says None).
* `--sheet FILE` also writes the static contact sheet (HTML, no app build).
* `--check` only verifies TABLE against kit.rs and the Lucide dir (no writes).

Pinned: lucide-static 1.94.0 (ISC), see crates/log_nsh/assets/ICONS.md.
Lucide icons are 24x24, stroke 2, round caps and joins: `kit::icon()` draws them so.
"""
import html
import re
import sys
from pathlib import Path
import xml.etree.ElementTree as ET

ROOT = Path(__file__).resolve().parent.parent
KIT = ROOT / "crates/log_nsh/src/kit.rs"

# registry constant -> lucide icon name (None: hand drawn, marked `// own`).
# Two constants may never end on the same Lucide icon (ticket 01's uniqueness test).
TABLE = {
    # Objects
    "SPACES": "layers",
    "FOLDER": "folder",
    "FILE": "file",
    "DEVICES": "server",
    "COMPUTER": "monitor",
    "STATIC": "archive",
    "AGENT": "sparkles",
    "ZIP": "file-archive",
    "GLOB": "asterisk",
    "INSTALL": "package",
    "BUG": "bug",
    "DROP_ICON": "file-down",
    # Connection kinds
    "SSH": "key-round",
    "ADB": "smartphone",
    "SERIAL": "cable",
    "TELNET": "square-terminal",
    "BROWSER": "globe",
    # Docks, panels and views
    "COMMANDS": "list-video",
    "OPTIONS": "sliders-horizontal",
    "PALETTE": "text-search",
    "SCOPE": "scan",
    "HIGHLIGHTS": "highlighter",
    "FILTER": "funnel",
    "COLUMNS": "columns-3",
    "RIGHT_DOCK": "panel-right",
    "FILES_DOCK": "panel-right-open",
    "COMPARE": "git-compare",
    "BOTTOM_VIEW": "panel-bottom",
    "TERMINAL": "terminal",
    "SHELL_HERE": "folder-input",
    "FOLLOW_CWD": "folder-sync",
    "PRETTY_ICON": "braces",
    "SPLIT_ICON": "square-split-horizontal",
    "DOCK_ICON": "app-window",
    "PLACE_ICON": "move",
    "KEYBOARD": "keyboard",
    # Actions
    "PIN": "pin",
    "PEN": "pencil",
    "GEAR": "settings",
    "SEARCH": "search",
    "PLUS": "plus",
    "CLOSE": "x",
    "COPY": "copy",
    "CHECK": "check",
    "DELETE": "trash-2",
    "REFRESH": "refresh-cw",
    "NEW_FOLDER": "folder-plus",
    "NEW_FILE": "file-plus",
    "WIFI": "wifi",
    "LINK": "link",
    "EXPORT_ICON": "file-output",
    "UPLOAD": "upload",
    "DOWNLOAD": "download",
    "TRANSFERS": "arrow-down-up",
    "EYE": "eye",
    "HIDDEN": "file-minus",
    "HIDE": "eye-off",
    "DOTS": "ellipsis",
    "GRIP": "grip-vertical",
    # Navigation and state
    "UP": "arrow-up",
    "NAV_BACK": "arrow-left",
    "NAV_FORWARD": "arrow-right",
    "HOME": "house",
    "CHEV_DOWN": "chevron-down",
    "CHEV_RIGHT": "chevron-right",
    "CLOCK": "clock",
    "HISTORY": "history",
    # Live strips
    "PLAY": "play",
    "PAUSE": "pause",
    "CLEAR": "eraser",
    "TOP": "arrow-up-to-line",
    "LOAD_MORE": "chevrons-up",
    "BREAK": "separator-horizontal",
    "RESULT": "scroll-text",
    "LOST": "unlink",
}

SVG = "{http://www.w3.org/2000/svg}"


def num(v):
    s = f"{float(v):.4f}".rstrip("0").rstrip(".")
    return "0" if s in ("", "-0") else s


def flatten(svg_file):
    """One `d` string for every shape of a Lucide svg."""
    parts = []
    for el in ET.parse(svg_file).getroot():
        tag = el.tag.replace(SVG, "")
        a = el.attrib
        f = lambda k, d=0: float(a.get(k, d))
        if tag == "path":
            parts.append(a["d"].strip())
        elif tag == "circle":
            cx, cy, r = f("cx"), f("cy"), f("r")
            parts.append(ellipse(cx, cy, r, r))
        elif tag == "ellipse":
            parts.append(ellipse(f("cx"), f("cy"), f("rx"), f("ry")))
        elif tag == "line":
            parts.append(f"M{num(f('x1'))} {num(f('y1'))}L{num(f('x2'))} {num(f('y2'))}")
        elif tag in ("polyline", "polygon"):
            pts = [float(x) for x in re.split(r"[\s,]+", a["points"].strip())]
            xy = [f"{num(pts[i])} {num(pts[i + 1])}" for i in range(0, len(pts), 2)]
            parts.append("M" + "L".join(xy) + ("z" if tag == "polygon" else ""))
        elif tag == "rect":
            x, y, w, h = f("x"), f("y"), f("width"), f("height")
            rx = f("rx", a.get("ry", 0))
            ry = f("ry", rx)
            rx, ry = min(rx, w / 2), min(ry, h / 2)
            if rx == 0 and ry == 0:
                parts.append(f"M{num(x)} {num(y)}h{num(w)}v{num(h)}h{num(-w)}z")
            else:
                arc = lambda dx, dy: f"a{num(rx)} {num(ry)} 0 0 1 {num(dx)} {num(dy)}"
                parts.append(
                    f"M{num(x + rx)} {num(y)}h{num(w - 2 * rx)}{arc(rx, ry)}v{num(h - 2 * ry)}"
                    f"{arc(-rx, ry)}h{num(-(w - 2 * rx))}{arc(-rx, -ry)}v{num(-(h - 2 * ry))}{arc(rx, -ry)}z"
                )
        else:
            raise SystemExit(f"{svg_file.name}: unhandled element <{tag}>")
    # A path that starts with a relative `m` is absolute only as the first of a
    # `d`; after another subpath it would offset from its end point. Anchor it.
    parts = [("M0 0" + x if i and x[:1] == "m" else x) for i, x in enumerate(parts)]
    return " ".join(parts)


def ellipse(cx, cy, rx, ry):
    return (
        f"M{num(cx - rx)} {num(cy)}a{num(rx)} {num(ry)} 0 1 0 {num(2 * rx)} 0"
        f"a{num(rx)} {num(ry)} 0 1 0 {num(-2 * rx)} 0z"
    )


CONST = re.compile(r'^(\s*)pub const ([A-Z_]+): &str = "([^"]*)";(\s*//.*)?$')


def ic_body(src):
    a = src.index("pub(crate) mod ic {")
    return a, a + src[a:].index("\n}\n")


def main():
    args = sys.argv[1:]
    check = "--check" in args
    sheet = None
    if "--sheet" in args:
        sheet = Path(args[args.index("--sheet") + 1])
    pos = [x for i, x in enumerate(args) if not x.startswith("--") and (i == 0 or args[i - 1] != "--sheet")]
    if not pos:
        raise SystemExit(__doc__)
    icons = Path(pos[0])

    src = KIT.read_text()
    a, b = ic_body(src)
    names = [m.group(2) for l in src[a:b].splitlines() if (m := CONST.match(l))]
    missing = [n for n in names if n not in TABLE]
    extra = [n for n in TABLE if n not in names]
    if missing or extra:
        raise SystemExit(f"table and kit.rs differ: not in table {missing}, not in kit.rs {extra}")
    used = [v for v in TABLE.values() if v]
    dup = sorted({v for v in used if used.count(v) > 1})
    if dup:
        raise SystemExit(f"two constants on one Lucide icon: {dup}")

    paths = {}
    for n, lname in TABLE.items():
        if lname:
            f = icons / f"{lname}.svg"
            if not f.exists():
                raise SystemExit(f"{n}: lucide icon {lname!r} not found in {icons}")
            paths[n] = flatten(f)
    same = {}
    for n, d in paths.items():
        same.setdefault(d, []).append(n)
    clash = [v for v in same.values() if len(v) > 1]
    if clash:
        raise SystemExit(f"same path: {clash}")
    if check:
        print(f"ok: {len(TABLE)} icons")
        return

    out = []
    groups = []  # (group title, [names])
    for l in src[a:b].splitlines():
        m = CONST.match(l)
        if m:
            n = m.group(2)
            note = f"lucide: {TABLE[n]}" if TABLE[n] else "own"
            d = paths.get(n, m.group(3))
            out.append(f'{m.group(1)}pub const {n}: &str = "{d}"; // {note}')
            groups[-1][1].append(n)
        else:
            out.append(l)
            g = re.match(r"\s*// ── (.*) ──", l)
            if g:
                groups.append((g.group(1), []))
    KIT.write_text(src[:a] + "\n".join(out) + src[b:])
    print(f"wrote {len(paths)} icons to {KIT.relative_to(ROOT)}")

    if sheet:
        sheet.parent.mkdir(parents=True, exist_ok=True)
        sheet.write_text(contact_sheet(groups, paths))
        print(f"wrote {sheet}")


def contact_sheet(groups, paths):
    def svg(d, px):
        return (
            f'<svg width="{px}" height="{px}" viewBox="0 0 24 24" fill="none" stroke="currentColor" '
            f'stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="{d}"/></svg>'
        )

    rows = []
    for title, names in groups:
        rows.append(f"<h2>{html.escape(title)}</h2><table>")
        for n in names:
            d = paths.get(n, "")
            cells = "".join(
                f'<td class="{theme}">' + "".join(svg(d, px) for px in (10, 12, 14, 16)) + "</td>"
                for theme in ("light", "dark")
            )
            rows.append(f"<tr><th>{n}</th><td class=\"l\">{html.escape(TABLE[n] or 'own')}</td>{cells}</tr>")
        rows.append("</table>")
    return f"""<!doctype html><meta charset="utf-8"><title>Icon contact sheet</title>
<style>
body{{font:13px system-ui;margin:24px;background:#f4f4f5;color:#222}}
h1{{font-size:18px}} h2{{font-size:14px;margin:22px 0 6px}}
table{{border-collapse:collapse}} th{{text-align:left;font:12px ui-monospace,monospace;padding:2px 14px 2px 0;width:130px}}
td{{padding:6px 14px}} td.l{{color:#666;font:12px ui-monospace,monospace;width:190px;padding:2px}}
td.light{{background:#fff;color:#1f2328}} td.dark{{background:#1b1d21;color:#d4d7dc}}
svg{{margin-right:14px;vertical-align:middle}}
</style>
<h1>Icons (Lucide {len(paths)}), at 10 / 12 / 14 / 16 px, light and dark</h1>
<p>Generated by scripts/lucide_icons.py; stroke 2 in a 24 box, round caps and joins, as kit::icon() draws them.</p>
{''.join(rows)}"""


if __name__ == "__main__":
    main()
