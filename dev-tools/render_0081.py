#!/usr/bin/env python3
"""Render saved raw 0081 frames (captures/*-frameN.raw) to PGM and one side-by-side PNG."""
import glob, os, struct, sys, zlib
sys.path.insert(0, os.path.dirname(__file__))
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
stamp = sys.argv[1]
def frame_pixels(frame):
    px, off = b'', 0
    while off < len(frame):
        ln, = struct.unpack('<H', frame[off + 2:off + 4]); body = frame[off + 6:off + 6 + ln]; off += 6 + ln
        for r in range(0, len(body), 120): px += body[r + 8:r + 120]
    return px
frames = [frame_pixels(open(p, 'rb').read()) for p in sorted(glob.glob(f'{ROOT}/captures/{stamp}-frame*.raw'))]
for n, px in enumerate(frames, 1):
    open(f'{ROOT}/captures/{stamp}-frame{n}.pgm', 'wb').write(b'P5\n112 %d\n255\n' % (len(px) // 112) + px)
S, w, h = 3, 112, len(frames[0]) // 112
W, H = (w * len(frames) + 4 * len(frames)) * S, h * S
rows = []
for y in range(H):
    r = bytearray()
    for px in frames:
        lo, hi = min(px), max(px); line = px[(y // S) * w:(y // S) * w + w]
        for x in range(w): r += bytes([int((line[x] - lo) * 255 / max(1, hi - lo))]) * S
        r += b'\xff' * (4 * S)
    rows.append(b'\x00' + bytes(r[:W]))
c = lambda t, d: struct.pack('>I', len(d)) + t + d + struct.pack('>I', zlib.crc32(t + d) & 0xffffffff)
out = f'{ROOT}/captures/{stamp}-preview.png'
open(out, 'wb').write(b'\x89PNG\r\n\x1a\n' + c(b'IHDR', struct.pack('>IIBBBBB', W, H, 8, 0, 0, 0, 0)) + c(b'IDAT', zlib.compress(b''.join(rows))) + c(b'IEND', b''))
print(out, f'{w}x{h} x {len(frames)} frames')
