from PIL import Image
import numpy as np, json
B=json.load(open('logs/boxes.json')); have=[n for n in B if B[n]]
im=Image.new('RGB',(1500,len(have)*215),'white')
for k,n in enumerate(have):
    x,y,w,h=B[n]; L=[Image.open(f'logs/{n}-{m}.png').convert('RGB') for m in ('none','blur','lens')]
    a,b,c=[np.asarray(i.crop((x+6,y+6,x+w-6,y+h-6))).astype(int) for i in L]
    print(f'{n:8} bending changes {float((np.abs(c-b).max(2)>12).mean())*100:4.0f}% of the glass vs frosted; mean diff {np.abs(c-b).mean():.1f}')
    for i,q in enumerate(L): im.paste(q.crop((x-40,y-30,x+w+40,y+h+35)).resize((495,int(495*(h+65)/(w+80)))),(i*500,k*215))
im.save('logs/compare.png')
