# /// script
# requires-python = ">=3.11"
# dependencies = ["numpy", "pillow", "playwright"]
# ///
"""Cuts the Ledge Saints into transparent webp layers.

    uv run tools/build_layers.py    # uses the installed Chrome

Names: s-back{skin}, -wear-{name}, -splat, -head{skin}-{acid}, -hat-{name} and
-halo{n}. Skin 5 is melted.
"""
import saints,os
from ink import *
from playwright.sync_api import sync_playwright
from PIL import Image
import io
OUT=os.path.join(os.path.dirname(os.path.abspath(__file__)),'..','layers','')
_svg=Cv.svg
def keep(s): Cv.last=s; return _svg(s)
Cv.svg=keep
mark=lambda t:(lambda c,*a:c.o.append(t))
WEAR,HATS=dict(saints.WEAR),dict(saints.HATS)
saints.WEAR['camo']=mark('<!--W-->')
jobs=[]
def out(name,defs,items):
    jobs.append((name,'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1000 1000" width="900" height="900"><defs>'+''.join(defs)+'</defs>'+''.join(items)+'</svg>'))
def direct(name,fn,*a):
    c=Cv(7,'#000000'); fn(c,*a,c.r); out(name,c.defs,c.o[1:])
def cut(c): return c.defs,c.o[1:]
B=[(60,1040,1),(85,900),(160,790),(290,725),(430,700),(640,700),(790,745),(900,840),(945,1040,1)]
# gargoyles
SK=['#8d8f94','#c9a77c','#5fa08c','#6d6672','#b98f86']; HO=['#d9cfb8','#efe6d0','#c98a4a','#d9cfb8','#4b4550']; MO=['match','gold','flower','match',None]
for i,h in enumerate([('#f7f3ea',True),('#f2b91d',False),('#c6ff1a',False)]):
    saints.saint(seed=5,bg='#000000',st='#888888',wear='camo',halo=h); c=Cv.last; out(f's-halo{i}',c.defs,c.o[1:3])
for i in range(6):
    for a in ((0,1) if i<5 else (2,)):
        j=i%5; saints.saint(seed=9+j,bg='#000000',st=SK[j],wear='camo',acid=a,horn=HO[j],mouth=MO[j],moss='#7d9440' if i==0 and a==0 else None,eye='red' if i==1 else 'bored')
        de,o=cut(Cv.last); k=o.index('<!--W-->')
        if a!=1: out(f's-back{i}',de,o[:k])
        out(f's-head{i}-{a}',de,o[k+1:])
for w in ('bomber','leather','bowling','hoodie3','camo'): direct(f's-wear-{w}',WEAR[w],B)
for h in ('beanie','captain','candles','shades'): direct(f's-hat-{h}',HATS[h])
c=Cv(3,'#000000')
for x,y,q,r in ((190,905,24,60),(800,880,30,90),(560,975,18,None)): splat(c,x,y,q,'#c6ff1a',r)
out('s-splat',c.defs,c.o[1:])
with sync_playwright() as p:
    b=p.chromium.launch(channel=os.environ.get('BROWSER_CHANNEL','chrome')); pg=b.new_page(viewport={'width':900,'height':900})
    for n,s in jobs:
        pg.set_content('<style>body{margin:0;background:transparent}svg{display:block}</style>'+s)
        Image.open(io.BytesIO(pg.screenshot(omit_background=True))).save(OUT+n+'.webp',quality=86,method=4)
    b.close()
print(len(jobs),sum(os.path.getsize(OUT+f) for f in os.listdir(OUT))//1024,'KB')
