use std::{process::Command, time::Duration};

use serde_json::Value;

use crate::{
    gpu::{GpuProvider, command_exists, percent},
    model::{Availability, CapabilityStatus, GpuMetrics},
};

pub struct AmdProvider {
    command: Option<&'static str>,
}

impl AmdProvider {
    pub fn new() -> Self {
        let command = if command_exists("amd-smi") {
            Some("amd-smi")
        } else if command_exists("rocm-smi") {
            Some("rocm-smi")
        } else {
            None
        };
        Self { command }
    }
}

impl GpuProvider for AmdProvider {
    fn capability(&self) -> CapabilityStatus {
        let availability = match self.command {
            Some(command) => Availability::degraded(format!(
                "{command} detected; AMD GPU metrics are parsed on a best-effort basis"
            )),
            None => Availability::unavailable("amd-smi/rocm-smi was not found in PATH"),
        };

        CapabilityStatus {
            key: "gpu.amd.smi".to_string(),
            label: "AMD SMI".to_string(),
            availability,
        }
    }

    fn sample(&mut self, _interval: Duration) -> Vec<GpuMetrics> {
        let Some(command) = self.command else {
            return vec![GpuMetrics::unavailable(
                "amd-smi",
                "amd-smi/rocm-smi was not found in PATH",
            )];
        };

        let output = match command {
            "amd-smi" => Command::new(command).args(["metric", "-j"]).output(),
            "rocm-smi" => Command::new(command)
                .args([
                    "--showuse",
                    "--showmemuse",
                    "--showtemp",
                    "--showpower",
                    "--json",
                ])
                .output(),
            _ => unreachable!(),
        };

        match output {
            Ok(output) if output.status.success() => {
                let text = String::from_utf8_lossy(&output.stdout);
                parse_amd_smi(&text, command).unwrap_or_else(|reason| {
                    vec![GpuMetrics::unavailable(
                        "amd-smi",
                        format!("Unable to parse {command} JSON: {reason}"),
                    )]
                })
            }
            Ok(output) => vec![GpuMetrics::unavailable(
                "amd-smi",
                format!(
                    "{command} failed: {}",
                    String::from_utf8_lossy(&output.stderr).trim()
                ),
            )],
            Err(err) => vec![GpuMetrics::unavailable(
                "amd-smi",
                format!("Unable to run {command}: {err}"),
            )],
        }
    }
}

pub fn parse_amd_smi(input: &str, source: &str) -> Result<Vec<GpuMetrics>, String> {
    let value: Value = serde_json::from_str(input.trim()).map_err(|err| err.to_string())?;
    let nodes: Vec<Value> = match &value {
        Value::Array(items) => items.clone(),
        Value::Object(map) => map.values().cloned().collect(),
        _ => return Err("expected object or array".to_string()),
    };

    let mut gpus = Vec::new();
    for (index, node) in nodes.iter().enumerate() {
        let utilization = find_number(node, &["usage", "GPU use (%)", "gpu_usage", "gfx_activity"])
            .map(|value| value as f32);
        let memory_used = find_number(
            node,
            &[
                "VRAM Total Used Memory (B)",
                "vram_used",
                "memory_used",
                "Used VRAM Memory",
            ],
        )
        .map(|value| value as u64);
        let memory_total = find_number(
            node,
            &["VRAM Total Memory (B)", "vram_total", "memory_total"],
        )
        .map(|value| value as u64);

        gpus.push(GpuMetrics {
            id: format!("amd-{index}"),
            name: find_string(node, &["name", "card_series", "Card Series"])
                .unwrap_or_else(|| format!("AMD GPU {index}")),
            vendor: "amd".to_string(),
            source: source.to_string(),
            availability: Availability::available(),
            utilization_percent: utilization,
            memory_total_bytes: memory_total,
            memory_used_bytes: memory_used,
            memory_usage_percent: memory_used
                .zip(memory_total)
                .and_then(|(used, total)| percent(used, total)),
            temperature_celsius: find_number(
                node,
                &["Temperature (Sensor edge) (C)", "temperature", "edge_temp"],
            )
            .map(|value| value as f32),
            power_watts: find_number(
                node,
                &[
                    "Average Graphics Package Power (W)",
                    "power",
                    "average_socket_power",
                ],
            )
            .map(|value| value as f32),
            frequency_mhz: find_number(node, &["sclk", "gfx_clock"]).map(|value| value as u64),
            memory_frequency_mhz: find_number(node, &["mclk", "mem_clock"])
                .map(|value| value as u64),
            driver: None,
        });
    }

    if gpus.is_empty() {
        Err("no GPU entries found".to_string())
    } else {
        Ok(gpus)
    }
}

fn find_number(value: &Value, keys: &[&str]) -> Option<f64> {
    match value {
        Value::Number(number) => number.as_f64(),
        Value::String(text) => text
            .split_whitespace()
            .next()
            .and_then(|part| part.trim_end_matches('%').parse::<f64>().ok()),
        Value::Array(items) => items.iter().find_map(|item| find_number(item, keys)),
        Value::Object(map) => keys
            .iter()
            .find_map(|key| map.get(*key).and_then(|value| find_number(value, keys)))
            .or_else(|| map.values().find_map(|value| find_number(value, keys))),
        Value::Bool(_) | Value::Null => None,
    }
}

fn find_string(value: &Value, keys: &[&str]) -> Option<String> {
    match value {
        Value::String(text) => Some(text.clone()),
        Value::Array(items) => items.iter().find_map(|item| find_string(item, keys)),
        Value::Object(map) => keys
            .iter()
            .find_map(|key| {
                map.get(*key)
                    .and_then(|value| value.as_str())
                    .map(str::to_string)
            })
            .or_else(|| map.values().find_map(|value| find_string(value, keys))),
        Value::Number(_) | Value::Bool(_) | Value::Null => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_basic_rocm_smi_json() {
        let metrics = parse_amd_smi(
            r#"{
              "card0": {
                "Card Series": "Radeon Test",
                "GPU use (%)": "63%",
                "Temperature (Sensor edge) (C)": "72.0",
                "Average Graphics Package Power (W)": "88.5"
              }
            }"#,
            "rocm-smi",
        )
        .unwrap();

        assert_eq!(metrics[0].name, "Radeon Test");
        assert_eq!(metrics[0].utilization_percent, Some(63.0));
        assert_eq!(metrics[0].temperature_celsius, Some(72.0));
    }
}
