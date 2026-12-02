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
            ("Potion of Magick","Choose an amulet to raise by one tier.",
                run.inventory.iter().filter(|i|loot_redesign::amulet_upgradeable(run,i)).map(|i|{
                    let name=pack::ground_name(run,i);
                    let cap=corpse_core::revision50_amulet_effects::item_spec_for_revision(i,run.simulation_revision.value_or(29.))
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

pub struct Engraving {started:f64,name:String,old:String,new:String}
impl Engraving {
    const ERASE:f64=235.;
    const DRAW:f64=650.;
    const HOLD:f64=205.;
    pub fn new(run:&Run,amulet:f64,now:f64)->Option<Self>{
        let item=run.inventory.iter().find(|i|i.id==amulet&&loot_redesign::amulet_upgradeable(run,i))?;
        let t=tier(item);
        Some(Self{started:now,name:pack::ground_name(run,item),
            old:if t>1{format!("+{}",t-1)}else{String::new()},new:format!("+{t}")})
    }
    pub fn expired(&self,now:f64)->bool {now-self.started>=Self::ERASE+Self::DRAW+Self::HOLD}
    pub fn bounds(p:&Painter)->Rect {modal_ui::dock_menu(modal_ui::map_menu_area(p.frame().map),380,154)}
    fn progress(&self,now:f64)->(bool,f64) {
        let clock=(now-self.started).max(0.);
        if clock<Self::ERASE{(false,1.-clock/Self::ERASE)}
        else {(true,((clock-Self::ERASE)/Self::DRAW).clamp(0.,1.))}
    }
    pub fn paint(&self,p:&mut Painter,now:f64) {
        let bounds=Self::bounds(p);let Rect(x,y,w,h)=bounds;
        frame(p,bounds,"Potion of Magick");
        let name=p.fit_text_role(Role::Inventory,&self.name,w-30,15);
        p.text_role(Role::Inventory,&name,x+15,y+47,15,INK);
        let (draw,ratio)=self.progress(now);
        let line=if draw{&self.new}else{&self.old};
        let points=engraving_points(line);
        let n=(ratio*points.len() as f64).ceil() as usize;
        let size=4;
        // Anchor both engravings to the same signed-number footprint.
        let left=x+w/2-(self.old.len().max(self.new.len()) as i32*6-1)*size/2;
        let top=y+h-52;
        for (i,(dx,dy)) in points.iter().copied().take(n).enumerate(){
            let (px,py)=(left+dx*size,top+dy*size);
            let heat=if draw && ratio<1. { ((i+5).saturating_sub(n) as f64 / 5.).clamp(0.,1.) } else {0.};
            let color=if !draw {[159,129,93]} else if heat>0. {
                [255,(56.+151.*heat) as u8,(22.+75.*heat) as u8]
            } else {[251,208,139]};
            if heat>0. {
                p.faint_line(px-1,py+size,px+size,py+size,[190,42,15],(156.*heat) as u8);
                p.faint_line(px-1,py-1,px+size,py-1,[251,98,31],(119.*heat) as u8);
            }
            p.rect(px,py,size-1,size-1,color);
        }
        if draw && ratio<1. && n>0 {
            let (dx,dy)=points[n-1];
            for i in 0..7 {
                let time=((now-self.started)/290.+i as f64*0.154).fract();
                let drift=(i as f64*2.1+time*3.2).sin()*time*12.;
                let sx=left+dx*size+drift.round() as i32;
                let sy=top+dy*size-((time*33.).round() as i32);
                let alpha=((1.-time)*64.) as u8;
                p.pixel(sx,sy,[170,143,123],alpha);
                p.pixel(sx+1,sy,[145,127,118],alpha/2);
                p.pixel(sx,sy+1,[145,127,118],alpha/2);
            }
        }
    }
}
fn engraving_points(text:&str)->Vec<(i32,i32)> {
    const DIGITS:[[u8;7];11]=[
        [14,17,19,21,25,17,14],[4,12,4,4,4,4,14],[14,17,1,2,4,8,31],
        [30,1,1,14,1,1,30],[2,6,10,18,31,2,2],[31,16,16,30,1,1,30],
        [6,8,16,30,17,17,14],[31,1,2,4,8,8,8],[14,17,17,14,17,17,14],
        [14,17,17,15,1,2,12],[0,4,4,31,4,4,0],
    ];
    let mut out=Vec::new();
    for (i,ch) in text.bytes().enumerate() {
        let index=match ch {b'0'..=b'9'=>(ch-b'0')as usize,b'+'=>10,_=>continue};
        for (y,row) in DIGITS[index].iter().enumerate() {
            for x in (0..5).map(|x|if y%2==0{x}else{4-x}) {
                if row & (16>>x)!=0 {out.push((i as i32*6+x,y as i32));}
            }
        }
    }
    out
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
        let engraving=Engraving::new(&r,a,0.).unwrap();
        assert!(corpse_core::engine::dispatch(&mut r,&c).unwrap().used_item);
        assert_eq!(r.inventory.iter().find(|i|i.id==a).unwrap().amulet_tier.value_or(1.),2.);
        assert_eq!(engraving.new,"+1");
        engraving.paint(&mut p,560.);
    }
    #[test]
    fn engraving_erases_then_draws_and_finishes() {
        let e=Engraving{started:0.,name:"Blinking Amulet".into(),old:"+9".into(),new:"+10".into()};
        assert_eq!(e.progress(0.),(false,1.));
        assert_eq!(e.progress(235.),(true,0.));
        assert_eq!(e.progress(560.),(true,0.5));
        assert_eq!(e.progress(885.),(true,1.));
        assert!(!e.expired(1089.));assert!(e.expired(1090.));
        assert!(engraving_points("+10").iter().any(|&(x,_)|x>=12));
        let mut p=Painter::new();
        for now in [117.,560.,885.] {e.paint(&mut p,now);}
    }
}
