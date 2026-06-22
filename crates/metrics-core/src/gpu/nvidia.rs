use std::time::Duration;

use nvml_wrapper::{
    Nvml,
    enum_wrappers::device::{Clock, TemperatureSensor},
};

use crate::{
    gpu::{GpuProvider, percent},
    model::{Availability, CapabilityStatus, GpuMetrics},
};

pub struct NvidiaProvider {
    nvml: Result<Nvml, String>,
}

impl NvidiaProvider {
    pub fn new() -> Self {
        let nvml = Nvml::init().map_err(|err| err.to_string());
        Self { nvml }
    }
}

impl GpuProvider for NvidiaProvider {
    fn capability(&self) -> CapabilityStatus {
        let availability = match &self.nvml {
            Ok(_) => Availability::available(),
            Err(reason) => Availability::unavailable(format!("NVML unavailable: {reason}")),
        };

        CapabilityStatus {
            key: "gpu.nvidia.nvml".to_string(),
            label: "NVIDIA NVML".to_string(),
            availability,
        }
    }

    fn sample(&mut self, _interval: Duration) -> Vec<GpuMetrics> {
        let Ok(nvml) = &self.nvml else {
            return vec![GpuMetrics::unavailable(
                "nvidia-nvml",
                self.capability()
                    .availability
                    .reason
                    .unwrap_or_else(|| "NVML unavailable".to_string()),
            )];
        };

        let count = match nvml.device_count() {
            Ok(count) => count,
            Err(err) => {
                return vec![GpuMetrics::unavailable(
                    "nvidia-nvml",
                    format!("Unable to enumerate NVIDIA GPUs: {err}"),
                )];
            }
        };

        if count == 0 {
            return vec![GpuMetrics::unavailable(
                "nvidia-nvml",
                "NVML is available but no NVIDIA GPU was found",
            )];
        }

        (0..count)
            .map(|index| {
                let Ok(device) = nvml.device_by_index(index) else {
                    return GpuMetrics::unavailable(
                        "nvidia-nvml",
                        format!("Unable to access NVIDIA GPU {index}"),
                    );
                };

                let name = device
                    .name()
                    .unwrap_or_else(|_| format!("NVIDIA GPU {index}"));
                let utilization = device.utilization_rates().ok();
                let memory = device.memory_info().ok();
                let temperature = device.temperature(TemperatureSensor::Gpu).ok();
                let power_mw = device.power_usage().ok();
                let graphics_clock = device.clock_info(Clock::Graphics).ok();
                let memory_clock = device.clock_info(Clock::Memory).ok();
                let driver = nvml.sys_driver_version().ok();

                let (memory_total_bytes, memory_used_bytes, memory_usage_percent) =
                    memory.map_or((None, None, None), |memory| {
                        (
                            Some(memory.total),
                            Some(memory.used),
                            percent(memory.used, memory.total),
                        )
                    });

                GpuMetrics {
                    id: format!("nvidia-{index}"),
                    name,
                    vendor: "nvidia".to_string(),
                    source: "nvidia-nvml".to_string(),
                    availability: Availability::available(),
                    utilization_percent: utilization.map(|rates| rates.gpu as f32),
                    memory_total_bytes,
                    memory_used_bytes,
                    memory_usage_percent,
                    temperature_celsius: temperature.map(|temp| temp as f32),
                    power_watts: power_mw.map(|mw| mw as f32 / 1000.0),
                    frequency_mhz: graphics_clock.map(u64::from),
                    memory_frequency_mhz: memory_clock.map(u64::from),
                    driver,
                }
            })
            .collect()
    }
}
