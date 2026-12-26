#!/usr/bin/env python3
"""Pair a freshly reset 06cb:0081 with this machine's key (partition table, TLS keys, cert store),
then reopen an encrypted session to prove the pairing works.

The first open formats and pairs the flash and reboots the sensor (RebootException); the
retry loop in lib0081 waits for the sensor to come back and opens a session with the new
pairing. python-validity's full init.open() is not used: it also sets up on-chip matching,
which the 0081 does not have."""
import pv_env  # noqa: F401
import lib0081

lib0081.open_session(attempts=8, clean=False, may_pair=True)
lib0081.close_session()
print('PAIRED: encrypted session opened with the new pairing')
