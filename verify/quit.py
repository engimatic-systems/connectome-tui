"""Compare /quit confirmation, cancellation, restored input and graceful child shutdown."""
import gzip
import json
import os
import subprocess
import sys
import tempfile
from pathlib import Path

from parity import port
from terminal import Terminal


def exercise(mode, host_bin, client_bin, root):
    root.mkdir()
    urlport=port()
    recipe={"name":"Fleet fixture","agent":{"name":"agent","provider":"mock","systemPrompt":"A fixture."},
            "modules":{"webui":{"host":"127.0.0.1","port":urlport},"wake":False,"lessons":False,"subagents":False,"workspace":False}}
    child=json.loads(json.dumps(recipe));child["modules"]["webui"]=False
    (root/"child.json").write_text(json.dumps(child))
    recipe["modules"].update(setup=True,lessons=True)
    recipe["modules"]["fleet"]={"children":[{"name":"companion","recipe":str(root/"child.json"),"dataDir":str(root/"child-data"),"autoStart":True}]}
    (root/"recipe.json").write_text(json.dumps(recipe))
    args=[host_bin,"recipe.json"]
    env=dict(os.environ,HOME=str(root),DATA_DIR="./data")
    host=None
    if mode=="rust":
        host=subprocess.Popen(args+["--headless"],cwd=root,env=env,stdout=(root/"host.log").open("w"),stderr=subprocess.STDOUT)
        args=[client_bin,f"ws://127.0.0.1:{urlport}/ws"]
    t=Terminal(args,root,env)
    captures={}
    try:
        t.wait(lambda s:"end history" in s)
        for command, marker in [("/help","--- In setup ---"),("/lessons","No lessons yet."),("/export","No lessons to export.")]:
            t.send("/clear\r"); t.read(.22)
            t.send(command+"\r"); t.wait(lambda text:marker in text);t.read(.3)
            captures[command]=t.snapshot()
        assert not (root/"output/lessons-export.json").exists()
        t.send("/fleet list\r")
        t.wait(lambda s:"companion" in s)
        t.send("/clear\r");t.read(.25)
        t.send("/quit\r");t.wait(lambda s:"Stop them before exit?" in s)
        captures["prompt"]=t.snapshot()
        t.send("unfinished draft\r");t.wait(lambda s:"message was restored" in s)
        captures["cancel"]=t.snapshot()
        t.send(b"\x7f"*len("unfinished draft")+b"/q\r")
        t.wait(lambda s:s.count("Stop them before exit?")==2)
        t.send("yes\r")
        assert t.process.wait(timeout=30)==0
        if host: assert host.wait(timeout=30)==0
        assert not (root/"child-data/ipc.sock").exists(), "child still has a listening socket"
        return captures
    finally:
        t.close()
        if host and host.poll() is None:
            host.terminate();host.wait(timeout=20)


if __name__=="__main__":
    root=Path(tempfile.mkdtemp(prefix="connectome-quit-"))
    print(root,flush=True)
    captures={m:exercise(m,str(Path(sys.argv[1]).resolve()),str(Path(sys.argv[2]).resolve()),root/m) for m in ("stock","rust")}
    with gzip.open(sys.argv[3],"wt") as f:json.dump(captures,f)
    print("Both parents confirmed a running child, restored a draft on cancel and shut down on yes.")
