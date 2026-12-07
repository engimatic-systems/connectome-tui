# connectome-tui

Attach to a running Connectome Host 0.27.1 resident from any terminal.

```sh
cargo build --locked --release
cargo run --locked --release -- ws://127.0.0.1:7340/ws
```

With no argument, the client reads `CONNECTOME_WS`, defaulting to the Lustre loopback endpoint above. The host owns the session and history. The client rebuilds its transcript from the host on attachment or reconnection. It never retries submitted messages.

Enter sends. Alt+Enter and Ctrl+J insert a newline. Paste uses bracketed paste when supported by the terminal. Ctrl+V toggles verbosity, Esc interrupts the turn, and the mouse wheel or Page Up/Down scrolls. Ctrl+C detaches immediately, even with an unsent draft. Ctrl+D also detaches when the composer is empty. The upstream `/quit` and `/q` commands shut down the resident.

## Verify with a disposable resident

Use the packaged host's `recipes/mock-test.json` in a fresh directory. Set `modules.webui.port` to an unused loopback port, and set `agent.mock` to `{"streamChunkSize":2,"streamChunkDelayMs":100}`. Start it there with `DATA_DIR=./data connectome-host recipe.json --headless`. In another terminal, run the following from this repository.

```sh
python -m venv /tmp/connectome-verify
/tmp/connectome-verify/bin/pip install pyte websocket-client
/tmp/connectome-verify/bin/python verify/resume.py target/release/connectome-tui ws://127.0.0.1:17342/ws
```

The test submits three prompts, detaches while text is streaming, checks terminal restoration, reopens from another directory, and counts the stored messages and displayed reply.

Run the same disposable test with `--ctrl-c` to check detaching mid-reply and leaving an unsent draft.
