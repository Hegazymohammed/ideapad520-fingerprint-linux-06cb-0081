"""Image preprocessing shared by the matcher tests and the bridge."""
def read_pgm(p):
    d = open(p, 'rb').read(); parts = d.split(b'\n', 3); w, h = map(int, parts[1].split())
    return w, h, parts[3][:w * h]
def process(w, h, px, scale=2, invert=False, stretch=True):
    if stretch:  # robust contrast stretch (2nd..98th percentile)
        s = sorted(px); lo, hi = s[len(s) // 50], s[-len(s) // 50]
        px = bytes(min(255, max(0, (v - lo) * 255 // max(1, hi - lo))) for v in px)
    if invert:
        px = bytes(255 - v for v in px)
    if scale > 1:
        W, H = w * scale, h * scale; out = bytearray(W * H)
        for Y in range(H):
            y = min(Y / scale, h - 1.001); y0 = int(y); fy = y - y0
            r0, r1 = y0 * w, (y0 + 1) * w
            for X in range(W):
                x = min(X / scale, w - 1.001); x0 = int(x); fx = x - x0
                a = px[r0 + x0] + (px[r0 + x0 + 1] - px[r0 + x0]) * fx
                c = px[r1 + x0] + (px[r1 + x0 + 1] - px[r1 + x0]) * fx
                out[Y * W + X] = int(a + (c - a) * fy)
        w, h, px = W, H, bytes(out)
    return w, h, px
def prep(p, scale=2, invert=False, stretch=True):
    return process(*read_pgm(p), scale, invert, stretch)


def prep_enh(p, **kw):
    import enhance0081
    w, h, px = read_pgm(p)
    return enhance0081.enhance(px, w, h, **kw)
