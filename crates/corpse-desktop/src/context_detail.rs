//! Read-only contextual projections for HUD right-click, with carried-item
//! actions admitted through the same command and targeting paths as Pack.
use crate::{inspection_ui, modal_ui::{DetailAnchor,Rect}, pack, render::{Painter,View,INK,GOLD}, typography_ui::Role};
use corpse_core::{Command, Run};

pub const SHEET: Rect=Rect(370, 228, 540, 344);
const PAD: i32 = 20;
const ACTION_WIDTH: i32 = 150;
const ACTION_BOTTOM: i32 = 144;
const BELOW_SPACE: i32 = 54;
const BELOW_WIDTH: i32 = 92;
const CLOSE_TITLE_SPACE: i32 = 26;

#[derive(Clone, Copy)]
pub enum ItemActions { Ring(f64), Amulet(f64) }
impl ItemActions {
    fn id(self) -> f64 { match self { Self::Ring(id) | Self::Amulet(id) => id } }
    fn below(self) -> bool { matches!(self, Self::Amulet(_)) }
}
struct TextLayout { bounds: Rect, body_width: i32, top: i32, line: i32, visible: usize, rows: Vec<String> }
impl TextLayout {
    fn close(&self) -> Rect {
        crate::modal_ui::close_button(self.bounds)
    }
    fn actions(&self, actions: ItemActions) -> [(Rect,&'static str);2] {
        let Rect(x,y,w,_) = self.bounds;
        if actions.below() {
            let top = y + self.top + self.visible.min(self.rows.len()) as i32*self.line + 10;
            return [(Rect(x+PAD,top,BELOW_WIDTH,34),"Drop"),
                (Rect(x+PAD+BELOW_WIDTH+10,top,BELOW_WIDTH,34),"Throw")];
        }
        let left = x + w - 24 - ACTION_WIDTH;
        [(Rect(left,y+62,ACTION_WIDTH,37),"Drop"),(Rect(left,y+107,ACTION_WIDTH,37),"Throw")]
    }
}
fn layout(p: &Painter, title: &str, copy: &str, actions: Option<ItemActions>) -> TextLayout {
    let copy = copy.strip_prefix(title).and_then(|s| s.strip_prefix('\n')).unwrap_or(copy);
    let below = actions.is_some_and(ItemActions::below);
    let side = actions.is_some() && !below;
    let actions_space = if side { ACTION_WIDTH + 18 } else { 0 };
    let natural_width = (p.widest_text_line(Role::Tooltips, copy, 15) + actions_space)
        .max(p.widest_text_line(Role::Headings, title, 23) + CLOSE_TITLE_SPACE);
    let width = (natural_width + PAD * 2).max(if side { 352 } else if below { BELOW_WIDTH*2+10+2*PAD } else { 132 }).min(SHEET.2);
    let body_width = (width - 2*PAD - actions_space).max(1);
    let rows = p.compact_text_rows(Role::Tooltips, copy, body_width, 15);
    let style = p.ui_text_style(Role::Tooltips, crate::typography_ui::RoleStyle::baseline(15.));
    let line = ((style.font_size * style.line_height).ceil() as i32).max(20);
    let heading = p.ui_text_style(Role::Headings, crate::typography_ui::RoleStyle::baseline(23.));
    let top = if title.trim().is_empty() { PAD } else { PAD + heading.font_size.ceil() as i32 + 12 };
    let after = if below { BELOW_SPACE } else { 0 };
    let height = (top + rows.len() as i32 * line + after).max(if side { ACTION_BOTTOM } else { 0 }).saturating_add(32).min(SHEET.3);
    let visible = ((height-top-32-after)/line).max(0) as usize;
    TextLayout { bounds: Rect(SHEET.0,SHEET.1,width,height), body_width, top, line, visible, rows }
}
/// Rows already passed direct optical admission. Resolve only this corpse ID;
/// never substitute a different entity on the same floor square.
pub fn corpse_timing(run: &Run, row: &crate::render::enemy_list::GroundEntity) -> Option<String> {
    use crate::render::enemy_list::GroundKind;
    if row.kind!=GroundKind::Corpse { return None; }
    let actor=corpse_core::engine::actor(run,f64::from_bits(row.id))?;
    if !actor.dead.value_or(false) || (actor.x,actor.y)!=(row.x as f64,row.y as f64) { return None; }
    if run.floor().is_some_and(|f|corpse_core::revision51_stairs::blocks_revival(run,f,actor)) {
        return Some("Cannot resurrect on this tile.".into());
    }
    Some(match corpse_core::corpses::revival_window(actor,corpse_core::combat_pack_rules::current(run)) {
        Some((lo,hi)) if lo==hi => format!("Will resurrect in {lo} turn{}.", if lo==1 {""} else {"s"}),
        Some((lo,hi)) => format!("Will resurrect in {lo}-{hi} turns."),
        None => "Will not resurrect.".into(),
    })
}
pub fn corpse_hover(run:&Run,row:&crate::render::enemy_list::GroundEntity)->Option<inspection_ui::Report> {
    let timing=corpse_timing(run,row)?;
    Some(inspection_ui::Report {
        feature_hover:Some(inspection_ui::FeatureHover {
            title:row.name.clone(),description:timing,mechanics:Vec::new(),
        }),
        ..Default::default()
    })
}

/// Ground rows are already sight-gated. Keep the exact selected item, even
/// when the player is simultaneously standing on its square.
pub fn ground_hover(run:&Run,row:&crate::render::enemy_list::GroundEntity,
    terrain:Option<&corpse_core::vision::TerrainObservation>)->Option<inspection_ui::Report> {
    use crate::render::enemy_list::GroundKind;
    if row.kind==GroundKind::Corpse {return corpse_hover(run,row);}
    let (title,description)=match row.kind {
        GroundKind::Item=>{
            let Detail::Text{title,copy,..}=Detail::ground(run,row)? else{return None;};
            let copy=copy.strip_prefix(&title).and_then(|s|s.strip_prefix('\n')).unwrap_or(&copy);
            (title,copy.trim().to_owned())
        },
        GroundKind::Stair|GroundKind::Vent=>{
            let detail=terrain.map_or_else(||inspection_ui::observe_tile(run,row.x,row.y),
                |t|inspection_ui::observe_tile_with_terrain(run,row.x,row.y,t));
            (row.name.clone(),detail.scene)
        },
        GroundKind::Corpse=>unreachable!(),
    };
    Some(inspection_ui::Report {
        feature_hover:Some(inspection_ui::FeatureHover {title,description,mechanics:Vec::new()}),
        ..Default::default()
    })
}

// The Mote introductions in Connor's Augmented Apollyon Rulebook, pp. 13–44.
fn god_description(name: &str) -> Option<&'static str> {
    Some(match name {
        "SHRAIL" => "The butcher of gods. He tore apart his brothers and then himself. His corpse lies bathing in the blood of his kin.",
        "PELIAN" => "The long-dead king of desire — not the desires that run along your skin, but the ones that swim in your blood.",
        "ISHEILAH" => "The jester who lived in the heavens. In the night sky, held in constellation, stands the tree from which the old court hanged him.",
        "NUMO" => "The firstborn. Her mind splintered before her body, but her body splintered just the same.",
        "ETILL" => "One with the wind and the boundless sea. Snared by her brother, she suffocated in her own fathomless depths.",
        "URSA" => "The never-waking goddess. She lived and died in her sleep, her throat slit by her third born, whom she had conceived without knowledge.",
        "LICHOR" => "The gushing one. Survived the first five-hundred stabs, and then fifty-four stabs after that. He did not survive the five hundred fifty-fifth.",
        "GRISHA" => "Born a speck, small and frail. He ate and ate, and grew and grew.",
        "ANAVANI" => "The mother continuous, banished to her cave. Forgotten, cold, alone.",
        "MORAE" => "The sacrificial lamb, torn apart and spread to form the grass. Birthed whole, and remained so for not three days.",
        "DAWEL" => "The voiceless pariah. Born without a mouth, she died without eyes or limbs or family.",
        "KATIVE" => "The artist. The perfectionist stood thrice challenged, and once slain.",
        _ => return None,
    })
}

pub enum Detail {
    Enemy(inspection_ui::Report),
    Text { title:String, copy:String, actions:Option<ItemActions>, scroll:usize },
}
impl Detail {
    pub fn god(name: &str) -> Option<Self> {
        Some(Self::text(name.into(), god_description(name)?.into(), None))
    }

    pub fn text(title:String,copy:String,actions:Option<ItemActions>)->Self {
        Self::Text{title,copy,actions,scroll:0}
    }
    pub fn carried(run:&Run,item:&corpse_core::Item,actions:bool)->Self {
        let item_actions = if actions {
            match item.kind.as_str() {
                "ring" => Some(ItemActions::Ring(item.id)),
                "amulet" => Some(ItemActions::Amulet(item.id)),
                _ => None,
            }
        } else { None };
        Self::Text { title:pack::ground_name(run,item),copy:pack::describe_item(run,item),
            actions:item_actions,scroll:0 }
    }
    pub fn ground(run:&Run,row:&crate::render::enemy_list::GroundEntity)->Option<Self> {
        if row.kind==crate::render::enemy_list::GroundKind::Corpse {
            return corpse_timing(run,row).map(|copy|Self::text(row.name.clone(),copy,None));
        }
        if row.kind!=crate::render::enemy_list::GroundKind::Item{return None;}
        let r=crate::dream_ui::observation_run(run);
        let g=r.ground.get(&r.depth.to_string())?.iter().find(|g|
            g.item.id.to_bits()==row.id && (g.x,g.y)==(row.x as f64,row.y as f64)
                && crate::dream_ui::item_visible(&r,&g.item))?;
        if pack::floor_panel_amulet_tier(&r,&g.item).is_some() {
            let copy=pack::describe_item(&r,&g.item);
            // The item's full name is already in the title; keep the effect and energy text.
            let body=copy.split_once('\n').map_or(copy.as_str(),|(_,body)|body);
            return Some(Self::text(pack::floor_panel_name(&r,&g.item),body.to_owned(),None));
        }
        Some(Self::carried(&r,&g.item,false))
    }
    pub fn enemy(run:&Run,v:&View,index:usize)->Option<Self> {
        let actor=v.creatures.get(index)?;
        let cell=v.cells.iter().find(|c|c.actor_id==Some(actor.id))?;
        let mut report=v.terrain_snapshot.as_deref().map_or_else(
            || inspection_ui::observe_tile(run,cell.x,cell.y),
            |terrain|inspection_ui::observe_tile_with_terrain(run,cell.x,cell.y,terrain));
        report.item_hover.clear();
        report.creature.as_ref().is_some_and(|c|c.hover_available).then_some(Self::Enemy(report))
    }
    pub fn bounds(&self,p:&Painter)->Rect {
        match self { Self::Text{title,copy,actions,..} => layout(p,title,copy,*actions).bounds, Self::Enemy(_) => SHEET }
    }
    /// Text sheets use local sheet coordinates; pinned creatures use canvas coordinates.
    pub fn click_bounds(&self,p:&Painter,anchor:DetailAnchor)->Option<Rect> {
        match self {
            Self::Text{..}=>Some(self.bounds(p)),
            Self::Enemy(report)=>inspection_ui::pinned_hover_bounds(report,p,anchor),
        }
    }
    pub fn uses_sheet_coordinates(&self)->bool { matches!(self,Self::Text{..}) }
    pub fn click(&self,p:&Painter,x:i32,y:i32)->pack::PackAction {
        let Self::Text{title,copy,actions,..}=self else{return pack::PackAction::None;};
        let l=layout(p,title,copy,*actions);
        if l.close().contains(x,y) { return pack::PackAction::Close; }
        let Some(actions)=actions else{return pack::PackAction::None;};
        let [(drop,_),(throw,_)]=l.actions(*actions);
        if drop.contains(x,y){pack::PackAction::Command(Command::Drop{id:actions.id()})}
        else if throw.contains(x,y){pack::PackAction::Target(pack::PackTarget::Throw(actions.id()))}
        else{pack::PackAction::None}
    }
    pub fn scroll(&mut self,delta:i32) {
        if let Self::Text{scroll,..}=self { *scroll=if delta<0{scroll.saturating_sub(delta.unsigned_abs() as usize)}else{scroll.saturating_add(delta as usize)}; }
    }
    pub fn damage(&self,p:&Painter,anchor:DetailAnchor)->Option<crate::render::damage::Rect> {
        match self {
            Self::Enemy(_)=>{
                // Text height determines whether the card flips above the row.
                // Cover both possible orientations without wrapping the card twice.
                let upper=anchor.enemy_bounds(p,620);
                let lower=anchor.enemy_bounds(p,1);
                let y=upper.1.min(lower.1);
                let bottom=p.logical_height().min((upper.1+upper.3).max(lower.1+upper.3));
                p.logical_damage_rect(upper.0,y,upper.2,bottom-y)
            }
            Self::Text{..}=>p.detail_damage_rect(self.bounds(p),anchor),
        }
    }
    pub fn paint(&self,p:&mut Painter,anchor:DetailAnchor) {
        match self {
            Self::Enemy(report)=>inspection_ui::paint_pinned_hover(report,p,anchor),
            Self::Text{title,copy,actions,scroll} => {
                let l = layout(p,title,copy,*actions);
                p.anchored_sheet(l.bounds,anchor,|p|{
                    let Rect(x,y,w,h)=l.bounds;
                    p.rect(x,y,w,h,[20,17,29]);p.border(x,y,w,h,[111,88,131]);
                    let head = p.fit_text_role(Role::Headings,title,w-2*PAD-CLOSE_TITLE_SPACE,23);
                    p.text_role(Role::Headings,&head,x+PAD,y+18,23,GOLD);
                    crate::modal_ui::paint_close(p,l.bounds);
                    let clip=p.clip;
                    p.clip=Some((x+PAD,y+l.top,l.body_width,l.visible as i32*l.line));
                    let first=(*scroll).min(l.rows.len().saturating_sub(l.visible));
                    for (index,line) in l.rows.iter().skip(first).take(l.visible).enumerate() {
                        p.text_role(Role::Tooltips,line,x+PAD,y+l.top+index as i32*l.line,15,INK);
                    }
                    p.clip=clip;
                    if let Some(actions) = actions {
                        for (Rect(xx,yy,ww,hh),name) in l.actions(*actions) {
                            p.rect(xx,yy,ww,hh,[45,36,55]);p.border(xx,yy,ww,hh,[125,99,143]);
                            p.text_role(Role::Secondary,name,xx+12,yy+8,15,INK);
                        }
                    }
                    p.close_hint(x+PAD,y+h-24);
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::enemy_list::{GroundEntity,GroundKind};

    fn row(kind:GroundKind,id:f64,x:usize,y:usize)->GroundEntity {
        GroundEntity{hallucination:None,kind,x,y,id:id.to_bits(),name:"Floor item".into(),glyph:"!".into(),color:INK,distance:1.}
    }
    #[test]
    fn floor_panel_shows_exact_amulet_tiers_in_rows_and_details() {
        use corpse_core::revision50_amulet_effects::{make_amulet_for_revision,Effect};
        let mut r=corpse_core::startup::create_avatar_run("02-03-09:right-click-tests").unwrap();
        let (x,y,d)=(r.player.x,r.player.y,r.depth);
        r.ground_at_mut(d).clear();
        for (id,tier) in [(90_003.,1_u8),(90_004.,3_u8)] {
            let mut item=make_amulet_for_revision(Effect::Firebolt,id,52.).unwrap();
            if tier != 1 { item.amulet_tier=f64::from(tier).into(); }
            assert_eq!(pack::ground_name(&r,&item),"Firebolt Amulet");
            r.ground_at_mut(d).push(corpse_core::GroundItem{x,y,item,..Default::default()});
        }
        let v=crate::observe::observe(&r);
        for (id,tier) in [(90_003_f64,1),(90_004_f64,3)] {
            let row=v.ground_entities.iter().find(|row|row.kind==GroundKind::Item && row.id==id.to_bits()).unwrap();
            let expected=if tier==1 {"Firebolt Amulet +0"} else {"Firebolt Amulet +2"};
            assert_eq!(row.name,expected);
            let Detail::Text{title,copy,actions,..}=Detail::ground(&r,row).unwrap()
                else {panic!("not an item detail");};
            assert_eq!(title,expected);
            assert!(!copy.contains("Firebolt Amulet"));
            assert!(copy.contains("Amulet energy") && actions.is_none());
            let hover=ground_hover(&r,row,None).unwrap().feature_hover.unwrap();
            assert_eq!(hover.title,expected);
            assert_eq!(hover.description,copy.trim());
        }
    }
    #[test]
    fn ground_detail_uses_exact_clicked_item_without_revealing_potions() {
        let mut r=corpse_core::startup::create_avatar_run("02-03-09:right-click-tests").unwrap();
        let (x,y)=(r.player.x,r.player.y);
        let potion=corpse_core::Item{id:90_001.,name:"Unknown potion".into(),kind:"potion".into(),glyph:"!".into(),effect:"invisibility".to_owned().into(),..Default::default()};
        let ring=corpse_core::Item{id:90_002.,name:"Ring of Flight".into(),kind:"ring".into(),glyph:"=".into(),effect:"flight".to_owned().into(),..Default::default()};
        // Keep both on the same tile so selection must use item identity, not only coordinates.
        let d=r.depth;
        r.ground_at_mut(d).push(corpse_core::GroundItem{x,y,item:potion.clone(),..Default::default()});
        r.ground_at_mut(d).push(corpse_core::GroundItem{x,y,item:ring.clone(),..Default::default()});
        let Detail::Text{copy,actions,..}=Detail::ground(&r,&row(GroundKind::Item,potion.id,x as usize,y as usize)).unwrap() else {panic!("not an item detail");};
        assert_eq!(copy,pack::describe_item(&r,&potion));
        assert!(copy.to_lowercase().contains("invisibility"),"R52 makes ordinary potions known");
        assert!(actions.is_none());
        let mut legacy=r.clone();
        legacy.simulation_revision=49.0.into();
        legacy.known_potions.clear();
        let Detail::Text{copy,..}=Detail::ground(&legacy,&row(GroundKind::Item,potion.id,x as usize,y as usize)).unwrap() else {panic!("not a legacy item detail");};
        assert!(copy.contains("Might be:") && !copy.to_lowercase().contains("potion of invisibility"),
            "legacy tooltip lists possibilities without identifying the effect: {copy}");
        for kind in [GroundKind::Stair,GroundKind::Corpse,GroundKind::Vent] {
            assert!(Detail::ground(&r,&row(kind,ring.id,x as usize,y as usize)).is_none());
        }
        let ring_row=row(GroundKind::Item,ring.id,x as usize,y as usize);
        let hover=ground_hover(&r,&ring_row,None).unwrap().feature_hover.unwrap();
        assert_eq!(hover.title,pack::ground_name(&r,&ring));
        assert!(!hover.description.contains("Invisibility"));
        let legacy_hover=ground_hover(&legacy,&row(GroundKind::Item,potion.id,x as usize,y as usize),None)
            .unwrap().feature_hover.unwrap();
        assert!(legacy_hover.description.contains("Might be:"));
        let detail=Detail::ground(&r,&ring_row).unwrap();
        let p=Painter::new();
        let carried=Detail::carried(&r,&ring,true);
        let Detail::Text{title,copy,..}=&carried else { panic!("not a ring"); };
        let actions=ItemActions::Ring(ring.id);
        let [(drop,_),(throw,_)]=layout(&p,title,copy,Some(actions)).actions(actions);
        assert_eq!(detail.click(&p,drop.0+2,drop.1+2),pack::PackAction::None);
        assert_eq!(carried.click(&p,drop.0+2,drop.1+2),pack::PackAction::Command(Command::Drop{id:ring.id}));
        assert_eq!(carried.click(&p,throw.0+2,throw.1+2),pack::PackAction::Target(pack::PackTarget::Throw(ring.id)));
    }
    #[test]
    fn ring_detail_close_button_uses_docked_hit_geometry() {
        let r=corpse_core::startup::create_avatar_run("02-03-09:right-click-ring-close").unwrap();
        let ring=corpse_core::Item{id:90_004.,name:"Ring of Flight".into(),kind:"ring".into(),
            glyph:"=".into(),effect:"flight".to_owned().into(),..Default::default()};
        let mut p=Painter::new();
        let window=(1280_u32,720_u32);
        p.resize(window.0 as usize,window.1 as usize);
        p.set_responsive_canvas(true);
        for allow_actions in [true,false] {
            let detail=Detail::carried(&r,&ring,allow_actions);
            let Detail::Text{title,copy,actions,..}=&detail else{panic!("not a ring");};
            let l=layout(&p,title,copy,*actions);
            let close=l.close();
            let native=p.anchored_sheet(l.bounds,DetailAnchor::Dock,|p|
                p.logical_damage_rect(close.0,close.1,close.2,close.3).unwrap());
            let (x,y)=p.logical_point_for_detail(detail.bounds(&p),DetailAnchor::Dock,
                (native.x+native.w/2) as i32,(native.y+native.h/2) as i32,window);
            assert!(close.contains(x,y));
            assert_eq!(detail.click(&p,x,y),pack::PackAction::Close);
            assert_eq!(detail.click(&p,close.0-1,y),pack::PackAction::None);
            if let Some(actions)=actions {
                let [(drop,_),(throw,_)]=l.actions(*actions);
                assert_eq!(detail.click(&p,drop.0+2,drop.1+2),pack::PackAction::Command(Command::Drop{id:ring.id}));
                assert_eq!(detail.click(&p,throw.0+2,throw.1+2),pack::PackAction::Target(pack::PackTarget::Throw(ring.id)));
            }
        }
    }
    #[test]
    fn carried_amulet_actions_sit_below_copy_and_use_its_id() {
        let r=corpse_core::startup::create_avatar_run("02-03-09:right-click-amulet").unwrap();
        let item=corpse_core::revision50_amulet_effects::make_amulet_for_revision(
            corpse_core::revision50_amulet_effects::Effect::Firebolt, 90_003.,52.).unwrap();
        let p=Painter::new();
        let detail=Detail::carried(&r,&item,true);
        let Detail::Text{title,copy,actions:Some(actions),..}=&detail else { panic!("not a carried amulet"); };
        assert!(copy.contains("igniting"));
        for text in [copy.clone(),copy.repeat(30)] {
            let l=layout(&p,title,&text,Some(*actions));
            let [(drop,_),(throw,_)]=l.actions(*actions);
            assert!(drop.1>=l.bounds.1+l.top+l.visible.min(l.rows.len()) as i32*l.line);
            assert!(throw.1+throw.3 < l.bounds.1+l.bounds.3-24);
            assert!(throw.0>drop.0+drop.2);
        }
        let [(drop,_),(throw,_)]=layout(&p,title,copy,Some(*actions)).actions(*actions);
        assert_eq!(detail.click(&p,drop.0+2,drop.1+2),pack::PackAction::Command(Command::Drop{id:item.id}));
        assert_eq!(detail.click(&p,throw.0+2,throw.1+2),pack::PackAction::Target(pack::PackTarget::Throw(item.id)));
        assert_eq!(Detail::carried(&r,&item,false).click(&p,drop.0+2,drop.1+2),pack::PackAction::None);
    }

    #[test]
    fn corpse_detail_shows_the_remaining_window_for_that_body() {
        let mut r=corpse_core::startup::create_avatar_run("02-03-09:corpse-context").unwrap();
        let d=r.depth;
        let (x,y)=(r.player.x+1.,r.player.y);
        let id=r.next_id; r.next_id+=1.;
        let mut corpse=corpse_core::population::create_actor_revision("rat",id,x,y,false,52.).unwrap();
        corpse.dead=true.into();corpse.hp=0.;corpse.corpse_age=79.0.into();
        r.actors_at_mut(d).push(corpse);
        let entity=row(GroundKind::Corpse,id,x as usize,y as usize);
        let timing=corpse_timing(&r,&entity).unwrap();
        assert_eq!(timing,"Will resurrect in 82-679 turns.");
        let hover=corpse_hover(&r,&entity).unwrap();
        assert!(inspection_ui::hover_available(&hover));
        assert_eq!(hover.feature_hover.unwrap().description,timing);
        let Detail::Text{copy,actions,..}=Detail::ground(&r,&entity).unwrap() else {panic!("not corpse detail");};
        assert_eq!(copy,timing);
        assert!(actions.is_none());
        assert!(corpse_timing(&r,&row(GroundKind::Corpse,id,x as usize+1,y as usize)).is_none());
    }

}

#[cfg(test)]
mod god_lore_tests {
    use super::*;

    #[test]
    fn every_catalog_god_has_a_read_only_lore_panel() {
        let catalog: serde_json::Value =
            serde_json::from_str(include_str!("../assets/abilities.json")).unwrap();
        let gods = catalog["gods"].as_array().unwrap();
        assert_eq!(gods.len(), 12);
        for god in gods {
            let name = god["name"].as_str().unwrap();
            let Some(Detail::Text { title, copy, actions: None, .. }) = Detail::god(name) else {
                panic!("No lore panel for {name}");
            };
            assert_eq!(title, name);
            assert!(copy.len() > 20 && copy.ends_with('.') && !copy.contains("TODO"));
        }
        assert!(Detail::god("unknown").is_none());
    }
}
