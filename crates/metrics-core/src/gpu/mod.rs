use std::{env, path::PathBuf, time::Duration};

use crate::model::{Availability, CapabilityStatus, GpuMetrics};

#[cfg(target_os = "linux")]
mod amd;
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
mod apple;
#[cfg(target_os = "linux")]
mod intel;
#[cfg(target_os = "linux")]
mod nvidia;

pub trait GpuProvider {
    fn capability(&self) -> CapabilityStatus;
    fn sample(&mut self, interval: Duration) -> Vec<GpuMetrics>;

    fn cpu_frequency_mhz(&self) -> Option<u64> {
        None
    }
}

pub fn create_gpu_providers() -> Vec<Box<dyn GpuProvider>> {
    let mut providers: Vec<Box<dyn GpuProvider>> = Vec::new();

    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    {
        providers.push(Box::new(apple::AppleGpuProvider::new()));
    }

    #[cfg(target_os = "linux")]
    {
        providers.push(Box::new(nvidia::NvidiaProvider::new()));
        providers.push(Box::new(intel::IntelGpuTopProvider::new()));
        providers.push(Box::new(amd::AmdProvider::new()));
    }

    providers
}

pub fn gpu_capabilities(providers: &[Box<dyn GpuProvider>]) -> Vec<CapabilityStatus> {
    if providers.is_empty() {
        vec![CapabilityStatus {
            key: "gpu".to_string(),
            label: "GPU".to_string(),
            availability: Availability::unavailable(
                "No GPU provider is compiled for this platform",
            ),
        }]
    } else {
        providers
            .iter()
            .map(|provider| provider.capability())
            .collect()
    }
}

pub fn command_exists(command: &str) -> bool {
    env::var_os("PATH")
        .into_iter()
        .flat_map(|paths| env::split_paths(&paths).collect::<Vec<PathBuf>>())
        .any(|path| path.join(command).is_file())
}

pub fn percent(used: u64, total: u64) -> Option<f32> {
    if total == 0 {
        None
    } else {
        Some((used as f32 / total as f32) * 100.0)
    }
}

#[cfg(not(any(target_os = "linux", all(target_os = "macos", target_arch = "aarch64"))))]
pub fn platform_gpu_unavailable() -> Vec<GpuMetrics> {
    vec![GpuMetrics::unavailable(
        "platform",
        "No GPU provider is compiled for this platform",
    )]
}
