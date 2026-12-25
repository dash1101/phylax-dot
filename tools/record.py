"""Film the web demo, picture by picture, with its own clock: python3 tools/record.py out.mp4 [seed] (needs playwright and ffmpeg).

The pointer in the film is drawn by this script; the page itself does not have it. A log of every step goes next to the film
and is checked: whole steps, feet on an edge, no picture that moves without a step."""
import functools, http.server, json, os, subprocess, sys, threading
from playwright.sync_api import sync_playwright

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUT, SEED, FPS = sys.argv[1], sys.argv[2] if len(sys.argv) > 2 else '5', 60
DRY = '--dry' in sys.argv
W, H = 1280, 1010


class Quiet(http.server.SimpleHTTPRequestHandler):
    def log_message(self, *a):
        pass


srv = http.server.ThreadingHTTPServer(('127.0.0.1', 0), functools.partial(Quiet, directory=ROOT))
threading.Thread(target=srv.serve_forever, daemon=True).start()
POINTER = '''() => { const s = document.createElement('div'); s.id = 'filmpointer';
 s.innerHTML = '<svg width="22" height="30" viewBox="0 0 22 30"><path d="M2 2v22l5.5-5 3.6 8.4 4-1.7-3.6-8.2H19z" fill="#fff" stroke="#111" stroke-width="1.8" stroke-linejoin="round"/></svg>';
 s.style.cssText = 'position:fixed;left:0;top:0;z-index:2147483600;pointer-events:none;margin:-2px 0 0 -2px'; document.documentElement.appendChild(s); }'''


def ease(t):
    return t * t * (3 - 2 * t)


with sync_playwright() as p:
    b = p.chromium.launch()
    g = b.new_context(viewport=dict(width=W, height=H)).new_page()
    g.goto('http://127.0.0.1:%d/web/index.html?film=1&pace=0.3&seed=%s' % (srv.server_port, SEED))
    g.evaluate(POINTER)
    ff = None if DRY else subprocess.Popen(['ffmpeg', '-y', '-loglevel', 'error', '-f', 'image2pipe', '-c:v', 'mjpeg', '-r', str(FPS), '-i', '-', '-c:v', 'libx264', '-preset', 'slow', '-crf', '20',
                                            '-pix_fmt', 'yuv420p', '-movflags', '+faststart', OUT], stdin=subprocess.PIPE)
    n, log, at = 0, [], [90, 300]

    def shot(event=None):
        global n
        v = g.evaluate('''([t, x, y]) => { window.filmTime = t; document.getElementById('filmpointer').style.transform = `translate(${x}px,${y}px)`; dot.tick();
          const v = dot.view, l = dot.engine.under(); return Object.assign({t, edge: l && [l.x0, l.x1, l.y]}, v); }''', [n * 1000 / FPS, at[0], at[1]])
        log.append(v)
        if ff:
            ff.stdin.write(g.screenshot(type='jpeg', quality=96))
        n += 1
        return v

    def to(x, y, sec):
        a = tuple(at)
        k = int(sec * FPS)
        for i in range(1, k + 1):
            e = ease(i / k)
            at[0], at[1] = a[0] + (x - a[0]) * e, a[1] + (y - a[1]) * e
            g.mouse.move(at[0], at[1])
            shot()

    def wait(sec, until=None):
        for i in range(int(sec * FPS)):
            v = shot()
            if until and until(v):
                return True
        return until is None

    def middle(sel):
        r = g.evaluate('s => { const r = document.querySelector(s).getBoundingClientRect(); return [r.x, r.y, r.width, r.height] }', sel)
        return r

    rest = lambda v: v['mode'] == 'rest'
    marks = {}
    wait(.7)
    to(1100, 975, 1.1); marks['chase'] = n; wait(6, rest); wait(.5)
    to(260, 960, 1.0); wait(5, rest); wait(.4)
    c = middle('.card:nth-child(2)'); marks['card'] = n
    to(c[0] + c[2] * .6, c[1] - 40, 1.0); wait(7, rest)
    marks['wash'] = n; wait(12, lambda v: v['state'] == 'wash'); wait(3.2)
    to(c[0] + c[2] * .6, c[1] - 120, .5)
    marks['sleep'] = n; wait(24, lambda v: v['phase'] == 'sleep' and v['mode'] == 'rest'); wait(3)
    r = middle('#plug'); marks['device'] = n
    to(r[0] + r[2] / 2, r[1] + r[3] / 2, 1.2); wait(.2); g.mouse.down(); g.mouse.up(); wait(8, lambda v: v['mode'] == 'rest' and v['state'] != 'charge' and v['light'] == 4); wait(3)
    if ff:
        ff.stdin.close(); ff.wait()
    b.close()
json.dump(dict(marks=marks, log=log), open(OUT + '.json', 'w'))
bad = 0
for a, v in zip(log, log[1:]):
    if not v['visible'] or not a['visible']:
        continue
    if v['mode'] in ('rest', 'walk', 'wait') and v['edge'] and v['y'] != v['edge'][2]:
        bad += 1; print('off the edge', v)
    if a['mode'] == v['mode'] and v['mode'] in ('rest', 'walk', 'wait') and a['y'] == v['y']:
        d = abs(v['x'] - a['x'])
        if d not in (0, 10) or (d and a['frame'] == v['frame']):
            bad += 1; print('slides', a['x'], v['x'], a['frame'], v['frame'], v['t'])
print('%.1f s, %d pictures, %d faults, marks %s' % (n / FPS, n, bad, {k: round(q / FPS, 1) for k, q in marks.items()}))
