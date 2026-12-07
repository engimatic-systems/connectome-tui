"""Drop one established client socket mid-turn and check snapshot recovery without prompt replay."""
from contextlib import closing
import os
from pathlib import Path
import select
import socket
import sys
import tempfile
import threading
import uuid
from urllib.parse import urlparse

import websocket

from resume import entry, finished, welcome
from terminal import Terminal


def relay(listener, endpoint, cut):
    for first in (True, False):
        with listener.accept()[0] as client, socket.create_connection(endpoint) as upstream:
            while not (first and cut.is_set()):
                for s in select.select([client, upstream], [], [], .02)[0]:
                    data=s.recv(65536)
                    if not data:return
                    (client if s is upstream else upstream).sendall(data)


if __name__=="__main__":
    url=urlparse(sys.argv[2])
    with closing(websocket.create_connection(sys.argv[2],timeout=60)) as observer, socket.socket() as listener:
        session=welcome(observer)["session"]["id"]
        listener.bind(("127.0.0.1",0));listener.listen()
        cut=threading.Event()
        threading.Thread(target=relay,args=(listener,(url.hostname,url.port),cut),daemon=True).start()
        with tempfile.TemporaryDirectory() as cwd:
            t=Terminal([str(Path(sys.argv[1]).resolve()),f"ws://127.0.0.1:{listener.getsockname()[1]}{url.path}"],cwd,os.environ,145,55)
            try:
                t.wait(lambda s:session in s)
                prompt=f"Socket recovery {uuid.uuid4().hex[:8]}"
                t.send(prompt+"\r")
                assert entry(observer,"user")["text"]==prompt
                t.wait(lambda s:"thinking" in s)
                cut.set()
                t.wait(lambda s:"Disconnected" in s)
                answer=entry(observer,"assistant")["text"];finished(observer)
                t.wait(lambda s:"Disconnected" not in s and answer in s)
                t.send("Still attached?\r")
                assert entry(observer,"user")["text"]=="Still attached?"
                entry(observer,"assistant");finished(observer)
                with closing(websocket.create_connection(sys.argv[2],timeout=5)) as w:
                    f=welcome(w)
                    assert f["session"]["id"]==session
                    assert sum(e["text"]==prompt for e in f["messages"])==1
                t.send(b"\x04");assert t.process.wait(timeout=5)==0
                print(f"Recovered session {session}, exactly one stored {prompt!r}, follow-up answered.")
            finally:t.close()
