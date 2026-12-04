"""Rebuild and restart the native preview when Rust sources or assets change."""
import signal
import subprocess
import sys
import time
from pathlib import Path

root = Path(__file__).resolve().parent.parent
app = None
stopping = False

def stop(*_):
    global stopping
    stopping = True
    if app is not None and app.poll() is None:
        app.terminate()

signal.signal(signal.SIGTERM, stop)
signal.signal(signal.SIGINT, stop)

def fingerprint():
    files = [root / 'Cargo.toml', root / 'Cargo.lock']
    files += list((root / 'src').rglob('*.rs'))
    files += [p for p in (root / 'assets').rglob('*') if p.is_file()]
    return tuple(sorted((str(p), p.stat().st_mtime_ns) for p in files))

previous = None
try:
    while not stopping:
        current = fingerprint()
        if current != previous:
            previous = current
            print('Source changed; building native preview', flush=True)
            result = subprocess.run(['cargo', 'build', '--manifest-path', str(root / 'Cargo.toml')], cwd=root)
            if result.returncode == 0 and not stopping:
                if app is not None and app.poll() is None:
                    app.terminate()
                    try:
                        app.wait(timeout=5)
                    except subprocess.TimeoutExpired:
                        app.kill()
                        app.wait()
                app = subprocess.Popen([str(root / 'target/debug/github-dashboard'), *sys.argv[1:]], cwd=root)
                print('Native preview restarted', flush=True)
            else:
                print('Build failed; keeping the previous preview running', flush=True)
        time.sleep(1)
finally:
    if app is not None and app.poll() is None:
        app.terminate()
        try:
            app.wait(timeout=5)
        except subprocess.TimeoutExpired:
            app.kill()
            app.wait()
