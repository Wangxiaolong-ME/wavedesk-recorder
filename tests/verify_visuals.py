from pathlib import Path
import struct,sys
from collections import Counter
root=Path(sys.argv[1]);blue=(0,120,212);left=(27,27,27)
def bmp(p):
 d=p.read_bytes();offset=struct.unpack_from('<I',d,10)[0];w,h=struct.unpack_from('<ii',d,18);assert h<0 and struct.unpack_from('<H',d,28)[0]==32
 h=-h
 def rgb(x,y):
  i=offset+(y*w+x)*4
  return tuple(d[i:i+3][::-1])
 return w,h,rgb
w,h,p=bmp(root/'release-native-client.bmp')
scale=h/646
# Exact color mixtures on the circle's exterior; no text is in this region.
colors=Counter(p(x,y)for y in range(int(h*.2),int(h*.7)) for x in range(int(w*.02),int(w*.19)))
blend=[(r,g,b)for(r,g,b),n in colors.items() if 0<r<27 and 27<g<120 and 27<b<212 and abs(g-(120+(27-120)*r/27))<3 and abs(b-(212+(27-212)*r/27))<4]
assert len(blend)>=15, f'antialias intermediate edge colors={len(blend)}'
w,h,p=bmp(root/'release-playing.bmp')
left_x=int(w*.53); top_y=h-round(183*scale);floor=h-round(110*scale);ty=h-round(81*scale)
# Cursor spans the uppermost waveform row. Timeline knob center detected as max vertical blue column.
wave=[x for x in range(left_x,w) if p(x,top_y)==blue]
assert wave, f'wave cursor missing top={top_y}'
counts=[(sum(p(x,y)==blue for y in range(ty-round(5*scale),ty+round(5*scale)+1)),x)for x in range(left_x,w)]
mx=max(c for c,x in counts); knob=[x for c,x in counts if c==mx]; k=sum(knob)/len(knob);cx=sum(wave)/len(wave)
assert abs(cx-k)<=max(2,2*scale),f'cursor misalign {cx} vs {k}'
print(f'PASS visuals AA edge intermediate colors={len(blend)}; native waveform cursor x={cx:.1f}, timeline knob x={k:.1f}, offset={abs(cx-k):.1f}px')

# New screenshot pixel checks: no central playback circle in recording mode, hover distinct.
w,h,p=bmp(root/'release-recording.bmp')
assert p(int(w*.76),int(h*.55))==(0,0,0), 'hidden playback control still painted'
w,h,p=bmp(root/'release-hover.bmp')
assert p(int(w*.48),int(98*h/646))==(51,51,51), 'selected row lost distinct color'
assert p(int(w*.48),int(170*h/646))==(44,44,44), 'hover row did not paint fade target'
print('PASS RELEASE recording hides play control and hover row 44 vs selected 51 gray')

w,h,p=bmp(root/'release-scrollbar.bmp')
_,_,hidden=bmp(root/'release-scroll-hidden.bmp')
sx=round(w*530/1021); sy=round(h*200/646)
assert p(sx,sy)[0] in range(80,135) and hidden(sx,sy)==(35,35,35), 'custom gray thumb or auto-hide missing'
_,_,left=bmp(root/'release-no-glow-left.bmp');_,_,right=bmp(root/'release-no-glow-right.bmp');_,_,idle=bmp(root/'release-no-glow-idle.bmp')
# No optical effect should remain in the footer at any mouse position.
x0=round(w*843/1021);x1=round(w*993/1021);y0=round(h*606/646);y1=round(h*638/646)
assert all(left(x,y)==right(x,y)==idle(x,y) for y in range(y0,y1) for x in range(x0,x1)), 'footer still flickers or changes on pointer movement'
print('PASS native dark thumb hidden/visible and completely stable no-glow footer pixels')
