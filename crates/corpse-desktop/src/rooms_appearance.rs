//! Native art for generated surfaces. Biome membership is a generator input,
//! not a renderer input: only the known surface and its actual finish enter.
use crate::render::Rgb;
use corpse_core::vision::ObservedCell;

type Palette = [[Rgb; 2]; 3]; // ink, ground
#[derive(Clone, Copy)]
pub(super) struct Finish {
    pub glyph: &'static str,
    pub ink: Rgb,
    pub ground: Rgb,
    pub palette: Option<Palette>,
    pub wave: bool,
}
const fn rgb(n: u32) -> Rgb { [(n >> 16) as u8, (n >> 8) as u8, n as u8] }
fn fixed(glyph: &'static str, ink: u32, ground: u32) -> Finish {
    Finish { glyph, ink: rgb(ink), ground: rgb(ground), palette: None, wave: false }
}
fn cycling(glyph: &'static str, inks: [u32; 3], grounds: [u32; 3]) -> Finish {
    let mut result = fixed(glyph, inks[0], grounds[0]);
    result.palette = Some(std::array::from_fn(|i| [rgb(inks[i]), rgb(grounds[i])]));
    result
}
fn wave(ink: u32, ground: u32) -> Finish {
    Finish { wave: true, ..fixed("~", ink, ground) }
}
pub(super) fn at(o: &ObservedCell) -> Option<Finish> {
    if let Some(open)=o.door_open.filter(|_|o.rooms_first_material.as_deref()==Some(corpse_core::sphincters::MATERIAL)) {
        return Some(if open {fixed("/",0xe88a9d,0x661b2d)}else{fixed("*",0xffa3ae,0x6f1c34)});
    }
    if o.door_open.is_some() || o.grate || o.bridge || o.entrance || o.ice || o.puddles || o.hellfire {
        return None;
    }
    // Artwork is immutable. Native tile type can change (e.g. burn a tree,
    // destroy a wall, freeze water). Don't draw an obsolete finish over it.
    let tile = o.tile.as_deref()?;
    let authored = o.rooms_first_terrain.as_deref()?;
    if tile=="floor" && authored=="trap door" {return Some(fixed(" ",0x976641,0x764a2d));}
    if tile=="floor" && authored=="tongue slide" {
        return Some(fixed(corpse_core::rooms_first::tongue_glyph(o.rooms_first_material.as_deref()?)?,0xffa296,0x8d262e));
    }
    if tile=="floor" && authored=="gums" {return Some(fixed(".",0xe77a84,0x682333));}
    match tile {
        "lava" => return Some(wave(0xffcb58, 0xa23713)),
        "acid" => return Some(wave(0xc0e267, 0x435a23)),
        "brush" => return Some(Finish {glyph:"♦",ink:super::BRUSH_INK,ground:super::BRUSH_GROUND,palette:None,wave:false}),
        "teeth" => return Some(fixed("^", 0xe9c0b6, 0x612e3e)),
        "brimstone" => return Some(match o.rooms_brimstone {
            Some(corpse_core::terrain_runtime::Brimstone::WindingUp) => fixed(".", 0xf7ae50, 0x69321f),
            Some(corpse_core::terrain_runtime::Brimstone::OnFire) => fixed(".", 0xff8645, 0x78341c),
            _ => fixed(".", 0xeaca60, 0x4d3b2e),
        }),
        "mouth" => return Some(if o.rooms_mouth_closed == Some(true) {
            fixed("–", 0xd37b91, 0x4b2535)
        } else { fixed("◉", 0xd37b91, 0x3f111d) }),
        _ => {}
    }
    if matches!(tile, "up" | "down" | "water" | "shallow-water" | "chasm" | "speed-up" | "pit") {
        return None;
    }
    if let Some(material) = o.rooms_first_material.as_deref() {
        let shape = match (tile, material) {
            ("wall", corpse_core::obsidian::MATERIAL) => fixed("#", 0xffffff, 0x000000),
            ("wall", "Chiseled stone") => fixed("#", 0xaa9b98, 0x292527),
            ("wall", "Rock") => fixed("#", 0x8e8d96, 0x28282d),
            ("wall", "Flesh") => fixed("#", 0xb93443, 0x460d15),
            ("wall", "Moss-covered wall") => fixed("#", 0x749054, 0x222b1c),
            ("tree", "Trees") => fixed("♠", 0x448e63, 0x0b2118),
            ("wall", "Honeycomb") => fixed("#", 0xffcd4c, 0x523508),
            ("wall", "Ice wall") => fixed("#", 0xa6e3ff, 0x20445d),
            ("wall", "Stomach lining") => fixed("#", 0xe686ad, 0x622440),
            ("wall", "Extradimensional wall") => cycling("#", [0x8b54af, 0x625bb8, 0x467fba], [0x281339, 0x171845, 0x122943]),
            ("wall", "Contorted flesh") => cycling("#", [0xbd3449, 0xdd596d, 0xf681a0], [0x460d15, 0x68202e, 0x7d304d]),
            ("wall", "Otherworldly stone") => cycling("#", [0x3b3941, 0x96929a, 0x3b3941], [0x141316, 0x3b393e, 0x141316]),
            ("wall", "Apollyonic stone") => cycling("#", [0x423b49, 0x958b9d, 0xa261c9], [0x141318, 0x38333d, 0x362044]),
            ("floor", "Extradimensional Space") => cycling(".", [0xf5a5ff, 0xa8b2ff, 0x60e9ff], [0x532277, 0x333f9a, 0x155baf]),
            ("floor", "Contorted floor") => cycling(".", [0xd14555, 0xed6786, 0xffa1b3], [0x570f1c, 0x812339, 0x903451]),
            ("floor", "Otherworldly floor") => cycling(".", [0x8c8990, 0xa49fa8, 0x8c8990], [0x37353b, 0x3e3c44, 0x37353b]),
            ("floor", "Apollyonic floor") => cycling(".", [0x92869d, 0xa095a6, 0xac89c6], [0x38343f, 0x403945, 0x463352]),
            ("floor", "Stomach floor") => fixed(".", 0xc47898, 0x4d2134),
            ("floor", "Tongue") => fixed(".", 0xf29b97, 0x77222b),
            _ => return None,
        };
        return Some(shape);
    }
    if matches!(tile, "wall" | "tree") { return None; }
    Some(match authored {
        "chiseled stone" => fixed(".", 0xa99d9a, 0x272425),
        "rocky earth" => fixed(".", 0x9c8d78, 0x292323),
        "flesh" => fixed(".", 0xd78885, 0x632632),
        "uneven stone" => fixed(".", 0xa3afbd, 0x313a46),
        "honeycomb" => fixed(".", 0xefb748, 0x775022),
        "ice" => fixed(".", 0xa8dce9, 0x183c52),
        "honey" => wave(0xffc866, 0xad681e),
        _ => return None,
    })
}

/// Cosmetic, smooth wrapped 10-second grade; O(1). Applying this as a
/// per-channel ratio retains the scene's light level and fog attenuation.
pub(crate) fn animated_ink(
    rendered: Rgb, palette: &Palette, channel: usize, phase: f64, millis: f64,
) -> Rgb {
    let section = (millis / 10_000. + phase).rem_euclid(1.) * palette.len() as f64;
    let i = section as usize;
    let u = 0.5 - 0.5 * ((section - i as f64) * std::f64::consts::PI).cos();
    let from = palette[i][channel];
    let to = palette[(i + 1) % palette.len()][channel];
    std::array::from_fn(|k| {
        let target = f64::from(from[k]) * (1. - u) + f64::from(to[k]) * u;
        let anchor = f64::from(palette[0][channel][k]).max(1.);
        (f64::from(rendered[k]) * target / anchor).round().clamp(0., 255.) as u8
    })
}
pub(super) fn phase(x: usize, y: usize) -> f64 {
    let (x,y)=(x as f64,y as f64);
    0.21 * (x * 0.12 + y * 0.17).sin() + 0.13 * (x * 0.23 - y * 0.085).sin()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn finish_ramp_uses_palette_anchors_and_closes_smoothly() {
        let a = cycling(".", [0xf5a5ff, 0xa8b2ff, 0x60e9ff], [0x532277, 0x333f9a, 0x155baf]);
        let palette = a.palette.unwrap();
        assert_eq!(animated_ink(a.ink, &palette, 0, 0., 0.), a.ink);
        assert_eq!(animated_ink(a.ink, &palette, 0, 0., 10_000.), a.ink);
        assert_eq!(animated_ink(a.ground, &palette, 1, 0., 10_000./3.), palette[1][1]);
        assert_eq!(animated_ink([0;3], &palette, 1, 0.37, 900.), [0;3], "no emitted light from art alone");
    }
}
