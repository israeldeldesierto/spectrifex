//! The playback speeds there are.

/// Every speed, from slowest to fastest.
pub const SPEEDS: [f64; 8] = [0.25, 0.5, 0.75, 1.0, 1.25, 1.5, 1.75, 2.0];

/// One of [`SPEEDS`], by its place in the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Speed(usize);

impl Speed {
    /// 1.0x.
    pub const NORMAL: Self = Self(3);

    /// Every speed, in the order of the list.
    pub fn all() -> impl Iterator<Item = Self> {
        (0..SPEEDS.len()).map(Self)
    }

    /// How many seconds of the file go by in one second.
    pub fn value(self) -> f64 {
        // Every `Speed` is made inside the list.
        SPEEDS.get(self.0).copied().unwrap_or(1.0)
    }

    /// The next faster one; the fastest stays.
    pub fn next(self) -> Self {
        Self((self.0 + 1).min(SPEEDS.len() - 1))
    }

    /// The one a press of the speed button goes to: the next, and after the
    /// fastest the slowest.
    pub fn cycled(self) -> Self {
        Self((self.0 + 1) % SPEEDS.len())
    }

    /// The factors for a filter that only goes from a half to double in one
    /// step: their product is the speed.
    pub fn tempo_stages(self) -> Vec<f64> {
        let value = self.value();
        if (0.5..=2.0).contains(&value) {
            return vec![value];
        }
        vec![value.sqrt(); 2]
    }

    /// The next slower one; the slowest stays.
    pub fn prev(self) -> Self {
        Self(self.0.saturating_sub(1))
    }

    /// "1.0x", with a second decimal only when it is needed: "1.25x".
    pub fn label(self) -> String {
        let value = self.value();
        let decimals = 2 - usize::from((value * 10.0).fract() == 0.0);
        format!("{value:.decimals$}x")
    }
}

impl Default for Speed {
    fn default() -> Self {
        Self::NORMAL
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_normal_speed_is_one() {
        assert_eq!(Speed::default().value(), 1.0);
    }

    #[test]
    fn the_speeds_stop_at_both_ends() {
        let slowest = Speed::all().next().unwrap();
        let fastest = Speed::all().last().unwrap();
        assert_eq!(slowest.prev(), slowest);
        assert_eq!(fastest.next(), fastest);
        assert_eq!((slowest.value(), fastest.value()), (0.25, 2.0));
        assert_eq!(Speed::NORMAL.next().value(), 1.25);
        assert_eq!(Speed::NORMAL.prev().value(), 0.75);
    }

    #[test]
    fn every_stage_of_the_filter_is_within_its_range_and_they_make_the_speed() {
        for speed in Speed::all() {
            let stages = speed.tempo_stages();
            assert!(stages.iter().all(|s| (0.5..=2.0).contains(s)), "{stages:?}");
            let product: f64 = stages.iter().product();
            assert!((product - speed.value()).abs() < 1e-9, "{stages:?}");
        }
    }

    #[test]
    fn the_button_goes_round_the_list() {
        let fastest = Speed::all().last().unwrap();
        assert_eq!(fastest.cycled().value(), 0.25);
        assert_eq!(Speed::NORMAL.cycled().value(), 1.25);
    }

    #[test]
    fn the_labels_show_the_decimals_they_need() {
        let labels: Vec<String> = Speed::all().map(Speed::label).collect();
        assert_eq!(
            labels,
            [
                "0.25x", "0.5x", "0.75x", "1.0x", "1.25x", "1.5x", "1.75x", "2.0x"
            ]
        );
    }
}
