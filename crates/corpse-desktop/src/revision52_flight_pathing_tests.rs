//! Known terrain, projected flight settlement, and real automatic movement.
use super::*;
use super::revision52_shallow_water_pathing_tests::{room, set_tile, corridor, W, N};

fn bridge(tiles: &[&str]) -> Run {
    let mut r = room();
    corridor(&mut r);
    for (i, tile) in tiles.iter().enumerate() {
        set_tile(&mut r, i + 2, 4, tile);
    }
    r
}

fn route(r: &Run, target: usize) -> Vec<Step> {
    Knowledge::observe(r, &[true; N], |_| false).unwrap().path(target, 4, false)
}

#[test]
fn flight_crosses_water_chasms_and_mouths_only_with_enough_time() {
    let mut r = bridge(&["water", "chasm", "mouth"]);
    assert!(route(&r, 5).is_empty());
    r.player.conditions.insert("flying".into(), 3.);
    assert!(route(&r, 5).is_empty(), "flight expires before reaching safety");
    r.player.conditions.insert("flying".into(), 4.);
    assert_eq!(route(&r, 7).iter().map(|s| s.x).collect::<Vec<_>>(), [2,3,4,5,6,7]);
    r.player.conditions.insert("flying".into(), 1.);
    r.player.abilities.push("anavani-ascend".into());
    assert_eq!(route(&r, 7).len(), 6, "temporary flight expiry doesn't cancel permanent flight");
}

#[test]
fn last_flight_turn_can_land_but_cannot_end_over_a_gap() {
    let mut r = bridge(&["chasm"]);
    r.player.conditions.insert("flying".into(), 1.);
    assert!(route(&r, 2).is_empty());
    assert!(matches!(start(&r, 2, 4), Start::NoPath));
    r.player.conditions.insert("flyingFresh".into(), 1.);
    assert_eq!(route(&r, 3).len(), 2);
    r.player.conditions.shift_remove("flyingFresh");
    r.phase = "haste".to_string().into();
    r.player.conditions.insert("hasted".into(), 1.);
    assert_eq!(route(&r, 3).len(), 2, "a free hasted step does not consume flight");
    r.player.conditions.shift_remove("hasted");
    r.player.abilities.push("enemy:beast:fast".into());
    assert_eq!(route(&r, 3).len(), 2, "a Fast first movement does not consume flight");
    r.player.conditions.insert("slowed".into(), 1.);
    r.player.conditions.insert("flying".into(), 2.);
    assert!(route(&r, 3).is_empty(), "Slowed can spend the last two ticks in one action");
}

#[test]
fn real_click_travel_flies_over_deep_current_and_lands_when_levitation_expires() {
    let mut r = bridge(&["water", "water"]);
    let mut current = vec![0.;N];
    current[4*W+2] = 3.;
    r.floor_mut().unwrap().currents = current.into();
    r.player.conditions.insert("flying".into(), 3.);
    let hover = path_to(&r, 4, 4, true);
    assert_eq!(hover.iter().map(|s| (s.x,s.arrival_x)).collect::<Vec<_>>(), [(2,2),(3,3),(4,4)]);
    let Start::Walk(mut walk) = start(&r, 4, 4) else { panic!("distant click should fly across the water"); };
    let depth = r.depth;
    for x in [2.,3.,4.] {
        let command = walk.next_command(&r).unwrap().unwrap();
        assert!(engine::dispatch(&mut r,&command).unwrap().took_turn);
        assert_eq!((r.depth,r.player.x,r.player.y),(depth,x,4.));
        walk.after_step(&r,false).unwrap();
    }
    assert_eq!(c(&r.player,"flying"),0.);
    assert!(walk.path().is_empty());
}

#[test]
fn short_flight_uses_safe_detour_instead_of_the_direct_water_shortcut() {
    let mut r = room();
    for x in 2..=5 { set_tile(&mut r,x,4,"water"); }
    r.player.conditions.insert("flying".into(), 2.);
    let path = route(&r, 6);
    assert!(!path.is_empty());
    assert!(path.iter().skip(1).all(|s| !(2..=5).contains(&s.x) || s.y != 4),
        "only the first move can take this avatar over water before landing");
    r.player.conditions.insert("flying".into(), 8.);
    assert_eq!(route(&r, 6).iter().map(|s| s.y).collect::<Vec<_>>(), [4,4,4,4,4]);
}

#[test]
fn remembered_water_is_flyable_but_unexplored_water_is_never_a_route() {
    let mut r = bridge(&["water"]);
    r.player.conditions.insert("flying".into(), 2.);
    r.floor_mut().unwrap().tiles[4*W+2]="wall".into();
    let remembered = Knowledge::observe(&r, &[false;N], |_| false).unwrap();
    assert_eq!(remembered.path(3,4,false).len(), 2);
    r.floor_mut().unwrap().seen[4*W+2] = false;
    let obscured = Knowledge::observe(&r, &[false;N], |_| false).unwrap();
    assert!(obscured.path(3,4,false).is_empty());
}

#[test]
fn portal_arrival_requires_enough_flight_to_remain_over_its_exit() {
    let mut r = bridge(&[]);
    set_tile(&mut r, 6, 4, "chasm");
    r.floor_mut().unwrap().portals = vec![corpse_core::portals_generation::PortalPair {
        a: 4*W+2, b: 4*W+6, color_index: 0,
    }].into();
    r.player.conditions.insert("flying".into(), 1.);
    assert!(route(&r, 7).is_empty());
    assert!(matches!(start(&r, 2, 4), Start::NoPath));
    r.player.conditions.insert("flying".into(), 2.);
    let path = route(&r, 7);
    assert_eq!(path.iter().map(|s| (s.x, s.arrival_x)).collect::<Vec<_>>(), [(2,6),(7,7)]);
    let before = r.depth;
    for step in path {
        let command = Command::Move { dx: step.x as f64 - r.player.x, dy: 0. };
        assert!(engine::dispatch(&mut r, &command).unwrap().took_turn);
        assert_eq!((r.depth, r.player.x), (before, step.arrival_x as f64));
    }
    assert_eq!(c(&r.player,"flying"),0.);
}

#[test]
fn lava_route_requires_airborne_crossing_and_never_plans_to_land_in_lava() {
    let mut r=bridge(&["lava","lava"]);
    r.unlimited_control_amulets_from=0usize.into();
    assert!(route(&r,4).is_empty());
    let Start::Direct(command)=start(&r,2,4) else { panic!("adjacent lava click must reach the confirmation"); };
    assert!(crate::hazards_ui::intentional(&r,&command).unwrap().contains("lava"));
    r.player.conditions.insert("flying".into(),2.);
    assert!(route(&r,4).is_empty());
    r.player.conditions.insert("flying".into(),3.);
    assert_eq!(route(&r,4).iter().map(|s|s.x).collect::<Vec<_>>(),[2,3,4]);
    for (x,tile) in [(3,"acid"),(3,"teeth")] {
        set_tile(&mut r,x,4,tile);
        r.player.conditions.insert("flying".into(),2.);
        assert!(route(&r,4).is_empty(),"do not land on {tile} when flight runs out");
    }
}
