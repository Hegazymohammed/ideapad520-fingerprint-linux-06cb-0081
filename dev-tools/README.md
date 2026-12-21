# Development tools

Used while reverse-engineering and tuning; not needed to use the driver.
They expect to run from the repository root with `tools/` importable, e.g.:

    cp dev-tools/capture_touches.py tools/ && python3 tools/capture_touches.py fingerA 10

They write captures and logs under `captures/` and `logs/` (git-ignored: they contain
fingerprint images and session keys, never commit them).
