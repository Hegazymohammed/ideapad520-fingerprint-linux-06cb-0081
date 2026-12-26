"""Image capture for the Synaptics 06cb:0081 over python-validity's TLS session.

The capture sequence replays the Lenovo driver (recording-3):
  6677-byte signed capture program -> 0x02 capture command (13729 B) ->
  poll `78 00000000` (status 0001 = no finger yet, 0000 = frame ready) ->
  read the frame in chunks with `78 c0120000` -> after FRAMES frames, `04` stops the capture.
A frame is chunks of [status u16][len u16][u16 0] + rows of 120 bytes; a row is an 8-byte
header (01 fe <row> <frame> b8 fa 11 00) followed by 112 pixels. The image is 112 x 112.
Nothing here writes to the sensor's flash.
"""
import logging
import os
import struct
import time

from validitysensor.usb import usb
from validitysensor.tls import tls
from validitysensor.init_flash import init_flash
from validitysensor.flash import get_flash_info, read_tls_flash
from validitysensor.util import assert_status

BLOBS = os.environ.get('FP0081_BLOBS',
                       os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), 'blobs_81'))
WIDTH = 112
FRAMES = 4
_programs = None
_prog_loaded = False  # the capture program is loaded once per session (resending gives 04aa)


def _load_programs():
    global _programs
    if _programs is None:
        with open(os.path.join(BLOBS, 'enroll_blob_6677.bin'), 'rb') as f:
            prog = f.read()
        with open(os.path.join(BLOBS, 'capture_cmd_13729.bin'), 'rb') as f:
            cmd = f.read()
        _programs = (prog, cmd)
    return _programs


def open_session(attempts: int = 6, clean: bool = True, may_pair: bool = False):
    """Open a session. With clean=True the sensor is first rebooted, so that no capture
    program or capture left running by an earlier (killed) process gets in the way.
    Only pair_0081.py sets may_pair: then a sensor without partitions is formatted and paired."""
    _open(attempts, may_pair)
    if clean:
        try:
            tls.app(b'\x05\x02\x00')
        except Exception:
            pass
        release()
        time.sleep(3)
        _open(attempts)


class NotPaired(Exception):
    pass


def _open(attempts: int = 6, may_pair: bool = False):
    """Open the USB device and an encrypted session with the stored (Linux) pairing.
    Retries while the sensor is still rebooting from a previous session."""
    for i in range(attempts):
        try:
            release()
            tls.reset()
            usb.open(0x06cb, 0x0081)
            if may_pair:
                init_flash()
            elif not get_flash_info().partitions:
                raise NotPaired('the sensor is not paired; it was not changed')
            usb.send_init()
            tls.parse_tls_flash(read_tls_flash())
            tls.open()
            global _prog_loaded
            _prog_loaded = False
            return
        except Exception as e:
            logging.getLogger('fp0081').warning('sensor open attempt %d failed: %r', i + 1, e)
            release()
            if i == attempts - 1 or isinstance(e, NotPaired):
                raise
            time.sleep(2)


def release():
    """Drop the USB handle so the interface is free for the next open."""
    if usb.dev is not None:
        try:
            import usb.util as uutil
            uutil.dispose_resources(usb.dev)
        except Exception:
            pass
    usb.dev = None


def close_session():
    for cmd in (b'\x04', b'\x05\x02\x00'):  # stop capture, reboot sensor to a clean idle state
        try:
            tls.app(cmd)
        except Exception:
            pass
    release()


def frame_pixels(frame: bytes) -> bytes:
    px, off = b'', 0
    while off < len(frame):
        ln, = struct.unpack('<H', frame[off + 2:off + 4])
        body = frame[off + 6:off + 6 + ln]
        off += 6 + ln
        for r in range(0, len(body), 120):
            px += body[r + 8:r + 120]
    return px


def capture(timeout: float, should_continue=lambda: True):
    """Arm the sensor and wait for a finger. Returns a list of FRAMES raw frames, or None on
    timeout / when should_continue() turns False. The last frame is the most settled one."""
    global _prog_loaded
    prog, cmd = _load_programs()
    if not _prog_loaded:
        r = tls.app(prog)
        if r[:2] != b'\xaa\x04':  # 04aa: program already loaded (sensor not rebooted since)
            assert_status(r)
        _prog_loaded = True
    assert_status(tls.app(cmd))
    deadline = time.time() + timeout
    frames = []
    try:
        while len(frames) < FRAMES:
            st = tls.app(b'\x78\x00\x00\x00\x00')
            code, = struct.unpack('<H', st[:2])
            if code not in (0, 1):
                raise Exception('unexpected poll status %04x' % code)
            if code == 1:  # no frame yet
                if time.time() > deadline or not should_continue():
                    return None
                time.sleep(0.03)
                continue
            chunks = []
            while True:
                c = tls.app(b'\x78\xc0\x12\x00\x00')
                assert_status(c)
                chunks.append(c)
                if len(c) < 4806:  # the last chunk of a frame is shorter
                    break
            frames.append(b''.join(chunks))
        return frames
    finally:
        assert_status(tls.app(b'\x04'))


def finger_image(frames) -> bytes:
    """112x112 8-bit grayscale image of the last (settled) frame."""
    px = frame_pixels(frames[-1])
    return px[:WIDTH * WIDTH]


def wait_finger_off(max_wait: float = 5.0):
    """Arm a capture and treat 'no frame within 0.6 s' as the finger being lifted."""
    end = time.time() + max_wait
    while time.time() < end:
        if capture(0.6) is None:
            return True
    return False


def write_pgm(path: str, px: bytes, w: int = WIDTH):
    with open(path, 'wb') as f:
        f.write(b'P5\n%d %d\n255\n' % (w, len(px) // w) + px)
