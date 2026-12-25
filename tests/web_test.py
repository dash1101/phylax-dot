"""Dot on a real page in a headless browser: python3 tests/web_test.py (needs playwright)."""
import functools, http.server, os, sys, threading
from playwright.sync_api import sync_playwright

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))


class Quiet(http.server.SimpleHTTPRequestHandler):
    def log_message(self, *a):
        pass


srv = http.server.ThreadingHTTPServer(('127.0.0.1', 0), functools.partial(Quiet, directory=ROOT))
threading.Thread(target=srv.serve_forever, daemon=True).start()
URL = 'http://127.0.0.1:%d/web/index.html' % srv.server_port
bad = 0


def ok(v, what):
    global bad
    print(('ok   ' if v else 'BAD  ') + what)
    bad += not v


COUNT = '''(() => { window.calls = {timer: 0, frame: 0}; const t = window.setTimeout, r = window.requestAnimationFrame;
 window.setTimeout = (...a) => { calls.timer++; return t(...a); }; window.requestAnimationFrame = f => { calls.frame++; return r(f); };
 window.shift = 0; new PerformanceObserver(l => l.getEntries().forEach(e => window.shift += e.value)).observe({type: 'layout-shift', buffered: true}); })()'''

with sync_playwright() as p:
    b = p.chromium.launch()
    c = b.new_context(viewport=dict(width=1200, height=860))
    g = c.new_page()
    errors, out = [], []
    g.on('pageerror', lambda e: errors.append(str(e)))
    g.on('request', lambda r: out.append(r.url) if not r.url.startswith(('http://127.0.0.1', 'data:')) else None)
    g.add_init_script(COUNT)
    g.goto(URL)
    g.wait_for_timeout(1200)
    ok(g.evaluate('dot.view.visible'), 'he is there')
    g.mouse.move(100, 840); g.mouse.move(1000, 840)
    g.wait_for_timeout(6000)
    x = g.evaluate('dot.view.x')
    ok(abs(abs(x - 1000) - 64) <= 12 and g.evaluate('dot.view.mode') == 'rest', 'came to the pointer and sits beside it (%d)' % x)
    # petting: not on the way through, but after a moment
    y = g.evaluate('dot.view.y')
    g.mouse.move(x, y - 40); g.mouse.down(); g.mouse.up(); g.wait_for_timeout(60)
    ok('pet' not in g.evaluate('dot.view.state'), 'a quick click goes through him')
    g.wait_for_timeout(500); g.mouse.down(); g.mouse.up(); g.wait_for_timeout(80)
    ok('pet' in g.evaluate('dot.view.state'), 'then a click pets him')
    ok(g.evaluate('getComputedStyle(document.querySelector("body > canvas")).pointerEvents') == 'none', 'his picture never takes a click')
    # clicks on a button under him
    g.evaluate('''() => { const r = document.getElementById("plug").getBoundingClientRect(); window.got = 0; document.getElementById("plug").addEventListener("click", () => got++); }''')
    r = g.evaluate('(() => { const r = document.getElementById("plug").getBoundingClientRect(); return [r.x + 20, r.y + 10] })()')
    g.evaluate('window.scrollTo(0, 400)'); g.wait_for_timeout(200)
    g.click('#plug'); g.wait_for_timeout(7000)
    ok(g.evaluate('got') == 1 and g.evaluate('dot.view.light') == 4, 'the button worked and he lit up')
    home = g.evaluate('document.querySelector("[data-dot-home]").getBoundingClientRect().top')
    ok(abs(g.evaluate('dot.view.y') - home) <= 1, 'he is on the Studio stand-in')
    g.mouse.wheel(0, -120); g.wait_for_timeout(500)
    home = g.evaluate('document.querySelector("[data-dot-home]").getBoundingClientRect().top')
    ok(abs(g.evaluate('dot.view.y') - home) <= 1, 'and rides along when the page scrolls')
    g.evaluate('document.querySelector("[data-dot-home]").style.display = "none"; document.body.className = "x"'); g.wait_for_timeout(2500)
    ok(g.evaluate('dot.view.mode') == 'rest' or g.evaluate('dot.view.mode') == 'walk', 'drops down when the edge goes')
    g.evaluate('document.querySelector("[data-dot-home]").style.display = ""')
    # typing
    g.focus('input[type=text]'); g.keyboard.type('hello'); g.wait_for_timeout(3000)
    ok(g.evaluate('''(() => { const r = document.querySelector("input[type=text]").getBoundingClientRect(), v = dot.view; return !v.veiled && (v.x + 52 <= r.left || v.x - 52 >= r.right || v.y <= r.top || v.y - 80 >= r.bottom) })()'''), 'he is not on the field')
    ok(g.evaluate('document.activeElement.type') == 'text', 'and the focus is still there')
    # the switch, and that it is remembered
    g.uncheck('#on'); ok(g.locator('body > canvas').count() == 0, 'switched off: gone')
    g.reload(); g.wait_for_timeout(600); ok(g.locator('body > canvas').count() == 0, 'still off after a reload')
    ok(g.evaluate('calls.timer + calls.frame') == 0, 'and no timer at all')
    g.check('#on'); g.wait_for_timeout(900); ok(g.evaluate('dot.view.visible'), 'back')
    ok(g.evaluate('shift') < 0.0005, 'no layout shift (%s)' % g.evaluate('shift'))
    # asleep: no timers, no frames
    f = c.new_page(); f.add_init_script(COUNT); f.goto(URL + '?film=1')
    f.evaluate('''() => { let t = 0; for (let i = 0; i < 40000 && (i < 5 || dot.view.next !== null); i++) { window.filmTime = t; dot.tick(); t += Math.max(1, dot.view.next || 1); } window.t = t }''')
    ok(f.evaluate('dot.view.phase') == 'sleep' and f.evaluate('dot.view.next') is None, 'falls asleep and asks for no timer (after %d s)' % (f.evaluate('t') / 1000))
    # less motion
    m = b.new_context(viewport=dict(width=1200, height=800), reduced_motion='reduce').new_page(); m.add_init_script(COUNT); m.goto(URL); m.wait_for_timeout(600)
    n = m.evaluate('calls.timer + calls.frame'); s = m.evaluate('dot.view.frame'); m.mouse.move(100, 100); m.mouse.move(900, 500); m.wait_for_timeout(1500)
    ok(s == 'sleep0' and m.evaluate('dot.view.frame') == 'sleep0', 'less motion: asleep from the start and he stays so')
    a = m.evaluate('calls.timer + calls.frame'); m.wait_for_timeout(3000)
    ok(m.evaluate('calls.timer + calls.frame') == a, 'asleep: 3 seconds without one timer or frame')
    # touch
    t = b.new_context(viewport=dict(width=390, height=780), has_touch=True, is_mobile=True, device_scale_factor=3).new_page(); t.goto(URL); t.wait_for_timeout(1200)
    t.touchscreen.tap(60, 770); t.wait_for_timeout(5000)
    ok(abs(t.evaluate('dot.view.x') - 60) < 90, 'touch: he comes to the tap (%d)' % t.evaluate('dot.view.x'))
    ok(t.evaluate('document.documentElement.scrollWidth <= innerWidth'), 'no sideways scroll on a phone')
    ok(not errors and not out, 'no errors, nothing asked from outside %s %s' % (errors, out))
    b.close()
sys.exit(bool(bad))
