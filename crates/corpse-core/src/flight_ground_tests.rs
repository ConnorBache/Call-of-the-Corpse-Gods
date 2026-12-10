use super::*;
use crate::Command;

fn flight_room() -> Run {
    let mut r:Run=serde_json::from_str(include_str!("../../../fixtures/avatar-room-v1.json")).unwrap();
    r.simulation_revision=52.0.into();
    r.unlimited_control_amulets_from=0usize.into();
    r.actors.clear();
    r.inventory.clear();
    r.ground.clear();
    r.player.x=2.;r.player.y=2.;
    r.player.hp=100.;r.player.max_hp=100.;
    r.player.abilities.clear();r.player.active.clear();r.player.conditions.clear();
    let f=r.floor_mut().unwrap();
    f.tiles.fill("wall".into());
    let w=f.width();
    f.tiles[2*w+2]="floor".into();
    f.tiles[2*w+3]="floor".into();
    f.environment=Field::Missing; f.doors=Field::Missing; f.vents=Field::Missing;
    f.hellfire=Field::Missing;f.permanent_fire=Field::Missing;f.ichor=Field::Missing;
    r
}

#[test]
fn flight_crosses_lava_but_expiring_above_it_kills() {
    let mut r=flight_room();
    let w=r.floor().unwrap().width();
    r.floor_mut().unwrap().tiles[2*w+3]="lava".into();
    let step=Command::Move{dx:1.,dy:0.};
    let mut grounded=r.clone();
    assert!(crate::engine::dispatch(&mut grounded,&step).unwrap().took_turn);
    assert_eq!(grounded.status,"dead");
    r.player.conditions.insert("flying".into(),2.);
    assert!(crate::engine::dispatch(&mut r,&step).unwrap().took_turn);
    assert_eq!(r.player.x,3.);
    assert_eq!(r.player.hp,r.player.max_hp);
    assert_eq!(cond(&r.player,"burning"),0.);
    assert_eq!(cond(&r.player,"flying"),1.);
    assert!(crate::engine::dispatch(&mut r,&Command::Wait).unwrap().took_turn);
    assert_eq!(r.status,"dead");
    assert_eq!(r.player.hp,0.);
}

#[test]
fn flight_ignores_acid_and_ground_fire_but_not_airborne_caustic_gas() {
    let mut r=flight_room();
    let w=r.floor().unwrap().width();
    let at=2*w+2;
    r.floor_mut().unwrap().tiles[at]="acid".into();
    r.player.conditions.insert("flying".into(),5.);
    tick_environment(&mut r).unwrap();
    assert_eq!(r.player.hp,100.);
    ignite(&mut r,2.,2.,None,None).unwrap();
    let player_id=r.player.id;
    refresh_burning_from_fire(&mut r,player_id).unwrap();
    assert_eq!(cond(&r.player,"burning"),0.);
    // Test gas without an existing flame: gas-fire reactions are airborne too.
    let mut gas_only = flight_room();
    gas_only.player.conditions.insert("flying".into(), 5.);
    add_gas(gas_only.floor_mut().unwrap(), at, "caustic", 100., -1.).unwrap();
    tick_environment(&mut gas_only).unwrap();
    assert!(gas_only.player.hp < 100.);
    assert_eq!(cond(&gas_only.player,"burning"), 0.);
}

#[test]
fn older_replays_and_offscreen_proxy_keep_old_lava_contact() {
    let mut r = flight_room();
    let w = r.floor().unwrap().width();
    r.floor_mut().unwrap().tiles[2*w+3] = "lava".into();
    r.player.conditions.insert("flying".into(), 5.);
    let mut older = r.clone();
    older.unlimited_control_amulets_from = crate::Field::Missing;
    assert!(crate::engine::dispatch(&mut older, &Command::Move { dx:1., dy:0. }).unwrap().took_turn);
    assert_eq!(older.status, "dead");
    let mut flyer = r.player.clone();
    flyer.id = 100.;
    r.player.id = -1.;
    assert!(!airborne_ground_immunity(&r, &flyer));
}
