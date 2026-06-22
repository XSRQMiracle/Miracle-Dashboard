use crate::model::PowerMetrics;

pub fn sample_power() -> Option<PowerMetrics> {
    #[cfg(target_os = "macos")]
    {
        return macos::sample_power();
    }

    #[cfg(target_os = "linux")]
    {
        return linux::sample_power();
    }

    #[cfg(target_os = "windows")]
    {
        return windows::sample_power();
    }

    #[allow(unreachable_code)]
    None
}

#[cfg(target_os = "macos")]
mod macos {
    use crate::model::{Availability, PowerMetrics};
    use std::process::Command;

    pub fn sample_power() -> Option<PowerMetrics> {
        let output = Command::new("ioreg")
            .args(["-rn", "AppleSmartBattery"])
            .output()
            .ok()?;
        if !output.status.success() {
            return None;
        }

        let text = String::from_utf8_lossy(&output.stdout);
        if !bool_value(&text, "BatteryInstalled").unwrap_or(false) {
            return None;
        }

        let current_capacity = number_value(&text, "CurrentCapacity")?;
        let max_capacity = number_value(&text, "MaxCapacity").unwrap_or(100);
        let battery_percent = if max_capacity > 0 {
            (current_capacity as f32 / max_capacity as f32) * 100.0
        } else {
            current_capacity as f32
        }
        .clamp(0.0, 100.0);

        let is_charging = bool_value(&text, "IsCharging").unwrap_or(false);
        let is_plugged_in = bool_value(&text, "ExternalConnected").unwrap_or(false);
        let status = if is_charging {
            "charging"
        } else if is_plugged_in {
            "plugged_in"
        } else {
            "discharging"
        }
        .to_string();

        let voltage_volts = number_value(&text, "Voltage").map(|mv| mv as f32 / 1000.0);
        let current_amps = signed_number_value(&text, "Amperage").map(|ma| ma as f32 / 1000.0);
        let power_watts = voltage_volts
            .zip(current_amps)
            .map(|(volts, amps)| (volts * amps).abs())
            .filter(|watts| *watts > 0.0);

        Some(PowerMetrics {
            availability: Availability::available(),
            source: "macos-ioreg".to_string(),
            battery_percent,
            status,
            is_charging,
            is_plugged_in,
            power_watts,
            voltage_volts,
            current_amps,
            time_remaining_minutes: if is_charging {
                number_value(&text, "AvgTimeToFull")
                    .filter(|minutes| *minutes != 65_535)
                    .and_then(|minutes| u32::try_from(minutes).ok())
            } else {
                number_value(&text, "TimeRemaining")
                    .or_else(|| number_value(&text, "AvgTimeToEmpty"))
                    .filter(|minutes| *minutes != 65_535)
                    .and_then(|minutes| u32::try_from(minutes).ok())
            },
            cycle_count: number_value(&text, "CycleCount")
                .and_then(|count| u32::try_from(count).ok()),
            temperature_celsius: number_value(&text, "Temperature")
                .map(|deci_kelvin| deci_kelvin as f32 / 10.0 - 273.15),
        })
    }

    fn number_value(text: &str, key: &str) -> Option<u64> {
        raw_value(text, key)?.parse::<u64>().ok()
    }

    fn signed_number_value(text: &str, key: &str) -> Option<i64> {
        let value = raw_value(text, key)?.parse::<i128>().ok()?;
        if value > i64::MAX as i128 {
            (value - (u64::MAX as i128 + 1)).try_into().ok()
        } else {
            value.try_into().ok()
        }
    }

    fn bool_value(text: &str, key: &str) -> Option<bool> {
        match raw_value(text, key)?.as_str() {
            "Yes" => Some(true),
            "No" => Some(false),
            _ => None,
        }
    }

    fn raw_value(text: &str, key: &str) -> Option<String> {
        let prefix = format!("\"{key}\" = ");
        text.lines()
            .find_map(|line| line.trim().strip_prefix(&prefix).map(str::trim))
            .map(|value| value.trim_matches('"').to_string())
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn parses_wrapped_signed_ioreg_numbers() {
            assert_eq!(
                signed_number_value(r#""Amperage" = 18446744073709551348"#, "Amperage"),
                Some(-268)
            );
        }

        #[test]
        fn parses_boolean_ioreg_values() {
            assert_eq!(
                bool_value(r#""BatteryInstalled" = Yes"#, "BatteryInstalled"),
                Some(true)
            );
            assert_eq!(
                bool_value(r#""IsCharging" = No"#, "IsCharging"),
                Some(false)
            );
        }
    }
}

#[cfg(target_os = "linux")]
mod linux {
    use crate::model::{Availability, PowerMetrics};
    use std::{fs, path::Path};

    pub fn sample_power() -> Option<PowerMetrics> {
        let root = Path::new("/sys/class/power_supply");
        let entries = fs::read_dir(root).ok()?;
        for entry in entries.flatten() {
            let path = entry.path();
            if read_string(&path, "type").as_deref() != Some("Battery") {
                continue;
            }
            if read_string(&path, "present").as_deref() == Some("0") {
                continue;
            }

            let capacity = read_number(&path, "capacity")? as f32;
            let status = read_string(&path, "status").unwrap_or_else(|| "unknown".to_string());
            let is_charging = status.eq_ignore_ascii_case("charging");
            let is_plugged_in = is_charging || status.eq_ignore_ascii_case("full");
            let voltage_volts = read_number(&path, "voltage_now").map(|uv| uv as f32 / 1_000_000.0);
            let current_amps = read_number(&path, "current_now").map(|ua| ua as f32 / 1_000_000.0);
            let power_watts = read_number(&path, "power_now")
                .map(|uw| uw as f32 / 1_000_000.0)
                .or_else(|| {
                    voltage_volts
                        .zip(current_amps)
                        .map(|(volts, amps)| volts * amps)
                })
                .filter(|watts| *watts > 0.0);

            return Some(PowerMetrics {
                availability: Availability::available(),
                source: "linux-sysfs".to_string(),
                battery_percent: capacity.clamp(0.0, 100.0),
                status: status.to_lowercase(),
                is_charging,
                is_plugged_in,
                power_watts,
                voltage_volts,
                current_amps,
                time_remaining_minutes: None,
                cycle_count: read_number(&path, "cycle_count")
                    .and_then(|count| u32::try_from(count).ok()),
                temperature_celsius: read_number(&path, "temp").map(|deci_c| deci_c as f32 / 10.0),
            });
        }

        None
    }

    fn read_string(path: &Path, name: &str) -> Option<String> {
        fs::read_to_string(path.join(name))
            .ok()
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty())
    }

    fn read_number(path: &Path, name: &str) -> Option<u64> {
        read_string(path, name)?.parse::<u64>().ok()
    }
}

#[cfg(target_os = "windows")]
mod windows {
    use crate::model::{Availability, PowerMetrics};
    use windows::Win32::System::Power::{
        GetSystemPowerStatus, SYSTEM_POWER_STATUS,
    };

    pub fn sample_power() -> Option<PowerMetrics> {
        unsafe {
            let mut status = SYSTEM_POWER_STATUS::default();
            if GetSystemPowerStatus(&mut status).is_err() {
                return None;
            }

            // BatteryFlag & 128 = no battery (desktop without UPS)
            if status.BatteryFlag & 128 != 0 {
                return Some(PowerMetrics {
                    availability: Availability::unavailable("no battery"),
                    source: "windows".to_string(),
                    battery_percent: 0.0,
                    status: "no_battery".to_string(),
                    is_charging: false,
                    is_plugged_in: status.ACLineStatus == 1,
                    power_watts: None,
                    voltage_volts: None,
                    current_amps: None,
                    time_remaining_minutes: None,
                    cycle_count: None,
                    temperature_celsius: None,
                });
            }

            let is_charging = status.BatteryFlag & 8 != 0;
            let is_plugged_in = status.ACLineStatus == 1;
            let battery_percent = if status.BatteryLifePercent != 255 {
                status.BatteryLifePercent as f32
            } else {
                0.0
            };
            let status_str = if is_charging {
                "charging"
            } else if is_plugged_in {
                "on_ac"
            } else {
                "on_battery"
            }.to_string();
            let time_remaining = if !is_plugged_in && status.BatteryLifeTime != 0xFFFFFFFF {
                Some(status.BatteryLifeTime / 60)
            } else {
                None
            };

            Some(PowerMetrics {
                availability: Availability::available(),
                source: "windows".to_string(),
                battery_percent,
                status: status_str,
                is_charging,
                is_plugged_in,
                power_watts: None,
                voltage_volts: None,
                current_amps: None,
                time_remaining_minutes: time_remaining,
                cycle_count: None,
                temperature_celsius: None,
            })
        }
    }
}
