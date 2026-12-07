"""Run stock and attached clients on disposable 0.27.1 residents, capturing PTY cells."""
import argparse
from contextlib import closing
import gzip
import json
import os
import re
import socket
import subprocess
import tempfile
import time
from pathlib import Path

import websocket
from terminal import Terminal


def port():
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


def snapshot(url):
    with closing(websocket.create_connection(url, timeout=5)) as ws:
        while True:
            f=json.loads(ws.recv())
            if f["type"]=="welcome":
                return f


def spin(predicate, timeout=15):
    end=time.monotonic()+timeout
    while time.monotonic()<end:
        if predicate(): return
        time.sleep(.04)
    raise AssertionError("timed out")


def commands(path):
    return [json.loads(line) for line in path.read_text().splitlines()] if path.exists() else []


def run(args, mode, work):
    path=work/mode
    path.mkdir()
    number=port()
    url=f"ws://127.0.0.1:{number}/ws"
    recipe={"name":"Comparison","agent":{"name":"agent","provider":"mock","systemPrompt":"Answer briefly.",
            "mock":{"echoMode":False,"defaultResponse":"Silver stars above.","streamChunkSize":6,"streamChunkDelayMs":280}},
            "modules":{"wake":False,"lessons":False,"retrieval":False,"workspace":False,"subagents":False,
                       "webui":{"host":"127.0.0.1","port":number}}}
    (path/"recipe.json").write_text(json.dumps(recipe))
    log=path/"commands.jsonl"
    # Bun's loader reads the installed source and adds one side-effect at the
    # shared command entry point. The implementation and return value stay intact.
    pre=Path(__file__).with_name("record-commands.ts").resolve()
    (path/"bunfig.toml").write_text(f'preload = [{json.dumps(str(pre))}]\n')
    env=dict(os.environ,HOME=str(path),DATA_DIR="./data",TZ="UTC",COMMAND_LOG=str(log))
    argv=[args.host,"recipe.json"]
    host=None
    if mode=="rust":
        host=subprocess.Popen(argv+["--headless"],cwd=path,env=env,stdout=(path/"host.log").open("w"),stderr=subprocess.STDOUT)
        argv=[args.client,url]
    t=Terminal(argv,path,env)
    screens={}
    effects={}
    sent=[]
    def capture(name):
        screens[name]=t.snapshot()
    def cmd(s, want=None, pause=.22):
        t.send(s+"\r")
        if want: t.wait(lambda text:want in text)
        t.read(pause)
    def clear():
        cmd("/clear")
        t.wait(lambda s:s.startswith(" [✓ idle]") or s.startswith(" […"))
    def message_checkpoint(name, data, expected):
        t.send(data)
        t.read(.17)
        capture(name+"-composer")
        t.send("\r")
        t.wait(lambda s:"Silver stars above." in s and "✓ idle" in s)
        t.read(.4)
        rows=snapshot(url)["messages"]
        users=[e["text"] for e in rows if e.get("speaker")=="you"]
        assert users==sent+[expected],(name,users,expected)
        sent.append(expected)
        capture(name+"-submitted")
    try:
        t.wait(lambda s:"── end history ──" in s)
        t.read(.3)
        capture("attach")
        clear()
        capture("clear")
        cmd("/no-such-command  keep  spaces","Unknown command:")
        capture("command-error")
        clear()
        # Move left, delete before cursor, insert and finish at end.
        message_checkpoint("edited",b"abXcd\x1b[D\x1b[D\x7f!\x1b[F","ab!cd")
        clear()
        message_checkpoint("newlines",b"one\x1b\rtwo\nthree","one\ntwo\nthree")
        clear()
        message_checkpoint("inline-paste",b"short \x1b[200~pasted text\x1b[201~","short pasted text")
        clear()
        paste="many words "*20+"\nlast line"
        message_checkpoint("long-paste",b"\x1b[200~"+paste.encode()+b"\x1b[201~",paste)
        clear()
        t.send("stream\r")
        t.wait(lambda s:"Silver" in s and "Silver stars" not in s)
        capture("first-chunk")
        t.wait(lambda s:"Silver stars above." in s and "✓ idle" in s)
        t.read(.4)
        sent.append("stream")
        capture("stream-complete")
        clear()
        t.send("stop\r");sent.append("stop")
        t.wait(lambda s:"Silver" in s)
        t.send(b"\x1b");t.wait(lambda s:"✓ idle" in s)
        t.read(.4);capture("interrupt")
        clear()
        t.send(b"\x16");t.wait(lambda s:"verbose: on" in s);t.read(.55);capture("verbose")
        t.send(b"\x16"); t.wait(lambda s:"verbose: off" in s)
        clear()
        cmd("/puppet time--now {}",pause=.9)
        capture("tool")
        clear()
        cmd("/help", "subcommands:")
        capture("scroll-bottom")
        # SGR mouse wheel event at column 8, row 6.
        t.send(b"\x1b[<64;8;6M"); t.read(.4);capture("scroll-up")
        cmd("/no-such-command",pause=.3);capture("scroll-while-output")
        t.resize(70,20);t.read(.45);capture("resize")
        t.resize(96,24);t.read(.35)
        clear()
        for s in ["/session rename Fixture", "/session", "/status","/lessons","/export","/branches","/checkpoint fixture",
                  "/history 1","/find ab!cd","/mcp list","/tools agent","/budget","/fast status","/auth status",
                  "/recipe","/usage","/bug","/nudge absent","/update unknown","/branchto absent","/session ls","/fleet ls","/redo","/undo","/redo","/restore fixture","/checkout main",
                  "/newtopic fixed context"]:
            clear()
            cmd(s,pause=.45)
            capture(s)
        clear()
        cmd("/session new Other","Session: Other")
        effects["session new"]=snapshot(url)["session"]["name"]
        capture("session-new")
        cmd("/session switch Fixture",pause=.6)
        spin(lambda: snapshot(url)["session"]["name"]=="Fixture")
        t.read(.4)
        effects["session switch"]=snapshot(url)["session"]["name"]
        capture("session-switch")
        cmd("/q",pause=.1)
        assert t.process.wait(timeout=15)==0
        if host: assert host.wait(timeout=15)==0
        effects["quit"]=True
        submitted=commands(log)
        assert submitted, "command recorder did not load"
        return dict(captures=screens,input=dict(messages=sent,commands=submitted),effects=effects)
    finally:
        t.close()
        if host and host.poll() is None:
            host.terminate();host.wait(timeout=12)
        (work/(mode+"-partial.json")).write_text(json.dumps(screens,ensure_ascii=False))


if __name__=="__main__":
    ap=argparse.ArgumentParser()
    ap.add_argument("host",type=lambda p:str(Path(p).resolve()))
    ap.add_argument("client",type=lambda p:str(Path(p).resolve()))
    ap.add_argument("output",type=Path)
    a=ap.parse_args()
    work=Path(tempfile.mkdtemp(prefix="connectome-parity-"))
    print(work,flush=True)
    results={}
    from concurrent.futures import ThreadPoolExecutor
    with ThreadPoolExecutor(2) as pool:
        futures={m:pool.submit(run,a,m,work) for m in ("stock","rust")}
        for mode, fut in futures.items(): results[mode]=fut.result()
        with gzip.open(a.output,"wt",encoding="utf8") as fp:json.dump(results,fp,ensure_ascii=False)
    assert results["stock"]["input"]==results["rust"]["input"]
    assert results["stock"]["effects"]==results["rust"]["effects"]
    print("Matching submitted inputs and session/shutdown effects.",flush=True)
