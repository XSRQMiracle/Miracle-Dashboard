use std::{process::Command, time::Duration};

use serde_json::Value;

use crate::{
    gpu::{GpuProvider, command_exists},
    model::{Availability, CapabilityStatus, GpuMetrics},
};

pub struct IntelGpuTopProvider {
    available: bool,
}

impl IntelGpuTopProvider {
    pub fn new() -> Self {
        Self {
            available: command_exists("intel_gpu_top"),
        }
    }
}

impl GpuProvider for IntelGpuTopProvider {
    fn capability(&self) -> CapabilityStatus {
        let availability = if self.available {
            Availability::degraded("intel_gpu_top detected; runtime access can require privileges")
        } else {
            Availability::unavailable("intel_gpu_top was not found in PATH")
        };

        CapabilityStatus {
            key: "gpu.intel.intel_gpu_top".to_string(),
            label: "Intel intel_gpu_top".to_string(),
            availability,
        }
    }

    fn sample(&mut self, _interval: Duration) -> Vec<GpuMetrics> {
        if !self.available {
            return vec![GpuMetrics::unavailable(
                "intel-gpu-top",
                "intel_gpu_top was not found in PATH",
            )];
        }

        let output = Command::new("intel_gpu_top")
            .args(["-J", "-s", "100", "-o", "-", "-n", "1"])
            .output();

        match output {
            Ok(output) if output.status.success() => {
                let text = String::from_utf8_lossy(&output.stdout);
                parse_intel_gpu_top(&text).unwrap_or_else(|reason| {
                    vec![GpuMetrics::unavailable(
                        "intel-gpu-top",
                        format!("Unable to parse intel_gpu_top JSON: {reason}"),
                    )]
                })
            }
            Ok(output) => vec![GpuMetrics::unavailable(
                "intel-gpu-top",
                format!(
                    "intel_gpu_top failed: {}",
                    String::from_utf8_lossy(&output.stderr).trim()
                ),
            )],
            Err(err) => vec![GpuMetrics::unavailable(
                "intel-gpu-top",
                format!("Unable to run intel_gpu_top: {err}"),
            )],
        }
    }
}

pub fn parse_intel_gpu_top(input: &str) -> Result<Vec<GpuMetrics>, String> {
    let value: Value = serde_json::from_str(input.trim()).map_err(|err| err.to_string())?;
    let engines = value
        .get("engines")
        .and_then(Value::as_object)
        .ok_or_else(|| "missing engines object".to_string())?;

    let mut busy = Vec::new();
    for engine in engines.values() {
        if let Some(value) = engine.get("busy").and_then(Value::as_f64) {
            busy.push(value as f32);
        } else if let Some(value) = engine.get("busy%").and_then(Value::as_f64) {
            busy.push(value as f32);
        }
    }

    let utilization = if busy.is_empty() {
        None
    } else {
        Some(busy.into_iter().fold(0.0_f32, f32::max))
    };

    Ok(vec![GpuMetrics {
        id: "intel-0".to_string(),
        name: value
            .get("device")
            .and_then(Value::as_str)
            .unwrap_or("Intel GPU")
            .to_string(),
        vendor: "intel".to_string(),
        source: "intel-gpu-top".to_string(),
        availability: Availability::available(),
        utilization_percent: utilization,
        memory_total_bytes: None,
        memory_used_bytes: None,
        memory_usage_percent: None,
        temperature_celsius: None,
        power_watts: value
            .get("power")
            .and_then(|power| power.get("GPU"))
            .and_then(Value::as_f64)
            .map(|watts| watts as f32),
        frequency_mhz: value
            .get("frequency")
            .and_then(|freq| freq.get("requested"))
            .and_then(Value::as_u64),
        memory_frequency_mhz: None,
        driver: None,
    }])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_engine_busy_from_intel_gpu_top_json() {
        let metrics = parse_intel_gpu_top(
            r#"{
                "device": "Intel Xe",
                "engines": { "Render/3D/0": { "busy": 42.5 }, "Blitter/0": { "busy": 7.0 } },
                "power": { "GPU": 3.25 },
                "frequency": { "requested": 950 }
            }"#,
        )
        .unwrap();

        assert_eq!(metrics[0].name, "Intel Xe");
        assert_eq!(metrics[0].utilization_percent, Some(42.5));
        assert_eq!(metrics[0].power_watts, Some(3.25));
    }
}
