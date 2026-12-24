"""Cut every spell icon out of the EQ2 client's own sheets into one picture the app can ship.
Output: ../gamedata/icons.png (40 across, 42 px cells, cell number = Census icon id) and a PASS/FAIL that round-trips cells back to the source."""
import os,re,sys
from PIL import Image,ImageChops
U="C:/Games/Steam/steamapps/common/EverQuest 2/UI/Default/images/icons/"; O=os.path.join(os.path.dirname(os.path.abspath(__file__)),'..','gamedata','icons.png')
N=sorted(int(m[1]) for f in os.listdir(U) if (m:=re.match(r'icon_ss(\d+)\.dds$',f))); W=40; tot=max(N)*36; out=Image.new('RGBA',(W*42,-(-tot//W)*42)); S={}
for k in N:
    S[k]=Image.open(f"{U}icon_ss{k}.dds").convert('RGBA')
    for r in range(36):
        x,y=r%6*42,r//6*42
        if x+42<=S[k].width and y+42<=S[k].height: i=(k-1)*36+r; out.paste(S[k].crop((x,y,x+42,y+42)),(i%W*42,i//W*42))
out.save(O,optimize=True); b=Image.open(O).convert('RGBA'); bad=blank=0
for k in N:
    for r in range(36):
        x,y=r%6*42,r//6*42; i=(k-1)*36+r; a=S[k].crop((x,y,x+42,y+42)); c=b.crop((i%W*42,i//W*42,i%W*42+42,i//W*42+42))
        bad+=a.tobytes()!=c.tobytes(); blank+=a.getextrema()[3][1]==0
print('sheets',len(N),'missing numbers',sorted(set(range(1,max(N)+1))-set(N)),'cells',len(N)*36,'blank',blank,'size',b.size,os.path.getsize(O)//1024,'KB'); print('FAIL' if bad or blank==len(N)*36 else 'PASS',bad,'cells differ')
