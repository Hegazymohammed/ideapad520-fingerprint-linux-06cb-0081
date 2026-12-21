#!/usr/bin/env python3
"""Open an already paired 06cb:0081: init, TLS with the stored pairing, sensor setup, database."""
import pv_env  # noqa: F401
from validitysensor import init
from validitysensor.sensor import sensor
init.open()
print('OPEN OK. Sensor:', sensor.device_info.name if hasattr(sensor, 'device_info') else '')
