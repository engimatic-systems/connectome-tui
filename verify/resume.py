"""Usage: python resume.py CLIENT ENDPOINT [--live] [--ctrl-c]. Never sends a shutdown request."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import termios
import time
import uuid

import websocket

from terminal import Terminal


def receive(ws, predicate):
    stop = time.monotonic() + 180
    while time.monotonic() < stop:
        f = json.loads(ws.recv())
        if predicate(f):
            return f
    raise TimeoutError("expected host frame")


def welcome(ws):
    return receive(ws, lambda f: f["type"] == "welcome")


def entry(ws, role):
    return receive(ws, lambda f: f["type"] == "message-appended"
                   and f["entry"]["participant"] == role and (role!="user" or f["entry"].get("speaker")=="you") and f["entry"]["text"].strip())["entry"]


def finished(ws):
    receive(ws, lambda f: f["type"] == "trace" and f["event"]["type"] == "inference:completed")


def run(client, url, live, ctrl_c=False):
    def pid():
        return subprocess.check_output(["systemctl", "show", "connectome.service", "--value", "-p", "MainPID"], text=True).strip() if live else None

    def detach(t):
        t.send(b"\x03" if ctrl_c else b"\x04")
        assert t.process.wait(timeout=6) == 0
        assert termios.tcgetattr(t.slave) == t.original, "terminal flags changed after detach"

    client = str(Path(client).resolve())
    launch=[client,url]
    env=dict(os.environ)
    if live:
        assert url=="ws://127.0.0.1:7340/ws"
        assert Path(shutil.which("connectome-tui")).resolve()==Path(client)
        launch=["connectome-tui"]
        env.pop("CONNECTOME_WS",None)
    first_pid = pid()
    ws = websocket.create_connection(url, timeout=180)
    start = welcome(ws)
    session = start["session"]["id"]
    tag = uuid.uuid4().hex[:8]
    prompts = ([f"Terminal check {tag}. Reply with only the word READY.",
                f"Stream check {tag}. Write exactly twelve numbered short lines about stars, ending with the word COMPLETE on the last line.",
                f"Follow-up {tag}. Reply with only the word RECEIVED."] if live else
               [f"First {tag}", f"Stream {tag} " + "abcde " * 9 + "end", f"Follow-up {tag}"])
    report = {"session": session, "pid_before": first_pid, "executable": client, "command": launch, "turns": []}
    with tempfile.TemporaryDirectory() as other:
        t = Terminal(launch, Path.cwd(), env, 140, 70)
        try:
            t.wait(lambda s: session in s)
            for i, p in enumerate(prompts):
                t.send(p + "\r")
                user = entry(ws, "user")
                assert user["text"] == p, user
                if i == 1:
                    token = receive(ws, lambda f: f["type"] == "trace" and f["event"]["type"] == "inference:tokens"
                                    and f["event"].get("blockType") == "text" and f["event"].get("content", "").strip())
                    chunk = token["event"]["content"].strip()
                    # Look only below the submitted prompt. It may itself name words in the reply.
                    t.wait(lambda s: p in s and chunk in s.split(p, 1)[1].split("Ctrl+B")[0])
                    partial = t.text().split(p, 1)[1].split("[…")[0].strip()
                    detach(t)
                    report.update(detached_at_ms=time.time_ns()//1_000_000, partial_screen=partial, pid_after_detach=pid())
                reply = entry(ws, "assistant")
                finished(ws)
                if i == 1:
                    assert reply["text"].strip() not in partial, "finished reply already visible before detach"
                    assert report["detached_at_ms"] <= reply["timestamp"], "detach happened after commit"
                    t.close()
                    t = Terminal(launch, other, env, 140, 70)
                    t.wait(lambda s: session in s and reply["text"] in s)
                    fresh = websocket.create_connection(url, timeout=10)
                    history = welcome(fresh)
                    fresh.close()
                    assert history["session"]["id"] == session
                    rows = history["messages"]
                    for expected in [user, reply]:
                        assert sum(row.get("id") == expected["id"] for row in rows) == 1
                        assert sum(row["text"] == expected["text"] and row["participant"] == expected["participant"] for row in rows) == 1
                    assert t.text().count(reply["text"]) == 1 and t.text().count("You: " + p) == 1
                    report.update(reattach_directory=other, pid_after_reattach=pid(), copies_on_screen=1)
                else:
                    t.wait(lambda s: reply["text"] in s)
                report["turns"].append(dict(user=user["text"], user_id=user["id"], assistant=reply["text"], assistant_id=reply["id"], stored_at_ms=reply["timestamp"]))
            if ctrl_c:
                draft = f"Unsent draft {tag}"
                t.send(draft)
                t.wait(lambda s: draft in s)
            detach(t)
            if ctrl_c:
                fresh = websocket.create_connection(url, timeout=10)
                try:
                    history = welcome(fresh)
                    assert history["session"]["id"] == session
                    assert all(draft not in row["text"] for row in history["messages"])
                finally:
                    fresh.close()
        finally:
            t.close()
            ws.close()
    report["pid_after_followup"] = pid()
    if live:
        assert first_pid != "0" and all(v == first_pid for k,v in report.items() if k.startswith("pid_"))
    print(json.dumps(report, ensure_ascii=False, indent=2))


if __name__ == "__main__":
    run(sys.argv[1], sys.argv[2], "--live" in sys.argv[3:], "--ctrl-c" in sys.argv[3:])
