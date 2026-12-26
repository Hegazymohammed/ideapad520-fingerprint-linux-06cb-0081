#!/usr/bin/env python3
"""fp0081-bridge: lets stock fprintd use the Synaptics 06cb:0081 sensor.

fprintd runs libfprint's virtual_device driver (env FP_VIRTUAL_DEVICE=<socket>). That driver
waits for text commands; `SCAN <id>` means "finger <id> was scanned", and a verify succeeds
only when <id> equals the id fprintd stored at enrollment. This bridge:
  * waits until fprintd reports finger-needed (D-Bus), and only then arms the sensor,
  * captures an image, matches it on the host (matcher0081), and sends `SCAN <id>`:
      - an id whose template is referenced by fprintd's stored prints, if the finger matches it,
      - otherwise a short-lived candidate id (used to build a template during enrollment;
        a candidate can never pass a verify, because fprintd never stored that id).
Nothing is ever sent while fprintd is not waiting for a finger, so no stale scan can be queued.
The socket must live in a root-only directory: whoever can write to it can claim a scan.
"""
import argparse
import glob
import logging
import os
import secrets
import socket
import subprocess
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import pv_env  # noqa: E402,F401  (python-validity path, data dir)
import lib0081  # noqa: E402
import matcher0081 as M  # noqa: E402

CANDIDATE_TTL = 180  # s: an unreferenced template older than this is dropped
CANDIDATE_MAX_IMAGES = 8
IDLE_CLOSE = 30  # s without finger-needed before the sensor is put back to idle

log = logging.getLogger('fp0081')


class Templates:
    def __init__(self, state_dir, fprint_dir, probe_dir=None):
        self.probe_dir = probe_dir
        self.dir = os.path.join(state_dir, 'templates')
        self.fprint_dir = fprint_dir
        os.makedirs(self.dir, mode=0o700, exist_ok=True)
        self.cache = {}  # id -> list of features

    def ids(self):
        return [d for d in os.listdir(self.dir) if d.startswith('fp0081-')]

    def features(self, tid):
        files = sorted(glob.glob(os.path.join(self.dir, tid, '*.raw')))
        if tid not in self.cache or len(self.cache[tid]) != len(files):
            self.cache[tid] = [M.features(open(f, 'rb').read()) for f in files]
        return self.cache[tid]

    def referenced(self):
        """ids that appear in prints fprintd has stored (i.e. completed enrollments)."""
        blob = b''
        for f in glob.glob(os.path.join(self.fprint_dir, '**'), recursive=True):
            if os.path.isfile(f):
                try:
                    blob += open(f, 'rb').read()
                except OSError:
                    pass
        return {t for t in self.ids() if t.encode() in blob}

    def add_image(self, tid, px):
        d = os.path.join(self.dir, tid)
        os.makedirs(d, mode=0o700, exist_ok=True)
        n = len(glob.glob(os.path.join(d, '*.raw')))
        with open(os.path.join(d, '%02d.raw' % n), 'wb') as f:
            f.write(px)
        return n + 1

    def gc(self, referenced):
        for t in self.ids():
            if t in referenced:
                continue
            if time.time() - os.path.getmtime(os.path.join(self.dir, t)) > CANDIDATE_TTL:
                for f in glob.glob(os.path.join(self.dir, t, '*')):
                    os.remove(f)
                os.rmdir(os.path.join(self.dir, t))
                self.cache.pop(t, None)
                log.info('dropped unused candidate %s', t)

    def decide(self, px):
        """Return the id to report for this image."""
        probe = M.features(px)
        if self.probe_dir:
            os.makedirs(self.probe_dir, mode=0o700, exist_ok=True)
            with open(os.path.join(self.probe_dir, '%d.raw' % time.time()), 'wb') as f:
                f.write(px)
        referenced = self.referenced()
        self.gc(referenced)
        best = (0, None, False)
        for t in referenced:
            scores = [M.score_pair(probe, f) for f in self.features(t)]
            # One lucky comparison is not enough, if there is more than one picture to compare with.
            confirmed = sum(s >= M.THRESHOLD for s in scores) >= min(2, len(scores))
            best = max(best, (max(scores, default=0), t, confirmed), key=lambda x: x[0])
        if best[0] >= M.THRESHOLD and best[2]:
            log.info('match %s (score %d)', best[1], best[0])
            return best[1]
        log.info('no enrolled match (best score %d)', best[0])
        cand = (0, None)
        for t in set(self.ids()) - referenced:
            s = M.score_template(self.features(t), probe)
            cand = max(cand, (s, t), key=lambda x: x[0])
        if cand[0] >= M.THRESHOLD:
            tid = cand[1]
        else:
            tid = 'fp0081-' + secrets.token_hex(8)
        if len(self.features(tid) if tid in self.ids() else []) < CANDIDATE_MAX_IMAGES:
            n = self.add_image(tid, px)
            log.info('candidate %s now has %d image(s)', tid, n)
        os.utime(os.path.join(self.dir, tid))
        return tid


class DbusNeeded:
    """fprintd's finger-needed property, without D-Bus-activating fprintd."""
    def __call__(self):
        try:
            r = subprocess.run(['busctl', '--system', 'call', 'org.freedesktop.DBus', '/org/freedesktop/DBus',
                                'org.freedesktop.DBus', 'NameHasOwner', 's', 'net.reactivated.Fprint'],
                               capture_output=True, text=True, timeout=3)
            if r.stdout.strip() != 'b true':
                return False
            r = subprocess.run(['busctl', '--system', 'get-property', 'net.reactivated.Fprint',
                                '/net/reactivated/Fprint/Device/0', 'net.reactivated.Fprint.Device',
                                'finger-needed'], capture_output=True, text=True, timeout=3)
            return r.stdout.strip() == 'b true'
        except Exception:
            return False


class FileNeeded:
    """Test mode: finger-needed is the content ('1') of a file written by the test harness."""
    def __init__(self, path):
        self.path = path

    def __call__(self):
        try:
            return open(self.path).read().strip() == '1'
        except OSError:
            return False


def send(sock_path, cmd):
    s = socket.socket(socket.AF_UNIX)
    s.settimeout(3)
    s.connect(sock_path)
    s.sendall(cmd.encode())
    s.close()
    log.info('sent %s', cmd)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('--socket', default='/run/fprintd-0081/sock')
    ap.add_argument('--state', default='/var/lib/fp0081')
    ap.add_argument('--fprint-dir', default='/var/lib/fprint')
    ap.add_argument('--needed-file', help='test mode instead of D-Bus')
    ap.add_argument('--poll', type=float, default=0.3)
    ap.add_argument('--save-probes', help='debug: keep every probe image in this directory')
    a = ap.parse_args()
    h = logging.StreamHandler(sys.stdout)
    h.setFormatter(logging.Formatter('%(asctime)s %(message)s'))
    log.addHandler(h)
    log.setLevel(logging.INFO)
    log.propagate = False
    tpl = Templates(a.state, a.fprint_dir, a.save_probes)
    needed = FileNeeded(a.needed_file) if a.needed_file else DbusNeeded()
    session_open, last_needed = False, 0.0
    while True:
        if not needed():
            if session_open and time.time() - last_needed > IDLE_CLOSE:
                lib0081.close_session()
                session_open = False
                log.info('sensor idle')
            time.sleep(a.poll)
            continue
        last_needed = time.time()
        try:
            if not session_open:
                lib0081.open_session()
                session_open = True
                log.info('sensor session open')
            frames = lib0081.capture(3600, should_continue=needed)
            if frames is None:
                continue
            px = lib0081.finger_image(frames)
            if not needed():  # the request ended while we captured: report nothing
                continue
            if not M.quality_ok(px):
                log.info('image quality too low, asking for a retry')
                send(a.socket, 'RETRY 0')
            else:
                send(a.socket, 'SCAN ' + tpl.decide(px))
            lib0081.wait_finger_off()
        except Exception as e:
            log.warning('error: %s; resetting the sensor session', e)
            session_open = False
            time.sleep(2)


if __name__ == '__main__':
    main()
