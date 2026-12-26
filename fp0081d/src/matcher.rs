//! Decides whether two pictures show the same finger.

use std::fmt;

use crate::error::Result;
use crate::image::Image;
use crate::opencv::RawPoints;

/// A finger is accepted from this score on. Tuned together with the matcher settings in
/// `cpp/matcher.cpp`; see section 7 of `docs/01-analysis.md` for how little data it is based on.
pub const THRESHOLD: u32 = 25;
/// How many comparisons must reach `THRESHOLD` before a touch is accepted: one new picture against
/// two enrolled ones, or two new pictures. A single lucky comparison is not enough.
pub const NEEDED_HITS: u32 = 2;

/// What the matcher needs to know about one picture.
pub struct Features(RawPoints);

// The points describe a real finger, so they must not reach a log either.
impl fmt::Debug for Features {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Features(hidden)")
    }
}

impl Features {
    pub fn of(image: &Image) -> Result<Self> {
        RawPoints::find(&image.clean()).map(Features)
    }

    /// How many points agree between this touch and one enrolled picture.
    pub fn score(&self, enrolled: &Features) -> Result<u32> {
        self.0.score(&enrolled.0)
    }

    /// The best score against all enrolled pictures of one finger. 0 if there are none.
    pub fn best_score<'a>(&self, enrolled: impl IntoIterator<Item = &'a Features>) -> Result<u32> {
        let mut best = 0;
        for picture in enrolled {
            best = best.max(self.score(picture)?);
        }
        Ok(best)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::image::{HEIGHT, WIDTH};
    use crate::synthetic::picture;

    fn features(seed: u32, shift: (f64, f64), turn: f64) -> Features {
        Features::of(&picture(seed, shift, turn)).unwrap()
    }

    /// The expected numbers were calculated by `tools/matcher0081.py` from the same made-up
    /// pictures. If a new OpenCV version changes them, `THRESHOLD` must be checked again.
    ///
    /// The turned pictures (0.1 is about 6 degrees, 0.3 about 17) score low because these soft
    /// blobs are not like real ridges. Real captures keep matching up to 20 degrees; see section 7
    /// of `docs/01-analysis.md`.
    #[test]
    fn scores_are_the_same_as_in_python() {
        let enrolled = features(1, (0.0, 0.0), 0.0);
        for (shift, turn, python) in [
            ((0.0, 0.0), 0.0, 71),
            ((9.0, -6.0), 0.0, 46),
            ((4.0, 5.0), 0.0, 60),
            ((4.0, 5.0), 0.1, 18),
            ((4.0, 5.0), 0.3, 8),
        ] {
            let score = features(1, shift, turn).score(&enrolled).unwrap();
            assert_eq!(score, python, "shift {shift:?} turn {turn}");
        }
    }

    #[test]
    fn different_fingers_are_rejected() {
        let enrolled = features(1, (0.0, 0.0), 0.0);
        for seed in 2..12 {
            let score = features(seed, (0.0, 0.0), 0.0).score(&enrolled).unwrap();
            assert!(score < THRESHOLD, "seed {seed}: {score}");
        }
    }

    #[test]
    fn a_blank_picture_never_matches() {
        let blank = Features::of(&Image::new(vec![90; WIDTH * HEIGHT]).unwrap()).unwrap();
        assert_eq!(blank.score(&blank).unwrap(), 0);
        assert_eq!(blank.score(&features(1, (0.0, 0.0), 0.0)).unwrap(), 0);
    }

    #[test]
    fn best_score_uses_the_best_picture() {
        let touch = features(1, (3.0, 2.0), 0.0);
        let enrolled = [features(2, (0.0, 0.0), 0.0), features(1, (0.0, 0.0), 0.0)];
        assert!(touch.best_score(&enrolled).unwrap() >= THRESHOLD);
        assert_eq!(touch.best_score(&enrolled[..0]).unwrap(), 0);
    }

    #[test]
    fn printing_features_shows_nothing() {
        assert_eq!(
            format!("{:?}", features(1, (0.0, 0.0), 0.0)),
            "Features(hidden)"
        );
    }
}
