# DDTank 4.1 — Rust Launcher (`launcher-rs`)

Native desktop launcher for DDTank 4.1 (Gunny) embedding [`ruffle_core`](https://github.com/ruffle-rs/ruffle) (`v0.8.0`) + `wgpu` + `egui`.

## Features (M1 + M2)

- **Reuses the original SWFs untouched** (`Loading.swf`, `1.png`, `2.png`, art/audio from `Tank.Web`) — **zero server modifications needed**.
- **Smart Auto Socket Transport**:
  - **Auto (default)**: probes direct raw TCP (`TCP_NODELAY`, rewriting Docker `127.0.0.1` to the connected server host); if blocked by firewall (only port `16200` exposed), automatically falls back to `Tank.Web`'s WebSocket proxy (`/socket/{port}`).
  - **WebSocket Ping keepalive (30s)** keeps idle sessions alive through nginx/Cloudflare/NAT proxies.
- **Persistent `/resource/` Disk Cache**:
  - Caches static `/resource/*` art, map, UI, and audio files atomically on disk (`%LOCALAPPDATA%\ddtank-launcher\cache`), while never caching `/Request/*` or `/flash/*` (`2.png`, `config.xml`) so server updates apply immediately.
  - Blocks dead 2012 legacy telemetry/SNS domains (`7road.com`, `zing.vn`, `the9.com`, etc.) so fetches never stall, and rewrites loopback `config.xml` asset URLs automatically when playing over LAN/Tailscale.
- **Resilient Audio Backend (`ResilientAudioBackend`)**:
  - Replaces stock `CpalAudioBackend` to avoid panics on Windows WASAPI device disconnects, automatically recovers when unplugging/switching headphones or Bluetooth devices, and includes a **🔄 Reset âm thanh** button + master volume slider in the toolbar.
- **Windows Stability & Diagnostics**:
  - 8 MiB Windows stack size (`build.rs` `/STACK:8388608`) to prevent AVM2 stack overflows.
  - Prefers **DX12** on Windows (`--graphics auto|dx12|vulkan|gl`), catches non-fatal `wgpu` errors without panicking, and polls GPU memory cleanup every frame.
  - Writes logs to `%LOCALAPPDATA%\ddtank-launcher\logs\launcher.log` and full crash reports (with **AVM2 callstack**, GPU info, and Rust backtrace) to `crash.log`.
- **Memory Optimization (Anti-RAM Bloat)**:
  - Requests the `wgpu` device with `MemoryHints::MemoryUsage` (8–64 MiB DX12/Vulkan sub-allocation blocks instead of 128–256 MiB) and defaults to `QualityPreset::Medium` (2× MSAA).
  - Defers `Player::render()` to at most once per `RedrawRequested` frame paired directly with `device.poll()`, preventing duplicate GPU submissions from piling up during bursty input/network events.
  - Tightens Ruffle's `gc-arena` pacing (`sleep_factor = 0.15` vs default `0.5`) and periodically runs a full AVM2 GC cycle + flushes `WgpuRenderBackend::texture_pool` every 45s (or early when GPU reserved memory exceeds 384 MiB), with a live **🧹 RAM** monitor/cleanup button in the toolbar.
- **Native Vietnamese fonts & IME**: loads system Unicode TTF fonts via `fontdb` + `FontDefinition::FontFile` for both Flash and launcher UI.

## Build & Run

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
  --transport auto --graphics auto

# Bypass login with a direct Loading.swf URL (and disable cache / show debug UI)
cargo run --release -p ddtank-launcher -- \
  --swf-url "http://127.0.0.1:16200/flash/Loading.swf?user=test1&key=...&config=http://127.0.0.1:16200/flash/config.xml" \
  --transport ws --no-cache --debug-ui
```

## Run Unit Tests

```bash
cargo test --workspace
```

## Patching Ruffle Directly

To fix Ruffle emulator bugs directly in Rust (e.g., `NetStream.soundTransform`, `BlendMode.ALPHA`, `Stage.getObjectsUnderPoint`):

```bash
chmod +x launcher-rs/scripts/setup-ruffle-patch.sh
./launcher-rs/scripts/setup-ruffle-patch.sh
```

Then uncomment the `[patch."https://github.com/ruffle-rs/ruffle"]` block in `launcher-rs/Cargo.toml` and rebuild.
