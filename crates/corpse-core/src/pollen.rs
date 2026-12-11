//! Meadow and Forest flowers feed the ordinary single-slot gas simulation.
use crate::{Actor, Field, Floor, Run, environment};

pub const GAS:&str="pollen";
pub(crate) const FLOWERS:&str="pollen flowers";
// A completely open 3×3 kernel divides fresh volume by nine. Four
// units reach its neighbors, clearing the normal new-gas cutoff of three.
const PRESSURE:f64=36.;

pub(crate) fn eligible(biome:usize)->bool { matches!(biome,3|4) }
pub(crate) fn authored(f:&Floor,at:usize)->bool {
    f.rooms_first_terrain.as_ref().and_then(|v|v.get(at)).is_some_and(|s|s==FLOWERS)
}
pub(crate) fn install(f:&mut Floor) {
    let sources:Vec<_>=f.rooms_first_terrain.as_ref().into_iter().flatten().enumerate()
        .filter_map(|(i,s)|(s==FLOWERS).then_some(i)).collect();
    if !sources.is_empty(){f.rooms_first_pollen_sources=sources.into();}
}
pub(crate) fn validate(f:&Floor,enabled:bool)->bool {
    if f.rooms_first_pollen_sources.is_missing(){return true;}
    f.rooms_first_pollen_sources.as_ref().is_some_and(|v|enabled&&!v.is_empty()
        && v.windows(2).all(|w|w[0]<w[1]) && v.iter().all(|&at|authored(f,at)))
}
pub(crate) fn active(f:&Floor)->bool {
    f.rooms_first_pollen_sources.as_ref().is_some_and(|v|!v.is_empty())
}
pub(crate) fn burn(f:&mut Floor,at:usize) {
    if f.tiles.get(at).is_none_or(|t|t!="grass") {return;}
    let Some(sources)=f.rooms_first_pollen_sources.as_mut() else{return;};
    if let Ok(index)=sources.binary_search(&at){sources.remove(index);}
    if sources.is_empty(){f.rooms_first_pollen_sources=Field::Missing;}
}
fn in_pollen(f:&Floor,at:usize)->bool {
    f.environment.as_ref().is_some_and(|e|
        e.gas_type.as_ref().and_then(|v|v.get(at)).and_then(Option::as_deref)==Some(GAS)
        && e.gas_volume.as_ref().and_then(|v|v.get(at)).is_some_and(|&v|v>0.))
}

pub fn hastes(r:&Run,a:&Actor)->bool {
    if r.rooms_first_pollen_birth.is_missing() || a.dead.value_or(false) || a.hp<=0. {return false;}
    let bee=a.creature_kind.as_ref().map_or_else(
        || crate::enemy_traits::base_name(&a.name).contains("Saidribee"),
        |kind|kind.contains("saidribee"));
    if !bee {return false;}
    let Some(f)=crate::dreamwalking::floor_for(r,a) else{return false;};
    crate::portals::cell(f,a.x,a.y).is_some_and(|at|in_pollen(f,at))
}

/// O(S+V) worst case for S surviving sources and one normalization of the
/// V-cell environment; spread, decay and burning are the ordinary gas passes.
pub(crate) fn emit(f:&mut Floor,frozen:&[bool])->Result<(),String>{
    let Some(sources)=f.rooms_first_pollen_sources.as_ref() else{return Ok(());};
    let deposits:Vec<_>=sources.iter().filter_map(|&at|{
        if f.tiles[at]!="grass" || frozen.get(at).copied().unwrap_or(false)
            || !environment::gas_passable(f,at)
            || f.environment.as_ref().is_some_and(|e|e.fire[at]>0.){return None;}
        let volume=f.environment.as_ref().and_then(|e|e.gas_volume.as_ref())
            .and_then(|v|v.get(at)).copied().unwrap_or(0.);
        // Flowers do not replace a passing cloud; native diffusion still
        // decides which gas occupies nearby tiles.
        if volume>0.&&!in_pollen(f,at){return None;}
        (volume<PRESSURE).then_some((at,PRESSURE-volume))
    }).collect();
    if deposits.is_empty(){return Ok(());}
    let depth=f.depth.to_bits();
    let e=environment::initialize(f)?;
    for (at,amount) in deposits {environment::deposit_initialized_gas(e,depth,at,GAS,amount,-1.);}
    f.dirty=true;
    Ok(())
}

#[test]
fn flowers_pollen_uses_gas_slot_and_hastes_only_saidribees_until_they_leave() {
    let mut r:Run=serde_json::from_str(include_str!("../../../fixtures/avatar-room-v1.json")).unwrap();
    r.rooms_first_pollen_birth=true.into();
    let (x,y)=(r.player.x,r.player.y);
    let at=crate::portals::cell(r.floor().unwrap(),x,y).unwrap();
    let exit=crate::portals::cell(r.floor().unwrap(),x+1.,y).unwrap();
    {
        let f=r.floor_mut().unwrap();
        f.doors=Field::Missing;
        let w=f.width();
        for dy in -3isize..=3 {
            for dx in -3isize..=3 {f.tiles[(at as isize+dy*w as isize+dx) as usize]="floor".into();}
        }
        f.tiles[at]="grass".into();f.tiles[exit]="floor".into();
        let mut markers=f.tiles.clone();markers[at]=FLOWERS.into();
        f.rooms_first_terrain=markers.into();
        install(f);assert!(validate(f,true));
        environment::add_gas(f,at,"caustic",9.,-1.).unwrap();
        emit(f,&[]).unwrap();
        assert_eq!(environment::gas_kind_at_tile(f,at),Some("caustic"));
        f.environment=Field::Missing;
        emit(f,&[]).unwrap();
        assert!(in_pollen(f,at));
        assert!(!in_pollen(f,exit));
    }
    let mut bee=r.player.clone();
    bee.creature_kind="long-legged-saidribee".to_owned().into();
    assert!(crate::ai::is_hasted_in(&r,&bee));
    let mut guard=bee.clone(); guard.creature_kind="saidribee-guardian".to_owned().into();
    assert!(crate::ai::is_hasted_in(&r,&guard));
    assert!(!crate::ai::is_hasted_in(&r,&r.player));
    assert!(!environment::creature_hazard_at(&r,&r.player,at));
    bee.x+=1.;
    assert!(!crate::ai::is_hasted_in(&r,&bee));
    bee.conditions.insert("hasted".into(),2.);
    assert!(crate::ai::is_hasted_in(&r,&bee));
    bee.conditions.shift_remove("hasted");
    let f=r.floor_mut().unwrap();
    let mut rng=997;
    for _ in 0..6 {
        emit(f,&[]).unwrap();
        environment::propagate_gas(f,&mut rng,&[]).unwrap();
        if in_pollen(f,exit){break;}
    }
    assert!(in_pollen(f,exit));
    assert!(crate::ai::is_hasted_in(&r,&bee));
    let mut flame=crate::fire_adapter::FireAdapter::new(&mut r,vec![]).unwrap();
    flame.ignite_creature(at,-1.,0.);
    assert!(flame.resolve().unwrap().is_empty());
    drop(flame);
    let f=r.floor().unwrap();
    assert!(!in_pollen(f,at));
    assert_eq!(f.tiles[at],"floor");
    assert!(!active(f));
}
