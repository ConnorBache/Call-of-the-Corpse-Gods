//! Rooms First Ground Arms use the existing sticky-terrain attempt state.
use crate::{Actor, Floor, Run};

pub const TERRAIN:&str="ground arms";
pub const GRAB:&str="The ground arms grab you!";
pub const HELD:&str="The ground arms prevent you from moving!";

pub fn at(f:&Floor,at:usize)->bool {
    f.tiles.get(at).is_some_and(|t|t=="floor")
        && f.rooms_first_terrain.as_ref().and_then(|v|v.get(at)).is_some_and(|t|t==TERRAIN)
}

pub(crate) fn grips(r:&Run,a:&Actor,at_index:usize)->bool {
    r.rooms_first_shifting_pits_birth.value_or(false) && !crate::dreamwalking::context_dream(r)
        && crate::dreamwalking::contact_plane(r,a) && !crate::travel::flying(r,a)
        && r.floor().is_some_and(|f|at(f,at_index))
}

pub(crate) fn arrival(r:&mut Run,id:f64,old:usize) {
    let Some(a)=crate::engine::actor(r,id) else{return;};
    let Some(i)=r.floor().and_then(|f|crate::portals::cell(f,a.x,a.y)) else{return;};
    if i==old || a.hp<=0. || a.dead.value_or(false) || crate::revision50_nightmares::is_decoy(a)
        || !grips(r,a,i) {return;}
    if id==r.player.id {
        crate::engine::log(r,GRAB,"player");
    } else if crate::vision::visible_actor(r,a) {
        let name=crate::actor_presentation::name(r,a);
        crate::engine::log(r,format!("The ground arms grab {name}!"),"player");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Command,Field,engine::{condition,dispatch}};

    fn scene()->Run {
        let mut r:Run=serde_json::from_str(include_str!("../../../fixtures/avatar-room-v1.json")).unwrap();
        r.simulation_revision=52.0.into();
        r.rooms_first_shifting_pits_birth=true.into();
        r.actors.clear();r.ground.clear();r.inventory.clear();r.offers.clear();
        r.player.x=10.;r.player.y=10.;r.player.conditions.clear();r.player.abilities.clear();r.player.active.clear();
        let f=r.floor_mut().unwrap();let w=f.width();
        f.tiles.fill("floor".into());
        f.rooms_first_terrain=vec!["stomach lining".into();f.tiles.len()].into();
        let terrain=f.rooms_first_terrain.as_mut().unwrap();
        terrain[10*w+11]=TERRAIN.into();terrain[10*w+12]=TERRAIN.into();
        f.environment=Field::Missing;f.doors=Field::Missing;f.vents=Field::Missing;f.ichor=Field::Missing;
        f.hellfire=Field::Missing;f.permanent_fire=Field::Missing;f.roots=Field::Missing;f.slime=Field::Missing;f.mud=Field::Missing;
        r
    }

    #[test]
    fn ground_arms_grab_on_entry_and_hold_one_departure_per_tile() {
        let mut r=scene();
        let step=Command::Move{dx:1.,dy:0.};
        for (x, held) in [(11.,false),(11.,true),(12.,false),(12.,true),(13.,false)] {
            let tick=r.tick;
            let out=dispatch(&mut r,&step).unwrap();
            assert!(out.took_turn);
            assert!(r.tick>tick);
            assert_eq!(r.player.x,x);
            assert_eq!(out.terrain_delayed_move,held);
            assert_eq!(condition(&r.player,"stuck")>0.,held);
        }
        assert_eq!(r.log.iter().filter(|s|s.as_str()==GRAB).count(),2);
        assert_eq!(r.log.iter().filter(|s|s.as_str()==HELD).count(),2);
    }

    #[test]
    fn ground_arms_do_not_grab_airborne_or_legacy_actors() {
        for current in [false,true] {
            let mut r=scene();
            if current {r.player.conditions.insert("flying".into(),6.);}
            else {r.rooms_first_shifting_pits_birth=Field::Missing;}
            let step=Command::Move{dx:1.,dy:0.};
            for x in [11.,12.,13.] {
                assert!(!dispatch(&mut r,&step).unwrap().terrain_delayed_move);
                assert_eq!(r.player.x,x);
            }
            assert!(!r.log.iter().any(|s|s==GRAB||s==HELD));
        }
    }
}
