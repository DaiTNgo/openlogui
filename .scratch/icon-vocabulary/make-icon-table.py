#!/usr/bin/env python3
"""Review table of the app's icons: group, meaning, Lucide::Name, a drawing from the
exact `nsh-icon-lucide` crate the app builds with, and where it is used.

Reads the Icons section of CONTEXT.md and `Lucide::X` uses in crates/log_nsh/src.
Run from the repo root:
  python3 -I .scratch/icon-vocabulary/make-icon-table.py <nsh-icon-lucide src/icons.rs>
Writes .scratch/icon-vocabulary/icon-table.html and icon-table.md.
"""
import re, sys, html, collections, pathlib, urllib.parse

root = pathlib.Path(".")
icons_rs = pathlib.Path(sys.argv[1]).read_text()
uri = dict(re.findall(r'pub const (\w+): Icon = Icon::new\("[^"]*", "(data:[^"]*)"\)', icons_rs))

ctx = (root / "CONTEXT.md").read_text()
sec = ctx[ctx.index("### Icons"):]
sec = sec[:sec.index("\n## ")]
rows = []  # (group, meaning, name)
for line in sec.splitlines():
    m = re.match(r"- \*\*(.+?)\*\*: (.*)", line)
    if not m:
        continue
    group = m.group(1)
    for part in m.group(2).split("; "):
        for mm in re.finditer(r"(.+?) → `Lucide::(\w+)`(?: and `Lucide::(\w+)`)?", part):
            pass
        found = re.findall(r"`Lucide::(\w+)`", part)
        meaning = re.split(r" → ", part)[0].strip(" .")
        for n in found:
            rows.append((group, meaning, n))

uses = collections.defaultdict(lambda: collections.Counter())
for f in sorted((root / "crates/log_nsh/src").rglob("*.rs")):
    for line in f.read_text().splitlines():
        if line.lstrip().startswith("//"):
            continue
        for n in re.findall(r"Lucide::(\w+)", line):
            uses[n][str(f.relative_to("crates/log_nsh/src"))] += 1

def kebab(n):
    return re.sub(r"(?<=[a-z0-9])(?=[A-Z])", "-", n).lower()

missing = [r for r in rows if r[2] not in uri]
used_unlisted = sorted(set(uses) - {r[2] for r in rows})
out = ['<!doctype html><meta charset="utf-8"><title>Icon table</title><style>'
       'body{font:14px system-ui;margin:24px;background:#fff;color:#222}'
       'table{border-collapse:collapse}th,td{border:1px solid #ddd;padding:6px 10px;text-align:left;vertical-align:middle}'
       'th{background:#f4f4f4;position:sticky;top:0}tr.g td{background:#eef2f7;font-weight:600}'
       '.d{background:#1e1e1e;padding:4px 8px;display:inline-block;border-radius:4px;color:#ddd}'
       'img{vertical-align:middle;margin-right:6px}td:nth-child(3),td:nth-child(4){white-space:nowrap}code{font-size:12px}.n{color:#666;font-size:12px}'
       '</style><h1>Icons of the app</h1>'
       f'<p>{len(rows)} meanings, {len(set(r[2] for r in rows))} Lucide icons. Drawn from nsh-icon-lucide (the crate the app builds with), '
       'with <code>currentColor</code> as black on light and light on dark. Sizes: 10, 12, 14, 24 pt.</p>'
       '<table><tr><th>Meaning</th><th>Lucide::Name</th><th>Light</th><th>Dark</th><th>Used (sites)</th><th>Where</th></tr>']
md = ["| Group | Meaning | `Lucide::Name` | Sites | Files |", "| --- | --- | --- | ---: | --- |"]
last = None
def img(n, size, color):
    u = uri[n].replace("currentColor", color).replace("stroke='", "stroke='") 
    u = uri[n].replace("stroke='currentColor'", "stroke='" + urllib.parse.quote(color, safe="") + "'")
    return f'<img width="{size}" height="{size}" src="{html.escape(u, quote=True)}">'
for g, meaning, n in rows:
    if g != last:
        out.append(f'<tr class="g"><td colspan="6">{html.escape(g)}</td></tr>'); last = g
    c = uses.get(n, collections.Counter())
    total = sum(c.values())
    files = ", ".join(f"{k} ({v})" for k, v in c.most_common(4)) + (" …" if len(c) > 4 else "")
    if n in uri:
        light = "".join(img(n, s, "#222") for s in (10, 12, 14, 24))
        dark = '<span class="d">' + "".join(img(n, s, "#ddd") for s in (10, 12, 14, 24)) + "</span>"
    else:
        light = dark = "(not in crate)"
    out.append(f"<tr><td>{html.escape(meaning)}</td><td><code>Lucide::{n}</code><div class=n>{kebab(n)}</div></td>"
               f"<td>{light}</td><td>{dark}</td><td>{total}</td><td class=n>{html.escape(files)}</td></tr>")
    md.append(f"| {g} | {meaning} | `Lucide::{n}` | {total} | {files} |")
out.append("</table>")
if used_unlisted or missing:
    out.append(f"<p>Used but not listed: {used_unlisted}. Listed but not in the crate: {[m[2] for m in missing]}.</p>")
pathlib.Path(".scratch/icon-vocabulary/icon-table.html").write_text("\n".join(out))
pathlib.Path(".scratch/icon-vocabulary/icon-table.md").write_text("\n".join(md) + "\n")
print(len(rows), "rows;", "unlisted:", used_unlisted, "missing:", [m[2] for m in missing])
