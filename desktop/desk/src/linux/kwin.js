// Runs inside KWin, and only while Dot runs: Dot loads it when he starts and takes it out when he stops. No setting is changed.
// It tells Dot where the pointer, the screens and the windows are: places only, no titles and no program names.
// It asks for nothing, changes nothing, and when Dot does not answer any more it stops by itself.
var sent = 0, heard = 0, lost = 0, places = "", point = "", still = 0;
var timer = new QTimer();

function r(g) { return Math.round(g.x) + " " + Math.round(g.y) + " " + Math.round(g.width) + " " + Math.round(g.height); }

function look() {
    var out = "v " + workspace.virtualScreenSize.width + " " + workspace.virtualScreenSize.height + "\n";
    var here = workspace.currentDesktop, act = workspace.currentActivity, i, s, w;
    var screens = workspace.screens;
    for (i = 0; i < screens.length && i < 12; i++) {
        s = screens[i];
        out += "s " + r(s.geometry) + " " + r(workspace.clientArea(KWin.MaximizeArea, s, here)) + "\n";
    }
    var list = workspace.stackingOrder, from = Math.max(0, list.length - 80);
    for (i = from; i < list.length; i++) {
        w = list[i];
        if (w && (w.popupWindow || w.appletPopup || w.notification || w.criticalNotification) && !w.hidden && !w.deleted) {
            out += "m " + r(w.frameGeometry) + "\n";         // a menu, a tip, a message: he stays behind it
            continue;
        }
        if (!w || !w.managed || !(w.normalWindow || w.dialog || w.utility) || w.minimized || w.hidden || w.deleted) continue;
        if (!w.onAllDesktops && w.desktops.length && w.desktops.indexOf(here) < 0) continue;
        if (w.activities.length && w.activities.indexOf(act) < 0) continue;
        var studio = [w.desktopFileName, w.resourceClass, w.resourceName].some(function (n) { return String(n).toLowerCase() === "app.novalabs.rpcstudio"; });
        out += "w " + String(w.internalId).replace(/[^0-9a-f]/gi, "").slice(0, 12) + " " + r(w.frameGeometry) + " " + (w.active ? "a" : "") + (w.fullScreen ? "f" : "") + (studio ? "s" : "") + "-\n";
    }
    return out;
}

function tick() {
    if (sent - heard > 8) {
        // Dot is busy or gone. Wait quietly; after half a minute without a word he is gone.
        timer.interval = 500;
        if (++lost > 60) timer.stop();
        return;
    }
    var c = workspace.cursorPos, p = "p " + Math.round(c.x) + " " + Math.round(c.y) + "\n";
    var l = look();
    if (l === places && p === point) {
        // Nothing moves: look less often, down to twice a second.
        if (++still === 40) timer.interval = 150;
        if (still === 200) timer.interval = 500;
        return;
    }
    var text = l === places ? p : l + p;
    places = l; point = p;
    if (still >= 40) timer.interval = 40;
    still = 0; sent++;
    callDBus("app.phylaxlabs.Dot", "/Dot", "app.phylaxlabs.Dot.Places", "Look", text, function () { heard = sent; if (lost) { lost = 0; still = 0; timer.interval = 40; } });
}

timer.interval = 40;
timer.timeout.connect(tick);
timer.start();
tick();
