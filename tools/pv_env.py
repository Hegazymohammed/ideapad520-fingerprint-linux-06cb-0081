"""Shared setup for the 0081 test scripts: use the local python-validity fork,
a user-writable data dir, and log every USB/TLS message to logs/pv-<time>.log."""
import logging
import os
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
sys.path.insert(0, os.path.join(ROOT, 'python-validity-0081'))
os.environ.setdefault('PYTHON_VALIDITY_DATA_DIR', os.path.join(ROOT, 'pv-data') + '/')
LOGDIR = os.environ.get('FP0081_LOGDIR', os.path.join(ROOT, 'logs'))
os.makedirs(LOGDIR, exist_ok=True)
LOG = os.path.join(LOGDIR, 'pv-%d.log' % time.time())
logging.basicConfig(level=logging.DEBUG if os.environ.get('FP0081_DEBUG', '1') == '1' else logging.WARNING, filename=LOG, format='%(asctime)s %(levelname)s %(message)s')
console = logging.StreamHandler()
console.setLevel(logging.INFO)
logging.getLogger().addHandler(console)

from validitysensor.usb import usb  # noqa: E402
from validitysensor.tls import tls  # noqa: E402
usb.trace_enabled = os.environ.get('FP0081_DEBUG', '1') == '1'
tls.trace_enabled = usb.trace_enabled
print('log:', LOG)
