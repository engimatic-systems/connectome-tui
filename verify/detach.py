"""Exercise both local detach keys against a disposable streaming resident."""
import json
import os
from pathlib import Path
import socket
import subprocess
import sys
import tempfile

from parity import port, spin
from resume import run


def check(host_bin, client_bin, root):
    number = port()
    recipe = {
        "name": "Detach fixture",
        "agent": {"name": "agent", "provider": "mock", "systemPrompt": "A fixture.",
                  "mock": {"streamChunkDelayMs": 100, "streamChunkSize": 2}},
        "modules": {"wake": False, "lessons": False, "workspace": False, "retrieval": False,
                    "subagents": False, "webui": {"host": "127.0.0.1", "port": number}},
    }
    (root / "recipe.json").write_text(json.dumps(recipe))
    endpoint = f"ws://127.0.0.1:{number}/ws"
    with (root / "host.log").open("w") as log:
        host = subprocess.Popen([host_bin, "recipe.json", "--headless"], cwd=root,
                                env=dict(os.environ, HOME=str(root), DATA_DIR="./data"),
                                stdout=log, stderr=subprocess.STDOUT)
        try:
            def ready():
                assert host.poll() is None
                with socket.socket() as probe:
                    return probe.connect_ex(("127.0.0.1", number)) == 0

            spin(ready)
            for ctrl_c in (False, True):
                run(client_bin, endpoint, live=False, ctrl_c=ctrl_c)
                assert host.poll() is None
        finally:
            if host.poll() is None:
                host.terminate()
            host.wait(timeout=20)


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as tmp:
        check(sys.argv[1], sys.argv[2], Path(tmp))
