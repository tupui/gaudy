"""Brush ink, flat shades, acid pours and splats, as SVG."""
import math, random
import numpy as np
INK='#14110f'
class Cv:
    def __init__(s,seed,bg):
        s.o=[];s.defs=[];s.n=0;s.r=random.Random(seed);s.bg=bg
        s.o.append(f'<rect width="1000" height="1000" fill="{bg}"/>')
    def svg(s):
        return ('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1000 1000" width="1000" height="1000"><defs>'
          +''.join(s.defs)+'</defs>'+''.join(s.o)+'</svg>')
def lighten(c,f):
    v=[int(c[i:i+2],16) for i in (1,3,5)]
    t=255 if f>0 else 0; f=abs(f)
    return '#%02x%02x%02x'%tuple(int(a+(t-a)*f) for a in v)
def _cr(P,closed,step=4):
    P=np.array(P,float); n=len(P)
    if n<3 and not closed:
        k=max(2,int(np.hypot(*(P[1]-P[0]))/step)); t=np.linspace(0,1,k+1)[:,None]; return P[0]*(1-t)+P[1]*t
    Q=np.vstack([P[-1],P,P[0],P[1]]) if closed else np.vstack([2*P[0]-P[1],P,2*P[-1]-P[-2]])
    out=[]
    for i in range(1,len(Q)-2):
        a,b,c,d=Q[i-1:i+3]
        t0=0;t1=t0+max(1e-3,np.hypot(*(b-a)))**.5;t2=t1+max(1e-3,np.hypot(*(c-b)))**.5;t3=t2+max(1e-3,np.hypot(*(d-c)))**.5
        k=max(2,int(np.hypot(*(c-b))/step)); t=np.linspace(t1,t2,k,endpoint=False)[:,None]
        A1=(t1-t)/(t1-t0)*a+(t-t0)/(t1-t0)*b;A2=(t2-t)/(t2-t1)*b+(t-t1)/(t2-t1)*c;A3=(t3-t)/(t3-t2)*c+(t-t2)/(t3-t2)*d
        B1=(t2-t)/(t2-t0)*A1+(t-t0)/(t2-t0)*A2;B2=(t3-t)/(t3-t1)*A2+(t-t1)/(t3-t1)*A3
        out.append((t2-t)/(t2-t1)*B1+(t-t1)/(t2-t1)*B2)
    if not closed: out.append(P[-1:])
    return np.vstack(out)
def curve(pts,closed=False):
    """points (x,y) smooth, (x,y,1) corner"""
    cs=[i for i,p in enumerate(pts) if len(p)>2]
    P=[(p[0],p[1]) for p in pts]
    if closed:
        if not cs: return _cr(P,True)
        P=P[cs[0]:]+P[:cs[0]]; cs=[c-cs[0] for c in cs]+[len(P)]; P=P+[P[0]]
    else: cs=sorted(set([0]+cs+[len(P)-1]))
    return np.vstack([_cr(P[a:b+1],False)[:-1] if i<len(cs)-2 or closed else _cr(P[a:b+1],False) for i,(a,b) in enumerate(zip(cs,cs[1:]))])
def d(poly,closed=True):
    return 'M'+'L'.join('%.1f %.1f'%(x,y) for x,y in poly)+('Z' if closed else '')
def _noise(r,n,period):
    k=max(2,int(n/period)+2); v=[r.uniform(-1,1) for _ in range(k)]
    x=np.linspace(0,k-1.001,n); i=x.astype(int); f=x-i; f=f*f*(3-2*f); v=np.array(v)
    return v[i]*(1-f)+v[np.minimum(i+1,k-1)]*f
def stroke(c,pts,w=12,taper=(1,1),closed=False,col=INK,raw=False,rough=1):
    L=np.array(pts,float) if raw else curve(pts,closed)
    n=len(L)
    if n<3: L=_cr([tuple(L[0]),tuple((L[0]+L[-1])/2),tuple(L[-1])],False,3); n=len(L)
    T=np.roll(L,-1,0)-np.roll(L,1,0)
    if not closed: T[0]=L[1]-L[0];T[-1]=L[-1]-L[-2]
    T/=np.maximum(1e-6,np.hypot(T[:,0],T[:,1]))[:,None]; N=np.c_[-T[:,1],T[:,0]]
    # nib: heavier on strokes that run down to the right, like a loaded brush
    nib=1+.22*np.sin(np.arctan2(T[:,1],T[:,0])*2-.6)
    W=w/2*nib*(1+.16*_noise(c.r,n,18)*rough)
    if not closed:
        t=np.linspace(0,1,n)
        if taper[0]: W*=np.minimum(1,(t/.28+.1))**.8
        if taper[1]: W*=np.minimum(1,((1-t)/.35+.06))**.8
    else:
        m=12; 
        if n>3*m: 
            b=np.linspace(0,1,m); W[-m:]=W[-m:]*(1-b)+W[0]*b
    a=N*(W*(1+.07*rough*_noise(c.r,n,7)))[:,None]; b2=N*(W*(1+.07*rough*_noise(c.r,n,7)))[:,None]
    if closed: c.o.append(f'<path fill="{col}" fill-rule="evenodd" d="{d(L+a)}{d(L-b2)}"/>')
    else: c.o.append(f'<path fill="{col}" d="{d(np.vstack([L+a,(L-b2)[::-1]]))}"/>')
def shape(c,pts,fill,shades=(),w=13,ink=INK,closed_ink=True,extra=None):
    L=curve(pts,True); c.n+=1; i=f'k{c.n}'
    c.o.append(f'<path d="{d(L)}" fill="{fill}"/>')
    if shades or extra:
        c.defs.append(f'<clipPath id="{i}"><path d="{d(L)}"/></clipPath>'); c.o.append(f'<g clip-path="url(#{i})">')
        for s in shades: c.o.append(f'<path d="{d(curve(s[0],True))}" fill="{s[1]}"/>')
        if extra: extra()
        c.o.append('</g>')
    if w:
        c.o.append(f'<path d="{d(L)}" fill="none" stroke="{ink}" stroke-width="{w*.82:.1f}" stroke-linejoin="round"/>')
        stroke(c,L,w,closed=True,raw=True,col=ink)
    return L
def ell(x,y,rx,ry,rot=0,n=10):
    a=math.radians(rot); return [(x+rx*math.cos(t)*math.cos(a)-ry*math.sin(t)*math.sin(a),y+rx*math.cos(t)*math.sin(a)+ry*math.sin(t)*math.cos(a)) for t in np.linspace(0,2*math.pi,n,endpoint=False)]
def hatch(c,pts,ang,ln,w=5,every=6,jit=.35,col=INK,start=0,end=1):
    """short tapered strokes leaving a curve"""
    L=curve(pts); n=len(L)
    for i in range(int(n*start),int(n*end),every):
        a=math.radians(ang+c.r.uniform(-12,12)); l=ln*(1+c.r.uniform(-jit,jit)); x,y=L[i]
        stroke(c,[(x,y),(x+math.cos(a)*l*.5+c.r.uniform(-2,2),y+math.sin(a)*l*.5),(x+math.cos(a)*l,y+math.sin(a)*l)],w,taper=(1,1),col=col)
def dots(c,poly_fn,n,col,rmin=2,rmax=6):
    k=0
    while k<n:
        x,y=poly_fn(c.r); r=c.r.uniform(rmin,rmax); k+=1
        c.o.append(f'<path d="{d(_cr(ell(x,y,r,r*c.r.uniform(.6,1),c.r.uniform(0,180),6),True,3))}" fill="{col}"/>')
# ---------- Gaudy: acid
ACID="#c2f032"; GLOSS="#f3ffcf"; NIGHT="#050604"
def goo(c,top,bottom,drips,col=ACID,w=11,drops=()):
    """a pour: covers from top to bottom, with drips (t along bottom, length, width)"""
    L=curve(bottom); n=len(L); D=sorted((L[min(n-1,int(t*(n-1)))][0],L[min(n-1,int(t*(n-1)))][1],l,q) for t,l,q in drips)
    pts=[]; 
    for i in range(0,n,9):
        x,y=L[i]
        if all(abs(x-dx)>q*1.15 for dx,_,_,q in D): pts.append((x,y,0))
    for x,y,l,q in D:
        s=c.r.uniform(-3,3)
        pts+=[(x-q*.98,y+2,1),(x-q*.52,y+l*.22,2),(x-q*.40+s,y+l*.6,3),(x-q*.56+s,y+l-q*.2,4),(x+s,y+l+q*.42,5),(x+q*.56+s,y+l-q*.2,6),(x+q*.42+s,y+l*.6,7),(x+q*.54,y+l*.22,8),(x+q*1.0,y+2,9)]
    # order: plain points by x, each drip kept whole
    out=[];used=set()
    plain=sorted(p for p in pts if p[2]==0); k=0
    groups=[]; cur=[]
    for p in pts:
        if p[2]: 
            cur.append(p)
            if p[2]==9: groups.append(cur); cur=[]
    seq=[(p[0],[p]) for p in plain]+[((g[0][0]+g[-1][0])/2,g) for g in groups]
    for _,g in sorted(seq,key=lambda z:z[0]): out+=g
    P=[tuple(p) if len(p)>2 else tuple(p) for p in top]+[(x,y) for x,y,_ in out[::-1]]
    lo=lighten(col,-.28)
    def sh():
        for x,y,l,q in D:
            c.o.append(f'<path d="{d(curve([(x+q*.12,y-6),(x+q*.08,y+l*.5),(x+q*.02,y+l+q*.1),(x+q*.3,y+l+q*.5),(x+q*.9,y+l),(x+q*.7,y+l*.4),(x+q*1.1,y-6)],True))}" fill="{lo}"/>')
    shape(c,P,col,[],w,extra=sh)
    for x,y,l,q in D:
        if l>40: stroke(c,[(x-q*.2,y+l*.35),(x-q*.16,y+l*.6),(x-q*.24,y+l-q*.15)],max(4,q*.24),col=GLOSS)
    for x,y,q in drops: drop(c,x,y,q,col)
def drop(c,x,y,q,col=ACID):
    shape(c,[(x,y-q*1.7,1),(x+q*.8,y-q*.1),(x+q*.5,y+q*.8),(x-q*.5,y+q*.8),(x-q*.8,y-q*.1)],col,[],max(6,q*.45)); stroke(c,[(x-q*.3,y),(x-q*.2,y+q*.35)],max(3,q*.2),col=GLOSS)
def splat(c,x,y,q,col,run=None):
    r=c.r; n=13; P=[]
    for k in range(n):
        a=2*math.pi*k/n+r.uniform(-.15,.15); m=q*(r.uniform(1.0,1.7) if k%2 else r.uniform(.5,.75)); P.append((x+math.cos(a)*m,y+math.sin(a)*m))
    c.o.append(f'<path d="{d(curve(P,True))}" fill="{col}"/>')
    for k in range(7):
        a=r.uniform(0,6.3); m=q*r.uniform(1.6,2.5); e=q*r.uniform(.08,.22); c.o.append(f'<path d="{d(_cr(ell(x+math.cos(a)*m,y+math.sin(a)*m,e*1.5,e,math.degrees(a),7),True,3))}" fill="{col}"/>')
    if run: stroke(c,[(x,y),(x+3,y+run*.6),(x,y+run)],q*.34,taper=(0,0),col=col); c.o.append(f'<circle cx="{x:.0f}" cy="{y+run:.0f}" r="{q*.24:.0f}" fill="{col}"/>')
def camo(c,y0=690):
    r=c.r
    for k in range(26):
        x,y,q=r.uniform(30,970),r.uniform(y0,1030),r.uniform(28,62); m=r.uniform(.45,.8)
        P=[(x+math.cos(a)*q*r.uniform(.7,1.5),y+math.sin(a)*q*m*r.uniform(.6,1.2)) for a in np.linspace(0,6.28,8,endpoint=False)]
        c.o.append(f'<path d="{d(curve(P,True))}" fill="{r.choice(["#6d7150","#8d906b","#23251a","#4d523a"])}"/>')
    for k in range(9): splat(c,r.uniform(60,940),r.uniform(y0+50,1000),r.uniform(16,34),['#eceed2',ACID,'#b7ba8d'][k%3],run=r.choice([None,60,95]))
def glow(c,x,y,q):
    for m,o in ((2.1,.16),(1.6,.3),(1.2,.55)): c.o.append(f'<circle cx="{x:.0f}" cy="{y:.0f}" r="{q*m:.0f}" fill="{ACID}" opacity="{o}"/>')
    c.o.append(f'<circle cx="{x:.0f}" cy="{y:.0f}" r="{q:.0f}" fill="#b4f51e"/><circle cx="{x:.0f}" cy="{y:.0f}" r="{q*.5:.0f}" fill="#ecffb4"/>')
def tape(c,x,y,word,rot=-4):
    wd=len(word)*31+28
    c.o.append(f'<g transform="translate({x} {y}) rotate({rot})">'); shape(c,[(-wd/2,-26,1),(wd/2,-26,1),(wd/2,26,1),(-wd/2,26,1)],NIGHT,[],10)
    c.o.append(f'<rect x="{-wd/2+7:.0f}" y="-19" width="{wd-14:.0f}" height="38" fill="none" stroke="{ACID}" stroke-width="3" stroke-dasharray="8 5"/><text x="0" y="12" text-anchor="middle" font-family="Rubik Mono One" font-size="34" textLength="{wd-34:.0f}" fill="{ACID}">{word}</text></g>')
aglow=glow
