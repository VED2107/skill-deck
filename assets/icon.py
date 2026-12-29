"""Draws the Skill Deck mark: a deck of three cards with the chosen one slid out.
Writes icon.ico, icon.png and the SVG masters. Sizes under 32 px are cut wider, not just scaled down."""
import math
from pathlib import Path
from PIL import Image, ImageDraw
HERE = Path(__file__).parent; INK, PAPER, ORANGE = '#1c1a17', '#f3ede1', '#d9662b'
def cards(cx, cy, w, h, gap, slide):
    """Three equal cards leaning 60 degrees, edges in line; the middle one moved right by `slide`."""
    lean = h / math.sqrt(3); step = h + gap
    def card(row, dx):
        y, x = cy + row * step, cx - row * step / math.sqrt(3) + dx
        return [(x - w / 2 + lean / 2, y - h / 2), (x + w / 2 + lean / 2, y - h / 2), (x + w / 2 - lean / 2, y + h / 2), (x - w / 2 - lean / 2, y + h / 2)]
    out = card(-1, 0), card(0, slide), card(1, 0)
    xs = [x for c in out for x, _ in c]; off = cx - (min(xs) + max(xs)) / 2
    return tuple([(x + off, y) for x, y in c] for c in out)
SHAPE = ('w', 'h', 'gap', 'slide')
def shape(n): return dict(w=.44, h=.138, gap=.040, slide=.17) if n >= 32 else dict(w=.56, h=.20, gap=.075, slide=.22)
def draw(n, tile=True):
    k = 8; s = n * k; im = Image.new('RGBA', (s, s)); d = ImageDraw.Draw(im); g = shape(n)
    if tile: d.rounded_rectangle([0, 0, s - 1, s - 1], radius=s * .225, fill=INK)
    for p, c in zip(cards(s / 2, s / 2, *(g[k] * s for k in SHAPE)), (PAPER, ORANGE, PAPER)): d.polygon(p, fill=c)
    return im.resize((n, n), Image.LANCZOS)
def svg(name, colors, tile=None, n=256):
    g = shape(n); f = lambda p: 'M' + 'L'.join(f'{x:.2f} {y:.2f}' for x, y in p) + 'Z'
    body = ''.join(f'<path fill="{c}" d="{f(p)}"/>' for p, c in zip(cards(128, 128, *(g[k] * 256 for k in SHAPE)), colors))
    (HERE / name).write_text(f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 256 256" role="img" aria-label="Skill Deck">{f"<rect width=\"256\" height=\"256\" rx=\"57.6\" fill=\"{tile}\"/>" if tile else ""}{body}</svg>\n', 'utf-8')
if __name__ == '__main__':
    sizes = [16, 20, 24, 32, 40, 48, 64, 128, 256]; ims = [draw(n) for n in sizes]
    ims[-1].save(HERE / 'icon.ico', append_images=ims[:-1], sizes=[(n, n) for n in sizes]); draw(1024).save(HERE / 'icon.png')
    svg('mark-tile.svg', (PAPER, ORANGE, PAPER), INK); svg('mark-on-dark.svg', (PAPER, ORANGE, PAPER)); svg('mark-on-light.svg', (INK, ORANGE, INK)); svg('favicon.svg', (PAPER, ORANGE, PAPER), INK, 24)
    sheet = Image.new('RGBA', (760, 280), '#e9e4da'); ImageDraw.Draw(sheet).rectangle([520, 0, 760, 280], fill='#202020'); x = 12
    for im in ims[::-1]: sheet.alpha_composite(im, (x, 12 if im.width > 64 else 160 if x > 400 else 12)); x += im.width + 10
    for i, im in enumerate(ims[:6]): sheet.alpha_composite(im, (530 + (i % 3) * 60, 20 + i // 3 * 60))
    sheet.save(HERE / 'sheet.png')
