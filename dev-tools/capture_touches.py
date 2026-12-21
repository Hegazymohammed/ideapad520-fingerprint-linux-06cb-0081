#!/usr/bin/env python3
"""Capture N separate touches into captures/<name>/touchNN.pgm (one image per touch).
usage: capture_touches.py <name> <count> [seconds-per-touch]"""
import os
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import pv_env  # noqa: E402
import lib0081  # noqa: E402

name, count = sys.argv[1], int(sys.argv[2])
per_touch = float(sys.argv[3]) if len(sys.argv) > 3 else 30
out = os.path.join(pv_env.ROOT, 'captures', name)
os.makedirs(out, exist_ok=True)

lib0081.open_session()
try:
    for n in range(1, count + 1):
        print('[%s] touch %d/%d: place your finger' % (name, n, count), flush=True)
        frames = lib0081.capture(per_touch)
        if frames is None:
            print('  no finger, stopping')
            break
        px = lib0081.finger_image(frames)
        lib0081.write_pgm(os.path.join(out, 'touch%02d.pgm' % n), px)
        print('  saved touch%02d.pgm, lift your finger' % n, flush=True)
        lib0081.wait_finger_off()
        time.sleep(0.3)
finally:
    lib0081.close_session()
print('done:', out)
