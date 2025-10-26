use arb99_common::BotMode;
use std::collections::VecDeque;
use std::time::{Duration, Instant};

const DEGRADE_WINDOW_SECS: u64 = 180;
const RECOVERY_WINDOW_SECS: u64 = 120;
const MAX_SAMPLES: usize = 1000;

pub struct SloMonitor {
    mode: BotMode,

    send_to_ack_samples: VecDeque<(Instant, f64)>,
    compare_age_diff_samples: VecDeque<(Instant, f64)>,
    quote_to_submit_samples: VecDeque<(Instant, f64)>,

    uncomparable_count: usize,
    total_comparisons: usize,

    last_mode_change: Instant,
}

impl SloMonitor {
    pub fn new() -> Self {
        Self {
            mode: BotMode::Monitoring,
            send_to_ack_samples: VecDeque::with_capacity(MAX_SAMPLES),
            compare_age_diff_samples: VecDeque::with_capacity(MAX_SAMPLES),
            quote_to_submit_samples: VecDeque::with_capacity(MAX_SAMPLES),
            uncomparable_count: 0,
            total_comparisons: 0,
            last_mode_change: Instant::now(),
        }
    }

    pub fn record_send_to_ack(&mut self, latency_ms: f64) {
        Self::add_sample_to(&mut self.send_to_ack_samples, latency_ms);
    }

    pub fn record_compare_age_diff(&mut self, age_diff_ms: f64) {
        Self::add_sample_to(&mut self.compare_age_diff_samples, age_diff_ms);
    }

    pub fn record_quote_to_submit(&mut self, latency_ms: f64) {
        Self::add_sample_to(&mut self.quote_to_submit_samples, latency_ms);
    }

    pub fn record_comparison(&mut self, is_uncomparable: bool) {
        self.total_comparisons += 1;
        if is_uncomparable {
            self.uncomparable_count += 1;
        }
    }

    pub fn check_and_update_mode(&mut self) -> Option<BotMode> {
        let now = Instant::now();
        let time_since_change = now.duration_since(self.last_mode_change);

        self.cleanup_old_samples(now);

        match self.mode {
            BotMode::Active | BotMode::Canary => {
                if time_since_change < Duration::from_secs(DEGRADE_WINDOW_SECS) {
                    return None;
                }

                if self.should_degrade() {
                    self.mode = BotMode::Monitoring;
                    self.last_mode_change = now;
                    return Some(BotMode::Monitoring);
                }
            }
            BotMode::Monitoring => {
                if time_since_change < Duration::from_secs(RECOVERY_WINDOW_SECS) {
                    return None;
                }

                if self.should_recover() {
                    self.mode = BotMode::Active;
                    self.last_mode_change = now;
                    return Some(BotMode::Active);
                }
            }
        }

        None
    }

    pub fn current_mode(&self) -> BotMode {
        self.mode
    }

    pub fn set_mode(&mut self, mode: BotMode) {
        self.mode = mode;
        self.last_mode_change = Instant::now();
    }

    fn should_degrade(&self) -> bool {
        let p99_send_to_ack = self.calculate_p99(&self.send_to_ack_samples);
        let p99_compare_age_diff = self.calculate_p99(&self.compare_age_diff_samples);
        let p99_quote_to_submit = self.calculate_p99(&self.quote_to_submit_samples);

        let uncomparable_rate = if self.total_comparisons > 0 {
            self.uncomparable_count as f64 / self.total_comparisons as f64
        } else {
            0.0
        };

        (p99_send_to_ack > 250.0)
            || (p99_compare_age_diff > 250.0)
            || (p99_quote_to_submit > 250.0)
            || (uncomparable_rate > 0.25)
    }

    fn should_recover(&self) -> bool {
        let p99_send_to_ack = self.calculate_p99(&self.send_to_ack_samples);
        let p99_compare_age_diff = self.calculate_p99(&self.compare_age_diff_samples);
        let p99_quote_to_submit = self.calculate_p99(&self.quote_to_submit_samples);

        let uncomparable_rate = if self.total_comparisons > 0 {
            self.uncomparable_count as f64 / self.total_comparisons as f64
        } else {
            0.0
        };

        (p99_send_to_ack <= 250.0)
            && (p99_compare_age_diff <= 250.0)
            && (p99_quote_to_submit <= 250.0)
            && (uncomparable_rate <= 0.20)
    }

    fn add_sample_to(samples: &mut VecDeque<(Instant, f64)>, value: f64) {
        samples.push_back((Instant::now(), value));
        if samples.len() > MAX_SAMPLES {
            samples.pop_front();
        }
    }

    fn cleanup_old_samples(&mut self, now: Instant) {
        let cutoff = now - Duration::from_secs(DEGRADE_WINDOW_SECS);

        while let Some((ts, _)) = self.send_to_ack_samples.front() {
            if *ts < cutoff {
                self.send_to_ack_samples.pop_front();
            } else {
                break;
            }
        }

        while let Some((ts, _)) = self.compare_age_diff_samples.front() {
            if *ts < cutoff {
                self.compare_age_diff_samples.pop_front();
            } else {
                break;
            }
        }

        while let Some((ts, _)) = self.quote_to_submit_samples.front() {
            if *ts < cutoff {
                self.quote_to_submit_samples.pop_front();
            } else {
                break;
            }
        }
    }

    fn calculate_p99(&self, samples: &VecDeque<(Instant, f64)>) -> f64 {
        if samples.is_empty() {
            return 0.0;
        }

        let mut values: Vec<f64> = samples.iter().map(|(_, v)| *v).collect();
        values.sort_by(|a, b| a.partial_cmp(b).unwrap());

        let index = ((values.len() as f64 * 0.99) as usize).min(values.len() - 1);
        values[index]
    }
}

impl Default for SloMonitor {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_slo_monitor_creation() {
        let monitor = SloMonitor::new();
        assert_eq!(monitor.current_mode(), BotMode::Monitoring);
    }

    #[test]
    fn test_record_samples() {
        let mut monitor = SloMonitor::new();
        monitor.record_send_to_ack(100.0);
        monitor.record_compare_age_diff(50.0);
        monitor.record_quote_to_submit(150.0);

        assert_eq!(monitor.send_to_ack_samples.len(), 1);
        assert_eq!(monitor.compare_age_diff_samples.len(), 1);
        assert_eq!(monitor.quote_to_submit_samples.len(), 1);
    }

    #[test]
    fn test_uncomparable_rate() {
        let mut monitor = SloMonitor::new();
        monitor.record_comparison(false);
        monitor.record_comparison(false);
        monitor.record_comparison(true);
        monitor.record_comparison(false);

        assert_eq!(monitor.total_comparisons, 4);
        assert_eq!(monitor.uncomparable_count, 1);
    }

    #[test]
    fn test_p99_calculation() {
        let mut monitor = SloMonitor::new();

        for i in 1..=100 {
            monitor.record_send_to_ack(i as f64);
        }

        let p99 = monitor.calculate_p99(&monitor.send_to_ack_samples);
        assert!(p99 >= 99.0 && p99 <= 100.0);
    }

    #[test]
    fn test_mode_change_cooldown() {
        let mut monitor = SloMonitor::new();
        monitor.set_mode(BotMode::Active);

        for _ in 0..100 {
            monitor.record_send_to_ack(300.0);
        }

        let mode_change = monitor.check_and_update_mode();
        assert!(mode_change.is_none());
    }
}
