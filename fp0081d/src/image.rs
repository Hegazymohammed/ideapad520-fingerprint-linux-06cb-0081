//! The fingerprint picture, and cleaning it up for the matcher.
//!
//! `Image::clean` does the same calculation as `tools/enhance0081.py`, with the settings that
//! `tools/matcher0081.py` uses. The limit for accepting a finger was tuned on those pictures, so
//! the result must stay the same.

use std::fmt;

use crate::error::{Error, Result};

pub const WIDTH: usize = 112;
pub const HEIGHT: usize = 112;
/// Size of the cleaned picture: twice as wide and twice as high.
pub const CLEAN_WIDTH: usize = WIDTH * 2;
pub const CLEAN_HEIGHT: usize = HEIGHT * 2;

/// The local average looks this many pixels in each direction.
const RADIUS: usize = 10;
/// Contrast beyond this many standard deviations is cut off.
const LIMIT: f64 = 2.5;
/// Pictures with less contrast than this are blank (no finger).
const MIN_CONTRAST: f64 = 20.0;

/// One 112x112 picture, one byte per pixel, row by row.
pub struct Image(Vec<u8>);

/// A cleaned picture of `CLEAN_WIDTH` x `CLEAN_HEIGHT`.
pub struct CleanImage(Vec<u8>);

// Fingerprints must never reach a log, so printing one shows only this text.
impl fmt::Debug for Image {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Image(hidden)")
    }
}
impl fmt::Debug for CleanImage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "CleanImage(hidden)")
    }
}

impl CleanImage {
    pub fn pixels(&self) -> &[u8] {
        &self.0
    }
}

impl Image {
    pub fn new(pixels: Vec<u8>) -> Result<Self> {
        if pixels.len() != WIDTH * HEIGHT {
            return Err(Error::Protocol("image is not 112x112"));
        }
        Ok(Image(pixels))
    }

    pub fn pixels(&self) -> &[u8] {
        &self.0
    }

    /// False for blank or nearly blank pictures.
    pub fn is_good_enough(&self) -> bool {
        let mut a = self.as_floats();
        remove_row_offsets(&mut a);
        // Every row now has average 0, so the whole picture does too.
        let variance = a.iter().map(|v| v * v).sum::<f64>() / a.len() as f64;
        variance.sqrt() >= MIN_CONTRAST
    }

    /// Removes stripes, evens out the contrast and doubles the size.
    pub fn clean(&self) -> CleanImage {
        // 1. The sensor adds a different offset to each row and column: remove both.
        let mut a = self.as_floats();
        remove_row_offsets(&mut a);
        remove_column_offsets(&mut a);

        // 2. Compare each pixel with its surroundings: (value - average) / standard deviation.
        let average = blur(&a);
        for (v, m) in a.iter_mut().zip(&average) {
            *v -= m;
        }
        let squares: Vec<f64> = a.iter().map(|v| v * v).collect();
        for (v, variance) in a.iter_mut().zip(blur(&squares)) {
            // The tiny extra value avoids dividing by zero in flat areas.
            *v = (*v / (variance.sqrt() + 1e-3)).clamp(-LIMIT, LIMIT);
        }

        // 3. Double the size, then map -2.5..2.5 to 0..255.
        let big = enlarge(&a);
        let to_byte = |v: f64| ((v + LIMIT) * (255.0 / (2.0 * LIMIT))) as u8;
        CleanImage(big.into_iter().map(to_byte).collect())
    }

    fn as_floats(&self) -> Vec<f64> {
        self.0.iter().map(|&p| f64::from(p)).collect()
    }
}

fn remove_row_offsets(a: &mut [f64]) {
    for row in a.as_chunks_mut::<WIDTH>().0 {
        let mean = row.iter().sum::<f64>() / WIDTH as f64;
        row.iter_mut().for_each(|v| *v -= mean);
    }
}

fn remove_column_offsets(a: &mut [f64]) {
    for x in 0..WIDTH {
        let mean = a.iter().skip(x).step_by(WIDTH).sum::<f64>() / HEIGHT as f64;
        a.iter_mut().skip(x).step_by(WIDTH).for_each(|v| *v -= mean);
    }
}

/// Average over a square of 21x21 pixels: first down the columns, then along the rows.
fn blur(a: &[f64]) -> Vec<f64> {
    let down = average_along(a, HEIGHT, WIDTH, |y, x| y * WIDTH + x);
    average_along(&down, WIDTH, HEIGHT, |x, y| y * WIDTH + x)
}

/// Averages 21 neighbours along one direction. `index(i, line)` finds pixel `i` of a line.
fn average_along(
    a: &[f64],
    length: usize,
    lines: usize,
    index: impl Fn(usize, usize) -> usize,
) -> Vec<f64> {
    let window = 2 * RADIUS + 1;
    let mut out = vec![0.0; a.len()];
    for line in 0..lines {
        for i in 0..length {
            let sum: f64 = (0..window)
                .map(|k| a[index(mirror(i + k, length), line)])
                .sum();
            out[index(i, line)] = sum / window as f64;
        }
    }
    out
}

/// Position `shifted - RADIUS`, mirrored at the edges: -1 becomes 1, `length` becomes `length - 2`.
fn mirror(shifted: usize, length: usize) -> usize {
    let i = shifted.abs_diff(RADIUS);
    if i < length {
        i
    } else {
        2 * (length - 1) - i
    }
}

/// Doubles the size; new pixels are blended from their neighbours.
fn enlarge(a: &[f64]) -> Vec<f64> {
    let (xs, ys) = (
        positions(WIDTH, CLEAN_WIDTH),
        positions(HEIGHT, CLEAN_HEIGHT),
    );
    let mut wide = Vec::with_capacity(CLEAN_WIDTH * HEIGHT);
    for row in a.as_chunks::<WIDTH>().0 {
        wide.extend(xs.iter().map(|&(i, t)| row[i] + (row[i + 1] - row[i]) * t));
    }
    let mut out = Vec::with_capacity(CLEAN_WIDTH * CLEAN_HEIGHT);
    for &(j, t) in &ys {
        let upper = &wide[j * CLEAN_WIDTH..][..CLEAN_WIDTH];
        let lower = &wide[(j + 1) * CLEAN_WIDTH..][..CLEAN_WIDTH];
        out.extend(upper.iter().zip(lower).map(|(u, l)| u + (l - u) * t));
    }
    out
}

/// For each new pixel: the old pixel before it, and how far it is towards the next one (0 to 1).
fn positions(old: usize, new: usize) -> Vec<(usize, f64)> {
    let step = (old - 1) as f64 / (new - 1) as f64;
    (0..new)
        .map(|n| {
            let at = n as f64 * step;
            let before = (at as usize).min(old - 2);
            (before, (at - before as f64).min(1.0))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Made-up ridges, so no real fingerprint is needed.
    fn ridges() -> Vec<u8> {
        let at = |i: usize| {
            let (x, y) = ((i % WIDTH) as f64, (i / WIDTH) as f64);
            (128.0 + 60.0 * (x * 0.6 + (y * 0.05).sin() * 9.0).sin() * (y * 0.3).cos()) as u8
        };
        (0..WIDTH * HEIGHT).map(at).collect()
    }

    #[test]
    fn wrong_size_is_rejected() {
        assert!(Image::new(vec![0; 5]).is_err());
    }

    #[test]
    fn printing_an_image_shows_no_pixels() {
        let image = Image::new(ridges()).unwrap();
        assert_eq!(format!("{image:?}"), "Image(hidden)");
        assert_eq!(format!("{:?}", image.clean()), "CleanImage(hidden)");
    }

    #[test]
    fn blank_pictures_are_not_good_enough() {
        assert!(!Image::new(vec![90; WIDTH * HEIGHT])
            .unwrap()
            .is_good_enough());
        // Stripes only: each row has one constant value.
        let stripes = (0..WIDTH * HEIGHT).map(|i| (i / WIDTH * 2) as u8).collect();
        assert!(!Image::new(stripes).unwrap().is_good_enough());
        assert!(Image::new(ridges()).unwrap().is_good_enough());
    }

    #[test]
    fn a_flat_picture_becomes_middle_grey() {
        let clean = Image::new(vec![90; WIDTH * HEIGHT]).unwrap().clean();
        assert_eq!(clean.pixels().len(), CLEAN_WIDTH * CLEAN_HEIGHT);
        assert!(clean.pixels().iter().all(|&p| p == 127));
    }

    #[test]
    fn row_and_column_stripes_disappear() {
        let plain = ridges();
        let striped = (0..plain.len())
            .map(|i| plain[i] + (i / WIDTH % 5) as u8 * 4 + (i % WIDTH % 3) as u8 * 6)
            .collect();
        let (a, b) = (
            Image::new(plain).unwrap().clean(),
            Image::new(striped).unwrap().clean(),
        );
        assert!(a
            .pixels()
            .iter()
            .zip(b.pixels())
            .all(|(x, y)| x.abs_diff(*y) <= 1));
    }

    #[test]
    fn edges_are_mirrored() {
        assert_eq!(mirror(RADIUS, 112), 0);
        assert_eq!(mirror(RADIUS - 1, 112), 1);
        assert_eq!(mirror(RADIUS + 111, 112), 111);
        assert_eq!(mirror(RADIUS + 112, 112), 110);
    }
}
