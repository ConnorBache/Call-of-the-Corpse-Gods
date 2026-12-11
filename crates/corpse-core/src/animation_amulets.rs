//! Presentation-only receipts for actual R50 amulet outcomes under R52.
use crate::{Actor,Run,events::{self,EventPoint,Stage},revision50_amulet_effects::Effect};
pub fn key(kind:Effect)->&'static str {match kind{Effect::Lightning=>"A01",Effect::Firebolt=>"A02",Effect::Poison=>"A03",Effect::Iceblast=>"A04",Effect::Acid=>"A05",Effect::Blinking=>"A06"}}
pub fn route(r:&Run,source:&Actor,kind:Effect,points:&[crate::movement::Point],impact:Option<crate::movement::Point>){
    let mut cells:Vec<_>=points.iter().map(|p|EventPoint{x:p.x as f64,y:p.y as f64}).collect();
    if let Some(p)=impact{cells.push(EventPoint{x:p.x as f64,y:p.y as f64});}
    let style=match kind{Effect::Lightning=>"bolt",Effect::Firebolt=>"ember",Effect::Poison=>"dart",Effect::Acid=>"glob",_=>"ripple"};
    if matches!(kind,Effect::Lightning|Effect::Firebolt|Effect::Poison|Effect::Acid|Effect::Iceblast|Effect::Blinking){
        events::travel(r,source,key(kind),style,&cells,events::Delivery::Magic,None);
    }else{events::cue(r,source,key(kind),style,Stage::Travel,&cells);}
    if kind!=Effect::Firebolt {if let Some(p)=cells.last(){events::cue(r,source,key(kind),"spark",Stage::Impact,std::slice::from_ref(p));}}
}
pub fn outcome(r:&Run,before:&Actor,kind:Effect,packets_before:u64){
    if matches!(kind,Effect::Lightning|Effect::Firebolt) && events::damage_count(before.id)==packets_before {
        events::cue(r,before,key(kind),"rejected",Stage::Impact,&[before.into()]);
    }
}
pub fn cell_points(r:&Run,cells:&[usize])->Vec<EventPoint>{let Some(f)=r.floor()else{return vec![]};let w=f.width();cells.iter().map(|i|EventPoint{x:(i%w)as f64,y:(i/w)as f64}).collect()}

/// Called after the actual normal-clock status decrements, not an animation timer.
pub fn expired_statuses(r:&Run,before:&Actor){
 let Some(after)=crate::engine::actor(r,before.id) else{return};if after.dead.value_or(false){return}
 for (condition,key,style) in [(crate::revision50_amulet_effects::ACID_TURNS,"A05","shield-close"),(crate::revision50_amulet_effects::POISON_DAMAGE,"A03","dissolve-ring")] {
  if crate::engine::condition(before,condition)>0.&&crate::engine::condition(after,condition)<=0. {events::cue(r,after,key,style,Stage::Special,&[after.into()]);}
 }
}

/// Commit the actual collision/portal ray once; animation consumes that detached
/// receipt, never re-traces it or consumes extra randomness.
pub(crate) fn control_cast(r:&mut Run,key:Option<&str>,x:f64,y:f64)->(crate::projectiles::Landing,bool) {
    let source=r.player.clone();
    // The generic projectile path still belongs to bows and thrown items. Only
    // a reflected amulet uses this separate, deterministic casting geometry.
    let ray=crate::revision50_amulet_effects::trace(r,Effect::Iceblast,x,y);
    if ray.reflected {
        r.rng=ray.rng as f64;
        let points:Vec<_>=ray.points.iter().map(|p|EventPoint{x:p.x as f64,y:p.y as f64}).collect();
        let end=ray.points.last().copied().unwrap_or(crate::movement::Point{x:source.x as i32,y:source.y as i32});
        if let Some(key)=key {events::travel(r,&source,key,"bolt",&points,events::Delivery::Magic,None);}
        if ray.fizzled {crate::engine::log(r,"The cast fizzles.","player");}
        return (crate::projectiles::Landing{x:end.x as f64,y:end.y as f64,
            actor_id:ray.targets.first().copied(),distance:None},ray.fizzled);
    }
    let landing=crate::projectiles::trace_committed_from_actor(r,&source,x,y);
    let cells=events::take_path(&source);
    if let Some(key)=key {events::travel(r,&source,key,"bolt",&cells,events::Delivery::Magic,None);}
    (landing,false)
}
