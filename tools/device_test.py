#!/usr/bin/env python3
"""Plays the game on a connected device or emulator and saves screenshots.

    python tools/build_apk.py --version 0.1.0 --update-url http://10.0.2.2:8123/update.json --out build/old.apk
    python tools/build_apk.py --version 0.1.1 --update-url http://10.0.2.2:8123/update.json --out build/new.apk
    python tools/device_test.py play build/old.apk build/new.apk shots
    python tools/device_test.py update build/old.apk build/new.apk shots

"update" offers the new package on a local server and lets the app update
itself. 10.0.2.2 is how an emulator sees its host.
"""

import hashlib
import http.server
import json
import re
import subprocess
import sys
import threading
import time
from pathlib import Path

APP = "io.github.tomiroba.pottery"
PORT = 8123
asked = []


def adb(*args, binary=False, check=True):
    r = subprocess.run(["adb", *map(str, args)], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=120)
    if check and r.returncode:
        sys.exit(f"adb {args}: {r.stdout.decode(errors='replace')}")
    return r.stdout if binary else r.stdout.decode(errors="replace").replace("\r", "").strip()


def shell(cmd, **kw):
    return adb("shell", cmd, **kw)


class Device:
    def __init__(self, out):
        self.out = out
        out.mkdir(parents=True, exist_ok=True)
        self.api = int(shell("getprop ro.build.version.sdk"))
        self.w, self.h = map(int, re.findall(r"(\d+)x(\d+)", shell("wm size"))[-1])
        self.density = int(re.findall(r"(\d+)", shell("wm density"))[-1]) / 160
        print(f"Android API {self.api}, {self.w}x{self.h}, density {self.density}")

    def shot(self, name):
        remote = "/data/local/tmp/shot.png"
        shell(f"screencap -p {remote}")
        adb("pull", remote, self.out / f"{name}.png")

    def tap(self, x, y):
        shell(f"input tap {int(x)} {int(y)}")

    def nodes(self):
        """Texts and positions of everything on screen."""
        shell("uiautomator dump /data/local/tmp/ui.xml", check=False)
        xml = shell("cat /data/local/tmp/ui.xml", check=False)
        found = []
        for n in re.findall(r"<node [^>]*>", xml):
            a = dict(re.findall(r'([\w-]+)="([^"]*)"', n))
            b = list(map(int, re.findall(r"-?\d+", a.get("bounds", ""))))
            if len(b) == 4:
                found.append((a.get("text") or a.get("content-desc") or "", (b[0] + b[2]) / 2, (b[1] + b[3]) / 2))
        return found

    def press(self, *labels, tries=6, required=True):
        for _ in range(tries):
            for text, x, y in self.nodes():
                if text.lower() in [l.lower() for l in labels]:
                    self.tap(x, y)
                    time.sleep(1.5)
                    return True
            time.sleep(1)
        if required:
            self.shot("failed")
            self.check()
            sys.exit(f"{labels} not found, on screen: {[n[0] for n in self.nodes() if n[0]]}")
        return False

    def start(self):
        shell(f"am start -W -n {APP}/.MainActivity")

    def version(self):
        return re.search(r"versionName=(\S+)", shell(f"dumpsys package {APP}"))[1]

    def check(self):
        log = adb("logcat", "-d")
        (self.out / "logcat.txt").write_text(log, "utf-8")
        ours = [l for l in log.splitlines() if re.search(r"FATAL EXCEPTION|Fatal signal|E/Glinka|E Glinka|AndroidRuntime: ", l)]
        crashed = [l for l in ours if APP in l or "Glinka" in l or "FATAL" in l]
        if crashed:
            sys.exit("Errors in the log:\n" + "\n".join(ours[:40]))


def serve(apk, version):
    data = apk.read_bytes()
    info = {
        "tag_name": f"v{version}",
        "assets": [{
            "name": "glinka.apk", "size": len(data), "digest": "sha256:" + hashlib.sha256(data).hexdigest(),
            "browser_download_url": f"http://10.0.2.2:{PORT}/glinka.apk",
        }],
    }

    class Handler(http.server.BaseHTTPRequestHandler):
        def do_GET(self):
            if self.path.endswith("/update.json"):
                asked.append(self.path)
            body = json.dumps(info).encode() if self.path.endswith(".json") else data
            self.send_response(200)
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            # Slow enough to see the animation.
            step = len(body) if self.path.endswith(".json") else len(body) // 40 + 1
            for i in range(0, len(body), step):
                self.wfile.write(body[i:i + step])
                time.sleep(0 if step == len(body) else 0.2)

        def log_message(self, *a):
            print("server:", a[1])

    s = http.server.ThreadingHTTPServer(("0.0.0.0", PORT), Handler)
    threading.Thread(target=s.serve_forever, daemon=True).start()


def main():
    part, (old, new, out) = sys.argv[1], map(Path, sys.argv[2:5])
    d = Device(out)
    adb("uninstall", APP, check=False)
    adb("install", old)
    # Android explains full screen apps once, on top of the game.
    shell("settings put secure immersive_mode_confirmations confirmed", check=False)
    adb("logcat", "-c")
    {"play": play, "update": update}[part](d, new)
    d.check()
    print("Everything works, version", d.version())


def play(d, _):
    """The game is a single surface: it is played by position, in the units of its interface."""
    k = min(d.density, d.w / 350, d.h / 600)
    column = min(d.w / k - 20, 520)
    left, right = d.w / k / 2 - column / 2, d.w / k / 2 + column / 2

    def tap(x, up, wait=2.0):
        d.tap(x * k, d.h - up * k)
        time.sleep(wait)

    def stored(key):
        found = re.search(rf"(?:^|\n|&#10;){key}=(\d+)", shell(f"cat /data/data/{APP}/shared_prefs/game.xml", check=False))
        return found and int(found[1])

    def stage():
        """What the game has stored: nothing, or 0 shaping, 1 baking, 2 painting."""
        return stored("work")

    def reach(wanted, seconds, act=lambda: None):
        """Emulators without a graphics card draw a few pictures a second, so nothing here relies on the clock."""
        end = time.time() + seconds
        while time.time() < end:
            if stage() == wanted:
                return
            act()
            time.sleep(1)
        d.shot("failed")
        d.check()
        sys.exit(f"The game did not get to stage {wanted}, but is at {stage()}")

    adb("root", check=False)
    time.sleep(3)
    adb("wait-for-device")
    # From the touch of the icon to the first page of the story.
    shell(f"am start -n {APP}/.MainActivity")
    for i in range(8):
        d.shot(f"0-start-{i}")
    time.sleep(8)
    d.shot("1-story")
    if (d.out / "1-story.png").stat().st_size < 60_000:
        sys.exit("The first page looks empty")
    for _ in range(3):
        tap(right - 95, 52, 4)
    d.shot("2-orders")
    # Leads on from a page of the story too.
    reach(0, 60, lambda: tap(d.w / k / 2, 59, 4))
    time.sleep(6)
    # The first tool, in case one touch too many chose another.
    tap(left + 35, 52)
    d.shot("3-lesson")
    # "Next" in the bubble of the first lesson. Its height depends on the text.
    for down in range(140, 230, 10):
        d.tap((right - 62) * k, down * k)
        time.sleep(3)
        if (stored("lesson") or 0) & 1:
            break
    else:
        d.shot("failed")
        sys.exit("The first lesson can not be closed")
    d.shot("3-second-lesson")
    for up in (330, 400):
        shell(f"input swipe {d.w * .72:.0f} {d.h - up * k:.0f} {d.w * .82:.0f} {d.h - up * k:.0f} 500")
        time.sleep(1.5)
    d.shot("4-shaped")
    tap(right - 60, 297, 1)
    d.shot("5-baking")
    reach(2, 60)
    time.sleep(6)
    d.shot("6-baked")
    tap(left + 133, 179, 3)
    d.shot("7-colored")
    # The back button leads home and never loses the vase.
    shell("input keyevent 4")
    time.sleep(3)
    d.shot("8-home")
    shell("input keyevent 3")
    time.sleep(2)
    d.start()
    time.sleep(3)
    d.shot("9-returned")
    shell(f"am force-stop {APP}")
    d.start()
    time.sleep(9)
    d.shot("10-restarted")
    if not shell(f"pidof {APP} || ps | grep {APP}"):
        sys.exit("The game is not running")


def update(d, new):
    serve(new, "0.1.1")
    if d.api >= 26:
        shell(f"appops set {APP} REQUEST_INSTALL_PACKAGES allow")
    else:
        shell("settings put secure install_non_market_apps 1")
        shell("settings put global install_non_market_apps 1", check=False)
    d.start()
    for i in range(3):
        time.sleep(3)
        d.shot(f"8-update-{i}")
    time.sleep(6)
    d.shot("9-install")
    for _ in range(6):
        if d.version() == "0.1.1":
            break
        d.press("Next", "Install", "Update", tries=2, required=False)
        time.sleep(3)
    if d.version() != "0.1.1":
        d.shot("failed")
        d.check()
        sys.exit("The app did not update itself")
    d.start()
    time.sleep(9)
    d.shot("10-updated")
    if len(asked) < 2:
        sys.exit("The new version did not look for updates")


if __name__ == "__main__":
    main()
