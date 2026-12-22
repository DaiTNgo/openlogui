import re,glob,collections,sys
# every kit builder
names=set()
for f in glob.glob('kit/*.rs'):
    names|=set(re.findall(r'^pub(?:\(crate\))? fn ([a-z_]+)',open(f).read(),re.M))
names-=set('ui mono icon spacer sans px dot no_ground tip tip_live tip_wrapped tip_bubble key_label'.split())
STY=re.compile(r'^(h|w|size|min_w|min_h|max_w|max_h|p[xytblr]?(_\w+)?|m[xytblr]?(_\w+)?|gap(_\w+)?|rounded(_\w+)?|bg|border(_\w+)?|text_(xs|sm|lg|base|color|size)|font_\w+|line_height|opacity|hover|shadow\w*|flex_1|flex_none|flex_shrink_0|self_\w+|w_full|h_full|size_full|icon_size|icon_color|box_size|width|items_\w+|justify_\w+)$')
def group(s,i):
    d=0
    while i<len(s):
        c=s[i]
        if c=='"':
            i+=1
            while i<len(s) and s[i]!='"': i+=2 if s[i]=='\\' else 1
        elif c in '([{': d+=1
        elif c in ')]}':
            d-=1
            if d==0: return i+1
        i+=1
    return i
out=collections.defaultdict(list); tally=collections.Counter()
for f in sorted(glob.glob('**/*.rs',recursive=True)):
    if f.startswith('kit/') or 'tests' in f: continue
    s=open(f).read()
    for m in re.finditer(r'(?<![\w.])(?:crate::kit::(?:\w+::)*)?([a-z_]+)\(',s):
        n=m[1]
        if n not in names or s[max(0,m.start()-3):m.start()]=='fn ': continue
        i=group(s,m.end()-1); hit=[]
        while True:
            k=re.match(r'\s*(?://[^\n]*\n\s*)*\.([a-z_0-9]+)(?:::<[^>]*>)?\(',s[i:])
            if not k: break
            a=i+k.end()-1; j=group(s,a)
            if STY.match(k[1]): hit.append('.'+k[1]+re.sub(r'\s+',' ',s[a:j])[:60])
            i=j
        if hit: out[f].append((s.count('\n',0,m.start())+1,n,hit)); tally.update((n,h.split('(')[0]) for h in hit)
for f in out:
    for l,n,h in out[f]: print(f'{f}:{l} {n} '+' '.join(h))
print('TOTAL',sum(map(len,out.values())),file=sys.stderr)
for (n,h),c in tally.most_common(70): print(c,n,h,file=sys.stderr)
print(collections.Counter({k.split('/')[0]:0 for k in out})and sorted(((sum(len(v) for g,v in out.items() if g.split('/')[0]==d),d) for d in {k.split('/')[0] for k in out}),reverse=True),file=sys.stderr)
