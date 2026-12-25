#!/usr/bin/env python3
"""Bring the drawn cat into Dot. One step:

    python3 tools/import_art.py PATH/TO/THE/ART/FOLDER [--sheet look.png]

The folder holds the drawing source (kit.py, cat.py, moves.py, moves2.py, play.py, finds.py). This writes art/dot-art.js: every
picture as letters (one letter, one job, see kit.py) with the row he stands on and the middle of his feet.
A picture that is not drawn yet is left out, and the engine then leaves that move out.
To add a move: add its pictures below, then use them in engine/dot.js.
"""
import json, os, sys

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.dont_write_bytecode = True
sys.path.insert(0, os.path.abspath(sys.argv[1]))
import kit, cat                                                      # noqa: E402
import moves2 as m                                                   # noqa: E402
import play                                                          # noqa: E402
import finds                                                         # noqa: E402
m.LEFT[:] = [(35, 42), (42, 42), (46, 37), (43, 31), (45, 26)]       # the tail on the side where cat.sit has it, so it does not change sides


# ---- our own small additions to the art ----

def neck(s, x, y):
    """To wash, he slides the headset down round his neck, so the paw reaches the ear."""
    for cx in (x + 1, x + 15):
        s.part(kit.box(cx, y + 12, 4, 6) - {(cx, y + 12), (cx + 3, y + 12), (cx, y + 17), (cx + 3, y + 17)}, 'a', 'o')
        s.dots('A', *[(cx + 3, j) for j in range(y + 13, y + 17)], (cx + 1, y + 17), (cx + 2, y + 17))


def behind(s, x, y, ears=('up', 'out'), pom=0):
    """The back of his head, with the headset on."""
    band = kit.ell(x + 10, y + 7, 13.5, 11) - kit.ell(x + 10, y + 7, 11.5, 9)
    s.dots('a', *[p for p in band if p[1] < y + 3])
    nape(s, x, y, ears, pom)
    for cx in (x - 4, x + 20):
        s.part(kit.box(cx, y + 1, 4, 8) - {(cx, y + 1), (cx + 3, y + 1), (cx, y + 8), (cx + 3, y + 8)}, 'a', 'd')
        s.dots('A', *[(cx + 3, j) for j in range(y + 2, y + 8)], (cx + 1, y + 8), (cx + 2, y + 8))


nape, m.nape, m.cap = m.nape, behind, lambda *a: {}                  # and no hat


def dressed(f, washing=False):
    """moves2.py dresses him for the season. Here he always has his headset: on his ears, or round his neck to wash."""
    def face(s, x, y, pom=0, twitch=0, **kw):
        if washing:
            neck(s, 18, 15)
        kw.setdefault('ears', ('up', 'out'))
        kw['eyes'] = kw.get('eyes') or 'open'
        cat.head(s, x, y, gear='light' if washing else 'mid', **kw)

    def draw():
        old, m.face = m.face, face
        try:
            return f()
        finally:
            m.face = old
    return draw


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


C = lambda n, *a, **k: (lambda: getattr(cat, n)(*a, **k))
FRAMES = {}


def add(group, floor, mid=None, **pics):
    """One group shares one middle, so he never shifts inside a move. floor: the row the edge is on. mid: the middle, when the art has one."""
    for n, f in pics.items():
        FRAMES[n] = f, floor, group, mid


def side(d, name):
    return dressed(lambda: m.stand(**{**m.GOING[name][1], 'd': d}))


def air(d, down):
    """A leap: stretched out on the way up, the front paws first on the way down."""
    if down:
        return m.stand(d, (17, 26), (33, 29), (41, 15), ((20, 6), (39, 0), (24, 5), (42, 0)), [(13, 25), (8, 21), (7, 14), (9, 8)])
    return m.stand(d, (15, 29), (33, 27), (41, 14), ((5, 3), (44, 7), (9, 1), (40, 5)), [(11, 28), (5, 26), (1.5, 21), (2.5, 14)])


# In moves2.py all pictures share one place: sitting he is in the middle of column 28, facing left everything is turned over (64 wide).
for d, n, x in ((1, 'r', 28), (-1, 'l', 36)):
    add('side', 44, x, **{'walk%s%d' % (n, i): dressed(lambda i=i, d=d: m.walk8(i, d)) for i in range(8)})
    add('side', 44, x, **{'stand' + n: dressed(lambda d=d: m.walk8(1, d, rest=True, slow=1)), 'leap' + n: dressed(lambda d=d: air(d, 0)), 'land' + n: dressed(lambda d=d: air(d, 1))})
    add('side', 44, x, **{'rise%s1' % n: side(d, 'rise2'), 'rise%s2' % n: side(d, 'rise3'), 'down%s1' % n: side(d, 'sitA'), 'down%s2' % n: side(d, 'sitB')})
for d, n, x in ((1, 'r', 28), (-1, 'l', 36)):                        # play.py: with the yarn, at his meal, and the gallop
    for name, count in ('pounce', 3), ('bat', 3), ('eat', 3), ('run', 4):
        add('side', 44, x, **{'%s%s%d' % (name, n, i): dressed(lambda f=getattr(play, name), i=i, d=d: f(i, d)) for i in range(count)})
HOLD = {}                                                            # where his teeth are, for what he carries
for d, n, x in ((1, 'r', 28), (-1, 'l', 36)):
    add('side', 44, x, **{'carry%s%d' % (n, i): dressed(lambda i=i, d=d: finds.carry(i, d)) for i in range(8)},
        **{'%s%s%d' % (name, n, i): dressed(lambda f=getattr(finds, name), i=i, d=d: f(i, d)) for name in ('drop', 'proud') for i in range(2)})
    HOLD.update({'carry%s%d' % (n, i): finds.mouth(i, d, 0) for i in range(8)})
    HOLD['drop%s0' % n] = finds.mouth_drop(d, 0)
add('thing', 44, 32, laser0=lambda: finds.laser(0), laser1=lambda: finds.laser(1), **{n: getattr(finds, n) for n in finds.THINGS})
add('thing', 44, 32, yarn_loose=lambda: play.yarn(0, loose=True), treat=lambda: play.treat(), treat_half=lambda: play.treat(half=True),
    **{'yarn%d' % i: (lambda i=i: play.yarn(i)) for i in range(4)})
add('side', 44, 28, turn1=side(1, 'turn1'))
add('side', 44, 29, **{'away%d' % i: dressed(lambda i=i: m.going('away%d' % i)) for i in range(1, 6)})
add('side', 44, 36, turn2=side(-1, 'back1'))
add('side', 44, 28, neck=dressed(lambda: m.seat(), True), neck_shut=dressed(lambda: m.seat(eyes='shut'), True),
    **{'w_' + n: dressed(lambda n=n: m.wash(n), True) for n in m.WASH})
up = ('up', 'up')
add('sit', 43, sit=C('sit'), sit_blink=C('sit', eyes='shut'), sit_wag1=C('sit', wag=-1), sit_wag2=C('sit', wag=-2), sit_wag3=C('sit', wag=1),
    sit_ear1=C('sit', ears=('up', 'half')), sit_ear2=C('sit', ears=('half', 'up')), sit_listen=C('sit', ears=('out', 'up'), lit=True),
    sit_alert=C('sit', ears=up, eyes='wide', lit=True), sit_happy=C('sit', ears=up, eyes='happy'), sit_happy2=C('sit', ears=up, eyes='happy', wag=-2),
    sit_sleepy=C('sit', eyes='half', mouth='flat'), 
    **{'yawn%d' % i: C('yawn', i, 'mid') for i in range(4)},
    **{'charge%d' % i: (lambda i=i: charge(i)) for i in range(6)})
add('loaf', 44, loaf=C('loaf', bends=2), loaf_blink=C('loaf', bends=2, eyes='shut'), loaf_tail=C('loaf', bends=3),
    loaf_happy=C('loaf', bends=3, eyes='happy'), loaf_sleepy=C('loaf', bends=1, eyes='half'), loaf_shut=C('loaf', bends=1, eyes='shut'),
    loaf_alert=C('loaf', bends=3, eyes='wide', lit=True, ears=up))
add('lie', 27, lie=C('lie'), lie_wag1=C('lie', wag=-1), lie_wag2=C('lie', wag=-2), lie_wag3=C('lie', wag=1), lie_blink=C('lie', eyes='shut'),
    lie_happy=C('lie', eyes='happy'), lie_alert=C('lie', eyes='wide', lit=True, ears=up))
add('sleep', 30, sleep0=C('sleep', 0, 0), sleep1=C('sleep', 1, 0), sleep2=C('sleep', 1, 1), sleep3=C('sleep', 0, 1), sleep_ear=C('sleep', 0, 0, twitch=1))

pics, missing = {}, []
for n, (f, floor, group, _) in FRAMES.items():
    try:
        pics[n] = f().g
    except (AttributeError, KeyError, TypeError) as e:
        missing.append('%s (%s)' % (n, e))

# He touches the edge with the coat in the last row above it. The middle of that is the point he stands on.
span = {}
for n, g in pics.items():
    _, floor, group, mid = FRAMES[n]
    xs = [x for (x, y), c in g.items() if y == floor - 1 and c in 'kshd']
    assert xs or n[:4] in ('leap', 'runr', 'runl') or group == 'thing', n + ' does not touch its floor'
    if not xs:
        span.setdefault(group, (mid, mid))
        continue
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
    _, floor, group, mid = FRAMES[n]
    # The outline under his feet goes: the edge itself is that line. Only the tail of the lying cat hangs below it.
    g = {(x, y): c for (x, y), c in g.items() if y < floor or (group == 'lie' and x >= 46)}
    x0, y0 = min(x for x, _ in g), min(y for _, y in g)
    x1, y1 = max(x for x, _ in g) + 1, max(y for _, y in g) + 1
    a, b = span[group]
    rows = [''.join(g.get((x, y), '.') for x in range(x0, x1)) for y in range(y0, y1)]
    if mid is None:
        mid = (a + b) // 2
    xs = [x for (x, y), c in g.items() if y == floor - 1 and c in 'kshd'] or [mid]
    # ax, ay: from the top left of the picture to the point he stands on. feet: from there to the ends of what touches the edge.
    frames[n] = dict(w=x1 - x0, h=y1 - y0, ax=mid - x0, ay=floor - y0, feet=[min(xs) - mid, max(xs) + 1 - mid], px=pack(rows))
    if n in HOLD:
        frames[n]['hold'] = [round(HOLD[n][0] - mid), round(HOLD[n][1] - floor)]

info = dict(palette={k: '#%02x%02x%02x' % v for k, v in kit.palette().items()}, stride=m.V)
os.makedirs(os.path.join(HERE, 'art'), exist_ok=True)
with open(os.path.join(HERE, 'art', 'dot-art.js'), 'w') as f:
    f.write('// Made by tools/import_art.py from the drawing source. Do not edit by hand.\nvar DOT_ART = {\n')
    for k, v in info.items():
        f.write('%s:%s,\n' % (json.dumps(k), json.dumps(v, separators=(',', ':'))))
    f.write('"frames":{\n' + ',\n'.join('%s:%s' % (json.dumps(k), json.dumps(v, separators=(',', ':'))) for k, v in frames.items()))
    f.write('\n}};\nif (typeof module !== "undefined") module.exports = DOT_ART;\n')
from PIL import Image                                                # noqa: E402
icon = cat.sit().image(3, kit.palette())                             # the program's icon
icon = icon.crop(icon.getbbox())
im = Image.new('RGBA', (128, 128))
im.paste(icon, ((128 - icon.width) // 2, (128 - icon.height) // 2))
im.save(os.path.join(HERE, 'art', 'icon.png'))
head = {(x, y): c for (x, y), c in cat.sit().g.items() if y < 25 and x < 36}       # beside the clock: only his head
x0, y0, x1 = min(x for x, _ in head), min(y for _, y in head), max(x for x, _ in head) + 1
one = Image.new('RGBA', (32, 32))
for (x, y), c in head.items():
    one.putpixel((x - x0 + (32 - x1 + x0) // 2, y - y0 + 4), tuple(kit.palette()[c]) + (255,))
with open(os.path.join(HERE, 'art', 'tray.bin'), 'wb') as f:         # 22, 32, 44 and 64 wide, alpha first
    for n in (22, 32, 44, 64):
        q = one.resize((n, n), Image.NEAREST) if n % 32 == 0 else one.resize((n * 8, n * 8), Image.NEAREST).resize((n, n), Image.BOX)
        f.write(b''.join(bytes((a, r, g, b)) for r, g, b, a in q.getdata()))
        if n == 64 and '--sheet' in sys.argv:
            one.resize((256, 256), Image.NEAREST).save(sys.argv[sys.argv.index('--sheet') + 1] + '.tray.png')
print('%d pictures' % len(frames))
if missing:
    print('not drawn yet: ' + ', '.join(missing))

if '--sheet' in sys.argv:                                            # all of them on an edge, to look at
    from PIL import ImageDraw
    pal, cw, ch, k, cols = kit.palette(), 74, 62, 2, 11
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
