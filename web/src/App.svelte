<script lang="ts">
  import {
    Activity,
    Battery,
    Gauge,
    HardDrive,
    MemoryStick,
    Moon,
    Network,
    Pause,
    Play,
    RefreshCw,
    Sun,
    Thermometer,
    Zap,
  } from '@lucide/svelte'
  import { onDestroy, onMount } from 'svelte'
  import Sparkline from './lib/Sparkline.svelte'
  import type { DiskMetrics, GpuMetrics, MetricsFrame, NetworkMetrics, ProcessMetrics } from './types'

  const MAX_POINTS = 900
  const token = new URLSearchParams(window.location.search).get('token')

  let frame: MetricsFrame | null = null
  let history: MetricsFrame[] = []
  let socket: WebSocket | null = null
  let reconnectTimer = 0
  let socketGeneration = 0
  let connection: 'connecting' | 'live' | 'paused' | 'offline' = 'connecting'
  let paused = false
  let refreshRate = normalizeRefreshRate(Number(localStorage.getItem('miracle.refreshRate') ?? 1000))
  let theme = localStorage.getItem('miracle.theme') ?? 'dark'
  let selectedDisk = localStorage.getItem('miracle.disk') ?? 'all'
  let selectedNetwork = localStorage.getItem('miracle.network') ?? 'all'
  let autoNetworkName = ''

  $: document.documentElement.dataset.theme = theme
  $: cpuSeries = history.map((item) => item.cpu.global_usage_percent)
  $: memorySeries = history.map((item) => item.memory.usage_percent)
  $: batterySeries = history.map((item) => item.power?.battery_percent ?? 0)
  $: powerSeries = history.map((item) => item.power?.power_watts ?? 0)
  $: gpu = pickGpu(frame?.gpus ?? [])
  $: gpuSeries = history.map((item) => pickGpu(item.gpus)?.utilization_percent ?? 0)
  $: disk = pickDisk(frame?.disks ?? [], selectedDisk)
  $: diskReadSeries = history.map((item) => pickDisk(item.disks, selectedDisk)?.read_bytes_per_sec ?? 0)
  $: diskWriteSeries = history.map((item) => pickDisk(item.disks, selectedDisk)?.write_bytes_per_sec ?? 0)
  $: if (frame && selectedNetwork === 'all') {
    autoNetworkName = resolveAutoNetworkName(frame.networks, autoNetworkName)
  }
  $: net = pickNetwork(frame?.networks ?? [], selectedNetwork, autoNetworkName)
  $: netRxSeries = history.map((item) => pickNetwork(item.networks, selectedNetwork, autoNetworkName)?.received_bytes_per_sec ?? 0)
  $: netTxSeries = history.map((item) => pickNetwork(item.networks, selectedNetwork, autoNetworkName)?.transmitted_bytes_per_sec ?? 0)
  $: hottestSensor = frame?.sensors
    .filter((sensor) => sensor.temperature_celsius !== undefined)
    .sort((a, b) => (b.temperature_celsius ?? 0) - (a.temperature_celsius ?? 0))[0]

  onMount(() => {
    loadHistory()
    connect()
  })

  onDestroy(() => {
    window.clearTimeout(reconnectTimer)
    socketGeneration += 1
    socket?.close()
  })

  function connect() {
    window.clearTimeout(reconnectTimer)
    const generation = socketGeneration + 1
    socketGeneration = generation
    if (socket) {
      socket.onopen = null
      socket.onmessage = null
      socket.onclose = null
      socket.onerror = null
      socket.close()
    }
    connection = paused ? 'paused' : 'connecting'
    const url = new URL('/api/v1/stream', window.location.href)
    url.protocol = window.location.protocol === 'https:' ? 'wss:' : 'ws:'
    url.searchParams.set('interval_ms', String(refreshRate))
    if (token) url.searchParams.set('token', token)

    const nextSocket = new WebSocket(url)
    socket = nextSocket
    nextSocket.onopen = () => {
      if (generation !== socketGeneration) return
      connection = paused ? 'paused' : 'live'
    }
    nextSocket.onmessage = (event) => {
      if (generation !== socketGeneration) return
      if (paused) return
      const next = JSON.parse(event.data) as MetricsFrame
      pushFrame(next)
      connection = 'live'
    }
    nextSocket.onclose = () => {
      if (generation !== socketGeneration) return
      if (paused) {
        connection = 'paused'
        return
      }
      connection = 'offline'
      reconnectTimer = window.setTimeout(connect, 1200)
    }
    nextSocket.onerror = () => {
      if (generation !== socketGeneration) return
      connection = 'offline'
    }
  }

  async function loadHistory() {
    const url = new URL('/api/v1/history', window.location.href)
    url.searchParams.set('window', '15m')
    if (token) url.searchParams.set('token', token)
    try {
      const response = await fetch(url)
      if (!response.ok) return
      history = mergeFrames(history, (await response.json()) as MetricsFrame[])
      frame = history[history.length - 1] ?? frame
    } catch {
      connection = 'offline'
    }
  }

  function pushFrame(next: MetricsFrame) {
    frame = next
    history = mergeFrames(history, [next]).slice(-MAX_POINTS)
  }

  function mergeFrames(existing: MetricsFrame[], incoming: MetricsFrame[]): MetricsFrame[] {
    const byTimestamp = new Map<string, MetricsFrame>()
    for (const item of existing) byTimestamp.set(item.timestamp, item)
    for (const item of incoming) byTimestamp.set(item.timestamp, item)
    return [...byTimestamp.values()].sort((a, b) => Date.parse(a.timestamp) - Date.parse(b.timestamp))
  }

  function togglePause() {
    paused = !paused
    connection = paused ? 'paused' : 'connecting'
    if (!paused) connect()
  }

  function changeRefreshRate(event: Event) {
    refreshRate = normalizeRefreshRate(Number((event.target as HTMLSelectElement).value))
    localStorage.setItem('miracle.refreshRate', String(refreshRate))
    if (!paused) connect()
  }

  function changeTheme() {
    theme = theme === 'dark' ? 'light' : 'dark'
    localStorage.setItem('miracle.theme', theme)
  }

  function changeDisk(event: Event) {
    selectedDisk = (event.target as HTMLSelectElement).value
    localStorage.setItem('miracle.disk', selectedDisk)
  }

  function changeNetwork(event: Event) {
    selectedNetwork = (event.target as HTMLSelectElement).value
    localStorage.setItem('miracle.network', selectedNetwork)
  }

  function pickGpu(gpus: GpuMetrics[]): GpuMetrics | undefined {
    return gpus.find((item) => item.availability.status === 'available') ?? gpus[0]
  }

  function pickDisk(disks: DiskMetrics[], selected: string): DiskMetrics | undefined {
    if (selected !== 'all') return disks.find((item) => item.mount_point === selected) ?? disks[0]
    return disks.find((item) => item.mount_point === '/') ?? disks[0]
  }

  function pickNetwork(networks: NetworkMetrics[], selected: string, automatic = ''): NetworkMetrics | undefined {
    if (selected !== 'all') return networks.find((item) => item.name === selected) ?? networks[0]
    if (automatic) return networks.find((item) => item.name === automatic) ?? networks[0]
    return networks.find((item) => item.received_bytes_per_sec + item.transmitted_bytes_per_sec > 0) ?? networks[0]
  }

  function resolveAutoNetworkName(networks: NetworkMetrics[], current: string): string {
    if (current && networks.some((network) => network.name === current)) return current
    const ranked = [...networks].sort((a, b) => networkScore(b) - networkScore(a))
    return ranked[0]?.name ?? ''
  }

  function networkScore(network: NetworkMetrics): number {
    const rate = network.received_bytes_per_sec + network.transmitted_bytes_per_sec
    const loopbackPenalty = network.name === 'lo0' || network.ip_networks.some((address) => address.startsWith('127.')) ? -1_000_000 : 0
    const primaryBonus = /^(en|eth|wl|wlan)/.test(network.name) ? 10_000 : 0
    return rate + primaryBonus + loopbackPenalty
  }

  function displayNetworkAddress(network: NetworkMetrics | undefined): string {
    if (!network) return '--'
    const ipv4 = network.ip_networks.find((address) => /^\d+\.\d+\.\d+\.\d+/.test(address) && !address.startsWith('127.'))
    const globalIpv6 = network.ip_networks.find((address) => address.includes(':') && !address.toLowerCase().startsWith('fe80:') && address !== '::1')
    const localIpv6 = network.ip_networks.find((address) => address.includes(':') && address !== '::1')
    return stripCidr(ipv4 ?? globalIpv6 ?? localIpv6 ?? network.ip_networks[0] ?? network.mac_address)
  }

  function stripCidr(address: string): string {
    return address.split('/')[0] ?? address
  }

  function normalizeRefreshRate(value: number): number {
    return [500, 1000, 2000, 5000, 10000].includes(value) ? value : 1000
  }

  function formatBytes(value = 0): string {
    const units = ['B', 'KB', 'MB', 'GB', 'TB', 'PB']
    let size = value
    let unit = 0
    while (size >= 1024 && unit < units.length - 1) {
      size /= 1024
      unit += 1
    }
    return `${size >= 10 || unit === 0 ? size.toFixed(0) : size.toFixed(1)} ${units[unit]}`
  }

  function formatRate(value = 0): string {
    return `${formatBytes(value)}/s`
  }

  function formatPercent(value: number | undefined = undefined): string {
    if (value === undefined || Number.isNaN(value)) return '--'
    return `${value.toFixed(value >= 10 ? 0 : 1)}%`
  }

  function formatTemp(value: number | undefined = undefined): string {
    if (value === undefined) return '--'
    return `${value.toFixed(0)} C`
  }

  function formatWatts(value: number | undefined = undefined): string {
    if (value === undefined || Number.isNaN(value)) return '--'
    return `${value.toFixed(value >= 10 ? 0 : 1)} W`
  }

  function formatMinutes(value: number | undefined = undefined): string {
    if (value === undefined) return '--'
    const hours = Math.floor(value / 60)
    const minutes = value % 60
    return hours > 0 ? `${hours}h ${minutes}m` : `${minutes}m`
  }

  function titleCase(value: string): string {
    return value.replaceAll('_', ' ').replace(/\b\w/g, (letter) => letter.toUpperCase())
  }

  function percentWidth(value: number | undefined = undefined): number {
    if (value === undefined || Number.isNaN(value)) return 0
    return Math.max(0, Math.min(100, value))
  }

  function uptime(seconds = 0): string {
    const days = Math.floor(seconds / 86400)
    const hours = Math.floor((seconds % 86400) / 3600)
    const minutes = Math.floor((seconds % 3600) / 60)
    return days > 0 ? `${days}d ${hours}h` : `${hours}h ${minutes}m`
  }

  function chartMax(values: number[], floor = 100): number {
    return Math.max(floor, ...values) * 1.1
  }

  function processTitle(process: ProcessMetrics): string {
    return process.command || process.name
  }
</script>

<svelte:head>
  <title>Miracle Dashboard</title>
</svelte:head>

<main class="shell">
  <header class="topbar">
    <div class="identity">
      <div class="mark" aria-hidden="true"><Activity size={20} /></div>
      <div>
        <h1>{frame?.host.hostname ?? 'Miracle Dashboard'}</h1>
        <p>{frame ? `${frame.host.os_name} ${frame.host.os_version} / ${frame.host.arch} / up ${uptime(frame.host.uptime_seconds)}` : 'Waiting for metrics'}</p>
      </div>
    </div>

    <div class="controls">
      <span class:live={connection === 'live'} class:offline={connection === 'offline'} class="status-dot">{connection}</span>
      <select aria-label="Refresh rate" value={refreshRate} on:change={changeRefreshRate}>
        <option value={500}>0.5s</option>
        <option value={1000}>1s</option>
        <option value={2000}>2s</option>
        <option value={5000}>5s</option>
        <option value={10000}>10s</option>
      </select>
      <button aria-label={paused ? 'Resume' : 'Pause'} title={paused ? 'Resume' : 'Pause'} on:click={togglePause}>
        {#if paused}<Play size={18} />{:else}<Pause size={18} />{/if}
      </button>
      <button aria-label="Reconnect" title="Reconnect" on:click={connect}><RefreshCw size={18} /></button>
      <button aria-label="Theme" title="Theme" on:click={changeTheme}>
        {#if theme === 'dark'}<Sun size={18} />{:else}<Moon size={18} />{/if}
      </button>
    </div>
  </header>

  {#if frame}
    {#if frame.warnings.length > 0}
      <section class="warning-band">
        {frame.warnings.slice(0, 3).join(' / ')}
      </section>
    {/if}

    <section class="dashboard-grid">
      <article class="panel hero-panel cpu-panel">
        <div class="panel-head">
          <div><Gauge size={18} /><span>CPU</span></div>
          <strong>{formatPercent(frame.cpu.global_usage_percent)}</strong>
        </div>
        <Sparkline values={cpuSeries} color="#68d8bd" fill="rgba(104, 216, 189, 0.14)" label="CPU usage" />
        <div class="stats-grid">
          <span>Brand</span><strong>{frame.cpu.brand}</strong>
          <span>Cores</span><strong>{frame.cpu.physical_cores ?? '--'}P / {frame.cpu.logical_cores}T</strong>
          <span>Clock</span><strong>{frame.cpu.frequency_mhz} MHz</strong>
          <span>Load</span><strong>{frame.cpu.load_average.one.toFixed(2)}</strong>
        </div>
        <div class="core-grid">
          {#each frame.cpu.cores as core}
            <div class="core-cell" title={`${core.name} ${formatPercent(core.usage_percent)}`}>
              <span style={`height: ${Math.max(4, Math.min(100, core.usage_percent))}%`}></span>
            </div>
          {/each}
        </div>
      </article>

      <article class="panel">
        <div class="panel-head">
          <div><MemoryStick size={18} /><span>Memory</span></div>
          <strong>{formatPercent(frame.memory.usage_percent)}</strong>
        </div>
        <Sparkline values={memorySeries} color="#8fb8ff" fill="rgba(143, 184, 255, 0.13)" label="Memory usage" />
        <div class="meter"><span style={`width: ${frame.memory.usage_percent}%`}></span></div>
        <div class="stats-grid">
          <span>Used</span><strong>{formatBytes(frame.memory.used_bytes)}</strong>
          <span>Total</span><strong>{formatBytes(frame.memory.total_bytes)}</strong>
          <span>Swap</span><strong>{formatPercent(frame.memory.swap_usage_percent)}</strong>
        </div>
      </article>

      {#if frame.power}
        <article class="panel">
          <div class="panel-head">
            <div><Battery size={18} /><span>Power</span></div>
            <strong>{formatPercent(frame.power.battery_percent)}</strong>
          </div>
          <Sparkline values={batterySeries} secondaryValues={powerSeries} showSecondary color="#68d8bd" secondaryColor="#ffcc73" fill="rgba(104, 216, 189, 0.1)" label="Battery" secondaryLabel="Power draw" max={100} />
          <div class="indicator-list">
            <div class="indicator-row">
              <div><span>Battery</span><strong>{formatPercent(frame.power.battery_percent)}</strong></div>
              <div class="meter"><span style={`width: ${percentWidth(frame.power.battery_percent)}%`}></span></div>
            </div>
          </div>
          <div class="stats-grid">
            <span>Status</span><strong>{titleCase(frame.power.status)}</strong>
            <span>Power</span><strong>{formatWatts(frame.power.power_watts)}</strong>
            <span>Remaining</span><strong>{formatMinutes(frame.power.time_remaining_minutes)}</strong>
            <span>Cycle</span><strong>{frame.power.cycle_count ?? '--'}</strong>
            <span>Temp</span><strong>{formatTemp(frame.power.temperature_celsius)}</strong>
          </div>
        </article>
      {/if}

      <article class="panel">
        <div class="panel-head">
          <div><Zap size={18} /><span>GPU</span></div>
          <strong>{formatPercent(gpu?.utilization_percent)}</strong>
        </div>
        <Sparkline values={gpuSeries} color="#ffcc73" fill="rgba(255, 204, 115, 0.13)" label="GPU usage" />
        {#if gpu?.availability.status === 'available'}
          <div class="indicator-list">
            <div class="indicator-row">
              <div><span>Load</span><strong>{formatPercent(gpu.utilization_percent)}</strong></div>
              <div class="meter amber"><span style={`width: ${percentWidth(gpu.utilization_percent)}%`}></span></div>
            </div>
            <div class="indicator-row">
              <div><span>Memory</span><strong>{formatPercent(gpu.memory_usage_percent)}</strong></div>
              <div class="meter blue"><span style={`width: ${percentWidth(gpu.memory_usage_percent)}%`}></span></div>
            </div>
          </div>
          <div class="stats-grid">
            <span>Name</span><strong>{gpu.name}</strong>
            <span>Memory</span><strong>{gpu.memory_used_bytes ? `${formatBytes(gpu.memory_used_bytes)} / ${formatBytes(gpu.memory_total_bytes)}` : '--'}</strong>
            <span>Temp</span><strong>{formatTemp(gpu.temperature_celsius)}</strong>
            <span>Power</span><strong>{gpu.power_watts ? `${gpu.power_watts.toFixed(1)} W` : '--'}</strong>
          </div>
        {:else}
          <div class="empty-state">{gpu?.availability.reason ?? 'GPU unavailable'}</div>
        {/if}
      </article>

      <article class="panel">
        <div class="panel-head">
          <div><HardDrive size={18} /><span>Disk</span></div>
          <select aria-label="Disk" value={selectedDisk} on:change={changeDisk}>
            <option value="all">Primary</option>
            {#each frame.disks as item}
              <option value={item.mount_point}>{item.mount_point}</option>
            {/each}
          </select>
        </div>
        <Sparkline values={diskReadSeries} secondaryValues={diskWriteSeries} showSecondary color="#f28482" secondaryColor="#ffcc73" fill="rgba(242, 132, 130, 0.1)" label="Disk read" secondaryLabel="Disk write" max={chartMax([...diskReadSeries, ...diskWriteSeries], 1)} />
        <div class="rate-legend">
          <span><i class="red"></i>Read {formatRate(disk?.read_bytes_per_sec)}</span>
          <span><i class="amber"></i>Write {formatRate(disk?.write_bytes_per_sec)}</span>
        </div>
        <div class="meter"><span style={`width: ${disk?.usage_percent ?? 0}%`}></span></div>
        <div class="stats-grid">
          <span>Mount</span><strong>{disk?.mount_point ?? '--'}</strong>
          <span>Used</span><strong>{disk ? `${formatBytes(disk.used_bytes)} / ${formatBytes(disk.total_bytes)}` : '--'}</strong>
          <span>Read</span><strong>{formatRate(disk?.read_bytes_per_sec)}</strong>
          <span>Write</span><strong>{formatRate(disk?.write_bytes_per_sec)}</strong>
        </div>
      </article>

      <article class="panel">
        <div class="panel-head">
          <div><Network size={18} /><span>Network</span></div>
          <select aria-label="Network" value={selectedNetwork} on:change={changeNetwork}>
            <option value="all">Active</option>
            {#each frame.networks as item}
              <option value={item.name}>{item.name}</option>
            {/each}
          </select>
        </div>
        <Sparkline values={netRxSeries} secondaryValues={netTxSeries} showSecondary color="#7ddf64" secondaryColor="#8fb8ff" fill="rgba(125, 223, 100, 0.1)" label="Network receive" secondaryLabel="Network transmit" max={chartMax([...netRxSeries, ...netTxSeries], 1)} />
        <div class="rate-legend">
          <span><i class="green"></i>RX {formatRate(net?.received_bytes_per_sec)}</span>
          <span><i class="blue"></i>TX {formatRate(net?.transmitted_bytes_per_sec)}</span>
        </div>
        <div class="stats-grid">
          <span>Interface</span><strong>{net?.name ?? '--'}</strong>
          <span>RX</span><strong>{formatRate(net?.received_bytes_per_sec)}</strong>
          <span>TX</span><strong>{formatRate(net?.transmitted_bytes_per_sec)}</strong>
          <span>Address</span><strong>{displayNetworkAddress(net)}</strong>
        </div>
      </article>

      <article class="panel">
        <div class="panel-head">
          <div><Thermometer size={18} /><span>Sensors</span></div>
          <strong>{formatTemp(hottestSensor?.temperature_celsius)}</strong>
        </div>
        <div class="sensor-list">
          {#each frame.sensors.slice(0, 8) as sensor}
            <div>
              <span>{sensor.label}</span>
              <strong>{formatTemp(sensor.temperature_celsius)}</strong>
            </div>
          {:else}
            <div class="empty-state">No temperature sensors</div>
          {/each}
        </div>
      </article>
    </section>

    <section class="process-section">
      <div class="section-head">
        <h2>Top Processes</h2>
        <span>{new Date(frame.timestamp).toLocaleTimeString()}</span>
      </div>
      <div class="process-table">
        <div class="table-row table-head">
          <span>PID</span><span>Name</span><span>CPU</span><span>Memory</span><span>I/O</span>
        </div>
        {#each frame.processes as process}
          <div class="table-row" title={processTitle(process)}>
            <span>{process.pid}</span>
            <strong>{process.name}</strong>
            <span>{formatPercent(process.cpu_percent)}</span>
            <span>{formatBytes(process.memory_bytes)}</span>
            <span>{formatRate(process.read_bytes_per_sec + process.write_bytes_per_sec)}</span>
          </div>
        {/each}
      </div>
    </section>
  {:else}
    <section class="loading-panel">
      <Activity size={28} />
      <h2>Waiting for metrics</h2>
      <p>{connection}</p>
    </section>
  {/if}
</main>
