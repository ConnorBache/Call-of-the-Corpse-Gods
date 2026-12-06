//! Content-sized, observation-only ability details beside the divine-ability rail.
use super::{damage, Painter, Rgb, DIALOG_SCALE, INK, MUTED};
use crate::{modal_ui::{Rect,DetailAnchor},ability_ui::{AbilityView,CustomIndicator}, typography_ui::{Role, RoleStyle}};

const PAD: i32 = 18;
const FOOTER: i32 = 22;
const DISABLE_SPACE: i32 = 38;
const TRACKER_LEGEND:i32=21;

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) enum Click { Keep, Dismiss, DisablePastDream }
struct Line { text: String, size: u16, color: Rgb, height: i32, gap: i32 }
struct Layout { width: i32, height: i32, body_height: i32, lines: Vec<Line>, scrolling: bool, disable: Option<bool>, tracker: Option<(u64,u32,u32,i32)> }

impl Layout {
    /// O(T²) worst-case measured wrapping / O(T) text storage, once per paint or
    /// damage query. T is detached ability prose, never world or history size.
    fn resolve(p: &Painter, a: &AbilityView, anchor: DetailAnchor) -> Self {
        let future=matches!(a.indicator,Some(CustomIndicator::FutureFloors{..}));
        let status = if future { a.state.clone() } else {
            [a.mode.as_str(), a.state.as_str()].into_iter()
                .filter(|s| !s.trim().is_empty()).collect::<Vec<_>>().join(" · ")
        };
        let coverage = if a.supported { "" } else { "Native execution coverage pending" };
        let sections = [(&*a.name, 21, a.color, 0), (status.as_str(), 14, MUTED, 6),
            (&*a.cost, 14, [36, 223, 255], 4), (&*a.description, 16, INK, 10),
            (coverage, 13, MUTED, 8)];
        let natural = sections.iter().map(|(s,size,_,_)|
            p.widest_text_line(Role::Tooltips, s, *size) + if *size == 21 {28} else {0}).max().unwrap_or(1);
        let (width,height)=anchor.capacity(p);
        let available_width = (width as f64 / DIALOG_SCALE).floor() as i32;
        let inner = natural.clamp(if future {278} else {190},480).min((available_width - 2 * PAD).max(1));
        let mut lines = vec![];
        for (text, size, color, gap) in sections {
            if text.trim().is_empty() { continue; }
            let style = p.ui_text_style(Role::Tooltips, RoleStyle::baseline(size as f64));
            let height = (style.font_size * style.line_height).ceil().max(style.font_size.ceil()) as i32;
            for (i, text) in p.compact_text_rows(Role::Tooltips, text, (inner-if size==21{28}else{0}).max(1), size).into_iter().enumerate() {
                lines.push(Line { text, size, color, height, gap: if i == 0 && !lines.is_empty() { gap } else { 0 } });
            }
        }
        let natural_height = lines.iter().map(|line| line.height + line.gap).sum::<i32>();
        let max_height = (height as f64 / DIALOG_SCALE).floor() as i32;
        let disable = (a.id == corpse_core::abilities::PAST_DREAM_ID).then_some(a.active);
        let button_space = if disable.is_some() { DISABLE_SPACE } else { 0 };
        let tracker = if let Some(CustomIndicator::FutureFloors{used,maximum,current})=a.indicator {
            let space=TRACKER_LEGEND+maximum.div_ceil(10) as i32*super::ability_indicator_ui::FUTURE_DETAIL_ROW;
            Some((used,maximum,current,space))
        } else {None};
        let tracker_space=tracker.map_or(0,|(_,_,_,space)|space);
        let height = (natural_height + 2 * PAD + FOOTER + button_space + tracker_space).min(max_height);
        let body_height = (height - 2 * PAD - FOOTER - button_space - tracker_space).max(1);
        let scrolling = natural_height > body_height;
        Self { width: inner + 2 * PAD, height, body_height, lines, scrolling, disable, tracker }
    }
    fn disable_button(&self)->Option<(Rect,bool)> {
        self.disable.map(|enabled|(Rect(PAD,self.height-PAD-FOOTER-DISABLE_SPACE+2,
            (self.width-2*PAD).min(104),30),enabled))
    }
    fn first(&self, offset: usize) -> usize {
        let mut height = 0;
        let mut last_page = self.lines.len().saturating_sub(1);
        for (i, line) in self.lines.iter().enumerate().rev() {
            if height + line.height + line.gap > self.body_height && i + 1 < self.lines.len() { break; }
            height += line.height + line.gap;
            last_page = i;
        }
        offset.min(last_page)
    }
}
pub(super) fn click(p:&Painter,a:&AbilityView,anchor:DetailAnchor,
    (x,y):(i32,i32),window:(u32,u32),left:bool)->Click {
    let layout=Layout::resolve(p,a,anchor);
    let b=Rect(0,0,layout.width,layout.height);
    let (x,y)=p.logical_point_for_detail(b,anchor,x,y,window);
    if !b.contains(x,y) || left && crate::modal_ui::close_button(b).contains(x,y) {
        Click::Dismiss
    } else if left && layout.disable_button().is_some_and(|(rect,enabled)|enabled && rect.contains(x,y)) {
        Click::DisablePastDream
    } else { Click::Keep }
}

pub(super) fn bounds(p: &Painter, a: &AbilityView, anchor: DetailAnchor) -> Option<damage::Rect> {
    let layout = Layout::resolve(p,a,anchor);
    p.detail_damage_rect(Rect(0,0,layout.width,layout.height),anchor)
}
pub(super) fn paint(p: &mut Painter, a: &AbilityView, offset: usize, anchor: DetailAnchor) {
    let layout = Layout::resolve(p, a, anchor);
    p.anchored_sheet(Rect(0,0,layout.width,layout.height),anchor,|p| {
    let prior_clip=p.clip;
    p.rect(0, 0, layout.width, layout.height, [11, 13, 21]);
    p.border(0, 0, layout.width, layout.height, [53, 55, 68]);
    p.clip = Some((PAD, PAD, layout.width - 2 * PAD, layout.body_height));
    let first = layout.first(offset);
    let mut y = PAD;
    let mut last = first;
    for (i, line) in layout.lines.iter().enumerate().skip(first) {
        let gap = if i == first { 0 } else { line.gap };
        if y + gap + line.height > PAD + layout.body_height && i > first { break; }
        y += gap;
        p.text_role(Role::Tooltips, &line.text, PAD, y, line.size, line.color);
        y += line.height;
        last = i + 1;
    }
    if let Some((used,maximum,current,space))=layout.tracker {
        let ty=PAD+layout.body_height;
        p.clip=Some((PAD,ty,layout.width-2*PAD,space));
        p.text_role(Role::Tooltips,"Highlight: current · Underline: used",PAD,ty+2,12,MUTED);
        super::ability_indicator_ui::paint_full_future(p,used,maximum,current,
            Rect(PAD,ty+TRACKER_LEGEND,layout.width-2*PAD,space-TRACKER_LEGEND));
    }
    p.clip = Some((PAD, layout.height - PAD - FOOTER, layout.width - 2 * PAD, FOOTER + PAD - 1));
    p.close_hint(PAD,layout.height-PAD-12);
    if layout.scrolling {
        let arrows = format!("{}{}", if first > 0 { "↑" } else { "" }, if last < layout.lines.len() { " ↓" } else { "" });
        p.text_role(Role::Tooltips, arrows.trim(), layout.width - PAD - 22, layout.height - PAD - 12, 12, MUTED);
    }
    p.clip=prior_clip;
    if let Some((Rect(x,y,w,h),enabled))=layout.disable_button() {
        p.rect(x,y,w,h,if enabled {[45,36,55]} else {[24,24,31]});
        p.border(x,y,w,h,if enabled {[125,99,143]} else {[58,56,66]});
        p.text_role(Role::Secondary,"Disable",x+12,y+7,15,if enabled {INK} else {MUTED});
    }
    crate::modal_ui::paint_close(p,Rect(0,0,layout.width,layout.height));
    });
}

#[cfg(test)]
#[path = "ability_dialog_tests.rs"]
mod tests;
