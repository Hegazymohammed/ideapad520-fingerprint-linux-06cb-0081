# Changes

## 1.3.0

- **No more stored pictures:** the Rust service saves only the points that it compares. Pictures from older
  versions are replaced when the sensor works, so your fingers stay. Going back to an older version or
  to the Python service means adding them again. Deleting a file does not always wipe it from the disk.
- **Tighter limits for the Rust service:** it can no longer see password files, keys, Wi-Fi settings, logs or
  backups, and can start programs only from `/usr`. It still has the user id of root.
- **The Python service has limits too** when it is installed with the new `install.sh`.

## 1.2.0

- **Stricter matching:** a touch is accepted only when two comparisons reach the limit, not one. Every
  point of a picture counts once. Your finger may need a second touch a little more often.
- **Fake messages are ignored:** other programs could tell the service that a finger is needed, or not
  needed. Now it checks that the message comes from fprintd.
- **`install.sh` asks before it erases the sensor's pairing.** Only the pairing tool can format the sensor.
