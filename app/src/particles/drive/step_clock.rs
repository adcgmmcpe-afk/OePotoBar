//! Groups short frames into simulation steps, so drawing faster never simulates more.

/// Shortest simulated step. Particles still draw in every frame, from their latest step.
const LEAST_STEP: f32 = 1.0 / 120.0;

/// Frame time that no simulation step has covered yet.
#[derive(Default)]
pub(super) struct StepClock(f32);

impl StepClock {
    /// Adds one frame and returns the seconds to simulate now, or zero while a step fills up.
    pub(super) fn advance(&mut self, dt: f32) -> f32 {
        if !dt.is_finite() || dt <= 0.0 {
            return 0.0;
        }
        self.0 += dt;
        // Frames paced at the step itself must not alternate between none and two.
        if self.0 < LEAST_STEP * 0.95 {
            return 0.0;
        }
        std::mem::take(&mut self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fast_frames_share_steps_and_slow_frames_keep_their_own() {
        let mut clock = StepClock::default();
        for dt in [1.0 / 120.0, 1.0 / 60.0, 0.25] {
            assert_eq!(clock.advance(dt), dt);
        }
        assert_eq!(clock.advance(0.0), 0.0);
        assert_eq!(clock.advance(f32::NAN), 0.0);
        let (mut steps, mut simulated) = (0, 0.0);
        for _ in 0..360 {
            let step = clock.advance(1.0 / 360.0);
            steps += usize::from(step > 0.0);
            simulated += step;
        }
        assert_eq!(steps, 120);
        assert!((simulated - 1.0).abs() < 1e-3, "{simulated}");
    }
}
