"""Drive a real PTY and capture the visible cells independently of redraw encoding."""
import codecs
import fcntl
import os
import pty
import select
import signal
import struct
import subprocess
import termios
import time

import pyte


class Terminal:
    def __init__(self, argv, cwd, env, width=96, height=24):
        self.master, self.slave = pty.openpty()
        self.original = termios.tcgetattr(self.slave)
        self.screen = pyte.Screen(width, height)
        self.resize(width, height)
        self.stream = pyte.Stream(self.screen)
        self.decoder = codecs.getincrementaldecoder("utf8")("replace")
        self.raw = bytearray()
        def controlling_terminal():
            os.setsid()
            fcntl.ioctl(0, termios.TIOCSCTTY, 0)
        self.process = subprocess.Popen(argv, cwd=cwd, env=dict(env, TERM="xterm-256color", COLORTERM="truecolor"),
                                        stdin=self.slave, stdout=self.slave, stderr=self.slave,
                                        preexec_fn=controlling_terminal)

    def resize(self, width, height):
        fcntl.ioctl(self.slave, termios.TIOCSWINSZ, struct.pack("HHHH", height, width, 0, 0))
        self.screen.resize(height, width)

    def read(self, duration=0.1):
        end = time.monotonic() + duration
        while (left := end - time.monotonic()) > 0 and select.select([self.master], [], [], left)[0]:
            data = os.read(self.master, 65536)
            self.raw.extend(data)
            self.stream.feed(self.decoder.decode(data))
        return self.text()

    def text(self):
        return "\n".join(line.rstrip() for line in self.screen.display).strip("\n")

    def wait(self, condition, timeout=20):
        end = time.monotonic() + timeout
        while time.monotonic() < end:
            if condition(self.read(0.04)):
                return
            if self.process.poll() is not None:
                break
        raise AssertionError(f"terminal condition failed (exit {self.process.poll()})\n{self.text()}")

    def send(self, data):
        os.write(self.master, data.encode() if isinstance(data, str) else data)

    def snapshot(self):
        # Run-length encoding of full character attributes, including blank cells.
        rows = []
        for y in range(self.screen.lines):
            runs = []
            for x in range(self.screen.columns):
                c = self.screen.buffer[y][x]
                style = list(c)[1:]
                if runs and style == runs[-1][1]:
                    runs[-1][0].append(c.data)
                else:
                    runs.append([[c.data], style])
            rows.append(runs)
        return dict(size=[self.screen.columns, self.screen.lines], rows=rows,
                    cursor=[self.screen.cursor.x, self.screen.cursor.y, self.screen.cursor.hidden])

    def close(self):
        if self.process.poll() is None:
            os.killpg(self.process.pid, signal.SIGTERM)
            try:
                self.process.wait(timeout=10)
            except subprocess.TimeoutExpired:
                os.killpg(self.process.pid, signal.SIGKILL)
                self.process.wait()
        os.close(self.slave)
        os.close(self.master)
