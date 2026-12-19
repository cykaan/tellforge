# Copyright 2026 Kaan Aykol and the Tellforge contributors (github.com/cykaan/tellforge)
# SPDX-License-Identifier: Apache-2.0
"""Tellforge measurement: open each player in headless Chrome, time loading and count frames.
Runs on the cloud machine's CPU (SwiftShader, no GPU): numbers compare the players with each
other, they are not what a phone with a GPU will show."""
import json, re, subprocess, sys, time, threading, http.server, functools, os
from playwright.sync_api import sync_playwright

ROOT = os.path.join(os.path.dirname(__file__), "..", "dist")
PORT = 8765

class Quiet(http.server.SimpleHTTPRequestHandler):
    extensions_map = {**http.server.SimpleHTTPRequestHandler.extensions_map, ".wasm": "application/wasm", ".js": "text/javascript"}
    def log_message(self, *a): pass

def serve():
    h = functools.partial(Quiet, directory=ROOT)
    http.server.ThreadingHTTPServer(("127.0.0.1", PORT), h).serve_forever()

threading.Thread(target=serve, daemon=True).start()
time.sleep(0.5)

def run(page_url, seconds=10):
    with sync_playwright() as p:
        b = p.chromium.launch(executable_path="/usr/bin/google-chrome", headless=True,
                              args=["--use-angle=swiftshader", "--enable-unsafe-swiftshader", "--ignore-gpu-blocklist"])
        pg = b.new_page(viewport={"width": 1280, "height": 720})
        logs, ready = [], {}
        t0 = time.time()
        def on(msg):
            t = msg.text
            logs.append(t)
            if "rr-ready" in t and "t" not in ready: ready["t"] = time.time() - t0
        pg.on("console", on)
        pg.on("pageerror", lambda e: logs.append("PAGEERROR " + str(e)))
        pg.goto(page_url)
        deadline = time.time() + 120
        while "t" not in ready and time.time() < deadline:
            pg.wait_for_timeout(200)
        if "t" not in ready:
            b.close(); return {"error": "never ready", "logs": logs[-8:]}
        start = len(logs)
        pg.wait_for_timeout(seconds * 1000)
        fps = [float(m.group(1)) for l in logs[start:] for m in [re.search(r"rr-fps ([0-9.]+)", l)] if m]
        shot = "/tmp/rr-" + page_url.split("/")[3] + "-" + page_url.split("?")[1].replace("&","_").replace("=","") + ".png"
        pg.screenshot(path=shot)
        b.close()
        fps = fps[1:] or fps  # drop the first, warming-up second
        return {"ready_s": round(ready["t"], 2), "fps": round(sum(fps) / len(fps), 1) if fps else None, "shot": shot}

results = {}
for player in sys.argv[1].split(","):
    for n in [int(x) for x in sys.argv[2].split(",")]:
        extra = sys.argv[3] if len(sys.argv) > 3 else ""
        r = run(f"http://127.0.0.1:{PORT}/{player}/index.html?n={n}{extra}")
        results[f"{player} n={n}"] = r
        print(player, n, json.dumps(r), flush=True)
json.dump(results, open("/tmp/rr-results.json", "w"), indent=1)
