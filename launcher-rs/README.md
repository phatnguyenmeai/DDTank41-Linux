# DDTank 4.1 — Rust Launcher (`launcher-rs`)

Native desktop launcher for DDTank 4.1 (Gunny) embedding [`ruffle_core`](https://github.com/ruffle-rs/ruffle) (`v0.8.0`) + `wgpu` + `egui`.

## Why this architecture

- **Reuses the original SWFs untouched** (`Loading.swf`, `1.png`, `2.png`, art/audio from `Tank.Web`) — **zero server modifications needed**.
- **Smart Auto Socket Transport**:
  - **Auto (default)**: probes direct raw TCP (`TCP_NODELAY`) to `Road.Service`; if blocked by firewall (e.g. only port `16200` is exposed), automatically falls back to `Tank.Web`'s WebSocket proxy (`/socket/{port}`).
  - **TCP**: direct raw TCP (`TCP_NODELAY`).
  - **WebSocket**: always tunnels over `ws(s)://<server>/socket/{port}` (port `16200` / HTTPS domain).
- **Native Vietnamese fonts**: loads system Unicode TTF fonts via `fontdb` + `FontDefinition::FontFile` for both Flash device fonts and launcher UI.
- **Built-in master volume & mute** in the toolbar (controls both BGM and SFX, working around `NetStream.soundTransform`).
- **Ready for direct Ruffle emulator fixes**: instead of patching AS3 bytecode with FFDec, uncomment `[patch."https://github.com/ruffle-rs/ruffle"]` in `launcher-rs/Cargo.toml` and point it at a local Ruffle checkout/fork.

## Build & Run

### Windows / Linux / macOS

Install [Rust (rustup)](https://rustup.rs/), then in `launcher-rs/`:

```bash
cargo run --release -p ddtank-launcher
```

> On Linux, install ALSA headers (`sudo apt install libasound2-dev`) for `cpal` audio support.

### Useful CLI flags

```bash
# Pre-fill server & auto-login
cargo run --release -p ddtank-launcher -- \
  --server http://127.0.0.1:16200 \
  --user test1 --password testpass --auto-login \
  --transport auto

# Open a direct Loading.swf URL (bypassing login screen)
cargo run --release -p ddtank-launcher -- \
  --swf-url "http://127.0.0.1:16200/flash/Loading.swf?user=test1&key=...&config=http://127.0.0.1:16200/flash/config.xml" \
  --transport ws --debug-ui
```

## Run Unit Tests

```bash
cargo test --workspace
```

## Patching Ruffle Directly

To fix Ruffle bugs in Rust (for example `NetStream.soundTransform`, `BlendMode.ALPHA`, `Stage.getObjectsUnderPoint`, etc.):

```bash
git clone --branch v0.8.0 --depth 1 https://github.com/ruffle-rs/ruffle.git launcher-rs/vendor/ruffle
```

Then uncomment the `[patch."https://github.com/ruffle-rs/ruffle"]` block in `launcher-rs/Cargo.toml` and rebuild.
