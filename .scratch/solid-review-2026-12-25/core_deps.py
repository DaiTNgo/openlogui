import re,os,collections
root='crates/log_core/src'
E=collections.defaultdict(set)
def mod(p):
    r=os.path.relpath(p,root); s=r.split('/')[0]; return s[:-3] if s.endswith('.rs') else s
for d,_,fs in os.walk(root):
    for f in fs:
        if not f.endswith('.rs') or 'test' in f or f in('lib.rs','fake.rs'): continue
        p=os.path.join(d,f); t=open(p).read().split('#[cfg(test)]\nmod ')[0]
        t=re.sub(r'//.*','',t); m=mod(p)
        for x in re.findall(r'crate::(\w+)',t): 
            if x!=m: E[m].add((x,os.path.relpath(p,root)))
        for g in re.findall(r'crate::\{(.*?)\};',t,re.S):
            g=re.sub(r'\{[^{}]*\}','',g)
            for x in re.findall(r'(?:^|,)\s*(\w+)',g):
                if x!=m:E[m].add((x,os.path.relpath(p,root)))
G={a:{b for b,_ in s} for a,s in E.items()}
idx={};low={};st=[];on=set();out=[];c=[0]
import sys; sys.setrecursionlimit(9999)
def dfs(v):
    idx[v]=low[v]=c[0];c[0]+=1;st.append(v);on.add(v)
    for w in G.get(v,()):
        if w not in idx: dfs(w);low[v]=min(low[v],low[w])
        elif w in on: low[v]=min(low[v],idx[w])
    if low[v]==idx[v]:
        s=[]
        while 1:
            w=st.pop();on.discard(w);s.append(w)
            if w==v:break
        if len(s)>1: out.append(s)
for v in list(G): dfs(v)
for s in out:
    print('SCC',len(s),sorted(s))
    for a in s:
        for b,f in sorted(E[a]):
            if b in s: print('  ',a,'->',b,f)
