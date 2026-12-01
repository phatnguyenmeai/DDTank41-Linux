# DDTank 4.1 — Rust Native Client (`client-rs`)

Native Rust client workspace for DDTank 4.1 (Windows-first, also builds on Linux/macOS).

## Workspace layout

- `crates/ddtank-proto` — Wire protocol: 20-byte header, checksum, rolling XOR stream cipher, RSA PKCS#1 v1.5 login, packet opcodes.
- `crates/ddtank-net` — Portal HTTP client (`register`, `login`, `Request/Login.ashx`, `VisualizeRegister.ashx`, `ServerList.ashx`) and `GameConnection` supporting **Auto** (TCP `TCP_NODELAY` → WebSocket fallback), **TCP**, and **WebSocket**.
- `crates/ddtank-data` — Fetches, caches, decompresses (zlib), and parses `TemplateAllList.xml`, `LoadMapsItems.xml`, and `BallList.xml`.
- `ddtank-client` — Desktop UI (`eframe` + `wgpu`: DX12/Vulkan on Windows) with custom server input, saved server list, Auto/TCP/WS selector, login & quick register, character creation, server list, item/map browser, and live packet log.
- `tools/ddtank-bot` — Headless CLI client for testing protocol and server connectivity.
- `tools/ddtank-assets` — Offline SWF extractor (supports disguised `.png` SWFs, lossless/JPEG+alpha images, MP3 sounds, JSON manifest).

## Build & Run on Windows

Install [Rust (rustup)](https://rustup.rs/), then in `client-rs/`:

```powershell
cargo run --release -p ddtank-client
```

The release executable is at `target\release\ddtank-client.exe`.

## Run CLI Bot (M0 test)

```bash
cargo run -p ddtank-bot -- \
  --server http://127.0.0.1:16200 \
  --user rustbot1 --password testpass \
  --register --transport auto --duration 10
```

## Extract SWF Assets (offline)

```bash
cargo run --release -p ddtank-assets -- \
  --input "../Source Flash/FlashSV1/Loading.swf" \
  --output ./extracted/loading
```

## Run Tests

```bash
cargo test --workspace
# With local Docker server running on 127.0.0.1:16200:
cargo test -p ddtank-data -- --ignored --nocapture
```
