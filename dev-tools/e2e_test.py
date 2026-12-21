#!/usr/bin/env python3
"""End-to-end test without fprintd: libfprint's virtual_device driver (in this process, via ctypes)
+ fp0081_bridge (separate process) + the real sensor. Enrolls one finger (5 touches), saves the print
like fprintd would, then runs N verifies. usage: e2e_test.py <workdir> [verifies]"""
import ctypes as C, os, subprocess, sys, threading, time
work = os.path.abspath(sys.argv[1]); nver = int(sys.argv[2]) if len(sys.argv) > 2 else 4
os.makedirs(work + '/fprint', exist_ok=True)
SOCK = '/tmp/fp0081-e2e-%d.sock' % os.getuid(); NEED = work + '/needed'
os.environ['FP_VIRTUAL_DEVICE'] = SOCK
os.environ['FP_VIRTUAL_DEVICE_HOT_SECONDS'] = '-1'  # no overheating pause in long tests
fp = C.CDLL('libfprint-2.so.2'); gl = C.CDLL('libglib-2.0.so.0'); vp = C.c_void_p
class GError(C.Structure): _fields_ = [('domain', C.c_uint32), ('code', C.c_int), ('message', C.c_char_p)]
class GPtrArray(C.Structure): _fields_ = [('pdata', C.POINTER(vp)), ('len', C.c_uint)]
fp.fp_context_new.restype = vp
fp.fp_context_get_devices.restype = C.POINTER(GPtrArray); fp.fp_context_get_devices.argtypes = [vp]
fp.fp_device_get_driver.restype = C.c_char_p; fp.fp_device_get_driver.argtypes = [vp]
fp.fp_device_open_sync.argtypes = [vp, vp, vp]
fp.fp_device_get_finger_status.argtypes = [vp]; fp.fp_device_get_finger_status.restype = C.c_int
fp.fp_print_new.restype = vp; fp.fp_print_new.argtypes = [vp]
PROG = C.CFUNCTYPE(None, vp, C.c_int, vp, vp, C.POINTER(GError))
fp.fp_device_enroll_sync.restype = vp; fp.fp_device_enroll_sync.argtypes = [vp, vp, vp, PROG, vp, C.POINTER(C.POINTER(GError))]
fp.fp_device_verify_sync.argtypes = [vp, vp, vp, vp, vp, C.POINTER(C.c_int), C.POINTER(vp), C.POINTER(C.POINTER(GError))]
fp.fp_print_deserialize.restype = vp; fp.fp_print_deserialize.argtypes = [C.c_char_p, C.c_size_t, vp]
fp.fp_print_serialize.argtypes = [vp, C.POINTER(C.POINTER(C.c_ubyte)), C.POINTER(C.c_size_t), vp]
ctx = fp.fp_context_new(); ds = fp.fp_context_get_devices(ctx).contents
dev = next(ds.pdata[i] for i in range(ds.len) if fp.fp_device_get_driver(ds.pdata[i]) == b'virtual_device')
assert fp.fp_device_open_sync(dev, None, None)
def watch():  # mirror fprintd's finger-needed property into the file the bridge polls
    last = None
    while True:
        v = '1' if fp.fp_device_get_finger_status(dev) & 1 else '0'
        if v != last: open(NEED, 'w').write(v); last = v
        time.sleep(0.1)
threading.Thread(target=watch, daemon=True).start()
env = dict(os.environ, FP0081_DEBUG='0')
br = subprocess.Popen([sys.executable, '-I', os.path.dirname(os.path.abspath(__file__)) + '/fp0081_bridge.py',
                       '--socket', SOCK, '--state', work + '/state', '--fprint-dir', work + '/fprint',
                       '--needed-file', NEED, '--save-probes', work + '/probes'], env=env, stdout=open(work + '/bridge.log', 'a'), stderr=subprocess.STDOUT)
try:
    @PROG
    def prog(d, stage, pr, data, err):
        print('  enroll stage %d/5%s' % (stage, ' (retry: %s)' % err.contents.message.decode() if err else ''), flush=True)
    saved = work + '/fprint/right-index-finger'
    if os.path.exists(saved):
        d = open(saved, 'rb').read(); tpl = fp.fp_print_deserialize(d, len(d), None)
        print('using the print enrolled earlier', flush=True)
    else:
        tpl = None
    if tpl is None:
        print('ENROLL: touch the sensor 5 times with the finger to enroll', flush=True)
        e = C.POINTER(GError)()
        tpl = fp.fp_device_enroll_sync(dev, fp.fp_print_new(dev), None, prog, None, C.byref(e))
        if not tpl:
            print('ENROLL FAILED', e.contents.message.decode() if e else ''); sys.exit(1)
        buf = C.POINTER(C.c_ubyte)(); n = C.c_size_t()
        fp.fp_print_serialize(tpl, C.byref(buf), C.byref(n), None)
        open(work + '/fprint/right-index-finger', 'wb').write(C.string_at(buf, n.value))
        print('ENROLLED, print saved', flush=True)
    for i in range(nver):
        print('VERIFY %d/%d: touch the sensor' % (i + 1, nver), flush=True)
        e = C.POINTER(GError)(); m = C.c_int(0); got = vp()
        fp.fp_device_verify_sync(dev, tpl, None, None, None, C.byref(m), C.byref(got), C.byref(e))
        print('  ->', 'MATCH' if m.value else 'NO MATCH', e.contents.message.decode() if e else '', flush=True)
        time.sleep(1.5)
finally:
    br.terminate(); br.wait()
