//! Keyboard steering is evaluated on the input thread. Never scale the
//! controller, group by physical key, or delay unrelated actions on that key.
use crate::config::Steering;
use alloc::{collections::BTreeMap, string::String, vec::Vec};

pub fn driving(state: &str, minigame: bool) -> bool {
    !minigame && matches!(state, "car" | "motorbike" | "bicycle")
}

// The default steering groups drive several aliases for the same axis.
// Directional actions are positive even on the left. A zero axis with
// both keys held is an explicit neutral, not a release to ease out.
fn side(name: &str, value: f32) -> Option<i8> {
    match name {
        "VEH_MOVE_LR" | "VEH_CAR_TURN_LR" | "MOVE_LR" | "VEH_BOAT_TURN_LR" => {
            Some(if value < 0.0 { -1 } else if value > 0.0 { 1 } else { 0 })
        }
        "VEH_MOVE_LEFT_ONLY" | "VEH_CAR_TURN_LEFT_ONLY" | "MOVE_LEFT_ONLY" => Some(-1),
        "VEH_MOVE_RIGHT_ONLY" | "VEH_CAR_TURN_RIGHT_ONLY" | "MOVE_RIGHT_ONLY" => Some(1),
        _ => None,
    }
}

#[derive(Default)]
pub struct Driver {
    direction: i8,
    start: u64,
    last: u64,
    // Last held output, before release attenuation. Reuse its capacity.
    tail: Vec<(usize, f32)>,
}

impl Driver {
    pub fn reset(&mut self) {
        self.direction = 0;
        self.tail.clear();
    }

    pub fn apply(
        &mut self,
        cfg: &Steering,
        driving: bool,
        focused: bool,
        now: u64,
        names: &BTreeMap<usize, String>,
        values: &mut BTreeMap<usize, f32>,
    ) {
        if !driving || !cfg.enabled {
            self.reset();
            return;
        }
        let classify = |id: &usize, v: f32| side(names.get(id)?.as_str(), v);
        let mut dir = None;
        for (id, &v) in values.iter() {
            if let Some(sign) = classify(id, v) {
                dir = Some(if dir.is_some_and(|d| d != sign) { 0 } else { sign });
            }
        }
        if !focused || dir == Some(0) {
            self.reset();
            values.retain(|id, v| classify(id, *v).is_none());
            return;
        }
        if let Some(sign) = dir {
            if sign != self.direction {
                self.start = now;
            }
            self.direction = sign;
            self.last = now;
            self.tail.clear();
            let gain = cfg.strength(now.saturating_sub(self.start));
            for (id, v) in values.iter_mut() {
                if classify(id, *v).is_some() {
                    *v = v.clamp(-1.0, 1.0) * gain;
                    self.tail.push((*id, *v));
                }
            }
        } else {
            // A fresh tap starts small even during the return to center.
            self.direction = 0;
            let elapsed = now.saturating_sub(self.last);
            if elapsed >= cfg.return_ms as u64 {
                self.tail.clear();
                return;
            }
            let gain = 1.0 - elapsed as f32 / cfg.return_ms as f32;
            for &(id, v) in &self.tail {
                values.insert(id, v * gain);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{Config, What};

    #[test]
    fn response_is_time_based_and_respects_limits() {
        let c = Steering::default();
        for (ms, pct) in [(0, 10.0), (50, 18.45), (175, 46.0), (350, 100.0), (800, 100.0)] {
            assert!((c.strength(ms) * 100.0 - pct).abs() < 0.02);
        }
        let (config, errors) = Config::parse("[options]\nsteering_initial = 20\nsteering_max = 70\nsteering_curve = linear\nsteering_rise_ms = 200\nsteering_return_ms = 0\n");
        assert!(errors.is_empty());
        assert!((config.steering.strength(100) - 0.45).abs() < 0.001);
        assert_eq!(config.steering.strength(200), 0.7);
        let (_, warnings) = Config::parse("[options]\nsteering_initial=0\nsteering_max=101\nsteering_rise_ms=0\nsteering_return_ms=501\nsteering_curve=unknown\n");
        assert_eq!(warnings.len(), 5);
    }

    #[test]
    fn resolved_rebound_steering_taps_holds_reversals_and_release() {
        let text = include_str!("../../../config/truekeys.ini")
            .replace("A = @STEER_LEFT", "J = @STEER_LEFT")
            .replace("D = @STEER_RIGHT", "K = @STEER_RIGHT");
        let (mut cfg, notes) = Config::parse(&text);
        assert!(notes.is_empty());
        let names: BTreeMap<usize, String> = BTreeMap::from([
            (1, "VEH_MOVE_LR".into()),
            (2, "VEH_CAR_TURN_LEFT_ONLY".into()),
            (3, "VEH_CAR_TURN_RIGHT_ONLY".into()),
            (4, "VEH_CAR_TURN_LR".into()),
        ]);
        cfg.resolve(|name| names.iter().find_map(|(&id, n)| (name == n).then_some(id)));
        let mut driver = Driver::default();
        let chain = cfg.chain("car", false);
        let mut step = |time, keys: &[u8]| {
            let mut values = BTreeMap::from([(999, 1.0)]);
            for &key in keys {
                for target in cfg.lookup(&chain, key as u16).unwrap() {
                    if let What::Action(_, Some(id), v) = target.what {
                        *values.entry(id).or_insert(0.0) += v;
                    }
                }
            }
            driver.apply(&cfg.steering, true, true, time, &names, &mut values);
            assert_eq!(values.remove(&999), Some(1.0));
            values
        };
        let tap = step(0, b"J");
        assert!((tap[&1] + 0.1).abs() < 0.001);
        assert_eq!(tap[&1], -tap[&2]);
        assert_eq!(tap[&1], tap[&4]);
        assert!(step(50, b"J")[&1].abs() < 0.2);
        assert_eq!(step(350, b"J")[&1], -1.0);
        assert_eq!(step(400, b"")[&1], -0.5);
        let right = step(415, b"K");
        assert!((right[&1] - 0.1).abs() < 0.001);
        assert!(!right.contains_key(&2));
        assert_eq!(step(800, b"K")[&3], 1.0);
        assert_eq!(step(810, b"J"), tap);
        assert!(step(815, b"JK").is_empty());
        assert!(step(840, b"").is_empty());
        assert_eq!(step(850, b"J"), tap);
        assert!(step(950, b"").is_empty());
    }

    #[test]
    fn context_loss_and_instant_mode_never_leave_a_turn() {
        for state in ["foot","menu","passenger","boat","heli","plane","vehicle"] {
            assert!(!driving(state, false));
        }
        for state in ["car","motorbike","bicycle"] {
            assert!(driving(state, false));
            assert!(!driving(state, true));
        }
        let mut driver = Driver::default();
        let mut cfg = Steering::default();
        let names = BTreeMap::from([(1, "VEH_MOVE_LR".into()), (2, "VEH_ACCELERATE".into())]);
        let raw = BTreeMap::from([(1, -1.0), (2, 1.0)]);
        let mut values = raw.clone();
        driver.apply(&cfg, true, true, 0, &names, &mut values);
        assert_eq!(values[&2], 1.0);
        driver.apply(&cfg, true, false, 1, &names, &mut values);
        assert!(!values.contains_key(&1));
        driver.apply(&cfg, true, true, 2, &names, &mut values);
        assert!(!values.contains_key(&1));
        cfg.enabled = false;
        values = raw.clone();
        driver.apply(&cfg, true, true, 3, &names, &mut values);
        assert_eq!(values, raw);
        cfg.enabled = true;
        cfg.return_ms = 0;
        driver.apply(&cfg, true, true, 4, &names, &mut values);
        values.clear();
        driver.apply(&cfg, true, true, 5, &names, &mut values);
        assert!(values.is_empty());
    }
}
