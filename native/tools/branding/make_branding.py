"""Reproducible SMART setup branding; vector shapes rendered to PNG."""
from PIL import Image, ImageDraw, ImageFont
import math
from pathlib import Path
DIR=Path(__file__).parent
MINT=(146,222,199); TEXT=(239,246,244); MUTED=(147,168,173)
def font(size,bold=False):
    return ImageFont.truetype('/usr/share/fonts/truetype/dejavu/DejaVuSans'+('-Bold' if bold else '')+'.ttf',size)
def bg(w,h):
    im=Image.new('RGB',(w,h))
    p=im.load()
    for y in range(h):
        for x in range(w):
            glow=math.exp(-((x-w*.72)/(w*.82))**2-((y-h*.35)/(h*.55))**2)
            p[x,y]=(int(15+9*glow),int(19+16*glow),int(24+15*glow))
    return im
def mark(d,cx,cy,scale):
    s=scale
    b=lambda x,y,w,h: (int(cx+x*s),int(cy+y*s),int(cx+(x+w)*s),int(cy+(y+h)*s))
    d.rounded_rectangle(b(-48,-48,96,96),radius=int(24*s),fill=(34,58,56),outline=MINT,width=max(1,int(s*1.1)))
    d.rounded_rectangle(b(-11,-28,22,44),radius=int(11*s),fill=MINT)
    d.arc(b(-23,-19,46,43),start=0,end=180,fill=MINT,width=max(2,int(4*s)))
    d.line([(int(cx),int(cy+25*s)),(int(cx),int(cy+35*s))],fill=MINT,width=max(2,int(4*s)))
    d.line([(int(cx-11*s),int(cy+35*s)),(int(cx+11*s),int(cy+35*s))],fill=MINT,width=max(2,int(4*s)))
w,h=492,942
im=bg(w,h);d=ImageDraw.Draw(im)
# geometric sonic field, subtle grid and waveform
for y in range(0,h,41):
    d.line([(0,y),(w,y)],fill=(26,35,39),width=1)
for x in range(0,w,41):
    d.line([(x,0),(x,h)],fill=(26,35,39),width=1)
for rad in [100,145,192,240,290]:
    d.ellipse((246-rad,429-rad,246+rad,429+rad),outline=(34,53,53),width=2)
d.rounded_rectangle((24,25,467,917),radius=25,outline=(53,75,73),width=2)
d.rounded_rectangle((42,47,181,82),radius=17,fill=(32,57,54),outline=(64,96,89))
d.text((111,64),"RUST / LOCAL",font=font(15,True),anchor='mm',fill=MINT)
d.text((43,114),"SMART",font=font(65,True),fill=TEXT)
d.text((46,190),"VOICE TYPING",font=font(22,True),fill=MINT)
mark(d,246,429,1.8)
# waveform: intentionally asymmetric, not a copied logo or third-party asset.
for i,a in enumerate([8,17,28,47,82,57,35,18,42,76,108,68,31,16,8]):
    x=62+i*26
    d.rounded_rectangle((x,638-a/2,x+10,638+a/2),radius=5,fill=MINT if i in range(3,12) else (64,105,98))
d.line((44,776,448,776),fill=(54,75,74),width=2)
d.text((44,802),"1.5.0",font=font(49,True),fill=TEXT)
d.text((45,865),"OFFLINE  /  WINDOWS",font=font(19,True),fill=MUTED)
im.save(DIR/'wizard-panel.png',optimize=True)
im=bg(192,192);d=ImageDraw.Draw(im);mark(d,96,96,1.55)
im.save(DIR/'wizard-mark.png',optimize=True)
