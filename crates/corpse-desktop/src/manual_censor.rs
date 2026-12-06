//! Heavy censorship of the actual selected Bestiary folio, not a stock page.
use crate::render::{Painter, Picture};

// Includes the title, illustration, reference stats and prose, but not the index.
pub(super) const X: i32 = 236;
pub(super) const Y: i32 = 16;
pub(super) const WIDTH: i32 = 1028;
pub(super) const HEIGHT: i32 = 720;
const SCALE: usize = 4;
const W: usize = WIDTH as usize / SCALE;
const H: usize = HEIGHT as usize / SCALE;
const RADIUS: usize = 6;

/// O(W×H) fixed passes and storage on a selection/cache miss. Downsample
/// before blurring so the retained bitmap contains no readable source pixels.
pub(super) fn from_folio(p: &Painter) -> Picture {
    let mut ink = vec![[0u8; 3]; W * H];
    for (i, pixel) in ink.iter_mut().enumerate() {
        let x = X as usize + i % W * SCALE;
        let y = Y as usize + i / W * SCALE;
        let mut sum = [0u32; 3];
        for dy in 0..SCALE {
            for dx in 0..SCALE {
                let at = ((y + dy) * p.width + x + dx) * 4;
                for (k, value) in sum.iter_mut().enumerate() { *value += u32::from(p.pixels[at+k]); }
            }
        }
        *pixel = sum.map(|c| (c / (SCALE * SCALE) as u32) as u8);
    }
    let mut temp = vec![[0; 3]; W * H];
    for _ in 0..3 {
        blur_axis(&ink, &mut temp, H, W, W, 1);
        blur_axis(&temp, &mut ink, W, H, 1, W);
    }
    let rgba = ink.into_iter().flat_map(|[r,g,b]| [r,g,b,255]).collect();
    Picture { w: W, h: H, rgba }
}

// Sliding box blur with clamped edge samples, O(1) work per output pixel.
fn blur_axis(src:&[[u8;3]],dst:&mut [[u8;3]],count:usize,len:usize,next:usize,stride:usize) {
    let normal = (RADIUS * 2 + 1) as u32;
    for line in 0..count {
        let base = line * next;
        let sample = |pos:usize| src[base + pos.min(len-1)*stride].map(u32::from);
        let mut total = sample(0).map(|n| n*(RADIUS+1) as u32);
        for i in 1..=RADIUS {
            let add=sample(i);
            for k in 0..3 {total[k]+=add[k];}
        }
        for i in 0..len {
            dst[base+i*stride]=total.map(|n|(n/normal) as u8);
            let add=sample(i+RADIUS+1);
            let sub=sample(i.saturating_sub(RADIUS));
            for k in 0..3 {total[k]+=add[k];total[k]-=sub[k];}
        }
    }
}
