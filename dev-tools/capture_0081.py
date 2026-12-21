#!/usr/bin/env python3
"""Capture one raw fingerprint image from a Linux-paired 06cb:0081.

Replays the Lenovo driver's capture sequence (recording-3) over python-validity's TLS session:
  signed capture-program blob (6677 B) -> capture command 02 (13729 B) ->
  poll 78 00000000 until status 00 (finger present) -> read 3 chunks with 78 c0120000 per frame ->
  4 frames -> 04 (stop).
Writes nothing to the sensor's flash. Output: captures/<time>-frame<N>.raw and a .pgm per frame.
"""
import os
import struct
import sys
import time

import pv_env  # noqa: F401
from validitysensor.usb import usb
from validitysensor.tls import tls
from validitysensor.init_flash import init_flash
from validitysensor.flash import read_tls_flash
from validitysensor.util import assert_status

ROOT = pv_env.ROOT
BLOBS = os.path.join(ROOT, 'blobs_81')
OUT = os.path.join(ROOT, 'captures')
os.makedirs(OUT, exist_ok=True)
FRAMES = 4
WAIT_FINGER_S = float(sys.argv[1]) if len(sys.argv) > 1 else 60


def app(b: bytes) -> bytes:
    return tls.app(b)


usb.open(0x06cb, 0x0081)
init_flash()
usb.send_init()
tls.parse_tls_flash(read_tls_flash())
tls.open()
print('TLS session open')


def cleanup():
    # Always leave the sensor idle: stop any capture, then reboot it (like python-validity's atexit).
    for cmd in (b'\x04', b'\x05\x02\x00'):
        try:
            app(cmd)
        except Exception:
            pass


import atexit  # noqa: E402
atexit.register(cleanup)

assert_status(app(open(os.path.join(BLOBS, 'enroll_blob_6677.bin'), 'rb').read()))
rsp = app(open(os.path.join(BLOBS, 'capture_cmd_13729.bin'), 'rb').read())
assert_status(rsp)
print('capture program accepted, reply %d B. Waiting for a finger...' % len(rsp))

stamp = int(time.time())
deadline = time.time() + WAIT_FINGER_S
frames = []
while len(frames) < FRAMES:
    st = app(b'\x78\x00\x00\x00\x00')
    code, = struct.unpack('<H', st[:2])
    if code not in (0, 1):
        raise Exception('unexpected poll status %04x' % code)
    if code == 1:  # 0x0001: no frame yet (waiting for finger)
        if time.time() > deadline:
            print('no finger within %.0f s' % WAIT_FINGER_S)
            break
        time.sleep(0.05)
        continue
    chunks = []
    while True:
        c = app(b'\x78\xc0\x12\x00\x00')
        assert_status(c)
        chunks.append(c)
        if len(c) < 4806:  # last chunk of a frame is shorter (3846 B)
            break
    frame = b''.join(chunks)
    frames.append(frame)
    hdrs = [ch[2:10].hex() for ch in chunks]
    print('frame %d: %d chunks, %d B, chunk headers %s' % (len(frames), len(chunks), len(frame), hdrs))
    with open(os.path.join(OUT, '%d-frame%d.raw' % (stamp, len(frames))), 'wb') as f:
        f.write(frame)

assert_status(app(b'\x04'))
print('capture stopped')

# Render each frame. Chunk = 6-byte header (status, length, 0) + rows of 120 bytes;
# each row = 8-byte header (01 fe <row> <frame> b8 fa 11 00) + 112 pixels. Image: 112 x 112.
def frame_pixels(frame: bytes) -> bytes:
    px, off = b'', 0
    while off < len(frame):
        ln, = struct.unpack('<H', frame[off + 2:off + 4])
        body = frame[off + 6:off + 6 + ln]
        off += 6 + ln
        for r in range(0, len(body), 120):
            px += body[r + 8:r + 120]
    return px


for n, frame in enumerate(frames, 1):
    px = frame_pixels(frame)
    h = len(px) // 112
    path = os.path.join(OUT, '%d-frame%d.pgm' % (stamp, n))
    with open(path, 'wb') as f:
        f.write(b'P5\n112 %d\n255\n' % h + px[:112 * h])
    print('frame %d: 112x%d -> %s' % (n, h, path))
