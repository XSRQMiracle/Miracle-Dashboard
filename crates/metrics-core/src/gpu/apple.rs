use std::time::Duration;

use macmon::metrics::Sampler;

use crate::{
    gpu::GpuProvider,
    model::{Availability, CapabilityStatus, GpuMetrics},
};

pub struct AppleGpuProvider {
    sampler: Result<Sampler, String>,
    latest_cpu_frequency_mhz: Option<u64>,
}

impl AppleGpuProvider {
    pub fn new() -> Self {
        Self {
            sampler: Sampler::new().map_err(|err| err.to_string()),
            latest_cpu_frequency_mhz: None,
        }
    }
}

impl GpuProvider for AppleGpuProvider {
    fn capability(&self) -> CapabilityStatus {
        let availability = match &self.sampler {
            Ok(_) => Availability::available(),
            Err(reason) => {
                Availability::unavailable(format!("macmon sampler unavailable: {reason}"))
            }
        };

        CapabilityStatus {
            key: "gpu.apple.macmon".to_string(),
            label: "Apple Silicon macmon".to_string(),
            availability,
        }
    }

    fn sample(&mut self, interval: Duration) -> Vec<GpuMetrics> {
        let Ok(sampler) = &mut self.sampler else {
            return vec![GpuMetrics::unavailable(
                "apple-macmon",
                self.capability()
                    .availability
                    .reason
                    .unwrap_or_else(|| "macmon sampler unavailable".to_string()),
            )];
        };

        let interval_ms = interval.as_millis().clamp(1, u128::from(u32::MAX)) as u32;
        match sampler.get_metrics(interval_ms) {
            Ok(metrics) => {
                self.latest_cpu_frequency_mhz =
                    average_frequency(metrics.ecpu_usage.0, metrics.pcpu_usage.0);
                let usage_percent = Some(metrics.gpu_usage.1 * 100.0);
                let frequency_mhz = Some(metrics.gpu_usage.0 as u64);
                let temperature = Some(metrics.temp.gpu_temp_avg);
                let power_watts = Some(metrics.gpu_power);

                vec![GpuMetrics {
                    id: "apple-silicon-0".to_string(),
                    name: "Apple Silicon GPU".to_string(),
                    vendor: "apple".to_string(),
                    source: "apple-macmon".to_string(),
                    availability: Availability::available(),
                    utilization_percent: usage_percent,
                    memory_total_bytes: Some(metrics.memory.ram_total),
                    memory_used_bytes: Some(metrics.memory.ram_usage),
                    memory_usage_percent: crate::gpu::percent(
                        metrics.memory.ram_usage,
                        metrics.memory.ram_total,
                    ),
                    temperature_celsius: temperature,
                    power_watts,
                    frequency_mhz,
                    memory_frequency_mhz: None,
                    driver: None,
                }]
            }
            Err(err) => vec![GpuMetrics::unavailable(
                "apple-macmon",
                format!("macmon sample failed: {err}"),
            )],
        }
    }

    fn cpu_frequency_mhz(&self) -> Option<u64> {
        self.latest_cpu_frequency_mhz
    }
}

fn average_frequency(efficiency_mhz: u32, performance_mhz: u32) -> Option<u64> {
    let values: Vec<u32> = [efficiency_mhz, performance_mhz]
        .into_iter()
        .filter(|value| *value > 0)
        .collect();
    if values.is_empty() {
        None
    } else {
        Some(
            (values.iter().map(|value| u64::from(*value)).sum::<u64>() / values.len() as u64)
                .max(1),
        )
    }
}
