//! Read-only, bounded custom counters. No simulation clocks or mutation.
use super::{Painter,resource_ui};
use crate::ability_ui::CustomIndicator;
const INK:[u8;3]=[255,248,232];
fn centered(p:&mut Painter,text:&str,x:i32,y:i32,width:i32,size:u16,color:[u8;3]) {
    let width_text=resource_ui::text_width(p,text,size);
    p.text(text,x+(width-width_text)/2,y,size,color);
}
pub(super) const RAGELIGHT_FILL: [u8; 3] = [150, 26, 47];
pub(super) const RAGELIGHT_OUTLINE: [u8; 3] = [255, 92, 105];

fn ragelight_label(cost_bits:u64)->String {
    let cost=f64::from_bits(cost_bits);
    if cost>=1e9 {format!("{cost:.2e}")} else {crate::stat_presentation::whole_number(cost)}
}
pub(super) fn ragelight_width(p:&Painter,cost_bits:u64)->i32 {
    (resource_ui::text_width(p,&ragelight_label(cost_bits),12)+12).max(25)
}

fn paint_nightmare_boxes(p:&mut Painter,count:u64,until:u64,x:i32,y:i32,w:i32,h:i32) {
    use crate::game_hud::{nightmare_box_width,NIGHTMARE_COUNTER_GAP as GAP};
    let count_w=nightmare_box_width(count,2);
    let timer_w=nightmare_box_width(until,3);
    let x=x+(w-count_w-GAP-timer_w).max(0);
    for (x,w,text,fill,border,ink) in [
        (x,count_w,count.to_string(),[0,0,0],[132,130,148],INK),
        (x+count_w+GAP,timer_w,until.to_string(),[32,139,72],[113,240,91],[255,255,255]),
    ] {
        p.rect(x,y,w,h,fill);
        p.border(x,y,w,h,border);
        centered(p,&text,x,y+(h-8)/2,w,8,ink);
    }
}

fn paint_blood_drop(p: &mut Painter, count: u64, x: i32, y: i32) {
    // Rasterize a pointed droplet with a rounded bottom, bounded 29x30.
    for dy in 0i32..30 {
        let half = if dy < 14 {
            dy * 13 / 14
        } else {
            ((1. - ((dy - 17) as f64 / 13.).powi(2)).max(0.).sqrt() * 13.) as i32
        };
        p.rect(x + 14 - half, y + dy, half * 2 + 1, 1, [177, 33, 66]);
    }
    centered(p, &count.to_string(), x, y + 12, 29, 12, INK);
}

const BLOOD_PHASE_WHITE:[u8;3]=[255,255,255];
const BLOOD_PHASE_RED:[u8;3]=[190,23,48];
fn paint_blood_phase(p:&mut Painter,count:u8,x:i32,y:i32,w:i32,h:i32) {
    let w=w.min(crate::game_hud::BLOOD_PHASE_BADGE_WIDTH);
    let (fill,ink)=if count==5 {(BLOOD_PHASE_RED,[255,255,255])}else{(BLOOD_PHASE_WHITE,[22,16,24])};
    p.rect(x,y,w,h,fill);
    centered(p,&count.to_string(),x,y+(h-9)/2,w,9,ink);
}

const DR_ACTIVE: [u8;3] = [122, 200, 251];
const DR_IDLE: [u8;3] = [124, 136, 152];
const HARDENED_EDGE: [u8;3] = [150, 144, 160];
fn paint_dr(p:&mut Painter,amount:u64,shield:Option<bool>,x:i32,y:i32,w:i32,h:i32) {
    let text=amount.to_string();
    let inner=(resource_ui::text_width(p,&text,8)+10).max(22).min(w);
    if inner<8 || h<9 { return; }
    let left=x+w-inner;
    if let Some(active)=shield {
        let border=if active {DR_ACTIVE}else{DR_IDLE};
        let fill=if active {[25,69,108]}else{[25,32,44]};
        for dy in 0..h {
            let cut=if dy<h-5 {0}else{1+(dy-(h-5))*(inner/2-2)/4};
            let line=inner-2*cut;
            p.rect(left+cut,y+dy,line,1,border);
            if dy>0 && dy<h-2 && line>2 {p.rect(left+cut+1,y+dy,line-2,1,fill);}
        }
    }else{
        p.rect(left,y,inner,h,[0,0,0]);
        p.border(left,y,inner,h,HARDENED_EDGE);
    }
    let text=p.fit_text_role(crate::typography_ui::Role::Primary,&text,inner-5,8);
    centered(p,&text,left,y+1,inner,8,INK);
}

const REACTION_GREEN: [u8; 3] = [100, 255, 114];
const REACTION_ORANGE: [u8; 3] = [255, 155, 56];
const REACTION_SPACING: i32 = 9;

// O(capacity), at most three 7px circles. Fill encodes remaining charges;
// color distinguishes an armed reaction from an inactive or depleted one.
fn paint_reactions(p: &mut Painter, ready: u8, capacity: u8, armed: bool, r: crate::modal_ui::Rect) {
    let crate::modal_ui::Rect(x, y, w, h) = r;
    for i in 0..capacity {
        let cx = x + w - 5 - i32::from(capacity - 1 - i) * REACTION_SPACING;
        let cy = y + h / 2;
        let filled = i < ready;
        let color = if filled && armed { REACTION_GREEN } else { REACTION_ORANGE };
        for dy in -3i32..=3 {
            for dx in -3i32..=3 {
                let q = dx * dx + dy * dy;
                if q <= 9 && (filled || q >= 5) {
                    p.rect(cx + dx, cy + dy, 1, 1, color);
                }
            }
        }
    }
}

pub fn paint(p:&mut Painter,value:CustomIndicator,x:i32,y:i32,width:i32) {
    match value {
        CustomIndicator::Nightmares{count,until}=>{
            paint_nightmare_boxes(p,count,until,x,y,width,19);
        }
        CustomIndicator::Reactions { ready, capacity, armed } => {
            paint_reactions(p, ready, capacity, armed,
                crate::modal_ui::Rect(x, y, crate::game_hud::REACTION_PIPS_WIDTH.min(width), 21));
        }
        CustomIndicator::FutureFloors{used,maximum,current}=>{
            paint_full_future(p,used,maximum,current,crate::modal_ui::Rect(x,y,width,0));
        }
        CustomIndicator::Future(ready)=>{
            p.border(x,y,23,23,[174,142,241]);
            if ready {
                // Sample a two-turn spiral directly, avoiding font fallback glyphs.
                for step in 0..160 {
                    let t=step as f64/159.;
                    let angle=t*std::f64::consts::TAU*2.;
                    let radius=1.+7.*t;
                    let px=x+11+(radius*angle.cos()).round() as i32;
                    let py=y+11+(radius*angle.sin()).round() as i32;
                    p.rect(px,py,2,2,[192,168,255]);
                }
            }
        }
        CustomIndicator::RagelightCost(cost_bits)=>{
            p.rect(x,y,width,19,RAGELIGHT_FILL);
            p.border(x,y,width,19,RAGELIGHT_OUTLINE);
            centered(p,&ragelight_label(cost_bits),x,y+2,width,12,INK);
        }
        CustomIndicator::Rescue(ready)=>{
            if ready {p.rect(x,y,21,21,[59,150,255]);}
            p.border(x,y,21,21,[99,177,255]);
        }
        CustomIndicator::SurrenderShield{amount,active} => paint_dr(p,amount,Some(active),x,y,width,16),
        CustomIndicator::HardenedBloodDr(amount) => paint_dr(p,amount,None,x,y,width,16),
        CustomIndicator::NumberOfBlood(count) => paint_blood_phase(p,count,x,y,width,16),
        CustomIndicator::OverflowingSaves(count) => paint_blood_drop(p, count, x, y),
        CustomIndicator::Blood{count,progress}=>{
            paint_blood_drop(p, count, x, y);
            let bx=x+35;let bw=(width-35).max(12);
            p.rect(bx,y+5,bw,7,[49,28,39]);
            p.rect(bx,y+5,(bw as f64*(progress as f64/50.).clamp(0.,1.)).round()as i32,7,[221,65,100]);
            p.border(bx,y+5,bw,7,[165,76,98]);
            centered(p,&format!("{progress}/50"),bx,y+16,bw,10,INK);
        }
    }
}

/// Same detached counters as the full detail sheet in a single HUD row.
pub fn paint_compact(p:&mut Painter,value:CustomIndicator,r:crate::modal_ui::Rect) {
    let crate::modal_ui::Rect(x,y,w,h)=r;
    let (text,fill,border)=match value {
        CustomIndicator::Nightmares{count,until}=>{
            paint_nightmare_boxes(p,count,until,x,y,w,h);
            return;
        },
        CustomIndicator::Reactions { ready, capacity, armed } => {
            paint_reactions(p, ready, capacity, armed, r);
            return;
        },
        CustomIndicator::Rescue(ready)|CustomIndicator::Future(ready)=>(if ready{"Ready"}else{"Spent"}.into(),[40,64,105],[126,171,255]),
        CustomIndicator::RagelightCost(bits)=>(ragelight_label(bits),RAGELIGHT_FILL,RAGELIGHT_OUTLINE),
        CustomIndicator::FutureFloors{used,maximum,current}=>{
            paint_future_window(p,used,maximum,current,r);
            return;
        },
        CustomIndicator::SurrenderShield{amount,active}=>{paint_dr(p,amount,Some(active),x,y,w,h);return;},
        CustomIndicator::HardenedBloodDr(amount)=>{paint_dr(p,amount,None,x,y,w,h);return;},
        CustomIndicator::NumberOfBlood(count)=>{paint_blood_phase(p,count,x,y,w,h);return;},
        CustomIndicator::OverflowingSaves(n)|CustomIndicator::Blood{count:n,..}=>{
            // Retain the blood drop glyph; progress stays in the right slot.
            for dy in 0i32..11 {
                let dx=if dy<6{dy/2}else{(11-dy).min(4)};
                p.rect(x+5-dx,y+dy,2*dx+1,1,[218,51,86]);
            }
            let text=if let CustomIndicator::Blood{progress,..}=value{format!("{n} · {progress}")}else{n.to_string()};
            let text=p.fit_text_role(crate::typography_ui::Role::Primary,&text,w-13,8);
            p.text(&text,x+13,y+1,8,INK);
            return;
        },
    };
    p.rect(x,y,w,h,fill);
    p.border(x,y,w,h,border);
    let text=p.fit_text_role(crate::typography_ui::Role::Primary,&text,w-4,9);
    centered(p,&text,x,y+1,w,9,INK);
}

/// Keep the current floor in slot three, without inventing depths past the exit.
fn window_first(current:u32)->u32 { current.saturating_sub(2).max(1) }

fn used_on(used:u64,floor:u32)->bool { used & (1u64 << (floor-1)) != 0 }

fn floor_colors(used:bool,current:bool)->(crate::render::Rgb,crate::render::Rgb) {
    match (used,current) {
        (false,true) => ([242,205,121],[28,19,25]),
        (true,true) => ([98,43,66],[255,190,168]),
        (true,false) => ([53,35,63],[190,139,182]),
        (false,false) => ([35,29,47],[216,199,237]),
    }
}

pub(super) fn paint_future_window(p:&mut Painter,used:u64,maximum:u32,current:u32,r:crate::modal_ui::Rect) {
    let crate::modal_ui::Rect(x,y,w,h)=r;
    for i in 0..10 {
        let floor=window_first(current)+i;
        if floor>maximum { break; }
        let i=i as i32;
        let left=(i%5)*w/5;
        let right=(i%5+1)*w/5;
        let top=i/5*h/2;
        let bottom=(i/5+1)*h/2;
        let (fill,ink)=floor_colors(used_on(used,floor),floor==current);
        p.rect(x+left,y+top,right-left-1,bottom-top-1,fill);
        centered(p,&floor.to_string(),x+left,y+top-1,right-left-1,8,ink);
    }
}

pub(super) const FUTURE_DETAIL_ROW:i32=22;
pub(super) fn paint_full_future(p:&mut Painter,used:u64,maximum:u32,current:u32,r:crate::modal_ui::Rect) {
    let crate::modal_ui::Rect(x,y,w,_)=r;
    for floor in 1..=maximum {
        let i=floor as i32-1;
        let left=(i%10)*w/10;
        let right=(i%10+1)*w/10;
        let top=i/10*FUTURE_DETAIL_ROW;
        let spent=used_on(used,floor);
        let (fill,ink)=floor_colors(spent,floor==current);
        p.rect(x+left,y+top,right-left-3,FUTURE_DETAIL_ROW-3,fill);
        if spent {p.rect(x+left+4,y+top+15,(right-left-11).max(0),1,ink);}
        centered(p,&floor.to_string(),x+left,y+top+1,right-left-3,13,ink);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use corpse_core::Run;
    use crate::render::{RetainedGame,tile_damage::TilePlanner};
    const IDS:[&str;5]=["ursa-waking-nightmares","isheilah-quick-hand","isheilah-are-you-sure-about-that","pelian-you-shall-never-be-rid-of-me","lichor-overflowing"];
    fn room()->Run {
        let mut r:Run=serde_json::from_str(include_str!("../../../fixtures/avatar-room-v1.json")).unwrap();
        r.simulation_revision=52.0.into();r.player.abilities=IDS.iter().map(|s|s.to_string()).collect();
        r.player.active=vec![IDS[1].into(),IDS[2].into(),IDS[3].into()];
        r.player.conditions.clear();r.offers.clear();r.player.nightmares=3.0.into();r.player.reactions=2.0.into();
        r.player.blood=12.0.into();r.player.damage_bank=27.0.into();r.player.conditions.insert("nightmareAt".into(),r.tick+43.);
        r
    }
    fn save(p:&Painter,name:&str) {
        if let Ok(dir)=std::env::var("CORPSE_INDICATOR_REVIEW") {
            std::fs::create_dir_all(&dir).unwrap();
            let mut encoder=png::Encoder::new(std::fs::File::create(format!("{dir}/{name}.png")).unwrap(),p.width as u32,p.height as u32);
            encoder.set_color(png::ColorType::Rgba);encoder.set_depth(png::BitDepth::Eight);
            encoder.write_header().unwrap().write_image_data(&p.pixels).unwrap();
            // A detail capture of the same native frame, without resizing pixels.
            if p.width==1920 {
                let (x,y,w,h)=(1524usize,235usize,386usize,250usize);
                let mut pixels=Vec::with_capacity(w*h*4);
                for row in y..y+h {pixels.extend_from_slice(&p.pixels[(row*p.width+x)*4..(row*p.width+x+w)*4]);}
                let mut enc=png::Encoder::new(std::fs::File::create(format!("{dir}/{name}-detail.png")).unwrap(),w as u32,h as u32);
                enc.set_color(png::ColorType::Rgba);enc.set_depth(png::BitDepth::Eight);
                enc.write_header().unwrap().write_image_data(&pixels).unwrap();
            }

        }
    }
    #[test]
    fn custom_indicators_use_serialized_values_on_each_reaction_row() {
        let mut r=room();let before=r.clone();let v=crate::ability_ui::visible_abilities(&r);
        assert_eq!(v[0].name,"Nightmare");
        assert_eq!(v[0].id,IDS[0]);
        assert_eq!(v[0].indicator,Some(CustomIndicator::Nightmares{count:3,until:43}));
        let armed = Some(CustomIndicator::Reactions { ready: 2, capacity: 2, armed: true });
        assert_eq!(v[1].indicator, armed);
        assert_eq!(v[2].indicator, armed);
        assert_eq!(v[3].indicator,Some(CustomIndicator::Rescue(true)));
        assert_eq!(v[4].indicator,Some(CustomIndicator::Blood{count:12,progress:27}));assert!(r==before);
        r.player.abilities.swap(1,2);
        assert_eq!(crate::ability_ui::observe(&r,IDS[2]).indicator,armed);
        assert_eq!(crate::ability_ui::observe(&r,IDS[1]).indicator,armed);
        r.player.conditions.insert("pelianUsed".into(),1.);
        assert_eq!(crate::ability_ui::observe(&r,IDS[3]).indicator,Some(CustomIndicator::Rescue(false)));
        r.player.abilities.insert(0,"isheilah-missed-me".into());
        assert_eq!(crate::ability_ui::observe(&r,"isheilah-missed-me").indicator,None);
        r.simulation_revision = 51.0.into();
        assert_eq!(crate::ability_ui::observe(&r,"isheilah-missed-me").indicator,
            Some(CustomIndicator::Reactions { ready: 2, capacity: 3, armed: false }));
    }

    #[test]
    fn reaction_circles_share_pool_and_show_ready_disabled_and_spent_in_hud() {
        use crate::game_hud::{right_slot, divine_name_width, ABILITY_LABEL_SIZE};
        let mut r = room();
        r.status = "playing".into();
        r.player.abilities = vec![IDS[1].into(), IDS[2].into()];
        r.player.active = vec![IDS[1].into()];
        r.player.reactions = 1.0.into();
        let mut full = Painter::new();
        full.try_resize(1920, 1080).unwrap();
        full.set_responsive_canvas(true);
        let v = crate::observe::observe_with_profile(&r, &full.profile);
        full.game_at(&v, "", false, 0.);
        let pixel = |x, y| {
            let cell = full.logical_damage_rect(x, y, 1, 1).unwrap();
            let i = (cell.y as usize * full.width + cell.x as usize) * 4;
            [full.pixels[i], full.pixels[i + 1], full.pixels[i + 2]]
        };
        for (id, filled_color, armed) in [(IDS[1], REACTION_GREEN, true), (IDS[2], REACTION_ORANGE, false)] {
            let i = v.abilities.iter().position(|a| a.id == id).unwrap();
            let ability = &v.abilities[i];
            assert_eq!(ability.indicator, Some(CustomIndicator::Reactions { ready: 1, capacity: 2, armed }));
            let row = full.game_ability_rect(i);
            assert!(resource_ui::text_width(&full, &ability.name, ABILITY_LABEL_SIZE)
                <= divine_name_width(ability, row.2));
            let slot = right_slot(row);
            let right = slot.0 + slot.2;
            let y = slot.1 + slot.3 / 2;
            assert_eq!(pixel(right - 5 - REACTION_SPACING, y), filled_color);
            assert_eq!(pixel(right - 5 - 3, y), REACTION_ORANGE);
            assert_ne!(pixel(right - 5, y), REACTION_ORANGE);
        }
        save(&full, "reaction-circles");
    }

    #[test]
    fn compact_nightmare_boxes_and_cogworks_full_reserve_fit() {
        use crate::game_hud::{COGWORKS_RESERVE_WIDTH,nightmare_box_width,nightmare_extra_width};
        let mut p=Painter::new();
        assert_eq!(resource_ui::fit_value(&p,"10/10",6,COGWORKS_RESERVE_WIDTH-6).0,"10/10");
        let count=1000;
        let until=100;
        let indicator=CustomIndicator::Nightmares{count,until};
        let width=48+nightmare_extra_width(Some(indicator));
        let count_w=nightmare_box_width(count,2);
        let timer_w=nightmare_box_width(until,3);
        assert_eq!(width,count_w+3+timer_w);
        assert!(resource_ui::text_width(&p,&count.to_string(),8)<=count_w-6);
        assert!(resource_ui::text_width(&p,&until.to_string(),8)<=timer_w-6);
        p.clear([24,32,40]);
        paint_compact(&mut p,indicator,crate::modal_ui::Rect(10,10,width,13));
        let pixel=|x,y|{let i=(y*p.width+x)*4;&p.pixels[i..i+3]};
        assert_eq!(pixel(11,11),[0,0,0]);
        assert_eq!(pixel(10+count_w as usize+4,11),[32,139,72]);
        assert_eq!(pixel(10+count_w as usize+1,11),[24,32,40]);
    }

    #[test]
    fn overflowing_uses_the_classic_drop_without_the_legacy_progress_bar() {
        let (mut current, mut legacy) = (Painter::new(), Painter::new());
        let untouched = current.pixels.clone();
        for (p, indicator) in [
            (&mut current, CustomIndicator::OverflowingSaves(3)),
            (&mut legacy, CustomIndicator::Blood { count: 3, progress: 27 }),
        ] {
            paint(p, indicator, 0, 0, 80);
        }
        for y in 0..30 {
            let row = y * current.width * 4;
            let drop = row..row + 29 * 4;
            assert_eq!(&current.pixels[drop.clone()], &legacy.pixels[drop]);
            let beside_drop = row + 29 * 4..row + 80 * 4;
            assert_eq!(&current.pixels[beside_drop.clone()], &untouched[beside_drop]);
        }
        assert_ne!(&current.pixels[..29 * 4], &untouched[..29 * 4]);
        let mut empty = Painter::new();
        paint(&mut empty, CustomIndicator::OverflowingSaves(0), 0, 0, 80);
        assert!(empty.pixels != current.pixels);
    }

    #[test]
    fn number_of_blood_white_until_fifth_then_red_and_captures_native_hud() {
        let id="lichor-the-number-of-blood";
        let mut r=corpse_core::startup::create_avatar_run_rooms_first_native("blizzard-render-review").unwrap();
        r.player.abilities.insert(0,id.into());
        let original_tick=r.tick;
        let mut full=Painter::new();
        full.try_resize(1920,1080).unwrap();full.set_responsive_canvas(true);
        let mut views=Vec::new();
        let mut retained=RetainedGame::default();
        let mut retained_p=Painter::new();retained_p.try_resize(1920,1080).unwrap();retained_p.set_responsive_canvas(true);
        for (phase,fill) in [(1,BLOOD_PHASE_WHITE),(4,BLOOD_PHASE_WHITE),(5,BLOOD_PHASE_RED)] {
            r.tick=original_tick-original_tick.rem_euclid(5.)+f64::from(phase-1);
            let view=crate::observe::observe_with_profile(&r,&full.profile);
            let index=view.abilities.iter().position(|a|a.id==id).unwrap();
            let row=&view.abilities[index];
            assert_eq!(row.indicator,Some(CustomIndicator::NumberOfBlood(phase)));
            use crate::game_hud::{divine_name_width,right_slot,BLOOD_PHASE_BADGE_WIDTH,ABILITY_LABEL_SIZE};
            use crate::modal_ui::Rect;
            let tracks=full.hud_tracks();
            let bounds=tracks.divine_rows().row(index);
            assert!(resource_ui::text_width(&full,&row.name,ABILITY_LABEL_SIZE)<=divine_name_width(row,bounds.2));
            let Rect(x,y,w,h)=right_slot(bounds);
            let bx=x+w-BLOOD_PHASE_BADGE_WIDTH;
            full.game_at(&view,"",false,0.);
            retained.update(&mut retained_p,&view,"",0.,true,false).unwrap();
            assert_eq!(full.pixels,retained_p.pixels,"retained phase {phase}");
            let target=full.logical_damage_rect(bx+2,y+2,1,1).unwrap();
            let at=(target.y as usize*full.width+target.x as usize)*4;
            assert_eq!(full.pixels[at..at+3],fill,"HUD phase {phase}");
            if phase>=4 {
                save(&full,&format!("number-of-blood-{phase}"));
                let cut=full.logical_damage_rect(bounds.0,bounds.1-3,bounds.2,bounds.3+6).unwrap();
                let mut crop=Vec::new();
                for yy in cut.y..cut.y+cut.h {
                    let start=(yy as usize*full.width+cut.x as usize)*4;
                    crop.extend_from_slice(&full.pixels[start..start+cut.w as usize*4]);
                }
                views.push((cut.w as u32,cut.h as u32,crop));
            }
        }
        if let Ok(dir)=std::env::var("CORPSE_INDICATOR_REVIEW") {
            let (w,h,_)=&views[0];
            let mut pixels=views[0].2.clone();
            pixels.extend(std::iter::repeat_n([14,10,18,255],*w as usize*6).flatten());
            pixels.extend_from_slice(&views[1].2);
            let file=std::fs::File::create(format!("{dir}/number-of-blood-comparison.png")).unwrap();
            let mut enc=png::Encoder::new(file,*w,*h*2+6);
            enc.set_color(png::ColorType::Rgba);enc.set_depth(png::BitDepth::Eight);
            enc.write_header().unwrap().write_image_data(&pixels).unwrap();
        }
    }

    #[test]
    fn custom_indicators_native_captures_and_incremental_repaint() {
        for(w,h)in[(1280,800),(1920,1080),(960,1200)] {
            let mut r=room();let mut old=crate::observe::observe(&r);
            let(mut full,mut retained_p,mut tile)=(Painter::new(),Painter::new(),Painter::new());
            for p in [&mut full,&mut retained_p,&mut tile]{p.try_resize(w,h).unwrap();p.set_responsive_canvas(true);}
            let mut retained=RetainedGame::default();let mut plan=TilePlanner::default();
            for step in 0..5 {
                if step==1 {r.player.nightmares=0.0.into();r.player.reactions=0.0.into();r.player.blood=0.0.into();r.player.damage_bank=0.0.into();r.player.conditions.insert("pelianUsed".into(),1.);r.player.active.clear();}
                if step==2 {r.player.nightmares=1.0.into();r.player.reactions=1.0.into();r.player.blood=55.0.into();r.player.damage_bank=49.0.into();r.player.conditions.remove("pelianUsed");r.player.conditions.insert("nightmareAt".into(),r.tick+1.);}
                if step==3 {r.balance_rules_from=0usize.into();r.player.conditions.insert("overflowingSaves".into(),0.);}
                if step==4 {corpse_core::divine_rescues::refill_on_level_up(&mut r);}
                let v=crate::observe::observe(&r);full.game_at(&v,"",false,0.);
                retained.update(&mut retained_p,&v,"",0.,true,false).unwrap();
                plan.replace_view(if step==0{None}else{Some(&old)},&v,&tile);plan.finish_damage(&mut tile);plan.paint_base(&mut tile,&v,"",0.);tile.tile_clip_enabled=false;plan.clear_frame();
                assert!(retained_p.pixels==full.pixels,"retained {w}x{h} {step}");assert!(tile.pixels==full.pixels,"tile {w}x{h} {step}");
                save(&full,&format!("custom-indicators-{step}-{w}x{h}"));old=v;
            }
        }
    }
}

#[cfg(test)]
mod future_indicator_tests {
    use super::*;
    #[test]
    fn future_box_spiral_tracks_snapshot_without_mutation() {
        let id="morae-see-the-future";
        let mut r:corpse_core::Run=serde_json::from_str(include_str!("../../../fixtures/avatar-room-v1.json")).unwrap();
        r.simulation_revision=52.0.into();r.future_floor_rules_from=corpse_core::Field::Null;r.player.abilities=vec![id.into()];r.offers.clear();r.future=None;
        corpse_core::revision50_ability_energy::acquire_for_revision(&mut r.player,&[id.into()],52.).unwrap();
        let before=r.clone();
        let row=crate::ability_ui::observe(&r,id);
        assert_eq!(row.indicator,Some(CustomIndicator::Future(false)));assert_eq!(row.reserve,None);
        assert!(!row.cost.contains("Reserve"));assert!(!row.state.contains("Unavailable"));assert_eq!(r,before);
        r.future=Some(corpse_core::future_anchor::FutureAnchor::from_text(corpse_core::storage::serialize(&r).unwrap()));
        assert_eq!(crate::ability_ui::observe(&r,id).indicator,Some(CustomIndicator::Future(true)));
        let mut empty=Painter::new();empty.try_resize(1280,800).unwrap();empty.set_responsive_canvas(true);
        paint(&mut empty,CustomIndicator::Future(false),4,4,25);
        let mut full=Painter::new();full.try_resize(1280,800).unwrap();full.set_responsive_canvas(true);
        paint(&mut full,CustomIndicator::Future(true),4,4,25);
        assert_ne!(empty.pixels,full.pixels);
        for y in 0..800 { for x in 0..1280 {if !(5..26).contains(&x)||!(5..26).contains(&y) {let i=(y*1280+x)*4;assert_eq!(&empty.pixels[i..i+4],&full.pixels[i..i+4]);}}}
    }
}

#[cfg(test)]
mod floor_future_tests {
    use super::*;
    use corpse_core::{Run,future_floor};
    #[test]
    fn rolling_window_keeps_the_current_floor_third_after_floor_two() {
        assert_eq!((window_first(1),window_first(2)),(1,1));
        for depth in 3..=40 {
            assert_eq!(depth-window_first(depth),2);
        }
        let mut p=Painter::new();
        let origin=crate::modal_ui::Rect(10,10,86,20);
        paint_future_window(&mut p,1u64<<39,40,40,origin);
        let pixel=|x:usize,y:usize| {let i=(y*p.width+x)*4;&p.pixels[i..i+3]};
        assert_eq!(pixel(44,10),[98,43,66]); // 40 is in column three.
        assert_ne!(pixel(62,10),[35,29,47]); // No phantom floor 41.
    }

    #[test]
    fn future_tracker_keeps_the_fortieth_floor() {
        let mut r:Run=serde_json::from_str(include_str!("../../../fixtures/avatar-room-v1.json")).unwrap();
        r.simulation_revision=52.0.into();
        r.fast_mode=true.into();
        r.compressed_depths=true.into();
        r.future_floor_rules_from=0usize.into();
        r.apollyon_route_birth=true.into();
        r.future_floor=Some(future_floor::State{depth:r.depth,anchor:None,used_floors:vec![1.,40.]});
        let row=crate::ability_ui::observe(&r,future_floor::ID);
        assert_eq!(row.indicator,Some(CustomIndicator::FutureFloors{used:1|(1<<39),maximum:40,current:r.depth as u32}));
    }

    #[test]
    fn floor_future_native_tracker_screenshots() {
        let mut r:Run=serde_json::from_str(include_str!("../../../fixtures/avatar-room-v1.json")).unwrap();
        r.simulation_revision=52.0.into();r.future_floor_rules_from=0usize.into();r.fast_mode=true.into();r.compressed_depths=true.into();
        r.player.abilities=vec!["morae-fortune-teller".into(),future_floor::ID.into(),"morae-all-seeing-eyes".into()];
        r.offers.clear();r.player.conditions.clear();r.player.active.clear();
        r.future_floor=Some(future_floor::State{depth:r.depth,anchor:None,used_floors:vec![5.,11.,15.]});
        let before=r.clone();let row=crate::ability_ui::observe(&r,future_floor::ID);
        assert!(row.active);assert_eq!(row.reserve,None);assert!(row.cost.is_empty());
        assert_eq!(row.description,crate::ability_ui::FUTURE_FLOOR_DESCRIPTION);
        assert_eq!(row.indicator,Some(CustomIndicator::FutureFloors{used:(1<<2)|(1<<5)|(1<<7),maximum:20,current:corpse_core::fast_mode::display_depth(&r,r.depth) as u32}));
        assert_eq!(r,before);
        for (width,height) in [(1920,1080),(1280,800),(960,1200)] {
            for spent in [false,true] {
                if spent {r.future_floor.as_mut().unwrap().used_floors.push(r.depth);}
                let mut p=Painter::new();p.try_resize(width,height).unwrap();p.set_responsive_canvas(true);
                let view=crate::observe::observe(&r);p.game_at(&view,"",false,0.);
                let ready=crate::ability_ui::observe(&r,future_floor::ID);assert_eq!(ready.active,!spent);
                if let Ok(dir)=std::env::var("CORPSE_FUTURE_REVIEW") {
                    std::fs::create_dir_all(&dir).unwrap();
                    let mut enc=png::Encoder::new(std::fs::File::create(format!("{dir}/futuresight-{}-{width}x{height}.png",if spent{"used"}else{"ready"})).unwrap(),width as u32,height as u32);
                    enc.set_color(png::ColorType::Rgba);enc.set_depth(png::BitDepth::Eight);enc.write_header().unwrap().write_image_data(&p.pixels).unwrap();
                    if width==1920 {
                        let(x,y,w,h)=(1530usize,235usize,380usize,150usize);
                        let mut detail=Vec::with_capacity(w*h*4);
                        for row in y..y+h {detail.extend_from_slice(&p.pixels[(row*width+x)*4..(row*width+x+w)*4]);}
                        let mut enc=png::Encoder::new(std::fs::File::create(format!("{dir}/futuresight-{}-detail.png",if spent{"used"}else{"ready"})).unwrap(),w as u32,h as u32);
                        enc.set_color(png::ColorType::Rgba);enc.set_depth(png::BitDepth::Eight);enc.write_header().unwrap().write_image_data(&detail).unwrap();
                    }
                }
                if spent {r.future_floor.as_mut().unwrap().used_floors.retain(|d|*d!=r.depth);}
            }
        }
    }
}

#[cfg(test)]
mod ragelight_tests {
    use super::*;
    use crate::render::{RetainedGame,tile_damage::TilePlanner};

    #[test]
    fn ragelight_red_cost_box_and_reserve_render_without_a_toggle_at_each_size() {
        use corpse_core::{Run, divine_rescues::{self, RAGE}};
        for (w,h) in [(960,1200),(1280,800),(1920,1080)] {
            let mut r:Run=serde_json::from_str(include_str!("../../../fixtures/avatar-room-v1.json")).unwrap();
            r.simulation_revision=52.0.into();
            r.player.abilities=vec![RAGE.into()];
            // Even stale selection and old enabled bits cannot bring back its toggle.
            r.player.active=vec![RAGE.into()];
            r.player.conditions.shift_remove("rageCost");
            corpse_core::revision50_ability_energy::reconcile_acquired(&mut r).unwrap();
            let (mut full,mut retained_p,mut tile)=(Painter::new(),Painter::new(),Painter::new());
            for p in [&mut full,&mut retained_p,&mut tile] {p.try_resize(w,h).unwrap();p.set_responsive_canvas(true);}
            let mut retained=RetainedGame::default();
            let mut plan=TilePlanner::default();
            let mut old=None;
            let mut zero_pixels=None;
            for expected in [0.0f64,1.,2.,0.] {
                if expected==0. && old.is_some() {
                    r.exp=corpse_core::progression::level_up_cost(&r);
                    corpse_core::progression::level_up(&mut r);
                    r.offers.clear();
                }
                r.player.hp=1.;
                let mut v=crate::observe::observe(&r);
                v.selected_ability=Some(RAGE.into());
                let cost=v.abilities[0].indicator.unwrap();
                assert_eq!(cost,CustomIndicator::RagelightCost(expected.to_bits()));
                assert!(v.abilities[0].reserve.is_some());
                full.game_at(&v,"",false,0.);
                retained.update(&mut retained_p,&v,"",0.,true,false).unwrap();
                plan.replace_view(old.as_ref(),&v,&tile);plan.finish_damage(&mut tile);
                plan.paint_base(&mut tile,&v,"",0.);tile.tile_clip_enabled=false;plan.clear_frame();
                assert_eq!(full.pixels,retained_p.pixels);
                assert_eq!(full.pixels,tile.pixels);

                let row=full.game_ability_rect(0);
                let crate::modal_ui::Rect(bar_x,y,_,h)=crate::game_hud::right_slot(row);
                let (box_x,box_w)=(bar_x-28,26);
                let row_color=|x:i32,y:i32| {
                    let at=(full.native_y(y as f64)as usize*full.width+full.native_x(x as f64)as usize)*4;
                    &full.pixels[at..at+3]
                };
                assert_eq!(row_color(box_x+2,y+2),RAGELIGHT_FILL);
                assert_eq!(row_color(bar_x+2,y+2),super::super::game_color(&full.profile,"ui.colors.energy"));
                for dy in 0..h {for dx in 4..row.2-4 {
                    assert!(![[100,255,114],[255,155,56],[142,142,158]].iter()
                        .any(|rgb|row_color(row.0+dx,y+dy)==rgb));
                }}
                let glyph:Vec<_>=(1..h-1).flat_map(|dy|(3..box_w-3).map(move |dx|(dx,dy)))
                    .map(|(dx,dy)|row_color(box_x+dx,y+dy)!=RAGELIGHT_FILL).collect();
                if let Some(zero)=&zero_pixels {assert_eq!(&glyph==zero,expected==0.);}
                else {zero_pixels=Some(glyph);}
                old=Some(v);
                let player=r.player.id;
                r.player.hp=0.;
                assert!(divine_rescues::try_rescue(&mut r,player,false));
            }
        }
    }
}

#[cfg(test)]
mod current_dr_review {
    use super::*;
    use crate::ability_ui::{self, BLEED_THEM_COPY, NEVER_SURRENDER_DR};
    const NEVER:&str="pelian-never-surrender";
    const HARDENED:&str="lichor-hardened-blood";
    #[test]
    fn current_dr_review_indicators_and_levelup_text_agree() {
        let mut r:corpse_core::Run=serde_json::from_str(include_str!("../../../fixtures/avatar-room-v1.json")).unwrap();
        r.simulation_revision=52.0.into();
        r.blood_dr_rules_from=0usize.into();
        r.player.abilities=[NEVER,HARDENED,"lichor-bleed-them","kative-clay-army"].into_iter().map(str::to_owned).collect();
        r.player.active=vec![NEVER.into()];
        r.player.stats.defense=0.;
        r.player.stats.max_hp=corpse_core::Field::Missing;
        r.player.base_max_hp=173f64.into();
        r.player.max_hp=173.;
        r.player.hp=116.;
        r.player.conditions.clear();
        r.offers.clear();
        corpse_core::revision50_ability_energy::reconcile_acquired(&mut r).unwrap();
        let view=crate::observe::observe(&r);
        let never=view.abilities.iter().position(|a|a.id==NEVER).unwrap();
        let hard=view.abilities.iter().position(|a|a.id==HARDENED).unwrap();
        assert_eq!(view.abilities[never].indicator,Some(CustomIndicator::SurrenderShield{amount:28,active:true}));
        assert_eq!(view.abilities[hard].indicator,Some(CustomIndicator::HardenedBloodDr(5)));
        assert_eq!(ability_ui::observe_detail(&r,NEVER).description,NEVER_SURRENDER_DR);
        assert_eq!(ability_ui::observe_detail(&r,"lichor-bleed-them").description,BLEED_THEM_COPY);
        assert_eq!(ability_ui::observe_detail(&r,"kative-clay-army").description,"When activated, spend 20 energy and move one tile. Where you were standing becomes a Clay Soldier which will attack anyone who is adjacent to it at the end of a turn with your damage and accuracy.");
        for (w,h) in [(1920,1080),(1280,800),(960,1200)] {
            let mut p=Painter::new();
            p.try_resize(w,h).unwrap();
            p.set_responsive_canvas(true);
            p.game_at(&view,"",false,0.);
            let nr=p.game_ability_rect(never);
            let hr=p.game_ability_rect(hard);
            let meter=crate::game_hud::right_slot(nr);
            let width=meter.2-crate::game_hud::DR_SHIELD_METER_INSET;
            let inset=crate::game_hud::DR_SHIELD_VALUE_INSET;
            for value in ["0/10","8/10","10/10"] {
                assert_eq!(resource_ui::fit_value(&p,value,inset,width-inset).0,value);
            }
            for (b,rgb) in [(nr,DR_ACTIVE),(hr,HARDENED_EDGE)]{
                let logical=p.logical_damage_rect(b.0,b.1,b.2,b.3).unwrap();
                assert!((logical.y..logical.bottom()).any(|y|(logical.x..logical.right()).any(|x|{
                    let i=(y as usize*p.width+x as usize)*4;
                    p.pixels[i..i+3]==rgb
                })),"badge colors missing from native ability row");
            }
            if w==1920 {
                let a=&view.abilities[never];
                let room=crate::game_hud::divine_name_width(a,p.hud_tracks().divine.2);
                assert_eq!(p.fit_text_role(crate::typography_ui::Role::Primary,&a.name,room,crate::game_hud::ABILITY_LABEL_SIZE),a.name);
                if let Ok(dir)=std::env::var("CORPSE_DR_CAPTURE") {
                    std::fs::create_dir_all(&dir).unwrap();
                    let write=|name:&str,w:usize,h:usize,data:&[u8]|{
                        let mut e=png::Encoder::new(std::fs::File::create(format!("{dir}/{name}.png")).unwrap(),w as u32,h as u32);
                        e.set_color(png::ColorType::Rgba);e.set_depth(png::BitDepth::Eight);
                        e.write_header().unwrap().write_image_data(data).unwrap();
                    };
                    write("DR indicators - game",w,h,&p.pixels);
                    let logical=p.logical_damage_rect(nr.0,nr.1,nr.2,nr.3+hr.3).unwrap();
                    let x=logical.x.saturating_sub(8);let y=logical.y.saturating_sub(8);
                    let right=(logical.right()+8).min(w);
                    let bottom=(logical.bottom()+8).min(h);
                    let mut crop=Vec::new();
                    for yy in y..bottom{crop.extend_from_slice(&p.pixels[(yy*w+x)*4..(yy*w+right)*4]);}
                    write("DR indicators - detail",right-x,bottom-y,&crop);
                }
            }
        }
        r.offers=["kative-clay-army","lichor-bleed-them",NEVER,HARDENED,"anavani-shine"].into_iter().map(str::to_owned).collect();
        for offer in crate::observe::observe(&r).offers {
            assert_eq!(offer.description,ability_ui::observe_detail(&r,&offer.id).description);
        }
    }
}
