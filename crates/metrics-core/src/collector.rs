use std::time::Duration;

use chrono::Utc;
use sysinfo::{Components, Disks, Networks, ProcessesToUpdate, System};

use crate::{
    gpu::{GpuProvider, create_gpu_providers, gpu_capabilities},
    model::{
        Availability, Capabilities, CapabilityStatus, CpuCoreMetrics, CpuMetrics, DiskMetrics,
        HostInfo, LoadAverage, MemoryMetrics, MetricsFrame, NetworkMetrics, ProcessMetrics,
        SensorMetrics,
    },
    power::sample_power,
};

pub struct MetricsCollector {
    system: System,
    disks: Disks,
    networks: Networks,
    components: Components,
    gpu_providers: Vec<Box<dyn GpuProvider>>,
    process_limit: usize,
}

impl MetricsCollector {
    pub fn new(process_limit: usize) -> Self {
        let mut system = System::new_all();
        system.refresh_all();
        let mut disks = Disks::new_with_refreshed_list();
        disks.refresh(true);
        let mut networks = Networks::new_with_refreshed_list();
        networks.refresh(true);
        let mut components = Components::new_with_refreshed_list();
        components.refresh(true);

        Self {
            system,
            disks,
            networks,
            components,
            gpu_providers: create_gpu_providers(),
            process_limit,
        }
    }

    pub fn sample(&mut self, sample_interval: Duration) -> MetricsFrame {
        self.system.refresh_cpu_all();
        self.system.refresh_memory();
        self.system.refresh_processes(ProcessesToUpdate::All, true);
        self.disks.refresh(true);
        self.networks.refresh(true);
        self.components.refresh(true);

        let host = self.host_info();
        let mut warnings = Vec::new();
        let mut gpus = Vec::new();
        for provider in &mut self.gpu_providers {
            gpus.extend(provider.sample(sample_interval));
        }

        if gpus.is_empty() {
            gpus.push(crate::model::GpuMetrics::unavailable(
                "gpu",
                "No GPU provider is compiled for this platform",
            ));
        }

        for gpu in &gpus {
            if gpu.availability.status != crate::model::AvailabilityStatus::Available
                && let Some(reason) = &gpu.availability.reason
            {
                warnings.push(format!("{}: {reason}", gpu.source));
            }
        }

        MetricsFrame {
            timestamp: Utc::now(),
            sample_interval_ms: sample_interval.as_millis() as u64,
            host,
            cpu: self.cpu_metrics(self.cpu_frequency_override()),
            memory: self.memory_metrics(),
            power: sample_power(),
            gpus,
            disks: self.disk_metrics(sample_interval),
            networks: self.network_metrics(sample_interval),
            sensors: self.sensor_metrics(),
            processes: self.process_metrics(sample_interval),
            warnings,
        }
    }

    pub fn capabilities(&self) -> Capabilities {
        let mut collectors = vec![
            CapabilityStatus {
                key: "cpu".to_string(),
                label: "CPU".to_string(),
                availability: Availability::available(),
            },
            CapabilityStatus {
                key: "memory".to_string(),
                label: "Memory".to_string(),
                availability: Availability::available(),
            },
            CapabilityStatus {
                key: "disk".to_string(),
                label: "Disk capacity and I/O".to_string(),
                availability: Availability::available(),
            },
            CapabilityStatus {
                key: "network".to_string(),
                label: "Network throughput".to_string(),
                availability: Availability::available(),
            },
            CapabilityStatus {
                key: "power".to_string(),
                label: "Battery power".to_string(),
                availability: sample_power()
                    .map(|power| power.availability)
                    .unwrap_or_else(|| Availability::unavailable("No battery detected")),
            },
            CapabilityStatus {
                key: "sensors".to_string(),
                label: "Temperature sensors".to_string(),
                availability: if self.components.is_empty() {
                    Availability::unavailable("No temperature sensors exposed by the OS")
                } else {
                    Availability::available()
                },
            },
        ];
        collectors.extend(gpu_capabilities(&self.gpu_providers));

        Capabilities {
            host: self.host_info(),
            collectors,
        }
    }

    fn host_info(&self) -> HostInfo {
        HostInfo {
            hostname: System::host_name().unwrap_or_else(|| "unknown".to_string()),
            os_name: System::name().unwrap_or_else(|| "unknown".to_string()),
            os_version: System::os_version().unwrap_or_else(|| "unknown".to_string()),
            kernel_version: System::kernel_version().unwrap_or_else(|| "unknown".to_string()),
            arch: std::env::consts::ARCH.to_string(),
            uptime_seconds: System::uptime(),
            boot_time_seconds: System::boot_time(),
        }
    }

    fn cpu_frequency_override(&self) -> Option<u64> {
        self.gpu_providers
            .iter()
            .find_map(|provider| provider.cpu_frequency_mhz())
    }

    fn cpu_metrics(&self, frequency_override_mhz: Option<u64>) -> CpuMetrics {
        let cpus = self.system.cpus();
        let first_cpu = cpus.first();
        let load = System::load_average();
        CpuMetrics {
            availability: if cpus.is_empty() {
                Availability::unavailable("No CPU information exposed by the OS")
            } else {
                Availability::available()
            },
            brand: first_cpu
                .map(|cpu| cpu.brand().to_string())
                .unwrap_or_else(|| "unknown".to_string()),
            vendor_id: first_cpu
                .map(|cpu| cpu.vendor_id().to_string())
                .unwrap_or_else(|| "unknown".to_string()),
            physical_cores: System::physical_core_count(),
            logical_cores: cpus.len(),
            global_usage_percent: self.system.global_cpu_usage(),
            frequency_mhz: frequency_override_mhz
                .unwrap_or_else(|| first_cpu.map_or(0, |cpu| cpu.frequency())),
            load_average: LoadAverage {
                one: load.one,
                five: load.five,
                fifteen: load.fifteen,
            },
            cores: cpus
                .iter()
                .enumerate()
                .map(|(id, cpu)| CpuCoreMetrics {
                    id,
                    name: cpu.name().to_string(),
                    usage_percent: cpu.cpu_usage(),
                    frequency_mhz: cpu.frequency(),
                })
                .collect(),
        }
    }

    fn memory_metrics(&self) -> MemoryMetrics {
        let total = self.system.total_memory();
        let used = self.system.used_memory();
        let available = self.system.available_memory();
        let swap_total = self.system.total_swap();
        let swap_used = self.system.used_swap();

        MemoryMetrics {
            availability: if total == 0 {
                Availability::unavailable("No memory information exposed by the OS")
            } else {
                Availability::available()
            },
            total_bytes: total,
            used_bytes: used,
            available_bytes: available,
            usage_percent: ratio_percent(used, total),
            swap_total_bytes: swap_total,
            swap_used_bytes: swap_used,
            swap_usage_percent: ratio_percent(swap_used, swap_total),
        }
    }

    fn disk_metrics(&self, interval: Duration) -> Vec<DiskMetrics> {
        let elapsed = interval.as_secs_f64().max(0.001);
        self.disks
            .iter()
            .map(|disk| {
                let total = disk.total_space();
                let available = disk.available_space();
                let used = total.saturating_sub(available);
                let usage = disk.usage();
                DiskMetrics {
                    name: disk.name().to_string_lossy().to_string(),
                    mount_point: disk.mount_point().to_string_lossy().to_string(),
                    file_system: disk.file_system().to_string_lossy().to_string(),
                    kind: format!("{:?}", disk.kind()).to_lowercase(),
                    availability: Availability::available(),
                    total_bytes: total,
                    available_bytes: available,
                    used_bytes: used,
                    usage_percent: ratio_percent(used, total),
                    read_bytes_per_sec: usage.read_bytes as f64 / elapsed,
                    write_bytes_per_sec: usage.written_bytes as f64 / elapsed,
                    total_read_bytes: usage.total_read_bytes,
                    total_write_bytes: usage.total_written_bytes,
                    removable: disk.is_removable(),
                    read_only: disk.is_read_only(),
                }
            })
            .collect()
    }

    fn network_metrics(&self, interval: Duration) -> Vec<NetworkMetrics> {
        let elapsed = interval.as_secs_f64().max(0.001);
        self.networks
            .iter()
            .map(|(name, data)| NetworkMetrics {
                name: name.to_string(),
                mac_address: data.mac_address().to_string(),
                ip_networks: data.ip_networks().iter().map(ToString::to_string).collect(),
                availability: Availability::available(),
                received_bytes_per_sec: data.received() as f64 / elapsed,
                transmitted_bytes_per_sec: data.transmitted() as f64 / elapsed,
                packets_received_per_sec: data.packets_received() as f64 / elapsed,
                packets_transmitted_per_sec: data.packets_transmitted() as f64 / elapsed,
                total_received_bytes: data.total_received(),
                total_transmitted_bytes: data.total_transmitted(),
                total_packets_received: data.total_packets_received(),
                total_packets_transmitted: data.total_packets_transmitted(),
            })
            .collect()
    }

    fn sensor_metrics(&self) -> Vec<SensorMetrics> {
        self.components
            .iter()
            .map(|component| SensorMetrics {
                label: component.label().to_string(),
                availability: if component.temperature().is_some() {
                    Availability::available()
                } else {
                    Availability::unavailable("Sensor does not expose a temperature value")
                },
                temperature_celsius: component.temperature(),
                max_celsius: component.max(),
                critical_celsius: component.critical(),
            })
            .collect()
    }

    fn process_metrics(&self, interval: Duration) -> Vec<ProcessMetrics> {
        let elapsed = interval.as_secs_f64().max(0.001);
        let mut processes: Vec<ProcessMetrics> = self
            .system
            .processes()
            .iter()
            .map(|(pid, process)| {
                let disk = process.disk_usage();
                ProcessMetrics {
                    pid: pid.to_string().parse::<u32>().unwrap_or_default(),
                    name: process.name().to_string_lossy().to_string(),
                    command: process
                        .cmd()
                        .iter()
                        .map(|part| part.to_string_lossy())
                        .collect::<Vec<_>>()
                        .join(" "),
                    status: format!("{:?}", process.status()).to_lowercase(),
                    cpu_percent: process.cpu_usage(),
                    memory_bytes: process.memory(),
                    virtual_memory_bytes: process.virtual_memory(),
                    read_bytes_per_sec: disk.read_bytes as f64 / elapsed,
                    write_bytes_per_sec: disk.written_bytes as f64 / elapsed,
                    run_time_seconds: process.run_time(),
                }
            })
            .collect();

        processes.sort_by(|a, b| {
            b.cpu_percent
                .partial_cmp(&a.cpu_percent)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| b.memory_bytes.cmp(&a.memory_bytes))
        });
        processes.truncate(self.process_limit);
        processes
    }
}

fn ratio_percent(used: u64, total: u64) -> f32 {
    if total == 0 {
        0.0
    } else {
        (used as f32 / total as f32) * 100.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ratio_percent_handles_zero_total() {
        assert_eq!(ratio_percent(10, 0), 0.0);
        assert_eq!(ratio_percent(25, 100), 25.0);
    }
}
