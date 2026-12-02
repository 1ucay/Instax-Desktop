//! AirPlay Desktop 0.3.37 linear compositor fade, including reversals.
use std::time::{Duration, Instant};
pub(crate) const FADE_IN: Duration = Duration::from_millis(300);
pub(crate) const FADE_OUT: Duration = Duration::from_millis(300);
pub(crate) const COMPOSITOR_TAIL: Duration = Duration::from_millis(34);
#[derive(Clone, Copy)]
pub(crate) struct Fade {
    pub from: f32,
    pub to: f32,
    pub started: Instant,
    pub duration: Duration,
}
impl Fade {
    pub fn new(from: f32, to: f32, started: Instant) -> Self {
        // Reverse from the currently displayed opacity without flashing.
        let full = if to > from { FADE_IN } else { FADE_OUT };
        let distance = (to - from).abs().clamp(0., 1.);
        let duration = if distance >= 1. {
            full
        } else {
            full.mul_f64(distance as f64).max(Duration::from_millis(1))
        };
        Self {
            from,
            to,
            started,
            duration,
        }
    }
    pub fn sample(self, now: Instant) -> (f32, bool) {
        let elapsed = now.saturating_duration_since(self.started);
        if elapsed >= self.duration {
            return (self.to, true);
        }
        let t = (elapsed.as_secs_f32() / self.duration.as_secs_f32()).clamp(0., 1.);
        (self.from + (self.to - self.from) * t, false)
    }
}
pub(crate) const ANIMATION_FRAME: Duration = Duration::from_millis(16);

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn full_fade() {
        let now = Instant::now();
        let f = Fade::new(0., 1., now);
        assert_eq!(f.sample(now), (0., false));
        assert!((f.sample(now + FADE_IN / 2).0 - 0.5).abs() < 0.001);
        assert_eq!(f.sample(now + FADE_IN), (1., true));
    }
    #[test]
    fn reverse_without_jump() {
        let now = Instant::now();
        let f = Fade::new(1., 0., now);
        let at = now + FADE_OUT / 2;
        let opacity = f.sample(at).0;
        let r = Fade::new(opacity, 1., at);
        assert_eq!(r.sample(at).0, opacity);
        assert_eq!(r.duration, FADE_IN / 2);
        assert_eq!(r.sample(at + r.duration), (1., true));
    }
}
