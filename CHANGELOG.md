# Changes

## 1.2.0

- **Stricter matching:** a touch is accepted only when two comparisons reach the limit, not one. Every
  point of a picture counts once. Your finger may need a second touch a little more often.
- **Fake messages are ignored:** other programs could tell the service that a finger is needed, or not
  needed. Now it checks that the message comes from fprintd.
- **`install.sh` asks before it erases the sensor's pairing.** Only the pairing tool can format the sensor.
