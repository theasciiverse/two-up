"""Plays Two-up for the preview, inside a headless recording: reads the
game's log to see whose turn it is, and presses keys at a pace one can follow."""
import fcntl
import os
import pty
import re
import select
import termios
import time

SECONDS = 40
log_file = "log.txt"
open(log_file, "w").close()
pid, fd = pty.fork()
if pid == 0:
    time.sleep(0.2)  # until the size is set
    os.dup2(os.open(log_file, os.O_WRONLY | os.O_APPEND), 2)
    os.environ["LOG_LEVEL"] = "debug"
    os.execvp("two-up", ["two-up", "--no-sound", "--seed", "5"])
fcntl.ioctl(fd, termios.TIOCSWINSZ, fcntl.ioctl(1, termios.TIOCGWINSZ, bytes(8)))
start = since = time.monotonic()
seen, step = None, 0
while True:
    if select.select([fd], [], [], 0.005)[0]:
        try:
            data = os.read(fd, 65536)
        except OSError:
            break
        if not data:
            break
        os.write(1, data)
    now = time.monotonic()
    if now - start > SECONDS:
        os.write(fd, b"\x03")
        start = now
        continue
    with open(log_file, encoding="utf-8", errors="replace") as file:
        log = file.read()[-20000:]
    phase = (re.findall(r" to (\w+)", log) or ["Title"])[-1]
    if phase != seen:
        seen, since = phase, now
    # Time to read, and for the marker to reach the bright part.
    wait = {"Title": 3.0, "Offer": 1.6, "Stake": 1.6, "Bet": 1.6, "Aim": 0.85, "Flight": 99, "Landing": 99}.get(phase, 2.2)
    if now - since > wait:
        os.write(fd, b" ")
        since = now
os.waitpid(pid, 0)
