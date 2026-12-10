//! Chronicle visibility policy. Scope follows an actor or an observed event;
//! it never participates in combat, AI, observation, or RNG.
use crate::{Actor, Field, Run};
use std::cell::Cell;

pub(crate) const COMBAT: &str = "You hear combat in the distance.";
pub(crate) const LOSS: &str = "You feel a sense of loss.";
#[derive(Clone,Copy)]
enum Filter { None, Ally(f64), Witness(bool) }
#[derive(Clone,Copy)]
struct Context { filter:Filter, heard:bool }
thread_local! { static CURRENT:Cell<Context>=const {Cell::new(Context{filter:Filter::None,heard:false})}; }
pub(crate) struct Scope { prior:Option<Context>, root:bool }
impl Drop for Scope {
    fn drop(&mut self) {
        if let Some(mut p)=self.prior {
            if !self.root {p.heard|=CURRENT.get().heard;}
            CURRENT.set(p);
        }
    }
}
fn enter(filter:Option<Filter>,root:bool)->Scope {
    if filter.is_none() && !root {return Scope{prior:None,root:false};}
    let p=CURRENT.get();
    CURRENT.set(Context{filter:filter.unwrap_or(p.filter),heard:!root && p.heard});
    Scope{prior:Some(p),root}
}
pub(crate) fn current(r:&Run)->bool {r.ally_chronicle_from.as_ref().is_some()}
pub(crate) fn valid(from:&Field<usize>,revision:f64,len:usize)->bool {
    from.is_missing() || revision>=52. && matches!(from,Field::Value(i) if *i<=len)
}
pub(crate) fn admit(r:&mut Run) {if r.simulation_revision.value_or(29.)>=52. && r.ally_chronicle_from.is_missing(){r.ally_chronicle_from=r.replay.len().into();}}
pub(crate) fn replay(r:&mut Run,from:&Field<usize>,cursor:usize) {
    if from.as_ref()==Some(&cursor) {r.ally_chronicle_from=cursor.into();}
    else if cursor==0 {r.ally_chronicle_from=Field::Missing;}
}
pub(crate) fn allied(r:&Run,a:&Actor)->bool {a.id!=r.player.id && a.state=="ally"}
pub(crate) fn seen(r:&Run,a:&Actor)->bool {
    a.id==r.player.id || (r.player.x>=0. && r.player.y>=0.
        && crate::dreamwalking::same_plane(r,&r.player,a) && crate::vision::directly_visible_actor(r,a))
}
pub(crate) fn action(r:&Run,id:f64,root:bool)->Scope {
    if !current(r) {return enter(None,false);}
    let a=crate::engine::actor(r,id);
    enter(if id==r.player.id {Some(Filter::Witness(true))} else if a.is_some_and(|a|allied(r,a)) {Some(Filter::Ally(id))} else {None},root)
}
pub(crate) fn event(r:&Run,visible:bool,active:bool)->Scope {
    enter((current(r)&&active).then_some(Filter::Witness(visible)),false)
}
pub(crate) fn admitted(r:&Run)->bool {match CURRENT.get().filter {
    Filter::None=>true, Filter::Witness(seen)=>seen,
    Filter::Ally(id)=>crate::engine::actor(r,id).is_some_and(|a|seen(r,a)),
}}
/// Direct endpoints are checked once for a narrated fight. Sensed-only creatures
/// cannot supply the witness, nor does this query reveal them for other purposes.
pub(crate) fn fight(r:&mut Run,a:&Actor,b:&Actor,announce:bool)->(Scope,Option<(bool,bool)>) {
    let applies=current(r) && (allied(r,a)||allied(r,b));
    if !applies {
        return (event(r,true,a.id==r.player.id||b.id==r.player.id),None);
    }
    let sights=(seen(r,a),seen(r,b));
    let visible=sights.0||sights.1;
    if announce && !visible && !CURRENT.get().heard {
        crate::engine::chronicle_notice(r,COMBAT,"environment");
        let mut s=CURRENT.get();s.heard=true;CURRENT.set(s);
    }
    (event(r,visible,true),Some(sights))
}
/// For isolated commands/tests and new top-level action dispatch, do not carry
/// a combat cue into a later world action. Nested summaries share their cue.
pub(crate) fn attack_scope(r:&Run)->Scope {enter(None,current(r)&&matches!(CURRENT.get().filter,Filter::None))}
pub(crate) fn relay(r:&mut Run,message:String) {
    if message=="You hear an explosion!" || (current(r)&&matches!(message.as_str(),COMBAT|LOSS)) {
        crate::engine::chronicle_notice(r,message,"environment");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine;

    fn room(hidden:bool)->(Run,f64,f64) {
        let mut r:Run=serde_json::from_str(include_str!("../../../fixtures/avatar-room-v1.json")).unwrap();
        r.simulation_revision=52.0.into();
        r.ally_chronicle_from=0usize.into();
        // The original fixture predates normal, non-vision-sharing allies.
        r.normal_allies_birth=true.into();
        r.actors_at_mut(r.depth).clear();
        r.player.x=7.; r.player.y=10.;r.player.conditions.clear();r.player.abilities.clear();r.player.active.clear();
        r.player.stats.perception=100.;
        let f=r.floor_mut().unwrap();
        let w=f.width();
        f.tiles.fill("floor".into());
        f.lights.fill(100.);
        if hidden {for y in 0..f.height() {f.tiles[y*w+10]="wall".into();}}
        r.log.clear();r.log_kinds=Field::Missing;r.log_archive=Field::Missing;
        let mut a=crate::mini_me::preview(&r,12.,10.);
        a.id=800.;a.stats.accuracy=10_000.;a.hp=120.;a.max_hp=120.;
        let mut b=crate::population::create_actor_revision("rat",801.,13.,10.,false,52.).unwrap();
        b.hp=10_000.;b.max_hp=10_000.;
        r.actors_at_mut(r.depth).extend([a,b]);r.next_id=1000.;
        assert_eq!(seen(&r,engine::actor(&r,800.).unwrap()),!hidden);
        (r,800.,801.)
    }

    #[test]
    fn ally_chronicle_masks_fights_and_deaths_outside_sight() {
        let (mut r,a,b)=room(true);
        engine::attack(&mut r,a,b,1.).unwrap();
        assert_eq!(r.log,vec![COMBAT]);
        assert!(engine::actor(&r,b).unwrap().hp<10_000.);
        engine::actor_mut_trusted(&mut r,a).unwrap().hp=0.;
        engine::resolve_death(&mut r,a,Some(b),None,true).unwrap();
        assert_eq!(r.log,vec![COMBAT,LOSS]);
        assert!(engine::actor(&r,a).is_none());
        let arc=r.log_archive.as_ref().unwrap();
        assert!(arc.events.len()>=2);
    }

    #[test]
    fn ally_chronicle_keeps_visible_combat_and_suppresses_other_hidden_actions() {
        for hidden in [false,true] {
            let (mut r,a,b)=room(hidden);
            {
                let _s=action(&r,a,true);
                engine::log(&mut r,"Mini-Me picks something up.","enemy");
            }
            assert_eq!(r.log.len(),usize::from(!hidden));
            engine::attack(&mut r,b,a,1.).unwrap();
            assert_eq!(r.log.iter().any(|l|l==COMBAT),hidden);
            assert_eq!(r.log.iter().any(|l|l.contains("Mini-Me")),!hidden);
        }
    }

    #[test]
    fn ally_chronicle_uses_optical_sight_and_keeps_historical_replay_quiet() {
        let (mut r,a,b)=room(false);
        engine::actor_mut_trusted(&mut r,a).unwrap().conditions.insert("invisible".into(),5.);
        engine::actor_mut_trusted(&mut r,b).unwrap().conditions.insert("invisible".into(),5.);
        r.player.conditions.insert("telepathic".into(),5.);
        let aa=engine::actor(&r,a).unwrap().clone();let bb=engine::actor(&r,b).unwrap().clone();
        assert!(!seen(&r,&aa) && !seen(&r,&bb));
        let (_,w)=fight(&mut r,&aa,&bb,true);
        assert_eq!(w,Some((false,false)));
        assert_eq!(r.log,vec![COMBAT]);
        replay(&mut r,&Field::Missing,0);
        assert!(!current(&r));
        let before=r.log.clone();
        fight(&mut r,&aa,&bb,true);
        assert_eq!(r.log,before);
    }
}
