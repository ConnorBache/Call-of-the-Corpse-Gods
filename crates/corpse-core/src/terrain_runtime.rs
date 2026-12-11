//! Revision 37 contact terrain. Queries never draw; only committed walk attempts
//! roll ice. Boolean-layer lookup is O(1); first puddle allocation is O(V).
use crate::{Actor, Field, Floor, Run};

pub fn enabled(r: &Run) -> bool { r.simulation_revision.value_or(29.) >= 37. }
fn layer(v: &Field<Vec<bool>>, at: usize) -> bool { v.as_ref().and_then(|v|v.get(at)).copied().unwrap_or(false) }
pub fn ice_at(f: &Floor, at: usize) -> bool { layer(&f.ice,at) && crate::shifting_pit::covering(f,at).is_none() }
pub fn melt_ice(f:&mut Floor,at:usize)->bool {
    if !ice_at(f,at){return false}
    f.ice.as_mut().unwrap()[at]=false;f.dirty=true;true
}
pub fn snow_at(f: &Floor, at: usize) -> bool { layer(&f.snow,at) && crate::shifting_pit::covering(f,at).is_none() }
pub fn hellfire_at(f: &Floor, at: usize) -> bool { layer(&f.hellfire,at) && crate::shifting_pit::covering(f,at).is_none() }
pub fn ice_creature(a: &Actor) -> bool {
    crate::enemy_traits::definition(a).is_some_and(|d|matches!(d.id.as_str(),"wendigo"|"yeti"))
}
/// Called only after walk validity, occupancy, roots and other action costs have
/// been resolved. Forced displacement and flying actors do not attempt footing.
pub fn slip(r: &mut Run, id: f64) -> bool {
    if !enabled(r) { return false; }
    let Some(a)=crate::engine::actor(r,id) else{return false};
    if crate::engine::condition(a,"forcedMove") != 0. || crate::travel::flying(r,a) || ice_creature(a) {return false;}
    let Some(f)=r.floor() else{return false};
    let at=a.y as usize*f.width()+a.x as usize;
    if !ice_at(f,at) {return false;}
    // The worn power prevents footing failure before any gameplay RNG draw.
    // It changes neither the terrain nor snow's ordinary fire-quenching contact.
    if crate::revision50_rings::has_effect(r,a,crate::revision50_rings::ICE_IMMUNITY) {return false;}
    if crate::rng::random(r) >= 1./3. {return false;}
    if id==r.player.id {crate::engine::log(r,"You slip on the ice.","player");}
    true
}
/// A fire contact consumes the snow before burning any underlying fuel. It does
/// not turn the cell into traversable water or add swimming/current mechanics.
pub fn melt_snow(f: &mut Floor, at: usize) -> bool {
    if !snow_at(f,at) {return false;}
    f.snow.as_mut().unwrap()[at]=false;
    let n=f.tiles.len();
    f.puddles.get_or_insert_with(||vec![false;n])[at]=true;
    if !hellfire_at(f,at) {
        if let Some(e)=f.environment.as_mut() {
            e.fire[at]=0.;
            if let Some(v)=e.fire_kind.as_mut(){v[at]=None;}
            if let Some(v)=e.fire_fresh.as_mut(){v[at]=false;}
            if let Some(v)=e.fire_reaction.as_mut(){v[at]=0.;}
            if let Some(p)=e.provenance.as_mut().and_then(|p|p.get_mut("fire")){p.owner[at]=-1.;p.player[at]=0.;}
        }
    }
    f.dirty=true;
    true
}
/// Snow follows ordinary water's contact exemption for flight and permanent or
/// fire-immune bodies: it melts, but cannot remove intrinsic eternal burning.
pub fn snow_contact(r: &mut Run, id: f64) -> bool {
    if !enabled(r) {return false;}
    let Some(a)=crate::engine::actor(r,id) else{return false};
    let revision = r.simulation_revision.value_or(29.);
    if crate::revision51_ichor_fire::immune(revision, a) {
        crate::revision51_ichor_fire::extinguish(revision,
            crate::engine::actor_mut_trusted(r, id).unwrap());
        return false;
    }
    if a.dead.value_or(false) || !crate::dreamwalking::contact_plane(r,a)
        || crate::travel::flying(r,a)
        || (crate::engine::condition(a,"burning")<=0. && !crate::corpses::has_permanent_burning(a)) {return false;}
    let Some(f)=r.floor() else{return false};
    let at=a.y as usize*f.width()+a.x as usize;
    if !snow_at(f,at){return false;}
    let permanent=crate::corpses::has_permanent_burning(a)
        || a.abilities.iter().any(|s|s=="enemy:beast:fire-immunity"||s=="enemy:beast:everburn"||s=="anavani-star-power");
    melt_snow(r.floor_mut().unwrap(),at);
    if !permanent {
        let a=crate::engine::actor_mut_trusted(r,id).unwrap();
        a.conditions.insert("burning".into(),0.);
        a.conditions.shift_remove("burningOwner");
        a.conditions.shift_remove("burningPlayer");
    }
    true
}
/// O(V) once per normal environment tick, no RNG. Direct ignition and spread
/// handle contacts immediately; this covers restored/generated overlapping fire.
pub fn melt_burning_snow(r: &mut Run) {
    if !enabled(r){return;}
    if crate::revision50::enabled(r) {
        let f=r.floor().unwrap();let w=f.width();
        let cells:Vec<_>=f.ice.as_ref().into_iter().flatten().enumerate().filter_map(|(at,&ice)|
            (ice&&(hellfire_at(f,at)||f.environment.as_ref().is_some_and(|e|e.fire[at]>0.)
                ||std::iter::once(&r.player).chain(r.actors_at(r.depth)).any(|a|!a.dead.value_or(false)&&a.hp>0.&&crate::dreamwalking::contact_plane(r,a)&&!crate::travel::flying(r,a)&&a.y as usize*w+a.x as usize==at&&(crate::engine::condition(a,"burning")>0.||crate::corpses::has_permanent_burning(a))))).then_some(at)).collect();
        for at in cells {melt_ice(r.floor_mut().unwrap(),at);}
    }
    let Some(f)=r.floor() else{return};
    let cells:Vec<_>=f.snow.as_ref().into_iter().flatten().enumerate()
        .filter_map(|(i,&snow)|(snow && (hellfire_at(f,i) || f.environment.as_ref().is_some_and(|e|e.fire[i]>0.))).then_some(i)).collect();
    for at in cells {melt_snow(r.floor_mut().unwrap(),at);}
}

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all="camelCase")]
pub struct RoomsHazardState {
    #[serde(default, skip_serializing_if="BTreeMap::is_empty")]
    pub vents: BTreeMap<usize, RoomsVent>,
    /// Active footprint of each cyclic vent. Kept separate from ordinary
    /// diffusion so only the vent’s own gas disappears at the cycle boundary.
    #[serde(default, skip_serializing_if="BTreeMap::is_empty")]
    pub vent_clouds: BTreeMap<usize, Vec<usize>>,
    #[serde(default, skip_serializing_if="BTreeMap::is_empty")]
    pub mouth_until: BTreeMap<usize, u64>,
    #[serde(default, skip_serializing_if="BTreeMap::is_empty")]
    pub brimstone: BTreeMap<usize, Brimstone>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoomsVent {
    pub radius: u32,
    pub period: u32,
    #[serde(default, skip_serializing_if="is_false")]
    pub cyclic: bool,
}

fn is_false(value: &bool) -> bool { !*value }

impl RoomsVent {
    pub fn cloud_turns(self) -> u32 { self.period.div_ceil(2) }
}

/// O(C log B + M) worst case, where C is the number of active cyclic vents,
/// B is the largest active footprint, and M is the number of vents on the floor.
/// The first (row-major) vent wins if different timed gases overlap.
pub(crate) fn vent_gas_at(f: &Floor, at: usize) -> Option<&str> {
    let vents = f.vents.as_ref()?;
    let active = &f.rooms_hazard_state.as_ref()?.vent_clouds;
    let (&source, _) = active.iter().find(|(_, cells)| cells.binary_search(&at).is_ok())?;
    vents.iter().find(|v| v.at as usize == source).map(|v| v.gas.as_str())
}

/// O(M log M + C log M + B) time and O(M) scratch; observation adds its own
/// B-cell lookup index. B is the sum of active footprints.
pub(crate) fn active_vent_cells(f: &Floor) -> impl Iterator<Item = (usize, &str)> {
    let active=f.rooms_hazard_state.as_ref().map(|s|&s.vent_clouds).filter(|v|!v.is_empty());
    let vents: BTreeMap<_,_> = active.into_iter().flat_map(|_|f.vents.as_ref().into_iter().flatten())
        .map(|v| (v.at as usize,v.gas.as_str())).collect();
    active.into_iter().flatten().flat_map(move |(source,cells)| vents.get(source).copied().into_iter()
        .flat_map(move |gas| cells.iter().map(move |&cell| (cell,gas))))
}

/// Validate saved timed clouds without recomputing their earlier door state.
pub(crate) fn validate_vent_clouds(f: &Floor, cyclic: bool) -> bool {
    let Some(state)=f.rooms_hazard_state.as_ref() else { return !cyclic; };
    let vents=f.vents.as_ref().map_or(&[][..],Vec::as_slice);
    state.vents.iter().all(|(&at,s)| {
        at < f.tiles.len() && (10..=30).contains(&s.period)
            && (1..=12).contains(&s.radius) && s.cyclic == cyclic
            && (!cyclic || vents.iter().any(|v|v.at==at as f64
                && crate::environment::cyclic_vent_gas(&v.gas)))
    }) && vents.iter().filter(|v| matches!(v.phase.as_str(), "feeding" | "vent-rest")).all(|v| {
        state.vents.get(&(v.at as usize)).is_some_and(|s| {
            let off = f64::from(s.period - s.cloud_turns());
            s.cyclic && if v.phase == "feeding" {
                v.countdown > off && v.countdown <= f64::from(s.period)
            } else {
                v.countdown >= 1. && v.countdown <= off.max(6.)
            }
        })
    }) && vents.iter().filter(|v| matches!(v.phase.as_str(), "vent-depth-feed" | "vent-depth-rest" | "vent-depth-drain")).all(|v| {
        state.vents.get(&(v.at as usize)).is_some_and(|s| {
            let (active,rest,_)=crate::environment::vent_depth_cycle(f.depth,s.period);
            s.cyclic && match v.phase.as_str() {
                "vent-depth-feed" => v.countdown >= 1. && v.countdown <= f64::from(active),
                "vent-depth-rest" => v.countdown >= 1. && v.countdown <= f64::from(rest.max(s.period)),
                "vent-depth-drain" => f.depth==1. && v.countdown==0.,
                _ => false,
            }
        })
    }) && state.vent_clouds.iter().all(|(&at,cells)| {
        let Some(s)=state.vents.get(&at).filter(|s|s.cyclic) else { return false; };
        cells.binary_search(&at).is_ok()
            && cells.last().is_some_and(|&i|i<f.tiles.len())
            && cells.windows(2).all(|pair|pair[0]<pair[1])
            && vents.iter().any(|v|v.at==at as f64 && v.phase=="waiting"
                && v.countdown>f64::from(s.period-s.cloud_turns())
                && v.countdown<=f64::from(s.period))
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all="camelCase")]
pub enum Brimstone { WindingDown, WindingUp, OnFire }

impl Brimstone {
    fn next(self) -> Self {
        match self {
            Self::WindingDown => Self::WindingUp,
            Self::WindingUp => Self::OnFire,
            Self::OnFire => Self::WindingDown,
        }
    }
}

/// Bounded orthogonal flood from a generated vent. Wall and closed-door
/// crossing is excluded; the metal grate is deliberately transparent to gas.
pub(crate) fn vent_cells(f: &Floor, at: usize, radius: u32) -> Vec<usize> {
    if at >= f.tiles.len() { return vec![]; }
    let mut seen = BTreeSet::from([at]);
    let mut queue = VecDeque::from([(at, 0)]);
    while let Some((i, d)) = queue.pop_front() {
        if d >= radius { continue; }
        for j in neighbors(i, f.width(), f.height()) {
            if f.tiles[j] != "tree" && crate::environment::gas_passable(f,j) && seen.insert(j) {
                queue.push_back((j,d+1));
            }
        }
    }
    seen.into_iter().collect()
}
fn neighbors(at: usize, w: usize, h: usize) -> impl Iterator<Item=usize> {
    let (x,y) = (at % w, at / w);
    [x.checked_sub(1).map(|x| y*w+x), (x+1<w).then_some(at+1),
        y.checked_sub(1).map(|y| y*w+x), (y+1<h).then_some(at+w)].into_iter().flatten()
}

fn contact_cell(r: &Run, a: &Actor) -> Option<usize> {
    if !crate::dreamwalking::contact_plane(r,a) || crate::dreamwalking::context_dream(r) { return None; }
    crate::portals::cell(r.floor()?, a.x, a.y)
}

pub(crate) fn clear_burned_brush_darkness(f:&mut Floor,i:usize) {
    crate::pollen::burn(f,i);
    if f.tiles[i]=="brush" && f.lights.get(i)==Some(&-90.) { f.lights[i]=0.; }
}

pub(crate) fn lava_death_fire(r: &mut Run, a: &Actor) -> Result<bool,String> {
    if !contact_cell(r,a).is_some_and(|i| r.floor().unwrap().tiles[i] == "lava") { return Ok(false); }
    crate::environment::ignite(r,a.x,a.y,None,None)?;
    Ok(true)
}

pub(crate) fn destroy_lava_projectile(r: &mut Run, x:f64,y:f64) -> Result<bool,crate::engine::EngineError> {
    if !r.floor().and_then(|f|crate::portals::cell(f,x,y).map(|i|f.tiles[i]=="lava")).unwrap_or(false)
        || crate::dreamwalking::context_dream(r) { return Ok(false); }
    crate::environment::ignite(r,x,y,None,None).map_err(crate::engine::EngineError)?;
    Ok(true)
}

pub(crate) fn lava_safe(r:&Run,a:&Actor) -> bool {
    crate::environment::fire_immune(r,a)
        || crate::revision50_rings::has_effect(r,a,crate::revision50_rings::FIRE_RESISTANCE)
}
fn lava_contact(r: &mut Run,id:f64) -> Result<(),crate::engine::EngineError> {
    let Some(a) = crate::engine::actor(r,id) else { return Ok(()); };
    if crate::environment::fire_immune(r,a) || crate::revision50_nightmares::is_decoy(a)
        || crate::ahvamitt::is_actor(a) || a.dead.value_or(false) || a.hp <= 0. { return Ok(()); }
    if crate::environment::airborne_ground_immunity(r, a) { return Ok(()); }
    let safe=lava_safe(r,a);
    let a=a.clone();
    let victim=crate::engine::actor_mut_trusted(r,id).unwrap();
    victim.conditions.insert("burning".into(),crate::engine::condition(&a,"burning").max(5.));
    victim.conditions.shift_remove("burningOwner");
    victim.conditions.shift_remove("burningPlayer");
    if safe { return Ok(()); }
    crate::resources::record_loss(r,&a,"hp",a.hp.max(0.));
    crate::engine::actor_mut_trusted(r,id).unwrap().hp=0.;
    crate::engine::unpreventable_death(r,id,"lava")
}

/// Only on changed cell: mouths are not treated as holes by pathfinding.
/// The native fall handler receives the committed victim and the source floor.
pub(crate) fn rooms_arrival(r:&mut Run,id:f64,old:usize) -> Result<bool,crate::engine::EngineError> {
    use crate::engine::{actor, damage_environment, EngineError};
    let Some(a)=actor(r,id) else { return Ok(false); };
    let Some(i)=contact_cell(r,a) else { return Ok(false); };
    if i==old || a.dead.value_or(false) || a.hp<=0. { return Ok(false); }
    let flying=crate::travel::flying(r,a);
    let interrupted = match r.floor().unwrap().tiles[i].as_str() {
        "lava" => {
            lava_contact(r,id)?;
            actor(r,id).is_none_or(|a| a.hp<=0. || a.dead.value_or(false))
        }
        "teeth" if !flying => {
            damage_environment(r,id,3.,None,"groundTeeth",true)?;
            actor(r,id).is_none_or(|a| a.hp<=0. || a.dead.value_or(false))
        }
        "mouth" if !flying && !crate::revision50_nightmares::is_decoy(a) && !crate::ahvamitt::is_actor(a) => {
            let (turn,depth)=(r.tick as u64,r.depth);
            let f=r.floor_mut().unwrap();
            let state=f.rooms_hazard_state.get_or_insert_with(Default::default);
            if state.mouth_until.get(&i).is_some_and(|&until| turn<until) {
                false
            } else {
                state.mouth_until.insert(i,turn.saturating_add(100));
                f.dirty=true;
                crate::travel::fall_mouth(r,depth,id).map_err(EngineError)?;
                true
            }
        }
        _ => false
    };
    if interrupted { return Ok(true); }
    crate::man_eating_plant::react_to_arrival(r,id,old)?;
    Ok(actor(r,id).is_none_or(|a| a.hp<=0. || a.dead.value_or(false)))
}

pub(crate) fn rooms_exposure(r:&mut Run,id:f64) -> Result<bool,crate::engine::EngineError> {
    let Some(a)=crate::engine::actor(r,id) else { return Ok(false); };
    let Some(i)=contact_cell(r,a) else { return Ok(false); };
    match r.floor().unwrap().tiles[i].as_str() {
        "acid" if !crate::environment::airborne_ground_immunity(r, a) => {
            let raw=2. * a.max_hp * (1. / 15.) * (1. + crate::engine::condition(a,"gasVulnerable").max(0.));
            crate::engine::damage_environment(r,id,raw,None,"acid",true)?;
        }
        "lava" => lava_contact(r,id)?,
        _=>return Ok(false)
    }
    Ok(crate::engine::actor(r,id).is_none_or(|a|a.hp<=0. || a.dead.value_or(false)))
}

/// Snapshot direct rolls, then one orthogonal non-recursive cascade from
/// each successful tile, then write. Saved row-major keys stabilize RNG order.
pub(crate) fn tick_brimstone(r:&mut Run) -> Result<(),String> {
    if crate::dreamwalking::context_dream(r) { return Ok(()); }
    let Some(f)=r.floor() else { return Ok(()); };
    let Some(state)=f.rooms_hazard_state.as_ref() else { return Ok(()); };
    if state.brimstone.is_empty() { return Ok(()); }
    let old:BTreeMap<_,_>=state.brimstone.iter().filter(|&(&i,_)| f.tiles[i]=="brimstone").map(|(&i,&phase)|(i,phase)).collect();
    let (w,h)=(f.width(),f.height());
    let ended=old.iter().filter_map(|(&i,&state)| (state==Brimstone::OnFire && !f.environment.as_ref().is_some_and(|e|e.fire[i]>0.)).then_some(i)).collect::<BTreeSet<_>>();
    let direct:Vec<_>=old.keys().filter_map(|&i|(crate::rng::random(r)<0.25).then_some(i)).collect();
    let mut advance=ended;
    for &i in &direct {
        advance.insert(i);
        let peers:Vec<_>=neighbors(i,w,h).filter(|j|old.contains_key(j)).collect();
        if !peers.is_empty() && crate::rng::random(r)<0.1 { advance.extend(peers); }
    }
    for i in advance {
        let next=old[&i].next();
        let f=r.floor_mut().unwrap();
        f.rooms_hazard_state.as_mut().unwrap().brimstone.insert(i,next);
        f.dirty=true;
        if old[&i]==Brimstone::OnFire {
            let e=crate::environment::initialize(f)?;
            e.fire[i]=0.;
            e.fire_kind.as_mut().unwrap()[i]=None;
            e.fire_fresh.as_mut().unwrap()[i]=false;
            e.fire_reaction.as_mut().unwrap()[i]=0.;
            let fire=e.provenance.as_mut().unwrap().get_mut("fire").unwrap();
            fire.owner[i]=-1.;
            fire.player[i]=0.;
        }
        if next==Brimstone::OnFire { crate::environment::ignite(r,(i%w) as f64,(i/w) as f64,None,None)?; }
    }
    Ok(())
}

#[cfg(test)]
mod rooms_hazard_tests {
    use super::*;

    fn sample() -> Run {
        let mut r: Run=serde_json::from_str(include_str!("../../../fixtures/avatar-room-v1.json")).unwrap();
        r.simulation_revision=52.0.into();
        r.actors=Default::default();
        r.inventory.clear();
        r.ground.clear();
        r.player.x=2.; r.player.y=2.;
        r.player.hp=120.; r.player.max_hp=120.;
        r.player.abilities.clear();
        r.player.conditions.clear();
        let f=r.floor_mut().unwrap();
        f.tiles.fill("wall".into());
        f.environment=Field::Missing;
        f.doors=Field::Missing;
        f.vents=Field::Missing;
        f.hellfire=Field::Missing;
        f.permanent_fire=Field::Missing;
        f.snow=Field::Missing;
        f.ice=Field::Missing;
        f.puddles=Field::Missing;
        f.ichor=Field::Missing;
        f.grates=Field::Missing;
        f.rooms_hazard_state=Field::Missing;
        r
    }

    #[test]
    fn lava_bypasses_defense_and_disintegrates_enemy() {
        let mut r=sample();
        let i=2*r.floor().unwrap().width()+3;
        r.floor_mut().unwrap().tiles[i]="lava".into();
        let depth=r.depth;
        r.actors_at_mut(depth).push(Actor {
            id:800.,name:"Test Newt".into(),x:3.,y:2.,hp:100.,max_hp:100.,
            stats:crate::Stats{dr:10000.,..Default::default()},..Default::default()
        });
        assert!(rooms_arrival(&mut r,800.,i-1).unwrap());
        assert!(r.actors_at(depth).is_empty());
        assert!(r.ground.get(&depth.to_string()).is_none_or(|v|v.is_empty()));
        assert!(r.floor().unwrap().environment.as_ref().unwrap().fire[i]>0.);
    }

    #[test]
    fn acid_exposure_and_teeth_are_distinct() {
        let mut r=sample();
        let i=2*r.floor().unwrap().width()+2;
        let id=r.player.id;
        r.floor_mut().unwrap().tiles[i]="teeth".into();
        assert!(!rooms_arrival(&mut r,id,i-1).unwrap());
        assert_eq!(r.player.hp,117.);
        assert!(!rooms_arrival(&mut r,id,i).unwrap());
        assert_eq!(r.player.hp,117.);
        r.floor_mut().unwrap().tiles[i]="acid".into();
        rooms_exposure(&mut r,id).unwrap();
        assert_eq!(r.player.hp,101.);
    }

    #[test]
    fn vent_passes_grate_and_restarts_clock_without_waiting_for_clearance() {
        let mut r=sample();
        let f=r.floor_mut().unwrap();
        let at=2*f.width()+2;
        f.tiles[at]="floor".into();
        f.tiles[at+1]="grate".into();
        f.tiles[at+2]="floor".into();
        f.tiles[at+3]="floor".into();
        f.vents=vec![crate::GasVent{at:at as f64,gas:"caustic".into(),countdown:1.,phase:"waiting".into(),..Default::default()}].into();
        f.rooms_hazard_state.get_or_insert_with(Default::default).vents.insert(at,RoomsVent{radius:2,period:17,cyclic:false});
        assert_eq!(vent_cells(f,at,2),vec![at,at+1,at+2]);
        assert!(crate::environment::blocks_movement(f,at+1));
        assert!(!crate::environment::blocks_sight(f,at+1));
        assert_eq!(crate::environment::tick_vents(f).unwrap(),vec![at]);
        assert_eq!(f.vents.as_ref().unwrap()[0].countdown,17.);
        assert_eq!(f.vents.as_ref().unwrap()[0].phase,"waiting");
        assert!(crate::environment::tick_vents(f).unwrap().is_empty());
        assert_eq!(f.vents.as_ref().unwrap()[0].countdown,16.);
    }

    #[test]
    fn cyclic_vent_exactly_preserves_at_least_half_the_cloud_and_leaves_other_gas() {
        for period in [10u32,17,30] {
            let mut r=sample();
            let f=r.floor_mut().unwrap();
            let at=2*f.width()+2;
            f.tiles[at]="floor".into();
            f.tiles[at+1]="grate".into();
            f.tiles[at+2]="floor".into();
            f.tiles[at+3]="floor".into();
            f.vents=vec![crate::GasVent{at:at as f64,gas:"paralysis".into(),countdown:3.,phase:"waiting".into(),..Default::default()}].into();
            f.rooms_hazard_state.get_or_insert_with(Default::default).vents.insert(at,RoomsVent{radius:2,period,cyclic:true});
            assert!(crate::environment::add_gas(f,at+2,"flammable",100.,-2.).unwrap());
            let mut air=0;
            for turn in 1..=period*2+2 {
                let phase = (turn+period-3)%period;
                let active = turn>=3 && phase < period.div_ceil(2);
                let pulse=crate::environment::tick_vents(f).unwrap();
                assert_eq!(pulse,if turn>=3 && phase==0 {vec![at]} else {vec![]});
                assert_eq!(crate::environment::gas_kind_at_tile(f,at+1),active.then_some("paralysis"));
                assert_eq!(crate::environment::gas_kind_at_tile(f,at+2),Some("flammable"));
                assert_eq!(crate::environment::gas_kind_at_tile(f,at+3),None);
                assert_eq!(crate::hazard_memory::observed_hazards_at(f,at+1,f64::from(turn))
                    .gas.as_ref().map(|g|g.r#type.as_str()), active.then_some("paralysis"));
                assert!(validate_vent_clouds(f,true));
                air+=u32::from(active);
                if turn==3 {
                    let saved=serde_json::to_string(f).unwrap();
                    let restored:Floor=serde_json::from_str(&saved).unwrap();
                    assert_eq!(crate::environment::gas_kind_at_tile(&restored,at+1),Some("paralysis"));
                    assert_eq!(restored.rooms_hazard_state, f.rooms_hazard_state);
                }
            }
            assert_eq!(air,period.div_ceil(2)*2);
        }
    }

    #[test]
    fn cyclic_gas_applies_real_environmental_paralysis_and_caustic_damage() {
        for gas in ["paralysis","caustic"] {
            let mut r=sample();
            let (x,y)=(r.player.x as usize,r.player.y as usize);
            let f=r.floor_mut().unwrap();
            let at=y*f.width()+x;
            f.tiles[at]="floor".into();
            f.vents=vec![crate::GasVent{at:at as f64,gas:gas.into(),countdown:1.,phase:"waiting".into(),..Default::default()}].into();
            f.rooms_hazard_state.get_or_insert_with(Default::default).vents.insert(at,RoomsVent {radius:1,period:10,cyclic:true});
            let hp=r.player.hp;
            crate::environment::tick_environment(&mut r).unwrap();
            if gas=="paralysis" {
                assert!(crate::engine::condition(&r.player,"paralyzed")>0.);
            } else { assert!(r.player.hp<hp); }
            assert_eq!(crate::environment::gas_kind_at_tile(r.floor().unwrap(),at),Some(gas));
            assert_eq!(crate::environment::gas_kind_at(r.floor().unwrap().environment.as_ref().unwrap(),at),None);
        }
    }

    #[test]
    fn closed_mouth_walks_normally_and_flight_does_not_arm_an_open_mouth() {
        let mut r=sample();
        let width=r.floor().unwrap().width();
        let i=2*width+2;
        let id=r.player.id;
        let t=r.tick as u64;
        let f=r.floor_mut().unwrap();
        f.tiles[i]="mouth".into();
        f.rooms_hazard_state.get_or_insert_with(Default::default).mouth_until.insert(i,t+100);
        assert!(!rooms_arrival(&mut r,id,i-1).unwrap());
        r.tick+=100.;
        r.player.conditions.insert("flying".into(),5.);
        assert!(!rooms_arrival(&mut r,id,i-1).unwrap());
        assert_eq!(r.floor().unwrap().rooms_hazard_state.as_ref().unwrap().mouth_until[&i],t+100);
    }

    #[test]
    fn lava_player_records_near_full_health_and_does_not_require_a_damage_roll() {
        let mut r=sample();
        let at=2*r.floor().unwrap().width()+2;
        r.floor_mut().unwrap().tiles[at]="lava".into();
        let id=r.player.id;
        let rng=r.rng.clone();
        assert!(rooms_arrival(&mut r,id,at-1).unwrap());
        assert_eq!(r.player.hp,0.);
        assert_eq!(r.status,"dead");
        assert_eq!(r.rng,rng);
        assert_eq!(r.run_stats.as_ref().unwrap().death.as_ref().unwrap().cause.as_ref().map(String::as_str), Some("lava"));
    }

    #[test]
    fn a_thrown_potion_disintegrates_before_its_dose() {
        let mut r=sample();
        let w=r.floor().unwrap().width();
        r.floor_mut().unwrap().tiles[2*w+2]="floor".into();
        r.floor_mut().unwrap().tiles[2*w+3]="lava".into();
        // The test helper stages 120 max HP independently of base stats.
        // Normalize before injury so item removal cannot cause a max-HP drop.
        crate::equipment::sync_health(&mut r, true);
        r.player.hp=15.;
        r.inventory.push(crate::Item {
            id:800.,name:"Potion of Healing".into(),kind:"potion".into(),glyph:"!".into(),
            effect:"healing".to_string().into(),..Default::default()
        });
        let thrown=crate::projectiles::command(&mut r,&crate::Command::Throw{id:800.,x:3.,y:2.}).unwrap();
        assert_eq!(thrown,Some(true));
        assert!(r.inventory.is_empty());
        assert_eq!(r.player.hp,15.);
        assert!(r.floor().unwrap().environment.as_ref().unwrap().fire[2*w+3]>0.);
    }

    #[test]
    fn hellfire_ignites_brush_but_does_not_extend_its_own_layer() {
        let mut r=sample();
        let f=r.floor_mut().unwrap();
        let w=f.width();
        let i=2*w+2;
        let n=f.tiles.len();
        f.tiles[i]="floor".into();
        f.tiles[i+1]="brush".into();
        let mut fire=vec![false;n];
        fire[i]=true;
        f.hellfire=fire.into();
        for _ in 0..150 {
            crate::fire_adapter::FireAdapter::new(&mut r,vec![false;n]).unwrap().advance().unwrap();
            let f=r.floor().unwrap();
            if f.tiles[i+1]=="floor" {
                assert!(hellfire_at(f,i));
                assert!(!hellfire_at(f,i+1));
                assert_eq!(f.environment.as_ref().unwrap().fire_kind.as_ref().unwrap()[i+1].as_deref(),Some("plain"));
                return;
            }
        }
        panic!("permanent Hellfire never caught the adjacent brush");
    }

    #[test]
    fn brimstone_continues_identically_after_serialization() {
        let mut a=sample();
        let w=a.floor().unwrap().width();
        let i=2*w+2;
        let near=[i,i+1,i+w];
        let f=a.floor_mut().unwrap();
        for j in near {
            f.tiles[j]="brimstone".into();
            f.rooms_hazard_state.get_or_insert_with(Default::default).brimstone.insert(j,Brimstone::WindingDown);
        }
        for _ in 0..5 { tick_brimstone(&mut a).unwrap(); }
        let mut b:Run=serde_json::from_value(serde_json::to_value(&a).unwrap()).unwrap();
        for _ in 0..30 {
            tick_brimstone(&mut a).unwrap();
            tick_brimstone(&mut b).unwrap();
            assert_eq!(a.floor().unwrap().rooms_hazard_state,b.floor().unwrap().rooms_hazard_state);
            assert_eq!(a.floor().unwrap().environment,b.floor().unwrap().environment);
        }
    }
}
