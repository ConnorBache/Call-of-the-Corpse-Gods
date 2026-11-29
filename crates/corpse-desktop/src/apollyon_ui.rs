//! Render and inspect only the waking landmark that has been seen on this plane.
use corpse_core::{Floor, Run, apollyon_features as feature, vision};
use crate::render::{Cell, Painter, Rgb};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind { Altar, Effigy, Portal }

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Self::Altar => feature::ALTAR_TITLE,
            Self::Effigy => feature::EFFIGY_TITLE,
            Self::Portal => feature::PORTAL_TITLE,
        }
    }
}
pub fn known(f: &Floor, o: &vision::ObservedCell) -> Option<Kind> {
    if o.dream_plane || !(o.current || o.remembered)
        || !matches!(o.tile.as_deref(), Some("floor" | "grass"))
    {
        return None;
    }
    if feature::portal_at(f, o.index) { Some(Kind::Portal) }
    else if feature::pearl_altar(f) == Some(o.index) { Some(Kind::Altar) }
    else if feature::pearl_effigy(f) == Some(o.index) { Some(Kind::Effigy) }
    else { None }
}
fn marker(cell: &Cell) -> bool {
    matches!(cell.label.as_str(), feature::ALTAR_TITLE | feature::EFFIGY_TITLE | feature::PORTAL_TITLE)
}
pub fn terrain(r: &Run, observation: &vision::TerrainObservation, cells: &mut [Cell]) {
    let Some(f) = r.floor().filter(|f| !f.apollyon_landmark.is_missing()) else {return};
    for cell in cells {
        let at = cell.y * observation.width + cell.x;
        let Some(o) = observation.cells.get(at) else {continue};
        let Some(known) = known(f, o) else {continue};
        let (glyph, ink) = match known {
            Kind::Altar => ("╤", [214, 167, 155]),
            Kind::Effigy => ("♟", [196, 125, 151]),
            Kind::Portal => ("", [222, 31, 255]),
        };
        cell.label = known.name().into();
        cell.glyph = glyph.into();
        cell.fg = crate::color::composite(cell.bg, ink, if o.current { 1. } else { 0.48 });
        cell.italic = false;
        cell.bottom_aligned = false;
        cell.animations.clear();
    }
}
pub fn restore_marker(dst: &mut Cell, src: &Cell) {
    if !marker(src) { return; }
    dst.label = src.label.clone();
    dst.glyph = src.glyph.clone();
    dst.fg = src.fg;
    dst.italic = false;
    dst.bottom_aligned = false;
    dst.animations.clear();
}

pub fn portal_ink(p: &mut Painter, x:i32, y:i32, w:i32, h:i32, current:bool) {
    let d = w.min(h).saturating_sub(2).max(1);
    let (cx,cy)=(x+w/2,y+h/2);
    let paper = if current { [222, 31, 255] } else { [101, 28, 125] };
    disc(p,cx,cy,d,[0,0,0]);
    disc(p,cx,cy,(3*d/4).max(1),paper);
}
fn disc(p: &mut Painter, cx: i32, cy: i32, d: i32, color: Rgb) {
    let start = -d/2;
    let r = f64::from(d)/2.;
    for dy in start..start+d {
        let y = f64::from(dy)+0.5;
        let half = (r*r-y*y).max(0.).sqrt();
        let x = half.ceil() as i32;
        p.rect(cx-x,cy+dy,(2*x).max(1),1,color);
    }
}
