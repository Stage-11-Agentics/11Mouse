"""Draw the share image (public/og.png, 1200 x 630) and the touch icon (public/apple-touch-icon.png).

  og.py <feathered rose-light.png> <public dir>

Needs Pillow, and JetBrains Mono (Bold and Medium) in ~/Library/Fonts. The mouse is the
favicon's geometry: body 44 x 68, corner 21, seam at 29, the right button held.
"""
import os, sys
from PIL import Image, ImageDraw, ImageFont

INK, ORANGE, WHITE = (17, 18, 20), (255, 79, 31), (255, 255, 255)
FONTS = os.path.expanduser('~/Library/Fonts/')

def tile(px, ss=8):
    S = px * ss; k = S / 64
    im = Image.new('RGB', (S, S), INK)
    x0, y0, w, h, r = 17.04 * k, 8.88 * k, 29.92 * k, 46.24 * k, 14.28 * k
    mid, seam, sw = 32 * k, 28.6 * k, 3.6 * k
    body = Image.new('L', (S, S), 0); ImageDraw.Draw(body).rounded_rectangle((x0, y0, x0 + w, y0 + h), r, fill=255)
    fill = Image.new('RGB', (S, S), INK); ImageDraw.Draw(fill).rectangle((mid, 0, S, seam), fill=ORANGE)
    im.paste(fill, (0, 0), body)
    d = ImageDraw.Draw(im)
    d.line((x0, seam, x0 + w, seam), fill=WHITE, width=round(sw)); d.line((mid, y0, mid, seam), fill=WHITE, width=round(sw))
    d.rounded_rectangle((x0 - sw / 2, y0 - sw / 2, x0 + w + sw / 2, y0 + h + sw / 2), r + sw / 2, outline=WHITE, width=round(sw))
    return im.resize((px, px), Image.LANCZOS)

def share(rose_png):
    W, H, ss = 1200, 630, 2
    im = Image.new('RGB', (W * ss, H * ss), WHITE); d = ImageDraw.Draw(im)
    bold = lambda s: ImageFont.truetype(FONTS + 'JetBrainsMono-Bold.ttf', s * ss)
    med = lambda s: ImageFont.truetype(FONTS + 'JetBrainsMono-Medium.ttf', s * ss)
    d.rectangle((0, 0, W * ss - 1, H * ss - 1), outline=INK, width=2 * ss)
    d.rectangle((28 * ss, 28 * ss, (W - 28) * ss, (H - 28) * ss), outline=INK, width=ss)
    x, y, u = 84 * ss, 150 * ss, 1.5 * ss
    w, h, r = 44 * u, 68 * u, 21 * u; mid, seam, sw = x + w / 2, y + 29 * u, 2.2 * u
    body = Image.new('L', im.size, 0); ImageDraw.Draw(body).rounded_rectangle((x, y, x + w, y + h), r, fill=255)
    fill = Image.new('RGB', im.size, WHITE); ImageDraw.Draw(fill).rectangle((mid, y, x + w, seam), fill=ORANGE)
    im.paste(fill, (0, 0), body)
    d.line((x, seam, x + w, seam), fill=INK, width=round(sw)); d.line((mid, y, mid, seam), fill=INK, width=round(sw))
    d.rounded_rectangle((mid - 3.6 * u, y + 9 * u, mid + 3.6 * u, y + 21 * u), 3.6 * u, fill=WHITE, outline=INK, width=round(sw))
    d.rounded_rectangle((x, y, x + w, y + h), r, outline=INK, width=round(sw))
    d.text((176 * ss, 201 * ss), '11mouse', font=bold(74), fill=INK, anchor='lm')
    d.text((84 * ss, 300 * ss), 'more meaning per motion.', font=med(30), fill=INK, anchor='lm')
    for i, line in enumerate(['an upgrade to your mouse:', 'better interaction from', 'human to digital minds.']):
        d.text((84 * ss, (362 + i * 38) * ss), line, font=med(25), fill=INK, anchor='lm')
    d.rectangle((84 * ss, 486 * ss, 96 * ss, 498 * ss), fill=ORANGE)
    d.text((112 * ss, 492 * ss), 'BUILT ON OPENLOGI  \u00b7  OPEN SOURCE  \u00b7  MACOS', font=med(15), fill=INK, anchor='lm')
    d.line((690 * ss, 28 * ss, 690 * ss, (H - 28) * ss), fill=INK, width=ss)
    rose = Image.open(rose_png).convert('RGBA')
    rh = 470 * ss; rw = round(rose.width * rh / rose.height); rose = rose.resize((rw, rh), Image.LANCZOS)
    im.paste(rose, (round((690 + (W - 28 - 690) / 2) * ss - rw / 2), round((H * ss - rh) / 2)), rose)
    return im.resize((W, H), Image.LANCZOS)

if __name__ == '__main__':
    rose_png, public = sys.argv[1:3]
    share(rose_png).save(os.path.join(public, 'og.png'), optimize=True)
    tile(180).save(os.path.join(public, 'apple-touch-icon.png'), optimize=True)
