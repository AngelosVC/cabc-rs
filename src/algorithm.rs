use anyhow::{Result, ensure};
use serde::Deserialize;

#[derive(Deserialize, Debug, Clone)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub backend: String,
    pub device: String,
    pub interval_ms: u64,
    pub min_factor: f64,
    pub threshold: f64,
    pub delta_luma: f64,
    pub fade_ms: u64,
    pub steps: u32,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            backend: "auto".into(),
            device: "auto".into(),
            interval_ms: 2000,
            min_factor: 0.35,
            threshold: 0.03,
            delta_luma: 12.,
            fade_ms: 1000,
            steps: 4,
        }
    }
}

impl Config {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            (1000..=60000).contains(&self.interval_ms),
            "interval_ms: 1000..60000"
        );
        ensure!(
            self.min_factor > 0. && self.min_factor <= 1.,
            "min_factor: (0,1]"
        );
        ensure!((0.0..=1.).contains(&self.threshold), "threshold: 0..1");
        ensure!(
            (0.0..255.).contains(&self.delta_luma),
            "delta_luma: [0,255)"
        );
        ensure!(
            (1..=32).contains(&self.steps) && self.fade_ms <= self.interval_ms,
            "steps: 1..32, fade_ms <= interval_ms"
        );
        Ok(())
    }
}

// Keep the last observed/written value separate from the user's white level.
// Re-anchoring on our own dimmed value would progressively darken the panel.
#[derive(Default)]
pub struct Controller {
    anchor: u32,
    reference: f64,
    expected: Option<u32>,
}

impl Controller {
    // High-resolution backlight drivers may quantize a write by a few raw
    // units. Keep exact comparisons on low-resolution devices.
    pub fn matches(a: u32, b: u32, max: u32) -> bool {
        a == b || (a != 0 && b != 0 && a.abs_diff(b) <= max / 10000)
    }
    pub fn restore(saved: &str, actual: u32, max: u32) -> Self {
        let Some((anchor, last)) = saved.trim().split_once(' ') else {
            return Self::default();
        };
        let Ok(anchor) = anchor.parse::<u32>() else {
            return Self::default();
        };
        if !last
            .parse::<u32>()
            .is_ok_and(|last| Self::matches(last, actual, max))
            || actual == 0
            || (actual > anchor && !Self::matches(actual, anchor, max))
            || anchor > max
        {
            return Self::default();
        }
        Self {
            anchor,
            expected: Some(actual),
            reference: -1.,
        }
    }

    pub fn snapshot(&self) -> Option<String> {
        Some(format!("{} {}\n", self.anchor, self.expected?))
    }

    pub fn target(&mut self, cfg: &Config, actual: u32, max: u32, luma: f64) -> Option<u32> {
        if !self
            .expected
            .is_some_and(|value| Self::matches(value, actual, max))
        {
            self.anchor = actual;
            self.reference = luma;
            self.expected = Some(actual);
            return None;
        }
        if self.reference < 0. {
            self.reference = luma;
            return None;
        }
        if self.anchor == 0 || (luma - self.reference).abs() <= cfg.delta_luma {
            return None;
        }
        let factor = cfg.min_factor + (1. - cfg.min_factor) * luma / 255.;
        let goal = ((self.anchor as f64 * factor).round() as u32).clamp(1, max);
        (actual.abs_diff(goal) >= ((cfg.threshold * max as f64).floor() as u32).max(1))
            .then_some(goal)
    }

    pub fn fade(
        &mut self,
        cfg: &Config,
        from: u32,
        goal: u32,
        luma: f64,
        mut set_if_unchanged: impl FnMut(u32, u32) -> Result<bool>,
    ) -> Result<()> {
        let mut expected = from;
        for i in 1..=cfg.steps {
            let next = (from as f64 + (goal as f64 - from as f64) * i as f64 / cfg.steps as f64)
                .round() as u32;
            if next == expected {
                continue;
            }
            if !set_if_unchanged(expected, next)? {
                self.expected = None;
                return Ok(());
            }
            expected = next;
            self.expected = Some(next);
        }
        self.reference = luma;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn high_resolution_rounding_does_not_dim_repeatedly() {
        let cfg = Config::default();
        let mut s = Controller::restore("96000 33600", 33599, 96000);
        assert_eq!(s.target(&cfg, 33599, 96000, 0.), None);
        for _ in 0..10 {
            assert_eq!(s.target(&cfg, 33599, 96000, 255.), Some(96000));
            s.fade(&cfg, 33599, 96000, 255., |_, _| Ok(true)).unwrap();
            assert_eq!(s.target(&cfg, 95999, 96000, 0.), Some(33600));
            s.fade(&cfg, 95999, 33600, 0., |_, _| Ok(true)).unwrap();
        }
        assert_eq!(s.target(&cfg, 34000, 96000, 0.), None);
        assert_eq!(s.snapshot().unwrap(), "34000 34000\n");
    }
    #[test]
    fn restart_preserves_manual_level_only_if_unchanged() {
        let cfg = Config::default();
        let mut s = Controller::restore("800 280", 280, 1000);
        assert_eq!(s.target(&cfg, 280, 1000, 0.), None);
        assert_eq!(s.target(&cfg, 280, 1000, 255.), Some(800));
        let mut s = Controller::restore("800 280", 400, 1000);
        assert_eq!(s.target(&cfg, 400, 1000, 0.), None);
        assert_eq!(s.snapshot().as_deref(), Some("400 400\n"));
        assert_eq!(s.target(&cfg, 400, 1000, 255.), None);
    }
    #[test]
    fn manual_wins_even_one_step() {
        let c = Config::default();
        let mut s = Controller::default();
        assert_eq!(s.target(&c, 800, 1000, 255.), None);
        assert_eq!(s.target(&c, 800, 1000, 0.), Some(280));
        s.fade(&c, 800, 280, 0., |_, _| Ok(true)).unwrap();
        assert_eq!(s.target(&c, 280, 1000, 255.), Some(800));
        assert_eq!(s.target(&c, 281, 1000, 255.), None);
        assert_eq!(s.target(&c, 281, 1000, 0.), Some(98));
    }
    #[test]
    fn abort_mid_fade_and_adopt() {
        let c = Config::default();
        let mut s = Controller::default();
        s.target(&c, 800, 1000, 255.);
        let mut writes = vec![];
        s.fade(&c, 800, 280, 0., |prev, next| {
            if prev != 800 {
                return Ok(false);
            }
            writes.push(next);
            Ok(true)
        })
        .unwrap();
        assert_eq!(writes, [670]);
        assert_eq!(s.target(&c, 500, 1000, 0.), None);
        assert_eq!(s.target(&c, 500, 1000, 255.), None);
        assert_eq!(s.target(&c, 500, 1000, 128.), Some(338));
    }
    #[test]
    fn gates_and_limits() {
        let c = Config::default();
        let mut s = Controller::default();
        s.target(&c, 100, 1000, 255.);
        assert_eq!(s.target(&c, 100, 1000, 243.), None);
        assert_eq!(s.target(&c, 100, 1000, 230.), None);
        assert_eq!(s.target(&c, 100, 1000, 0.), Some(35));
        assert_eq!(s.target(&c, 0, 1000, 255.), None);
        assert_eq!(s.target(&c, 0, 1000, 0.), None);
    }
    #[test]
    fn config_validation() {
        assert!(toml::from_str::<Config>("typo=2").is_err());
        for v in ["steps=0", "threshold=nan", "min_factor=-1", "interval_ms=1"] {
            assert!(toml::from_str::<Config>(v).unwrap().validate().is_err());
        }
    }
}
