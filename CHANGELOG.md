# Changelog

## 0.1.0-dev

Development preview for the local macOS/Linux dashboard.

- Added the Rust daemon with REST API, WebSocket streaming, optional token auth, and optional Prometheus output.
- Added the Svelte dashboard with CPU, GPU, memory, disk, network, power, sensors, top processes, history sparklines, refresh controls, pause, and theme support.
- Added macOS Apple Silicon GPU and dynamic CPU clock sampling through `macmon`.
- Added battery and battery-side power sampling on macOS and Linux.
- Added Linux GPU providers for NVIDIA NVML, Intel `intel_gpu_top -J`, and AMD SMI/ROCm best-effort collection.
- Added launchd, systemd, Docker, CI, and release workflow scaffolding.
