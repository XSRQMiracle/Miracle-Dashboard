# Miracle Dashboard

简体中文 | [English](README.md)

Miracle Dashboard 是一个轻量级的跨平台本机状态检测器，支持 macOS、Linux 和 Windows。它以单个 Rust daemon 运行，并内嵌一个 Svelte Web 仪表盘，适合长时间挂在浏览器或外接屏幕上，效果接近 Windows 任务管理器的“性能”页，但把 CPU、GPU、内存、磁盘、网络、功率、电池、传感器、进程和告警集中在同一页

## 特性

- 单机本地 daemon，不需要数据库，也不做多机观测平台
- 后端只采样一份数据并广播给所有浏览器客户端，多个屏幕不会叠加采样压力
- WebSocket 实时刷新，并保留一段内存历史数据用于波动线
- 紧凑深色界面，适合 1080p、4K 和横屏常亮场景
- macOS Apple Silicon 通过 `macmon` 获取 GPU、CPU 动态频率、温度和功耗数据
- Linux NVIDIA 通过 NVML 获取 GPU 数据，Intel/AMD GPU 通过系统工具尽力适配
- 绑定到非 localhost 时支持可选 token 认证
- 可选 Prometheus 文本指标

## 平台支持

| 模块 | macOS Apple Silicon | Linux | Windows |
| --- | --- | --- | --- |
| CPU、内存、硬盘、网络、进程 | `sysinfo` | `sysinfo` | `sysinfo` |
| 传感器 | `sysinfo` 可用项 | `sysinfo` 可用项 | `sysinfo` 可用项 |
| 电池与电池侧功率 | `ioreg` | `/sys/class/power_supply` | `GetSystemPowerStatus` |
| GPU | `macmon` | NVIDIA NVML、`intel_gpu_top -J`、`amd-smi`/`rocm-smi` | NVIDIA NVML |
| 服务示例 | launchd plist | systemd unit | WinSW |

如果某个 provider 因驱动、工具、权限或平台原因不可用，API 会返回结构化的 `status: "unavailable"` 和原因，前端不会因为缺少某个指标而中断

## 环境要求

- Rust 1.95 或更新版本
- Node.js 22 用于构建 WebUI。仓库包含 `.node-version`，可以直接配合 `fnm use`
- macOS：需要 Xcode Command Line Tools。如果当前选中的 Xcode 无法正常运行 `xcrun`，请设置 `DEVELOPER_DIR=/Library/Developer/CommandLineTools`
- Linux NVIDIA GPU 指标：需要已安装 NVIDIA 驱动并能访问 NVML
- Linux Intel GPU 指标：需要 `intel_gpu_top` 在 `PATH` 中可用
- Linux AMD GPU 指标：需要 `amd-smi` 或 `rocm-smi` 在 `PATH` 中可用
- Windows NVIDIA GPU 指标：需要已安装 NVIDIA 驱动（NVML 通过 `nvml.dll` 动态加载）

## 快速开始

```sh
eval "$(fnm env --use-on-cd)"
fnm use
npm --prefix web ci
npm --prefix web run build
cargo run -p daemon -- --bind 127.0.0.1:7319
```

然后打开 <http://127.0.0.1:7319>

如果 macOS 当前选中的 Xcode 工具链有问题，可以这样运行 daemon：

```sh
DEVELOPER_DIR=/Library/Developer/CommandLineTools cargo run -p daemon -- --bind 127.0.0.1:7319
```

### Windows

```powershell
cargo build --release -p daemon
.\target\release\daemon.exe --config config.example.toml
```

打开 <http://127.0.0.1:7319>

> **注意**：NVIDIA GPU 监控需要安装 NVIDIA 驱动。WDDM 模式下显存占用数据可能不完整

## 常用命令

```sh
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo run -p xtask -- bundle-web
cargo run -p xtask -- check
cargo run -p xtask -- release
```

`xtask release` 会先构建 WebUI，再生成 `target/release/daemon`。如果希望命令名更直观，可以安装为 `miracle-dashboard`：

```sh
install -m 0755 target/release/daemon /usr/local/bin/miracle-dashboard
```

## 配置

配置按下面顺序合并，越靠后的优先级越高：

1. 内置默认值
2. `--config <file>` 指定的 TOML，或当前目录下的 `./miracle-dashboard.toml`
3. 环境变量
4. CLI 参数

TOML 示例：

```toml
bind = "127.0.0.1:7319"
interval_ms = 1000
retention_seconds = 900
process_limit = 12
enable_prometheus = false
# auth_token = "change-me"
```

环境变量使用 `MIRACLE_` 前缀：

```sh
MIRACLE_BIND=0.0.0.0:7319
MIRACLE_INTERVAL_MS=500
MIRACLE_RETENTION_SECONDS=900
MIRACLE_AUTH_TOKEN=change-me
MIRACLE_PROCESS_LIMIT=12
MIRACLE_ENABLE_PROMETHEUS=true
```

CLI 示例：

```sh
miracle-dashboard \
  --bind 127.0.0.1:7319 \
  --interval-ms 1000 \
  --retention-seconds 900 \
  --process-limit 12 \
  --enable-prometheus true
```

当监听地址不是 localhost 时，建议设置 `--auth-token` 或 `MIRACLE_AUTH_TOKEN`，除非它已经位于可信的反向代理或私有网络后面

## API

配置 token 后，所有 API 路由都支持三种认证方式：`Authorization: Bearer <token>`、`x-miracle-token: <token>` 或 `?token=<token>`

| 路由 | 用途 |
| --- | --- |
| `GET /` | 内嵌 WebUI |
| `GET /api/v1/health` | daemon 健康状态、版本、运行时间 |
| `GET /api/v1/capabilities` | 当前机器支持的采集能力 |
| `GET /api/v1/snapshot` | 最新完整 `MetricsFrame` |
| `GET /api/v1/history?window=15m` | 最近一段内存历史数据 |
| `GET /api/v1/stream?interval_ms=1000` | WebSocket 实时流 |
| `GET /metrics` | 启用 Prometheus 后的文本指标 |

示例：

```sh
curl http://127.0.0.1:7319/api/v1/snapshot
```

主数据结构：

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

打开后的首屏就是仪表盘，没有 landing page。界面包含：

- CPU 总览、动态 Clock、Load Average 和每核心使用率
- GPU 使用率、显存、频率、温度和功率，可用时自动显示
- 内存和 Swap
- 有电池时显示电量、剩余时间、充放电功率、循环次数和温度
- 磁盘容量、读写速率和历史波动线
- 网络地址、上下行速率、历史波动线和网卡选择
- 传感器、Top Processes、系统信息、Live 状态、刷新速度、暂停和主题切换

## 作为服务运行

macOS launchd 示例：

```sh
sudo install -m 0755 target/release/daemon /usr/local/bin/miracle-dashboard
cp examples/launchd/com.miracle.dashboard.plist ~/Library/LaunchAgents/
launchctl load ~/Library/LaunchAgents/com.miracle.dashboard.plist
```

Linux systemd 示例：

```sh
sudo useradd --system --create-home miracle-dashboard
sudo install -m 0755 target/release/daemon /usr/local/bin/miracle-dashboard
sudo cp examples/systemd/miracle-dashboard.service /etc/systemd/system/
sudo systemctl daemon-reload
sudo systemctl enable --now miracle-dashboard
```

### Windows

```powershell
# 1. 构建二进制
cargo build --release -p daemon

# 2. 下载 WinSW v2.12.0：
#    https://github.com/winsw/winsw/releases/tag/v2.12.0
#    获取 WinSW-x64.exe

# 3. 将以下文件放在同一目录：
#    - daemon.exe（来自 target/release/）
#    - config.example.toml（重命名为 config.toml）
#    - miracle-dashboard.xml（来自 examples/windows/）
#    - WinSW-x64.exe（重命名为 miracle-dashboard.exe）
#
#    然后以管理员身份运行：
miracle-dashboard.exe install
miracle-dashboard.exe start

# 4. 服务将开机自启动
#    卸载命令：
miracle-dashboard.exe stop
miracle-dashboard.exe uninstall
```

### Windows 已知限制

- **GPU 显存**：WDDM 模式下 NVML 报告的显存占用可能不完整（GPU 驱动管理显存）。TCC 模式更准确
- **非 NVIDIA GPU**：Windows 暂不支持 AMD/Intel GPU，仅通过 NVML 支持 NVIDIA
- **传感器数据**：`sysinfo` 在 Windows 上提供的传感器信息比 Linux 少
- **电源/电池**：`GetSystemPowerStatus` 提供基础 AC/电池状态，但不提供功耗瓦数

## Docker

```sh
docker build -t miracle-dashboard:0.1.0-dev .
docker run --rm -p 7319:7319 miracle-dashboard:0.1.0-dev
```

容器内能看到多少 GPU 和主机传感器数据，取决于运行时、设备挂载和驱动配置

## 发布

`0.1.0-dev` 是开发预览版，适合本地测试和继续迭代，还不标记为稳定的 `1.0.0`。本地构建发布二进制：

```sh
cargo run -p xtask -- release
```

GitHub Actions 发布 workflow 会在 `v*` tag 上运行，并上传 macOS/Linux 二进制归档。典型发布流程：

```sh
git tag -a v0.1.0-dev -m "Miracle Dashboard v0.1.0-dev"
git push origin main --tags
```

## 安全说明

Miracle Dashboard 只读运行，不提供结束进程或修改系统状态的接口。默认监听 `127.0.0.1:7319`。如果要开放给局域网屏幕，请使用 token，或把它放在可信的反向代理/私有网络后面

## 项目结构

- `apps/daemon`：Rust daemon、REST API、WebSocket、Prometheus 输出、内嵌静态资源
- `crates/metrics-core`：共享数据模型、采集器、历史缓冲区、GPU 和电源 provider
- `web`：Svelte + TypeScript 仪表盘，图表使用 `uPlot`
- `xtask`：WebUI 打包和 release 构建命令
- `examples`：launchd 和 systemd 服务示例

## 参考

平台采集层参考了 btop 的思路：隔离 OS-specific probe，用上一次采样计算速率 delta，并在传感器或权限缺失时降级。参考文件：

- <https://github.com/aristocratos/btop/blob/main/src/linux/btop_collect.cpp>
- <https://github.com/aristocratos/btop/blob/main/src/osx/btop_collect.cpp>

## License

[MIT License](LICENSE)
