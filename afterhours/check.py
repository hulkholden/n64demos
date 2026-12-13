"""Run one timing-sensitive job under the system-wide performance lock."""
import datetime
import fcntl
import os
import signal
import subprocess
import sys

with open('/tmp/perf.lock', 'a+') as lock:
    fcntl.flock(lock, fcntl.LOCK_EX)
    try:
        lock.seek(0)
        lock.truncate()
        now = datetime.datetime.now(datetime.timezone.utc).isoformat()
        lock.write(f'afterhours {os.getpid()} {now}\n')
        lock.flush()
        def cancel(sig, frame):
            raise KeyboardInterrupt
        signal.signal(signal.SIGTERM, cancel)
        signal.signal(signal.SIGHUP, cancel)
        job = subprocess.Popen(sys.argv[1:] or ['bun','check.js'], start_new_session=True)
        try:
            sys.exit(job.wait())
        finally:
            if job.poll() is None:
                os.killpg(job.pid, signal.SIGTERM)
                job.wait()
    finally:
        lock.seek(0)
        lock.truncate()
        lock.flush()
        fcntl.flock(lock, fcntl.LOCK_UN)
