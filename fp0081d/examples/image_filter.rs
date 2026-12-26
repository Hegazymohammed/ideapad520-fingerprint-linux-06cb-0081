//! Developer tool for comparing with Python: pictures in on standard input, results on standard
//! output, nothing on disk.
//!   frame:   raw 13458-byte frames       -> 112x112 pictures
//!   clean:   112x112 pictures            -> 224x224 cleaned pictures
//!   quality: 112x112 pictures            -> one byte each, 1 = good enough
//!   scores:  N 112x112 pictures          -> N x N scores (u32), touch by enrolled picture

use std::io::{Read, Write};
use std::time::Instant;

use fp0081d::frame::parse_frame;
use fp0081d::image::{Image, HEIGHT, WIDTH};
use fp0081d::matcher::Features;

fn main() {
    let mode = std::env::args().nth(1).expect("frame, clean or quality");
    let mut input = Vec::new();
    std::io::stdin().read_to_end(&mut input).unwrap();
    let size = if mode == "frame" {
        13458
    } else {
        WIDTH * HEIGHT
    };
    assert_eq!(input.len() % size, 0, "input is not whole pictures");
    let mut out = Vec::new();
    if mode == "scores" {
        let start = Instant::now();
        let all: Vec<Features> = input
            .chunks_exact(size)
            .map(|item| Features::of(&Image::new(item.to_vec()).unwrap()).unwrap())
            .collect();
        let found = start.elapsed();
        for touch in &all {
            for enrolled in &all {
                out.extend(touch.score(enrolled).unwrap().to_le_bytes());
            }
        }
        let compared = start.elapsed() - found;
        let n = all.len() as u32;
        eprintln!(
            "features {:?} per picture, compare {:?} per pair",
            found / n,
            compared / (n * n)
        );
        std::io::stdout().write_all(&out).unwrap();
        return;
    }
    for item in input.chunks_exact(size) {
        let picture = || Image::new(item.to_vec()).unwrap();
        match mode.as_str() {
            "frame" => {
                let replies: Vec<&[u8]> = item.chunks(4806).collect();
                out.extend(parse_frame(&replies).unwrap().pixels());
            }
            "clean" => out.extend(picture().clean().pixels()),
            "quality" => out.push(picture().is_good_enough().into()),
            _ => panic!("unknown mode"),
        }
    }
    std::io::stdout().write_all(&out).unwrap();
}
