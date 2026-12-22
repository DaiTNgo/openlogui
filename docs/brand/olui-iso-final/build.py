import math
# ---- proportion system (all relative to tile side S) ----
S      = 29.4            # tile side, fits 108 wide in a 120 box
GAP    = 0.10*S          # gap between tiles
TH     = 0.20*S          # slab thickness
XH     = 0.46*S          # x-height (outer)
ASC    = 0.74*S          # ascender (outer)
SW     = 0.13*S         # stroke
R      = (XH-SW)/2       # bowl radius (centerline)
DOT    = SW*0.65         # i-dot radius
def glyphs():
    sw=SW; xh=XH; A=ASC; r=R
    g={}
    g['o']=(f'<circle cx="{xh/2:.2f}" cy="{-xh/2:.2f}" r="{r:.2f}"', (0,-xh,xh,0))
    g['u']=(f'<path d="M{sw/2:.2f} {-xh:.2f}V{-(sw/2+r):.2f}A{r:.2f} {r:.2f} 0 0 0 {xh-sw/2:.2f} {-(sw/2+r):.2f}M{xh-sw/2:.2f} {-xh:.2f}V0"', (0,-xh,xh,0))
    foot=sw/2+r*1.45
    g['l']=(f'<path d="M{sw/2:.2f} {-A:.2f}V{-(sw/2+r):.2f}A{r:.2f} {r:.2f} 0 0 0 {sw/2+r:.2f} {-sw/2:.2f}H{foot:.2f}"', (0,-A,foot,0))
    gap=A-xh-2*DOT
    g['i']=(f'<path d="M{sw/2:.2f} {-xh:.2f}V0"', (0,-A,max(sw,2*DOT),0), (sw/2, -(xh+gap+DOT)))
    return g
G=glyphs()
def glyph_svg(ch,col,dotcol=None):
    d=G[ch]; bx=d[1]; cx=(bx[0]+bx[2])/2; cy=(bx[1]+bx[3])/2
    if ch=='o': el=d[0]+f' fill="none" stroke="{col}" stroke-width="{SW:.2f}"/>'
    elif ch=='i':
        px,py=d[2]; el=d[0]+f' fill="none" stroke="{col}" stroke-width="{SW:.2f}"/><circle cx="{px:.2f}" cy="{py:.2f}" r="{DOT:.2f}" fill="{dotcol or col}"/>'
    else: el=d[0]+f' fill="none" stroke="{col}" stroke-width="{SW:.2f}" stroke-linejoin="round"/>'
    return f'<g transform="translate({-cx:.2f} {-cy:.2f})">{el}</g>'
def tile(cx,cy,ch,top,sl,sr,gcol,dotcol=None):
    h=S*0.5; w=S*math.sqrt(3)/2
    pts=lambda *p:' '.join(f'{x:.2f},{y:.2f}' for x,y in p)
    left=f'<polygon points="{pts((cx-w,cy),(cx,cy+h),(cx,cy+h+TH),(cx-w,cy+TH))}" fill="{sl}"/>'
    right=f'<polygon points="{pts((cx,cy+h),(cx+w,cy),(cx+w,cy+TH),(cx,cy+h+TH))}" fill="{sr}"/>'
    face=f'<polygon points="{pts((cx,cy-h),(cx+w,cy),(cx,cy+h),(cx-w,cy))}" fill="{top}"/>'
    # tile local frame: x -> down-right, y -> down-left (true isometric)
    k=math.sqrt(3)/2
    gl=f'<g transform="translate({cx:.2f} {cy:.2f}) matrix({k:.4f} 0.5 {-k:.4f} 0.5 0 0)">{glyph_svg(ch,gcol,dotcol)}</g>'
    return left+right+face+gl
def mark(scheme, ox=60, oy=None):
    step=S+GAP; sx=step*math.sqrt(3)/2; sy=step*0.5
    H=(step+S)+TH; top=(120-H)/2
    cy0=top+S*0.5 if oy is None else oy
    pos={'o':(ox,cy0),'u':(ox-sx,cy0+sy),'l':(ox+sx,cy0+sy),'i':(ox,cy0+2*sy)}
    out=''
    for ch in ('o','u','l','i'):  # back to front
        x,y=pos[ch]; out+=tile(x,y,ch,*scheme[ch])
    return out
def doc(inner,bg=None,size=120):
    b=f'<rect width="120" height="120" rx="26" fill="{bg}"/>' if bg else ''
    return f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 120 120" width="{size}" height="{size}">{b}{inner}</svg>\n'
W="#ffffff"
color={ 'o':("#475569","#1e293b","#0f172a",W),'l':("#475569","#1e293b","#0f172a",W),
        'u':("#0d9488","#0f766e","#115e59",W),'i':("#0d9488","#0f766e","#115e59",W,"#99f6e4")}
dark={ 'o':("#64748b","#334155","#1e293b","#f8fafc"),'l':("#64748b","#334155","#1e293b","#f8fafc"),
       'u':("#14b8a6","#0d9488","#0f766e","#0f172a"),'i':("#14b8a6","#0d9488","#0f766e","#0f172a","#f8fafc")}
mono={k:("#0f172a","#475569","#1e293b","#ffffff") for k in 'olui'}
files={'icon.svg':doc(mark(color)),'icon-app.svg':doc(mark(dark),"#0f172a"),'icon-mono.svg':doc(mark(mono))}
for n,c in files.items(): open(n,'w').write(c)
sizes=''.join(f'<div class="c"><img src="icon.svg" width="{s}" height="{s}"><span>{s}</span></div>' for s in (16,24,32,48,64,128))
html=f'''<!doctype html><meta charset=utf-8><title>olui iso final</title><style>body{{font:14px system-ui;background:#e2e8f0;margin:24px;color:#334155}}section{{background:#fff;border-radius:12px;padding:24px;margin-bottom:16px}}.row{{display:flex;gap:28px;align-items:flex-end;flex-wrap:wrap}}.c{{text-align:center}}.c span{{display:block;margin-top:6px;font-size:12px;color:#64748b}}h3{{margin:0 0 14px}}table td{{padding:2px 18px 2px 0}}</style>
<section><h3>Biểu tượng</h3><div class="row"><div class="c"><img src="icon.svg" width="240" height="240"><span>icon.svg</span></div><div class="c"><img src="icon-app.svg" width="240" height="240"><span>icon-app.svg</span></div><div class="c"><img src="icon-mono.svg" width="240" height="240"><span>icon-mono.svg</span></div></div></section>
<section><h3>Các cỡ</h3><div class="row">{sizes}</div></section>
<section><h3>Hệ tỉ lệ (theo cạnh ô S)</h3><table><tr><td>Góc chiếu</td><td>isometric thật, 30° (rộng : cao = √3 : 1)</td></tr><tr><td>Khe giữa các ô</td><td>0,10 S, đều theo cả hai trục</td></tr><tr><td>Độ dày tấm</td><td>0,20 S</td></tr><tr><td>Chiều cao chữ thường (x)</td><td>0,46 S</td></tr><tr><td>Chiều cao nét sổ (l, chấm i)</td><td>0,74 S</td></tr><tr><td>Độ dày nét</td><td>0,13 S</td></tr><tr><td>Chấm i</td><td>bán kính 0,65 nét, đỉnh chấm bằng đỉnh l</td></tr><tr><td>Căn chữ</td><td>căn theo khung bao của từng chữ, ở giữa mặt ô</td></tr><tr><td>Căn biểu tượng</td><td>rộng 108/120, căn giữa theo cả hai chiều</td></tr></table></section>'''
open('index.html','w').write(html)
