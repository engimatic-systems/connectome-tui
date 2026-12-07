# Stock comparison

The reference is the exact `@animalabs/connectome-host` version in `upstream/package.json`. The npm lockfile fixes its renderer and transitive dependencies. The flake also pins Bun and the Python PTY tooling. Each run starts independent disposable residents with equivalent recipes, local data directories and dynamically allocated loopback ports. Both terminals use identical raw input bytes, dimensions and truecolor capability.

Run `nix flake check -L --no-update-lock-file` from the repository root for a fresh paired comparison plus the client-specific Ctrl+C and Ctrl+D detach tests. Each detach test closes the terminal during a streamed turn, reattaches from another directory, checks the stored reply and sends a follow-up. Ctrl+C also exercises an unsent draft.

Dependabot checks for new stock host releases weekly. To try a candidate by hand, update the exact npm dependency and lockfile, then run the flake check.

```sh
(cd verify/upstream && npm install --package-lock-only --ignore-scripts --save-exact "@animalabs/connectome-host@$VERSION")
nix flake check -L --no-update-lock-file
```

Review the upstream UI and command changes since the previous pin. Add checkpoints for new behaviors, update the client for changed behaviors, and document any deliberate difference in this suite. Once the comparison passes, bump the client version in `Cargo.toml` and `Cargo.lock` and tag the TUI release. The package catalog can then advance its TUI release pin independently.

From the client checkout with pyte and websocket-client installed, run

```sh
python verify/parity.py "$CONNECTOME_HOST" target/release/connectome-tui /tmp/chat.json.gz
python verify/quit.py "$CONNECTOME_HOST" target/release/connectome-tui /tmp/quit.json.gz
python verify/compare.py /tmp/chat.json.gz /tmp/quit.json.gz
```

The committed captures in `verify/evidence` include the terminal glyphs, foreground and background, character attributes, cursor position and visibility at each checkpoint. The main comparison also contains the exact upstream command arguments, submitted chat messages and active-session effects. A Bun preload records the command string at entry to the installed dispatcher. Chat inputs come from the host's stored user rows. Mock reply chunks arrive six characters at a time, 280 ms apart.

The comparator checks 49 chat checkpoints and five setup/fleet checkpoints. It normalizes generated timestamps, tool and session IDs, and the spinner phase. Two startup/interrupt lines identify the transport. Stock prints its local TUI error-log path and labels an interruption as coming from the TUI. The attached client shows its endpoint and session ID and preserves the host's Web UI interrupt reason. The comparator validates both versions and their styles explicitly.

## Pinned command inventory

The installed host's `src/commands.ts` dispatches these top-level names.

| Area | Commands and aliases |
| --- | --- |
| Conversation | `/help`, `/status`, `/clear`, `/history [n]`, `/find`, `/nudge [agent]`, `/newtopic [context]` |
| Record and session | `/undo`, `/redo`, `/checkpoint`, `/restore`, `/branches`, `/checkout`, `/branchto`, `/session` |
| Host and agent | `/recipe`, `/tools`, `/puppet`, `/usage`, `/budget`, `/bug`, `/update`, `/mcp` |
| Recipe/provider-dependent | `/lessons`, `/export`, `/fleet`, `/auth`, `/fast` |
| Shutdown | `/quit`, `/q` |

`/session` accepts list/ls, new/create, switch/sw, rename, delete/rm. `/mcp` accepts list, add, remove, env. `/fleet` accepts list/ls, status, view, peek, stop/kill and restart. Fleet and setup recipes change the available presentation. The setup help and lesson-enabled empty library/export are captured alongside a running fleet child's shutdown confirmation. Fleet panel navigation is outside this chat increment.

`/fast` accepts on, off and status for the Codex subscription adapter. `/auth` accepts status, refresh, login, recheck and token on supported subscription credentials. The mock recipe exercises their unavailable-provider responses. `/update` exposes status, check, install, restart and back according to the host's installation state. The comparison exercises the command surface without performing an installation or credential change.

For socket loss, `python verify/reconnect.py CLIENT ENDPOINT` drops an established WebSocket through a temporary TCP relay after the host accepts a user prompt. It checks the new welcome, a follow-up and the exact stored prompt count. Use a disposable mock resident with delayed stream chunks.
