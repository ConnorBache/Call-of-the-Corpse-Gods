//! In-run HUD geometry and pack shortcuts. Draw, hit tests and damage share the tracks.
use crate::{modal_ui::Rect, render::{Painter, View, INK, MUTED, GOLD, game_color, resource_ui}};
use corpse_core::{Item, Run};

pub const HEARTS: usize = 18;
pub const POTIONS: usize = 19;
pub const RAIL_WIDTH: i32 = 166;
pub const HEADER: i32 = 82;
pub const FOOTER: i32 = 116;
pub const MAP_TILE: (i32, i32) = (12,18);
pub const DIVINE_SLOTS: usize = 15;
pub const ITEM_SLOTS: usize = 15; // ten amulets, their count, bow, Dreamwalk, Masque, Borge shard
pub const ABILITY_INSET: i32 = 3;
const MIN_ABILITY_ROW: i32 = 18;
pub const DENSE_LABEL_SIZE: u16 = crate::typography_ui::GAME_UI_SMALL_TEXT_SIZE;
pub const YELLOW: [u8;3] = [255,218,74];
pub const RAIL_INSET: i32 = 8;
pub const STATUS_SLOTS: usize = 4;
pub const NAV: [(usize, &str); 3] = [(7, "Bestiary"), (crate::help_ui::ACTION, "?"), (9, "Main Menu")];
const NAV_WIDTH: i32 = 168;
const DEPTH_WIDTH: i32 = 80;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PackHud {
    pub hearts: u32,
    pub potions: u32,
    pub heart_capacity: Option<u32>,
    pub potion_capacity: Option<u32>,
    pub items: Vec<ItemAction>,
    pub targeting_amulet: Option<f64>,
    pub rings: Vec<String>,
    pub shards: u32,
    pub ring_capacity: Option<u32>,
    pub pearl_in_rings: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ItemAction {
    pub source: QuickSource,
    pub label: String,
    pub amulet: bool,
    pub arrows: Option<u32>,
    pub reserve: Option<(f64,f64)>,
    pub tier: Option<u8>,
    pub hint: Option<String>,
}

#[derive(Clone,Copy,Debug,PartialEq)]
pub enum QuickSource { Item(f64), Dreamwalk, AmuletCount }
pub fn activate_quick(run:&Run,source:QuickSource)->crate::pack::PackAction {
    match source {
        QuickSource::AmuletCount=>crate::pack::PackAction::None,
        QuickSource::Item(id)=>crate::pack::quick_item_action(run,id),
        QuickSource::Dreamwalk=>{
            use corpse_core::dreamwalking as dream;
            let id=if dream::unlocked(run){dream::DREAMWALK_ID}else if dream::active(run){dream::WAKE_UP_ID}else{
                return crate::pack::PackAction::Notice("Dreamwalk is not available.".into());
            };
            crate::pack::PackAction::Command(corpse_core::Command::Ability{id:id.into(),
                target:corpse_core::Field::Missing,x:corpse_core::Field::Missing,y:corpse_core::Field::Missing})
        },
    }
}
pub fn is_quick_item(run: &Run, i: &Item) -> bool {
    corpse_core::projectiles::is_bow(i) || corpse_core::ahvamitt::is_mask(i) || (corpse_core::borge::is_shard(i) && run.simulation_revision.value_or(29.)>=50.)
        || (run.simulation_revision.value_or(29.) >= 50.
            && corpse_core::revision50_amulet_effects::is_amulet(i)
            && !corpse_core::revision52_amulet_tiers::retired(run,i))
}

/// O(I+B) time and O(I) detached labels for I inventory entries and B abilities.
pub fn in_rings(run: &Run, item: &Item) -> bool {
    (item.kind == "ring" && corpse_core::revision50_inventory::active(run,item))
        || (corpse_core::apollyon::current(run) && corpse_core::apollyon::is_pearl(item))
}
pub fn observe(run: &Run) -> PackHud {
    let mut out = PackHud::default();
    // Older replays have one shared capacity, not separate heart and potion limits.
    if corpse_core::revision50_inventory::enabled(run) {
        let capacity = corpse_core::revision50_inventory::capacity(run);
        out.heart_capacity = Some(capacity.hearts as u32);
        out.ring_capacity = Some(capacity.rings as u32);
        out.potion_capacity = (!corpse_core::combat_pack_rules::current(run)).then_some(capacity.potions as u32);
    }
    let mut arrows = 0.;
    for i in &run.inventory {
        let n = corpse_core::inventory::quantity(i) as u32;
        match i.kind.as_str() {
            "heart" => out.hearts = out.hearts.saturating_add(n),
            "potion" => out.potions = out.potions.saturating_add(n),
            _ if in_rings(run,i) => {
                out.rings.push(crate::pack::ground_name(run,i));
                out.pearl_in_rings |= corpse_core::apollyon::is_pearl(i);
            }
            _ if corpse_core::phantasmii_generation::is_shard(i) => out.shards = out.shards.saturating_add(n),
            _ => {}
        }
        if corpse_core::inventory::is_arrow(i) { arrows += n as f64; }
    }
    let revision=run.simulation_revision.value_or(29.);
    if revision>=34. {
        if let Some(mask)=run.inventory.iter().find(|i|corpse_core::ahvamitt::is_mask(i)) {
            let cooldown=corpse_core::ahvamitt::cooldown(run);
            out.items.push(ItemAction{source:QuickSource::Item(mask.id),label:corpse_core::ahvamitt::MASQUE_NAME.into(),
                amulet:false,arrows:None,reserve:None,tier:None,hint:Some(if cooldown==0{"Ready".into()}else{format!("{cooldown} turns")})});
        }
    }
    for i in run.inventory.iter().filter(|i| corpse_core::borge::is_shard(i) && is_quick_item(run,i)) {
        out.items.push(ItemAction{source:QuickSource::Item(i.id),label:crate::pack::ground_name(run,i),
            amulet:false,arrows:None,reserve:None,tier:None,hint:Some("Throw".into())});
    }
    if corpse_core::dreamwalking::unlocked(run)||corpse_core::dreamwalking::active(run) {
        let active=corpse_core::dreamwalking::active(run);
        out.items.push(ItemAction{source:QuickSource::Dreamwalk,label:if active&&!corpse_core::dreamwalking::unlocked(run){"Wake Up".into()}else{"Dreamwalk".into()},
            amulet:false,arrows:None,reserve:None,tier:None,hint:Some(if active{"ON"}else{"OFF"}.into())});
    }
    for bow in [true,false] {
        if !bow && corpse_core::revision50_inventory::enabled(run) {
            let count = run.inventory.iter().filter(|i| i.kind == "amulet")
                .map(|i|corpse_core::revision50_inventory::units(i) as u32).sum::<u32>();
            let max = corpse_core::revision50_inventory::capacity(run).amulets as u32;
            out.items.push(ItemAction {source:QuickSource::AmuletCount,
                label:format!("{count}/{max} Amulets"),amulet:false,arrows:None,
                reserve:None,tier:None,hint:None});
        }
        for i in run.inventory.iter().filter(|i| corpse_core::projectiles::is_bow(i)==bow && is_quick_item(run,i)
            &&!corpse_core::ahvamitt::is_mask(i)&&!corpse_core::borge::is_shard(i)) {
            let label=if bow {
                if i.ranged_weapon.as_ref().is_some_and(|k|k=="composite-bow") {"Composite Bow".into()} else {"Bow".into()}
            } else {
                crate::pack::amulet_base(i).unwrap_or_else(||crate::pack::ground_name(run,i))
            };
            let tier=if bow {None} else {crate::pack::floor_panel_amulet_tier(run,i)};
            out.items.push(ItemAction{source:QuickSource::Item(i.id),label,amulet:!bow,arrows:bow.then_some(arrows as u32),
                reserve:resource_ui::amulet_reserve_with_policy(i,revision,corpse_core::revision52_amulet_tiers::alternating(run)),tier,
                hint:None});
        }
    }
    out
}

/// Constant-time tracks: exact reference cuts plus extra horizontal space for the map.
#[derive(Clone, Copy)]
pub struct Tracks {
    pub chronicle: Rect,
    pub resources: Rect,
    pub status: Rect,
    pub depth: Rect,
    pub nav: Rect,
    pub inspector: Rect,
    pub stats: Rect,
    pub gods: Rect,
    pub rings: Rect,
    pub hearts: Rect,
    pub potions: Rect,
    pub divine: Rect,
    pub items: Rect,
}
impl Tracks {
    pub fn resolve(p: &Painter) -> Self {
        let frame=p.frame();
        let map=frame.map;
        let rail=p.logical_width()-frame.sidebar;
        let h=p.logical_height();
        let header=map.1;
        let foot=map.1+map.3;
        let width=p.logical_width();
        // The player bars begin at column 87.5 of the reference grid, before the side rails.
        let resources_x=map.2-248;
        let depth_x=resources_x-DEPTH_WIDTH;
        let cut=depth_x-NAV_WIDTH;
        let stats_width=192;
        let supply=126;
        let stats_x=map.2-stats_width-2*supply;
        let footer_height=h-foot;
        let footer_split=foot+(footer_height*43)/100;
        let usable=(h-header-4*ABILITY_INSET).max(0);
        let split=header+2*ABILITY_INSET+usable*DIVINE_SLOTS as i32/(DIVINE_SLOTS+ITEM_SLOTS) as i32;
        let gods_width=264.min(stats_x);
        Self {
            chronicle:Rect(0,0,cut,header),
            resources:Rect(resources_x,0,width-resources_x,header),
            status:Rect(resources_x+10,29,width-resources_x-20,21),
            nav:Rect(cut,0,NAV_WIDTH,header),
            depth:Rect(depth_x,0,DEPTH_WIDTH,header),
            inspector:Rect(0,foot,stats_x,footer_split-foot),
            gods:Rect(0,footer_split,gods_width,h-footer_split),
            stats:Rect(stats_x,foot,stats_width,footer_split-foot),
            rings:Rect(gods_width,footer_split,stats_x+stats_width-gods_width,h-footer_split),
            hearts:Rect(map.2-2*supply+4,foot+4,supply-8,footer_height-8),
            potions:Rect(map.2-supply+4,foot+4,supply-8,footer_height-8),
            divine:Rect(frame.sidebar,header,rail,split-header),
            items:Rect(frame.sidebar,split,rail,h-split),
        }
    }
    pub fn button(self,slot:usize)->Rect {
        let Rect(x,y,w,h)=self.nav;
        let split=(h+4)/2;
        match slot {
            2=>Rect(x+5,y+5,w-10,split-6),
            1=>Rect(x+5,y+split+3,w/2-7,h-split-8),
            _=>Rect(x+w/2+2,y+split+3,w/2-7,h-split-8),
        }
    }
    pub fn vital(self, slot: usize) -> Rect {
        let r = self.resources;
        let w = (r.2 - 28) / 2;
        Rect(r.0 + 10 + slot as i32 * (w + 8), r.1 + 4, w, 23)
    }
    pub fn divine_rows(self)->RailRows {RailRows::new(self.divine,DIVINE_SLOTS)}
    pub fn item_geometry(self)->RailRows {RailRows::new(self.items,ITEM_SLOTS)}
    pub fn item_rows(self)->usize {self.item_geometry().count}
    pub fn item_at(self,x:i32,y:i32,offset:usize,count:usize)->Option<usize> {
        let i=offset+self.item_geometry().index(x,y)?;
        (i<count).then_some(i)
    }
    pub fn item_action_at(self,x:i32,y:i32,offset:usize,pack:&PackHud)->Option<usize> {
        let i=self.item_at(x,y,offset,pack.items.len())?;
        (pack.items[i].source!=QuickSource::AmuletCount).then_some(i)
    }
}
/// Shared O(1) geometry for paint and hit tests. Distribution by cumulative
/// edges gives each leftover pixel to a row instead of leaving a bottom gap.
#[derive(Clone,Copy)]
pub struct RailRows {
    pub area:Rect,
    pub count:usize,
}
impl RailRows {
    fn new(r:Rect,max:usize)->Self {
        let height=(r.3-2*ABILITY_INSET).max(0);
        Self{area:Rect(r.0+4,r.1+ABILITY_INSET,(r.2-8).max(0),height),
            count:max.min((height/MIN_ABILITY_ROW) as usize)}
    }
    pub fn row(self,i:usize)->Rect {
        let Rect(x,y,w,h)=self.area;
        let n=self.count.max(1) as i32;
        let top=h*i as i32/n;
        Rect(x,y+top,w,h*(i as i32+1)/n-top)
    }
    pub fn index(self,x:i32,y:i32)->Option<usize> {
        if self.count==0 || !self.area.contains(x,y){return None;}
        Some((((y-self.area.1+1)*self.count as i32-1)/self.area.3) as usize)
    }
}
pub fn panel(p:&mut Painter, r:Rect) {
    if !p.intersects_damage(r.0,r.1,r.2,r.3){return}
    p.rect(r.0,r.1,r.2,r.3,[14,13,22]);
    p.border(r.0,r.1,r.2,r.3,[70,63,81]);
}
pub fn paint_hover_focus(p:&mut Painter,r:Rect) {
    p.rect(r.0,r.1,r.2,r.3,[39,44,61]);
    p.border(r.0,r.1,r.2,r.3,[174,158,107]);
}
pub fn paint_nav(p:&mut Painter,t:Tracks) {
    if !p.intersects_damage(t.nav.0,t.nav.1,t.nav.2,t.nav.3){return}
    panel(p,t.nav);
    for (i,(id,name)) in NAV.into_iter().enumerate() {
        let r=t.button(i);
        let active=p.toolbar_focus==Some(id);
        p.rect(r.0,r.1,r.2,r.3,if active {[47,40,63]} else {[24,21,35]});
        p.border(r.0,r.1,r.2,r.3,if active {GOLD} else {[67,59,78]});
        let unread=id==7 && p.bestiary_unread;
        let size=p.ui_font_size(11);
        let role=crate::typography_ui::Role::Primary;
        let label=if unread {"Bestiary !"} else {name};
        let len=p.measure_text_role(role,label,size).ceil() as i32;
        let x=r.0+(r.2-len)/2;
        let y=r.1+(r.3-i32::from(size))/2;
        p.text(name,x,y,size,if active {GOLD}else{INK});
        if unread {
            let marker_x=x+p.measure_text_role(role,"Bestiary ",size).round() as i32;
            p.text("!",marker_x,y,size,YELLOW);
        }
    }
}
/// Record a display class, not gameplay state. Untimed next-action effects
/// remain temporary even without a turn countdown.
pub fn status_tint(name:&str,duration:Option<f64>,now:f64)->[u8;3] {
    let name=crate::statuses_ui::display_name(name);
    if name == "Negated" { return [156,151,167]; } // readable over the dark HUD; the world tint is black
    if duration.is_none() && !matches!(name,"Lucky"|"Unlucky"|"Distracted"|"Stuck"|"Held"|"Silenced"|"Charging moonbeam"|"Riptide") {
        return [193,138,255];
    }
    match name {
        "Burning"=>burning_ink(now),
        "Hemophilia"|"Bleeding"=>[255,84,109],
        _ if name.starts_with("Envenomed")||name.starts_with("Poisoned")=>[113,240,91],
        "Confused"|"Hallucinating"|"Disoriented"=>[255,220,112],
        "Slowed"|"Paralyzed"|"Rooted"|"Held"|"Stuck"=>[90,222,244],
        "Haste"|"Flying"|"Lucky"|"Emboldened"=>[255,191,79],
        "Silenced"|"Unlucky"|"Corroded"|"Distracted"=>[243,139,188],
        _=>[122,194,255],
    }
}
pub fn burning_ink(now:f64)->[u8;3] {
    let pulse=(1.-(now * std::f64::consts::TAU / 840.).cos())*0.5;
    [255, (117.+77.*pulse).round() as u8, (41.+25.*pulse).round() as u8]
}
/// Shared paint/input geometry; the gutter is not a clickable status.
fn status_slot(z: Rect, i: usize) -> Rect {
    let width = (z.2 - 8 * (STATUS_SLOTS as i32 - 1)) / STATUS_SLOTS as i32;
    Rect(z.0 + i as i32 * (width + 8), z.1, width, z.3)
}

pub fn player_status_at(v: &View, t: Tracks, x: i32, y: i32) -> Option<crate::statuses_ui::Status> {
    v.player_meters.iter().skip(v.player_status_offset).take(STATUS_SLOTS).enumerate()
        .find(|(i, _)| status_slot(t.status, *i).contains(x,y))
        .map(|(_, meter)| crate::statuses_ui::Status { name: meter.name.clone(), duration: meter.duration })
}

pub fn status_burning_visible(v:&View)->bool {
    v.player_meters.iter().skip(v.player_status_offset).take(STATUS_SLOTS)
        .any(|m|m.duration.is_some() && m.name=="Burning")
}
pub fn enemy_burning_visible(v:&View)->bool {
    v.creatures.iter().any(|a|a.statuses.iter().any(|s|s.duration.is_some()&&s.name=="Burning"))
}
pub fn enemy_status_animation_damage(p:&Painter,v:&View,previous:Option<f64>,now:f64)->Option<crate::render::damage::Rect> {
    if previous.map(burning_ink)==Some(burning_ink(now)) || !enemy_burning_visible(v) {return None;}
    let r=p.frame();
    p.logical_damage_rect(r.map.2,r.map.1,r.sidebar-r.map.2,r.rail_bottom-r.map.1)
}
pub fn status_animation_damage(p:&Painter,v:&View,previous:Option<f64>,now:f64)->Option<crate::render::damage::Rect> {
    if !status_burning_visible(v) || previous.map(burning_ink)==Some(burning_ink(now)) { return None; }
    let r=p.hud_tracks().status;
    p.logical_damage_rect(r.0,r.1,r.2,r.3)
}
pub fn paint_resources(p:&mut Painter,v:&View,t:Tracks,now:f64) {
    let r=t.resources;
    if !p.intersects_damage(r.0,r.1,r.2,r.3){return}
    panel(p,r);
    for (i,(name,current,max,color)) in [
        ("HP",v.hp,v.max_hp,game_color(&p.profile,"ui.colors.health")),
        ("NRG",v.energy,v.max_energy,game_color(&p.profile,"ui.colors.energy"))
    ].into_iter().enumerate(){
        let value=resource_ui::value_text(if i==0 {"Health"} else {"Energy"},current,max,&v.resource_changes[i]);
        let (fill,pending)=resource_ui::bar_fractions(current,max,if i==1 {v.pending_energy_loss}else{0.});
        let Rect(x,y,w,h) = t.vital(i);
        resource_ui::paint_bar_pending(p,name,&value,x,y,w,h,color,fill,13,pending);
    }
    for (i,m) in v.player_meters.iter().skip(v.player_status_offset).take(STATUS_SLOTS).enumerate(){
        let Rect(x,y,w,_) = status_slot(t.status,i);
        p.condition_meter_tinted(m,x,y,w,status_tint(&m.name,m.duration,now));
    }
    let level = format!("LVL {:.0}",v.level);
    let value = format!("Blessings {} / {:.0}",
        format!("{:.2}", v.blessings).trim_end_matches('0').trim_end_matches('.'), v.blessing_goal);
    let bar_x=r.0+96;
    p.text(&level,r.0+10,54,12,INK);
    let fraction = if v.blessing_goal > 0. { (v.blessings / v.blessing_goal).clamp(0.,1.) } else { 1. };
    resource_ui::paint_bar(p,"",&value,bar_x,52,r.2-106,19,YELLOW,fraction,11);
}
pub fn paint_depth(p:&mut Painter,v:&View,t:Tracks) {
    let r=t.depth;
    if !p.intersects_damage(r.0,r.1,r.2,r.3){return;}
    panel(p,r);
    p.text("Depth",r.0+10,r.1+13,11,MUTED);
    p.text(&format!("{:.0}",v.display_depth),r.0+10,r.1+30,16,INK);
}

fn supply_label(count: u32, max: Option<u32>) -> String {
    max.map_or_else(|| count.to_string(), |max| format!("{count} / {max}"))
}
fn paint_supply(p: &mut Painter, b: Rect, id: usize, name: &str, count: u32, max: Option<u32>) {
    let (accent, fill, border) = if id == HEARTS {
        ([255,154,164], [49,26,38], [151,77,94])
    } else {
        ([161,218,250], [23,38,58], [68,118,151])
    };
    let active = p.toolbar_focus == Some(id);
    p.rect(b.0,b.1,b.2,b.3,if active { [59,46,62] } else { fill });
    p.border(b.0,b.1,b.2,b.3,if active { GOLD } else { border });
    let top=b.1+(b.3-42)/2;
    p.text(name,b.0+9,top,13,INK);
    p.text(&supply_label(count,max),b.0+9,top+20,17,accent);
    // Right-facing chevron shows this opens an inventory view.
    let x=b.0+b.2-14;
    let y=b.1+b.3/2;
    let ink=if active { GOLD } else { accent };
    for d in 0..4 {
        p.rect(x+d,y-3+d,2,1,ink);
        p.rect(x+d,y+3-d,2,1,ink);
    }
}
// A fixed type size keeps the footer from changing scale as the pointer moves.
const INSPECTOR_TEXT_SIZE: u16 = 9;
const INSPECTOR_LINE_HEIGHT: i32 = 13;
const INSPECTOR_MAX_ROWS: usize = 3;
const INSPECTOR_INSET: i32 = 8;
fn inspector_rows(p: &Painter, r: Rect, scene: &str) -> Vec<String> {
    let role = crate::typography_ui::Role::Primary;
    let width = r.2 - 2 * INSPECTOR_INSET;
    let mut rows = p.compact_text_rows(role, scene, width, INSPECTOR_TEXT_SIZE);
    if rows.len() > INSPECTOR_MAX_ROWS {
        rows.truncate(INSPECTOR_MAX_ROWS);
        if let Some(last) = rows.last_mut() {
            *last = p.fit_text_role(role, &format!("{last}…"), width, INSPECTOR_TEXT_SIZE);
        }
    }
    rows
}

pub(crate) fn inspector_text_top(r: Rect, rows: usize) -> i32 {
    let height = rows.saturating_sub(1) as i32 * INSPECTOR_LINE_HEIGHT + INSPECTOR_TEXT_SIZE as i32;
    r.1 + (r.3 - height) / 2
}

pub fn paint_footer(p:&mut Painter,v:&View,t:Tracks,notice:&str) {
    let r=t.inspector;
    let bottom=t.gods.1+t.gods.3;
    if p.intersects_damage(r.0,r.1,p.frame().map.2,bottom-r.1) {
        let end=t.potions.0+t.potions.2+4;
        let start=t.hearts.0-4;
        panel(p,Rect(start,r.1,end-start,bottom-r.1));
        for b in [r,t.stats,t.rings]{panel(p,b);}
        let role=crate::typography_ui::Role::Primary;
        let rows = inspector_rows(p, r, notice);
        let top = inspector_text_top(r, rows.len());
        for (i, line) in rows.iter().enumerate() {
            p.text_role(role, line, r.0 + INSPECTOR_INSET,
                top + i as i32 * INSPECTOR_LINE_HEIGHT, INSPECTOR_TEXT_SIZE, INK);
        }
        let z=t.gods;
        for i in 0..3 {
            let left=z.0+z.2*i/3;
            let width=z.0+z.2*(i+1)/3-left;
            let rect=Rect(left,z.1,width,z.3);
            panel(p,rect);
            if let Some((name,color))=v.god_labels.get(i as usize) {
                if p.god_hover==Some(i as usize) {paint_hover_focus(p,rect);}
                p.rect(left+1,z.1+1,width-2,2,*color);
                let size=DENSE_LABEL_SIZE;
                let name=p.fit_text_role(role,name,width-16,size);
                p.text(&name,left+9,z.1+(z.3-size as i32)/2,size,*color);
            }
        }
        let z=t.stats;
        let stats=player_stat_labels(v.player_stats);
        let size=DENSE_LABEL_SIZE;
        for (i, label) in stats.iter().enumerate() {
            let label=p.fit_text_role(role,label,z.2-16,size);
            p.text(&label,z.0+8,z.1+4+i as i32*14,size,if i==0 {INK}else{MUTED});
        }
        let pack = &v.pack_hud;
        let shards=format!("Phantasmii {}",pack.shards);
        p.text(&shards,z.0+8,z.1+32,10,[194,161,236]);
        let z=t.rings;
        p.text(&ring_count_label(pack),z.0+8,z.1+5,11,INK);
        paint_ring_boxes(p,z,&pack.rings);
        paint_supply(p,t.hearts,HEARTS,"Hearts",pack.hearts,pack.heart_capacity);
        paint_supply(p,t.potions,POTIONS,"Potions",pack.potions,pack.potion_capacity);
    }
}
fn player_stat_labels([damage,hp_bonus,dr,acc,dodge]:[f64;5])->[String;2] {
    [format!("DMG {damage:+}  HP {hp_bonus:+.0}  DR {dr}"),
        format!("ACC {acc}  DODGE {dodge}")]
}
fn ring_count_label(pack:&PackHud)->String {
    let count=(pack.rings.len() as u32).saturating_sub(pack.pearl_in_rings as u32);
    format!("{} rings", supply_label(count,pack.ring_capacity))
}
fn ring_boxes(p:&Painter,r:Rect,names:&[String])->Vec<(Rect,usize,String,u16)> {
    let mut boxes=Vec::new();
    let mut groups=Vec::<(&str,usize,usize)>::new();
    for (i,name) in names.iter().enumerate() {
        let name=name.strip_suffix(" Ring").unwrap_or(name);
        if let Some((_,count,_))=groups.iter_mut().find(|(key,_,_)|*key==name){*count+=1}else{groups.push((name,1,i))}
    }
    let labels=groups.iter().map(|(name,n,_)|if *n==1{name.to_string()}else{format!("{name} ×{n}")}).collect::<Vec<_>>();
    let role=crate::typography_ui::Role::Primary;
    let max=r.2-14;
    let size=DENSE_LABEL_SIZE;
    let cuts=labels.iter().map(|s|p.measure_text_role(role,s,size).ceil() as i32+10).collect::<Vec<_>>();
    let split=(0..=cuts.len()).filter(|&i|cuts[..i].iter().sum::<i32>()<=max&&cuts[i..].iter().sum::<i32>()<=max)
        .min_by_key(|&i|(cuts[..i].iter().sum::<i32>()-cuts[i..].iter().sum::<i32>()).abs())
        .unwrap_or_else(|| labels.len().div_ceil(2));
    for (line,range) in [0..split,split..labels.len()].into_iter().enumerate(){
        let y=r.1+21+line as i32*19;
        let mut x=r.0+7;
        let compressed=cuts[range.clone()].iter().sum::<i32>()>max;
        let n=range.len().max(1) as i32;
        for i in range {
            let width=if compressed{max/n}else{cuts[i]};
            let label=p.fit_text_role(role,&labels[i],width-10,size);
            boxes.push((Rect(x,y,width-3,16),groups[i].2,label,size));
            x+=width;
        }
    }
    boxes
}
fn paint_ring_boxes(p:&mut Painter,r:Rect,names:&[String]) {
    for (bounds,index,label,size) in ring_boxes(p,r,names) {
        let Rect(x,y,w,h)=bounds;
        if p.ring_hover==Some(index) {
            paint_hover_focus(p,bounds);
        } else {
            p.border(x,y,w,h,[115,98,78]);
        }
        p.text(&label,x+4,y+(h-size as i32)/2,size,[220,199,145]);
    }
}
pub fn ring_at(p:&Painter,pack:&PackHud,x:i32,y:i32)->Option<usize> {
    let bounds=p.hud_tracks().rings;
    if !bounds.contains(x,y) { return None; }
    ring_boxes(p,bounds,&pack.rings).into_iter().find_map(|(b,i,_,_)|b.contains(x,y).then_some(i))
}
pub fn scroll_mark(p:&mut Painter,r:Rect,count:usize,visible:usize,offset:usize) {
    if visible==0 || count<=visible { return; }
    let height=(r.3-12).max(1);
    let thumb=(height*visible as i32/count as i32).clamp(1,height);
    let top=(height-thumb)*offset.min(count-visible) as i32/(count-visible) as i32;
    p.rect(r.0+r.2-6,r.1+6,2,height,[50,44,64]);
    p.rect(r.0+r.2-6,r.1+6+top,2,thumb,[144,112,174]);
}
pub fn fitted_name(p:&Painter,role:crate::typography_ui::Role,name:&str,suffix:&str,width:i32,size:u16)->String {
    let reserved=p.measure_text_role(role,suffix,size).ceil() as i32;
    format!("{}{suffix}",p.fit_text_role(role,name,(width-reserved).max(0),size))
}
pub const COGWORKS_RESERVE_WIDTH: i32 = 44;
pub const COGWORKS_RESERVE_OFFSET: i32 = COGWORKS_RESERVE_WIDTH + 4;
pub const NIGHTMARE_COUNTER_GAP: i32 = 3;
/// IBM Plex Mono digits at 8 logical pixels advance 5 pixels each.
pub fn nightmare_box_width(value: u64, min_digits: u32) -> i32 {
    6 + 5 * (value.checked_ilog10().map_or(1, |n| n + 1).max(min_digits) as i32)
}
pub fn nightmare_extra_width(indicator: Option<crate::ability_ui::CustomIndicator>) -> i32 {
    if let Some(crate::ability_ui::CustomIndicator::Nightmares{count,until})=indicator {
        (nightmare_box_width(count,2)+NIGHTMARE_COUNTER_GAP+nightmare_box_width(until,3)-48).max(0)
    }else{0}
}
pub const FUTURE_TRACKER_WIDTH:i32=86;
pub const BLOOD_PHASE_BADGE_WIDTH:i32=22;
pub const REACTION_PIPS_WIDTH: i32 = 28;
pub const DR_SHIELD_METER_INSET:i32=6;
pub const DR_SHIELD_BADGE_SPACE:i32=22;
pub const DR_SHIELD_VALUE_INSET:i32=4;
/// Passive abilities normally have no meter. Ragelight and Soul Stone are
/// exceptions: their displayed pools do not make them toggles.
pub fn divine_reserve(a:&crate::ability_ui::AbilityView,passive:bool)->Option<(f64,f64)> {
    let ragelight=matches!(a.indicator,Some(crate::ability_ui::CustomIndicator::RagelightCost(_)));
    if !passive || ragelight || a.id==corpse_core::soul_stone::ID {a.reserve} else {None}
}

pub fn divine_name_width(a:&crate::ability_ui::AbilityView,rail:i32)->i32 {
    if matches!(a.indicator, Some(crate::ability_ui::CustomIndicator::Reactions { .. })) {return rail-REACTION_PIPS_WIDTH-17;}
    if matches!(a.indicator,Some(crate::ability_ui::CustomIndicator::FutureFloors{..})) {return rail-FUTURE_TRACKER_WIDTH-17;}
    if matches!(a.indicator,Some(crate::ability_ui::CustomIndicator::NumberOfBlood(_))) {return rail-BLOOD_PHASE_BADGE_WIDTH-17;}
    let passive=a.mode.eq_ignore_ascii_case("passive");
    let ragelight=matches!(a.indicator,Some(crate::ability_ui::CustomIndicator::RagelightCost(_)));
    let reserve=divine_reserve(a,passive).is_some();
    if !passive||reserve||ragelight||a.indicator.is_some()||a.fortunes.is_some() {
        let compact=if reserve && matches!(a.indicator,Some(crate::ability_ui::CustomIndicator::SurrenderShield{..})) {DR_SHIELD_METER_INSET}else{0};
        rail-69+compact-nightmare_extra_width(a.indicator)-if reserve&&a.id=="kative-cogworks"{COGWORKS_RESERVE_OFFSET}else if compact>0 {DR_SHIELD_BADGE_SPACE} else if reserve&&a.indicator.is_some(){28}else{0}
    }else{rail-17}
}
const AIM_DOT: [u8;3] = [111,238,118];
fn item_detail(item:&ItemAction)->String {
    item.arrows.map_or_else(||item.hint.clone().unwrap_or_else(||"Apply".to_owned()), |n|format!("{n} arrows"))
}
fn item_name_width(p:&Painter,item:&ItemAction,rail:i32)->i32 {
    if item.amulet { return rail-66; }
    if item.reserve.is_some() { return rail-68; }
    // Short hints like ON/Ready leave more text room than a full meter.
    // Right edge = rail − 9; reserve the 7px left inset and a 4px gap.
    rail-20-resource_ui::text_width(p,&item_detail(item),9)
}
fn paint_amulet_aim_dot(p:&mut Painter,x:i32,y:i32) {
    p.rect(x-5,y-1,5,3,AIM_DOT);
    p.rect(x-4,y-2,3,5,AIM_DOT);
}
pub fn right_slot(row:Rect)->Rect {Rect(row.0+row.2-53,row.1+(row.3-13)/2,48,13)}
pub(crate) fn tier_suffix(tier:Option<u8>)->String{
    crate::display_names::amulet_suffix(tier)
}
/// Divine powers and item abilities share one size across every loadout.
pub const ABILITY_LABEL_SIZE: u16 = DENSE_LABEL_SIZE;
pub fn god_at(t:Tracks,count:usize,x:i32,y:i32)->Option<usize> {
    let z=t.gods;
    if !z.contains(x,y) {return None;}
    (0..count.min(3)).find(|&i|x<z.0+z.2*(i as i32+1)/3)
}

pub fn paint_item_rail(p:&mut Painter,v:&View,t:Tracks,size:u16) {
    let r=t.items;
    if !p.intersects_damage(r.0,r.1,r.2,r.3){return}
    panel(p,r);
    let old=p.clip;
    p.clip=Some((r.0+4,r.1+ABILITY_INSET,r.2-8,r.3-2*ABILITY_INSET));
    let slots=t.item_geometry();
    let offset=p.item_rail_offset.min(v.pack_hud.items.len().saturating_sub(slots.count));
    let role=crate::typography_ui::Role::Primary;
    for (i,a) in v.pack_hud.items.iter().skip(offset).take(t.item_rows()).enumerate(){
        let row=slots.row(i);
        let y=row.1;
        if a.source==QuickSource::AmuletCount {
            p.text(&a.label,r.0+7,y+(row.3-size as i32)/2,size,MUTED);
            continue;
        }
        if p.item_hover==Some(i) {paint_hover_focus(p,row);}
        let Rect(x,my,w,h)=right_slot(row);
        let label_x=r.0+7;
        let label_y=y+(row.3-size as i32)/2;
        let suffix=tier_suffix(a.tier);
        let width=item_name_width(p,a,r.2);
        let fitted=fitted_name(p,role,&a.label,&suffix,width,size);
        if let Some((nova,age))=p.magick_nova.filter(|(n,_)|a.amulet&&a.source==QuickSource::Item(n.item)) {
            // Fit the common prefix using the committed (wider) tier, so that
            // the number doesn't jump under the flash at +9 → +10.
            let prefix=fitted.strip_suffix(&suffix).unwrap_or(&fitted);
            let label=format!("{prefix}{}",tier_suffix(nova.shown_tier(age,a.tier)));
            p.text(&label,label_x,label_y,size,INK);
        } else {
            p.text(&fitted,label_x,label_y,size,INK);
        }
        if a.amulet && v.pack_hud.targeting_amulet.is_some_and(|id| a.source==QuickSource::Item(id)) {
            paint_amulet_aim_dot(p,x-1,my+h/2);
        }
        if let Some((current,max))=a.reserve {
            resource_ui::paint_bar(p,"",&format!("{current:.0}/{max:.0}"),x,my,w,h,game_color(&p.profile,"ui.colors.energy"),current/max.max(1.),9);
        } else {
            let detail=item_detail(a);
            let dx=x+w-resource_ui::text_width(p,&detail,9);
            p.text(&detail,dx,my+2,9,[147,210,246]);
        }
        p.rect(r.0+7,y+row.3-1,r.2-14,1,[43,37,55]);
    }
    p.clip=old;
    scroll_mark(p,r,v.pack_hud.items.len(),t.item_rows(),offset);
}
/// Same fitted label and glyph advances as the rail renderer. Keep the
/// wave outside the rail's text clip so it can spread across HUD boundaries.
pub fn magick_nova_layout(p:&Painter,v:&View)->Option<(f64,Rect)> {
    let (nova,age)=p.magick_nova?;
    let t=p.hud_tracks();
    let slots=t.item_geometry();
    let offset=p.item_rail_offset.min(v.pack_hud.items.len().saturating_sub(slots.count));
    let (index,a)=v.pack_hud.items.iter().skip(offset).take(slots.count).enumerate()
        .find(|(_,a)|a.amulet&&a.source==QuickSource::Item(nova.item))?;
    let row=slots.row(index);
    let size=ABILITY_LABEL_SIZE;
    let suffix=tier_suffix(a.tier);
    let fitted=fitted_name(p,crate::typography_ui::Role::Primary,&a.label,&suffix,item_name_width(p,a,t.items.2),size);
    let prefix=fitted.strip_suffix(&suffix).unwrap_or(&fitted);
    let x=t.items.0+7+resource_ui::text_width(p,prefix,size)+resource_ui::text_width(p," ",size);
    let w=resource_ui::text_width(p,suffix.trim_start(),size);
    Some((age,Rect(x,row.1+(row.3-size as i32)/2,w,size as i32)))
}
#[cfg(test)]
mod tests {
    use super::*;
    use corpse_core::Field;
    #[test]
    fn footer_hp_bonus_uses_max_hp_minus_100_even_at_zero_defense() {
        let mut r=sample();
        r.player.stats.defense=0.;
        r.player.hp=168.;
        r.player.max_hp=236.;
        let mut p=Painter::new();
        p.try_resize(1920,1080).unwrap();
        p.set_responsive_canvas(true);
        let v=crate::observe::observe(&r);
        assert_eq!(v.player_stats[1],v.max_hp-100.);
        let labels=player_stat_labels(v.player_stats);
        assert!(labels[0].contains("HP +136"));
        let width=Tracks::resolve(&p).stats.2-16;
        assert_eq!(p.fit_text_role(crate::typography_ui::Role::Primary,&labels[0],width,DENSE_LABEL_SIZE),labels[0]);
    }
    #[test]
    fn bestiary_unread_badge_is_yellow_with_or_without_focus() {
        for focus in [None,Some(7)] {
            let mut p=Painter::new();
            let tracks=Tracks::resolve(&p);
            p.toolbar_focus=focus;
            for unread in [false,true,false] {
                p.bestiary_unread=unread;
                paint_nav(&mut p,tracks);
                let yellow=p.pixels.chunks_exact(4)
                    .filter(|c| c[0]>245 && c[1]>208 && (55..90).contains(&c[2])).count();
                assert_eq!(yellow>0,unread,"focus={focus:?}");
            }
        }
    }

    #[test]
    fn soul_stone_draws_its_own_energy_meter() {
        use corpse_core::soul_stone;
        let mut r=sample();
        r.soul_stone_from=0usize.into();
        r.player.abilities.retain(|id|id!=soul_stone::ID);
        r.player.abilities.insert(0,soul_stone::ID.into());
        r.player.energy=84.;
        let mut p=Painter::new();
        p.try_resize(1920,1080).unwrap();
        p.set_responsive_canvas(true);
        let energy_color=game_color(&p.profile,"ui.colors.energy");
        let mut fills=Vec::new();
        for value in [0.,27.,50.] {
            r.player.conditions.insert(soul_stone::KEY.into(),value);
            let v=crate::observe::observe(&r);
            let index=v.abilities.iter().position(|a|a.id==soul_stone::ID).expect("Soul Stone row");
            let ability=&v.abilities[index];
            assert_eq!(ability.name,"Soul Stone");
            assert!(ability.mode.eq_ignore_ascii_case("passive"));
            assert!(!ability.active && ability.indicator.is_none());
            assert_eq!(divine_reserve(ability,true),Some((value,50.)));
            assert_eq!(divine_name_width(ability,166),97);
            let Rect(x,y,w,h)=right_slot(p.hud_tracks().divine_rows().row(index));
            let bounds=p.logical_damage_rect(x,y,w,h).unwrap();
            p.game_at(&v,"",false,0.);
            let count=(bounds.y..bounds.y+bounds.h).flat_map(|y|
                (bounds.x..bounds.x+bounds.w).map(move |x|(x,y))
            ).filter(|&(x,y)|{
                let i=(y*p.width+x)*4;
                p.pixels[i..i+3]==energy_color
            }).count();
            fills.push(count);
            if value==27. {
                if let Ok(dir)=std::env::var("CORPSE_SOUL_STONE_CAPTURE") {
                    let dir=std::path::Path::new(&dir);
                    std::fs::create_dir_all(dir).unwrap();
                    let out=std::fs::File::create(dir.join("Corpse Gods - Soul Stone.png")).unwrap();
                    let mut png=png::Encoder::new(out,p.width as u32,p.height as u32);
                    png.set_color(png::ColorType::Rgba);
                    png.set_depth(png::BitDepth::Eight);
                    png.write_header().unwrap().write_image_data(&p.pixels).unwrap();
                }
            }
        }
        assert_eq!(fills[0],0);
        assert!(fills[1]>0 && fills[2]>fills[1],"{fills:?}");
    }

    #[test]
    fn magick_nova_paints_the_upgraded_amulets_own_number() {
        use corpse_core::revision50_amulet_effects::{make_amulet,Effect};
        use crate::loot_choice_ui::MagickNova;
        let mut r=sample();
        let id=r.next_id; r.next_id+=2.;
        r.inventory.push(make_amulet(Effect::Firebolt,id).unwrap());
        r.inventory.push(make_amulet(Effect::Firebolt,id+1.).unwrap());
        for _ in 0..3 {
            corpse_core::revision52_amulet_tiers::upgrade(&mut r,id+1.).unwrap();
        }
        let old=crate::observe::observe(&r);
        let nova=MagickNova::new(&r,id+1.).unwrap();
        corpse_core::revision52_amulet_tiers::upgrade(&mut r,id+1.).unwrap();
        let new=crate::observe::observe(&r);
        let mut p=Painter::new();
        let tracks=p.hud_tracks();
        let rail=tracks.items;
        let slots=tracks.item_geometry();
        let row=slots.row(new.pack_hud.items.iter().position(|a|a.source==QuickSource::Item(id+1.)).unwrap());
        let size=ABILITY_LABEL_SIZE;
        let suffix=Rect(rail.0+7+resource_ui::text_width(&p,"Firebolt Amulet ",size),row.1+(row.3-size as i32)/2,
            resource_ui::text_width(&p,"+4",size),size as i32);
        let native=p.logical_damage_rect(suffix.0,suffix.1,suffix.2,suffix.3).unwrap();
        let pixels=|p:&Painter,b:crate::render::damage::Rect| {
            (b.y..b.y+b.h).flat_map(|y|p.pixels[(y*p.width+b.x)*4..(y*p.width+b.x+b.w)*4].iter().copied()).collect::<Vec<_>>()
        };
        let draw=|p:&mut Painter,v:&View,nova| {
            p.magick_nova=nova;
            paint_item_rail(p,v,tracks,size);
            if let Some((age,label))=magick_nova_layout(p,v) {
                MagickNova::paint(p,age,label);
            }
        };
        draw(&mut p,&old,None);
        let before=pixels(&p,native);
        draw(&mut p,&new,Some((nova,0.)));
        assert_eq!(pixels(&p,native),before,"first frame keeps the old number");
        draw(&mut p,&new,Some((nova,85.)));
        let hidden=pixels(&p,native);
        assert!(hidden.chunks_exact(4).all(|c|c==&hidden[..4]),"center cell hides the entire number, with no old or new ink");
        assert!(hidden[0]>180);
        assert_eq!(magick_nova_layout(&p,&new).unwrap().1,suffix);
        draw(&mut p,&new,None);
        let after=pixels(&p,native);
        assert_ne!(after,before,"new suffix shows after the effect");
        let other_row=slots.row(new.pack_hud.items.iter().position(|a|a.source==QuickSource::Item(id)).unwrap());
        let b=p.logical_damage_rect(other_row.0+23,other_row.1,14,3).unwrap();
        let untouched=pixels(&p,b);
        draw(&mut p,&new,Some((nova,85.)));
        assert_eq!(pixels(&p,b),untouched,"the identical-name neighbor is not the target");
        assert!(rail.contains(row.0,row.1));
    }
    fn sample() -> Run {
        let mut r=corpse_core::startup::create_avatar_run("02-03-09:layout-review").unwrap();
        r.inventory.clear();
        for (kind,effect,name,glyph,quantity) in [
            ("heart","", "Rat heart","♥",2.),("potion","healing","Potion of Healing","!",2.),
            ("potion","energy","Potion of Energy","!",1.),
        ] {
            for _ in 0..quantity as usize {
                let id=r.next_id;r.next_id+=1.;
                r.inventory.push(Item {id,name:name.into(),kind:kind.into(),glyph:glyph.into(),
                    effect:if effect.is_empty(){Field::Missing}else{effect.to_owned().into()},identified:true.into(),..Default::default()});
            }
        }
        let id=r.next_id;r.next_id+=1.;r.inventory.push(corpse_core::equipment::make_equipment("Bow",id).unwrap());
        let id=r.next_id;r.next_id+=1.;r.inventory.push(corpse_core::equipment::make_arrows(id,8.));
        let id=r.next_id;r.next_id+=1.;
        r.inventory.push(corpse_core::revision50_amulet_effects::make_amulet_for_revision(
            corpse_core::revision50_amulet_effects::Effect::Firebolt,id,52.).unwrap());
        r
    }

    #[test]
    fn item_hover_matches_ability_focus_and_repaints_when_cleared() {
        let r=sample();
        let view=crate::observe::observe(&r);
        let mut p=Painter::new();
        let mut full=Painter::new();
        for painter in [&mut p,&mut full] {
            painter.resize(1280,720);
            painter.set_responsive_canvas(true);
        }
        let item=p.hud_tracks().item_geometry().row(0);
        let ring=ring_boxes(&p,p.hud_tracks().rings,&["Flight Ring".into()])[0].0;
        let mut view=view;
        view.pack_hud.rings.push("Flight Ring".into());
        let mut plan=crate::render::tile_damage::TilePlanner::default();
        plan.replace_view(None,&view,&p);
        let mut keys=None;
        for (point, item_selected, ring_selected) in [
            (None,None,None),
            (Some((item.0+6,item.1+2)),Some(0),None),
            (Some((ring.0+6,ring.1+2)),None,Some(0)),
            (None,None,None),
        ] {
            for painter in [&mut p,&mut full] {
                crate::refresh_panel_hover(painter,&view,point,true);
                assert_eq!((painter.item_hover,painter.ring_hover),(item_selected,ring_selected));
            }
            let next=crate::tile_overlay::PanelKeys::read(&p);
            next.mark_changes(keys,&p,&view,&mut plan);
            keys=Some(next);
            plan.finish_damage(&mut p);
            plan.paint_base(&mut p,&view,"",0.);
            p.tile_clip_enabled=false;
            plan.clear_frame();
            full.game_at(&view,"",false,0.);
            assert_eq!(p.pixels,full.pixels,"item hover must repaint on entry and exit");
            for (bounds,selected) in [(item,item_selected.is_some()),(ring,ring_selected.is_some())] {
                let pixel=p.logical_damage_rect(bounds.0+2,bounds.1,1,1).unwrap();
                let at=(pixel.y*p.width+pixel.x)*4;
                assert_eq!(p.pixels[at..at+3]==[174,158,107],selected,"ability hover border");
            }
        }
    }

    #[test]
    fn pearl_has_a_rings_box_and_only_read_only_context() {
        let mut r=sample();
        r.simulation_revision=52.0.into();
        r.apollyon_route_birth=true.into();
        let pearl=corpse_core::apollyon::make_pearl(91.);
        r.inventory.push(pearl.clone());
        assert!(in_rings(&r,&pearl));
        let observed=observe(&r);
        assert!(observed.pearl_in_rings);
        assert_eq!(observed.rings,[corpse_core::apollyon::PEARL_NAME]);
        let painter=Painter::new();
        let ring=ring_boxes(&painter,painter.hud_tracks().rings,&observed.rings);
        let bounds=ring[0].0;
        assert_eq!(ring_at(&painter,&observed,bounds.0+2,bounds.1+2),Some(0));
        let detail=crate::context_detail::Detail::carried(&r,&pearl,true);
        let crate::context_detail::Detail::Text{title,copy,actions,..}=detail else { panic!("Missing Pearl detail"); };
        assert_eq!(title,corpse_core::apollyon::PEARL_NAME);
        assert!(copy.contains("0.3%"));
        assert!(actions.is_none());
    }
    #[test]
    fn mockup_item_rail_actions_use_canonical_commands() {
        use corpse_core::Command;
        let mut r=sample();
        r.dreamwalking=corpse_core::dreamwalking::State{unlocked:true,..Default::default()}.into();
        r.inventory.push(corpse_core::borge::shard(40001.));
        assert_eq!(observe(&r).items[0].label,"Shard of the Borge");
        r.inventory.push(corpse_core::ahvamitt::mask_for_revision(40000.,52.));
        let actions=observe(&r).items;
        assert_eq!(actions[0].label,"Masque of the Trickster");
        assert!(matches!(activate_quick(&r,actions[0].source),crate::pack::PackAction::Command(Command::Ability{id,..}) if id==corpse_core::ahvamitt::TELEPORT_ID));
        assert!(matches!(activate_quick(&r,actions[2].source),crate::pack::PackAction::Command(Command::Ability{id,..}) if id==corpse_core::dreamwalking::DREAMWALK_ID));
        let shard=&actions[1];
        assert_eq!(shard.label,"Shard of the Borge");
        assert_eq!(shard.hint.as_deref(),Some("Throw"));
        assert_eq!(actions.iter().filter(|a|a.label=="Shard of the Borge").count(),1);
        assert!(matches!(activate_quick(&r,shard.source),crate::pack::PackAction::Target(crate::pack::PackTarget::Throw(40001.))));
    }

    const WRONGSPACE_INSPECT: &str = "You stand over a transcendent zillennia <heart> beside a rally point on the wrongspace. A Hemogoblin Inventor <heart> lies on the wrongspace. A Long-legged Saidribee <heart> lies on the wrongspace.";

    #[test]
    fn inspector_footer_fits_the_wrongspace_witness_and_marks_overflow() {
        let mut p = Painter::new();
        p.set_responsive_canvas(true);
        for (w, h) in [(1280,720), (1920,1080), (3840,2160), (900,1200)] {
            p.resize(w,h);
            let r = p.hud_tracks().inspector;
            let rows = inspector_rows(&p, r, WRONGSPACE_INSPECT);
            assert_eq!(rows.len(), INSPECTOR_MAX_ROWS, "{w}x{h}: {rows:?}");
            assert_eq!(rows.join(" "), WRONGSPACE_INSPECT);
            assert!(r.3 >= (rows.len() as i32 - 1) * INSPECTOR_LINE_HEIGHT + INSPECTOR_TEXT_SIZE as i32);
            let overflow = inspector_rows(&p, r, &format!("{WRONGSPACE_INSPECT} {WRONGSPACE_INSPECT}"));
            assert_eq!(overflow.len(), INSPECTOR_MAX_ROWS);
            assert!(overflow.last().unwrap().ends_with('…'));
            assert!(inspector_rows(&p,r,"").is_empty());
            assert_eq!(inspector_rows(&p,r,"A heart lies on the sand."),["A heart lies on the sand."]);
        }
    }

    #[test]
    fn hud_empty_ring_box_and_status_strip_have_no_placeholder_ink() {
        let mut p=Painter::new();
        p.resize(1280,720);
        p.set_responsive_canvas(true);
        let t=p.hud_tracks();
        let mut v=crate::observe::observe(&sample());
        v.pack_hud.rings.clear();
        v.player_meters.clear();
        let mut blank=Painter::new();
        blank.resize(1280,720);
        blank.set_responsive_canvas(true);
        panel(&mut blank,t.rings);
        panel(&mut blank,t.resources);
        paint_footer(&mut p,&v,t,"");
        paint_resources(&mut p,&v,t,0.);
        for Rect(x,y,w,h) in [t.rings,t.status] {
            for row in y..y+h {
                let at=(row as usize*p.width+x as usize)*4;
                let end=at+w as usize*4;
                assert!(p.pixels[at..end]==blank.pixels[at..end],"placeholder ink at row {row}");
            }
        }
    }

    #[test]
    fn composite_bow_pickup_replaces_bow_label_without_losing_arrows() {
        let mut r=sample();
        let id=r.next_id;
        r.next_id+=1.;
        let item=corpse_core::equipment::make_equipment("Composite bow",id).unwrap();
        assert_eq!(crate::pack::ground_name(&r,&item),"Composite Bow");
        let (x,y,depth)=(r.player.x,r.player.y,r.depth);
        r.ground_at_mut(depth).push(corpse_core::GroundItem{x,y,item,..Default::default()});
        assert_ne!(corpse_core::inventory::collect_underfoot(&mut r,20.).unwrap(),0);
        let hud=observe(&r);
        let ranged_rows=hud.items.iter().filter(|a|a.arrows.is_some()).collect::<Vec<_>>();
        assert_eq!(ranged_rows.len(),1);
        assert_eq!(ranged_rows[0].source,QuickSource::Item(id));
        assert_eq!(ranged_rows[0].label,"Composite Bow");
        assert_eq!(ranged_rows[0].arrows,Some(8));
        assert!(matches!(activate_quick(&r,ranged_rows[0].source),
            crate::pack::PackAction::Target(crate::pack::PackTarget::Shoot(bow)) if bow==id));
    }

    #[test]
    fn active_amulet_aim_uses_compact_label_and_paints_only_its_dot() {
        let mut run=sample();
        let fire=run.inventory.last().unwrap().id;
        let other=run.next_id;
        run.next_id+=1.;
        run.inventory.push(corpse_core::revision50_amulet_effects::make_amulet_for_revision(
            corpse_core::revision50_amulet_effects::Effect::Firebolt,other,52.).unwrap());
        let mut v=crate::observe::observe(&run);
        let idx=|id|v.pack_hud.items.iter().position(|a|a.source==QuickSource::Item(id)).unwrap();
        let (row_a,row_b)=(idx(fire),idx(other));
        assert_eq!(v.pack_hud.items[row_a].label,"Firebolt Amulet");
        assert_eq!(crate::pack::ground_name(&run,run.inventory.last().unwrap()),"Firebolt Amulet +0");
        let crate::pack::PackAction::Target(target)=activate_quick(&run,QuickSource::Item(fire)) else {
            panic!("Firebolt must enter targeting");
        };
        let mut p=Painter::new();
        p.resize(1280,720);
        p.set_responsive_canvas(true);
        let t=p.hud_tracks();
        let ink=|p:&Painter,i| {
            let Rect(x,y,_,h)=right_slot(t.item_geometry().row(i));
            let pixel=p.logical_damage_rect(x-4,y+h/2,1,1).unwrap();
            let at=(pixel.y*1280+pixel.x)*4;
            p.pixels[at..at+3]==AIM_DOT
        };
        for (target, expected, dot) in [
            (Some(target),Some(fire),true),
            (Some(crate::pack::PackTarget::Throw(fire)),None,false),
            (None,None,false),
        ] {
            crate::sync_item_preview(&mut v,&run,target.as_ref());
            assert_eq!(v.pack_hud.targeting_amulet,expected);
            assert!(v.hover.is_none(),"aim marker is independent of map cursor");
            paint_item_rail(&mut p,&v,t,11);
            assert_eq!(ink(&p,row_a),dot);
            assert!(!ink(&p,row_b));
        }
    }

    #[test]
    fn hud_rename_amulet_labels_keep_the_engine_effects() {
        let r=sample();
        for (effect,old,new) in [("teleportation","Amulet of Teleportation","Vanish Amulet"),("obstruction","Amulet of Obstruction","Wall Amulet")] {
            let i=Item{kind:"amulet".into(),name:old.into(),effect:effect.to_string().into(),amulet_tier:9.0.into(),..Default::default()};
            assert_eq!(crate::pack::ground_name(&r,&i),format!("{new} +8"));
            assert_eq!(crate::pack::displayed_name(&r,&i),format!("{new} +8"));
            assert_eq!(i.name,old);
            assert_eq!(i.effect.as_ref().unwrap(),effect);
        }
    }

    #[test]
    fn crowded_right_rail_uses_one_small_size_and_keeps_names_and_cost_slots() {
        use crate::typography_ui::Role;
        let mut p=Painter::new();
        p.resize(1920,1080);
        p.set_responsive_canvas(true);
        let role=Role::Primary;
        let size=ABILITY_LABEL_SIZE;
        assert_eq!(size,9);
        let mask=ItemAction {source:QuickSource::Item(1.),label:"Masque of the Trickster".into(),
            amulet:false,arrows:None,reserve:None,tier:None,hint:Some("Ready".into())};
        let width=item_name_width(&p,&mask,p.hud_tracks().items.2);
        assert!(p.measure_text_role(role,&mask.label,11)>f64::from(width));
        assert_eq!(fitted_name(&p,role,&mask.label,"",width,size),mask.label);
        assert_eq!(fitted_name(&p,role,"Bow","",width,size),"Bow");
        let item="Lightning Amulet";
        let suffix=" +99";
        let total=p.measure_text_role(role,&format!("{item}{suffix}"),9).ceil() as i32;
        assert_eq!(fitted_name(&p,role,item,suffix,total,size),"Lightning Amulet +99");
        let rail=ItemAction{amulet:true,label:item.into(),tier:Some(100),..mask.clone()};
        for resolution in [(1920,1080),(1280,800),(960,1200)] {
            p.resize(resolution.0,resolution.1);
            let room=item_name_width(&p,&rail,p.hud_tracks().items.2);
            assert_eq!(fitted_name(&p,role,item,suffix,room,size),"Lightning Amulet +99","{resolution:?}");
        }
        let narrow=fitted_name(&p,role,item,suffix,total-12,size);
        assert!(narrow.ends_with("… +99"));
        assert!(p.measure_text_role(role,&narrow,size)<=f64::from(total-12));
    }

    #[test]
    fn hud_font_audit() {
        use crate::typography_ui::Role;
        let mut r=sample();
        let p=Painter::new();
        let t=p.hud_tracks();
        r.player.abilities=corpse_core::progression::catalog_for_revision(52.).iter().map(|a|a.id.clone()).collect();
        corpse_core::revision50_ability_energy::reconcile_acquired(&mut r).unwrap();
        let mut w=crate::ability_ui::divine_abilities(&r).into_iter().map(|a| {
            let width=divine_name_width(&a,t.divine.2);
            (p.measure_text_role(Role::Primary,&a.name,11)/width as f64,a.name)
        }).collect::<Vec<_>>();
        w.sort_by(|a,b|b.0.total_cmp(&a.0)); eprintln!("Divine names past width at size 11: {:?}",w.iter().filter(|a|a.0>1.).collect::<Vec<_>>());
        let item_names=["Vanish Amulet +8","Wall Amulet +8","Lightning Amulet +8","Beckoning Amulet +8","Masque of the Trickster","Shard of the Borge",
            "Firebolt Amulet +8","Poison Amulet +8","Iceblast Amulet +8","Blinking Amulet +8","Discord Amulet +8","Roots Amulet +8","Floods Amulet +8"];
        let mut w=item_names.into_iter().map(|a|{
            let width=t.items.2-if a.contains(" Amulet"){66}else{68};
            (p.measure_text_role(Role::Primary,a,11)/width as f64,a)
        }).collect::<Vec<_>>();
        w.sort_by(|a,b|b.0.total_cmp(&a.0));eprintln!("Item names past width at size 11: {:?}",w.iter().filter(|a|a.0>1.).collect::<Vec<_>>());
        let floor_width=p.frame().sidebar-p.frame().map.2-28;
        for n in ["! Potion of Fire Immunity (diluted)","! Potion of Teleportation (diluted)","; Blessed Hemomancer <heart> (marked)","; Blessed Ichor Leviathan <heart>","; Greater Pale Screamer <heart>"] {
            eprintln!("Floor label at size 11: {:.2}×: {n}",p.measure_text_role(Role::Secondary,n,11)/floor_width as f64);
        }
        let frame=p.frame();
        let mut names=corpse_core::population::catalog().actors.values().map(|a|{
            let name=corpse_core::revision50_creature_identity::display_name(&a.name);
            let name=crate::display_names::present(&name);
            let label=format!("{} {name}",a.glyph);
            let width=frame.sidebar-frame.map.2-16-16-17;
            (p.measure_text_role(Role::Secondary,&label,12)/width as f64,label)
        }).collect::<Vec<_>>();
        names.sort_by(|a,b|b.0.total_cmp(&a.0));eprintln!("Monster names past width at size 12: {:?}",names.iter().filter(|a|a.0>1.).take(15).collect::<Vec<_>>());
    }

    #[test]
    fn mockup_status_colors_preserve_permanents_and_animate_timed_fire() {
        assert_eq!(status_tint("Flying",None,0.),[193,138,255]);
        assert_eq!(status_tint("Hemophilia",Some(8.),0.),[255,84,109]);
        assert_eq!(status_tint("Envenomed 4",Some(8.),0.),[113,240,91]);
        assert_ne!(status_tint("Burning",Some(8.),0.),status_tint("Burning",Some(8.),420.));
        assert_eq!(status_tint("Burning",None,420.),[193,138,255]);
    }

    #[test]
    fn empty_ring_section_shows_dynamic_capacity_even_with_pearl_only() {
        let mut hud=PackHud {ring_capacity:Some(13), ..Default::default()};
        assert_eq!(ring_count_label(&hud),"0 / 13 rings");
        hud.rings.push("The Pearl of the Flesh".into());
        hud.pearl_in_rings=true;
        assert_eq!(ring_count_label(&hud),"0 / 13 rings");
        hud.rings.push("Flight Ring".into());
        hud.ring_capacity=Some(5);
        assert_eq!(ring_count_label(&hud),"1 / 5 rings");
    }
    #[test]
    fn amulet_count_sits_below_bow_and_is_not_an_action() {
        let mut r=sample();
        r.inventory.retain(|item|item.kind!="amulet");
        r.player.abilities.clear();
        let empty=observe(&r);
        let bow=empty.items.iter().position(|a|a.arrows.is_some()).unwrap();
        assert_eq!(empty.items[bow+1].label,"0/5 Amulets");
        let id=r.next_id;
        r.inventory.push(corpse_core::revision50_amulet_effects::make_amulet_for_revision(
            corpse_core::revision50_amulet_effects::Effect::Firebolt,id,52.).unwrap());
        r.player.abilities.push("kative-appropriate".into());
        let pack=observe(&r);
        assert_eq!(pack.items[bow+1].label,"1/8 Amulets");
        assert_eq!(pack.items[bow+2].source,QuickSource::Item(id));
        let mut p=Painter::new();p.resize(1920,1080);p.set_responsive_canvas(true);
        let t=Tracks::resolve(&p);
        let count=t.item_geometry().row(bow+1);
        assert_eq!(t.item_action_at(count.0+1,count.1+1,0,&pack),None);
        let amulet=t.item_geometry().row(bow+2);
        assert_eq!(t.item_action_at(amulet.0+1,amulet.1+1,0,&pack),Some(bow+2));
    }
    #[test]
    fn mockup_tracks_and_shortcut_admission() {
        let r=sample();
        let summary=observe(&r);
        assert_eq!((summary.hearts,summary.potions),(2,3));
        assert_eq!(supply_label(summary.hearts,summary.heart_capacity),"2 / 10");
        assert_eq!(supply_label(summary.potions,summary.potion_capacity),"3");
        let mut boosted = r.clone();
        boosted.player.abilities.extend(["isheilah-tools-of-the-trade".into(),"kative-bottomless-pack".into()]);
        let boosted = observe(&boosted);
        assert_eq!(supply_label(boosted.potions,boosted.potion_capacity),"3");
        let mut legacy = r.clone();
        legacy.simulation_revision=49.0.into();
        assert_eq!(observe(&legacy).potion_capacity,None);
        assert_eq!(summary.items[0].label,"Bow");
        assert!(matches!(crate::pack::quick_item_action(&r,match summary.items[0].source {QuickSource::Item(id)=>id,_=>unreachable!()}),
            crate::pack::PackAction::Target(crate::pack::PackTarget::Shoot(_))));
        let start=serde_json::to_vec(&r).unwrap();
        let mut pack=crate::pack::PackView::observe(&r);
        let order=pack.display_order();
        for kind in ["heart","potion"] {
            pack.focus_kind(&r,Some(kind));
            assert_eq!(pack.display_order(),order,"must not reorder or discard omitted pack items");
        }
        assert_eq!(start,serde_json::to_vec(&r).unwrap());

        let mut p=Painter::new();
        p.resize(1920,1080);
        p.set_responsive_canvas(true);
        let t=Tracks::resolve(&p);
        assert_eq!(p.frame().map,Rect(0,82,948,522));
        assert_eq!(p.frame().sidebar,1114);
        let (cw,ch,x,y)=p.map_layout(79,29);
        assert_eq!((cw,ch),MAP_TILE);
        assert_eq!(x,p.frame().map.0);
        assert_eq!(t.resources.0,700);
        assert_eq!(t.nav.0+t.nav.2,t.depth.0);
        assert_eq!(t.depth.0+t.depth.2,t.resources.0);
        assert!(t.button(2).1+t.button(2).3<t.button(1).1);
        assert!(t.button(1).0<t.button(0).0);
        assert_eq!(t.gods.1,t.inspector.1+t.inspector.3);
        assert_eq!(t.gods.0+t.gods.2,t.rings.0);
        assert_eq!(p.ability_capacity(),DIVINE_SLOTS);
        assert_eq!(t.item_rows(),ITEM_SLOTS);
        assert_eq!(tier_suffix(Some(9))," +8");
        assert_eq!(tier_suffix(Some(1))," +0");
        assert_eq!(tier_suffix(None),"");
        assert_eq!(t.rings.1,t.stats.1+t.stats.3);
        assert!(t.nav.2<t.resources.2);
        assert!(NAV.iter().all(|&(id,_)|id!=4));
        assert_eq!(Rect(x,y,79*cw,29*ch),p.frame().map);
        for (slot,(id,_)) in NAV.into_iter().enumerate(){
            let Rect(x,y,w,h)=t.button(slot);
            assert_eq!(p.toolbar_action(x+w/2,y+h/2),Some(id));
        }
        assert_eq!(p.toolbar_action(t.hearts.0+4,t.hearts.1+4),Some(HEARTS));
        assert_eq!(p.toolbar_action(t.potions.0+4,t.potions.1+4),Some(POTIONS));
        assert_eq!(t.item_at(t.items.0+8,t.items.1+ABILITY_INSET+2,0,summary.items.len()),Some(0));
    }

    #[test]
    #[ignore = "Optional staged preview fixture; uses a real generated floor and engine save"]
    fn mockup_capture_fixture() {
        let Some(dir)=std::env::var_os("CORPSE_MOCKUP_CAPTURE") else{return};
        let dir=std::path::PathBuf::from(dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut r=sample();
        r.dev=false;
        r.level=4.;
        r.exp=2.;
        // A staged late-build inventory on a compact generated floor. Do not
        // export this as a playable starting save or a scored run.
        r.player.abilities = [
            "shrail-rage-at-the-dying-of-the-light", "lichor-overflowing",
            "pelian-you-shall-never-be-rid-of-me", "morae-see-the-future",
            "morae-fortune-teller", "ursa-waking-nightmares", "kative-cogworks",
            "isheilah-quick-hand", "pelian-relentless-pursuit",
            "dawel-shadow-in-the-dark", "grisha-erase-metaphysical", "numo-mind-read",
            "isheilah-tools-of-the-trade", "kative-bottomless-pack", "kative-appropriate",
        ].into_iter().map(str::to_owned).collect();
        for (key,value) in [("rageCost",16.),("overflowingSaves",3.),("fortunes",2.),("nightmareAt",r.tick+42.)] {
            r.player.conditions.insert(key.into(),value);
        }
        r.player.reactions=2.0.into();
        r.player.nightmares=3.0.into();
        r.future_floor=Some(corpse_core::future_floor::State{depth:r.depth,anchor:None,used_floors:vec![1.,3.,5.]});
        assert_eq!(r.player.abilities.len(),15);
        corpse_core::revision50_ability_energy::reconcile_acquired(&mut r).unwrap();
        r.dreamwalking=corpse_core::dreamwalking::State{unlocked:true,..Default::default()}.into();
        for effect in ["light","flight","stealth","regeneration","vampirism","reaping",
            "willpower","protection","slaying","swimming","light","stealth","willpower"] {
            let mut ring=Item{id:r.next_id,kind:"ring".into(),glyph:"=".into(),effect:effect.to_owned().into(),..Default::default()};
            ring.name=corpse_core::revision50_rings::display_name(&ring).unwrap().into();
            r.next_id+=1.;r.inventory.push(ring);
        }
        // The sample already holds a Firebolt Amulet.
        for effect in ["lightning","poison","iceblast","blinking","beckoning","discord","obstruction","roots","teleportation"] {
            let mut item=Item{id:r.next_id,kind:"amulet".into(),glyph:"\"".into(),effect:effect.to_owned().into(),..Default::default()};
            item.name=corpse_core::revision50_amulet_effects::display_name(&item).unwrap().into();
            if effect=="iceblast"{item.amulet_tier=9.0.into();}
            corpse_core::revision50_amulets::initialize_item_for_revision(&mut item,52.).unwrap();
            r.next_id+=1.;r.inventory.push(item);
        }
        let id=r.next_id;r.next_id+=1.;
        r.inventory.push(corpse_core::phantasmii_generation::floor_shard(id));
        let id=r.next_id;r.next_id+=1.;
        r.inventory.push(corpse_core::borge::shard(id));
        let id=r.next_id;r.next_id+=1.;
        r.inventory.push(corpse_core::ahvamitt::mask_for_revision(id,52.));
        for line in ["You hear wings in the dark.","Something stirs beyond the stairs.","You grip your bow."] {
            r.log.push(line.into());
            if let Some(kinds)=r.log_kinds.as_mut(){kinds.push("player".into());}
        }
        assert!(corpse_core::revision50_inventory::finite_categories_fit_revision(&r.inventory,&r.player.abilities,52.));
        r.player.hp=82.;r.player.energy=78.;
        for (condition, turns) in [("burning",8.),("hemophilia",15.),("envenomed",12.),("venom:1",4.)] {
            r.player.conditions.insert(condition.into(),turns);
        }
        r.player.stats.perception=220.;
        let d=r.depth;
        let (x,y,w,h) = {
            let f=r.floor().unwrap();
            let (w,h)=(f.width(),f.height());
            let mut best=(0,0,0);
            for y in 3..h-3 {for x in 3..w-3 {
                if f.tiles[y*w+x]!="floor" {continue;}
                let open=|x:usize,y:usize| f.tiles[y*w+x]=="floor";
                let orth=(open(x+1,y) as usize)+(open(x-1,y) as usize)+(open(x,y+1) as usize)+(open(x,y-1) as usize);
                if orth<3 {continue;}
                let score=(y-3..=y+3).flat_map(|j|(x-3..=x+3).map(move|i|(i,j))).filter(|&(i,j)|open(i,j)).count();
                if score>best.0{best=(score,x,y);}
            }}
            assert!(best.0>0);
            (best.1,best.2,w,h)
        };
        r.player.x=x as f64;r.player.y=y as f64;
        let mut open = Vec::new();
        let f=r.floor().unwrap();
        for j in y.saturating_sub(5)..=(y+5).min(h-2) {for i in x.saturating_sub(7)..=(x+7).min(w-2) {
            let dist=i.abs_diff(x).max(j.abs_diff(y));
            if dist>=2 && j.abs_diff(y)<=2 && f.tiles[j*w+i]=="floor"{open.push((i,j));}
        }}
        open.sort_by_key(|&(i,j)|(j.abs_diff(y),i.abs_diff(x)));
        let mut candidates = open.iter().copied();
        for (n,actor) in r.actors_at_mut(d).iter_mut().take(4).enumerate() {
            if let Some((x,y))=candidates.nth(1) {
                actor.x=x as f64;actor.y=y as f64;
                actor.heartless=(n!=0).into();
                if n==1 {
                    actor.hp=(actor.max_hp*0.55).ceil();
                    actor.conditions.insert("burning".into(),7.);
                    actor.conditions.insert("envenomed".into(),9.);
                    actor.conditions.insert("venom:1".into(),3.);
                }
                actor.state="sleeping".into();
            }
        }
        // Stage jewelry close to the vessel so the floor rail includes it.
        let occupied: std::collections::HashSet<_> = r.actors_at(d).iter()
            .map(|a|(a.x as usize,a.y as usize)).collect();
        let mut loot = open.iter().copied().filter(|at|!occupied.contains(at));
        let ring = Item {id:r.next_id,kind:"ring".into(),name:"Ring of Flight".into(),
            glyph:"=".into(),effect:"flight".to_owned().into(),..Default::default()};
        r.next_id+=1.;
        let amulet = corpse_core::revision50_amulet_effects::make_amulet_for_revision(
            corpse_core::revision50_amulet_effects::Effect::Lightning,r.next_id,52.).unwrap();
        r.next_id+=1.;
        for (i,item) in [ring,amulet].into_iter().enumerate() {
            let (x,y)=loot.next().unwrap();
            r.ground_at_mut(d).push(corpse_core::GroundItem{x:x as f64,y:y as f64,item,..Default::default()});
            if i==0 { std::fs::write(dir.join("jewelry-location.json"),format!("[{x},{y}]")).unwrap(); }
        }
        let f=r.floor_mut().unwrap();f.seen.fill(true);f.lights.fill(65.);
        let engine=corpse_core::temporal::Engine::new(r).unwrap();
        let save=crate::session_store::encode(&engine,crate::session_store::Kind::Genuine).unwrap();
        std::fs::write(dir.join("showcase-save.json"),save).unwrap();
        let run=&engine.run;
        let view=crate::observe::observe(run);
        let mut meter_model=crate::statuses_ui::ConditionMeters::default();
        let meters=meter_model.measure(run.player.id,&crate::statuses_ui::observe(run,&run.player));
        for name in ["Flying","Hemophilia","Burning","Envenomed"] {
            assert!(meters.iter().take(STATUS_SLOTS).any(|m|m.name.starts_with(name)),"missing preview status {name}: {meters:?}");
        }
        assert_eq!(view.total_abilities,15);
        assert_eq!(view.abilities.iter().filter(|a|a.indicator.is_some()||a.fortunes.is_some()).count(),7);
        for name in ["'Till Death","Hunter","Shadow cloak","Erase"] {assert!(view.abilities.iter().any(|a|a.name==name));}
        for name in ["Vanish Amulet","Wall Amulet"] {assert!(view.pack_hud.items.iter().any(|a|a.label==name));}
        assert_eq!(view.pack_hud.items[0].label,"Masque of the Trickster");
        assert_eq!(view.pack_hud.items[1].label,"Shard of the Borge");
        assert_eq!(view.pack_hud.items[2].label,"Dreamwalk");
        assert_eq!(view.pack_hud.rings.len(),13);
        assert_eq!(view.pack_hud.items.len(),15);
        assert!(view.creatures.iter().any(|a|a.statuses.iter().any(|s|s.name=="Burning")&&a.statuses.iter().any(|s|s.name.starts_with("Envenomed"))));
        assert!(view.creatures.iter().filter(|a|a.has_heart==Some(false)).count()>=2,
            "the walkthrough must show multiple visible heartless enemies");
        assert!(view.creatures.iter().any(|a|a.has_heart==Some(true)));
        assert!(view.ground_entities.iter().any(|row|row.name=="Flight Ring"));
        assert!(view.ground_entities.iter().any(|row|row.name=="Lightning Amulet +0"));
        let coords=view.creatures.iter().filter_map(|a|view.cells.iter().find(|c|c.actor_id==Some(a.id)).map(|c|(a.name.clone(),c.x,c.y))).collect::<Vec<_>>();
        let mut keys=Vec::new();
        for (dx,dy,key) in [(1,0,"KP_6"),(-1,0,"KP_4"),(0,1,"KP_2"),(0,-1,"KP_8")] {
            let f=run.floor().unwrap();
            if f.tiles[(y as i32+dy)as usize*w+(x as i32+dx)as usize]=="floor" {keys.push(key);}
        }
        std::fs::write(dir.join("scene.json"),serde_json::to_string_pretty(&serde_json::json!({
            "player":[x,y],"enemies":coords,"keys":keys
        })).unwrap()).unwrap();
    }
}
