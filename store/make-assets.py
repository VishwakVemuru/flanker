"""Flanker's icon in the sizes Windows and the Microsoft Store ask for, with plated and unplated variants."""
import sys
from PIL import Image
src, out = Image.open(sys.argv[1]).convert('RGBA'), sys.argv[2]
def square(n, pad=0.0):
    c = Image.new('RGBA', (n, n), (0, 0, 0, 0)); s = int(n * (1 - 2 * pad)); c.paste(src.resize((s, s), Image.LANCZOS), ((n - s) // 2, (n - s) // 2)); return c
for base, size, pad in [('Square44x44Logo', 44, 0), ('Square71x71Logo', 71, .08), ('Square150x150Logo', 150, .12), ('Square310x310Logo', 310, .14), ('StoreLogo', 50, 0)]:
    for scale in (100, 125, 150, 200, 400):
        n = round(size * scale / 100); square(n, pad).save(f'{out}/{base}.scale-{scale}.png')
    square(size, pad).save(f'{out}/{base}.png')
for t in (16, 24, 32, 48, 256):
    square(t).save(f'{out}/Square44x44Logo.targetsize-{t}.png'); square(t).save(f'{out}/Square44x44Logo.targetsize-{t}_altform-unplated.png')
for scale in (100, 200):
    w, h = 310 * scale // 100, 150 * scale // 100; c = Image.new('RGBA', (w, h), (0, 0, 0, 0)); s = int(h * .74); c.paste(src.resize((s, s), Image.LANCZOS), ((w - s) // 2, (h - s) // 2)); c.save(f'{out}/Wide310x150Logo.scale-{scale}.png')
    if scale == 100: c.save(f'{out}/Wide310x150Logo.png')
print('icons written')
