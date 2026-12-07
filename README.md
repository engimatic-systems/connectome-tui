# connectome-tui

Attach to a running Connectome resident from any terminal. On x86_64 Linux, run the released client with Nix.

```sh
nix run github:engimatic-systems/connectome-tui/v0.1.0 -- ws://127.0.0.1:7340/ws
```

To build from source with Cargo, run

```sh
cargo build --locked --release
cargo run --locked --release -- ws://127.0.0.1:7340/ws
```

With no argument, the client reads `CONNECTOME_WS`, defaulting to the Lustre loopback endpoint above. The host owns the session and history. The client rebuilds its transcript from the host on attachment or reconnection. It never retries submitted messages.

Enter sends. Alt+Enter and Ctrl+J insert a newline. Paste uses bracketed paste when supported by the terminal. Ctrl+V toggles verbosity, Esc interrupts the turn, and the mouse wheel or Page Up/Down scrolls. Ctrl+C detaches immediately, even with an unsent draft. Ctrl+D also detaches when the composer is empty. The upstream `/quit` and `/q` commands shut down the resident.

## Check compatibility

```sh
nix flake check --no-update-lock-file --print-build-logs
```

The flake supplies Bun, the pinned stock host, both terminal clients and the Python PTY driver. The check starts disposable residents with the mock provider, compares terminal cells and command effects, and exercises detach and resume during streaming. It runs on x86_64 Linux and needs only loopback networking.

The upstream version and update procedure live in [the parity suite](verify/README.md). Consumers can pin a TUI release using the flake's default package.
