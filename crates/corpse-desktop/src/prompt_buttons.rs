//! Prompt actions share the same authored rectangles for rendering and input.
use crate::{modal_ui::Rect, render::{GOLD, INK, Painter}, typography_ui::Role};
use sdl2::{event::Event, keyboard::Keycode, mouse::MouseButton};

#[derive(Clone, Copy)]
pub struct Button {
    pub rect: Rect,
    pub label: &'static str,
    pub key: Keycode,
}

impl Button {
    pub const fn new(rect: Rect, label: &'static str, key: Keycode) -> Self {
        Self { rect, label, key }
    }
    pub fn paint(self, p: &mut Painter) {
        let Rect(x, y, w, h) = self.rect;
        p.rect(x, y, w, h, [32, 29, 42]);
        p.border(x, y, w, h, GOLD);
        let size = 16;
        let text_w = p.widest_text_line(Role::Tooltips, self.label, size);
        p.text_role(Role::Tooltips, self.label, x + (w - text_w) / 2, y + (h - i32::from(size)) / 2, size, INK);
    }
}

pub fn hit(buttons: &[Button], (x, y): (i32, i32)) -> Option<Keycode> {
    buttons.iter().find(|b| b.rect.contains(x, y)).map(|b| b.key)
}

pub fn sheet_click(event: &Event, p: &Painter, window: (u32, u32)) -> Option<(i32, i32)> {
    match *event {
        Event::MouseButtonDown { x, y, mouse_btn: MouseButton::Left, clicks: 1, .. } =>
            Some(p.logical_point_for_sheet(x, y, window)),
        _ => None,
    }
}

pub fn yes_no(Rect(x, y, _, h): Rect) -> [Button; 2] {
    [
        Button::new(Rect(x + 24, y + h - 38, 90, 30), "[Y] Yes", Keycode::Y),
        Button::new(Rect(x + 124, y + h - 38, 90, 30), "[N] No", Keycode::N),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_button_targets_share_the_drawable_and_window_transforms() {
        let mut p = Painter::new();
        for (drawable, window) in [((1920,1080),(1920,1080)), ((3840,2160),(1920,1080)), ((1920,810),(960,405))] {
            p.resize(drawable.0, drawable.1);
            p.set_responsive_canvas(true);
            let b = p.hazard_layout(crate::hazards_ui::CHASM_QUESTION).0;
            for button in yes_no(b) {
                let r = p.detail_damage_rect(b, crate::modal_ui::DetailAnchor::Dock).unwrap();
                let x = r.x as f64 + (button.rect.0 + button.rect.2 / 2 - b.0) as f64 * r.w as f64 / b.2 as f64;
                let y = r.y as f64 + (button.rect.1 + button.rect.3 / 2 - b.1) as f64 * r.h as f64 / b.3 as f64;
                let point = p.logical_point_for_dock(b, (x * window.0 as f64 / drawable.0 as f64) as i32,
                    (y * window.1 as f64 / drawable.1 as f64) as i32, window);
                assert_eq!(hit(&yes_no(b), point), Some(button.key));
            }
        }
    }
}
