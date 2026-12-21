#!/usr/bin/env python3
"""Offline test of libfprint's own matcher (NBIS minutiae + bozorth3, threshold 40) on 0081 images,
through the installed libfprint-2.so and its virtual_image device. No sensor access.

usage: match_test.py [--scale N] [--invert] enroll1.pgm ... -- probe1.pgm ...
Enrolls with the first group (5 stages; extra images cover retries), then verifies every probe.
Run with G_MESSAGES_DEBUG=all to see the bozorth3 scores ("score N/40").
"""
import ctypes as C
import os
import socket
import struct
import sys
import threading
import time

args = sys.argv[1:]
scale, invert, stretch = 1, False, False
while args and args[0].startswith('--'):
    a = args.pop(0)
    if a == '--scale':
        scale = int(args.pop(0))
    elif a == '--invert':
        invert = True
    elif a == '--stretch':
        stretch = True
sep = args.index('--')
enroll_imgs, probes = args[:sep], args[sep + 1:]

SOCK = os.environ.get('FP_VIRTUAL_IMAGE') or '/tmp/fpv-%d-%d.sock' % (os.getuid(), os.getpid())
os.environ['FP_VIRTUAL_IMAGE'] = SOCK


sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import match_test_prep as P  # noqa: E402


ENH = os.environ.get('ENH')  # e.g. ENH='scale=3,local=8' uses enhance0081


def prep(p):
    if ENH is not None:
        kw = dict((k, int(v)) for k, v in (x.split('=') for x in ENH.split(',') if x))
        return P.prep_enh(p, invert=invert, **kw)
    return P.prep(p, scale, invert, stretch)


fp = C.CDLL('libfprint-2.so.2')
go = C.CDLL('libgobject-2.0.so.0')
vp = C.c_void_p


class GError(C.Structure):
    _fields_ = [('domain', C.c_uint32), ('code', C.c_int), ('message', C.c_char_p)]


class GPtrArray(C.Structure):
    _fields_ = [('pdata', C.POINTER(vp)), ('len', C.c_uint)]


fp.fp_context_new.restype = vp
fp.fp_context_get_devices.restype = C.POINTER(GPtrArray)
fp.fp_context_get_devices.argtypes = [vp]
fp.fp_device_get_driver.restype = C.c_char_p
fp.fp_device_get_driver.argtypes = [vp]
fp.fp_device_open_sync.argtypes = [vp, vp, C.POINTER(C.POINTER(GError))]
fp.fp_device_close_sync.argtypes = [vp, vp, C.POINTER(C.POINTER(GError))]
fp.fp_print_new.restype = vp
fp.fp_print_new.argtypes = [vp]
PROGRESS = C.CFUNCTYPE(None, vp, C.c_int, vp, vp, C.POINTER(GError))
fp.fp_device_enroll_sync.restype = vp
fp.fp_device_enroll_sync.argtypes = [vp, vp, vp, PROGRESS, vp, C.POINTER(C.POINTER(GError))]
fp.fp_device_verify_sync.restype = C.c_int
fp.fp_device_verify_sync.argtypes = [vp, vp, vp, vp, vp, C.POINTER(C.c_int), C.POINTER(vp),
                                     C.POINTER(C.POINTER(GError))]

ctx = fp.fp_context_new()
devs = fp.fp_context_get_devices(ctx).contents
dev = next(devs.pdata[i] for i in range(devs.len) if fp.fp_device_get_driver(devs.pdata[i]) == b'virtual_image')


def err_text(e):
    return e.contents.message.decode() if e else ''


def feed(images):
    """Send images to the virtual device; when they run out, send a fatal error to end the op."""
    def run():
        for _ in range(100):
            try:
                s = socket.socket(socket.AF_UNIX)
                s.connect(SOCK)
                break
            except OSError:
                time.sleep(0.05)
        try:
            for w, h, px in images:
                s.sendall(struct.pack('=ii', w, h) + px)
                time.sleep(0.4)
            time.sleep(1.5)
            s.sendall(struct.pack('=ii', -2, 0))
        except OSError:
            pass
    t = threading.Thread(target=run, daemon=True)
    t.start()


def opened():
    e = C.POINTER(GError)()
    assert fp.fp_device_open_sync(dev, None, C.byref(e)), err_text(e)


def closed():
    e = C.POINTER(GError)()
    fp.fp_device_close_sync(dev, None, C.byref(e))


@PROGRESS
def progress(d, stage, pr, data, error):
    print('  enroll stage %d%s' % (stage, ('  (retry: %s)' % err_text(error)) if error else ''), flush=True)


opened()
feed([prep(p) for p in enroll_imgs])
e = C.POINTER(GError)()
template = fp.fp_device_enroll_sync(dev, fp.fp_print_new(dev), None, progress, None, C.byref(e))
closed()
if not template:
    print('ENROLL FAILED:', err_text(e))
    sys.exit(1)
print('ENROLLED')

ok = 0
for p in probes:
    opened()
    feed([prep(p)])
    e = C.POINTER(GError)()
    match = C.c_int(0)
    got = vp()
    fp.fp_device_verify_sync(dev, template, None, None, None, C.byref(match), C.byref(got), C.byref(e))
    closed()
    ok += bool(match.value)
    print('%-40s %s %s' % (os.path.basename(os.path.dirname(p)) + '/' + os.path.basename(p),
                           'MATCH' if match.value else 'no match', err_text(e)), flush=True)
print('matched %d/%d' % (ok, len(probes)))
