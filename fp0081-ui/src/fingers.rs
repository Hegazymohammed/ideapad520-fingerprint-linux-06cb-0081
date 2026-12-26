//! The ten fingers: fprintd's names, words that are easy to understand, and where they are drawn.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hand {
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Finger {
    /// The name that fprintd uses.
    pub id: &'static str,
    pub hand: Hand,
    /// 1 is the thumb, 5 the smallest finger.
    pub number: u8,
}

const fn finger(id: &'static str, hand: Hand, number: u8) -> Finger {
    Finger { id, hand, number }
}

pub const FINGERS: [Finger; 10] = [
    finger("left-little-finger", Hand::Left, 5),
    finger("left-ring-finger", Hand::Left, 4),
    finger("left-middle-finger", Hand::Left, 3),
    finger("left-index-finger", Hand::Left, 2),
    finger("left-thumb", Hand::Left, 1),
    finger("right-thumb", Hand::Right, 1),
    finger("right-index-finger", Hand::Right, 2),
    finger("right-middle-finger", Hand::Right, 3),
    finger("right-ring-finger", Hand::Right, 4),
    finger("right-little-finger", Hand::Right, 5),
];

impl Finger {
    pub fn by_id(id: &str) -> Option<Finger> {
        FINGERS.into_iter().find(|f| f.id == id)
    }

    /// For example "Right hand, pointing finger".
    pub fn label(&self) -> String {
        let hand = match self.hand {
            Hand::Left => "Left hand",
            Hand::Right => "Right hand",
        };
        let finger = match self.number {
            1 => "thumb",
            2 => "pointing finger",
            3 => "longest finger",
            4 => "ring finger",
            _ => "smallest finger",
        };
        format!("{hand}, {finger}")
    }

    /// Where the finger is drawn on a right hand seen from above: x, y, width, height.
    /// A left hand is the mirror image. The thumb is also turned, see `hands.rs`.
    pub fn place(&self) -> (f64, f64, f64, f64) {
        match self.number {
            1 => (52.0, 88.0, 28.0, 78.0),
            2 => (54.0, 15.0, 27.0, 95.0),
            3 => (85.0, 0.0, 27.0, 110.0),
            4 => (116.0, 12.0, 27.0, 98.0),
            _ => (147.0, 43.0, 27.0, 67.0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_finger_is_there_once() {
        for (n, f) in FINGERS.iter().enumerate() {
            assert_eq!(Finger::by_id(f.id), Some(*f));
            assert!(FINGERS[n + 1..].iter().all(|g| g.label() != f.label()));
            assert!(f.id.starts_with(if f.hand == Hand::Left {
                "left"
            } else {
                "right"
            }));
        }
        assert_eq!(Finger::by_id("any"), None);
    }

    #[test]
    fn labels_match_the_names() {
        let label = |id| Finger::by_id(id).unwrap().label();
        assert_eq!(label("right-index-finger"), "Right hand, pointing finger");
        assert_eq!(label("left-little-finger"), "Left hand, smallest finger");
    }
}
