#!/usr/bin/env python3
"""Count NBIS minutiae libfprint finds in an image, for preprocessing variants; saves binarized PGMs.
usage: minutiae_count.py img.pgm [outdir]"""
import ctypes as C, os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
fp = C.CDLL('libfprint-2.so.2'); gl = C.CDLL('libglib-2.0.so.0'); vp = C.c_void_p
class GPtrArray(C.Structure): _fields_ = [('pdata', C.POINTER(vp)), ('len', C.c_uint)]
fp.fp_image_new.restype = vp; fp.fp_image_new.argtypes = [C.c_int, C.c_int]
fp.fp_image_get_data.restype = C.POINTER(C.c_ubyte); fp.fp_image_get_data.argtypes = [vp, C.POINTER(C.c_size_t)]
fp.fp_image_get_binarized.restype = C.POINTER(C.c_ubyte); fp.fp_image_get_binarized.argtypes = [vp, C.POINTER(C.c_size_t)]
fp.fp_image_get_minutiae.restype = C.POINTER(GPtrArray); fp.fp_image_get_minutiae.argtypes = [vp]
CB = C.CFUNCTYPE(None, vp, vp, vp)
fp.fp_image_detect_minutiae.argtypes = [vp, vp, CB, vp]
fp.fp_image_detect_minutiae_finish.argtypes = [vp, vp, vp]
gl.g_main_context_iteration.argtypes = [vp, C.c_int]
def count(w, h, px):
    img = fp.fp_image_new(w, h); n = C.c_size_t()
    C.memmove(fp.fp_image_get_data(img, C.byref(n)), px, w * h)
    done = []
    @CB
    def cb(src, res, data): done.append(fp.fp_image_detect_minutiae_finish(src, res, None))
    fp.fp_image_detect_minutiae(img, None, cb, None)
    while not done: gl.g_main_context_iteration(None, 1)
    m = fp.fp_image_get_minutiae(img)
    b = fp.fp_image_get_binarized(img, C.byref(n))
    return (m.contents.len if m else -1), bytes(b[:n.value]) if b else b''
import match_test_prep as P
src = sys.argv[1]; out = sys.argv[2] if len(sys.argv) > 2 else None
variants = [dict(scale=s, smooth=m, local=l) for s in (1.4, 1.6, 1.8, 2.0) for m in (0, 1) for l in (8, 12)]
for kw in variants:
    w, h, px = P.prep_enh(src, **kw)
    m, b = count(w, h, px)
    tag = '-'.join('%s%g' % (k[:2], v) for k, v in kw.items())
    print('%-22s -> %3d minutiae' % (tag, m))
    if out and b:
        open(f'{out}/enh-{tag}.pgm', 'wb').write(b'P5\n%d %d\n255\n' % (w, h) + px)
        open(f'{out}/bin-{tag}.pgm', 'wb').write(b'P5\n%d %d\n255\n' % (w, h) + b)
