use super::*;
use crate::{Field, GodbeastEvent};
const ENEMY: f64 = 101.;
fn room(revision: f64) -> Run {
    let mut r: Run = serde_json::from_str(include_str!("../../../fixtures/avatar-room-v1.json")).unwrap();
    r.simulation_revision = revision.into(); r.actors = Default::default(); r.next_id = 200.;
    r.player.x = 14.; r.player.y = 10.; r.player.abilities.clear(); r.player.active.clear(); r.player.conditions.clear();
    let f = r.floor_mut().unwrap(); let w = f.width(); f.tiles.fill("wall".into());
    for y in 8..=12 { for x in 8..=16 { f.tiles[y*w+x] = "floor".into(); } }
    r.actors_at_mut(1.).push(Actor { id: ENEMY, name: "Test enemy".into(), x: 10., y: 10.,
        hp: 100., max_hp: 100., energy: 100., stats: crate::Stats {max_energy:100.,..Default::default()},
        state: "hunting".into(), ..Default::default() });
    r
}
fn set_tile(r: &mut Run, x: usize, y: usize, value: &str) {
    let f=r.floor_mut().unwrap(); let w=f.width(); f.tiles[y*w+x]=value.into();
}
#[test]
fn stairs_block_hostile_neutral_flying_phasing_and_forced_movement_without_rng() {
    for stair in ["up", "down"] { for mode in ["ordinary", "flight", "phase", "forced", "neutral"] {
        let mut r=room(51.);set_tile(&mut r,11,10,stair);
        let a=engine::actor_mut_trusted(&mut r,ENEMY).unwrap();
        match mode {
            "flight" => a.abilities.push("enemy:beast:flight".into()),
            "phase" => a.active.push("etill-phase-through".into()),
            "forced" => {a.conditions.insert("forcedMove".into(),1.);},
            "neutral" => a.state="neutral".into(), _ => {}
        }
        let a=engine::actor(&r,ENEMY).unwrap();
        assert!(!engine::actor_passable(&r,a,11.,10.));
        assert!(!crate::travel::can_traverse(&r,a,11.,10.));
        let rng=r.rng;
        assert!(!engine::move_actor(&mut r,ENEMY,1.,0.,true).unwrap(),"{mode} {stair}");
        assert_eq!(engine::actor(&r,ENEMY).unwrap().x,10.);assert_eq!(r.rng,rng);
    }}
}
#[test]
fn legacy_and_friendly_stair_movement_remain_legal() {
    for revision in [29.,50.,51.] { for state in ["hunting","ally"] {
        let mut r=room(revision);set_tile(&mut r,11,10,"up");
        engine::actor_mut_trusted(&mut r,ENEMY).unwrap().state=state.into();
        assert_eq!(engine::move_actor(&mut r,ENEMY,1.,0.,true).unwrap(),revision<51.||state=="ally");
    }}
    let mut r=room(51.);set_tile(&mut r,13,10,"up");
    assert!(engine::actor_passable(&r,&r.player,13.,10.));
    assert!(crate::travel::can_traverse(&r,&r.player,13.,10.));
}
#[test]
fn pathfinding_routes_around_stairs_instead_of_selecting_a_rejected_step() {
    let mut r=room(51.);set_tile(&mut r,11,10,"down");
    let step=engine::creature_path_step(&mut r,ENEMY,Point{x:14,y:10}).unwrap();
    assert_ne!(step,Point{x:1,y:0});
    assert!(engine::move_actor(&mut r,ENEMY,step.x as f64,step.y as f64,true).unwrap());
}
#[test]
fn teleport_cannot_choose_the_only_other_square_when_it_is_a_stair() {
    for revision in [50.,51.] {
        let mut r=room(revision);r.floor_mut().unwrap().tiles.fill("wall".into());
        set_tile(&mut r,10,10,"floor");set_tile(&mut r,11,10,"up");
        let rng=r.rng;crate::revision50_wave_teleport::teleport(&mut r,ENEMY).unwrap();
        assert_eq!(engine::actor(&r,ENEMY).unwrap().x,if revision<51. {11.} else {10.});
        if revision>=51. {assert_eq!(r.rng,rng);}
    }
}
#[test]
fn population_rejects_stairs_before_ids_or_rng_and_legacy_is_unchanged() {
    let mut r=room(51.);set_tile(&mut r,11,10,"up");let w=r.floor().unwrap().width();
    let mut rng=crate::rng::GenerationRng::new(1234);let original=rng.state;let mut id=100.;
    assert!(crate::population::create_population_actor_revision(&mut id,r.floor_mut().unwrap(),"rat",10*w+11,false,&mut rng,51.).is_err());
    assert_eq!(id,100.);assert_eq!(rng.state,original);
    assert!(crate::population::create_population_actor_revision(&mut id,r.floor_mut().unwrap(),"rat",10*w+11,false,&mut rng,50.).is_ok());
}
#[test]
fn witch_summon_with_only_stairs_free_defers_without_payment_or_randomness() {
    for revision in [50.,51.] {
        let mut r=room(revision);r.floor_mut().unwrap().tiles.fill("wall".into());
        set_tile(&mut r,10,10,"floor");set_tile(&mut r,11,10,"up");set_tile(&mut r,12,10,"floor");r.player.x=12.;
        engine::actor_mut_trusted(&mut r,ENEMY).unwrap().abilities=vec!["enemy:beast:witch".into()];
        let (rng,id,player)=(r.rng,r.next_id,r.player.id);
        assert_eq!(crate::witch::summon(&mut r,ENEMY,player).unwrap(),revision<51.);
        if revision>=51. {assert_eq!((r.rng,r.next_id),(rng,id));assert_eq!(engine::actor(&r,ENEMY).unwrap().energy,100.);}
    }
}
#[test]
fn birther_with_only_stairs_free_defers_without_payment_or_randomness() {
    for revision in [50.,51.] {
        let mut r=room(revision);r.floor_mut().unwrap().tiles.fill("wall".into());
        set_tile(&mut r,10,10,"floor");set_tile(&mut r,11,10,"down");set_tile(&mut r,12,10,"floor");r.player.x=12.;
        engine::actor_mut_trusted(&mut r,ENEMY).unwrap().abilities=vec!["enemy:pale:birth".into()];
        let (rng,id,player)=(r.rng,r.next_id,r.player.id);
        assert_eq!(crate::ai::enemy_action(&mut r,ENEMY,player).unwrap(),revision<51.);
        if revision>=51. {assert_eq!((r.rng,r.next_id),(rng,id));assert_eq!(engine::actor(&r,ENEMY).unwrap().energy,100.);}
    }
}
fn mercuria(revision:f64)->Run {
    let mut r=room(revision);r.actors_at_mut(1.).clear();r.floor_mut().unwrap().tiles.fill("wall".into());
    set_tile(&mut r,10,10,"floor");set_tile(&mut r,11,10,"up");set_tile(&mut r,12,10,"floor");
    set_tile(&mut r,10,11,"down");set_tile(&mut r,10,12,"floor");
    r.floor_mut().unwrap().godbeast_event=GodbeastEvent {kind:"Mercuria".into(),x:10.,y:10.,activated:true.into(),..Default::default()}.into();r
}
#[test]
fn ichor_stops_at_both_stairs_and_cannot_cross_them_legacy_spread_is_retained() {
    for revision in [50.,51.] {
        let mut r=mercuria(revision);let rng=r.rng;
        for _ in 0..4 {crate::ichor::tick_ichor_revision(r.floor_mut().unwrap(),revision);}
        let f=r.floor().unwrap();let w=f.width();let ichor=f.ichor.as_ref().unwrap();
        for at in [10*w+11,10*w+12,11*w+10,12*w+10] {assert_eq!(ichor[at]>0.,revision<51.);}
        assert_eq!(f.tiles[10*w+11],"up");assert_eq!(f.tiles[11*w+10],"down");assert_eq!(r.rng,rng);
    }
}
#[test]
fn opened_frontier_and_fish_spawn_do_not_reintroduce_ichor_or_fish_on_stairs() {
    let mut r=mercuria(51.);crate::ichor::tick_ichor_revision(r.floor_mut().unwrap(),51.);
    let w=r.floor().unwrap().width();crate::ichor::enqueue_opening_revision(r.floor_mut().unwrap(),10*w+11,51.);
    assert_eq!(r.floor().unwrap().ichor.as_ref().unwrap()[10*w+11],0.);
    // A malicious/stale ichor layer cannot admit a fish on a stair either.
    r.player.x=10.;r.player.y=10.;
    let f=r.floor_mut().unwrap();f.ichor.as_mut().unwrap()[10*w+11]=100.;
    f.godbeast_event.as_mut().unwrap().flood_age=8.0.into();let (rng,id)=(r.rng,r.next_id);
    crate::ichor::tick_fish(&mut r).unwrap();assert!(r.actors_at(1.).is_empty());assert_eq!((r.rng,r.next_id),(rng,id));
}
#[test]
fn flood_frontier_save_and_temporal_snapshots_restore_identical_spread() {
    let mut r=mercuria(51.);crate::ichor::tick_ichor_revision(r.floor_mut().unwrap(),51.);
    let mut saved:Run=serde_json::from_str(&crate::storage::serialize(&r).unwrap()).unwrap();
    let snapshot=crate::temporal::Snapshot::capture(&r);
    let anchor=crate::future_anchor::FutureAnchor::capture41(&r).unwrap();
    let mut anchored=anchor.native_state().unwrap().clone();
    r.floor_mut().unwrap().ichor=Field::Missing;snapshot.restore(&mut r).unwrap();
    for state in [&mut r,&mut saved,&mut anchored] {crate::ichor::tick_ichor_revision(state.floor_mut().unwrap(),51.);}
    assert_eq!(r.floor().unwrap().ichor,saved.floor().unwrap().ichor);
    assert_eq!(r.floor().unwrap().godbeast_event,anchored.floor().unwrap().godbeast_event);
    assert_eq!(r.rng,saved.rng);
}

#[test]
fn temporary_command_cannot_move_onto_stairs_before_or_after_expiry() {
    let mut r=room(51.);set_tile(&mut r,11,10,"up");
    let a=engine::actor_mut_trusted(&mut r,ENEMY).unwrap();a.state="ally".into();a.conditions.insert("temporaryAlly".into(),1.);
    assert!(!engine::move_actor(&mut r,ENEMY,1.,0.,true).unwrap());
    let a=engine::actor_mut_trusted(&mut r,ENEMY).unwrap();crate::abilities::clear_status_conditions(a);
    assert_eq!(a.state,"wandering");
    assert!(!engine::move_actor(&mut r,ENEMY,1.,0.,true).unwrap());
    assert_eq!((engine::actor(&r,ENEMY).unwrap().x,engine::actor(&r,ENEMY).unwrap().y),(10.,10.));
}

#[test]
fn temporarily_covered_stairs_cannot_be_occupied_before_restoration() {
    use crate::revision50_terrain::{Cell,Kind,Modification};
    let mut r=room(51.);set_tile(&mut r,11,10,"wall");
    engine::actor_mut_trusted(&mut r,ENEMY).unwrap().active.push("etill-phase-through".into());
    let f=r.floor_mut().unwrap();f.revision50_terrain=vec![Modification{kind:Kind::Wall,
        cells:vec![Cell{x:11,y:10}],previous_tiles:vec!["up".into()],hp:Some(100.)}].into();
    assert!(!engine::actor_passable(&r,engine::actor(&r,ENEMY).unwrap(),11.,10.));
    assert!(!engine::move_actor(&mut r,ENEMY,1.,0.,true).unwrap());
    r.simulation_revision=50.0.into();
    assert!(engine::actor_passable(&r,engine::actor(&r,ENEMY).unwrap(),11.,10.));
}
#[test]
fn forced_fall_chooses_ground_instead_of_destination_stairs() {
    for revision in [50.,51.] {
        let mut r=room(revision);set_tile(&mut r,10,10,"chasm");
        let index=r.floors.iter().position(|f|f.depth==2.).unwrap();
        let f=crate::mutation_journal::make_mut(&mut r.floors[index]);let w=f.width();
        f.tiles.fill("wall".into());f.tiles[10*w+10]="up".into();f.tiles[10*w+11]="floor".into();
        crate::travel::fall_actors_one_level(&mut r,1.,&[ENEMY],None).unwrap();
        let a=r.actors_at(2.).iter().find(|a|a.id==ENEMY).unwrap();
        assert_eq!((a.x,a.y),(if revision>=51.{11.}else{10.},10.));
    }
}

#[test]
fn witch_spell_cooldowns_are_independent_and_keep_legacy_values() {
    for (new_rules, curse, summon) in [(false, 3., 10.), (true, 4., 8.)] {
        let mut r = room(52.);
        r.apollyon_route_birth = true.into();
        r.enemy_energy_v1 = true.into();
        r.hemomancer_split_birth = true.into();
        r.gasser_cooldown_birth = true.into();
        r.child_ruin_birth = true.into();
        r.pale_spitter_plain_birth = true.into();
        r.screamer_twenty_birth = true.into();
        r.birther_twins_birth = true.into();
        r.zillennia_ruin_birth = true.into();
        if new_rules { r.witch_cooldowns_birth = true.into(); }
        assert_eq!(crate::witch::short_cooldowns(&r), new_rules);

        r.tick = 100.;
        engine::actor_mut_trusted(&mut r, ENEMY).unwrap().abilities = vec!["enemy:beast:witch".into()];
        let player = r.player.id;
        assert!(crate::monster_spells::special_action(&mut r, ENEMY, player).unwrap());
        let witch = engine::actor(&r, ENEMY).unwrap();
        assert_eq!(witch.energy, 92.);
        assert_eq!(engine::condition(witch, "monsterSpellReadyAt"), 100. + curse);
        assert_eq!(engine::condition(witch, "rangedRecovery"), 1.);
        assert_eq!(engine::condition(witch, "monsterSpellPhase"), 1.);

        r.tick = 101.;
        assert!(crate::witch::summon(&mut r, ENEMY, player).unwrap());
        let witch = engine::actor(&r, ENEMY).unwrap();
        assert_eq!(witch.energy, 82.);
        assert_eq!(engine::condition(witch, "monsterSpellReadyAt"), 100. + curse);
        assert_eq!(engine::condition(witch, "monsterSummonReadyAt"), 101. + summon);
        r.actors_at_mut(1.).retain(|actor| actor.id == ENEMY);

        r.tick = 100. + curse - 1.;
        assert!(!crate::monster_spells::special_action(&mut r, ENEMY, player).unwrap());
        r.tick += 1.;
        assert!(crate::monster_spells::special_action(&mut r, ENEMY, player).unwrap());
        assert_eq!(engine::condition(engine::actor(&r, ENEMY).unwrap(), "monsterSpellPhase"), 2.);

        r.tick = 101. + summon - 1.;
        assert!(!crate::witch::summon(&mut r, ENEMY, player).unwrap());
        r.tick += 1.;
        assert!(crate::witch::summon(&mut r, ENEMY, player).unwrap());
        assert_eq!(engine::actor(&r, ENEMY).unwrap().energy, 64.);
    }
}

#[test]
fn long_enemy_casts_keep_clear_shots_and_unicorn_cooldown() {
    use crate::monster_horn::{self, HORNLIGHT_READY};
    for (kind, new_rules, can_cast) in [
        ("witch", false, false), ("witch", true, true),
        ("horn-1", false, false), ("horn-1", true, true), ("horn-3", true, false),
    ] {
        let mut r = room(52.);
        r.apollyon_route_birth = true.into();
        r.enemy_energy_v1 = true.into();
        r.hemomancer_split_birth = true.into();
        r.gasser_cooldown_birth = true.into();
        r.child_ruin_birth = true.into();
        r.pale_spitter_plain_birth = true.into();
        r.screamer_twenty_birth = true.into();
        r.birther_twins_birth = true.into();
        r.zillennia_ruin_birth = true.into();
        r.witch_cooldowns_birth = true.into();
        if new_rules { r.long_enemy_casts_birth = true.into(); }
        assert_eq!(crate::monster_spells::long_enemy_casts(&r), new_rules);

        r.floor_mut().unwrap().tiles.fill("floor".into());
        r.player.x = 23.;
        r.player.hp = 1000.;
        r.player.max_hp = 1000.;
        let mut caster = crate::population::create_actor_revision(kind, ENEMY, 10., 10., false, 52.).unwrap();
        caster.energy = 100.;
        if kind != "witch" { caster.abilities.retain(|s| s == "enemy:beast:horn-bolt"); }
        *r.actors_at_mut(1.) = vec![caster];
        let player = r.player.id;
        let cast = if kind == "witch" { crate::monster_spells::special_action } else { monster_horn::special_action };
        let deadline = if kind == "witch" { "monsterSpellReadyAt" } else { HORNLIGHT_READY };
        r.tick = 100.;
        set_tile(&mut r, 16, 10, "wall");
        assert!(!cast(&mut r, ENEMY, player).unwrap(), "{kind} shot through a wall");
        assert_eq!(engine::actor(&r, ENEMY).unwrap().energy, 100.);
        assert_eq!(engine::condition(engine::actor(&r, ENEMY).unwrap(), deadline), 0.);
        set_tile(&mut r, 16, 10, "floor");
        assert_eq!(cast(&mut r, ENEMY, player).unwrap(), can_cast, "{kind} at 13 tiles, new rules={new_rules}");
        if can_cast {
            let source = engine::actor(&r, ENEMY).unwrap();
            assert_eq!(source.energy, 92.);
            assert_eq!(engine::condition(source, "rangedRecovery"), 1.);
            assert_eq!(engine::condition(source, deadline), 104.);
            r.tick = 103.;
            assert!(!cast(&mut r, ENEMY, player).unwrap(), "{kind} cast before cooldown");
            assert_eq!(engine::actor(&r, ENEMY).unwrap().energy, 92.);
            r.tick = 104.;
            assert!(cast(&mut r, ENEMY, player).unwrap(), "{kind} not ready after cooldown");
        }
    }
}

#[test]
fn bombardier_cooldown_waits_fifty_turns_and_still_requires_energy() {
    use crate::monster_bombardier::{self, DETONATE_READY};
    for timed in [false, true] {
        let mut r = room(52.);
        r.apollyon_route_birth = true.into();
        r.enemy_energy_v1 = true.into();
        r.hemomancer_split_birth = true.into();
        r.gasser_cooldown_birth = true.into();
        r.child_ruin_birth = true.into();
        r.pale_spitter_plain_birth = true.into();
        r.screamer_twenty_birth = true.into();
        r.birther_twins_birth = true.into();
        r.zillennia_ruin_birth = true.into();
        r.witch_cooldowns_birth = true.into();
        r.long_enemy_casts_birth = true.into();
        if timed { r.bombardier_cooldown_birth = true.into(); }
        assert_eq!(monster_bombardier::cooldown_enabled(&r), timed);

        let mut caster = crate::population::create_actor_revision("bombardier", ENEMY, 10., 10., false, 52.).unwrap();
        caster.energy = 40.;
        *r.actors_at_mut(1.) = vec![caster];
        r.player.hp = 1000.;
        r.player.max_hp = 1000.;
        let player = r.player.id;
        r.tick = 100.;
        r.player.x = 16.;
        assert!(!monster_bombardier::special_action(&mut r, ENEMY, player).unwrap());
        let actor = engine::actor(&r, ENEMY).unwrap();
        assert_eq!(actor.energy, 40.);
        assert_eq!(engine::condition(actor, DETONATE_READY), 0.);
        r.player.x = 14.;
        assert!(monster_bombardier::special_action(&mut r, ENEMY, player).unwrap());
        let actor = engine::actor(&r, ENEMY).unwrap();
        assert_eq!(actor.energy, 0.);
        assert_eq!(engine::condition(actor, DETONATE_READY), if timed { 150. } else { 0. });
        assert_eq!(r.player.hp, 500.);

        r.player.hp = 1000.;
        r.tick = 149.;
        engine::actor_mut_trusted(&mut r, ENEMY).unwrap().energy = 15.;
        assert_eq!(monster_bombardier::special_action(&mut r, ENEMY, player).unwrap(), !timed);
        if timed {
            assert_eq!(r.player.hp, 1000.);
            assert_eq!(engine::actor(&r, ENEMY).unwrap().energy, 15.);
            r.tick = 150.;
            engine::actor_mut_trusted(&mut r, ENEMY).unwrap().energy = 0.;
            assert!(!monster_bombardier::special_action(&mut r, ENEMY, player).unwrap());
            engine::actor_mut_trusted(&mut r, ENEMY).unwrap().energy = 15.;
            assert!(monster_bombardier::special_action(&mut r, ENEMY, player).unwrap());
            assert_eq!(engine::condition(engine::actor(&r, ENEMY).unwrap(), DETONATE_READY), 200.);
        }
    }
}

#[test]
fn river_drake_water_jet_has_three_turn_cooldown_and_retains_recovery() {
    use crate::monster_grab::{self, WATER_JET_READY};
    let mut current = crate::startup::create_avatar_run("0-5-11:water-jet").unwrap();
    current.no_enemy_energy_birth = crate::Field::Missing;
    let d = current.depth;
    current.player.x = 14.;
    current.player.y = 10.;
    current.player.hp = 1000.;
    current.player.max_hp = 1000.;
    current.player.abilities.clear();
    current.player.active.clear();
    current.player.conditions.clear();
    let f = current.floor_mut().unwrap();
    f.tiles.fill("floor".into());
    f.lights.fill(100.);
    f.doors = Field::Missing;
    f.portals = Field::Missing;
    f.non_euclidean = Field::Missing;
    let mut drake = crate::population::create_actor_revision("river-drake", ENEMY, 10., 10., false, 52.).unwrap();
    drake.energy = 40.;
    *current.actors_at_mut(d) = vec![drake];
    let player = current.player.id;
    for timed in [false, true] {
        let mut r = current.clone();
        if !timed { r.river_drake_jet_birth = Field::Missing; }
        assert_eq!(monster_grab::jet_cooldown_enabled(&r), timed);
        r.tick = 100.;
        set_tile(&mut r, 12, 10, "wall");
        assert!(!monster_grab::water_jet(&mut r, ENEMY, player).unwrap());
        let a = engine::actor(&r, ENEMY).unwrap();
        assert_eq!(a.energy, 40.);
        assert_eq!(engine::condition(a, WATER_JET_READY), 0.);
        set_tile(&mut r, 12, 10, "floor");
        assert!(monster_grab::water_jet(&mut r, ENEMY, player).unwrap());
        let a = engine::actor(&r, ENEMY).unwrap();
        assert_eq!(a.energy, 32.);
        assert_eq!(engine::condition(a, "rangedRecovery"), 1.);
        assert_eq!(engine::condition(a, WATER_JET_READY), if timed { 103. } else { 0. });
        assert!(crate::ai::recover_ranged(&mut r, ENEMY));
        r.player.x = 14.;
        r.tick = 102.;
        assert_eq!(monster_grab::water_jet(&mut r, ENEMY, player).unwrap(), !timed);
        if timed {
            assert_eq!(engine::actor(&r, ENEMY).unwrap().energy, 32.);
            r.tick = 103.;
            assert!(monster_grab::water_jet(&mut r, ENEMY, player).unwrap());
            assert_eq!(engine::actor(&r, ENEMY).unwrap().energy, 24.);
        }
    }
}

#[test]
fn tricorn_hornlight_and_beckon_have_independent_world_cooldowns() {
    use crate::monster_horn::{self, BECKON_READY, HORNLIGHT_READY};
    let mut r = crate::startup::create_avatar_run("0-5-11:tricorn-spells").unwrap();
    r.no_enemy_energy_birth = crate::Field::Missing;
    let f = r.floor_mut().unwrap();
    f.tiles.fill("floor".into());
    f.lights.fill(100.);
    f.doors = Field::Missing;
    f.portals = Field::Missing;
    f.non_euclidean = Field::Missing;
    r.player.x = 23.;
    r.player.y = 10.;
    r.player.hp = 1000.;
    r.player.max_hp = 1000.;
    r.player.conditions.clear();
    r.player.abilities.clear();
    r.player.active.clear();
    let id = r.next_id;
    let player = r.player.id;
    let mut horn = crate::population::create_actor_revision("horn-3", id, 10., 10., false, 52.).unwrap();
    horn.energy = 100.;
    horn.state = "hunting".into();
    *r.actors_at_mut(r.depth) = vec![horn];
    r.tick = 100.;
    assert!(monster_horn::special_action(&mut r, id, player).unwrap());
    let a = engine::actor(&r, id).unwrap();
    assert_eq!(engine::condition(a, BECKON_READY), 106.);
    assert_eq!(a.energy, 88.);
    assert_ne!(r.player.x, 23.);
    assert!(!r.player.conditions.contains_key(crate::beckoning_skip::TAG));

    r.player.x = 23.;
    r.player.y = 10.;
    r.tick = 101.;
    set_tile(&mut r, 16, 10, "wall");
    assert!(!monster_horn::special_action(&mut r, id, player).unwrap());
    assert_eq!(engine::actor(&r, id).unwrap().energy, 88.);
    set_tile(&mut r, 16, 10, "floor");
    assert!(monster_horn::special_action(&mut r, id, player).unwrap());
    let a = engine::actor(&r, id).unwrap();
    assert_eq!(a.energy, 80.);
    assert_eq!(engine::condition(a, HORNLIGHT_READY), 105.);
    assert_eq!(engine::condition(a, "rangedRecovery"), 1.);
    assert_eq!(r.player.x, 23.);
    assert!(crate::ai::recover_ranged(&mut r, id));
    r.tick = 104.;
    assert!(!monster_horn::special_action(&mut r, id, player).unwrap());
    r.tick = 105.;
    assert!(monster_horn::special_action(&mut r, id, player).unwrap());
    assert_eq!(engine::actor(&r, id).unwrap().energy, 72.);
    r.tick = 106.;
    assert!(crate::ai::recover_ranged(&mut r, id));
    assert!(monster_horn::special_action(&mut r, id, player).unwrap());
    let a = engine::actor(&r, id).unwrap();
    assert_eq!(a.energy, 60.);
    assert_eq!(engine::condition(a, BECKON_READY), 112.);
    assert_eq!(engine::condition(a, HORNLIGHT_READY), 109.);
}

#[test]
fn horn_stone_seal_cooldown_is_independent_and_outlasts_the_wall() {
    for kind in ["horn-5", "horn-7"] { check_tuned_horn_spells(kind); }
}

fn check_tuned_horn_spells(kind: &str) {
    use crate::monster_horn::{self, BECKON_READY, HORNLIGHT_READY, STONE_SEAL_READY};
    let mut r = crate::startup::create_avatar_run("0-5-11:pentacorn-spells").unwrap();
    r.no_enemy_energy_birth = crate::Field::Missing;
    let f = r.floor_mut().unwrap();
    f.tiles.fill("floor".into());
    f.lights.fill(100.);
    f.doors = Field::Missing;
    f.portals = Field::Missing;
    f.non_euclidean = Field::Missing;
    r.player.x = 14.;
    r.player.y = 10.;
    r.player.hp = 1000.;
    r.player.max_hp = 1000.;
    r.player.abilities.clear();
    r.player.conditions.clear();
    r.player.active.clear();
    let player = r.player.id;
    let id = r.next_id;
    let mut a = crate::population::create_actor_revision(kind, id, 10., 10., false, 52.).unwrap();
    a.energy = 100.;
    a.state = "hunting".into();
    *r.actors_at_mut(r.depth) = vec![a];
    r.tick = 100.;
    assert!(monster_horn::special_action(&mut r, id, player).unwrap());
    let a = engine::actor(&r, id).unwrap();
    assert_eq!(a.energy, 85.);
    assert_eq!(engine::condition(a, "raisedWallExpires"), 105.);
    assert_eq!(engine::condition(a, STONE_SEAL_READY), 120.);
    let wall = r.floor().unwrap().tiles.iter().position(|t| t == "wall").unwrap();
    r.tick = 105.;
    crate::stone_seal_rules::expire(&mut r);
    monster_horn::world_turn(&mut r);
    assert_eq!(r.floor().unwrap().tiles[wall], "floor");
    r.player.x = 23.;
    assert!(monster_horn::special_action(&mut r, id, player).unwrap());
    let a = engine::actor(&r, id).unwrap();
    assert_eq!(a.energy, 73.);
    assert_eq!(engine::condition(a, BECKON_READY), 111.);
    r.player.x = 23.;
    r.player.y = 10.;
    r.tick = 106.;
    assert!(monster_horn::special_action(&mut r, id, player).unwrap());
    let a = engine::actor(&r, id).unwrap();
    assert_eq!(a.energy, 65.);
    assert_eq!(engine::condition(a, HORNLIGHT_READY), 110.);
    assert_eq!(engine::condition(a, STONE_SEAL_READY), 120.);
    assert!(crate::ai::recover_ranged(&mut r, id));
    r.player.x = 14.;
    r.tick = 119.;
    assert!(monster_horn::special_action(&mut r, id, player).unwrap()); // Hornlight, not Stone Seal.
    assert_eq!(engine::condition(engine::actor(&r, id).unwrap(), "raisedWallExpires"), 0.);
    r.tick = 120.;
    assert!(crate::ai::recover_ranged(&mut r, id));
    assert!(monster_horn::special_action(&mut r, id, player).unwrap()); // Stone Seal while Hornlight cools down.
    let a = engine::actor(&r, id).unwrap();
    assert_eq!(engine::condition(a, "raisedWallExpires"), 125.);
    assert_eq!(engine::condition(a, STONE_SEAL_READY), 140.);
}

#[test]
fn valta_moonbeam_has_no_range_cap_and_cools_down_after_firing() {
    use crate::monster_moon::{self, MOONBEAM_READY};
    let mut r = crate::startup::create_avatar_run("0-5-11:moonbeam").unwrap();
    r.no_enemy_energy_birth = crate::Field::Missing;
    let f = r.floor_mut().unwrap();
    f.tiles.fill("floor".into());
    f.lights.fill(100.);
    f.doors = Field::Missing;
    f.portals = Field::Missing;
    f.non_euclidean = Field::Missing;
    r.player.x = 30.;
    r.player.y = 10.;
    r.player.hp = 100_000.;
    r.player.max_hp = 100_000.;
    r.player.base_max_hp = 100_000.0.into();
    r.player.conditions.clear();
    r.player.abilities.clear();
    r.player.active.clear();
    let id = r.next_id;
    let player = r.player.id;
    let mut a = crate::population::create_actor_revision("valta", id, 10., 10., false, 52.).unwrap();
    a.energy = 100.;
    a.state = "hunting".into();
    *r.actors_at_mut(r.depth) = vec![a];
    r.tick = 100.;
    let mut legacy = r.clone();
    legacy.valta_moonbeam_birth = Field::Missing;
    assert!(!monster_moon::special_action(&mut legacy, id, player, false).unwrap());
    set_tile(&mut r, 20, 10, "wall");
    assert!(!monster_moon::special_action(&mut r, id, player, false).unwrap());
    assert_eq!(engine::actor(&r, id).unwrap().energy, 100.);
    set_tile(&mut r, 20, 10, "floor");
    assert!(monster_moon::special_action(&mut r, id, player, false).unwrap());
    let a = engine::actor(&r, id).unwrap();
    assert_eq!(a.energy, 80.);
    assert_eq!(engine::condition(a, "laserCharge"), 1.);
    assert_eq!(engine::condition(a, MOONBEAM_READY), 0.);
    r.tick = 101.;
    set_tile(&mut r, 20, 10, "wall");
    assert!(!monster_moon::special_action(&mut r, id, player, false).unwrap());
    assert_eq!(engine::condition(engine::actor(&r, id).unwrap(), "laserCharge"), 1.);
    r.tick = 102.;
    set_tile(&mut r, 20, 10, "floor");
    assert!(monster_moon::special_action(&mut r, id, player, false).unwrap());
    let a = engine::actor(&r, id).unwrap();
    assert_eq!(a.energy, 80.);
    assert_eq!(engine::condition(a, "laserCharge"), 0.);
    assert_eq!(engine::condition(a, "rangedRecovery"), 1.);
    assert_eq!(engine::condition(a, MOONBEAM_READY), 107.);
    assert!(crate::ai::recover_ranged(&mut r, id));
    r.tick = 106.;
    assert!(!monster_moon::special_action(&mut r, id, player, false).unwrap());
    r.tick = 107.;
    let a = engine::actor(&r, id).unwrap();
    let b = &r.player;
    assert!(b.hp > 0., "the target must survive to exercise a second cast");
    assert!(crate::projectiles::possible_shot_range(&r, a, b, f64::INFINITY).is_some());
    assert!(monster_moon::special_action(&mut r, id, player, false).unwrap());
    assert_eq!(engine::actor(&r, id).unwrap().energy, 60.);
}

#[test]
fn heartless_summons_and_free_queen_preserve_legacy_energy_and_drops() {
    let mut current = crate::startup::create_avatar_run("0-5-11:heartless-summons").unwrap();
    current.no_enemy_energy_birth = crate::Field::Missing;
    let d = current.depth;
    let player = current.player.id;
    current.player.x = 14.;
    current.player.y = 10.;
    current.player.abilities.clear();
    current.player.active.clear();
    let f = current.floor_mut().unwrap();
    f.tiles.fill("floor".into());
    f.lights.fill(100.);
    f.doors = Field::Missing;
    f.portals = Field::Missing;
    f.non_euclidean = Field::Missing;
    f.environment = Field::Missing;
    for new_rules in [false, true] {
        for name in ["saidribee-queen", "witch"] {
            let queen = name == "saidribee-queen";
            let mut r = current.clone();
            if !new_rules { r.heartless_summons_birth = Field::Missing; }
            let id = r.next_id;
            r.next_id += 1.;
            let mut parent = crate::population::create_actor_revision(name, id, 10., 10., false, 52.).unwrap();
            parent.heartless = false.into();
            parent.state = "hunting".into();
            parent.energy = if queen && new_rules { 0. } else { 20. };
            *r.actors_at_mut(d) = vec![parent];
            let summon = if queen { crate::saidribee_queen::summon } else { crate::witch::summon };
            let child_id = r.next_id;
            r.tick = 100.;
            assert_eq!(crate::abilities::highest_energy_cost(&mut r, id).unwrap(),
                if queen { if new_rules { 0. } else { 15. } } else { 10. });
            assert!(summon(&mut r, id, player).unwrap());
            let parent = engine::actor(&r, id).unwrap();
            let cooldown = if queen { 10. } else { 8. };
            assert_eq!(parent.energy, if queen { if new_rules { 0. } else { 5. } } else { 10. });
            assert_eq!(engine::condition(parent, "monsterSummonReadyAt"), 100. + cooldown);
            assert_eq!(engine::actor(&r, child_id).unwrap().heartless.value_or(false), new_rules);
            assert!(!summon(&mut r, id, player).unwrap());
            engine::actor_mut_trusted(&mut r, child_id).unwrap().hp = 0.;
            engine::death_if_nonpositive(&mut r, child_id).unwrap();
            assert_eq!(r.next_id, child_id + if new_rules { 1. } else { 2. });
            if queen && new_rules {
                r.tick = 110.;
                assert!(summon(&mut r, id, player).unwrap());
                assert_eq!(engine::actor(&r, id).unwrap().energy, 0.);
            }
        }
    }
}

#[test]
fn other_explicit_summons_are_heartless_but_natural_spawns_are_not() {
    let mut r = crate::startup::create_avatar_run("0-5-11:heartless-other").unwrap();
    let d = r.depth;
    *r.actors_at_mut(d) = vec![];
    let clone = crate::mini_me::preview(&r, 10., 10.);
    let clone_id = clone.id;
    crate::mini_me::commit(&mut r, clone).unwrap();
    assert!(engine::actor(&r, clone_id).unwrap().heartless.value_or(false));
    r.player.x = 14.; r.player.y = 10.;
    let f = r.floor_mut().unwrap();
    let w = f.width();
    let at = 10 * w + 11;
    f.tiles.fill("floor".into());
    let mut ichor = vec![0.; f.tiles.len()];
    ichor[at] = 1.;
    f.ichor = ichor.into();
    f.godbeast_event = GodbeastEvent {kind:"Mercuria".into(),x:11.,y:10.,activated:true.into(),
        flood_age:8.0.into(),..Default::default()}.into();
    let fish_id = r.next_id;
    crate::ichor::tick_fish(&mut r).unwrap();
    assert!(engine::actor(&r, fish_id).unwrap().heartless.value_or(false));
    assert!(!crate::population::create_actor_revision("rat", r.next_id, 12., 10., false, 52.)
        .unwrap().heartless.value_or(false));
}
