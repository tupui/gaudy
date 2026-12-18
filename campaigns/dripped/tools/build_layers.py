# /// script
# requires-python = ">=3.11"
# dependencies = ["numpy", "pillow", "playwright"]
# ///
"""Cuts the three crews into the transparent webp layers demo.html stacks.

    uv run tools/build_layers.py    # uses the installed Chrome
    uv run tools/lay_out.py         # then into art/, by crew and slot

Names: {crew}-back{skin}, -wear-{name}, -splat, -neck{skin} and -collar-{name}
(ibex only), -head{skin}-{acid}, -hat-{name}, and s-halo{n}. Skin 5 is melted.
"""
import ink,saints,feeders,hut,os
from ink import *
from playwright.sync_api import sync_playwright
from PIL import Image
import io
OUT=os.path.join(os.path.dirname(os.path.abspath(__file__)),'..','layers','')
_svg=Cv.svg
def keep(s): Cv.last=s; return _svg(s)
Cv.svg=keep
mark=lambda t:(lambda c,*a:c.o.append(t))
real={m:(dict(m.WEAR),dict(m.HATS)) for m in (saints,feeders,hut)}; NECK=dict(hut.NECK)
for m in (saints,feeders,hut): m.WEAR['camo']=mark('<!--W-->')
hut.NECK['camo']=mark('<!--N-->')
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
for w in ('bomber','leather','bowling','hoodie3','camo'): direct(f's-wear-{w}',real[saints][0][w],B)
for h in ('beanie','captain','candles','shades'): direct(f's-hat-{h}',real[saints][1][h])
# anglerfish
SK=['#8a5a78','#3f7f86','#c0603f','#a3a08f','#5b6b8c']; GL=['#fff36b','#ffd23f','#ff9bd2','#fff36b','#ffd23f']; LU=['bulb','star','lantern','bulb','bulb']; EX=['hook',None,None,'plaster','hook']; SP=[None,'#59a3a6','#e0d6b8',None,None]
for i in range(6):
    for a in ((0,1) if i<5 else (2,)):
        j=i%5; feeders.feeder(seed=21+j,bg='#000000',sk=SK[j],wear='camo',acid=a,glow=GL[j],lure=LU[j],extra=EX[j],spot=SP[j])
        de,o=cut(Cv.last); k=o.index('<!--W-->')
        if a!=1: out(f'f-back{i}',de,o[:k])
        out(f'f-head{i}-{a}',de,o[k+1:])
for w in ('oilskin','stripes','peacoat','aloha','camo'): direct(f'f-wear-{w}',real[feeders][0][w])
for h in ('patch','bucket','diver'): direct(f'f-hat-{h}',real[feeders][1][h])
# ibex
SK=['#a67c52','#e7e0d2','#6f6a6c','#c59a6b','#8a5440']; HO=['#a58b62','#b9ad8a','#a58b62','#8c7a5a','#a58b62']; CH=['edelweiss','straw','edelweiss',None,'straw']; XT=[None,None,'earring','earring',None]
for i in range(6):
    for a in ((0,1) if i<5 else (2,)):
        j=i%5; hut.ibex(seed=31+j,bg='#000000',fur=SK[j],wear='camo',acid=a,horn=HO[j],chew=CH[j],extra=XT[j],beard='#b9ae99' if i==1 else None)
        de,o=cut(Cv.last); k=o.index('<!--W-->'); n=o.index('<!--N-->')
        if a!=1: out(f'h-back{i}',de,o[:k]); out(f'h-neck{i}',de,o[k+1:n])
        out(f'h-head{i}-{a}',de,o[n+1:])
for w in ('jumper','puffer','rope','hoodie2','camo'):
    direct(f'h-wear-{w}',real[hut][0][w]); direct(f'h-collar-{w}',NECK[w])
for h in ('goggles','felt','headlamp'): direct(f'h-hat-{h}',real[hut][1][h])
for p,S in (('s',((190,905,24,60),(800,880,30,90),(560,975,18,None))),('f',((430,930,22,50),(760,880,24,80),(330,985,16,None))),('h',((200,920,26,60),(900,905,24,70),(560,975,18,None)))):
    c=Cv(3,'#000000'); [splat(c,x,y,q,'#c6ff1a',r) for x,y,q,r in S]; out(f'{p}-splat',c.defs,c.o[1:])
with sync_playwright() as p:
    b=p.chromium.launch(channel=os.environ.get('BROWSER_CHANNEL','chrome')); pg=b.new_page(viewport={'width':900,'height':900})
    for n,s in jobs:
        pg.set_content('<style>body{margin:0;background:transparent}svg{display:block}</style>'+s)
        Image.open(io.BytesIO(pg.screenshot(omit_background=True))).save(OUT+n+'.webp',quality=86,method=4)
    b.close()
print(len(jobs),sum(os.path.getsize(OUT+f) for f in os.listdir(OUT))//1024,'KB')
