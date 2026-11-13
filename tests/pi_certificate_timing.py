"""Bounded certificate-validity wait; does not change clocks or TLS policy."""
import pathlib
import ssl
import subprocess
import time


def certificate_window(path, der=False):
    openssl = pathlib.Path('C:/Program Files/Git/usr/bin/openssl.exe')
    result = subprocess.run(
        [str(openssl), 'x509', '-in', str(path), '-inform', 'DER' if der else 'PEM',
         '-noout', '-dates'], capture_output=True, text=True, check=True, timeout=10)
    fields = dict(line.split('=', 1) for line in result.stdout.splitlines())
    return {key: ssl.cert_time_to_seconds(fields[key]) for key in ('notBefore', 'notAfter')}


def wait_for_validity(windows, clock=time.time, monotonic=time.monotonic,
                      sleep=time.sleep, max_wait=120):
    start = monotonic()
    earliest = max(w['notBefore'] for w in windows) + 2
    latest = min(w['notAfter'] for w in windows)
    while True:
        now = clock()
        if latest - max(now, earliest) < 60:
            raise RuntimeError('Certificate validity overlap has less than 60 seconds remaining')
        remaining = earliest - now
        if remaining <= 0:
            return {'windows': windows, 'ready_windows_unix': now,
                    'wait_seconds': monotonic() - start, 'maximum_wait_seconds': max_wait}
        if remaining > max_wait - (monotonic() - start):
            raise RuntimeError('Certificate timing exceeds bounded 120-second wait; check host clocks')
        sleep(min(remaining, 1))
