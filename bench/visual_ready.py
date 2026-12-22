#!/usr/bin/env python3
"""Time-to-visually-ready for one X11 window, without storing any frame.

Grabs the window (ffmpeg x11grab -window_id) at 10 fps, downscaled to 64x40
grey, entirely in memory. Reports the time of the last frame that differed by
more than --threshold from its predecessor, once the image has been stable for
--stable seconds. Frames are never written to disk (privacy: chat content).
Usage: visual_ready.py --window-id <id> [--t0 <epoch seconds of launch>]
"""
import argparse, subprocess, time

W, H = 64, 40

def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--window-id", required=True); ap.add_argument("--t0", type=float, default=None)
    ap.add_argument("--threshold", type=float, default=0.01); ap.add_argument("--stable", type=float, default=3.0)
    ap.add_argument("--timeout", type=float, default=60)
    a = ap.parse_args()
    t0 = a.t0 or time.time()
    p = subprocess.Popen(["ffmpeg", "-loglevel", "error", "-f", "x11grab", "-window_id", a.window_id, "-framerate", "10",
                          "-i", ":0", "-vf", f"scale={W}:{H},format=gray", "-f", "rawvideo", "-"], stdout=subprocess.PIPE)
    prev, last_change = None, time.time()
    while True:
        buf = p.stdout.read(W * H)
        now = time.time()
        if len(buf) < W * H or now - t0 > a.timeout: break
        if prev is not None:
            diff = sum(1 for x, y in zip(buf, prev) if abs(x - y) > 24) / (W * H)
            if diff > a.threshold: last_change = now
        prev = buf
        if now - last_change >= a.stable: break
    p.kill()
    print(f"visually_ready_s={last_change - t0:.2f}")

if __name__ == "__main__":
    main()
