"""Runs a command at a terminal of its own, answers its question, and writes down what the terminal showed.

  at-a-terminal.py <out> <answer> <command>...

The answer is typed once the command shows a line that ends in "): " (`^C`: Ctrl-C is; empty: nothing is asked, so
nothing is typed). What the terminal is set to after the command has ended is written down after it (stty -a).
Exits 1 where the command has not ended in a minute.
"""
import os
import pty
import select
import sys
import termios
import time

out, answer, command = sys.argv[1], sys.argv[2], sys.argv[3:]
pid, fd = pty.fork()
if pid == 0:
    # (the shell outlives a Ctrl-C, which the terminal sends to both)
    os.execv("/bin/sh", ["/bin/sh", "-c", 'trap : INT; "$@"; stty -a', "sh", *command])
shown, typed, ended, end = b"", not answer, False, time.time() + 60
while time.time() < end:
    if select.select([fd], [], [], 0.2)[0]:
        try:
            got = os.read(fd, 65536)
        except OSError:
            got = b""
        if not got:
            ended = True
            break
        shown += got
    if not typed and shown.endswith(b"): "):
        # (the echo is taken off right after the question is shown: until it is, for five seconds at most)
        for _ in range(50):
            if not termios.tcgetattr(fd)[3] & termios.ECHO:
                break
            time.sleep(0.1)
        os.write(fd, b"\x03" if answer == "^C" else answer.encode() + b"\n")
        typed = True
with open(out, "wb") as f:
    f.write(shown.replace(b"\r\n", b"\n"))
os.close(fd)  # (what still waits at the terminal is hung up on)
os.waitpid(pid, 0)
sys.exit(0 if ended else 1)
