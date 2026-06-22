# Miracle Dashboard — Windows Service

Run Miracle Dashboard as a Windows background service using [WinSW](https://github.com/winsw/winsw)
v2.12.0

## Prerequisites

- Windows 10 or Windows 11
- The `daemon.exe` binary built from source:
  ```powershell
  cargo build --release -p daemon
  ```
- [WinSW v2.12.0](https://github.com/winsw/winsw/releases/tag/v2.12.0)
  (`WinSW-x64.exe`)

## Quick Start

1. **Download WinSW** — place `WinSW-x64.exe` in this directory (next to
   `install-service.ps1`), or pass its path via `-WinSWSource`

2. **Open an Administrator PowerShell** — the installer requires admin
   privileges to create the service

3. **Run the installer:**
   ```powershell
   cd examples\windows
   .\install-service.ps1
   ```

   This copies the daemon, config, and WinSW wrapper to
   `C:\Program Files\Miracle Dashboard`, registers the service, and starts it
   The dashboard is then available at <http://127.0.0.1:7319>

## Custom Install Directory

```powershell
.\install-service.ps1 -InstallDir "D:\Services\Miracle Dashboard"
```

## Manual Installation

If you prefer to set things up by hand:

```powershell
# 1. Create install directory
mkdir "C:\Program Files\Miracle Dashboard"

# 2. Copy files
copy target\release\daemon.exe      "C:\Program Files\Miracle Dashboard\"
copy config.example.toml            "C:\Program Files\Miracle Dashboard\config.toml"
copy examples\windows\miracle-dashboard.xml "C:\Program Files\Miracle Dashboard\"
copy WinSW-x64.exe                  "C:\Program Files\Miracle Dashboard\miracle-dashboard.exe"

# 3. Register and start
& "C:\Program Files\Miracle Dashboard\miracle-dashboard.exe" install
& "C:\Program Files\Miracle Dashboard\miracle-dashboard.exe" start
```

## Service Management

All commands must run from an **Administrator** PowerShell prompt

| Action | Command |
|--------|---------|
| Start  | `& "C:\Program Files\Miracle Dashboard\miracle-dashboard.exe" start` |
| Stop   | `& "C:\Program Files\Miracle Dashboard\miracle-dashboard.exe" stop` |
| Restart| `& "C:\Program Files\Miracle Dashboard\miracle-dashboard.exe" restart` |
| Status | `& "C:\Program Files\Miracle Dashboard\miracle-dashboard.exe" status` |
| Uninstall | `& "C:\Program Files\Miracle Dashboard\miracle-dashboard.exe" uninstall` |

Or use the standard `sc` / `Get-Service` tools:

```powershell
Get-Service miracle-dashboard
Stop-Service miracle-dashboard
Start-Service miracle-dashboard
Restart-Service miracle-dashboard
```

## Log Files

WinSW is configured with rolling log files in the same directory as the
wrapper (`C:\Program Files\Miracle Dashboard`):

| Pattern | Description |
|---------|-------------|
| `miracle-dashboard.out.log` | stdout from the daemon |
| `miracle-dashboard.err.log` | stderr from the daemon |

Each log rolls at 10 MB, keeping the 5 most recent files

To increase log detail, set `RUST_LOG=debug` in the `env` element of
`miracle-dashboard.xml`, then restart the service

## Troubleshooting

**Service fails to start**
1. Check the logs (`miracle-dashboard.err.log`) for the daemon's stderr output
2. Verify `daemon.exe` works standalone:
   ```powershell
   & "C:\Program Files\Miracle Dashboard\daemon.exe" --config "C:\Program Files\Miracle Dashboard\config.toml"
   ```
3. Confirm the path in `miracle-dashboard.xml` uses `%BASE%` correctly — it
   expands to the directory containing `miracle-dashboard.exe`

**Port conflict**
If port `7319` is already in use, edit `config.toml` and change the `bind`
value, then restart the service

**NVIDIA GPU not showing on Windows**
NVML-based GPU metrics are collected via `nvml-wrapper`. Ensure an NVIDIA
driver is installed. On WDDM mode, reported VRAM usage may be incomplete

**Permission errors**
- The installer must run as Administrator
- The service runs as `LocalSystem` by default. If you need a restricted
  account, edit `miracle-dashboard.xml` and add a `<serviceaccount>` section,
  then reinstall

## Uninstall

```powershell
# Stop and remove the service
& "C:\Program Files\Miracle Dashboard\miracle-dashboard.exe" stop
& "C:\Program Files\Miracle Dashboard\miracle-dashboard.exe" uninstall

# Optionally remove the install directory
Remove-Item -Recurse "C:\Program Files\Miracle Dashboard"
```

## References

- [WinSW GitHub](https://github.com/winsw/winsw)
- [WinSW v2.12.0 release](https://github.com/winsw/winsw/releases/tag/v2.12.0)
- [WinSW XML configuration](https://github.com/winsw/winsw/blob/v2.12.0/doc/xmlConfigFile.md)
