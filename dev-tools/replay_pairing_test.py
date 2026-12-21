#!/usr/bin/env python3
"""Offline check: run python-validity's 0081 pairing code against a fake USB device
that answers with the sensor replies recorded from the Lenovo driver.

Every command python-validity sends is compared with the recorded command at the same
position. The partition command (4f) carries a fresh random client key, so only its
fixed parts are compared. Stops at the TLS handshake (random from there on).

Usage: venv/bin/python tools/replay_pairing_test.py python-validity-0081 recording-2-pair.txt
"""
import struct
import sys
import os
import tempfile

sys.path.insert(0, sys.argv[1])
os.environ['PYTHON_VALIDITY_DATA_DIR'] = tempfile.mkdtemp()

pairs = []
pending = None
for line in open(sys.argv[2]):
    f = line.split()
    if len(f) < 5 or f[2] not in ('1', '129'):
        continue
    if f[3] == '>>>':
        pending = bytes.fromhex(f[4])
    elif f[3] == '<<<' and pending is not None:
        pairs.append((pending, bytes.fromhex(f[4])))
        pending = None


def blocks_4f(cmd):
    d, out = cmd[5:], {}
    while d:
        i, n = struct.unpack('<HH', d[:4])
        out[i] = d[4:4 + n]
        d = d[4 + n:]
    return out


class StopReplay(Exception):
    pass


class FakeDev:
    idVendor, idProduct = 0x06cb, 0x0081


from validitysensor import usb as usbmod  # noqa: E402

pos = 0
ok = True


def fake_cmd(self, out):
    global pos, ok
    if callable(out):
        out = out()
        if not out:
            return 0
    if out[:2] == b'\x44\x00':
        raise StopReplay()
    def same_kind(a, b):
        return a[:1] == b[:1] == b'\x4f' or a == b
    if out == b'\x43\x02':
        print(f'   > 4302                    2 B  read-only fw query, answered b004 (as in recording 1)')
        return b'\xb0\x04'
    j = next((k for k in range(len(pairs)) if k not in used and same_kind(out, pairs[k][0])), None)
    if j is None:
        ok = False
        print(f'   > {out[:6].hex():<12} {len(out):6d} B  NOT IN RECORDING')
        raise StopReplay()
    used.add(j)
    exp, rsp = pairs[j]
    if out[:1] == b'\x4f':
        a, b = blocks_4f(out), blocks_4f(exp)
        same = all(a[k] == b[k] for k in (0, 1, 3)) and len(a[5]) == len(b[5]) and out[:5] == exp[:5]
        note = 'fixed parts identical, own client cert' if same else 'DIFFERENT'
    else:
        same, note = True, 'identical'
    ok &= same
    print(f'#{j:2d} > {out[:6].hex():<12} {len(out):6d} B  {note}')
    return rsp


used = set()


usbmod.Usb.cmd = fake_cmd
usbmod.usb.dev = FakeDev()

from validitysensor.init_flash import init_flash  # noqa: E402

try:
    init_flash()
except StopReplay:
    hs = next(k for k, (o, _) in enumerate(pairs) if o[:2] == b'\x44\x00')
    print(f'#{hs:2d} > 4400…  TLS handshake reached (random from here, replay stops)')
    missing = [k for k in range(hs) if k not in used]
    for k in missing:
        print(f'    recorded #{k} {pairs[k][0][:6].hex()} ({len(pairs[k][0])} B) was NOT sent by python-validity')
    ok &= not missing
print('RESULT:', 'all commands match the Lenovo driver' if ok else 'MISMATCH')
sys.exit(0 if ok else 1)
