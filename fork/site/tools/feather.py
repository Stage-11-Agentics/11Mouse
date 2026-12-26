"""Soften where a ring picture's floating shadow was cropped.

The pictures in fork/screenshots are cropped where the shadow's alpha drops under 3%, and strips
are joined, so on a page the shadow ends in a faint hard-edged box. This fades only the shadow
(low alpha) toward wherever it was cut, and leaves every drawn pixel alone.

  feather.py <in.png> <out.png>
"""
import sys
import numpy as np
from PIL import Image, ImageFilter

SHADOW = 48      # alpha at or under this is shadow, not drawing
REACH = 14       # blur radius, px: the shadow fades over about twice this

def feather(src, dst):
    im = Image.open(src).convert('RGBA')
    a = np.array(im)
    alpha = a[..., 3].astype(np.float32)
    # Where anything is drawn at all, small gaps closed, with an empty border so the picture's
    # own edge counts as a cut too.
    inked = Image.fromarray(((alpha > 0) * 255).astype(np.uint8)).filter(ImageFilter.MaxFilter(5))
    pad = REACH * 3
    wide = Image.new('L', (im.width + 2 * pad, im.height + 2 * pad), 0)
    wide.paste(inked, (pad, pad))
    depth = np.array(wide.filter(ImageFilter.GaussianBlur(REACH)), dtype=np.float32)[pad:-pad, pad:-pad] / 255
    ramp = np.clip((depth - 0.5) * 2, 0, 1)
    ramp = ramp * ramp * (3 - 2 * ramp)
    a[..., 3] = np.where(alpha <= SHADOW, alpha * ramp, alpha).round().astype(np.uint8)
    Image.fromarray(a).save(dst)

if __name__ == '__main__':
    feather(sys.argv[1], sys.argv[2])
