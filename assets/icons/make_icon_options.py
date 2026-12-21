# Draws the six candidate app icons (o1.png … o6.png) into assets/icons/icon_options/.
# Option 3 is the current icon. Needs: pip install cairocffi
import cairocffi as cairo, math, os
OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "icon_options")
os.makedirs(OUT, exist_ok=True)
S=1024
def rrect(c,x,y,w,h,r):
    c.new_sub_path(); c.arc(x+w-r,y+r,r,-math.pi/2,0); c.arc(x+w-r,y+h-r,r,0,math.pi/2)
    c.arc(x+r,y+h-r,r,math.pi/2,math.pi); c.arc(x+r,y+r,r,math.pi,1.5*math.pi); c.close_path()
def base(c,top,bot,edge=(1,1,1,0.10)):
    m=100; rrect(c,m,m,S-2*m,S-2*m,185)
    g=cairo.LinearGradient(0,m,0,S-m); g.add_color_stop_rgb(0,*top); g.add_color_stop_rgb(1,*bot)
    c.set_source(g); c.fill_preserve(); c.set_source_rgba(*edge); c.set_line_width(5); c.stroke()
def clip_body(c):
    rrect(c,100,100,S-200,S-200,185); c.clip()
def hexrgb(h): return tuple(int(h[i:i+2],16)/255 for i in (1,3,5))
def new():
    s=cairo.ImageSurface(cairo.FORMAT_ARGB32,S,S); c=cairo.Context(s); c.set_line_join(cairo.LINE_JOIN_ROUND); return s,c

# 1. Electron-optics blueprint
def icon1():
    s,c=new(); base(c,hexrgb('#1d4e89'),hexrgb('#0f2a4d')); c.save(); clip_body(c)
    c.set_source_rgba(1,1,1,0.07); c.set_line_width(2)
    for k in range(100,925,40): c.move_to(k,100); c.line_to(k,924); c.move_to(100,k); c.line_to(924,k)
    c.stroke(); c.restore()
    W=(0.93,0.96,1.0); cx=512
    c.set_source_rgb(*W); c.set_line_width(14)
    # gun
    rrect(c,cx-60,170,120,80,14); c.stroke()
    # beam envelope: diverge, focus by lens 1, diverge, focus at sample
    pts_l=[(cx-8,250),(cx-70,400),(cx-20,560),(cx-60,660),(cx,790)]
    pts_r=[(cx+8,250),(cx+70,400),(cx+20,560),(cx+60,660),(cx,790)]
    beam=cairo.LinearGradient(0,250,0,790); beam.add_color_stop_rgba(0,0.4,0.9,1,0.35); beam.add_color_stop_rgba(1,0.4,0.9,1,0.75)
    c.move_to(*pts_l[0]); [c.line_to(*p) for p in pts_l[1:]]; [c.line_to(*p) for p in reversed(pts_r)]; c.close_path(); c.set_source(beam); c.fill()
    c.set_source_rgb(*W); c.set_line_width(5)
    c.move_to(*pts_l[0]); [c.line_to(*p) for p in pts_l[1:]]; c.stroke(); c.move_to(*pts_r[0]); [c.line_to(*p) for p in pts_r[1:]]; c.stroke()
    # lenses (ellipses)
    c.set_line_width(12)
    for y,w in [(400,170),(660,150)]:
        c.save(); c.translate(cx,y); c.scale(1,0.28); c.arc(0,0,w,0,2*math.pi); c.restore(); c.stroke()
    # sample line + pattern
    c.set_line_width(14); c.move_to(230,800); c.line_to(794,800); c.stroke()
    c.set_source_rgb(1,0.78,0.3)
    for x in (300,360,640,700): c.rectangle(x,770,30,22); c.fill()
    c.arc(cx,790,16,0,2*math.pi); c.set_source_rgb(1,1,1); c.fill()
    s.write_to_png(os.path.join(OUT, 'o1.png'))

# 2. Layout layers (flat, Manhattan)
def icon2():
    s,c=new(); base(c,hexrgb('#22252c'),hexrgb('#14161b'))
    cols={'blue':(0.27,0.55,0.98),'red':(0.94,0.36,0.36),'gold':(0.98,0.78,0.28),'green':(0.33,0.82,0.55)}
    def r(x,y,w,h,col,a=0.55):
        c.rectangle(x,y,w,h); c.set_source_rgba(*col,a); c.fill_preserve(); c.set_source_rgb(*col); c.set_line_width(6); c.stroke()
    # hall bar body
    r(300,470,424,84,cols['blue'])
    for x in (390,570):
        r(x,330,44,364,cols['blue'])
    # pads / leads gold
    r(190,445,140,134,cols['gold'],0.45); r(694,445,140,134,cols['gold'],0.45)
    r(352,210,120,110,cols['gold'],0.45); r(532,210,120,110,cols['gold'],0.45)
    r(352,704,120,110,cols['gold'],0.45); r(532,704,120,110,cols['gold'],0.45)
    # alignment crosses red
    for (x,y) in [(200,200),(824,200),(200,824),(824,824)]:
        c.set_source_rgb(*cols['red']); c.rectangle(x-36,y-7,72,14); c.fill(); c.rectangle(x-7,y-36,14,72); c.fill()
    s.write_to_png(os.path.join(OUT, 'o2.png'))

# 3. Write field + crosshair + beam spot
def icon3():
    s,c=new(); base(c,hexrgb('#0e3b43'),hexrgb('#08232a'))
    T=(0.36,0.92,0.85)
    c.set_source_rgba(*T,0.25); c.set_line_width(4); c.set_dash([18,12])
    for k in (312,512,712): c.move_to(k,180); c.line_to(k,844); c.move_to(180,k); c.line_to(844,k)
    c.stroke(); c.set_dash([])
    c.set_source_rgb(*T); c.set_line_width(14); rrect(c,212,212,600,600,10); c.stroke()
    # corner L marks
    c.set_line_width(22)
    for (x,y,dx,dy) in [(180,180,1,1),(844,180,-1,1),(180,844,1,-1),(844,844,-1,-1)]:
        c.move_to(x,y+dy*90); c.line_to(x,y); c.line_to(x+dx*90,y); c.stroke()
    # crosshair
    c.set_source_rgb(1,1,1); c.set_line_width(12)
    c.arc(512,512,120,0,2*math.pi); c.stroke()
    for (a,b,cc,d) in [(512,340,512,440),(512,584,512,684),(340,512,440,512),(584,512,684,512)]:
        c.move_to(a,b); c.line_to(cc,d); c.stroke()
    rg=cairo.RadialGradient(512,512,0,512,512,60); rg.add_color_stop_rgba(0,1,0.95,0.6,1); rg.add_color_stop_rgba(1,1,0.8,0.3,0)
    c.arc(512,512,60,0,2*math.pi); c.set_source(rg); c.fill()
    s.write_to_png(os.path.join(OUT, 'o3.png'))

# 4. Device on a 2D flake
def icon4():
    s,c=new(); base(c,hexrgb('#3a2d5c'),hexrgb('#1c1530'))
    fl=[(300,330),(560,250),(760,380),(720,640),(470,760),(260,600)]
    c.move_to(*fl[0]); [c.line_to(*p) for p in fl[1:]]; c.close_path()
    g=cairo.LinearGradient(260,250,760,760); g.add_color_stop_rgba(0,0.62,0.55,0.95,0.9); g.add_color_stop_rgba(1,0.42,0.33,0.80,0.9)
    c.set_source(g); c.fill_preserve(); c.set_source_rgba(1,1,1,0.5); c.set_line_width(5); c.stroke()
    gold=(0.98,0.8,0.32)
    c.set_source_rgb(*gold)
    # electrodes as tapered leads from edges to flake
    leads=[((215,320),(400,440)),((215,700),(400,580)),((809,320),(624,440)),((809,700),(624,580)),((512,205),(512,390)),((512,819),(512,630))]
    for (a,b) in leads:
        dx,dy=b[0]-a[0],b[1]-a[1]; L=math.hypot(dx,dy); nx,ny=-dy/L,dx/L
        w0,w1=34,12
        c.move_to(a[0]+nx*w0,a[1]+ny*w0); c.line_to(b[0]+nx*w1,b[1]+ny*w1); c.line_to(b[0]-nx*w1,b[1]-ny*w1); c.line_to(a[0]-nx*w0,a[1]-ny*w0); c.close_path(); c.fill()
    for (x,y) in [(215,320),(215,700),(809,320),(809,700),(512,205),(512,819)]:
        rrect(c,x-42,y-42,84,84,10); c.fill()
    s.write_to_png(os.path.join(OUT, 'o4.png'))

# 5. Monogram M built from layout rectangles + ruler edge
def icon5():
    s,c=new(); base(c,hexrgb('#f3f4f7'),hexrgb('#d9dce4'),edge=(0,0,0,0.12))
    c.save(); clip_body(c)
    c.set_source_rgb(0.12,0.14,0.2); c.rectangle(100,100,824,70); c.fill()
    c.set_source_rgb(0.95,0.95,0.95); c.set_line_width(4)
    for k in range(140,924,24):
        h=34 if (k-140)%120==0 else 16
        c.move_to(k,170); c.line_to(k,170-h); c.stroke()
    c.restore()
    blue=(0.16,0.42,0.95)
    def r(x,y,w,h,col=blue,a=1):
        c.rectangle(x,y,w,h); c.set_source_rgba(*col,a); c.fill()
    r(250,300,110,480); r(664,300,110,480)
    # diagonals as staircase (Manhattan)
    for i in range(6):
        r(360+i*25,300+i*40,60,60,(0.95,0.35,0.35)); r(604-i*25,300+i*40,60,60,(0.95,0.35,0.35))
    c.set_source_rgb(0.12,0.14,0.2); c.set_line_width(6); c.set_dash([14,10]); c.rectangle(220,270,584,540); c.stroke(); c.set_dash([])
    s.write_to_png(os.path.join(OUT, 'o5.png'))

# 6. Isometric chip, flat schematic (grown-up version of the current one)
def icon6():
    s,c=new(); base(c,hexrgb('#263042'),hexrgb('#151a24'))
    cx=512
    def iso(u,v): return (cx+300*(u-v)/2, 650+150*(u+v)/2)
    c.move_to(*iso(-1,-1)); c.line_to(*iso(1,-1)); c.line_to(*iso(1,1)); c.line_to(*iso(-1,1)); c.close_path()
    c.set_source_rgb(0.80,0.84,0.90); c.fill_preserve(); c.set_source_rgb(0.95,0.97,1); c.set_line_width(6); c.stroke()
    # side
    a,b,d=iso(-1,1),iso(1,1),iso(1,-1)
    c.move_to(*a); c.line_to(*b); c.line_to(*d); c.line_to(d[0],d[1]+40); c.line_to(b[0],b[1]+40); c.line_to(a[0],a[1]+40); c.close_path(); c.set_source_rgb(0.45,0.50,0.60); c.fill()
    # pattern
    c.set_source_rgb(0.20,0.45,0.95)
    def isorect(u0,v0,u1,v1):
        c.move_to(*iso(u0,v0)); c.line_to(*iso(u1,v0)); c.line_to(*iso(u1,v1)); c.line_to(*iso(u0,v1)); c.close_path(); c.fill()
    isorect(-0.6,-0.12,0.6,0.12); isorect(-0.25,-0.5,-0.13,0.5); isorect(0.13,-0.5,0.25,0.5)
    c.set_source_rgb(0.98,0.75,0.25)
    for (u,v) in [(-0.85,0),(0.85,0),(-0.19,-0.8),(0.19,-0.8),(-0.19,0.8),(0.19,0.8)]:
        isorect(u-0.12,v-0.12,u+0.12,v+0.12)
    # column + beam (schematic)
    tx,ty=iso(0,0)
    c.set_source_rgb(0.85,0.88,0.95); c.move_to(cx-70,170); c.line_to(cx+70,170); c.line_to(cx+70,300); c.line_to(cx+30,360); c.line_to(cx-30,360); c.line_to(cx-70,300); c.close_path(); c.fill()
    c.set_source_rgb(0.15,0.18,0.25); c.rectangle(cx-70,235,140,14); c.fill()
    g=cairo.LinearGradient(0,360,0,ty); g.add_color_stop_rgba(0,0.45,0.95,1,0.9); g.add_color_stop_rgba(1,0.45,0.95,1,0.5)
    c.move_to(cx-22,360); c.line_to(cx+22,360); c.line_to(tx+3,ty); c.line_to(tx-3,ty); c.close_path(); c.set_source(g); c.fill()
    rg=cairo.RadialGradient(tx,ty,0,tx,ty,45); rg.add_color_stop_rgba(0,1,1,1,1); rg.add_color_stop_rgba(1,0.45,0.95,1,0)
    c.arc(tx,ty,45,0,2*math.pi); c.set_source(rg); c.fill()
    s.write_to_png(os.path.join(OUT, 'o6.png'))

for f in (icon1,icon2,icon3,icon4,icon5,icon6): f()
