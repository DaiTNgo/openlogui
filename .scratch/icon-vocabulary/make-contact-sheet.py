#!/usr/bin/env python3
"""Contact sheet of kit::ic. Reads `Lucide::X` names from kit.rs and the matching
kebab-case svg of a Lucide checkout (1.94 here; the app's crate is 1.43, shapes of
the names used are the same, DELETE=trash-2 and HISTORY=history are renamed there).

python3 -I .scratch/icon-vocabulary/make-contact-sheet.py <lucide icons dir> <kit.rs> <out.html>
"""
import html, re, sys
import xml.etree.ElementTree as ET
from pathlib import Path

icons, kit, out = map(Path, sys.argv[1:4])
RENAMED = {"trash": "trash-2", "rotate-ccw-clock": "history"}  # 1.43 name -> 1.94 name
def kebab(p): return re.sub(r"(?<=[a-z])(?=[A-Z0-9])|(?<=[0-9])(?=[A-Z])", "-", p).lower()
src = kit.read_text(); a = src.index("pub(crate) mod ic {"); body = src[a:a + src[a:].index("\n}\n")]
NS = "{http://www.w3.org/2000/svg}"
def inner(f):
    root = ET.parse(f).getroot()
    return "".join(ET.tostring(e, encoding="unicode").replace("ns0:", "").replace(' xmlns:ns0="http://www.w3.org/2000/svg"', "") for e in root)
groups = []
for l in body.splitlines():
    g = re.match(r"\s*// ── (.*) ──", l)
    if g: groups.append((g.group(1), [])); continue
    m = re.match(r"\s*pub const (\w+): &str = Lucide::(\w+)\.data_uri\(\);", l)
    if m:
        k = kebab(m.group(2)); k = RENAMED.get(k, k)
        groups[-1][1].append((m.group(1), k, inner(icons / f"{k}.svg")))
def svg(c, px):
    return f'<svg width="{px}" height="{px}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">{c}</svg>'
rows = []
for t, items in groups:
    rows.append(f"<h2>{html.escape(t)}</h2><table>")
    for n, k, c in items:
        cells = "".join(f'<td class="{th}">' + "".join(svg(c, px) for px in (10, 12, 14, 16)) + "</td>" for th in ("light", "dark"))
        rows.append(f'<tr><th>{n}</th><td class="l">{k}</td>{cells}</tr>')
    rows.append("</table>")
out.write_text(f"""<!doctype html><meta charset="utf-8"><title>Icon contact sheet</title>
<style>body{{font:13px system-ui;margin:24px;background:#f4f4f5;color:#222}}h1{{font-size:18px}}h2{{font-size:14px;margin:22px 0 6px}}
table{{border-collapse:collapse}}th{{text-align:left;font:12px ui-monospace,monospace;padding:2px 14px 2px 0;width:130px}}
td{{padding:6px 14px}}td.l{{color:#666;font:12px ui-monospace,monospace;width:190px;padding:2px}}
td.light{{background:#fff;color:#1f2328}}td.dark{{background:#1b1d21;color:#d4d7dc}}svg{{margin-right:14px;vertical-align:middle}}</style>
<h1>kit::ic (nsh-icon-lucide) at 10 / 12 / 14 / 16 px, light and dark</h1>
<p>Stroke 2 in a 24 box, round caps and joins, as the crate's icons draw. Shapes from lucide-static 1.94.0 by the same names.</p>
{''.join(rows)}""")
