#!/usr/bin/env python3
"""Factory-reset the 06cb:0081 sensor exactly like the Lenovo driver did (recording-1-reset.txt):
init blob, reset blob, 0x10 + 0x61 zero bytes, commit (1a), reboot (05 02 00).
This erases the sensor's pairing and enrolled fingers."""
import pv_env  # noqa: F401
from binascii import unhexlify
from validitysensor.usb import usb
from validitysensor.blobs import reset_blob
from validitysensor.util import assert_status

usb.open(0x06cb, 0x0081)
usb.send_init()
assert_status(usb.cmd(reset_blob))
assert_status(usb.cmd(b'\x10' + b'\0' * 0x61))
assert_status(usb.cmd(b'\x1a'))
try:
    assert_status(usb.cmd(unhexlify('050200')))
except Exception as e:  # device may drop off the bus while answering
    print('reboot reply:', e)
print('factory reset sent; the sensor reboots now')
