use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AvailabilityStatus {
    Available,
    Unavailable,
    Degraded,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Availability {
    pub status: AvailabilityStatus,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

impl Availability {
    pub fn available() -> Self {
        Self {
            status: AvailabilityStatus::Available,
            reason: None,
        }
    }

    pub fn degraded(reason: impl Into<String>) -> Self {
        Self {
            status: AvailabilityStatus::Degraded,
            reason: Some(reason.into()),
        }
    }

    pub fn unavailable(reason: impl Into<String>) -> Self {
        Self {
            status: AvailabilityStatus::Unavailable,
            reason: Some(reason.into()),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MetricsFrame {
    pub timestamp: DateTime<Utc>,
    pub sample_interval_ms: u64,
    pub host: HostInfo,
    pub cpu: CpuMetrics,
    pub memory: MemoryMetrics,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub power: Option<PowerMetrics>,
    pub gpus: Vec<GpuMetrics>,
    pub disks: Vec<DiskMetrics>,
    pub networks: Vec<NetworkMetrics>,
    pub sensors: Vec<SensorMetrics>,
    pub processes: Vec<ProcessMetrics>,
    pub warnings: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HostInfo {
    pub hostname: String,
    pub os_name: String,
    pub os_version: String,
    pub kernel_version: String,
    pub arch: String,
    pub uptime_seconds: u64,
    pub boot_time_seconds: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CpuMetrics {
    pub availability: Availability,
    pub brand: String,
    pub vendor_id: String,
    pub physical_cores: Option<usize>,
    pub logical_cores: usize,
    pub global_usage_percent: f32,
    pub frequency_mhz: u64,
    pub load_average: LoadAverage,
    pub cores: Vec<CpuCoreMetrics>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CpuCoreMetrics {
    pub id: usize,
    pub name: String,
    pub usage_percent: f32,
    pub frequency_mhz: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LoadAverage {
    pub one: f64,
    pub five: f64,
    pub fifteen: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MemoryMetrics {
    pub availability: Availability,
    pub total_bytes: u64,
    pub used_bytes: u64,
    pub available_bytes: u64,
    pub usage_percent: f32,
    pub swap_total_bytes: u64,
    pub swap_used_bytes: u64,
    pub swap_usage_percent: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PowerMetrics {
    pub availability: Availability,
    pub source: String,
    pub battery_percent: f32,
    pub status: String,
    pub is_charging: bool,
    pub is_plugged_in: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub power_watts: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub voltage_volts: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub current_amps: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub time_remaining_minutes: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cycle_count: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub temperature_celsius: Option<f32>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GpuMetrics {
    pub id: String,
    pub name: String,
    pub vendor: String,
    pub source: String,
    pub availability: Availability,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub utilization_percent: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub memory_total_bytes: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub memory_used_bytes: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub memory_usage_percent: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub temperature_celsius: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub power_watts: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub frequency_mhz: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub memory_frequency_mhz: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub driver: Option<String>,
}

impl GpuMetrics {
    pub fn unavailable(source: impl Into<String>, reason: impl Into<String>) -> Self {
        let source = source.into();
        Self {
            id: format!("{source}-unavailable"),
            name: "GPU".to_string(),
            vendor: "unknown".to_string(),
            source,
            availability: Availability::unavailable(reason),
            utilization_percent: None,
            memory_total_bytes: None,
            memory_used_bytes: None,
            memory_usage_percent: None,
            temperature_celsius: None,
            power_watts: None,
            frequency_mhz: None,
            memory_frequency_mhz: None,
            driver: None,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DiskMetrics {
    pub name: String,
    pub mount_point: String,
    pub file_system: String,
    pub kind: String,
    pub availability: Availability,
    pub total_bytes: u64,
    pub available_bytes: u64,
    pub used_bytes: u64,
    pub usage_percent: f32,
    pub read_bytes_per_sec: f64,
    pub write_bytes_per_sec: f64,
    pub total_read_bytes: u64,
    pub total_write_bytes: u64,
    pub removable: bool,
    pub read_only: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NetworkMetrics {
    pub name: String,
    pub mac_address: String,
    pub ip_networks: Vec<String>,
    pub availability: Availability,
    pub received_bytes_per_sec: f64,
    pub transmitted_bytes_per_sec: f64,
    pub packets_received_per_sec: f64,
    pub packets_transmitted_per_sec: f64,
    pub total_received_bytes: u64,
    pub total_transmitted_bytes: u64,
    pub total_packets_received: u64,
    pub total_packets_transmitted: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SensorMetrics {
    pub label: String,
    pub availability: Availability,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub temperature_celsius: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_celsius: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub critical_celsius: Option<f32>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ProcessMetrics {
    pub pid: u32,
    pub name: String,
    pub command: String,
    pub status: String,
    pub cpu_percent: f32,
    pub memory_bytes: u64,
    pub virtual_memory_bytes: u64,
    pub read_bytes_per_sec: f64,
    pub write_bytes_per_sec: f64,
    pub run_time_seconds: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CapabilityStatus {
    pub key: String,
    pub label: String,
    pub availability: Availability,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Capabilities {
    pub host: HostInfo,
    pub collectors: Vec<CapabilityStatus>,
}
