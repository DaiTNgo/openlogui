"""OLUI final mark. Reproduces the lab engine (vol 8) with: Mono Tech, Iso Plane, Tinted, Light weight, Ref Teal, lowercase."""
COS30, SIN30 = 0.866025, 0.5
T, G, H = 14.0, 2.1, 4.6
S = T + G
OX, OY = 32, 14.4
WS = 0.80                       # Mảnh (light)
PAL = dict(slateTop='#435061', slateLeft='#1f2833', slateRight='#2a3645',
           accentTop='#00897b', accentLeft='#005b52', accentRight='#007065', glyph='#ffffff')

def f(n):
    s = f'{round(n, 2):.2f}'.rstrip('0').rstrip('.')
    return '0' if s in ('-0', '') else s

def glyph(ch, color):
    sw = f(12.2 * WS)
    s = f'fill="none" stroke="{color}" stroke-width="{sw}" stroke-linecap="square" stroke-linejoin="round"'
    if ch == 'o': return f'<rect x="23" y="21" width="54" height="58" rx="18" {s}/>'
    if ch == 'l': return f'<path d="M31 22 H49 V78 M29 78 H71" {s}/>'
    if ch == 'u': return f'<path d="M24 28 V64 Q24 78 39 78 H60 Q75 78 75 64 V28 M75 62 V78" {s}/>'
    d = 13.5 * (0.9 + (WS - 1) * 0.45)
    return f'<rect x="{f(50 - d / 2)}" y="14" width="{f(d)}" height="{f(d)}" fill="{color}"/><path d="M33 41 H50 V78 M29 78 H71" {s}/>'

def mark(mono=False):
    cells = [(0, 0, 'o', False), (1, 0, 'l', False), (0, 1, 'u', True), (1, 1, 'i', True)]
    out = []
    for gx, gy, ch, acc in cells:
        ox = OX + (gx - gy) * S * COS30
        oy = OY + (gx + gy) * S * SIN30
        top, right, bot, left = (ox, oy), (ox + T * COS30, oy + T * SIN30), (ox, oy + T), (ox - T * COS30, oy + T * SIN30)
        P = lambda *p: ' '.join(f'{f(x)},{f(y)}' for x, y in p)
        topP = P(top, right, bot, left)
        leftP = P(left, bot, (bot[0], bot[1] + H), (left[0], left[1] + H))
        rightP = P(bot, right, (right[0], right[1] + H), (bot[0], bot[1] + H))
        if mono:
            out.append(f'  <polygon points="{leftP}" fill="currentColor" fill-opacity="0.32"/>')
            out.append(f'  <polygon points="{rightP}" fill="currentColor" fill-opacity="0.20"/>')
            out.append(f'  <polygon points="{topP}" fill="none" stroke="currentColor" stroke-width="1.05" stroke-linejoin="round"/>')
            gcol = 'currentColor'
        else:
            k = 'accent' if acc else 'slate'
            out.append(f'  <polygon points="{leftP}" fill="{PAL[k+"Left"]}"/>')
            out.append(f'  <polygon points="{rightP}" fill="{PAL[k+"Right"]}"/>')
            out.append(f'  <polygon points="{topP}" fill="{PAL[k+"Top"]}"/>')
            out.append(f'  <polyline points="{f(left[0])},{f(left[1])} {f(top[0])},{f(top[1])} {f(right[0])},{f(right[1])}" fill="none" stroke="#ffffff" stroke-opacity="0.22" stroke-width="0.45"/>')
            gcol = PAL['glyph']
        a = 0.01 * T * COS30; b = 0.01 * T * SIN30
        out.append(f'  <g transform="matrix({f(a)} {f(b)} {f(-a)} {f(b)} {f(ox)} {f(oy)})">{glyph(ch, gcol)}</g>')
    return '\n'.join(out)

def svg(body, size=256, extra=''):
    return f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64" width="{size}" height="{size}" fill="none"{extra}>\n{body}\n</svg>\n'

open('olui.svg', 'w').write(svg(mark()))
open('olui-mono.svg', 'w').write(svg(mark(True)))
# app icon: mark on a dark rounded square (added; not part of the lab engine)
app = f'  <rect width="64" height="64" rx="14" fill="#10161d"/>\n  <g transform="translate(6.4 6.4) scale(0.8)">\n{mark()}\n  </g>'
open('olui-app.svg', 'w').write(svg(app))

sizes = ''.join(f'<div class="c"><img src="olui.svg" width="{s}" height="{s}"><span>{s}</span></div>' for s in (16, 24, 32, 48, 64, 128))
sizes_dark = ''.join(f'<div class="c"><img src="olui.svg" width="{s}" height="{s}"><span>{s}</span></div>' for s in (16, 24, 32, 48, 64, 128))
html = f'''<!doctype html><meta charset=utf-8><title>OLUI final</title><style>
body{{font:14px system-ui;background:#e2e8f0;margin:24px;color:#334155}}section{{background:#fff;border-radius:12px;padding:24px;margin-bottom:16px}}
section.d{{background:#10161d;color:#cbd5e1}}.row{{display:flex;gap:28px;align-items:flex-end;flex-wrap:wrap}}.c{{text-align:center}}.c span{{display:block;margin-top:6px;font-size:12px;opacity:.7}}h3{{margin:0 0 14px}}code{{background:#0001;padding:1px 5px;border-radius:4px}}</style>
<section><h3>Bản chốt: Mono Tech · Iso Plane · Tinted · Mảnh · Ref Teal</h3><div class="row">
<div class="c"><img src="olui.svg" width="256" height="256"><span>olui.svg</span></div>
<div class="c"><img src="olui-app.svg" width="256" height="256"><span>olui-app.svg</span></div>
<div class="c" style="color:#0f172a"><img src="olui-mono.svg" width="256" height="256" style="color:#0f172a"><span>olui-mono.svg (currentColor)</span></div></div></section>
<section><h3>Các cỡ, nền sáng</h3><div class="row">{sizes}</div></section>
<section class="d"><h3>Các cỡ, nền tối</h3><div class="row">{sizes_dark}</div></section>
<section><h3>Thông số</h3><p>T=14 · G=2.1 · H=4.6 · viewBox 64×64 · độ dày nét chữ 12,2 × 0,80 = 9,76 (trên lưới chữ 100) · đỉnh slate <code>#435061</code>, đỉnh accent <code>#00897b</code>, sườn tinted <code>#005b52</code>/<code>#007065</code>.</p></section>'''
open('index.html', 'w').write(html)
