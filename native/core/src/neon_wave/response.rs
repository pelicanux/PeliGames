//! Keeps quiet music visible without amplifying silence or flattening each band.
use std::time::Instant;

const QUIETEST_PEAK: f32 = 0.15;
const SILENCE: f32 = 0.002;

pub struct Response {
    peak: f32,
    last: Option<Instant>,
}

impl Default for Response {
    fn default() -> Self {
        Self {
            peak: QUIETEST_PEAK,
            last: None,
        }
    }
}

impl Response {
    pub fn update(&mut self, levels: [f32; 3], now: Instant) -> [f32; 3] {
        let clean = levels.map(|level| {
            if level.is_finite() {
                level.clamp(0., 1.)
            } else {
                0.
            }
        });
        let elapsed = self.last.map_or(0., |last| {
            now.saturating_duration_since(last).as_secs_f32().min(1.)
        });
        self.last = Some(now);
        // Follow louder passages immediately, quieter passages gradually.
        let faded = self.peak * (-elapsed / 2.5).exp();
        self.peak = clean.into_iter().fold(faded.max(QUIETEST_PEAK), f32::max);
        clean.map(|level| {
            if level <= SILENCE {
                0.
            } else {
                (level / self.peak).min(1.).powf(0.75)
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn silence_stays_silent_and_quiet_music_is_lifted() {
        let mut response = Response::default();
        let now = Instant::now();
        assert_eq!(response.update([0., 0.002, f32::NAN], now), [0.; 3]);
        let [bass, mid, _] = response.update([0.1, 0.05, 0.], now);
        assert!(bass > 0.5 && mid < bass, "{bass} {mid}");
    }

    #[test]
    fn loud_passages_set_the_scale_and_fade_gradually() {
        let mut response = Response::default();
        let start = Instant::now();
        assert_eq!(response.update([1., 0., 0.], start)[0], 1.);
        let right_after = response.update([0.2, 0., 0.], start + Duration::from_millis(50))[0];
        let mut later = 0.;
        for second in 1..=5 {
            later = response.update([0.2, 0., 0.], start + Duration::from_secs(second))[0];
        }
        assert!(right_after < 0.35 && later > 0.9, "{right_after} {later}");
    }
}
