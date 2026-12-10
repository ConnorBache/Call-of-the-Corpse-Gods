//! Outposts: one saved room footprint, shared by the garrison.
use crate::{Actor, Floor, Item, Run, engine::{self, EngineError}};
use serde::{Deserialize,Serialize};
use std::collections::{BTreeSet,VecDeque};

pub const CRYSTAL:&str="energy crystal";
pub const ELIXIR:&str="temporary immortality";
pub const ELIXIR_NAME:&str="Elixir of Temporary Immortality";
pub const ELIXIR_DESCRIPTION:&str="An elixir which stoppers death for 20 turns sloshes inside.";
pub const IMMORTAL_UNTIL:&str="temporaryImmortalityUntil";
pub const DESCRIPTION:&str="Crushing this rare and valuable crystal restores 150 energy.";
pub(crate) const ROOM:&str="hemogoblinOutpostRoom";
pub(crate) const ENGAGED:&str="hemogoblinOutpostEngaged";
pub(crate) const HEMOMANCER:&str="hemogoblin-bloodmancer";
pub(crate) const HEART_LIMIT:usize=3;
pub(crate) const WITCH:&str="witch";
pub(crate) const PALES:[&str;6]=["pale:Breather","pale:Screamer","pale:Biter","pale:Biter","pale:Spitter","pale:Spitter"];
pub(crate) const GREATER_PALES:[&str;6]=["pale:Greater Breather","pale:Greater Screamer","pale:Greater Biter","pale:Greater Biter","pale:Greater Spitter","pale:Greater Spitter"];

pub(crate) fn heartless(species:&str, remaining:&mut usize)->bool{
    if matches!(species,"horn-3"|"horn-5"|"horn-7"|
        "pale:Breather"|"pale:Screamer"|"pale:Greater Breather"|"pale:Greater Screamer"){return false;}
    if species!=HEMOMANCER||*remaining==0{return true;}
    *remaining-=1;
    false
}

pub(crate) fn crystal(id:f64)->Item {
    Item{id,name:"Energy Crystal".into(),kind:"potion".into(),glyph:"♦".into(),
        effect:CRYSTAL.to_owned().into(),identified:true.into(),..Default::default()}
}

pub(crate) fn elixir(id:f64)->Item {
    Item{id,name:ELIXIR_NAME.into(),kind:"potion".into(),glyph:"!".into(),effect:ELIXIR.to_owned().into(),
        identified:true.into(),..Default::default()}
}
pub(crate) fn reward(item:&Item)->bool{
    item.kind=="potion" && item.effect.as_ref().is_some_and(|e|matches!(e.as_str(),CRYSTAL|ELIXIR))
}
pub fn immortality_turns(r:&Run,a:&Actor)->f64{
    (a.id==r.player.id).then(||crate::engine::condition(a,IMMORTAL_UNTIL))
        .filter(|until|*until>0. && *until>=r.tick)
        .map_or(0.,|until|(until-r.tick).max(0.)+f64::from(r.resolving_tick.value_or(false) as u8))
}
pub(crate) fn immortal(r:&Run,id:f64)->bool{
    id==r.player.id && r.status=="playing" && immortality_turns(r,&r.player)>0.
}

#[derive(Debug,Clone,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GuardRoom {
    cells:BTreeSet<usize>,
    // Sorted doorway/entrance flank pairs; both are inside the room.
    flanks:Vec<(usize,[usize;2])>,
    #[serde(default, skip_serializing_if="Option::is_none")]
    pub(crate) crystal_id:Option<f64>,
    #[serde(default, skip_serializing_if="Option::is_none")]
    pub(crate) queen_id:Option<f64>,
    #[serde(default, skip_serializing_if="Option::is_none")]
    pub(crate) amulet_id:Option<f64>,
}

fn cell(f:&Floor,x:i32,y:i32)->Option<usize> {
    (x>=0 && y>=0 && (x as usize)<f.width() && (y as usize)*f.width()<f.tiles.len())
        .then(||y as usize*f.width()+x as usize)
}
fn xy(f:&Floor, i:usize)->(i32,i32){((i%f.width()) as i32,(i/f.width()) as i32)}
impl GuardRoom {
    pub(crate) fn valid(&self,f:&Floor)->bool{
        !self.cells.is_empty() && self.cells.iter().all(|&i|i<f.tiles.len())
            && self.queen_id.is_none_or(|id|id.is_finite() && id>0. && id.fract()==0. && self.crystal_id.is_none())
            && self.amulet_id.is_none_or(|id|id.is_finite() && id>0. && id.fract()==0.
                && self.crystal_id.is_none() && self.queen_id.is_none())
            && self.flanks.iter().all(|(i,pair)|*i<f.tiles.len()
                && !self.cells.contains(i) && pair[0]!=pair[1]
                && pair.iter().all(|j|self.cells.contains(j)))
    }
    pub(crate) fn new(f:&Floor, cells:Vec<usize>)->Self {
        let cells:BTreeSet<_>=cells.into_iter().collect();
        let mut flanks=Vec::new();
        // Doors and doorless forest entrances use the same geometry.
        for &i in &cells {
            let (x,y)=xy(f,i);
            for (dx,dy) in [(0,1),(1,0),(0,-1),(-1,0)] {
                let Some(exit)=cell(f,x+dx,y+dy) else {continue;};
                if cells.contains(&exit) || !matches!(f.tiles[exit].as_str(),"floor"|"grass"|"shallow-water")
                    && !f.doors.as_ref().is_some_and(|d|d.contains_key(&exit.to_string())) {continue;}
                let (Some(left),Some(right))=(cell(f,x+dy,y-dx),cell(f,x-dy,y+dx)) else {continue;};
                let covered=|side:usize|{let (sx,sy)=xy(f,side);cell(f,sx+dx,sy+dy)
                    .is_some_and(|p|matches!(f.tiles[p].as_str(),"wall"|"tree"))};
                if [left,right].iter().all(|p| cells.contains(p) && covered(*p)
                    && matches!(f.tiles[*p].as_str(),"floor"|"grass"|"shallow-water")) {
                    let mut pair=[left,right]; pair.sort_unstable(); flanks.push((exit,pair));
                }
            }
        }
        flanks.sort_unstable();flanks.dedup();
        Self{cells,flanks,crystal_id:None,queen_id:None,amulet_id:None}
    }
}

/// Match the reward before stack merging can change its inventory identity.
/// Older development saves used one unlinked crystal inside the same room.
pub(crate) fn reward_taken(r:&mut Run,item:&Item,x:f64,y:f64){
    let potion=reward(item);
    if !potion && item.kind!="amulet"{return;}
    let Some(f)=r.floor()else{return;};
    let Some(rooms)=f.outpost_rooms.as_ref()else{return;};
    let at=crate::portals::cell(f,x,y);
    let room=rooms.iter().find(|(_,room)|if potion{room.crystal_id==Some(item.id)}else{room.amulet_id==Some(item.id)})
        .or_else(||rooms.iter().find(|(_,room)|potion && room.crystal_id.is_none() && room.queen_id.is_none()
            && room.amulet_id.is_none() && at.is_some_and(|i|room.cells.contains(&i))))
        .map(|(&room,_)|room);
    if let Some(room)=room{
        // The room record owns the behavior; removing it releases all linked
        // guards at once, without changing their allegiance or heart status.
        let f=r.floor_mut().unwrap();
        f.outpost_rooms.as_mut().unwrap().remove(&room);
        f.dirty=true;
    }
}

pub(crate) fn room<'a>(r:&'a Run,a:&Actor)->Option<&'a GuardRoom>{
    let id=*a.conditions.get(ROOM)?;
    if id<1. || id.fract()!=0. || id as usize%10000==0 || id as usize/10000!=r.depth as usize {return None;}
    let site = r.floor()?.outpost_rooms.as_ref()?.get(&(id as usize%10000-1))?;
    if site.queen_id.is_some_and(|queen|
        engine::actor(r,queen).is_none_or(|q|q.dead.value_or(false) || q.hp<=0.)) {return None;}
    Some(site)
}
pub fn guards(r:&Run,a:&Actor)->bool{
    !a.dead.value_or(false) && a.state!="ally" && room(r,a).is_some()
}
fn weak_player(r:&Run,a:&Actor)->bool{
    r.player.hp>0. && r.player.hp<r.player.max_hp*0.2 && r.player.x>=0. && r.player.y>=0.
        && crate::dreamwalking::same_plane(r,a,&r.player)
}
pub fn may_chase(r:&Run,a:&Actor)->bool{!guards(r,a)||weak_player(r,a)}

/// Ordinary-speed and haste movement share this room-bounded search. Occupancy
/// is built once; orthogonal search visits each free room cell at most once.
pub(crate) fn hold(r:&mut Run,a:&Actor,target:Option<&Actor>,bonus:bool)->Result<bool,EngineError>{
    if may_chase(r,a){return Ok(false);}
    let f=r.floor().unwrap();
    let g=room(r,a).unwrap();
    let Some(start)=cell(f,a.x as i32,a.y as i32) else {return Ok(true);};
    let is_inside=|b:&Actor|cell(f,b.x as i32,b.y as i32).is_some_and(|p|g.cells.contains(&p));
    let threat=target.filter(|b|is_inside(b));
    let player_inside=is_inside(&r.player);
    if let Some(b)=threat{
        engine::actor_mut_trusted(r,a.id).unwrap().conditions.insert(ENGAGED.into(),1.);
        if engine::ai_outpost_attack(r,a,b,bonus)? {return Ok(true);}
    }
    let f=r.floor().unwrap();
    let g=room(r,a).unwrap();
    let (ax,ay)=xy(f,start);
    let interest=threat.map(|b|(b.x as i32,b.y as i32)).unwrap_or((r.player.x as i32,r.player.y as i32));
    if !g.cells.contains(&start){
        // A guard that chased a critically injured player returns after healing.
        let home=g.cells.iter().filter(|&&i|f.tiles.get(i).is_some_and(|t|matches!(t.as_str(),"floor"|"grass"|"shallow-water")))
            .map(|&i|xy(f,i)).min_by_key(|&(x,y)|(x.abs_diff(ax)+y.abs_diff(ay),y,x));
        if let Some((x,y))=home {
            if let Some(d)=engine::creature_path_step(r,a.id,crate::movement::Point{x,y}) {
                engine::move_actor(r,a.id,d.x as f64,d.y as f64,bonus)?;
            }
        }
        return Ok(true);
    }
    let occupants:BTreeSet<_>=std::iter::once(&r.player).chain(r.actors_at(r.depth))
        .filter(|b|b.id!=a.id && !b.dead.value_or(false) && crate::dreamwalking::same_plane(r,a,b))
        .filter_map(|b|cell(f,b.x as i32,b.y as i32)).collect();
    let mut targets=if threat.is_some(){
        crate::movement::DIRECTIONS.iter().filter_map(|d|cell(f,interest.0+d.x,interest.1+d.y)).collect::<Vec<_>>()
    }else if a.conditions.contains_key(ENGAGED) && !player_inside && r.player.x>=0. && r.player.y>=0. {
        g.flanks.iter().filter(|(i,_)|f.tiles.get(*i).is_some_and(|t| !matches!(t.as_str(),"wall"|"tree"|"chasm"|"lava")))
            .min_by_key(|(i,_)|{let (x,y)=xy(f,*i);(x.abs_diff(interest.0)+y.abs_diff(interest.1),*i)})
            .map_or_else(Vec::new,|(_,pair)|pair.to_vec())
    }else{vec![]};
    targets.retain(|p|g.cells.contains(p)&&!occupants.contains(p));
    if targets.contains(&start)||targets.is_empty(){return Ok(true);}
    let mut q=VecDeque::from([(start,None)]);
    let mut seen=BTreeSet::from([start]);
    let mut step=None;
    while let Some((i,first))=q.pop_front(){
        if targets.contains(&i){step=first;break;}
        let (x,y)=xy(f,i);
        for (dx,dy) in [(0,1),(1,0),(0,-1),(-1,0)] {
            let (nx,ny)=(x+dx,y+dy);
            let Some(next)=cell(f,nx,ny)else{continue;};
            if !g.cells.contains(&next)||occupants.contains(&next)||!seen.insert(next)
                || !matches!(f.tiles[next].as_str(),"floor"|"grass"|"shallow-water")
                || crate::impact_traps::creature_hazard_at(r,a,next)
                || crate::portals::step_options(r,a,nx as f64,ny as f64).as_slice()!=[(nx as f64,ny as f64)]
                {continue;}
            q.push_back((next,first.or(Some((nx,ny)))));
        }
    }
    if let Some((x,y))=step{
        if engine::can_traverse(r,a,x as f64,y as f64){engine::move_actor(r,a.id,(x-ax) as f64,(y-ay) as f64,bonus)?;}
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outpost_garrison_fills_doorway_flank_and_uses_strict_threshold() {
        let mut r:Run=serde_json::from_str(include_str!("../../../fixtures/avatar-room-v1.json")).unwrap();
        r.simulation_revision=52.0.into();
        let width=r.floor().unwrap().width();
        let room_cells:Vec<_>=(8..=12).flat_map(|y|(8..=12).map(move |x|y*width+x)).collect();
        let entrance=10*width+7;
        let mut guard=crate::population::create_actor_revision("hemogoblin",900.,10.,9.,false,52.).unwrap();
        guard.conditions.insert(ROOM.into(),r.depth*10000.0+1.);
        guard.conditions.insert(ENGAGED.into(),1.);
        let f=r.floor_mut().unwrap();
        for t in &mut f.tiles{*t="wall".into();}
        for &i in &room_cells{f.tiles[i]="floor".into();}
        for i in entrance-2..=entrance{f.tiles[i]="floor".into();}
        let site=GuardRoom::new(f,room_cells);
        assert_eq!(site.flanks,vec![(entrance,[9*width+8,11*width+8])]);
        f.outpost_rooms=std::collections::BTreeMap::from([(0,site)]).into();
        r.player.x=5.;r.player.y=10.;r.player.max_hp=100.;r.player.hp=20.;
        let depth=r.depth;
        r.actors_at_mut(depth).clear();
        r.actors_at_mut(depth).push(guard);
        for _ in 0..4 {
            let a=engine::actor(&r,900.).unwrap().clone();
            assert!(hold(&mut r,&a,None,false).unwrap());
        }
        let a=engine::actor(&r,900.).unwrap().clone();
        assert_eq!((a.x,a.y),(8.,9.));
        assert!(!crate::vision::line_of_sight(&r,&r.player,&a));
        let save=serde_json::to_vec(&r).unwrap();
        let mut r:Run=serde_json::from_slice(&save).unwrap();
        assert!(!may_chase(&r,&a));
        r.player.hp=19.;
        assert!(may_chase(&r,&a));
    }

    #[test]
    fn outpost_hearts_belong_to_no_more_than_three_hemomancers() {
        let mut remaining=HEART_LIMIT;
        for _ in 0..40 {assert!(heartless("hemogoblin",&mut remaining));}
        assert_eq!(remaining,3);
        let can_drop=(0..12).filter(|_|!heartless(HEMOMANCER,&mut remaining)).count();
        assert_eq!(can_drop,3);
    }

    #[test]
    fn corn_outpost_elixir_clamps_damage_and_expires_after_twenty_world_turns() {
        let mut r:Run=serde_json::from_str(include_str!("../../../fixtures/avatar-room-v1.json")).unwrap();
        r.simulation_revision=52.0.into();
        r.player.hp=15.;
        r.player.max_hp=100.;
        r.inventory.clear();
        r.inventory.push(elixir(900.));
        let (id,x,y)=(r.player.id,r.player.x,r.player.y);
        let first=r.tick;
        assert_eq!(crate::revision50_item_knowledge::display_name(&r,&r.inventory[0]),ELIXIR_NAME);
        assert!(crate::revision50_item_knowledge::potion_description_for_run(&r,&r.inventory[0]).ends_with(ELIXIR_DESCRIPTION));
        assert!(crate::potions::apply(&mut r,0,x,y,false).unwrap());
        assert_eq!(immortality_turns(&r,&r.player),20.);
        r.resolving_tick=true.into();
        for step in 1..=20{
            r.tick=first+f64::from(step);
            engine::damage_environment(&mut r,id,1000.,None,"poison",true).unwrap();
            assert_eq!(r.player.hp,1.);
            assert_eq!(r.status,"playing");
        }
        r.tick+=1.;
        engine::damage_environment(&mut r,id,1000.,None,"poison",true).unwrap();
        assert_eq!(r.status,"dead");
    }

    #[test]
    fn outpost_crystal_restores_150_and_uses_the_authored_name_and_copy() {
        let mut r:Run=serde_json::from_str(include_str!("../../../fixtures/avatar-room-v1.json")).unwrap();
        r.simulation_revision=52.0.into();
        r.player.energy=0.;
        r.player.stats.max_energy=200.;
        let item=crystal(900.);
        assert_eq!(item.glyph,"♦");
        assert_eq!(crate::revision50_item_knowledge::display_name(&r,&item),"Energy Crystal");
        assert!(crate::revision50_item_knowledge::potion_description_for_run(&r,&item).ends_with(DESCRIPTION));
        r.inventory.clear();
        r.inventory.push(item);
        let (x,y)=(r.player.x,r.player.y);
        assert!(crate::potions::apply(&mut r,0,x,y,false).unwrap());
        assert_eq!(r.player.energy,150.);
    }
}
