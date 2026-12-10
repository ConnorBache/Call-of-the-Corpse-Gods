//! The choice panes are read-only until a command commits a drink. Escape never spends a potion.
use crate::{modal_ui::{self,Rect},pack,render::{Painter,GOLD,INK,MUTED},typography_ui::Role};
use corpse_core::{Command,Item,Run,loot_redesign};
use sdl2::{event::Event,keyboard::Keycode,mouse::MouseButton};

const PANEL:[u8;3]=[15,16,24];
const EDGE:[u8;3]=[112,85,57];
const ROW:i32=35;
const HEADER:i32=72;
const FOOTER:i32=34;
struct Choice {command:Command,label:String,value:String}
pub struct Dialog {
    rows:Vec<Choice>, title:&'static str, subtitle:&'static str,
    selected:usize, first:usize,
}
pub enum Input {Pass,Consumed,Cancel,Confirm(Command)}
pub fn supported(run:&Run,item:&Item)->bool {
    loot_redesign::current(run)&&loot_redesign::choice_potion(item).is_some()
}
pub fn no_target(run:&Run)->bool {
    !run.inventory.iter().any(|i|loot_redesign::amulet_upgradeable(run,i))
}
pub const NO_TARGET:&str="You have no amulet that Magick can improve.";

impl Dialog {
    pub fn begin(run:&Run,id:f64)->Option<Result<Self,&'static str>> {
        let item=run.inventory.iter().find(|i|i.id==id&&supported(run,i))?;
        let (title,subtitle,rows)=if item.effect.as_ref().is_some_and(|s|s=="power") {
            ("Potion of Power","Choose a permanent stat boost.",
                loot_redesign::power_choices(run).map(|(key,label,amount)|Choice{
                    command:Command::DrinkPower{id,stat:key.into()},label:label.into(),value:format!("+{amount}"),
                }).collect::<Vec<_>>())
        }else{
            ("Potion of Magick",if corpse_core::revision52_amulet_tiers::alternating(run) {
                    "Choose an amulet to upgrade and fully recharge."
                } else {"Choose an amulet to raise by one tier."},
                run.inventory.iter().filter(|i|loot_redesign::amulet_upgradeable(run,i)).map(|i|{
                    let name=pack::ground_name(run,i);
                    let cap=corpse_core::revision50_amulet_effects::item_spec_for_run(run,i)
                        .map_or(0.,|spec|spec.capacity);
                    let charge=i.amulet_state.as_ref().map_or(cap,|s|s.energy.min(cap));
                    let t=tier(i);
                    Choice{command:Command::DrinkMagick{id,amulet:i.id},
                        label:format!("{name} · {charge:.0} energy"),value:format!("+{} → +{t}",t-1)}
                }).collect::<Vec<_>>())
        };
        if rows.is_empty(){return Some(Err(NO_TARGET));}
        Some(Ok(Self{rows,title,subtitle,selected:0,first:0}))
    }
    fn capacity(&self,p:&Painter)->usize {
        let area=modal_ui::map_menu_area(p.frame().map);
        (((area.3-HEADER-FOOTER)/ROW).max(1) as usize).min(self.rows.len())
    }
    pub fn bounds(&self,p:&Painter)->Rect {
        let area=modal_ui::map_menu_area(p.frame().map);
        modal_ui::dock_menu(area,440,HEADER+FOOTER+self.capacity(p) as i32*ROW)
    }
    fn row(&self,p:&Painter,index:usize)->Rect {
        let b=self.bounds(p);Rect(b.0+14,b.1+HEADER+index as i32*ROW,b.2-28,ROW-4)
    }
    fn close(&self,p:&Painter)->Rect {
        let b=self.bounds(p);Rect(b.0+b.2-41,b.1+11,28,28)
    }
    fn first(&self,p:&Painter)->usize {self.first.min(self.rows.len()-self.capacity(p))}
    fn select(&mut self,p:&Painter,index:usize){
        self.selected=index.min(self.rows.len()-1);
        let capacity=self.capacity(p);
        if self.selected<self.first {self.first=self.selected;}
        if self.selected>=self.first+capacity{self.first=self.selected+1-capacity;}
        self.first=self.first(p);
    }
    pub fn event(&mut self,event:&Event,p:&Painter)->Input {
        match *event {
            Event::Quit{..}|Event::Window{..}=>Input::Pass,
            Event::KeyDown{keycode:Some(Keycode::Escape),..}=>Input::Cancel,
            Event::KeyDown{keycode:Some(Keycode::Return|Keycode::KpEnter),repeat:false,..}
                =>Input::Confirm(self.rows[self.selected].command.clone()),
            Event::KeyDown{keycode:Some(Keycode::Up),..}=>{
                self.select(p,self.selected.saturating_sub(1));Input::Consumed
            }
            Event::KeyDown{keycode:Some(Keycode::Down),..}=>{
                self.select(p,self.selected+1);Input::Consumed
            }
            Event::KeyDown{keycode:Some(Keycode::Home),..}=>{self.select(p,0);Input::Consumed}
            Event::KeyDown{keycode:Some(Keycode::End),..}=>{self.select(p,self.rows.len()-1);Input::Consumed}
            Event::MouseMotion{x,y,..}=>{
                for i in 0..self.capacity(p) {
                    if self.row(p,i).contains(x,y){self.selected=self.first(p)+i;break;}
                }
                Input::Consumed
            }
            Event::MouseWheel{y,..}=>{
                let limit=self.rows.len()-self.capacity(p);
                self.first=self.first(p).saturating_add_signed(-(y as isize)).min(limit);
                self.selected=self.selected.clamp(self.first,self.first+self.capacity(p)-1);
                Input::Consumed
            }
            Event::MouseButtonDown{x,y,mouse_btn:MouseButton::Left,..}=>{
                if self.close(p).contains(x,y)||!self.bounds(p).contains(x,y){return Input::Cancel;}
                for i in 0..self.capacity(p) {
                    if self.row(p,i).contains(x,y){return Input::Confirm(self.rows[self.first(p)+i].command.clone());}
                }
                Input::Consumed
            }
            Event::MouseButtonDown{x,y,mouse_btn:MouseButton::Right,..}
                if !self.bounds(p).contains(x,y)=>Input::Cancel,
            _=>Input::Consumed,
        }
    }
    pub fn paint(&self,p:&mut Painter) {
        let b=self.bounds(p);
        let Rect(x,y,_,h)=b;
        frame(p,b,self.title);
        p.text_role(Role::Secondary,self.subtitle,x+15,y+45,13,MUTED);
        let Rect(cx,cy,cw,ch)=self.close(p);
        p.rect(cx,cy,cw,ch,[34,30,37]);p.border(cx,cy,cw,ch,EDGE);
        p.text("×",cx+8,cy+4,16,INK);
        let first=self.first(p);
        for i in 0..self.capacity(p) {
            let row=&self.rows[first+i];
            let Rect(rx,ry,rw,rh)=self.row(p,i);
            let selected=self.selected==first+i;
            p.rect(rx,ry,rw,rh,if selected {[52,38,31]} else {[25,25,35]});
            p.border(rx,ry,rw,rh,if selected {GOLD} else {[57,51,57]});
            let value_x=rx+rw-10-p.widest_text_line(Role::Inventory,&row.value,14);
            let label=p.fit_text_role(Role::Inventory,&row.label,(value_x-rx-22).max(1),14);
            p.text_role(Role::Inventory,&label,rx+10,ry+6,14,INK);
            p.text_role(Role::Inventory,&row.value,value_x,ry+6,14,GOLD);
        }
        p.text_role(Role::Secondary,"↑/↓ Select · Enter Confirm · Esc Cancel",x+15,y+h-25,11,MUTED);
    }
}
fn frame(p:&mut Painter,Rect(x,y,w,h):Rect,title:&str) {
    p.rect(x,y,w,h,PANEL);p.border(x,y,w,h,EDGE);
    p.rect(x+1,y+1,w-2,2,GOLD);
    p.text_role(Role::Primary,title,x+15,y+14,19,GOLD);
}
fn tier(i:&Item)->u8 {i.amulet_tier.value_or(1.) as u8}

/// Presentation only: a committed upgrade never delays the game command.
#[derive(Clone, Copy, Debug)]
pub struct MagickNova { pub item: f64, pub old_tier: u8, started: Option<f64> }
impl MagickNova {
    /// Leave the old number readable for a beat after the picker closes.
    const LEAD: f64 = 85.;
    const MASK: f64 = 90.;
    fn event() -> &'static corpse_core::events::PresentationEvent {
        use corpse_core::events::{AnimationCue, Delivery, EventPoint, PresentationEvent, Stage};
        static WAVE: std::sync::OnceLock<PresentationEvent> = std::sync::OnceLock::new();
        WAVE.get_or_init(|| {
            let center = EventPoint { x: 0., y: 0. };
            PresentationEvent {
                kind: "animation".into(), from: None, to: center.clone(),
                glyph: None, color: None, label: None, depth: 0.,
                animation: Some(AnimationCue {
                    proposal: "magick-hud".into(), style: "nova-orange-small".into(),
                    stage: Stage::Special, action: 0,
                    cells: corpse_core::animation_shapes::nova_cells(&center, 2),
                    delivery: Delivery::Local, surface: None, item_id: None,
                    hide_actor: None, arrival_steps: None,
                }),
            }
        })
    }
    pub fn new(run: &Run, id: f64) -> Option<Self> {
        let item = run.inventory.iter().find(|i| i.id == id && loot_redesign::amulet_upgradeable(run, i))?;
        Some(Self { item: id, old_tier: tier(item), started: None })
    }
    pub fn elapsed(&mut self, now: f64) -> f64 { (now - *self.started.get_or_insert(now)).max(0.) }
    pub fn done(age: f64) -> bool {
        age >= Self::LEAD + crate::divine_animation_shapes::duration(Self::event()).unwrap()
    }
    pub fn shown_tier(&self, age: f64, committed: Option<u8>) -> Option<u8> {
        if age < Self::LEAD { Some(self.old_tier) }
        else if age < Self::LEAD + Self::MASK { None }
        else { committed }
    }
    /// Each detached HUD cell uses the same 2:3 shape as the map cells,
    /// with the center cell big enough to completely cover the tier suffix.
    fn cell(label: Rect) -> Rect {
        let w = (label.2 + 4).max(12);
        let h = w * 3 / 2;
        Rect(label.0 + (label.2-w)/2,label.1 + (label.3-h)/2,w,h)
    }
    pub fn bounds(label: Rect) -> Rect {
        let Rect(x,y,w,h)=Self::cell(label);
        // Radius two + up to two margin cells in the shared lobed envelope.
        Rect(x-w*4,y-h*4,w*9,h*9)
    }
    fn tiles(age: f64) -> Vec<crate::effects::Tile> {
        crate::divine_animation_shapes::tiles(Self::event(),age-Self::LEAD,false,[255,145,30]).unwrap_or_default()
    }
    /// O(C² + 8C log C) and O(C) scratch for the same cellular arrival
    /// field as the map. C is bounded by the authored 9×9 envelope.
    pub fn paint(p: &mut Painter, age: f64, label: Rect) {
        let Rect(x,y,w,h)=Self::cell(label);
        for tile in Self::tiles(age) {
            let field = tile.color.map(|c| (c as f64 * tile.field_strength).round() as u8);
            p.blend_rect(x+tile.x*w,y+tile.y*h,w,h,field,(tile.light*255.).round() as u8);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn key(key:Keycode)->Event {
        Event::KeyDown{timestamp:0,window_id:0,keycode:Some(key),scancode:None,keymod:sdl2::keyboard::Mod::NOMOD,repeat:false}
    }
    fn run()->Run {
        let mut r=corpse_core::startup::create_avatar_run("0-3-6:loot-choice-ui").unwrap();
        r.offers.clear();r.actors_at_mut(r.depth).clear();r.inventory.clear();
        r
    }
    fn potion(run:&mut Run,effect:&str)->f64 {
        let id=run.next_id;run.next_id+=1.;
        run.inventory.push(Item{id,kind:"potion".into(),effect:effect.to_owned().into(),
            name:corpse_core::revision50_item_knowledge::potion_name(effect).unwrap().into(),
            identified:true.into(),glyph:"!".into(),..Default::default()});
        id
    }
    #[test]
    fn picker_cancels_without_drinking_and_commits_selected_effect() {
        let mut r=run();let id=potion(&mut r,"power");
        let mut view=pack::PackView::observe(&r);
        let mut p=Painter::new();
        let before=r.tick;
        let mut dialog=None;
        let mut notice=String::new();
        assert!(crate::begin_loot_choice(&pack::PackAction::Command(Command::Use{id}),&mut view,&r,&mut dialog,&mut notice));
        let mut dialog=dialog.unwrap();
        assert_eq!(dialog.rows.iter().map(|row|row.value.as_str()).collect::<Vec<_>>(),
            ["+6","+5","+6","+32","+2","+30"]);
        dialog.paint(&mut p);
        assert!(matches!(dialog.event(&key(Keycode::Escape),&p),Input::Cancel));
        assert_eq!(before,r.tick);
        assert!(r.inventory.iter().any(|i|i.id==id));
        dialog.event(&key(Keycode::Down),&p);
        let Input::Confirm(selection)=dialog.event(&key(Keycode::Return),&p) else {panic!("Enter did not select Power option")};
        let accuracy=r.player.stats.accuracy;
        assert_eq!(selection,Command::DrinkPower{id,stat:"accuracy".into()});
        assert!(corpse_core::engine::dispatch(&mut r,&selection).unwrap().used_item);
        assert_eq!(r.player.stats.accuracy,accuracy+5.);
        assert_eq!(corpse_core::combat::effective_stats(&r,&r.player).accuracy,
            corpse_core::combat::integer_stat(accuracy)+5.);
        assert!(!r.inventory.iter().any(|i|i.id==id));
    }
    #[test]
    fn magick_lists_only_upgradeable_amulets_and_selects_by_id() {
        use corpse_core::revision50_amulet_effects::{make_amulet,Effect};
        let mut r=run();let id=potion(&mut r,"magick");
        let a=r.next_id;r.next_id+=2.;
        r.inventory.push(make_amulet(Effect::Lightning,a).unwrap());
        let mut full=make_amulet(Effect::Firebolt,a+1.).unwrap();
        full.amulet_tier=100.0.into();r.inventory.push(full);
        let mut p=Painter::new();
        let mut d=Dialog::begin(&r,id).unwrap().unwrap();
        assert_eq!(d.rows.len(),1);d.paint(&mut p);
        let row=d.row(&p,0);
        let click=Event::MouseButtonDown{timestamp:0,window_id:0,which:0,mouse_btn:MouseButton::Left,clicks:1,x:row.0+4,y:row.1+5};
        let Input::Confirm(c)=d.event(&click,&p) else {panic!("click did not confirm")};
        assert_eq!(c,Command::DrinkMagick{id,amulet:a});
        let nova=MagickNova::new(&r,a).unwrap();
        assert!(corpse_core::engine::dispatch(&mut r,&c).unwrap().used_item);
        assert_eq!(r.inventory.iter().find(|i|i.id==a).unwrap().amulet_tier.value_or(1.),2.);
        assert_eq!(nova.old_tier,1);
        assert_eq!(nova.item,a);
    }
    #[test]
    fn magick_nova_uses_the_map_wave_and_swaps_under_its_center() {
        let mut nova=MagickNova{item:17.,old_tier:10,started:None};
        assert_eq!(nova.elapsed(900.),0.); // Late action/autosave cannot skip the start.
        let age=nova.elapsed(984.);
        assert_eq!(nova.shown_tier(age,Some(11)),Some(10));
        assert!(MagickNova::tiles(84.).is_empty());
        let age=nova.elapsed(985.);
        assert_eq!(nova.shown_tier(age,Some(11)),None);
        let peak=MagickNova::tiles(85.);
        assert_eq!(peak.len(),1);
        assert_eq!((peak[0].x,peak[0].y,peak[0].light),(0,0,0.95));
        let age=nova.elapsed(1075.);
        assert_eq!(nova.shown_tier(age,Some(11)),Some(11));
        assert!(MagickNova::tiles(590.).iter().any(|t|t.x.abs().max(t.y.abs())>=2));
        assert!(MagickNova::done(1285.));
        assert!(MagickNova::tiles(1285.).is_empty());
    }
}
