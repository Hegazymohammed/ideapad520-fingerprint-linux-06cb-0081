"""Clean up 0081 images for NBIS: remove row/column offset noise, smooth, normalise local contrast, upscale."""
import numpy as np


def _box(a, r, axis):
    k = np.ones(2 * r + 1) / (2 * r + 1)
    pad = [(0, 0), (0, 0)]
    pad[axis] = (r, r)
    a = np.pad(a, pad, mode='reflect')
    return np.apply_along_axis(lambda v: np.convolve(v, k, mode='valid'), axis, a)


def blur(a, r):
    return _box(_box(a, r, 0), r, 1)


def enhance(px: bytes, w: int = 112, h: int = 112, scale: float = 1.6, invert: bool = False,
            local: int = 8, smooth: int = 1) -> tuple:
    a = np.frombuffer(px, np.uint8)[:w * h].reshape(h, w).astype(np.float64)
    a -= a.mean(axis=1, keepdims=True)  # row offsets (horizontal streaks)
    a -= a.mean(axis=0, keepdims=True)  # column offsets
    if smooth:
        a = blur(a, smooth)
    m = blur(a, local)
    s = np.sqrt(blur((a - m) ** 2, local)) + 1e-3
    a = np.clip((a - m) / s, -2.5, 2.5)  # local zero-mean / unit-variance
    if invert:
        a = -a
    if scale > 1:  # bilinear upscale
        ys = np.linspace(0, h - 1, int(round(h * scale)))
        xs = np.linspace(0, w - 1, int(round(w * scale)))
        a = np.array([np.interp(xs, np.arange(w), row) for row in a])
        a = np.array([np.interp(ys, np.arange(h), col) for col in a.T]).T
    out = ((a + 2.5) * (255 / 5.0)).astype(np.uint8)
    return out.shape[1], out.shape[0], out.tobytes()
