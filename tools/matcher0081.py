"""Small-sensor fingerprint matcher for 06cb:0081 images (112x112, ~315 dpi).

SIFT keypoints on the cleaned image, Lowe ratio test, then a RANSAC similarity transform
(rotation + translation, scale near 1). The score is the number of geometrically consistent
matches. A template is a list of feature sets from several enroll touches; a probe is
scored against each and the best score counts. Each point counts once.
"""
import cv2
import numpy as np

import enhance0081

RATIO = 0.75
RANSAC_PX = 6.0
_sift = cv2.SIFT_create(contrastThreshold=0.02, edgeThreshold=12)


def prepare(px: bytes, w: int = 112, h: int = 112, scale: float = 2.0):
    w2, h2, img = enhance0081.enhance(px, w, h, scale=scale, smooth=0, local=10)
    img = np.frombuffer(img, np.uint8).reshape(h2, w2)
    return img


def features(px: bytes, w: int = 112, h: int = 112):
    img = prepare(px, w, h)
    kp, des = _sift.detectAndCompute(img, None)
    pts = np.float32([k.pt for k in kp]) if kp else np.zeros((0, 2), np.float32)
    return pts, des


def score_pair(a, b) -> int:
    pa, da = a
    pb, db = b
    if da is None or db is None or len(da) < 3 or len(db) < 3:
        return 0
    knn = cv2.BFMatcher(cv2.NORM_L2).knnMatch(da, db, k=2)
    good = [m[0] for m in knn if len(m) == 2 and m[0].distance < RATIO * m[1].distance]
    if len(good) < 4:
        return 0
    src = np.float32([pa[m.queryIdx] for m in good])
    dst = np.float32([pb[m.trainIdx] for m in good])
    M, inl = cv2.estimateAffinePartial2D(src, dst, method=cv2.RANSAC, ransacReprojThreshold=RANSAC_PX,
                                         maxIters=2000, confidence=0.995)
    if M is None or inl is None:
        return 0
    s = float(np.hypot(M[0, 0], M[1, 0]))
    if not 0.85 < s < 1.15:  # same sensor, same resolution: scale must stay ~1
        return 0
    # Count each place once, on both sides: SIFT can report one place several times.
    ok = inl.ravel().astype(bool)
    return min(len({tuple(p) for p in src[ok]}), len({tuple(p) for p in dst[ok]}))


def score_template(template, probe) -> int:
    return max((score_pair(probe, t) for t in template), default=0)

# Chosen from 11 genuine / 4 impostor touches (2026-12-21): template best-of-5 genuine >= 41,
# impostor <= 4 (mirror-image stand-ins <= 5). 25 leaves a wide margin on both sides.
THRESHOLD = 25


def quality_ok(px: bytes, w: int = 112, h: int = 112) -> bool:
    """Reject blank or near-blank frames (no finger: std ~4; real touches: 30-47)."""
    a = np.frombuffer(px, np.uint8)[:w * h].reshape(h, w).astype(np.float64)
    a -= a.mean(axis=1, keepdims=True)
    return a.std() >= 20


def matches(template, probe) -> bool:
    return score_template(template, probe) >= THRESHOLD
