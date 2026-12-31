"""Checks Two-up on any system, for the workflows: the start, a little
play, other window sizes, how it leaves, and closing the terminal, after which
nothing may stay behind. Sound is muted, files go to a scratch folder.

    python start-check.py PATH/TO/two-up
    (pip install pyte ptyprocess; on Windows pyte pywinpty)
"""
import gc
import os
import re
import select
import subprocess
import sys
import tempfile
import threading
import time

import pyte

WINDOWS = sys.platform == "win32"
sys.stdout.reconfigure(line_buffering=True, encoding="utf-8")
program = os.path.abspath(sys.argv[1])
home = tempfile.mkdtemp()
base = {k: v for k, v in os.environ.items()
        if not k.startswith(("VTE_", "TERM_PROGRAM", "KITTY_", "GHOSTTY_", "WT_", "TMUX", "NO_COLOR"))}
base.update(HOME=home, XDG_STATE_HOME=home, LOCALAPPDATA=home, APPDATA=home, TERM="xterm-256color", COLORTERM="truecolor", LANG="C.UTF-8", LOG_LEVEL="debug")


class Game:
    count = 0

    def __init__(self, *args, cols=100, rows=30, **settings):
        Game.count += 1
        self.log = os.path.join(home, f"{Game.count}.log")
        self.screen = pyte.Screen(cols, rows)
        self.stream = pyte.Stream(self.screen)
        self.rest, self.raw = "", ""
        self.lock = threading.Lock()
        run = {k: v for k, v in dict(base, **settings).items() if v is not None}
        if WINDOWS:
            from winpty import PtyProcess
            script = os.path.join(home, f"{Game.count}.cmd")
            with open(script, "w") as file:
                file.write(f"@{subprocess.list2cmdline([program, *args])} 2>\"{self.log}\"\n@exit %errorlevel%\n")
            self.pty = PtyProcess.spawn(["cmd.exe", "/c", script], dimensions=(rows, cols), env=run)
        else:
            from ptyprocess import PtyProcessUnicode
            self.pty = PtyProcessUnicode.spawn(
                ["/bin/sh", "-c", 'log=$1; shift; exec "$@" 2>"$log"', "sh", self.log, program, *args],
                dimensions=(rows, cols), env=run)
        threading.Thread(target=self.read, args=(self.pty,), daemon=True).start()

    def read(self, pty):
        while True:
            try:
                # A read that waits would keep a closed terminal open.
                while not WINDOWS and not select.select([pty.fd], [], [], 0.1)[0]:
                    if self.pty is not pty:
                        return
                text = pty.read(65536)
            except Exception:
                return
            for query, answer in (("\x1b[6n", "\x1b[1;1R"), ("\x1b[c", "\x1b[?62;22c")):
                if query in text:
                    pty.write(answer)
            self.raw = (self.raw + text)[-400000:]
            text = self.rest + text
            cut = text.rfind("\x1b")
            self.rest = ""
            if cut >= 0 and not re.match(r"\x1b(\[[0-9;:<>?=$ ]*[a-zA-Z~]|[^\[_\]P])", text[cut:]):
                text, self.rest = text[:cut], text[cut:]
            with self.lock:
                self.stream.feed(re.sub(r"\x1b\[([<>?=][0-9;]*u|\?[0-9;]*\$p|>[0-9;]*q)", "", text))

    def text(self):
        with self.lock:
            return "\n".join(self.screen.display)

    def logged(self):
        if not os.path.exists(self.log):  # it has only just been started
            return ""
        with open(self.log, encoding="utf-8", errors="replace") as file:
            return file.read()

    def fail(self, what):
        print(self.text())
        print("".join(self.logged().splitlines(True)[-25:]))
        sys.exit(f"FAILED   {what}")

    def wait(self, what, seen, seconds=20):
        end = time.time() + seconds
        while time.time() < end:
            if seen():
                print(f"ok       {what}")
                return
            time.sleep(0.05)
        self.fail(what)

    def key(self, text):
        self.pty.write(text)

    def size(self, cols, rows):
        with self.lock:
            self.screen.resize(rows, cols)
            self.screen.reset()
        self.pty.setwinsize(rows, cols)

    def leaves(self, how):
        end = time.time() + 20
        while self.pty.isalive():
            if time.time() > end:
                self.fail(f"it does not leave: {how}")
            time.sleep(0.05)
        if self.pty.exitstatus != 0:
            self.fail(f"{how}: exit status {self.pty.exitstatus}")
        time.sleep(0.3)
        if not WINDOWS and not ("\x1b[?1049l" in self.raw and "\x1b[?25h" in self.raw):
            self.fail(f"{how}: the terminal is not given back")
        print(f"ok       {how}")


print(subprocess.run([program, "--version"], capture_output=True, text=True, check=True).stdout.strip())

def left_behind():
    """Whether a program of ours still runs."""
    if WINDOWS:
        name = os.path.basename(program)
        return name in subprocess.run(["tasklist", "/fi", f"imagename eq {name}"], capture_output=True, text=True).stdout
    found = subprocess.run(["ps", "-axo", "pid=,stat=,command="], capture_output=True, text=True).stdout
    return any(program in line and "start-check" not in line and not line.split()[1].startswith("Z")
               for line in found.splitlines())


def is_gone(what):
    end = time.time() + 5
    while left_behind():
        if time.time() > end:
            sys.exit(f"FAILED   {what}: it stayed behind")
        time.sleep(0.05)
    print(f"ok       {what}: nothing stays behind")


print("--- a throw, 100x30")
game = Game("--mute", "--seed", "5")
game.wait("the title", lambda: "The Diggings" in game.text())
game.wait("the sound device is tried", lambda: re.search("sound device open|no sound:", game.logged()))
print("        ", re.search("(sound device open.*|no sound:.*)", game.logged())[1])
game.key("?")
time.sleep(0.5)
game.key("?")
time.sleep(0.3)
end = time.time() + 60
while "Outcome" not in game.logged():
    if time.time() > end:
        game.fail("no throw in a minute")
    game.key(" ")
    time.sleep(0.9)
print("ok       the pennies are thrown and come down")
for cols, rows in ((80, 24), (160, 50), (20, 8), (100, 30)):
    game.size(cols, rows)
    time.sleep(0.5)
game.wait("the picture is back", lambda: len(game.text().split()) > 10)
print(game.text())
game.key("\x03")
game.leaves("Ctrl+C leaves")
is_gone("after that")

print("--- a terminal that is closed")
game = Game("--mute")
game.wait("it is there", lambda: "The Diggings" in game.text())
assert left_behind(), "the check itself does not see the program"
pty, game.pty = game.pty, None
if WINDOWS:
    pty.close(force=False)
else:
    os.close(pty.fd)
del pty
gc.collect()
is_gone("closed while it runs")
print("all right")
