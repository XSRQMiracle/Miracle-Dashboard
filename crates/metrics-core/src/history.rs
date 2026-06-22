use std::{collections::VecDeque, time::Duration};

use chrono::{DateTime, Utc};

use crate::model::MetricsFrame;

#[derive(Debug)]
pub struct HistoryBuffer {
    retention: Duration,
    frames: VecDeque<MetricsFrame>,
}

impl HistoryBuffer {
    pub fn new(retention: Duration) -> Self {
        Self {
            retention,
            frames: VecDeque::new(),
        }
    }

    pub fn push(&mut self, frame: MetricsFrame) {
        let cutoff = frame.timestamp
            - chrono::Duration::from_std(self.retention)
                .unwrap_or_else(|_| chrono::Duration::zero());
        self.frames.push_back(frame);
        while self
            .frames
            .front()
            .is_some_and(|existing| existing.timestamp < cutoff)
        {
            self.frames.pop_front();
        }
    }

    pub fn latest(&self) -> Option<MetricsFrame> {
        self.frames.back().cloned()
    }

    pub fn frames_since(&self, since: DateTime<Utc>) -> Vec<MetricsFrame> {
        self.frames
            .iter()
            .filter(|frame| frame.timestamp >= since)
            .cloned()
            .collect()
    }

    pub fn all(&self) -> Vec<MetricsFrame> {
        self.frames.iter().cloned().collect()
    }

    pub fn len(&self) -> usize {
        self.frames.len()
    }

    pub fn is_empty(&self) -> bool {
        self.frames.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use chrono::{Duration as ChronoDuration, Utc};

    use super::*;
    use crate::model::{
        Availability, CpuMetrics, HostInfo, LoadAverage, MemoryMetrics, MetricsFrame,
    };

    fn frame(offset_seconds: i64) -> MetricsFrame {
        MetricsFrame {
            timestamp: Utc::now() + ChronoDuration::seconds(offset_seconds),
            sample_interval_ms: 1000,
            host: HostInfo {
                hostname: "test".to_string(),
                os_name: "test".to_string(),
                os_version: "test".to_string(),
                kernel_version: "test".to_string(),
                arch: "test".to_string(),
                uptime_seconds: 1,
                boot_time_seconds: 1,
            },
            cpu: CpuMetrics {
                availability: Availability::available(),
                brand: "test".to_string(),
                vendor_id: "test".to_string(),
                physical_cores: Some(1),
                logical_cores: 1,
                global_usage_percent: 0.0,
                frequency_mhz: 0,
                load_average: LoadAverage {
                    one: 0.0,
                    five: 0.0,
                    fifteen: 0.0,
                },
                cores: vec![],
            },
            memory: MemoryMetrics {
                availability: Availability::available(),
                total_bytes: 1,
                used_bytes: 0,
                available_bytes: 1,
                usage_percent: 0.0,
                swap_total_bytes: 0,
                swap_used_bytes: 0,
                swap_usage_percent: 0.0,
            },
            power: None,
            gpus: vec![],
            disks: vec![],
            networks: vec![],
            sensors: vec![],
            processes: vec![],
            warnings: vec![],
        }
    }

    #[test]
    fn trims_frames_older_than_retention() {
        let mut history = HistoryBuffer::new(Duration::from_secs(2));
        history.push(frame(-3));
        history.push(frame(-1));
        history.push(frame(0));

        assert_eq!(history.len(), 2);
    }
}
