# Dot

A small white cat who lives on your desktop, and on web pages. He comes after the pointer, sits down beside it, washes, yawns and falls asleep. He walks on the top edges of windows and page elements and lies on them with his tail hanging down. He is the mascot of Phylax.

Drawings and code are our own. He uses no network. There is no license yet.

| Folder | What is in it |
|---|---|
| `engine/dot.js` | What he does and where he is. No drawing, no clock, no system in it. The web page and the desktop program run this same file. |
| `art/` | His pictures as letters, made by `tools/import_art.py` |
| `web/` | Dot on a web page, and the demo |
| `desktop/` | The desktop program: `desk` knows the systems, `dot` ties everything together |
| `tests/` | Tests of the engine and of the web page. The desktop's tests are in `desktop/` |
| `PROTOCOL.md` | How RPC Studio tells him that a device is connected |

## Try the web demo

    python3 -m http.server -d . 8000        # then open http://localhost:8000/web/

Sizes 1, 1.5, 2 and 3. One and a half is sharp on screens with double pixels; on others it is a little soft. `web/dot-web.js` says at its top how to put him on a page.

## On the desktop

On Debian 13 or newer, copy the one file `dist/phylax-dot` to the computer and run it once. It installs into your own folder, without administrator rights:

    chmod +x phylax-dot && ./phylax-dot install

Or build it, which needs Rust:

    cd desktop && cargo build --release && ./target/release/phylax-dot install

Then `phylax-dot start`, or Dot in the menu of programs. If your shell does not find it, it is `~/.local/bin/phylax-dot`.

    phylax-dot start | stop | status
    phylax-dot stay | come          stay where you are; come along again
    phylax-dot yarn | treat         throw him a ball; give him a treat
    phylax-dot later 30|60|tomorrow come back in so many minutes, or tomorrow at six
    phylax-dot size 1|1.5|2|auto    auto, the default, is 1 times the scale of the display
    phylax-dot follow often|seldom  how much he comes along with the pointer; seldom unless you ask
    phylax-dot name NAME
    phylax-dot autostart on|off     off unless you ask for it
    phylax-dot look                 what he sees, and for each window whether he can sit on it and why not; no titles
    phylax-dot uninstall            takes everything away again

The same is in the menu of his head beside the clock. On KDE that is a StatusNotifierItem; GNOME shows it only with an extension.

**Going and coming.** Sent away or told to come back later, he chases a red point off the screen; that takes about three to four seconds from the middle of a screen. He comes back from the side with something he found, shows it, and it fades. When the window you work in fills the screen he comes along the panel instead; if that is lower than he is, he comes without a find. With less motion there is no point and no find. A signal or the end of the session stops him at once.

**Yarn and treats.** Only when you ask for them. The ball falls, rolls along the edges and is put away after half a minute at the latest. He does not get hungry, sad or ill, and clicks go through the things as they go through him.

**Following.** When the pointer has come to rest somewhere else he looks up, then he walks over on the edge he is on, stops beside it and rests a good while. Small moves do not count. To another edge he hops only when his own does not lead there, and then not again for a while.

**Menus.** On KDE he is drawn behind open menus, tips and messages, because KWin says where they are. On X11 and Windows he does not come to the front while one is open.

**Windows.** When the pointer has rested for a while he visits the top edge of a window by himself, walks along it, sits or lies down there, and comes back later. He stands on the edge, so he covers nothing inside that window, and his tail stays away from the corners with the buttons and out of the window you work in. He leaves when another window covers his place, or some seconds after you start to work in the window he sits on. He needs 41 of his pixels of free screen above a window, so maximized windows have no room for him; then he rests in the panel. He cannot see typing itself: the active window counts as the one that is worked in.

Every pixel of his is a whole number of screen pixels here, so on a screen without scaling 1.5 looks the same as 2, and the menu offers only small and large there. A medium between them is offered from a scale of 1.75.

He never takes the focus. Clicks go through him, except when the pointer has rested on him for a quarter of a second: then a click is a scratch, and scrolling there does nothing until the pointer moves off him. He goes away in full screen, sleeps while the battery saver is on or animations are switched off, and sleeps without a timer of his own.

**Typing.** On a web page he keeps off the field that has the focus. On the desktop no system tells a program where the text cursor is. So when the pointer comes to rest he leaves the whole window you work in, and when that window fills the screen he curls up on the panel, or goes away if there is none. While the pointer moves he may walk across it.

### What each system allows

| System | Pointer | Window edges | Full screen, battery saver |
|---|---|---|---|
| KDE Plasma 6 on Wayland | yes | yes | yes |
| Linux on X11 | yes | yes | yes |
| Windows 10 and 11 | yes | yes | yes |
| macOS | yes | yes, without any permission | yes |
| GNOME and other Wayland desktops | no | no | battery saver only |

Where there is no pointer and no window to see, he walks and sleeps along the lower edge of the screen. On those desktops he also cannot notice a full screen program or the window you type in, so he may be in the way there. A GNOME extension could change that later.

**How it works on Wayland.** Wayland does not tell programs where the pointer or other windows are. KWin, KDE's window manager, runs small scripts that may know both. Dot hands it one (`desktop/desk/src/linux/kwin.js`) when he starts and takes it out when he stops. It sends places only, over the session bus of this computer, and stops by itself if Dot disappears. No KDE setting is changed. He draws himself in one X11 window through XWayland, because that kind of window may place itself, lies on top and can let clicks through; the same code serves plain X11. Drawing him inside KWin would have been possible too, but a mistake there would take the whole desktop with it. XWayland must be there (it is by default).

**Why Rust with a small JavaScript engine.** Rust builds for all three systems and needs no toolkit here: the Linux program is one file of about 1.7 MB. QuickJS inside it runs `engine/dot.js`, so there is one cat, not two that drift apart. There is no browser engine.

Measured on a server, on X11 without a real screen: 0.05 to 0.1 percent of one core asleep, about 2 percent moving back and forth, 7.5 MB of memory. That is his own process. On KDE the small script inside KWin looks 25 times a second while something moves and twice a second when nothing does; what that costs has not been measured.

### Unsigned programs

The programs are not signed yet. That costs money and is a decision for later. Until then:
- **Windows** shows "Windows protected your PC" for a downloaded copy. "More info", then "Run anyway" starts it. Some virus scanners distrust unsigned programs.
- **macOS** refuses a downloaded copy at first. It can be allowed under System Settings, Privacy & Security, "Open Anyway". A copy built on the same Mac starts normally.

Nobody should have to learn to click such warnings away, so sign the programs before giving them to customers.

## What has been tested, and what has not

**Built and run, on Debian 13 without a screen**
- The engine, by itself, with fixed seeds.
- The web demo in headless Chromium, with mouse, touch, less motion, and no timer while he sleeps.
- The Linux program on a real X server (Xvfb): panel, windows that move and close, clicks through him, petting, focus, full screen, a device through the link, install and uninstall.
- The KDE part against a stand-in: a real session bus, the real KWin script, but not KWin.
- Half hours of somebody at work on six ordinary desktops, in fast time: he visits windows and never rests in the way.
- The menu beside the clock, over a real session bus, with a stand-in that keeps the menu the way Plasma 6.3.6 does by its source.
- The link on Linux.

**Only type checked, never built into a program or run**
- Windows: window, tray menu, named pipe.
- macOS: window, menu, socket.

**Never run**
- KDE Plasma 6.3.6 on Wayland has run him on one real computer with one unscaled screen, up to 0.2.1, with the menu beside the clock. Not seen there yet: everything new since then, several screens, scaled screens, the power profile.
- GNOME and other Wayland desktops, X11 with a real window manager and compositor.
- Other browsers, real phones.
- The CI file `.github/workflows/ci.yml`.

First steps on a real KDE desktop: `phylax-dot look` should say "KDE on Wayland" and list the screens. Then `phylax-dot run --say` lets him out in the terminal and tells what he does; Ctrl+C sends him away.

## New drawings

    python3 tools/import_art.py PATH/TO/THE/ART/FOLDER --sheet look.png

`look.png` shows every picture on its edge. Two things are drawn here and not in the art folder: the headset round his neck while he washes, so that the paw reaches the ear, and the light that runs through him when a device connects.

`tools/record.py` films the web demo.

## Tests

    node tests/engine.test.js
    node tests/follow.js                    # how well he comes along and how calmly, in numbers
    python3 tests/web_test.py               # needs playwright
    cd desktop && cargo test                # needs Xvfb and dbus-daemon for the larger ones, which are skipped without

## Plan: phylaxlabs.app and RPC Studio

**The website.**
- Copy `engine/dot.js` and `art/dot-art.js` unchanged, together about 110 KB before compression, and load them after everything else on the page.
- Mark a few edges he may use: cards, not text. Keep him off forms and off the FCC notice, warnings and prices.
- One switch in the footer, remembered. Asleep from the start for people who asked for less motion.
- Begin on one page, look at it on a phone, then decide about the others.

**RPC Studio.** He stays a program of his own.
- Studio's side of `PROTOCOL.md`: connected, gone, and where its window is.
- Later a "Get Dot" button that opens a page. Studio should not download or start programs by itself.
- The tail light then shows a real device. Signal strength has a place in the protocol already.

**Before other people get him:** a real KDE, Windows and macOS test, signing, a license, and somebody who checks the drawing against known characters.
