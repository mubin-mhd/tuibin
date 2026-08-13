# ssh-portfolio

An interactive developer portfolio you visit with `ssh` — a polished terminal
UI served straight from a Rust SSH server.

```
ssh -p 2222 profile@your-domain.com
```

```
╭──────────────────────────────────────────────────────────────────────╮
│                                                                      │
│                               ◆ ◆ ◆                                  │
│                                                                      │
│                    M U B I N   M U H A M M A D                       │
│                                                                      │
│                        FRONTEND ENGINEER                             │
│                                                                      │
│              Building fast, accessible web experiences               │
│                                                                      │
│    React  •  TypeScript  •  Web Performance  •  SEO  •  Rust         │
│                                                                      │
│   ─ NAVIGATION ────────────────────────────────────────────────      │
│                                                                      │
│   ❯ [1] About         Who I am and what I care about                 │
│     [2] Experience    Where I have worked                            │
│     [3] Projects      Things I have built                            │
│     [4] Skills        Technologies I work with                       │
│     [5] Contact       How to reach me                                │
│                                                                      │
│         ↑↓  navigate    ⏎  select    1-5  jump    q  quit            │
╰──────────────────────────────────────────────────────────────────────╯
```

## Features

- **SSH portfolio** — a real SSH server ([russh](https://github.com/Eugeny/russh))
  that serves the TUI to any SSH client; no shell, no command execution
- **Interactive TUI** — screens for About, Experience (timeline), Projects
  (browsable cards with detail view), Skills (grouped bars) and Contact,
  built with [ratatui](https://ratatui.rs)
- **Keyboard-first navigation** — vim keys, arrows, number shortcuts,
  `Esc`/`Enter`, `q`/`Ctrl+C`
- **Responsive layout** — adapts from 80x24 upwards; small terminals get a
  friendly resize message instead of a broken layout
- **Configurable content** — everything you see is loaded from
  [data/profile.toml](data/profile.toml); no content is hardcoded in the UI
- **Secure authentication** — optional public-key auth via an
  `authorized_keys` file, optional username restriction, connection limits
- **One code path** — the same application state and renderer drive both the
  local terminal and every SSH session

## Quick start (local)

```sh
cargo run
```

That's it — the portfolio opens in your terminal. Edit
[data/profile.toml](data/profile.toml) and restart to see your own content.

### Key bindings

| Key            | Action                            |
| -------------- | --------------------------------- |
| `1`–`5`        | Jump to About … Contact           |
| `h` / `←`      | Previous screen                   |
| `l` / `→`      | Next screen                       |
| `j` / `↓`      | Move down / scroll                |
| `k` / `↑`      | Move up / scroll                  |
| `Enter`        | Select (open menu entry, project) |
| `Esc`          | Back (close detail, go home)      |
| `q` / `Ctrl+C` | Quit                              |

## Running the SSH server

```sh
cp .env.example .env       # then edit to taste
cargo run -- --server
```

Connect from another terminal:

```sh
ssh -p 2222 profile@localhost
```

On first start the server generates an Ed25519 host key at
`SSH_HOST_KEY_PATH`. Keys and `.env` are gitignored — never commit them.

### Configuration

All configuration is via environment variables (a `.env` file in the working
directory is loaded automatically; see [.env.example](.env.example)):

| Variable               | Default               | Purpose                                         |
| ---------------------- | --------------------- | ----------------------------------------------- |
| `SSH_HOST`             | `127.0.0.1`           | Bind address (`0.0.0.0` for public access)      |
| `SSH_PORT`             | `2222`                | Bind port                                       |
| `SSH_USERNAME`         | _(any)_               | If set, only this SSH username may log in       |
| `SSH_HOST_KEY_PATH`    | `./keys/host_key`     | Host private key, generated if missing          |
| `AUTHORIZED_KEYS_PATH` | _(none)_              | `authorized_keys` file enabling public-key auth |
| `SSH_MAX_SESSIONS`     | `32`                  | Concurrent session limit                        |
| `PROFILE_PATH`         | `./data/profile.toml` | Portfolio content                               |
| `RUST_LOG`             | `ssh_portfolio=info`  | Log filter (`tracing` EnvFilter syntax)         |

Validate everything without starting the server:

```sh
cargo run -- --check-config
```

### Authentication modes

- **Open portfolio** (default, no `AUTHORIZED_KEYS_PATH`): anyone can connect
  — the usual setup for a public showcase. The server logs a warning so this
  is never enabled by accident.
- **Restricted**: set `AUTHORIZED_KEYS_PATH` to a standard OpenSSH
  `authorized_keys` file. Only listed public keys can log in:

  ```sh
  mkdir -p keys
  cat ~/.ssh/id_ed25519.pub >> keys/authorized_keys
  AUTHORIZED_KEYS_PATH=./keys/authorized_keys cargo run -- --server
  ```

## CLI

```
portfolio [COMMAND]

  --local          Run the TUI in the current terminal (default)
  --server         Run the SSH server
  --check-config   Validate configuration and profile, then exit
  --help           Show help
```

## Project structure

```
├── data/
│   └── profile.toml        # portfolio content (the only file you must edit)
├── config/
│   └── example.env         # documented configuration template
├── src/
│   ├── main.rs             # CLI entry point, mode selection, logging setup
│   ├── lib.rs              # crate root
│   ├── config.rs           # env-based configuration + tiny .env loader
│   ├── error.rs            # project error type (thiserror)
│   ├── profile/
│   │   ├── mod.rs          # TOML loading + validation
│   │   └── model.rs        # serde data model
│   ├── tui/
│   │   ├── app.rs          # application state & key handling (transport-agnostic)
│   │   ├── event.rs        # crossterm events + raw-byte ANSI key decoder for SSH
│   │   ├── ui.rs           # all rendering, driven purely by App state
│   │   ├── theme.rs        # centralized colors & styles
│   │   └── mod.rs          # local event loop + terminal restore guard
│   └── ssh/
│       ├── server.rs       # russh bootstrap, host key management, accept loop
│       ├── session.rs      # per-connection handler, SSH channel ⇄ ratatui bridge
│       └── auth.rs         # authentication policy + authorized_keys parsing
└── tests/                  # profile parsing, navigation, auth, rendering
```

### How the SSH ⇄ TUI bridge works

```
ssh client ──► russh server ──► auth ──► session channel
                                             │
             pty_request (cols × rows) ──► Terminal::resize
             shell_request ──────────────► alternate screen + first draw
             data (raw bytes) ──► ANSI key decoder ──► App::handle_key
                                                          │ state change
             ssh channel ◄── rendered ANSI ◄── ratatui draw
```

Each connection gets its own `App` and a ratatui `Terminal` whose backend
writes into the SSH channel through a small forwarding task, so the
synchronous renderer never blocks the async server. Window-change requests
resize the fixed viewport on the fly, and the client's terminal is always
restored (alternate screen left, cursor shown) on exit or disconnect.

## Security

Treated as a real network service:

- **No shell access** — the only thing a client can ever reach is the
  portfolio TUI; there is no exec, no subsystem, no filesystem access
- **Public-key authentication** with a configurable `authorized_keys` file,
  plus optional username restriction
- **Connection limits** — a semaphore caps concurrent sessions
  (`SSH_MAX_SESSIONS`); extra channels on a connection are rejected
- **No secrets in the repo** — host keys are generated at runtime and
  gitignored; auth failures are rate-limited by russh's rejection delay
- **Structured logging** via `tracing` (connections, auth results, PTY and
  session lifecycle) — never passwords or key material

## Development

```sh
cargo fmt        # formatting
cargo clippy     # lints (passes clean)
cargo test       # 27 tests: parsing, navigation, auth, rendering
```

## Deploying

Any Linux box works:

```sh
cargo build --release
SSH_HOST=0.0.0.0 SSH_PORT=2222 ./target/release/portfolio --server
```

Point a DNS record at the machine and share:

```sh
ssh -p 2222 profile@your-domain.com
```

To serve on port 22 directly, either give the binary the
`CAP_NET_BIND_SERVICE` capability or redirect 22 → 2222 with your firewall,
and keep the system's own sshd on another port.

## License

MIT
