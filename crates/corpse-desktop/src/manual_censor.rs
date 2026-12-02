//! A fixed anonymous folio used for every undiscovered Bestiary page.
//! The bitmap is generated from fictitious ink marks, never real catalog data.
use crate::render::{Painter, Picture};
use std::sync::OnceLock;

const W: usize = 505;
const H: usize = 352;
const RADIUS: usize = 5;

pub(super) fn paint(p: &mut Painter) {
    static PAGE: OnceLock<Picture> = OnceLock::new();
    p.picture(PAGE.get_or_init(anonymous_page), 248, 22, 1010, 704);
}

// Cold O(W*H) work and storage for a fixed image and six separable passes.
fn anonymous_page() -> Picture {
    let mut ink = vec![0u8; W * H];
    let mut rect = |x: usize, y: usize, w: usize, h: usize, alpha| {
        for row in ink.chunks_exact_mut(W).skip(y).take(h) {
            row[x..x+w].fill(alpha);
        }
    };

    // Anonymous title and metadata, with no real glyphs, words, or lengths.
    rect(5, 4, 99, 7, 196);
    rect(7, 22, 87, 21, 226);
    rect(106, 22, 56, 21, 226);
    rect(173, 22, 68, 21, 226);
    rect(5, 53, 45, 4, 209);

    // Dummy reference rows under the ink plate.
    rect(8, 254, 228, 3, 214);
    rect(8, 267, 65, 8, 188);
    for row in 0..2 {
        for col in 0..4 {
            let (x, y) = (8 + col * 59, 287 + row * 31);
            rect(x, y, 30 + (col * 7 + row) % 15, 5, 168);
            rect(x + 1, y + 10, 17 + (col * 9 + row * 3) % 14, 8, 234);
        }
    }

    // Fixed illegible paragraph shapes: not measured or derived from real text.
    let mut y = 60;
    for (heading, lines) in [
        (92, &[174, 199, 186, 149][..]),
        (119, &[198, 212, 178, 204, 145][..]),
        (74, &[189, 210, 150][..]),
        (100, &[195, 182, 121][..]),
        (84, &[208, 155, 171][..]),
    ] {
        rect(273, y, heading, 8, 221);
        y += 14;
        for (i, &width) in lines.iter().enumerate() {
            rect(274, y, width, 5, if i % 2 == 0 { 174 } else { 158 });
            y += 9;
        }
        y += 11;
    }

    // Blurred illustration-sized ink wash with no authored creature silhouette.
    for (cx,cy,rx,ry,alpha) in [
        (122, 154, 93, 69, 96), (115, 152, 61, 57, 145),
        (151, 176, 60, 55, 179), (86, 122, 45, 44, 162),
        (122, 182, 52, 51, 195), (129, 219, 61, 18, 126),
    ] {
        for y in cy-ry..=cy+ry {
            for x in cx-rx..=cx+rx {
                let (dx,dy) = (x-cx,y-cy);
                if dx*dx*ry*ry + dy*dy*rx*rx <= rx*rx*ry*ry {
                    let pixel = &mut ink[y as usize * W + x as usize];
                    *pixel = (*pixel).max(alpha);
                }
            }
        }
    }

    let mut temp = vec![0; W * H];
    for _ in 0..3 {
        blur_axis(&ink, &mut temp, H, W, W, 1);
        blur_axis(&temp, &mut ink, W, H, 1, W);
    }
    let rgba = ink.into_iter().flat_map(|alpha| [44, 38, 34, alpha]).collect();
    Picture { w: W, h: H, rgba }
}

// Sliding box blur; edge samples clamp to the edge pixel. Each source pixel
// participates in at most one add and one subtract per line step.
fn blur_axis(src: &[u8], dst: &mut [u8], count: usize, len: usize, next: usize, stride: usize) {
    let normal = (RADIUS * 2 + 1) as u32;
    for line in 0..count {
        let base = line * next;
        let sample = |pos: usize| src[base + pos.min(len - 1) * stride] as u32;
        let mut total = sample(0) * (RADIUS + 1) as u32 + (1..=RADIUS).map(sample).sum::<u32>();
        for i in 0..len {
            dst[base + i * stride] = (total / normal) as u8;
            total += sample(i + RADIUS + 1);
            total -= sample(i.saturating_sub(RADIUS));
        }
    }
}
