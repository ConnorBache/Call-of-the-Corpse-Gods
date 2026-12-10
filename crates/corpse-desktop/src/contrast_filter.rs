//! Optional whole-frame output filter. Canonical painter pixels and gameplay state
//! never change; native black and white are preserved at every setting.
use crate::appearance_store::{DEFAULT_CONTRAST, MAX_CONTRAST, MIN_CONTRAST};

pub struct Filter([u8; 256]);
impl Filter {
    pub fn new(percent: u16) -> Option<Self> {
        let percent = percent.clamp(MIN_CONTRAST, MAX_CONTRAST);
        if percent == DEFAULT_CONTRAST { return None; }
        let strength = (f64::from(percent) - f64::from(DEFAULT_CONTRAST)) / 100.;
        Some(Self(std::array::from_fn(|i| {
            let x = i as f64 / 255.;
            // Monotone S-curve; the default derivative at midpoint is one,
            // changed by +/-50% at the endpoints of the setting range.
            let y = x + strength * 2. * x * (1. - x) * (2. * x - 1.);
            (y * 255.).round() as u8
        })))
    }
    pub fn copy_rgba(&self, src: &[u8], dst: &mut Vec<u8>) {
        dst.clear();
        dst.extend_from_slice(src);
        self.apply(dst);
    }
    pub fn copy_rect_rgba(&self, src: &[u8], pitch: usize, w: usize, h: usize, dst: &mut Vec<u8>) {
        dst.clear();
        dst.reserve(w * h * 4);
        for y in 0..h {
            let row = y * pitch;
            dst.extend_from_slice(&src[row..row + w * 4]);
        }
        self.apply(dst);
    }
    fn apply(&self, pixels: &mut [u8]) {
        for rgba in pixels.chunks_exact_mut(4) {
            rgba[0] = self.0[rgba[0] as usize];
            rgba[1] = self.0[rgba[1] as usize];
            rgba[2] = self.0[rgba[2] as usize];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn contrast_is_optional_monotonic_and_preserves_extremes() {
        assert!(Filter::new(DEFAULT_CONTRAST).is_none());
        for percent in (MIN_CONTRAST..=MAX_CONTRAST).filter(|&x| x != DEFAULT_CONTRAST) {
            let Filter(lut) = Filter::new(percent).unwrap();
            assert_eq!(lut[0], 0);
            assert_eq!(lut[255], 255);
            assert!(lut.windows(2).all(|v| v[0] <= v[1]));
        }
        let Filter(lo) = Filter::new(MIN_CONTRAST).unwrap();
        let Filter(hi) = Filter::new(MAX_CONTRAST).unwrap();
        assert!(lo[64] > 64 && hi[64] < 64);
        assert!(lo[192] < 192 && hi[192] > 192);
    }
    #[test]
    fn cropped_upload_matches_full_frame_and_preserves_alpha() {
        let src: Vec<u8> = (0..48).map(|i| (i * 31) as u8).collect();
        let mut full = Vec::new();
        let mut crop = Vec::new();
        let filter = Filter::new(135).unwrap();
        filter.copy_rgba(&src, &mut full);
        filter.copy_rect_rgba(&src[4..48], 16, 2, 3, &mut crop);
        assert_eq!(crop, [&full[4..12], &full[20..28], &full[36..44]].concat());
        assert!(full.iter().skip(3).step_by(4).eq(src.iter().skip(3).step_by(4)));
        assert_ne!(src, full);
    }
}
