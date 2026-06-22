export type AvailabilityStatus = 'available' | 'unavailable' | 'degraded'

export interface Availability {
  status: AvailabilityStatus
  reason?: string
}

export interface MetricsFrame {
  timestamp: string
  sample_interval_ms: number
  host: HostInfo
  cpu: CpuMetrics
  memory: MemoryMetrics
  power?: PowerMetrics | null
  gpus: GpuMetrics[]
  disks: DiskMetrics[]
  networks: NetworkMetrics[]
  sensors: SensorMetrics[]
  processes: ProcessMetrics[]
  warnings: string[]
}

export interface HostInfo {
  hostname: string
  os_name: string
  os_version: string
  kernel_version: string
  arch: string
  uptime_seconds: number
  boot_time_seconds: number
}

export interface CpuMetrics {
  availability: Availability
  brand: string
  vendor_id: string
  physical_cores?: number
  logical_cores: number
  global_usage_percent: number
  frequency_mhz: number
  load_average: { one: number; five: number; fifteen: number }
  cores: CpuCoreMetrics[]
}

export interface CpuCoreMetrics {
  id: number
  name: string
  usage_percent: number
  frequency_mhz: number
}

export interface MemoryMetrics {
  availability: Availability
  total_bytes: number
  used_bytes: number
  available_bytes: number
  usage_percent: number
  swap_total_bytes: number
  swap_used_bytes: number
  swap_usage_percent: number
}

export interface PowerMetrics {
  availability: Availability
  source: string
  battery_percent: number
  status: string
  is_charging: boolean
  is_plugged_in: boolean
  power_watts?: number
  voltage_volts?: number
  current_amps?: number
  time_remaining_minutes?: number
  cycle_count?: number
  temperature_celsius?: number
}

export interface GpuMetrics {
  id: string
  name: string
  vendor: string
  source: string
  availability: Availability
  utilization_percent?: number
  memory_total_bytes?: number
  memory_used_bytes?: number
  memory_usage_percent?: number
  temperature_celsius?: number
  power_watts?: number
  frequency_mhz?: number
  memory_frequency_mhz?: number
  driver?: string
}

export interface DiskMetrics {
  name: string
  mount_point: string
  file_system: string
  kind: string
  availability: Availability
  total_bytes: number
  available_bytes: number
  used_bytes: number
  usage_percent: number
  read_bytes_per_sec: number
  write_bytes_per_sec: number
  total_read_bytes: number
  total_write_bytes: number
  removable: boolean
  read_only: boolean
}

export interface NetworkMetrics {
  name: string
  mac_address: string
  ip_networks: string[]
  availability: Availability
  received_bytes_per_sec: number
  transmitted_bytes_per_sec: number
  packets_received_per_sec: number
  packets_transmitted_per_sec: number
  total_received_bytes: number
  total_transmitted_bytes: number
  total_packets_received: number
  total_packets_transmitted: number
}

export interface SensorMetrics {
  label: string
  availability: Availability
  temperature_celsius?: number
  max_celsius?: number
  critical_celsius?: number
}

export interface ProcessMetrics {
  pid: number
  name: string
  command: string
  status: string
  cpu_percent: number
  memory_bytes: number
  virtual_memory_bytes: number
  read_bytes_per_sec: number
  write_bytes_per_sec: number
  run_time_seconds: number
}
