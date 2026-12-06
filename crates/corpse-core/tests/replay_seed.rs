use corpse_core::{
    Field,
    replay::{ReplayRecord, ReplaySession},
    storage,
};
fn record(seed: &str, mode: &str) -> ReplayRecord {
    ReplayRecord {
        playtest: Field::Missing,
        fast_mode: Field::Missing,
        compressed_depths: Field::Missing,
        version: 1.0,
        revert_policy: Field::Missing,
        snapshot_from: Field::Missing,
        firebolt_travel_from: Field::Missing,
        amulet_rules_from: Field::Missing,
        potion_rules_from: Field::Missing,
        ring_rules_from: Field::Missing,
        gas_rules_from: Field::Missing,
        commandment_rules_from: Field::Missing,
        screamer_rules_from: Field::Missing,
        ragelight_rules_from: Field::Missing,
        balance_rules_from: Field::Missing,
        collapse_rules_from: Field::Missing,
        blood_mist_fire_rules_from: Field::Missing,
        half_here_lock_from: Field::Missing,
        half_here_energy_from: Field::Missing,
        screamer_range_from: Field::Missing,
        death_gas_rules_from: Field::Missing,
        minotaur_bump_from: Field::Missing,
        borge_throw_from: Field::Missing,
        banshee_shriek_from: Field::Missing,
        phantasmii_discount_from: Field::Missing,
        local_floor_ticks_from: Field::Missing,
        minotaur_straight_from: Field::Missing,
        mercuria_amulet_from: Field::Missing,
        phantasmii_blessings_from: Field::Missing,
        phantasmii_birth_shards: Field::Missing,
        execute_rules_from: Field::Missing,
        soul_stone_from: Field::Missing,
        loot_redesign_birth: Field::Missing,
        encounter_cycle_birth: Field::Missing,
        normal_allies_birth: Field::Missing,
        small_power_potions_birth: Field::Missing,
        whole_power_potions_birth: Field::Missing,
        power_rings_birth: Field::Missing,
        no_water_stamps_birth: Field::Missing,
        first_sight_grace_birth: Field::Missing,
        danger_hearts_birth: Field::Missing,
        composite_bow_upgrade_birth: Field::Missing,
        linear_amulet_damage_birth: Field::Missing,
        enemy_offense_tuning_birth: Field::Missing,
        chimera_offense_tuning_birth: Field::Missing,
        rooms_first_birth: Field::Missing,
        unspeak_cooldowns_birth: Field::Missing,
        encounter_density_birth: Field::Missing,
        apollyon_route_birth: Field::Missing,
        enemy_energy_v1: Field::Missing,
        hemomancer_split_birth: Field::Missing,
        gasser_cooldown_birth: Field::Missing,
        child_ruin_birth: Field::Missing,
        pale_spitter_plain_birth: Field::Missing,
        screamer_twenty_birth: Field::Missing,
        birther_twins_birth: Field::Missing,
        zillennia_ruin_birth: Field::Missing,
        witch_cooldowns_birth: Field::Missing,
        long_enemy_casts_birth: Field::Missing,
        bombardier_cooldown_birth: Field::Missing,
        greater_chomper_plain_birth: Field::Missing,
        greater_spitter_cooldown_birth: Field::Missing,
        greater_gasser_cooldown_birth: Field::Missing,
        greater_screamer_cooldown_birth: Field::Missing,
        greater_birther_twins_birth: Field::Missing,
        river_drake_jet_birth: Field::Missing,
        tricorn_spells_birth: Field::Missing,
        pentacorn_spells_birth: Field::Missing,
        valta_moonbeam_birth: Field::Missing,
        heptacorn_spells_birth: Field::Missing,
        dragon_flight_cooldown_birth: Field::Missing,
        heartless_summons_birth: Field::Missing,
        no_enemy_energy_birth: Field::Missing,
        strong_power_potions_birth: Field::Missing,
        combat_pack_rules_from: Field::Missing,
        river_on_stone_from: Field::Missing,
        potion_retirements_from: Field::Missing,
        remains_rules_from: Field::Missing,
        beckoning_rules_from: Field::Missing,
        riptide_rally_from: Field::Missing,
        star_power_from: Field::Missing,
        dream_shards_from: Field::Missing,
        stone_seal_from: Field::Missing,
        adjacent_attack_sight_from: Field::Missing,
        ichor_fire_rules_from: Field::Missing,
        vent_dispersion_from: Field::Missing,
        collapse_landing_and_teeth_from: Field::Missing,
        brush_silhouette_from: Field::Missing,
        inventor_heart_only_from: Field::Missing,
        vision_birthers_from: Field::Missing,
        flood_ichor_from: Field::Missing,
        bombardier_retaliation_from: Field::Missing,
        avatar_starter_policy: Field::Missing,
        ember_rules_from: Field::Missing,
        steam_rules_from: Field::Missing,
        future_floor_rules_from: Field::Missing,
        seed: seed.into(),
        mode: mode.into(),
        dev: false,
        commands: vec![],
        simulation_revision: Field::Value(29.0),
        depth: Field::Missing,
        tick: Field::Missing,
        status: Field::Missing,
        saved_at: Field::Missing,
        rooms_first_cyclic_vents_birth: Field::Missing,
        rooms_first_fungus_feasts_birth: Field::Missing,
        rooms_first_native_birth: Field::Missing,
        whole_heart_energy_from: Field::Missing,
    }
}
#[test]
fn seeded_replay_initial_state_matches_reference() {
    let fixture: serde_json::Value =
        serde_json::from_str(include_str!("../../../fixtures/startup-v48.json")).unwrap();
    for r in fixture["runs"].as_array().unwrap() {
        let mut session = ReplaySession::create(
            record(r["seed"].as_str().unwrap(), r["mode"].as_str().unwrap()),
            true,
        )
        .unwrap();
        assert!(storage::canonical_equal(
            &storage::canonical_value(&session.engine.run).unwrap(),
            r
        ));
        assert!(session.finished());
        assert!(!session.step().unwrap());
        session.engine.run.player.hp = 1.0;
        session.restart().unwrap();
        assert!(storage::canonical_equal(
            &storage::canonical_value(&session.engine.run).unwrap(),
            r
        ));
    }
}
#[test]
fn replay_revision_rejects_before_generation() {
    let mut r = record("test", "Avatar");
    r.simulation_revision = Field::Missing;
    assert!(ReplaySession::create(r, true).is_err());
    let mut r = record("test", "Avatar");
    r.simulation_revision = Field::Value(28.0);
    assert!(ReplaySession::create(r, false).is_err());
    let mut r = record("test", "Avatar");
    r.mode = "Invalid".into();
    assert!(ReplaySession::create(r, false).is_err());
}
#[test]
fn replay_steps_preserve_events_and_rejection_cursor() {
    let initial: corpse_core::Run =
        serde_json::from_str(include_str!("../../../fixtures/avatar-room-v1.json")).unwrap();
    let mut r = record(&initial.seed, &initial.mode);
    r.dev = initial.dev;
    r.commands = vec![
        corpse_core::Command::Wait,
        corpse_core::Command::Dev {
            action: "not-supported".into(),
        },
    ];
    let mut replay = ReplaySession::from_initial(initial.clone(), r).unwrap();
    let mut expected = corpse_core::temporal::Engine::new(initial).unwrap();
    expected.set_legacy_revert(true); // version1 fixture explicitly retains legacy policy.
    let outcome = expected.dispatch(&corpse_core::Command::Wait).unwrap();
    let actual = replay.step_with_outcome().unwrap().unwrap();
    assert_eq!(actual.events, outcome.events);
    assert_eq!(replay.cursor, 1);
    assert!(storage::canonical_equal(
        &storage::canonical_value(&replay.engine.run).unwrap(),
        &storage::canonical_value(&expected.run).unwrap()
    ));
    let before = replay.engine.save().unwrap();
    assert!(replay.step().is_err());
    assert_eq!(replay.cursor, 1);
    assert_eq!(replay.engine.save().unwrap(), before);
    let exported = ReplayRecord::from_run(&replay.engine.run);
    assert_eq!(exported.commands, replay.engine.run.replay);
    replay.restart().unwrap();
    assert_eq!(replay.cursor, 0);
}
