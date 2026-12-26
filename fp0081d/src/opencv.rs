//! Calls the C++ code in `cpp/matcher.cpp`. This is the only file with `unsafe` code: the
//! compiler cannot check what C++ does, so each `unsafe` block says why it is correct.
#![allow(unsafe_code)]

use std::ffi::c_int;
use std::marker::{PhantomData, PhantomPinned};
use std::ptr::NonNull;

use crate::error::{Error, Result};
use crate::image::{CleanImage, CLEAN_HEIGHT, CLEAN_WIDTH};

/// The C++ struct. Rust never looks inside; it only keeps a pointer to it.
#[repr(C)]
struct RawFeatures {
    _private: [u8; 0],
    _marker: PhantomData<(*mut u8, PhantomPinned)>,
}

unsafe extern "C" {
    fn fp_features_new(pixels: *const u8, width: c_int, height: c_int) -> *mut RawFeatures;
    fn fp_features_free(features: *mut RawFeatures);
    fn fp_features_score(probe: *const RawFeatures, enrolled: *const RawFeatures) -> c_int;
}

/// The recognisable points of one picture. Frees the C++ memory when it goes out of scope.
pub struct RawPoints(NonNull<RawFeatures>);

impl RawPoints {
    pub fn find(image: &CleanImage) -> Result<Self> {
        let pixels = image.pixels();
        assert_eq!(pixels.len(), CLEAN_WIDTH * CLEAN_HEIGHT);
        // SAFETY: `pixels` holds exactly width * height bytes (checked above), stays alive during
        // the call, and is only read. C++ keeps no pointer to it.
        let raw = unsafe {
            fp_features_new(pixels.as_ptr(), CLEAN_WIDTH as c_int, CLEAN_HEIGHT as c_int)
        };
        NonNull::new(raw).map(RawPoints).ok_or(Error::Matcher)
    }

    pub fn score(&self, enrolled: &RawPoints) -> Result<u32> {
        // SAFETY: both pointers came from `fp_features_new` and are freed only in `drop`, so they
        // are valid here. The function only reads them.
        let score = unsafe { fp_features_score(self.0.as_ptr(), enrolled.0.as_ptr()) };
        u32::try_from(score).map_err(|_| Error::Matcher)
    }
}

impl Drop for RawPoints {
    fn drop(&mut self) {
        // SAFETY: the pointer came from `fp_features_new`, and `drop` runs only once.
        unsafe { fp_features_free(self.0.as_ptr()) }
    }
}
