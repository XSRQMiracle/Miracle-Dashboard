# Miracle Dashboard

[简体中文](README.zh-CN.md) | English

Miracle Dashboard is a lightweight cross-platform system monitor for macOS, Linux, and Windows. It runs as a single Rust daemon and serves a Svelte dashboard that can stay open on an always-on browser screen, similar to the Performance tab in Windows Task Manager but with CPU, GPU, memory, disk, network, power, sensors, processes, and alerts on one page

## Highlights

- Single local daemon with embedded WebUI, no database and no agent cluster
- One backend sampler feeds all browser clients, so extra dashboards do not multiply polling work
- Real-time WebSocket updates with an in-memory history buffer for recent sparklines
- Compact dark UI built for 1080p, 4K, and landscape wall displays
- macOS Apple Silicon GPU, CPU clock, temperature, and power data through `macmon`
- Linux NVIDIA GPU data through NVML, with best-effort Intel and AMD GPU providers
- Optional bearer-token protection when binding outside localhost
- Optional Prometheus text metrics

## Platform Support

| Area | macOS Apple Silicon | Linux | Windows |
| --- | --- | --- | --- |
| CPU, memory, disks, networks, processes | `sysinfo` | `sysinfo` | `sysinfo` |
| Sensors | `sysinfo` where available | `sysinfo` where available | `sysinfo` where available |
| Battery and battery-side power | `ioreg` | `/sys/class/power_supply` | `GetSystemPowerStatus` |
| GPU | `macmon` | NVIDIA NVML, `intel_gpu_top -J`, `amd-smi`/`rocm-smi` | NVIDIA NVML |
| Service examples | launchd plist | systemd unit | WinSW |

Unavailable providers return structured `status: "unavailable"` data with a reason, so the dashboard keeps running when a driver, tool, sensor, or permission is missing

## Requirements

- Rust 1.95 or newer
- Node.js 22 for building the WebUI. The repo includes `.node-version`; `fnm use` works well
- macOS: Xcode Command Line Tools. If your selected Xcode cannot run `xcrun`, set `DEVELOPER_DIR=/Library/Developer/CommandLineTools`
- Linux NVIDIA GPU metrics: installed NVIDIA driver with NVML available
- Linux Intel GPU metrics: `intel_gpu_top` available in `PATH`
- Linux AMD GPU metrics: `amd-smi` or `rocm-smi` available in `PATH`

## Quick Start

```sh
eval "$(fnm env --use-on-cd)"
fnm use
npm --prefix web ci
npm --prefix web run build
cargo run -p daemon -- --bind 127.0.0.1:7319
```

Open <http://127.0.0.1:7319>

On Macs with a broken selected Xcode toolchain, run the daemon commands with:

```sh
DEVELOPER_DIR=/Library/Developer/CommandLineTools cargo run -p daemon -- --bind 127.0.0.1:7319
```

### Windows

```powershell
cargo build --release -p daemon
.\target\release\daemon.exe --config config.example.toml
```

Open http://127.0.0.1:7319

> **Note**: NVIDIA GPU monitoring requires an NVIDIA driver. On WDDM mode, reported VRAM usage may be incomplete

## Useful Commands

```sh
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo run -p xtask -- bundle-web
cargo run -p xtask -- check
cargo run -p xtask -- release
```

`xtask release` builds the WebUI and then creates `target/release/daemon`. Rename or install that binary as `miracle-dashboard` if you want a friendlier command name:

```sh
install -m 0755 target/release/daemon /usr/local/bin/miracle-dashboard
```

## Configuration

Configuration is merged in this order, with later layers winning:

1. built-in defaults
2. TOML config from `--config <file>` or `./miracle-dashboard.toml`
3. environment variables
4. CLI flags

Example TOML:

```toml
bind = "127.0.0.1:7319"
interval_ms = 1000
retention_seconds = 900
process_limit = 12
enable_prometheus = false
# auth_token = "change-me"
```

Environment variables use the `MIRACLE_` prefix:

```sh
MIRACLE_BIND=0.0.0.0:7319
MIRACLE_INTERVAL_MS=500
MIRACLE_RETENTION_SECONDS=900
MIRACLE_AUTH_TOKEN=change-me
MIRACLE_PROCESS_LIMIT=12
MIRACLE_ENABLE_PROMETHEUS=true
```

CLI flags:

```sh
miracle-dashboard \
  --bind 127.0.0.1:7319 \
  --interval-ms 1000 \
  --retention-seconds 900 \
  --process-limit 12 \
  --enable-prometheus true
```

When binding outside localhost, set `--auth-token` or `MIRACLE_AUTH_TOKEN` unless the dashboard is already protected by another trusted network boundary

## API

All API routes accept authentication through `Authorization: Bearer <token>`, `x-miracle-token: <token>`, or `?token=<token>` when an auth token is configured

| Route | Purpose |
| --- | --- |
| `GET /` | Embedded WebUI |
| `GET /api/v1/health` | daemon health, version, uptime |
| `GET /api/v1/capabilities` | detected collectors and availability |
| `GET /api/v1/snapshot` | latest full `MetricsFrame` |
| `GET /api/v1/history?window=15m` | recent in-memory frames |
| `GET /api/v1/stream?interval_ms=1000` | WebSocket stream |
| `GET /metrics` | Prometheus text metrics when enabled |

Example:

```sh
curl http://127.0.0.1:7319/api/v1/snapshot
```

The primary payload shape is:

```text
MetricsFrame {
  timestamp,
  sample_interval_ms,
  host,
  cpu,
  memory,
  power?,
  gpus[],
  disks[],
  networks[],
  sensors[],
  processes[],
  warnings[]
}
```

## WebUI

The first screen is the dashboard itself. There is no landing page. The UI includes:

- CPU summary, dynamic clock, load average, and per-core bars
- GPU load, memory, clock, temperature, and power when available
- Memory and swap usage
- Battery, remaining time, charge/discharge power, cycle count, and temperature when a battery exists
- Disk capacity plus read/write throughput history
- Network address, receive/transmit throughput history, and interface selection
- Sensors, top processes, system information, live status, refresh rate, pause, and theme controls

## Running as a Service

macOS launchd example:

```sh
sudo install -m 0755 target/release/daemon /usr/local/bin/miracle-dashboard
cp examples/launchd/com.miracle.dashboard.plist ~/Library/LaunchAgents/
launchctl load ~/Library/LaunchAgents/com.miracle.dashboard.plist
```

Linux systemd example:

```sh
sudo useradd --system --create-home miracle-dashboard
sudo install -m 0755 target/release/daemon /usr/local/bin/miracle-dashboard
sudo cp examples/systemd/miracle-dashboard.service /etc/systemd/system/
sudo systemctl daemon-reload
sudo systemctl enable --now miracle-dashboard
```

### Windows

```powershell
# 1. Build the binary
cargo build --release -p daemon

# 2. Download WinSW v2.12.0 from:
#    https://github.com/winsw/winsw/releases/tag/v2.12.0
#    Get WinSW-x64.exe

# 3. Set up service files in the same directory:
#    - daemon.exe (from target/release/)
#    - config.example.toml (renamed to config.toml)
#    - miracle-dashboard.xml (from examples/windows/)
#    - WinSW-x64.exe (renamed to miracle-dashboard.exe)
#
#    Then run as Administrator:
miracle-dashboard.exe install
miracle-dashboard.exe start

# 4. Service will auto-start on boot
#    To uninstall:
miracle-dashboard.exe stop
miracle-dashboard.exe uninstall
```

### Windows Known Limitations

- **GPU Memory**: On WDDM mode, NVML-reported VRAM usage may be incomplete (GPU driver manages memory). TCC mode is more accurate
- **Non-NVIDIA GPUs**: AMD/Intel GPUs are not supported on Windows yet. Only NVIDIA GPUs via NVML
- **Sensor Data**: `sysinfo` on Windows provides limited sensor information compared to Linux
- **Power/Battery**: `GetSystemPowerStatus` provides basic AC/battery status but not power consumption in watts

## Docker

```sh
docker build -t miracle-dashboard:0.1.0-dev 
docker run --rm -p 7319:7319 miracle-dashboard:0.1.0-dev
```

Containerized GPU and host-level sensor visibility depends on the container runtime, device mounts, and driver configuration

## Release

Version `0.1.0-dev` is a development preview. It is suitable for local testing and iteration, but it is not yet marked as a stable `1.0.0` release. To create a release build locally:

```sh
cargo run -p xtask -- release
```

The GitHub Actions release workflow runs for tags named `v*` and uploads macOS/Linux binary archives. A typical release sequence is:

```sh
git tag -a v0.1.0-dev -m "Miracle Dashboard v0.1.0-dev"
git push origin main --tags
```

## Security Notes

Miracle Dashboard is read-only and does not expose process-kill or system mutation endpoints. By default it binds to `127.0.0.1:7319`. If you expose it to a LAN display, use a token or put it behind a trusted reverse proxy or private network

## Project Layout

- `apps/daemon`: Rust daemon, REST API, WebSocket stream, Prometheus rendering, embedded static assets
- `crates/metrics-core`: shared metric models, collectors, history buffer, GPU and power providers
- `web`: Svelte + TypeScript dashboard using `uPlot`
- `xtask`: convenience commands for WebUI bundling and release builds
- `examples`: launchd and systemd service examples

## Reference Notes

The platform split follows the same spirit as btop's collectors: isolate OS-specific probes, keep previous samples for rate deltas, and degrade when a sensor or privilege is missing. Useful reference files:

- <https://github.com/aristocratos/btop/blob/main/src/linux/btop_collect.cpp>
- <https://github.com/aristocratos/btop/blob/main/src/osx/btop_collect.cpp>

## License

[MIT License](LICENSE)
