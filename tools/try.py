#!/usr/bin/env python3
"""Plays the game in a pseudo terminal with real keys: a whole night, a new
window size, quitting, and a terminal that goes away. About half a minute.

usage: python3 tools/try.py [target/release/two-up]"""
import fcntl, os, pty, random, re, select, signal, struct, sys, tempfile, termios, time

GAME = os.path.abspath(sys.argv[1] if len(sys.argv) > 1 else "target/release/two-up")


class Run:
    def __init__(self, state, cols=100, rows=30):
        self.log = tempfile.TemporaryFile()
        self.pid, self.fd = pty.fork()
        if self.pid == 0:
            fcntl.ioctl(0, termios.TIOCSWINSZ, struct.pack("4H", rows, cols, 0, 0))
            os.dup2(self.log.fileno(), 2)
            os.environ.update(XDG_STATE_HOME=state, TERM="xterm-256color", COLORTERM="truecolor", LOG_LEVEL="debug")
            os.execv(GAME, [GAME, "--no-sound", "--seed", "11"])
        self.out, self.logged = b"", b""

    def read(self, seconds):
        end = time.time() + seconds
        while (left := end - time.time()) > 0:
            if select.select([self.fd], [], [], left)[0]:
                try:
                    self.out = self.out[-5000:] + os.read(self.fd, 1 << 16)
                except OSError:
                    return

    def keys(self, keys, wait=0.05):
        os.write(self.fd, keys)
        self.read(wait)

    def errors(self):
        """All that the game has logged; only the new part is read."""
        size = os.fstat(self.log.fileno()).st_size
        self.logged += os.pread(self.log.fileno(), size - len(self.logged), len(self.logged))
        return self.logged

    def ended(self, seconds=2):
        end = time.time() + seconds
        while time.time() < end:
            pid, status = os.waitpid(self.pid, os.WNOHANG)
            if pid:
                return os.waitstatus_to_exitcode(status)
            time.sleep(0.02)
        os.kill(self.pid, signal.SIGKILL)
        os.waitpid(self.pid, 0)
        return "still running"


def state_of(run):
    """The phase the game says it is in."""
    recent = run.errors()[-3000:].decode(errors="replace")
    return (re.findall(r" to (\w+)", recent) or [""])[-1]


def night(state):
    run = Run(state)
    run.read(1)
    run.keys(b" ")
    random.seed(1)
    end = time.time() + 75
    while (phase := state_of(run)) != "End":
        assert time.time() < end, f"the night does not end, last in {phase}"
        if phase == "Aim":
            # The marker needs this long to reach the bright part.
            run.read(0.8)
        run.keys(random.choice([b" "] * 9 + [b"\x1b[C", b"\x1b[A"]), 0.32 if phase in ("Flight", "Landing") else 0.03)
    fcntl.ioctl(run.fd, termios.TIOCSWINSZ, struct.pack("4H", 24, 80, 0, 0))
    run.read(0.3)
    run.keys(b"q", 0.2)
    run.keys(b"q", 0.3)
    assert run.ended() == 0, "q does not quit cleanly"
    assert b"\x1b[?1049l" in run.out and b"\x1b[?25h" in run.out, "terminal not restored"
    best = open(os.path.join(state, "two-up", "best")).read().split()
    log = run.errors().decode()
    drawn = sorted(float(v) for v in re.findall(r"drawn in ([\d.]+)ms", log))
    print(f"night: {log.count('Outcome')} throws, best {best}, drawing {drawn[len(drawn) // 2]:.1f} ms, at most {drawn[-1]:.1f}")


def interrupted(state):
    run = Run(state)
    run.read(0.5)
    run.keys(b"\x03", 0.3)
    assert run.ended() == 0, "Ctrl-C does not quit"
    print("Ctrl-C: quits")


def closed(state):
    run = Run(state)
    run.read(0.5)
    os.close(run.fd)
    code = run.ended(3)
    assert code != "still running", "stays behind when the terminal closes"
    print("closed terminal: ends")


parts = []
for part in (night, interrupted, closed):
    if not (pid := os.fork()):
        with tempfile.TemporaryDirectory() as state:
            part(state)
        sys.stdout.flush()
        os._exit(0)
    parts.append(pid)
sys.exit(any([os.waitpid(pid, 0)[1] for pid in parts]))
