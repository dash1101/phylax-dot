#!/usr/bin/env python3
"""Bring the drawn cat into Dot. One step:

    python3 tools/import_art.py PATH/TO/THE/ART/FOLDER [--sheet look.png]

The folder holds the drawing source (kit.py, cat.py, moves.py). This writes art/dot-art.js: every
picture as letters (one letter, one job, see kit.py) with the row he stands on and the middle of his feet.
A picture that is not drawn yet is left out, and the engine then leaves that move out.
To add a move: add its pictures below, then use them in engine/dot.js.
"""
import json, os, sys

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.dont_write_bytecode = True
sys.path.insert(0, os.path.abspath(sys.argv[1]))
import kit, cat                                                      # noqa: E402
try:
    import moves
except ImportError:
    moves = None


# ---- our own small additions to the art ----

def neck(s, x, y):
    """To wash, he slides the headset down round his neck, so the paw reaches the ear."""
    for cx in (x + 1, x + 15):
        s.part(kit.box(cx, y + 12, 4, 6) - {(cx, y + 12), (cx + 3, y + 12), (cx, y + 17), (cx + 3, y + 17)}, 'a', 'o')
        s.dots('A', *[(cx + 3, j) for j in range(y + 13, y + 17)], (cx + 1, y + 17), (cx + 2, y + 17))


def dressed(f, washing):
    """moves.py dresses him for the season. Here he always has his headset: on his ears, or round his neck to wash."""
    def crown(s, x, y, on=True, **kw):
        if washing:
            neck(s, 12, 14)
        cat.head(s, x, y, gear='light' if washing else 'mid', **kw)

    def draw():
        old, moves.crown = moves.crown, crown
        try:
            return f()
        finally:
            moves.crown = old
    return draw


def with_neck(**kw):
    s = kit.Pic(46, 46)
    moves.body(s)
    neck(s, 12, 14)
    cat.head(s, 12, 14, gear='light', **kw)
    cat.collar(s, 26, 16, 28)
    return s.cut(43).outline()


def charge(i):
    """A device is there: a light runs down the tail, up his chest to the collar, and the eye lights."""
    s = cat.sit('mid', ears=('up', 'up'), eyes='wide' if i > 4 else 'open', lit=i > 4)
    tail = [(39, 25), (37, 30), (40, 36), (36, 41), (30, 41.4)]
    if i < 4:
        x, y = tail[i + 1]
        s.dots('t', *[q for q in kit.ell(x, y, 2.6, 2.6) if s.get(*q) in 'kshd']).dots('w', (int(x) - 1, int(y) - 1))
    for f in (lambda x: x, lambda x: 43 - x):                        # the line up his chest, the same on both sides
        path = [(13, 41), (13, 40), (13, 39), (14, 38), (15, 38), (16, 38), (20, 38), (20, 37), (20, 36), (19, 35), (18, 34), (18, 33), (18, 32), (18, 31), (19, 30), (20, 29)]
        n = {3: 5, 4: 11}.get(i, 16 if i > 4 else 0)
        s.dots('C', *[(f(a), b) for a, b in path[:n]])
        if n:
            s.dots('c', *[(f(a), b) for a, b in path[max(0, n - 4):n]])
    if i > 4:
        s.row('c', 26, 17, 27)
    return s


W = lambda n, *a, **k: dressed(lambda: getattr(moves, n)(*a, **k), False)
P = lambda n, *a, **k: dressed(lambda: getattr(moves, n)(*a, **k), True)
C = lambda n, *a, **k: (lambda: getattr(cat, n)(*a, **k))
FRAMES = {}


def add(group, floor, **pics):
    """One group shares one middle, so he never shifts inside a move. floor: the row the edge is on."""
    for n, f in pics.items():
        FRAMES[n] = f, floor, group


for d, side in ((1, 'r'), (-1, 'l')):
    add('walk' + side, 42, **{'walk%s%d' % (side, i): W('walk', i, d) for i in range(4)})
    add('walk' + side, 42, **{'stand' + side: W('walk', 0, d, still=True)})
up = ('up', 'up')
add('sit', 43, sit=C('sit'), sit_blink=C('sit', eyes='shut'), sit_wag1=C('sit', wag=-1), sit_wag2=C('sit', wag=-2), sit_wag3=C('sit', wag=1),
    sit_ear1=C('sit', ears=('up', 'half')), sit_ear2=C('sit', ears=('half', 'up')), sit_listen=C('sit', ears=('out', 'up'), lit=True),
    sit_alert=C('sit', ears=up, eyes='wide', lit=True), sit_happy=C('sit', ears=up, eyes='happy'), sit_happy2=C('sit', ears=up, eyes='happy', wag=-2),
    sit_sleepy=C('sit', eyes='half', mouth='flat'), yawn=C('sit', ears=('half', 'out'), eyes='shut', mouth='open'),
    neck=lambda: with_neck(), neck_shut=lambda: with_neck(eyes='shut'),
    lick0=P('lick', 0), lick1=P('lick', 1), wipe0=P('wipe', 0), wipe1=P('wipe', 1), wipe2=P('wipe', 2),
    **{'charge%d' % i: (lambda i=i: charge(i)) for i in range(6)})
add('loaf', 44, loaf=C('loaf', bends=2), loaf_blink=C('loaf', bends=2, eyes='shut'), loaf_tail=C('loaf', bends=3),
    loaf_happy=C('loaf', bends=3, eyes='happy'), loaf_sleepy=C('loaf', bends=1, eyes='half'), loaf_shut=C('loaf', bends=1, eyes='shut'),
    loaf_alert=C('loaf', bends=3, eyes='wide', lit=True, ears=up))
add('lie', 27, lie=C('lie'), lie_wag1=C('lie', wag=-1), lie_wag2=C('lie', wag=-2), lie_wag3=C('lie', wag=1), lie_blink=C('lie', eyes='shut'),
    lie_happy=C('lie', eyes='happy'), lie_alert=C('lie', eyes='wide', lit=True, ears=up))
add('sleep', 30, sleep0=C('sleep', 0, 0), sleep1=C('sleep', 1, 0), sleep2=C('sleep', 1, 1), sleep3=C('sleep', 0, 1), sleep_ear=C('sleep', 0, 0, twitch=1))

pics, missing = {}, []
for n, (f, floor, group) in FRAMES.items():
    try:
        pics[n] = f().g
    except (AttributeError, KeyError, TypeError) as e:
        missing.append('%s (%s)' % (n, e))

# He touches the edge with the coat in the last row above it. The middle of that is the point he stands on.
span = {}
for n, g in pics.items():
    _, floor, group = FRAMES[n]
    xs = [x for (x, y), c in g.items() if y == floor - 1 and c in 'kshd']
    assert xs, n + ' does not touch its floor'
    a, b = span.get(group, (999, -999))
    span[group] = min(a, min(xs)), max(b, max(xs) + 1)


def pack(rows):
    """Runs: a count (left out when it is 1) and a letter. '/' ends a row."""
    out = []
    for r in rows:
        i, r = 0, r.rstrip('.')
        while i < len(r):
            j = i
            while j < len(r) and r[j] == r[i]:
                j += 1
            out.append((str(j - i) if j - i > 1 else '') + r[i])
            i = j
        out.append('/')
    return ''.join(out)[:-1]


frames = {}
for n, g in pics.items():
    _, floor, group = FRAMES[n]
    # The outline under his feet goes: the edge itself is that line. Only the tail of the lying cat hangs below it.
    g = {(x, y): c for (x, y), c in g.items() if y < floor or (group == 'lie' and x >= 46)}
    x0, y0 = min(x for x, _ in g), min(y for _, y in g)
    x1, y1 = max(x for x, _ in g) + 1, max(y for _, y in g) + 1
    a, b = span[group]
    rows = [''.join(g.get((x, y), '.') for x in range(x0, x1)) for y in range(y0, y1)]
    # ax, ay: from the top left of the picture to the point he stands on. foot: half the width of what touches the edge.
    frames[n] = dict(w=x1 - x0, h=y1 - y0, ax=(a + b) // 2 - x0, ay=floor - y0, foot=(b - a + 1) // 2, px=pack(rows))

info = dict(palette={k: '#%02x%02x%02x' % v for k, v in kit.palette().items()}, stride=5)
os.makedirs(os.path.join(HERE, 'art'), exist_ok=True)
with open(os.path.join(HERE, 'art', 'dot-art.js'), 'w') as f:
    f.write('// Made by tools/import_art.py from the drawing source. Do not edit by hand.\nvar DOT_ART = {\n')
    for k, v in info.items():
        f.write('%s:%s,\n' % (json.dumps(k), json.dumps(v, separators=(',', ':'))))
    f.write('"frames":{\n' + ',\n'.join('%s:%s' % (json.dumps(k), json.dumps(v, separators=(',', ':'))) for k, v in frames.items()))
    f.write('\n}};\nif (typeof module !== "undefined") module.exports = DOT_ART;\n')
print('%d pictures' % len(frames))
if missing:
    print('not drawn yet: ' + ', '.join(missing))

if '--sheet' in sys.argv:                                            # all of them on an edge, to look at
    from PIL import Image, ImageDraw
    pal, cw, ch, k, cols = kit.palette(), 66, 62, 3, 8
    im = Image.new('RGB', (cols * cw * k, -(-len(frames) // cols) * ch * k), (31, 17, 18))
    d = ImageDraw.Draw(im)
    for i, (n, fr) in enumerate(frames.items()):
        ox, oy = (i % cols) * cw + 33, (i // cols) * ch + 46
        d.rectangle([(ox - 30) * k, oy * k, (ox + 30) * k, oy * k + 2], fill=(110, 70, 70))
        d.text(((ox - 30) * k, (oy - 45) * k), n, fill='white')
        for y, row in enumerate(fr['px'].split('/')):
            x, num = 0, ''
            for c in row:
                if c.isdigit():
                    num += c
                    continue
                m = int(num or 1)
                if c != '.':
                    X, Y = (ox - fr['ax'] + x) * k, (oy - fr['ay'] + y) * k
                    d.rectangle([X, Y, X + m * k - 1, Y + k - 1], fill=pal[c])
                x, num = x + m, ''
    im.save(sys.argv[sys.argv.index('--sheet') + 1])
