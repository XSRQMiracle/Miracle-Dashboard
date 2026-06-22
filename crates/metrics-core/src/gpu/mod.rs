use std::{env, path::PathBuf, time::Duration};

use crate::model::{Availability, CapabilityStatus, GpuMetrics};

#[cfg(target_os = "linux")]
mod amd;
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
mod apple;
#[cfg(target_os = "linux")]
mod intel;
#[cfg(any(target_os = "linux", target_os = "windows"))]
mod nvidia;

pub trait GpuProvider {
    fn capability(&self) -> CapabilityStatus;
    fn sample(&mut self, interval: Duration) -> Vec<GpuMetrics>;

    fn cpu_frequency_mhz(&self) -> Option<u64> {
        None
    }
}

pub fn create_gpu_providers() -> Vec<Box<dyn GpuProvider>> {
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    { return macos_providers(); }

    #[cfg(target_os = "linux")]
    { return linux_providers(); }

    #[cfg(target_os = "windows")]
    { return windows_providers(); }

    #[allow(unreachable_code)]
    Vec::new()
}

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
fn macos_providers() -> Vec<Box<dyn GpuProvider>> {
    vec![Box::new(apple::AppleGpuProvider::new())]
}

#[cfg(target_os = "linux")]
fn linux_providers() -> Vec<Box<dyn GpuProvider>> {
    vec![
        Box::new(nvidia::NvidiaProvider::new()),
        Box::new(intel::IntelGpuTopProvider::new()),
        Box::new(amd::AmdProvider::new()),
    ]
}

#[cfg(target_os = "windows")]
fn windows_providers() -> Vec<Box<dyn GpuProvider>> {
    vec![Box::new(nvidia::NvidiaProvider::new())]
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
    let paths = match env::var_os("PATH") {
        Some(p) => env::split_paths(&p).collect::<Vec<PathBuf>>(),
        None => return false,
    };

    #[cfg(target_os = "windows")]
    let extensions: Vec<String> = env::var("PATHEXT")
        .unwrap_or_else(|_| ".EXE;.CMD;.BAT;.COM".to_string())
        .split(';')
        .map(|s| s.to_string())
        .collect();

    paths.into_iter().any(|dir| {
        let full_path = dir.join(command);
        #[cfg(not(target_os = "windows"))]
        {
            full_path.is_file()
        }
        #[cfg(target_os = "windows")]
        {
            extensions.iter().any(|ext| {
                let path_with_ext = full_path.with_extension(ext.trim_start_matches('.'));
                path_with_ext.is_file()
            }) || full_path.is_file()
        }
    })
}

pub fn percent(used: u64, total: u64) -> Option<f32> {
    if total == 0 {
        None
    } else {
        Some((used as f32 / total as f32) * 100.0)
    }
}
