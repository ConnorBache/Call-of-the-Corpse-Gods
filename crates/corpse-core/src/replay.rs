//! Deterministic seed-based replay and explicit canonical-fixture replay.
use crate::{Command, Field, Run, storage::StorageError, temporal::Engine};
use serde::{Deserialize, Serialize};

fn apply_birther_vision_policy(run: &mut Run, from: &Field<usize>, cursor: usize) {
    if from.as_ref() == Some(&cursor) { run.vision_birthers_from = cursor.into(); }
    else if cursor == 0 { run.vision_birthers_from = Field::Missing; }
}

fn apply_flood_ichor_policy(run: &mut Run, from: &Field<usize>, cursor: usize) {
    if from.as_ref() == Some(&cursor) { run.flood_ichor_from = cursor.into(); }
    else if cursor == 0 { run.flood_ichor_from = Field::Missing; }
}
fn apply_bombardier_retaliation_policy(run: &mut Run, from: &Field<usize>, cursor: usize) {
    if from.as_ref() == Some(&cursor) { run.bombardier_retaliation_from = cursor.into(); }
    else if cursor == 0 { run.bombardier_retaliation_from = Field::Missing; }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReplayRecord {
    #[serde(default, skip_serializing_if = "Field::is_missing")]
    pub playtest: Field<crate::playtest::Profile>,
    pub version: f64,
    #[serde(default, skip_serializing_if = "Field::is_missing")]
    pub revert_policy: Field<String>,
    #[serde(default, skip_serializing_if = "Field::is_missing")]
    pub snapshot_from: Field<usize>,
    #[serde(default, skip_serializing_if = "Field::is_missing")]
    pub firebolt_travel_from: Field<usize>,
    #[serde(default, skip_serializing_if = "Field::is_missing")]
    pub amulet_rules_from: Field<usize>,
    #[serde(default, skip_serializing_if = "Field::is_missing")]
    pub potion_rules_from: Field<usize>,
    #[serde(default, skip_serializing_if = "Field::is_missing")]
    pub potion_retirements_from: Field<usize>,
    #[serde(rename = "remainsRulesFrom", default, skip_serializing_if = "Field::is_missing")]
    pub remains_rules_from: Field<usize>,
    #[serde(default, skip_serializing_if = "Field::is_missing")]
    pub ring_rules_from: Field<usize>,
    #[serde(default, skip_serializing_if = "Field::is_missing")]
    pub gas_rules_from: Field<usize>,
    #[serde(default, skip_serializing_if = "Field::is_missing")]
    pub commandment_rules_from: Field<usize>,
    #[serde(default, skip_serializing_if = "Field::is_missing")]
    pub screamer_rules_from: Field<usize>,
    #[serde(rename = "ragelightRulesFrom", default, skip_serializing_if = "Field::is_missing")]
    pub ragelight_rules_from: Field<usize>,
    #[serde(rename = "balanceRulesFrom", default, skip_serializing_if = "Field::is_missing")]
    pub balance_rules_from: Field<usize>,
    #[serde(rename = "collapseRulesFrom", default, skip_serializing_if = "Field::is_missing")]
    pub collapse_rules_from: Field<usize>,
    #[serde(rename = "bloodMistFireRulesFrom", default, skip_serializing_if = "Field::is_missing")]
    pub blood_mist_fire_rules_from: Field<usize>,
    #[serde(rename = "halfHereLockFrom", default, skip_serializing_if = "Field::is_missing")]
    pub half_here_lock_from: Field<usize>,
    #[serde(rename = "halfHereEnergyFrom", default, skip_serializing_if = "Field::is_missing")]
    pub half_here_energy_from: Field<usize>,
    #[serde(rename = "screamerRangeFrom", default, skip_serializing_if = "Field::is_missing")]
    pub screamer_range_from: Field<usize>,
    #[serde(rename = "deathGasRulesFrom", default, skip_serializing_if = "Field::is_missing")]
    pub death_gas_rules_from: Field<usize>,
    #[serde(rename = "minotaurBumpFrom", default, skip_serializing_if = "Field::is_missing")]
    pub minotaur_bump_from: Field<usize>,
    #[serde(rename = "borgeThrowFrom", default, skip_serializing_if = "Field::is_missing")]
    pub borge_throw_from: Field<usize>,
    #[serde(rename = "bansheeShriekFrom", default, skip_serializing_if = "Field::is_missing")]
    pub banshee_shriek_from: Field<usize>,
    #[serde(rename = "phantasmiiDiscountFrom", default, skip_serializing_if = "Field::is_missing")]
    pub phantasmii_discount_from: Field<usize>,
    #[serde(rename = "localFloorTicksFrom", default, skip_serializing_if = "Field::is_missing")]
    pub local_floor_ticks_from: Field<usize>,
    #[serde(rename = "minotaurStraightFrom", default, skip_serializing_if = "Field::is_missing")]
    pub minotaur_straight_from: Field<usize>,
    #[serde(rename = "mercuriaAmuletFrom", default, skip_serializing_if = "Field::is_missing")]
    pub mercuria_amulet_from: Field<usize>,
    #[serde(rename = "phantasmiiBlessingsFrom", default, skip_serializing_if = "Field::is_missing")]
    pub phantasmii_blessings_from: Field<usize>,
    #[serde(rename = "phantasmiiBirthShards", default, skip_serializing_if = "Field::is_missing")]
    pub phantasmii_birth_shards: Field<bool>,
    #[serde(rename = "executeRulesFrom", default, skip_serializing_if = "Field::is_missing")]
    pub execute_rules_from: Field<usize>,
    #[serde(rename = "wholeHeartEnergyFrom", default, skip_serializing_if = "Field::is_missing")]
    pub whole_heart_energy_from: Field<usize>,
    #[serde(rename = "ventDispersionFrom", default, skip_serializing_if = "Field::is_missing")]
    pub vent_dispersion_from: Field<usize>,
    #[serde(rename = "ventDepthPacingFrom", default, skip_serializing_if = "Field::is_missing")]
    pub vent_depth_pacing_from: Field<usize>,
    #[serde(rename = "collapseLandingAndTeethFrom", default, skip_serializing_if = "Field::is_missing")]
    pub collapse_landing_and_teeth_from: Field<usize>,
    #[serde(rename = "brushSilhouetteFrom", default, skip_serializing_if = "Field::is_missing")]
    pub brush_silhouette_from: Field<usize>,
    #[serde(rename = "inventorHeartOnlyFrom", default, skip_serializing_if = "Field::is_missing")]
    pub inventor_heart_only_from: Field<usize>,
    #[serde(rename = "visionBirthersFrom", default, skip_serializing_if = "Field::is_missing")]
    pub vision_birthers_from: Field<usize>,
    #[serde(rename = "floodIchorFrom", default, skip_serializing_if = "Field::is_missing")]
    pub flood_ichor_from: Field<usize>,
    #[serde(rename = "bombardierRetaliationFrom", default, skip_serializing_if = "Field::is_missing")]
    pub bombardier_retaliation_from: Field<usize>,
    #[serde(rename = "combatPackRulesFrom", default, skip_serializing_if = "Field::is_missing")]
    pub combat_pack_rules_from: Field<usize>,
    #[serde(rename = "soulStoneFrom", default, skip_serializing_if = "Field::is_missing")]
    pub soul_stone_from: Field<usize>,
    #[serde(rename = "soulStoneOverflowFrom", default, skip_serializing_if = "Field::is_missing")]
    pub soul_stone_overflow_from: Field<usize>,
    #[serde(rename = "lootRedesignBirth", default, skip_serializing_if = "Field::is_missing")]
    pub loot_redesign_birth: Field<bool>,
    #[serde(rename = "encounterCycleBirth", default, skip_serializing_if = "Field::is_missing")]
    pub encounter_cycle_birth: Field<bool>,
    #[serde(rename = "encounterDensityBirth", default, skip_serializing_if = "Field::is_missing")]
    pub encounter_density_birth: Field<bool>,
    #[serde(rename = "unspeakCooldownsBirth", default, skip_serializing_if = "Field::is_missing")]
    pub unspeak_cooldowns_birth: Field<bool>,
    #[serde(rename = "smallPowerPotionsBirth", default, skip_serializing_if = "Field::is_missing")]
    pub small_power_potions_birth: Field<bool>,
    #[serde(rename = "wholePowerPotionsBirth", default, skip_serializing_if = "Field::is_missing")]
    pub whole_power_potions_birth: Field<bool>,
    #[serde(rename = "powerRingsBirth", default, skip_serializing_if = "Field::is_missing")]
    pub power_rings_birth: Field<bool>,
    #[serde(rename = "noWaterStampsBirth", default, skip_serializing_if = "Field::is_missing")]
    pub no_water_stamps_birth: Field<bool>,
    #[serde(rename = "firstSightGraceBirth", default, skip_serializing_if = "Field::is_missing")]
    pub first_sight_grace_birth: Field<bool>,
    #[serde(rename = "dangerHeartsBirth", default, skip_serializing_if = "Field::is_missing")]
    pub danger_hearts_birth: Field<bool>,
    #[serde(rename = "compositeBowUpgradeBirth", default, skip_serializing_if = "Field::is_missing")]
    pub composite_bow_upgrade_birth: Field<bool>,
    #[serde(rename = "linearAmuletDamageBirth", default, skip_serializing_if = "Field::is_missing")]
    pub linear_amulet_damage_birth: Field<bool>,
    #[serde(rename = "enemyOffenseTuningBirth", default, skip_serializing_if = "Field::is_missing")]
    pub enemy_offense_tuning_birth: Field<bool>,
    #[serde(rename = "chimeraOffenseTuningBirth", default, skip_serializing_if = "Field::is_missing")]
    pub chimera_offense_tuning_birth: Field<bool>,
    #[serde(rename = "roomsFirstBirth", default, skip_serializing_if = "Field::is_missing")]
    pub rooms_first_birth: Field<bool>,
    #[serde(rename = "roomsFirstFungusFeastsBirth", default, skip_serializing_if = "Field::is_missing")]
    pub rooms_first_fungus_feasts_birth: Field<bool>,
    #[serde(rename = "roomsFirstCyclicVentsBirth", default, skip_serializing_if = "Field::is_missing")]
    pub rooms_first_cyclic_vents_birth: Field<bool>,
    #[serde(rename = "roomsFirstNativeBirth", default, skip_serializing_if = "Field::is_missing")]
    pub rooms_first_native_birth: Field<bool>,
    #[serde(default, skip_serializing_if = "Field::is_missing")]
    pub rooms_first_everdark_birth: Field<bool>,
    #[serde(default, skip_serializing_if = "Field::is_missing")]
    pub rooms_first_linked_mechs_birth: Field<bool>,
    #[serde(default, skip_serializing_if = "Field::is_missing")]
    pub rooms_first_waterfall_slots_birth: Field<bool>,
    #[serde(default, skip_serializing_if = "Field::is_missing")]
    pub rooms_first_plant_groves_birth: Field<bool>,
    #[serde(default, skip_serializing_if = "Field::is_missing")]
    pub rooms_first_blizzard_birth: Field<bool>,
    #[serde(rename = "roomsFirstShiftingPitsBirth", default, skip_serializing_if = "Field::is_missing")]
    pub rooms_first_shifting_pits_birth: Field<bool>,
    #[serde(rename = "roomsFirstPuddlesBirth", default, skip_serializing_if = "Field::is_missing")]
    pub rooms_first_puddles_birth: Field<bool>,
    #[serde(rename = "roomsFirstOutpostsBirth", default, skip_serializing_if = "Field::is_missing")]
    pub rooms_first_outposts_birth: Field<bool>,
    #[serde(rename="roomsFirstCornOutpostsBirth",default,skip_serializing_if="Field::is_missing")]
    pub rooms_first_corn_outposts_birth: Field<bool>,
    #[serde(rename="roomsFirstPaleOutpostsBirth",default,skip_serializing_if="Field::is_missing")]
    pub rooms_first_pale_outposts_birth: Field<bool>,
    #[serde(rename="roomsFirstBeeOutpostsBirth",default,skip_serializing_if="Field::is_missing")]
    pub rooms_first_bee_outposts_birth: Field<bool>,
    #[serde(rename="roomsFirstCagedMonstersBirth",default,skip_serializing_if="Field::is_missing")]
    pub rooms_first_caged_monsters_birth: Field<bool>,
    #[serde(rename="roomsFirstCovenOutpostsBirth",default,skip_serializing_if="Field::is_missing")]
    pub rooms_first_coven_outposts_birth: Field<bool>,
    #[serde(rename="roomsFirstLootPacingBirth",default,skip_serializing_if="Field::is_missing")]
    pub rooms_first_loot_pacing_birth: Field<bool>,
    #[serde(rename="roomsFirstTongueSlidesBirth",default,skip_serializing_if="Field::is_missing")]
    pub rooms_first_tongue_slides_birth: Field<bool>,
    #[serde(rename="roomsFirstTrapDoorsBirth",default,skip_serializing_if="Field::is_missing")]
    pub rooms_first_trap_doors_birth: Field<bool>,
    #[serde(rename="roomsFirstCleansingBirth",default,skip_serializing_if="Field::is_missing")]
    pub rooms_first_cleansing_birth: Field<bool>,
    #[serde(rename="roomsFirstObsidianBirth",default,skip_serializing_if="Field::is_missing")]
    pub rooms_first_obsidian_birth: Field<bool>,
    #[serde(rename="roomsFirstPollenBirth",default,skip_serializing_if="Field::is_missing")]
    pub rooms_first_pollen_birth: Field<bool>,
    #[serde(rename="roomsFirstLeastUsedBirth",default,skip_serializing_if="Field::is_missing")]
    pub rooms_first_least_used_birth: Field<bool>,
    #[serde(rename="roomsFirstFeatureDensityBirth",default,skip_serializing_if="Field::is_missing")]
    pub rooms_first_feature_density_birth: Field<bool>,
    #[serde(rename="roomsFirstSphinctersBirth",default,skip_serializing_if="Field::is_missing")]
    pub rooms_first_sphincters_birth: Field<bool>,
    #[serde(rename = "normalAlliesBirth", default, skip_serializing_if = "Field::is_missing")]
    pub normal_allies_birth: Field<bool>,
    #[serde(rename = "apollyonRouteBirth", default, skip_serializing_if = "Field::is_missing")]
    pub apollyon_route_birth: Field<bool>,
    #[serde(rename = "enemyEnergyV1", default, skip_serializing_if = "Field::is_missing")]
    pub enemy_energy_v1: Field<bool>,
    #[serde(rename = "hemomancerSplitBirth", default, skip_serializing_if = "Field::is_missing")]
    pub hemomancer_split_birth: Field<bool>,
    #[serde(rename = "gasserCooldownBirth", default, skip_serializing_if = "Field::is_missing")]
    pub gasser_cooldown_birth: Field<bool>,
    #[serde(rename = "childRuinBirth", default, skip_serializing_if = "Field::is_missing")]
    pub child_ruin_birth: Field<bool>,
    #[serde(rename = "paleSpitterPlainBirth", default, skip_serializing_if = "Field::is_missing")]
    pub pale_spitter_plain_birth: Field<bool>,
    #[serde(rename = "screamerTwentyBirth", default, skip_serializing_if = "Field::is_missing")]
    pub screamer_twenty_birth: Field<bool>,
    #[serde(rename = "birtherTwinsBirth", default, skip_serializing_if = "Field::is_missing")]
    pub birther_twins_birth: Field<bool>,
    #[serde(rename = "zillenniaRuinBirth", default, skip_serializing_if = "Field::is_missing")]
    pub zillennia_ruin_birth: Field<bool>,
    #[serde(rename = "witchCooldownsBirth", default, skip_serializing_if = "Field::is_missing")]
    pub witch_cooldowns_birth: Field<bool>,
    #[serde(rename = "longEnemyCastsBirth", default, skip_serializing_if = "Field::is_missing")]
    pub long_enemy_casts_birth: Field<bool>,
    #[serde(rename = "bombardierCooldownBirth", default, skip_serializing_if = "Field::is_missing")]
    pub bombardier_cooldown_birth: Field<bool>,
    #[serde(rename = "greaterChomperPlainBirth", default, skip_serializing_if = "Field::is_missing")]
    pub greater_chomper_plain_birth: Field<bool>,
    #[serde(rename = "greaterSpitterCooldownBirth", default, skip_serializing_if = "Field::is_missing")]
    pub greater_spitter_cooldown_birth: Field<bool>,
    #[serde(rename = "greaterGasserCooldownBirth", default, skip_serializing_if = "Field::is_missing")]
    pub greater_gasser_cooldown_birth: Field<bool>,
    #[serde(rename = "greaterScreamerCooldownBirth", default, skip_serializing_if = "Field::is_missing")]
    pub greater_screamer_cooldown_birth: Field<bool>,
    #[serde(rename = "greaterBirtherTwinsBirth", default, skip_serializing_if = "Field::is_missing")]
    pub greater_birther_twins_birth: Field<bool>,
    #[serde(rename = "riverDrakeJetBirth", default, skip_serializing_if = "Field::is_missing")]
    pub river_drake_jet_birth: Field<bool>,
    #[serde(rename = "tricornSpellsBirth", default, skip_serializing_if = "Field::is_missing")]
    pub tricorn_spells_birth: Field<bool>,
    #[serde(rename = "pentacornSpellsBirth", default, skip_serializing_if = "Field::is_missing")]
    pub pentacorn_spells_birth: Field<bool>,
    #[serde(rename = "valtaMoonbeamBirth", default, skip_serializing_if = "Field::is_missing")]
    pub valta_moonbeam_birth: Field<bool>,
    #[serde(rename = "heptacornSpellsBirth", default, skip_serializing_if = "Field::is_missing")]
    pub heptacorn_spells_birth: Field<bool>,
    #[serde(rename = "dragonFlightCooldownBirth", default, skip_serializing_if = "Field::is_missing")]
    pub dragon_flight_cooldown_birth: Field<bool>,
    #[serde(rename = "heartlessSummonsBirth", default, skip_serializing_if = "Field::is_missing")]
    pub heartless_summons_birth: Field<bool>,
    #[serde(rename = "strongPowerPotionsBirth", default, skip_serializing_if = "Field::is_missing")]
    pub strong_power_potions_birth: Field<bool>,
    #[serde(rename = "noEnemyEnergyBirth", default, skip_serializing_if = "Field::is_missing")]
    pub no_enemy_energy_birth: Field<bool>,
    #[serde(rename = "beckoningRulesFrom", default, skip_serializing_if = "Field::is_missing")]
    pub beckoning_rules_from: Field<usize>,
    #[serde(rename = "riptideRallyFrom", default, skip_serializing_if = "Field::is_missing")]
    pub riptide_rally_from: Field<usize>,
    #[serde(rename = "starPowerFrom", default, skip_serializing_if = "Field::is_missing")]
    pub star_power_from: Field<usize>,
    #[serde(rename = "dreamShardsFrom", default, skip_serializing_if = "Field::is_missing")]
    pub dream_shards_from: Field<usize>,
    #[serde(rename = "stoneSealFrom", default, skip_serializing_if = "Field::is_missing")]
    pub stone_seal_from: Field<usize>,
    #[serde(rename = "adjacentAttackSightFrom", default, skip_serializing_if = "Field::is_missing")]
    pub adjacent_attack_sight_from: Field<usize>,
    #[serde(rename = "riverOnStoneFrom", default, skip_serializing_if = "Field::is_missing")]
    pub river_on_stone_from: Field<usize>,
    #[serde(rename = "ichorFireRulesFrom", default, skip_serializing_if = "Field::is_missing")]
    pub ichor_fire_rules_from: Field<usize>,
    #[serde(default, skip_serializing_if = "Field::is_missing")]
    pub avatar_starter_policy: Field<u8>,
    #[serde(default, skip_serializing_if = "Field::is_missing")]
    pub ember_rules_from: Field<usize>,
    #[serde(default, skip_serializing_if = "Field::is_missing")]
    pub steam_rules_from: Field<usize>,
    #[serde(default, skip_serializing_if = "Field::is_missing")]
    pub future_floor_rules_from: Field<usize>,
    #[serde(default, skip_serializing_if = "Field::is_missing")]
    pub future_floor_retains_policy_from: Field<usize>,
    #[serde(default, skip_serializing_if = "Field::is_missing")]
    pub blood_dr_rules_from: Field<usize>,
    #[serde(default, skip_serializing_if = "Field::is_missing")]
    pub clay_displace_from: Field<usize>,
    #[serde(default, skip_serializing_if = "Field::is_missing")]
    pub clay_half_damage_from: Field<usize>,
    #[serde(default, skip_serializing_if = "Field::is_missing")]
    pub ally_chronicle_from: Field<usize>,
    #[serde(default, skip_serializing_if = "Field::is_missing")]
    pub unlimited_control_amulets_from: Field<usize>,
    pub seed: String,
    pub mode: String,
    #[serde(default, skip_serializing_if = "Field::is_missing")]
    pub fast_mode: Field<bool>,
    #[serde(default, skip_serializing_if = "Field::is_missing")]
    pub compressed_depths: Field<bool>,
    #[serde(default)]
    pub dev: bool,
    pub commands: Vec<Command>,
    #[serde(default, skip_serializing_if = "Field::is_missing")]
    pub simulation_revision: Field<f64>,
    #[serde(default, skip_serializing_if = "Field::is_missing")]
    pub depth: Field<f64>,
    #[serde(default, skip_serializing_if = "Field::is_missing")]
    pub tick: Field<f64>,
    #[serde(default, skip_serializing_if = "Field::is_missing")]
    pub status: Field<String>,
    #[serde(default, skip_serializing_if = "Field::is_missing")]
    pub saved_at: Field<String>,
}
impl ReplayRecord {
    /// O(commands + metadata bytes), exports accepted commands and explicit policy.
    /// Unchecked compatibility helper: unknown provenance emits an invalid policy;
    /// user-facing exporters must call try_from_run instead.
    pub fn from_run(run: &Run) -> Self {
        Self {
            playtest: run.playtest.clone(),
            version: 2.0,
            revert_policy: Field::Value(match run.replay_snapshot_from {Field::Missing=>"legacy",Field::Value(0)=>"snapshot",Field::Value(_)=>"legacy",Field::Null=>"unknown"}.into()),
            snapshot_from: match run.replay_snapshot_from {Field::Value(n) if n>0=>Field::Value(n),_=>Field::Missing},
            amulet_rules_from: match run.amulet_rules_from { Field::Value(n) => n.into(), _ => Field::Missing },
            potion_rules_from: match run.potion_rules_from { Field::Value(n) => n.into(), _ => Field::Missing },
            potion_retirements_from: match run.potion_retirements_from { Field::Value(n) => n.into(), _ => Field::Missing },
            remains_rules_from: run.remains_rules_from.clone(),
            ring_rules_from: match run.ring_rules_from { Field::Value(n) => n.into(), _ => Field::Missing },
            gas_rules_from: match run.gas_rules_from { Field::Value(n) => n.into(), _ => Field::Missing },
            commandment_rules_from: match run.commandment_rules_from { Field::Value(n) => n.into(), _ => Field::Missing },
            screamer_rules_from: match run.screamer_rules_from { Field::Value(n) => n.into(), _ => Field::Missing },
            ember_rules_from: match run.ember_rules_from { Field::Value(n) => n.into(), _ => Field::Missing },
            ragelight_rules_from: match run.ragelight_rules_from { Field::Value(n) => n.into(), _ => Field::Missing },
            balance_rules_from: match run.balance_rules_from { Field::Value(n) => n.into(), _ => Field::Missing },
            collapse_rules_from: match run.collapse_rules_from { Field::Value(n) => n.into(), _ => Field::Missing },
            blood_mist_fire_rules_from: match run.blood_mist_fire_rules_from { Field::Value(n) => n.into(), _ => Field::Missing },
            half_here_lock_from: match run.half_here_lock_from { Field::Value(n) => n.into(), _ => Field::Missing },
            half_here_energy_from: match run.half_here_energy_from { Field::Value(n) => n.into(), _ => Field::Missing },
            screamer_range_from: match run.screamer_range_from { Field::Value(n) => n.into(), _ => Field::Missing },
            death_gas_rules_from: match run.death_gas_rules_from { Field::Value(n) => n.into(), _ => Field::Missing },
            minotaur_bump_from: match run.minotaur_bump_from { Field::Value(n) => n.into(), _ => Field::Missing },
            borge_throw_from: match run.borge_throw_from { Field::Value(n) => n.into(), _ => Field::Missing },
            banshee_shriek_from: match run.banshee_shriek_from { Field::Value(n) => n.into(), _ => Field::Missing },
            phantasmii_discount_from: match run.phantasmii_discount_from { Field::Value(n) => n.into(), _ => Field::Missing },
            local_floor_ticks_from: match run.local_floor_ticks_from { Field::Value(n) => n.into(), _ => Field::Missing },
            minotaur_straight_from: match run.minotaur_straight_from { Field::Value(n) => n.into(), _ => Field::Missing },
            mercuria_amulet_from: match run.mercuria_amulet_from { Field::Value(n) => n.into(), _ => Field::Missing },
            phantasmii_blessings_from: match run.phantasmii_blessings_from { Field::Value(n) => n.into(), _ => Field::Missing },
            phantasmii_birth_shards: run.phantasmii_birth_shards.clone(),
            steam_rules_from: match run.steam_rules_from { Field::Value(n) => n.into(), _ => Field::Missing },
            combat_pack_rules_from: run.combat_pack_rules_from.clone(),
            loot_redesign_birth: run.loot_redesign_birth.clone(),
            encounter_cycle_birth: run.encounter_cycle_birth.clone(),
            normal_allies_birth: run.normal_allies_birth.clone(),
            small_power_potions_birth: run.small_power_potions_birth.clone(),
            whole_power_potions_birth: run.whole_power_potions_birth.clone(),
            power_rings_birth: run.power_rings_birth.clone(),
            no_water_stamps_birth: run.no_water_stamps_birth.clone(),
            first_sight_grace_birth: run.first_sight_grace_birth.clone(),
            danger_hearts_birth: run.danger_hearts_birth.clone(),
            composite_bow_upgrade_birth: run.composite_bow_upgrade_birth.clone(),
            linear_amulet_damage_birth: run.linear_amulet_damage_birth.clone(),
            enemy_offense_tuning_birth: run.enemy_offense_tuning_birth.clone(),
            chimera_offense_tuning_birth: run.chimera_offense_tuning_birth.clone(),
            rooms_first_birth: run.rooms_first_birth.clone(),
            rooms_first_fungus_feasts_birth: run.rooms_first_fungus_feasts_birth.clone(),
            rooms_first_cyclic_vents_birth: run.rooms_first_cyclic_vents_birth.clone(),
            rooms_first_native_birth: run.rooms_first_native_birth.clone(),
            rooms_first_everdark_birth: run.rooms_first_everdark_birth.clone(),
            rooms_first_linked_mechs_birth: run.rooms_first_linked_mechs_birth.clone(),
            rooms_first_waterfall_slots_birth: run.rooms_first_waterfall_slots_birth.clone(),
            rooms_first_plant_groves_birth: run.rooms_first_plant_groves_birth.clone(),
            rooms_first_blizzard_birth: run.rooms_first_blizzard_birth.clone(),
            rooms_first_shifting_pits_birth: run.rooms_first_shifting_pits_birth.clone(),
            rooms_first_puddles_birth: run.rooms_first_puddles_birth.clone(),
        rooms_first_outposts_birth: run.rooms_first_outposts_birth.clone(),
        rooms_first_corn_outposts_birth: run.rooms_first_corn_outposts_birth.clone(),
        rooms_first_pale_outposts_birth: run.rooms_first_pale_outposts_birth.clone(),
        rooms_first_bee_outposts_birth: run.rooms_first_bee_outposts_birth.clone(),
        rooms_first_caged_monsters_birth: run.rooms_first_caged_monsters_birth.clone(),
        rooms_first_coven_outposts_birth: run.rooms_first_coven_outposts_birth.clone(),
        rooms_first_loot_pacing_birth: run.rooms_first_loot_pacing_birth.clone(),
        rooms_first_tongue_slides_birth: run.rooms_first_tongue_slides_birth.clone(),
        rooms_first_trap_doors_birth: run.rooms_first_trap_doors_birth.clone(),
        rooms_first_cleansing_birth: run.rooms_first_cleansing_birth.clone(),
        rooms_first_obsidian_birth: run.rooms_first_obsidian_birth.clone(),
        rooms_first_pollen_birth: run.rooms_first_pollen_birth.clone(),
        rooms_first_least_used_birth: run.rooms_first_least_used_birth.clone(),
        rooms_first_feature_density_birth: run.rooms_first_feature_density_birth.clone(),
        rooms_first_sphincters_birth: run.rooms_first_sphincters_birth.clone(),
            unspeak_cooldowns_birth: run.unspeak_cooldowns_birth.clone(),
            encounter_density_birth: run.encounter_density_birth.clone(),
            apollyon_route_birth: run.apollyon_route_birth.clone(),
            enemy_energy_v1: run.enemy_energy_v1.clone(),
            hemomancer_split_birth: run.hemomancer_split_birth.clone(),
            gasser_cooldown_birth: run.gasser_cooldown_birth.clone(),
            child_ruin_birth: run.child_ruin_birth.clone(),
            pale_spitter_plain_birth: run.pale_spitter_plain_birth.clone(),
            screamer_twenty_birth: run.screamer_twenty_birth.clone(),
            birther_twins_birth: run.birther_twins_birth.clone(),
            zillennia_ruin_birth: run.zillennia_ruin_birth.clone(),
            witch_cooldowns_birth: run.witch_cooldowns_birth.clone(),
            long_enemy_casts_birth: run.long_enemy_casts_birth.clone(),
            bombardier_cooldown_birth: run.bombardier_cooldown_birth.clone(),
            greater_chomper_plain_birth: run.greater_chomper_plain_birth.clone(),
            greater_spitter_cooldown_birth: run.greater_spitter_cooldown_birth.clone(),
            greater_gasser_cooldown_birth: run.greater_gasser_cooldown_birth.clone(),
            greater_screamer_cooldown_birth: run.greater_screamer_cooldown_birth.clone(),
            greater_birther_twins_birth: run.greater_birther_twins_birth.clone(),
            river_drake_jet_birth: run.river_drake_jet_birth.clone(),
            tricorn_spells_birth: run.tricorn_spells_birth.clone(),
            pentacorn_spells_birth: run.pentacorn_spells_birth.clone(),
            valta_moonbeam_birth: run.valta_moonbeam_birth.clone(),
            heptacorn_spells_birth: run.heptacorn_spells_birth.clone(),
            dragon_flight_cooldown_birth: run.dragon_flight_cooldown_birth.clone(),
            heartless_summons_birth: run.heartless_summons_birth.clone(),
            strong_power_potions_birth: run.strong_power_potions_birth.clone(),
            no_enemy_energy_birth: run.no_enemy_energy_birth.clone(),
            execute_rules_from: match run.execute_rules_from { Field::Value(n) => n.into(), _ => Field::Missing },
            whole_heart_energy_from: match run.whole_heart_energy_from { Field::Value(n) => n.into(), _ => Field::Missing },
            vent_dispersion_from: run.vent_dispersion_from.clone(),
            vent_depth_pacing_from: run.vent_depth_pacing_from.clone(),
            collapse_landing_and_teeth_from: run.collapse_landing_and_teeth_from.clone(),
            brush_silhouette_from: run.brush_silhouette_from.clone(),
            inventor_heart_only_from: run.inventor_heart_only_from.clone(),
            vision_birthers_from: run.vision_birthers_from.clone(),
            flood_ichor_from: run.flood_ichor_from.clone(),
            bombardier_retaliation_from: run.bombardier_retaliation_from.clone(),
            soul_stone_from: match run.soul_stone_from { Field::Value(n) => n.into(), _ => Field::Missing },
            soul_stone_overflow_from: run.soul_stone_overflow_from.clone(),
            beckoning_rules_from: match run.beckoning_rules_from { Field::Value(n) => n.into(), _ => Field::Missing },
            riptide_rally_from: match run.riptide_rally_from { Field::Value(n) => n.into(), _ => Field::Missing },
            star_power_from: match run.star_power_from { Field::Value(n) => n.into(), _ => Field::Missing },
            dream_shards_from: match run.dream_shards_from { Field::Value(n) => n.into(), _ => Field::Missing },
            stone_seal_from: match run.stone_seal_from { Field::Value(n) => n.into(), _ => Field::Missing },
            adjacent_attack_sight_from: match run.adjacent_attack_sight_from { Field::Value(n) => n.into(), _ => Field::Missing },
            river_on_stone_from: match run.river_on_stone_from { Field::Value(n) => n.into(), _ => Field::Missing },
            ichor_fire_rules_from: match run.ichor_fire_rules_from { Field::Value(n) => n.into(), _ => Field::Missing },
            future_floor_retains_policy_from: run.future_floor_retains_policy_from.clone(),
            blood_dr_rules_from: run.blood_dr_rules_from.clone(),
            clay_displace_from: run.clay_displace_from.clone(),
            clay_half_damage_from: run.clay_half_damage_from.clone(),
            ally_chronicle_from: run.ally_chronicle_from.clone(),
            unlimited_control_amulets_from: run.unlimited_control_amulets_from.clone(),
            future_floor_rules_from: match run.future_floor_rules_from { Field::Value(n) => n.into(), _ => Field::Missing },
            firebolt_travel_from: match run.firebolt_travel_from { Field::Value(n) => n.into(), _ => Field::Missing },
            avatar_starter_policy: run.avatar_starter_policy.clone(),
            seed: run.seed.clone(),
            mode: run.mode.clone(),
            fast_mode: run.fast_mode.clone(),
            compressed_depths: run.compressed_depths.clone(),
            dev: run.dev,
            commands: run.replay.clone(),
            simulation_revision: run.simulation_revision.clone(),
            depth: Field::Value(run.depth),
            tick: Field::Value(run.tick),
            status: Field::Value(run.status.clone()),
            saved_at: Field::Missing,
        }
    }
    /// O(commands + metadata bytes), rejects ambiguous old experimental ledgers.
    pub fn try_from_run(run:&Run)->Result<Self,StorageError> {
        if matches!(run.replay_snapshot_from,Field::Null) {return Err(StorageError("Seed replay export unavailable: this older experimental save has unknown Revert-policy provenance. The saved session remains usable.".into()));}
        let record=Self::from_run(run);record.validate_policy()?;Ok(record)
    }
    /// O(1) policy/schema checks. Boundary is a command INDEX, not game tick.
    fn validate_policy(&self)->Result<(),StorageError> {
        crate::storage::validate_avatar_starter_policy(&self.avatar_starter_policy, self.simulation_revision.value_or(29.), &self.mode).map_err(StorageError)?;
        if !self.playtest.is_missing() && !self.avatar_starter_policy.is_missing() { return Err(StorageError("Unsupported synthetic playtest starter policy".into())); }
        if matches!(self.compressed_depths, Field::Null) || self.compressed_depths.value_or(false) && !self.fast_mode.value_or(false) { return Err(StorageError("Invalid dungeon route".into())); }
        if matches!(self.fast_mode, Field::Null) || self.fast_mode.value_or(false) && (self.simulation_revision.as_ref() != Some(&52.) || self.mode != "Avatar" || self.dev || !self.playtest.is_missing()) { return Err(StorageError("Unsupported Fast mode replay configuration".into())); }
        if !self.firebolt_travel_from.is_missing() && !(self.simulation_revision.value_or(29.) >= 52.
            && matches!(self.firebolt_travel_from, Field::Value(n) if n <= self.commands.len())) {
            return Err(StorageError("Invalid Firebolt travel replay boundary".into()));
        }
        if !self.amulet_rules_from.is_missing() && !(self.simulation_revision.value_or(29.) >= 52.
            && matches!(self.amulet_rules_from, Field::Value(n) if n <= self.commands.len())) {
            return Err(StorageError("Invalid amulet rules replay boundary".into()));
        }
        if !self.potion_rules_from.is_missing() && !(self.simulation_revision.value_or(29.) >= 52.
            && matches!(self.potion_rules_from, Field::Value(n) if n <= self.commands.len())) {
            return Err(StorageError("Invalid potion rules replay boundary".into()));
        }
        if !self.potion_retirements_from.is_missing() && !(self.simulation_revision.value_or(29.) >= 52.
            && matches!(self.potion_retirements_from, Field::Value(n) if n <= self.commands.len())) {
            return Err(StorageError("Invalid potion rules replay boundary".into()));
        }
        if !self.ring_rules_from.is_missing() && !(self.simulation_revision.value_or(29.) >= 52.
            && matches!(self.ring_rules_from, Field::Value(n) if n <= self.commands.len())) {
            return Err(StorageError("Invalid ring rules replay boundary".into()));
        }
        if !self.gas_rules_from.is_missing() && !(self.simulation_revision.value_or(29.) >= 52.
            && matches!(self.gas_rules_from, Field::Value(n) if n <= self.commands.len())) {
            return Err(StorageError("Invalid gas rules replay boundary".into()));
        }
        if !self.commandment_rules_from.is_missing() && !(self.simulation_revision.value_or(29.) >= 50.
            && matches!(self.commandment_rules_from, Field::Value(n) if n <= self.commands.len())) {
            return Err(StorageError("Invalid Commandment rules replay boundary".into()));
        }
        if !self.ember_rules_from.is_missing() && !(self.simulation_revision.value_or(29.) >= 50.
            && matches!(self.ember_rules_from, Field::Value(n) if n <= self.commands.len())) {
            return Err(StorageError("Invalid ember rules command boundary".into()));
        }
        if !self.steam_rules_from.is_missing() && !(self.simulation_revision.value_or(29.) >= 50.
            && matches!(self.steam_rules_from, Field::Value(n) if n <= self.commands.len())) {
            return Err(StorageError("Invalid steam rules command boundary".into()));
        }
        if !self.screamer_rules_from.is_missing() && !(self.simulation_revision.value_or(29.) >= 50.
            && matches!(self.screamer_rules_from, Field::Value(n) if n <= self.commands.len())) {
            return Err(StorageError("Invalid Screamer rules replay boundary".into()));
        }
        if !self.ragelight_rules_from.is_missing() && !(self.simulation_revision.value_or(29.) >= 52.
            && matches!(self.ragelight_rules_from, Field::Value(n) if n <= self.commands.len())) {
            return Err(StorageError("Invalid Ragelight rules replay boundary".into()));
        }
        if !self.balance_rules_from.is_missing() && !(self.simulation_revision.value_or(29.) >= 52.
            && matches!(self.balance_rules_from, Field::Value(n) if n <= self.commands.len())) {
            return Err(StorageError("Unsupported divine balance replay boundary".into()));
        }
        if !self.collapse_rules_from.is_missing() && !(self.simulation_revision.value_or(29.) >= 52.
            && matches!(self.collapse_rules_from, Field::Value(n) if n <= self.commands.len())) {
            return Err(StorageError("Unsupported collapse rules replay boundary".into()));
        }
        if !self.blood_mist_fire_rules_from.is_missing() && !(self.simulation_revision.value_or(29.) >= 52.
            && matches!(self.blood_mist_fire_rules_from, Field::Value(n) if n <= self.commands.len())) {
            return Err(StorageError("Unsupported Blood Mist fire rules replay boundary".into()));
        }
        if !self.half_here_lock_from.is_missing() && !(self.simulation_revision.value_or(29.) >= 52.
            && matches!(self.half_here_lock_from, Field::Value(n) if n <= self.commands.len())) {
            return Err(StorageError("Unsupported Half Here lock replay boundary".into()));
        }
        if !self.half_here_energy_from.is_missing() && !(self.simulation_revision.value_or(29.) >= 52.
            && matches!(self.half_here_energy_from, Field::Value(n) if n <= self.commands.len())) {
            return Err(StorageError("Unsupported Half Here energy replay boundary".into()));
        }
        if !self.screamer_range_from.is_missing() && !(self.simulation_revision.value_or(29.) >= 52.
            && matches!(self.screamer_range_from, Field::Value(n) if n <= self.commands.len())) {
            return Err(StorageError("Unsupported Screamer range replay boundary".into()));
        }
        if !self.minotaur_bump_from.is_missing() && !(self.simulation_revision.value_or(29.) >= 52.
            && matches!(self.minotaur_bump_from, Field::Value(n) if n <= self.commands.len())) {
            return Err(StorageError("Invalid Minotaur bump replay boundary".into()));
        }
        if !self.borge_throw_from.is_missing() && !(self.simulation_revision.value_or(29.) >= 52.
            && matches!(self.borge_throw_from, Field::Value(n) if n <= self.commands.len())) {
            return Err(StorageError("Invalid Borge throw replay boundary".into()));
        }
        if !self.banshee_shriek_from.is_missing() && !(self.simulation_revision.value_or(29.) >= 52.
            && matches!(self.banshee_shriek_from, Field::Value(n) if n <= self.commands.len())) {
            return Err(StorageError("Invalid Banshee shriek replay boundary".into()));
        }
        if !self.phantasmii_discount_from.is_missing() && !(self.simulation_revision.value_or(29.) >= 52.
            && matches!(self.phantasmii_discount_from, Field::Value(n) if n <= self.commands.len())) {
            return Err(StorageError("Invalid Phantasmii discount replay boundary".into()));
        }
        if !self.local_floor_ticks_from.is_missing() && !(self.simulation_revision.value_or(29.) >= 52.
            && matches!(self.local_floor_ticks_from, Field::Value(n) if n <= self.commands.len())) {
            return Err(StorageError("Invalid Local floor ticks replay boundary".into()));
        }
        if !self.minotaur_straight_from.is_missing() && !(self.simulation_revision.value_or(29.) >= 52.
            && matches!(self.minotaur_straight_from, Field::Value(n) if n <= self.commands.len())) {
            return Err(StorageError("Invalid Minotaur straight replay boundary".into()));
        }
        if !self.mercuria_amulet_from.is_missing() && !(self.simulation_revision.value_or(29.) >= 52.
            && matches!(self.mercuria_amulet_from, Field::Value(n) if n <= self.commands.len())) {
            return Err(StorageError("Invalid Mercuria amulet replay boundary".into()));
        }
        if !self.phantasmii_blessings_from.is_missing() && !(self.simulation_revision.value_or(29.) >= 52.
            && matches!(self.phantasmii_blessings_from, Field::Value(n) if n <= self.commands.len())) {
            return Err(StorageError("Invalid Phantasmii blessing replay boundary".into()));
        }
        if !self.phantasmii_birth_shards.is_missing() && !(
            self.phantasmii_birth_shards.as_ref() == Some(&true) && self.phantasmii_blessings_from.as_ref() == Some(&0)
        ) { return Err(StorageError("Invalid Phantasmii birth policy".into())); }
        if !self.death_gas_rules_from.is_missing() && !(self.simulation_revision.value_or(29.) >= 52.
            && matches!(self.death_gas_rules_from, Field::Value(n) if n <= self.commands.len())) {
            return Err(StorageError("Unsupported Death Gas rules replay boundary".into()));
        }
        if !self.enemy_energy_v1.is_missing() && !(self.enemy_energy_v1==Field::Value(true)
            && self.apollyon_route_birth==Field::Value(true)) {
            return Err(StorageError("Invalid enemy energy birth policy".into()));
        }
        if !self.hemomancer_split_birth.is_missing() && !(self.hemomancer_split_birth == Field::Value(true)
            && self.enemy_energy_v1 == Field::Value(true)) {
            return Err(StorageError("Invalid Hemomancer birth policy".into()));
        }
        if !self.gasser_cooldown_birth.is_missing() && !(self.gasser_cooldown_birth == Field::Value(true)
            && self.hemomancer_split_birth == Field::Value(true)) {
            return Err(StorageError("Invalid Pale Gasser birth policy".into()));
        }
        if !self.child_ruin_birth.is_missing() && !(self.child_ruin_birth == Field::Value(true)
            && self.gasser_cooldown_birth == Field::Value(true)) {
            return Err(StorageError("Invalid Child Zillennia birth policy".into()));
        }
        if !self.pale_spitter_plain_birth.is_missing() && !(self.pale_spitter_plain_birth == Field::Value(true)
            && self.child_ruin_birth == Field::Value(true)) {
            return Err(StorageError("Invalid Pale Spitter birth policy".into()));
        }
        if !self.screamer_twenty_birth.is_missing() && !(self.screamer_twenty_birth == Field::Value(true)
            && self.pale_spitter_plain_birth == Field::Value(true)) {
            return Err(StorageError("Invalid Pale Screamer birth policy".into()));
        }
        if !self.birther_twins_birth.is_missing() && !(self.birther_twins_birth == Field::Value(true)
            && self.screamer_twenty_birth == Field::Value(true)) {
            return Err(StorageError("Invalid Pale Birther birth policy".into()));
        }
        if !self.zillennia_ruin_birth.is_missing() && !(self.zillennia_ruin_birth == Field::Value(true)
            && self.birther_twins_birth == Field::Value(true)) {
            return Err(StorageError("Invalid Zillennia birth policy".into()));
        }
        if !self.witch_cooldowns_birth.is_missing() && !(self.witch_cooldowns_birth == Field::Value(true)
            && self.zillennia_ruin_birth == Field::Value(true)) {
            return Err(StorageError("Invalid Witch cooldown birth policy".into()));
        }
        if !self.long_enemy_casts_birth.is_missing() && !(self.long_enemy_casts_birth == Field::Value(true)
            && self.witch_cooldowns_birth == Field::Value(true)) {
            return Err(StorageError("Invalid Long enemy casts birth policy".into()));
        }
        if !self.bombardier_cooldown_birth.is_missing() && !(self.bombardier_cooldown_birth == Field::Value(true)
            && self.long_enemy_casts_birth == Field::Value(true)) {
            return Err(StorageError("Invalid Bombardier cooldown birth policy".into()));
        }
        if !self.greater_chomper_plain_birth.is_missing() && !(self.greater_chomper_plain_birth == Field::Value(true)
            && self.bombardier_cooldown_birth == Field::Value(true)) {
            return Err(StorageError("Invalid Greater Pale Chomper birth policy".into()));
        }
        if !self.greater_spitter_cooldown_birth.is_missing() && !(self.greater_spitter_cooldown_birth == Field::Value(true)
            && self.greater_chomper_plain_birth == Field::Value(true)) {
            return Err(StorageError("Invalid Greater Pale Spitter cooldown birth policy".into()));
        }
        if !self.greater_gasser_cooldown_birth.is_missing() && !(self.greater_gasser_cooldown_birth == Field::Value(true)
            && self.greater_spitter_cooldown_birth == Field::Value(true)) {
            return Err(StorageError("Invalid Greater Pale Gasser cooldown birth policy".into()));
        }
        if !self.greater_screamer_cooldown_birth.is_missing() && !(self.greater_screamer_cooldown_birth == Field::Value(true)
            && self.greater_gasser_cooldown_birth == Field::Value(true)) {
            return Err(StorageError("Invalid Greater Pale Screamer cooldown birth policy".into()));
        }
        if !self.greater_birther_twins_birth.is_missing() && !(self.greater_birther_twins_birth == Field::Value(true)
            && self.greater_screamer_cooldown_birth == Field::Value(true)) {
            return Err(StorageError("Invalid Greater Pale Birther twins birth policy".into()));
        }
        if !self.river_drake_jet_birth.is_missing() && !(self.river_drake_jet_birth == Field::Value(true)
            && self.greater_birther_twins_birth == Field::Value(true)) {
            return Err(StorageError("Invalid River Drake Water Jet birth policy".into()));
        }
        if !self.tricorn_spells_birth.is_missing() && !(self.tricorn_spells_birth == Field::Value(true)
            && self.river_drake_jet_birth == Field::Value(true)) {
            return Err(StorageError("Invalid Tricorn spells birth policy".into()));
        }
        if !self.pentacorn_spells_birth.is_missing() && !(self.pentacorn_spells_birth == Field::Value(true)
            && self.tricorn_spells_birth == Field::Value(true)) {
            return Err(StorageError("Invalid Pentacorn spells birth policy".into()));
        }
        if !self.valta_moonbeam_birth.is_missing() && !(self.valta_moonbeam_birth == Field::Value(true)
            && self.pentacorn_spells_birth == Field::Value(true)) {
            return Err(StorageError("Invalid Valta Moonbeam birth policy".into()));
        }
        if !self.heptacorn_spells_birth.is_missing() && !(self.heptacorn_spells_birth == Field::Value(true)
            && self.valta_moonbeam_birth == Field::Value(true)) {
            return Err(StorageError("Invalid Heptacorn spells birth policy".into()));
        }
        if !self.dragon_flight_cooldown_birth.is_missing() && !(self.dragon_flight_cooldown_birth == Field::Value(true)
            && self.heptacorn_spells_birth == Field::Value(true)) {
            return Err(StorageError("Invalid Dragon Flight cooldown birth policy".into()));
        }
        if !self.heartless_summons_birth.is_missing() && !(self.heartless_summons_birth == Field::Value(true)
            && self.dragon_flight_cooldown_birth == Field::Value(true)) {
            return Err(StorageError("Invalid heartless summons birth policy".into()));
        }
        if !self.strong_power_potions_birth.is_missing() && !(self.strong_power_potions_birth == Field::Value(true)
            && self.loot_redesign_birth == Field::Value(true)) {
            return Err(StorageError("Invalid strong Power potion birth policy".into()));
        }
        if !self.no_enemy_energy_birth.is_missing() && !(self.no_enemy_energy_birth == Field::Value(true)
            && self.heartless_summons_birth == Field::Value(true)) {
            return Err(StorageError("Invalid enemy energy removal birth policy".into()));
        }
        if !self.apollyon_route_birth.is_missing() && !(self.apollyon_route_birth == Field::Value(true)
            && self.simulation_revision.as_ref()==Some(&52.) && self.compressed_depths.value_or(false)
            && self.loot_redesign_birth==Field::Value(true) && self.encounter_cycle_birth==Field::Value(true)) {
            return Err(StorageError("Invalid Apollyon route birth policy".into()));
        }
        if !self.normal_allies_birth.is_missing() && !(self.normal_allies_birth == Field::Value(true)
            && self.simulation_revision.value_or(29.) >= 52. && self.compressed_depths.value_or(false)) {
            return Err(StorageError("Invalid normal allies birth policy".into()));
        }
        if !self.linear_amulet_damage_birth.is_missing() && !(self.linear_amulet_damage_birth == Field::Value(true)
            && self.apollyon_route_birth == Field::Value(true)) {
            return Err(StorageError("Invalid linear amulet damage birth policy".into()));
        }
        if !self.enemy_offense_tuning_birth.is_missing() && !(self.enemy_offense_tuning_birth == Field::Value(true)
            && self.apollyon_route_birth == Field::Value(true)) {
            return Err(StorageError("Invalid enemy offense tuning birth policy".into()));
        }
        if !self.rooms_first_birth.is_missing() && !(self.rooms_first_birth == Field::Value(true)
            && self.apollyon_route_birth == Field::Value(true) && self.compressed_depths.value_or(false)) {
            return Err(StorageError("Invalid rooms-first birth policy".into()));
        }
        if !self.rooms_first_fungus_feasts_birth.is_missing() &&
            !(self.rooms_first_fungus_feasts_birth == Field::Value(true)
                && self.rooms_first_birth == Field::Value(true)) {
            return Err(StorageError("Invalid rooms-first fungus feasts birth policy".into()));
        }
        if !self.rooms_first_cyclic_vents_birth.is_missing() &&
            !(self.rooms_first_cyclic_vents_birth == Field::Value(true)
                && self.rooms_first_birth == Field::Value(true)) {
            return Err(StorageError("Invalid rooms-first cyclic vents birth policy".into()));
        }
        if !self.rooms_first_everdark_birth.is_missing() && !(self.rooms_first_everdark_birth == Field::Value(true)
            && self.rooms_first_native_birth == Field::Value(true) && self.rooms_first_cyclic_vents_birth == Field::Value(true)) {
            return Err(StorageError("Invalid Everdark generation birth policy".into()));
        }
        if !self.rooms_first_linked_mechs_birth.is_missing() && !(self.rooms_first_linked_mechs_birth == Field::Value(true)
            && self.rooms_first_native_birth == Field::Value(true)) {
            return Err(StorageError("Invalid linked Inventor–Mech generation birth policy".into()));
        }
        if !self.rooms_first_waterfall_slots_birth.is_missing() && !(self.rooms_first_waterfall_slots_birth == Field::Value(true)
            && self.rooms_first_everdark_birth == Field::Value(true)) {
            return Err(StorageError("Invalid waterfall feature-slot generation policy".into()));
        }
        if !self.rooms_first_plant_groves_birth.is_missing() && !(self.rooms_first_plant_groves_birth == Field::Value(true)
            && self.rooms_first_everdark_birth == Field::Value(true)) {
            return Err(StorageError("Invalid Man Eating Plant grove generation policy".into()));
        }
        if !self.rooms_first_feature_density_birth.is_missing() && !(self.rooms_first_feature_density_birth == crate::Field::Value(true) && self.rooms_first_least_used_birth.value_or(false)) {
            return Err(StorageError("Invalid depth-scaled room feature policy".into()));
        }
        if !self.rooms_first_least_used_birth.is_missing() && !(self.rooms_first_least_used_birth == crate::Field::Value(true) && self.rooms_first_pollen_birth.value_or(false)) {
            return Err(StorageError("Invalid room feature picker policy".into()));
        }
        if !self.rooms_first_pollen_birth.is_missing() && !(self.rooms_first_pollen_birth == crate::Field::Value(true) && self.rooms_first_obsidian_birth.value_or(false)) {
            return Err(StorageError("Invalid Flower Patch generation policy".into()));
        }
        if !self.rooms_first_obsidian_birth.is_missing() && !(self.rooms_first_obsidian_birth == crate::Field::Value(true) && self.rooms_first_cleansing_birth.value_or(false)) {
            return Err(StorageError("Invalid Obsidian Wall generation policy".into()));
        }
        if !self.rooms_first_cleansing_birth.is_missing() && !(self.rooms_first_cleansing_birth == crate::Field::Value(true) && self.rooms_first_trap_doors_birth.value_or(false)) {
            return Err(StorageError("Invalid Cleansing Room generation policy".into()));
        }
        if !self.rooms_first_sphincters_birth.is_missing() && !(self.rooms_first_sphincters_birth == crate::Field::Value(true) && self.rooms_first_trap_doors_birth.value_or(false)) {
            return Err(StorageError("Invalid Sphincter generation policy".into()));
        }
        if !self.rooms_first_trap_doors_birth.is_missing() && !(self.rooms_first_trap_doors_birth == crate::Field::Value(true) && self.rooms_first_tongue_slides_birth.value_or(false)) {
            return Err(StorageError("Invalid Trap Door generation policy".into()));
        }
        if !self.rooms_first_tongue_slides_birth.is_missing() && !(self.rooms_first_tongue_slides_birth == crate::Field::Value(true) && self.rooms_first_loot_pacing_birth.value_or(false)) {
            return Err(StorageError("Invalid Tongue Slide generation policy".into()));
        }
        if !self.rooms_first_loot_pacing_birth.is_missing() && !(self.rooms_first_loot_pacing_birth == crate::Field::Value(true) && self.rooms_first_coven_outposts_birth.value_or(false)) {
            return Err(StorageError("Invalid Rooms First loot pacing policy".into()));
        }
        if !self.rooms_first_coven_outposts_birth.is_missing() && !(self.rooms_first_coven_outposts_birth == crate::Field::Value(true) && self.rooms_first_caged_monsters_birth.value_or(false)) {
            return Err(StorageError("Invalid Witch Coven generation policy".into()));
        }
        if !self.rooms_first_caged_monsters_birth.is_missing() && !(self.rooms_first_caged_monsters_birth == crate::Field::Value(true) && self.rooms_first_bee_outposts_birth.value_or(false)) {
        return Err(StorageError("Invalid Caged Monster generation policy".into()));
    }
    if !self.rooms_first_bee_outposts_birth.is_missing() && !(self.rooms_first_bee_outposts_birth == crate::Field::Value(true) && self.rooms_first_pale_outposts_birth.value_or(false)) {
        return Err(StorageError("Invalid Bee Outpost and Early Flesh Ground Arms generation policy".into()));
    }
    if !self.rooms_first_pale_outposts_birth.is_missing() && !(self.rooms_first_pale_outposts_birth == crate::Field::Value(true) && self.rooms_first_corn_outposts_birth.value_or(false)) {
        return Err(StorageError("Invalid Pale outpost generation policy".into()));
    }
    if !self.rooms_first_corn_outposts_birth.is_missing() && !(self.rooms_first_corn_outposts_birth == crate::Field::Value(true) && self.rooms_first_outposts_birth.value_or(false)) {
        return Err(StorageError("Invalid Corn outpost generation policy".into()));
    }
    if !self.rooms_first_outposts_birth.is_missing() && !(self.rooms_first_outposts_birth == crate::Field::Value(true) && self.rooms_first_puddles_birth.value_or(false)) {
            return Err(StorageError("Invalid outpost generation policy".into()));
        }
        if !self.rooms_first_puddles_birth.is_missing() && !(self.rooms_first_puddles_birth == Field::Value(true)
            && self.rooms_first_native_birth.value_or(false) && self.rooms_first_everdark_birth.value_or(false)) {
            return Err(StorageError("Invalid puddle generation policy".into()));
        }
        if !self.rooms_first_shifting_pits_birth.is_missing() && !(self.rooms_first_shifting_pits_birth == Field::Value(true)
        && self.rooms_first_native_birth.value_or(false) && self.rooms_first_everdark_birth.value_or(false)) {
        return Err(StorageError("Invalid Shifting Pit generation policy".into()));
    }
    if !self.rooms_first_blizzard_birth.is_missing() && !(self.rooms_first_blizzard_birth == Field::Value(true)
            && self.rooms_first_everdark_birth == Field::Value(true)) {
            return Err(StorageError("Invalid blizzard generation policy".into()));
        }
        if !self.rooms_first_native_birth.is_missing() &&
            !(self.rooms_first_native_birth == Field::Value(true)
                && self.rooms_first_birth == Field::Value(true)) {
            return Err(StorageError("Invalid native rooms-first birth policy".into()));
        }
        if !self.chimera_offense_tuning_birth.is_missing() && !(self.chimera_offense_tuning_birth == Field::Value(true)
            && self.apollyon_route_birth == Field::Value(true)) {
            return Err(StorageError("Invalid Chimera offense tuning birth policy".into()));
        }
        if !self.composite_bow_upgrade_birth.is_missing() && !(self.composite_bow_upgrade_birth == Field::Value(true)
            && self.apollyon_route_birth == Field::Value(true)) {
            return Err(StorageError("Invalid composite bow upgrade birth policy".into()));
        }
        if !self.danger_hearts_birth.is_missing() && !(self.danger_hearts_birth == Field::Value(true)
            && self.apollyon_route_birth == Field::Value(true)) {
            return Err(StorageError("Invalid danger heart birth policy".into()));
        }
        if !self.first_sight_grace_birth.is_missing() && !(self.first_sight_grace_birth == Field::Value(true)
            && self.apollyon_route_birth == Field::Value(true)) {
            return Err(StorageError("Invalid first-sight melee grace policy".into()));
        }
        if !self.no_water_stamps_birth.is_missing() && !(self.no_water_stamps_birth == Field::Value(true)
            && self.apollyon_route_birth == Field::Value(true)) {
            return Err(StorageError("Invalid water stamp birth policy".into()));
        }
        if !self.power_rings_birth.is_missing() && !(self.power_rings_birth == Field::Value(true)
            && self.apollyon_route_birth == Field::Value(true)
            && self.whole_power_potions_birth == Field::Value(true)) {
            return Err(StorageError("Invalid Power ring birth policy".into()));
        }
        if !self.whole_power_potions_birth.is_missing() && !(self.whole_power_potions_birth == Field::Value(true)
            && self.small_power_potions_birth == Field::Value(true)
            && self.simulation_revision.value_or(29.) >= 52. && self.compressed_depths.value_or(false)) {
            return Err(StorageError("Invalid whole Power potion birth policy".into()));
        }
        if !self.small_power_potions_birth.is_missing() && !(self.small_power_potions_birth == Field::Value(true)
            && self.loot_redesign_birth == Field::Value(true)) {
            return Err(StorageError("Invalid small Power potion birth policy".into()));
        }
        if !self.unspeak_cooldowns_birth.is_missing() && !(self.unspeak_cooldowns_birth == Field::Value(true)
            && self.no_enemy_energy_birth == Field::Value(true)) {
            return Err(StorageError("Invalid Unspeak cooldowns birth policy".into()));
        }
        if !self.encounter_density_birth.is_missing() && !(self.encounter_density_birth == Field::Value(true)
            && self.apollyon_route_birth == Field::Value(true) && self.encounter_cycle_birth == Field::Value(true)) {
            return Err(StorageError("Invalid encounter density birth policy".into()));
        }
        if !self.encounter_cycle_birth.is_missing() && !(self.encounter_cycle_birth == Field::Value(true)
            && self.simulation_revision.value_or(29.) == 52. && self.compressed_depths.value_or(false)) {
            return Err(StorageError("Invalid encounter cycle birth policy".into()));
        }
        if !self.loot_redesign_birth.is_missing() && !(self.loot_redesign_birth == Field::Value(true)
            && self.simulation_revision.value_or(29.) >= 52. && self.compressed_depths.value_or(false)) {
            return Err(StorageError("Invalid loot redesign birth policy".into()));
        }
        if !self.combat_pack_rules_from.is_missing() && !(self.simulation_revision.value_or(29.) >= 52.
            && matches!(self.combat_pack_rules_from, Field::Value(n) if n <= self.commands.len())) {
            return Err(StorageError("Invalid Execute and potion replay boundary".into()));
        }
        if !crate::soul_stone::valid_overflow_boundary(&self.soul_stone_overflow_from, &self.soul_stone_from, self.commands.len()) {
            return Err(StorageError("Invalid Soul Stone overflow replay boundary".into()));
        }
        if !self.soul_stone_from.is_missing() && !(self.simulation_revision.value_or(29.) >= 52.
            && matches!(self.soul_stone_from, Field::Value(n) if n <= self.commands.len())) {
            return Err(StorageError("Invalid Soul Stone command boundary".into()));
        }
        if !self.collapse_landing_and_teeth_from.is_missing()
            && !(self.apollyon_route_birth == Field::Value(true)
                && matches!(self.collapse_landing_and_teeth_from, Field::Value(n) if n <= self.commands.len()))
        {
            return Err(StorageError("Invalid collapse landing and teeth replay boundary".into()));
        }
        if !self.brush_silhouette_from.is_missing()
            && !(self.simulation_revision.value_or(29.) >= 52.
                && matches!(self.brush_silhouette_from, Field::Value(n) if n <= self.commands.len()))
        {
            return Err(StorageError("Invalid Dry Brush visibility replay boundary".into()));
        }
        if !self.inventor_heart_only_from.is_missing()
            && !(self.simulation_revision.value_or(29.) >= 52.
                && matches!(self.inventor_heart_only_from, Field::Value(n) if n <= self.commands.len()))
        {
            return Err(StorageError("Invalid Inventor loot replay boundary".into()));
        }
        if !self.vision_birthers_from.is_missing()
            && !(self.simulation_revision.value_or(29.) >= 52.
                && matches!(self.vision_birthers_from, Field::Value(n) if n <= self.commands.len()))
        {
            return Err(StorageError("Invalid Birther vision replay boundary".into()));
        }
        if !self.flood_ichor_from.is_missing()
            && !(self.simulation_revision.value_or(29.) >= 52.
                && matches!(self.flood_ichor_from, Field::Value(n) if n <= self.commands.len()))
        {
            return Err(StorageError("Invalid Floods overlay replay boundary".into()));
        }
        if !self.bombardier_retaliation_from.is_missing()
            && !(self.simulation_revision.value_or(29.) >= 52.
                && matches!(self.bombardier_retaliation_from, Field::Value(n) if n <= self.commands.len()))
        {
            return Err(StorageError("Invalid Bombardier retaliation policy boundary".into()));
        }
        if !self.vent_dispersion_from.is_missing()
            && !(self.rooms_first_cyclic_vents_birth == Field::Value(true)
                && matches!(self.vent_dispersion_from, Field::Value(n) if n <= self.commands.len()))
        {
            return Err(StorageError("Invalid vent dispersion replay boundary".into()));
        }
        if !crate::environment::valid_vent_depth_pacing(&self.vent_depth_pacing_from, &self.vent_dispersion_from, self.commands.len()) {
            return Err(StorageError("Invalid vent depth pacing replay boundary".into()));
        }
        if !self.whole_heart_energy_from.is_missing() && !(self.simulation_revision.value_or(29.) >= 52.
            && matches!(self.whole_heart_energy_from, Field::Value(n) if n <= self.commands.len())) {
            return Err(StorageError("Invalid whole heart energy replay boundary".into()));
        }
        if !self.execute_rules_from.is_missing() && !(self.simulation_revision.value_or(29.) >= 52.
            && matches!(self.execute_rules_from, Field::Value(n) if n <= self.commands.len())) {
            return Err(StorageError("Invalid Execute rules replay boundary".into()));
        }
        if !self.beckoning_rules_from.is_missing() && !(self.simulation_revision.value_or(29.) >= 52.
            && matches!(self.beckoning_rules_from, Field::Value(n) if n <= self.commands.len())) {
            return Err(StorageError("Invalid Beckoning rules replay boundary".into()));
        }
        if !self.riptide_rally_from.is_missing() && !(self.simulation_revision.value_or(29.) >= 52.
            && matches!(self.riptide_rally_from, Field::Value(n) if n <= self.commands.len())) {
            return Err(StorageError("Invalid Riptide rally rules replay boundary".into()));
        }
        if !self.star_power_from.is_missing() && !(self.simulation_revision.value_or(29.) >= 52.
            && matches!(self.star_power_from, Field::Value(n) if n <= self.commands.len())) {
            return Err(StorageError("Invalid Star Power rules replay boundary".into()));
        }
        if !self.dream_shards_from.is_missing() && !(self.simulation_revision.value_or(29.) >= 52.
            && matches!(self.dream_shards_from, Field::Value(n) if n <= self.commands.len())) {
            return Err(StorageError("Invalid dream shard rules replay boundary".into()));
        }
        if !self.stone_seal_from.is_missing() && !(self.simulation_revision.value_or(29.) >= 52.
            && matches!(self.stone_seal_from, Field::Value(n) if n <= self.commands.len())) {
            return Err(StorageError("Invalid Stone Seal replay boundary".into()));
        }
        if !self.river_on_stone_from.is_missing() && !(self.simulation_revision.value_or(29.) >= 52.
            && matches!(self.river_on_stone_from, Field::Value(n) if n <= self.commands.len())) {
            return Err(StorageError("Invalid River on Stone replay boundary".into()));
        }
        if !self.adjacent_attack_sight_from.is_missing() && !(self.simulation_revision.value_or(29.) >= 52.
            && matches!(self.adjacent_attack_sight_from, Field::Value(n) if n <= self.commands.len())) {
            return Err(StorageError("Invalid adjacent attacker sight replay boundary".into()));
        }
        if !self.ichor_fire_rules_from.is_missing() && !(self.simulation_revision.value_or(29.) >= 52.
            && matches!(self.ichor_fire_rules_from, Field::Value(n) if n <= self.commands.len())) {
            return Err(StorageError("Invalid Ichor fire rules replay boundary".into()));
        }
        if !crate::ally_chronicle::valid(&self.ally_chronicle_from,self.simulation_revision.value_or(29.),self.commands.len()) {
            return Err(StorageError("Invalid ally Chronicle replay boundary".into()));
        }
        if !crate::amulet_rules::valid_unlimited_control(&self.unlimited_control_amulets_from,self.simulation_revision.value_or(29.),self.commands.len()) {
            return Err(StorageError("Invalid unlimited control amulets replay boundary".into()));
        }
        if !crate::revision50_terrain::valid_clay_displace(&self.clay_displace_from, self.simulation_revision.value_or(29.), self.commands.len()) {
            return Err(StorageError("Invalid Clay Army displacement boundary".into()));
        }
        if !crate::revision50_terrain::valid_clay_half_damage(&self.clay_half_damage_from, self.simulation_revision.value_or(29.), self.commands.len()) {
            return Err(StorageError("Invalid Clay Army damage boundary".into()));
        }
        if !crate::divine_combat::valid_dr_rules(&self.blood_dr_rules_from, self.simulation_revision.value_or(29.), self.commands.len()) {
            return Err(StorageError("Invalid ability DR rule boundary".into()));
        }
        if self.future_floor_retains_policy_from.as_ref().is_some_and(|&n| self.simulation_revision.value_or(29.) < 52. || n > self.commands.len()) {
            return Err(StorageError("Invalid floor Future policy-retention command boundary".into()));
        }
        if !self.future_floor_rules_from.is_missing() && !(self.simulation_revision.value_or(29.) >= 52.
            && matches!(self.future_floor_rules_from, Field::Value(n) if n <= self.commands.len())) {
            return Err(StorageError("Invalid See the Future rules replay boundary".into()));
        }
        if !self.remains_rules_from.is_missing() && !(self.simulation_revision.value_or(29.) >= 52.
            && matches!(self.remains_rules_from,Field::Value(n) if n <= self.commands.len())) {
            return Err(StorageError("Invalid remains rules replay boundary".into()));
        }
        let valid=if self.version==1.0 {self.revert_policy.is_missing()&&self.snapshot_from.is_missing()}
        else if self.version==2.0 {match self.revert_policy.as_ref().map(String::as_str) {
            Some("snapshot")=>self.snapshot_from.is_missing(),
            Some("legacy")=>self.snapshot_from.is_missing()||matches!(self.snapshot_from,Field::Value(n) if n<=self.commands.len()),
            _=>false,
        }}else{false};
        if valid {Ok(())}else{Err(StorageError("Unsupported replay version/Revert policy or invalid transition boundary".into()))}
    }
    /// O(1) ordinary policy checks; O(world state) once when adopting a floor checkpoint.
    fn apply_policy(&self,engine:&mut Engine,cursor:usize) -> Result<(), String> {
        crate::amulet_rules::apply_replay_policy(&mut engine.run, &self.amulet_rules_from, cursor);
        crate::potion_rules::apply_replay_policy(&mut engine.run, &self.potion_rules_from, cursor);
        crate::potion_rules::apply_retirement_policy(&mut engine.run, &self.potion_retirements_from, cursor);
        crate::ring_rules::apply_replay_policy(&mut engine.run, &self.ring_rules_from, cursor);
        crate::gas_rules::apply_replay_policy(&mut engine.run, &self.gas_rules_from, cursor);
        crate::commandment_rules::apply_replay_policy(&mut engine.run, &self.commandment_rules_from, cursor);
        crate::screamer_rules::apply_replay_policy(&mut engine.run, &self.screamer_rules_from, cursor);
        crate::ember_rules::apply_replay_policy(&mut engine.run, &self.ember_rules_from, cursor);
        crate::ragelight_rules::apply_replay_policy(&mut engine.run, &self.ragelight_rules_from, cursor);
        crate::balance_rules::apply_replay_policy(&mut engine.run, &self.balance_rules_from, cursor);
        crate::finale::apply_replay_policy(&mut engine.run, &self.collapse_rules_from, cursor);
        crate::blood_mist::apply_replay_policy(&mut engine.run, &self.blood_mist_fire_rules_from, cursor);
        crate::half_here::apply_replay_policy(&mut engine.run, &self.half_here_lock_from, cursor);
        crate::half_here::apply_energy_replay_policy(&mut engine.run, &self.half_here_energy_from, cursor);
        crate::screamer_rules::apply_range_replay_policy(&mut engine.run, &self.screamer_range_from, cursor);
        crate::death_gas_rules::apply_replay_policy(&mut engine.run, &self.death_gas_rules_from, cursor);
        crate::minotaur_rules::apply_replay_policy(&mut engine.run, &self.minotaur_bump_from, cursor);
        crate::borge::apply_replay_policy(&mut engine.run, &self.borge_throw_from, cursor);
        crate::banshee_rules::apply_replay_policy(&mut engine.run, &self.banshee_shriek_from, cursor);
        crate::phantasmii_blessing_rules::apply_discount_replay_policy(&mut engine.run, &self.phantasmii_discount_from, cursor);
        crate::local_floor_rules::apply_replay_policy(&mut engine.run, &self.local_floor_ticks_from, cursor);
        crate::minotaur_straight::apply_replay_policy(&mut engine.run, &self.minotaur_straight_from, cursor);
        crate::mercuria_rules::apply_replay_policy(&mut engine.run, &self.mercuria_amulet_from, cursor);
        crate::phantasmii_blessing_rules::apply_replay_policy(&mut engine.run, &self.phantasmii_blessings_from, cursor);
        crate::steam_rules::apply_replay_policy(&mut engine.run, &self.steam_rules_from, cursor);
        crate::execute_rules::apply_replay_policy(&mut engine.run, &self.execute_rules_from, cursor);
        crate::inventory::heart_items::apply_energy_replay_policy(&mut engine.run, &self.whole_heart_energy_from, cursor);
        crate::environment::apply_vent_dispersion_replay_policy(&mut engine.run, &self.vent_dispersion_from, cursor);
        crate::environment::apply_vent_depth_pacing_replay_policy(&mut engine.run, &self.vent_depth_pacing_from, cursor);
        crate::finale::apply_landing_policy(&mut engine.run, &self.collapse_landing_and_teeth_from, cursor);
        crate::vision::apply_brush_replay_policy(&mut engine.run, &self.brush_silhouette_from, cursor);
        crate::monster_inventor::apply_loot_replay_policy(&mut engine.run, &self.inventor_heart_only_from, cursor);
        apply_birther_vision_policy(&mut engine.run, &self.vision_birthers_from, cursor);
        apply_flood_ichor_policy(&mut engine.run, &self.flood_ichor_from, cursor);
        apply_bombardier_retaliation_policy(&mut engine.run, &self.bombardier_retaliation_from, cursor);
        crate::combat_pack_rules::replay(&mut engine.run, &self.combat_pack_rules_from, cursor);
        crate::soul_stone::apply_replay_policy(&mut engine.run, &self.soul_stone_from, cursor);
        crate::soul_stone::apply_overflow_replay_policy(&mut engine.run, &self.soul_stone_overflow_from, cursor);
        crate::beckoning_rules::apply_replay_policy(&mut engine.run, &self.beckoning_rules_from, cursor);
        crate::riptide_rally::apply_replay_policy(&mut engine.run, &self.riptide_rally_from, cursor);
        crate::star_power::apply_replay_policy(&mut engine.run, &self.star_power_from, cursor);
        crate::phantasmii_blessing_rules::apply_dream_shards_policy(&mut engine.run, &self.dream_shards_from, cursor);
        crate::stone_seal_rules::apply_replay_policy(&mut engine.run, &self.stone_seal_from, cursor);
        crate::adjacent_attack_sight::apply_replay_policy(&mut engine.run, &self.adjacent_attack_sight_from, cursor);
        crate::river_on_stone::apply_replay_policy(&mut engine.run,&self.river_on_stone_from,cursor);
        crate::ichor_fire_rules::apply_replay_policy(&mut engine.run, &self.ichor_fire_rules_from, cursor);
        crate::future_floor::apply_replay_policy(&mut engine.run, &self.future_floor_rules_from, cursor);
        crate::future_floor::apply_retention_policy(&mut engine.run, &self.future_floor_retains_policy_from, cursor);
        crate::divine_combat::apply_dr_replay_policy(&mut engine.run, &self.blood_dr_rules_from, cursor);
        crate::revision50_terrain::apply_clay_displace_replay_policy(&mut engine.run, &self.clay_displace_from, cursor);
        crate::revision50_terrain::apply_clay_half_damage_replay_policy(&mut engine.run, &self.clay_half_damage_from, cursor);
        crate::ally_chronicle::replay(&mut engine.run, &self.ally_chronicle_from, cursor);
        crate::amulet_rules::apply_unlimited_control_replay_policy(&mut engine.run, &self.unlimited_control_amulets_from, cursor);
        crate::firebolt_travel::apply_replay_policy(&mut engine.run, &self.firebolt_travel_from, cursor);
        if cursor==0 {engine.set_legacy_revert(self.version==1.0||self.revert_policy.as_ref().map(String::as_str)==Some("legacy"));}
        if self.version==2.0&&self.snapshot_from.as_ref()==Some(&cursor) {engine.set_legacy_revert(false);}
        crate::future_floor::ensure_entry(&mut engine.run)?;
        crate::remains_rules::apply_replay(&mut engine.run,&self.remains_rules_from,cursor)?;
        Ok(())
    }
}
pub struct ReplaySession {
    pub record: ReplayRecord,
    pub engine: Engine,
    pub cursor: usize,
    initial: Run,
    seed_based: bool,
}
impl ReplaySession {
    /// O(initial world generation/import), plus O(1) policy admission.
    pub fn create(record: ReplayRecord, require_revision: bool) -> Result<Self, StorageError> {
        if (require_revision || !record.simulation_revision.is_missing())
            && !matches!(record.simulation_revision.as_ref(), Some(29.0 | 30.0 | 31.0 | 32.0 | 33.0 | 34.0 | 35.0 | 36.0 | 37.0 | 38.0 | 39.0 | 40.0 | 41.0 | 42.0 | 43.0 | 44.0 | 45.0 | 46.0 | 50.0 | 51.0 | 52.0))
        {
            return Err(StorageError("This replay requires its original game build: simulation revision is missing or incompatible".into()));
        }
        record.validate_policy()?;
        if !["Unblessed", "Blessed", "Avatar"].contains(&record.mode.as_str())
        {
            return Err(StorageError("Unsupported replay".into()));
        }
        let mut initial = create_initial(&record)
        .map_err(StorageError)?;
        crate::firebolt_travel::apply_replay_policy(&mut initial, &record.firebolt_travel_from, 0);
        crate::amulet_rules::apply_replay_policy(&mut initial, &record.amulet_rules_from, 0);
        crate::potion_rules::apply_replay_policy(&mut initial, &record.potion_rules_from, 0);
        crate::remains_rules::prepare_replay(&mut initial);
        crate::potion_rules::apply_retirement_policy(&mut initial, &record.potion_retirements_from, 0);
        crate::ring_rules::apply_replay_policy(&mut initial, &record.ring_rules_from, 0);
        crate::gas_rules::apply_replay_policy(&mut initial, &record.gas_rules_from, 0);
        crate::commandment_rules::apply_replay_policy(&mut initial, &record.commandment_rules_from, 0);
        crate::screamer_rules::apply_replay_policy(&mut initial, &record.screamer_rules_from, 0);
        crate::ember_rules::apply_replay_policy(&mut initial, &record.ember_rules_from, 0);
        crate::ragelight_rules::apply_replay_policy(&mut initial, &record.ragelight_rules_from, 0);
        crate::balance_rules::apply_replay_policy(&mut initial, &record.balance_rules_from, 0);
        crate::finale::apply_replay_policy(&mut initial, &record.collapse_rules_from, 0);
        crate::blood_mist::apply_replay_policy(&mut initial, &record.blood_mist_fire_rules_from, 0);
        crate::half_here::apply_replay_policy(&mut initial, &record.half_here_lock_from, 0);
        crate::half_here::apply_energy_replay_policy(&mut initial, &record.half_here_energy_from, 0);
        crate::screamer_rules::apply_range_replay_policy(&mut initial, &record.screamer_range_from, 0);
        crate::death_gas_rules::apply_replay_policy(&mut initial, &record.death_gas_rules_from, 0);
        crate::minotaur_rules::apply_replay_policy(&mut initial, &record.minotaur_bump_from, 0);
        crate::borge::apply_replay_policy(&mut initial, &record.borge_throw_from, 0);
        crate::banshee_rules::apply_replay_policy(&mut initial, &record.banshee_shriek_from, 0);
        crate::phantasmii_blessing_rules::apply_discount_replay_policy(&mut initial, &record.phantasmii_discount_from, 0);
        crate::local_floor_rules::apply_replay_policy(&mut initial, &record.local_floor_ticks_from, 0);
        crate::minotaur_straight::apply_replay_policy(&mut initial, &record.minotaur_straight_from, 0);
        crate::mercuria_rules::apply_replay_policy(&mut initial, &record.mercuria_amulet_from, 0);
        crate::phantasmii_blessing_rules::apply_replay_policy(&mut initial, &record.phantasmii_blessings_from, 0);
        crate::steam_rules::apply_replay_policy(&mut initial, &record.steam_rules_from, 0);
        crate::execute_rules::apply_replay_policy(&mut initial, &record.execute_rules_from, 0);
        crate::inventory::heart_items::apply_energy_replay_policy(&mut initial, &record.whole_heart_energy_from, 0);
        crate::environment::apply_vent_dispersion_replay_policy(&mut initial, &record.vent_dispersion_from, 0);
        crate::environment::apply_vent_depth_pacing_replay_policy(&mut initial, &record.vent_depth_pacing_from, 0);
        crate::finale::apply_landing_policy(&mut initial, &record.collapse_landing_and_teeth_from, 0);
        crate::vision::apply_brush_replay_policy(&mut initial, &record.brush_silhouette_from, 0);
        crate::monster_inventor::apply_loot_replay_policy(&mut initial, &record.inventor_heart_only_from, 0);
        apply_birther_vision_policy(&mut initial, &record.vision_birthers_from, 0);
        apply_flood_ichor_policy(&mut initial, &record.flood_ichor_from, 0);
        apply_bombardier_retaliation_policy(&mut initial, &record.bombardier_retaliation_from, 0);
        crate::combat_pack_rules::replay(&mut initial, &record.combat_pack_rules_from, 0);
        crate::soul_stone::apply_replay_policy(&mut initial, &record.soul_stone_from, 0);
        crate::soul_stone::apply_overflow_replay_policy(&mut initial, &record.soul_stone_overflow_from, 0);
        crate::beckoning_rules::apply_replay_policy(&mut initial, &record.beckoning_rules_from, 0);
        crate::riptide_rally::apply_replay_policy(&mut initial, &record.riptide_rally_from, 0);
        crate::star_power::apply_replay_policy(&mut initial, &record.star_power_from, 0);
        crate::phantasmii_blessing_rules::apply_dream_shards_policy(&mut initial, &record.dream_shards_from, 0);
        crate::stone_seal_rules::apply_replay_policy(&mut initial, &record.stone_seal_from, 0);
        crate::adjacent_attack_sight::apply_replay_policy(&mut initial, &record.adjacent_attack_sight_from, 0);
        crate::river_on_stone::apply_replay_policy(&mut initial,&record.river_on_stone_from,0);
        crate::ichor_fire_rules::apply_replay_policy(&mut initial, &record.ichor_fire_rules_from, 0);
        crate::future_floor::apply_replay_policy(&mut initial, &record.future_floor_rules_from, 0);
        crate::future_floor::apply_retention_policy(&mut initial, &record.future_floor_retains_policy_from, 0);
        crate::divine_combat::apply_dr_replay_policy(&mut initial, &record.blood_dr_rules_from, 0);
        crate::revision50_terrain::apply_clay_displace_replay_policy(&mut initial, &record.clay_displace_from, 0);
        crate::revision50_terrain::apply_clay_half_damage_replay_policy(&mut initial, &record.clay_half_damage_from, 0);
        crate::ally_chronicle::replay(&mut initial, &record.ally_chronicle_from, 0);
        crate::amulet_rules::apply_unlimited_control_replay_policy(&mut initial, &record.unlimited_control_amulets_from, 0);
        let mut engine=Engine::new_for_replay(initial.clone())?;
        record.apply_policy(&mut engine,0).map_err(StorageError)?;
        Ok(Self {
            engine,
            initial,
            record,
            cursor: 0,
            seed_based: true,
        })
    }

    /// O(initial world clone/validation/history import), O(1) policy admission.
    pub fn from_initial(mut initial: Run, record: ReplayRecord) -> Result<Self, StorageError> {
        record.validate_policy()?;
        if record.simulation_revision != initial.simulation_revision
            || !matches!(record.simulation_revision.as_ref(), Some(29.0 | 30.0 | 31.0 | 32.0 | 33.0 | 34.0 | 35.0 | 36.0 | 37.0 | 38.0 | 39.0 | 40.0 | 41.0 | 42.0 | 43.0 | 44.0 | 45.0 | 46.0 | 50.0 | 51.0 | 52.0))
            || record.seed != initial.seed
            || record.mode != initial.mode
            || record.fast_mode.value_or(false) != crate::fast_mode::enabled(&initial)
            || record.compressed_depths.value_or(false) != crate::fast_mode::compressed(&initial)
            || record.dev != initial.dev
            || record.playtest != initial.playtest
            || record.avatar_starter_policy != initial.avatar_starter_policy
            || record.phantasmii_birth_shards != initial.phantasmii_birth_shards
        {
            return Err(StorageError(
                "Replay requires matching initial fixture and simulation revision 29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40, 41, 42, 43, 44, 45, 46, 50, 51 or 52".into(),
            ));
        }
        crate::firebolt_travel::apply_replay_policy(&mut initial, &record.firebolt_travel_from, 0);
        crate::amulet_rules::apply_replay_policy(&mut initial, &record.amulet_rules_from, 0);
        crate::potion_rules::apply_replay_policy(&mut initial, &record.potion_rules_from, 0);
        crate::remains_rules::prepare_replay(&mut initial);
        crate::potion_rules::apply_retirement_policy(&mut initial, &record.potion_retirements_from, 0);
        crate::ring_rules::apply_replay_policy(&mut initial, &record.ring_rules_from, 0);
        crate::gas_rules::apply_replay_policy(&mut initial, &record.gas_rules_from, 0);
        crate::commandment_rules::apply_replay_policy(&mut initial, &record.commandment_rules_from, 0);
        crate::screamer_rules::apply_replay_policy(&mut initial, &record.screamer_rules_from, 0);
        crate::ember_rules::apply_replay_policy(&mut initial, &record.ember_rules_from, 0);
        crate::ragelight_rules::apply_replay_policy(&mut initial, &record.ragelight_rules_from, 0);
        crate::balance_rules::apply_replay_policy(&mut initial, &record.balance_rules_from, 0);
        crate::finale::apply_replay_policy(&mut initial, &record.collapse_rules_from, 0);
        crate::blood_mist::apply_replay_policy(&mut initial, &record.blood_mist_fire_rules_from, 0);
        crate::half_here::apply_replay_policy(&mut initial, &record.half_here_lock_from, 0);
        crate::half_here::apply_energy_replay_policy(&mut initial, &record.half_here_energy_from, 0);
        crate::screamer_rules::apply_range_replay_policy(&mut initial, &record.screamer_range_from, 0);
        crate::death_gas_rules::apply_replay_policy(&mut initial, &record.death_gas_rules_from, 0);
        crate::minotaur_rules::apply_replay_policy(&mut initial, &record.minotaur_bump_from, 0);
        crate::borge::apply_replay_policy(&mut initial, &record.borge_throw_from, 0);
        crate::banshee_rules::apply_replay_policy(&mut initial, &record.banshee_shriek_from, 0);
        crate::phantasmii_blessing_rules::apply_discount_replay_policy(&mut initial, &record.phantasmii_discount_from, 0);
        crate::local_floor_rules::apply_replay_policy(&mut initial, &record.local_floor_ticks_from, 0);
        crate::minotaur_straight::apply_replay_policy(&mut initial, &record.minotaur_straight_from, 0);
        crate::mercuria_rules::apply_replay_policy(&mut initial, &record.mercuria_amulet_from, 0);
        crate::phantasmii_blessing_rules::apply_replay_policy(&mut initial, &record.phantasmii_blessings_from, 0);
        crate::steam_rules::apply_replay_policy(&mut initial, &record.steam_rules_from, 0);
        crate::execute_rules::apply_replay_policy(&mut initial, &record.execute_rules_from, 0);
        crate::inventory::heart_items::apply_energy_replay_policy(&mut initial, &record.whole_heart_energy_from, 0);
        crate::environment::apply_vent_dispersion_replay_policy(&mut initial, &record.vent_dispersion_from, 0);
        crate::environment::apply_vent_depth_pacing_replay_policy(&mut initial, &record.vent_depth_pacing_from, 0);
        crate::finale::apply_landing_policy(&mut initial, &record.collapse_landing_and_teeth_from, 0);
        crate::vision::apply_brush_replay_policy(&mut initial, &record.brush_silhouette_from, 0);
        crate::monster_inventor::apply_loot_replay_policy(&mut initial, &record.inventor_heart_only_from, 0);
        apply_birther_vision_policy(&mut initial, &record.vision_birthers_from, 0);
        apply_flood_ichor_policy(&mut initial, &record.flood_ichor_from, 0);
        apply_bombardier_retaliation_policy(&mut initial, &record.bombardier_retaliation_from, 0);
        crate::combat_pack_rules::replay(&mut initial, &record.combat_pack_rules_from, 0);
        crate::soul_stone::apply_replay_policy(&mut initial, &record.soul_stone_from, 0);
        crate::soul_stone::apply_overflow_replay_policy(&mut initial, &record.soul_stone_overflow_from, 0);
        crate::beckoning_rules::apply_replay_policy(&mut initial, &record.beckoning_rules_from, 0);
        crate::riptide_rally::apply_replay_policy(&mut initial, &record.riptide_rally_from, 0);
        crate::star_power::apply_replay_policy(&mut initial, &record.star_power_from, 0);
        crate::phantasmii_blessing_rules::apply_dream_shards_policy(&mut initial, &record.dream_shards_from, 0);
        crate::stone_seal_rules::apply_replay_policy(&mut initial, &record.stone_seal_from, 0);
        crate::adjacent_attack_sight::apply_replay_policy(&mut initial, &record.adjacent_attack_sight_from, 0);
        crate::river_on_stone::apply_replay_policy(&mut initial,&record.river_on_stone_from,0);
        crate::ichor_fire_rules::apply_replay_policy(&mut initial, &record.ichor_fire_rules_from, 0);
        crate::future_floor::apply_replay_policy(&mut initial, &record.future_floor_rules_from, 0);
        crate::future_floor::apply_retention_policy(&mut initial, &record.future_floor_retains_policy_from, 0);
        crate::divine_combat::apply_dr_replay_policy(&mut initial, &record.blood_dr_rules_from, 0);
        crate::revision50_terrain::apply_clay_displace_replay_policy(&mut initial, &record.clay_displace_from, 0);
        crate::revision50_terrain::apply_clay_half_damage_replay_policy(&mut initial, &record.clay_half_damage_from, 0);
        crate::ally_chronicle::replay(&mut initial, &record.ally_chronicle_from, 0);
        crate::amulet_rules::apply_unlimited_control_replay_policy(&mut initial, &record.unlimited_control_amulets_from, 0);
        let mut engine=Engine::new_for_replay(initial.clone())?;
        record.apply_policy(&mut engine,0).map_err(StorageError)?;
        Ok(Self {
            engine,
            initial,
            record,
            cursor: 0,
            seed_based: false,
        })
    }
    pub fn step(&mut self) -> Result<bool, crate::engine::EngineError> {
        Ok(self.step_with_outcome()?.is_some())
    }
    /// One simulation command plus O(1) policy/cursor work; no ledger scan.
    /// Presentation events remain detached from authoritative replay state.
    pub fn step_with_outcome(
        &mut self,
    ) -> Result<Option<crate::engine::DispatchOutcome>, crate::engine::EngineError> {
        if self.finished() {
            return Ok(None);
        }
        self.record.apply_policy(&mut self.engine,self.cursor).map_err(crate::engine::EngineError)?;
        let outcome = self.engine.dispatch(&self.record.commands[self.cursor])?;
        self.cursor += 1;
        // Boundary at end must persist even before another command is played.
        if self.record.combat_pack_rules_from.as_ref()==Some(&self.cursor) {
            crate::combat_pack_rules::replay(&mut self.engine.run, &self.record.combat_pack_rules_from, self.cursor);
        }
        if self.record.future_floor_retains_policy_from.as_ref() == Some(&self.cursor) {
            crate::future_floor::apply_retention_policy(&mut self.engine.run, &self.record.future_floor_retains_policy_from, self.cursor);
        }
        if self.record.ally_chronicle_from.as_ref() == Some(&self.cursor) {
            crate::ally_chronicle::replay(&mut self.engine.run,&self.record.ally_chronicle_from,self.cursor);
        }
        if self.record.unlimited_control_amulets_from.as_ref() == Some(&self.cursor) {
            crate::amulet_rules::apply_unlimited_control_replay_policy(&mut self.engine.run,&self.record.unlimited_control_amulets_from,self.cursor);
        }
        if self.record.clay_displace_from.as_ref() == Some(&self.cursor) {
            crate::revision50_terrain::apply_clay_displace_replay_policy(&mut self.engine.run,&self.record.clay_displace_from,self.cursor);
        }
        if self.record.clay_half_damage_from.as_ref() == Some(&self.cursor) {
            crate::revision50_terrain::apply_clay_half_damage_replay_policy(&mut self.engine.run,&self.record.clay_half_damage_from,self.cursor);
        }
        if self.record.blood_dr_rules_from.as_ref() == Some(&self.cursor) {
            crate::divine_combat::apply_dr_replay_policy(&mut self.engine.run, &self.record.blood_dr_rules_from, self.cursor);
            crate::revision50_terrain::apply_clay_displace_replay_policy(&mut self.engine.run, &self.record.clay_displace_from, self.cursor);
        }
        if self.record.soul_stone_from.as_ref()==Some(&self.cursor) || self.record.soul_stone_overflow_from.as_ref()==Some(&self.cursor)
            || self.record.river_on_stone_from.as_ref()==Some(&self.cursor) || self.record.remains_rules_from.as_ref()==Some(&self.cursor) || self.record.phantasmii_blessings_from.as_ref()==Some(&self.cursor) || self.record.mercuria_amulet_from.as_ref()==Some(&self.cursor) || self.record.local_floor_ticks_from.as_ref()==Some(&self.cursor) || self.record.banshee_shriek_from.as_ref()==Some(&self.cursor) || self.record.phantasmii_discount_from.as_ref()==Some(&self.cursor) || self.record.borge_throw_from.as_ref()==Some(&self.cursor) || self.record.minotaur_bump_from.as_ref()==Some(&self.cursor) || self.record.death_gas_rules_from.as_ref()==Some(&self.cursor) || self.record.screamer_range_from.as_ref()==Some(&self.cursor) || self.record.half_here_energy_from.as_ref()==Some(&self.cursor) || self.record.half_here_lock_from.as_ref()==Some(&self.cursor) || self.record.blood_mist_fire_rules_from.as_ref()==Some(&self.cursor) || self.record.future_floor_rules_from.as_ref()==Some(&self.cursor) || self.record.gas_rules_from.as_ref()==Some(&self.cursor) || self.record.commandment_rules_from.as_ref()==Some(&self.cursor) || self.record.screamer_rules_from.as_ref()==Some(&self.cursor) || self.record.ragelight_rules_from.as_ref()==Some(&self.cursor) || self.record.collapse_rules_from.as_ref()==Some(&self.cursor) || self.record.balance_rules_from.as_ref()==Some(&self.cursor) || self.record.beckoning_rules_from.as_ref()==Some(&self.cursor) || self.record.riptide_rally_from.as_ref()==Some(&self.cursor) || self.record.star_power_from.as_ref()==Some(&self.cursor) || self.record.dream_shards_from.as_ref()==Some(&self.cursor) || self.record.stone_seal_from.as_ref()==Some(&self.cursor) || self.record.adjacent_attack_sight_from.as_ref()==Some(&self.cursor) || self.record.ichor_fire_rules_from.as_ref()==Some(&self.cursor) || self.record.execute_rules_from.as_ref()==Some(&self.cursor) || self.record.whole_heart_energy_from.as_ref()==Some(&self.cursor) || self.record.vent_dispersion_from.as_ref()==Some(&self.cursor) || self.record.vent_depth_pacing_from.as_ref()==Some(&self.cursor) || self.record.collapse_landing_and_teeth_from.as_ref()==Some(&self.cursor) || self.record.brush_silhouette_from.as_ref()==Some(&self.cursor) || self.record.inventor_heart_only_from.as_ref()==Some(&self.cursor) || self.record.vision_birthers_from.as_ref()==Some(&self.cursor) || self.record.flood_ichor_from.as_ref()==Some(&self.cursor) || self.record.bombardier_retaliation_from.as_ref()==Some(&self.cursor) || self.record.steam_rules_from.as_ref()==Some(&self.cursor) || self.record.ember_rules_from.as_ref()==Some(&self.cursor) || self.record.ring_rules_from.as_ref()==Some(&self.cursor) || self.record.potion_rules_from.as_ref()==Some(&self.cursor) || self.record.potion_retirements_from.as_ref()==Some(&self.cursor) || self.record.amulet_rules_from.as_ref()==Some(&self.cursor) || self.record.snapshot_from.as_ref()==Some(&self.cursor) || self.record.firebolt_travel_from.as_ref()==Some(&self.cursor) {self.record.apply_policy(&mut self.engine,self.cursor).map_err(crate::engine::EngineError)?;}
        Ok(Some(outcome))
    }
    pub fn finished(&self) -> bool {
        self.cursor >= self.record.commands.len()
    }
    /// O(initial world generation/import); resets cursor and its exact policy.
    pub fn restart(&mut self) -> Result<(), StorageError> {
        self.record.validate_policy()?;
        if self.seed_based {
            self.initial = create_initial(&self.record)
            .map_err(StorageError)?;
        }
        if self.record.avatar_starter_policy != self.initial.avatar_starter_policy { return Err(StorageError("Replay starter policy does not match initial state".into())); }
        let mut initial = self.initial.clone();
        crate::firebolt_travel::apply_replay_policy(&mut initial, &self.record.firebolt_travel_from, 0);
        crate::amulet_rules::apply_replay_policy(&mut initial, &self.record.amulet_rules_from, 0);
        crate::potion_rules::apply_replay_policy(&mut initial, &self.record.potion_rules_from, 0);
        crate::remains_rules::prepare_replay(&mut initial);
        crate::potion_rules::apply_retirement_policy(&mut initial, &self.record.potion_retirements_from, 0);
        crate::ring_rules::apply_replay_policy(&mut initial, &self.record.ring_rules_from, 0);
        crate::gas_rules::apply_replay_policy(&mut initial, &self.record.gas_rules_from, 0);
        crate::commandment_rules::apply_replay_policy(&mut initial, &self.record.commandment_rules_from, 0);
        crate::screamer_rules::apply_replay_policy(&mut initial, &self.record.screamer_rules_from, 0);
        crate::ember_rules::apply_replay_policy(&mut initial, &self.record.ember_rules_from, 0);
        crate::ragelight_rules::apply_replay_policy(&mut initial, &self.record.ragelight_rules_from, 0);
        crate::balance_rules::apply_replay_policy(&mut initial, &self.record.balance_rules_from, 0);
        crate::finale::apply_replay_policy(&mut initial, &self.record.collapse_rules_from, 0);
        crate::blood_mist::apply_replay_policy(&mut initial, &self.record.blood_mist_fire_rules_from, 0);
        crate::half_here::apply_replay_policy(&mut initial, &self.record.half_here_lock_from, 0);
        crate::half_here::apply_energy_replay_policy(&mut initial, &self.record.half_here_energy_from, 0);
        crate::screamer_rules::apply_range_replay_policy(&mut initial, &self.record.screamer_range_from, 0);
        crate::death_gas_rules::apply_replay_policy(&mut initial, &self.record.death_gas_rules_from, 0);
        crate::minotaur_rules::apply_replay_policy(&mut initial, &self.record.minotaur_bump_from, 0);
        crate::borge::apply_replay_policy(&mut initial, &self.record.borge_throw_from, 0);
        crate::banshee_rules::apply_replay_policy(&mut initial, &self.record.banshee_shriek_from, 0);
        crate::phantasmii_blessing_rules::apply_discount_replay_policy(&mut initial, &self.record.phantasmii_discount_from, 0);
        crate::local_floor_rules::apply_replay_policy(&mut initial, &self.record.local_floor_ticks_from, 0);
        crate::minotaur_straight::apply_replay_policy(&mut initial, &self.record.minotaur_straight_from, 0);
        crate::mercuria_rules::apply_replay_policy(&mut initial, &self.record.mercuria_amulet_from, 0);
        crate::phantasmii_blessing_rules::apply_replay_policy(&mut initial, &self.record.phantasmii_blessings_from, 0);
        crate::steam_rules::apply_replay_policy(&mut initial, &self.record.steam_rules_from, 0);
        crate::execute_rules::apply_replay_policy(&mut initial, &self.record.execute_rules_from, 0);
        crate::inventory::heart_items::apply_energy_replay_policy(&mut initial, &self.record.whole_heart_energy_from, 0);
        crate::environment::apply_vent_dispersion_replay_policy(&mut initial, &self.record.vent_dispersion_from, 0);
        crate::environment::apply_vent_depth_pacing_replay_policy(&mut initial, &self.record.vent_depth_pacing_from, 0);
        crate::finale::apply_landing_policy(&mut initial, &self.record.collapse_landing_and_teeth_from, 0);
        crate::vision::apply_brush_replay_policy(&mut initial, &self.record.brush_silhouette_from, 0);
        crate::monster_inventor::apply_loot_replay_policy(&mut initial, &self.record.inventor_heart_only_from, 0);
        apply_birther_vision_policy(&mut initial, &self.record.vision_birthers_from, 0);
        apply_flood_ichor_policy(&mut initial, &self.record.flood_ichor_from, 0);
        apply_bombardier_retaliation_policy(&mut initial, &self.record.bombardier_retaliation_from, 0);
        crate::combat_pack_rules::replay(&mut initial, &self.record.combat_pack_rules_from, 0);
        crate::soul_stone::apply_replay_policy(&mut initial, &self.record.soul_stone_from, 0);
        crate::soul_stone::apply_overflow_replay_policy(&mut initial, &self.record.soul_stone_overflow_from, 0);
        crate::beckoning_rules::apply_replay_policy(&mut initial, &self.record.beckoning_rules_from, 0);
        crate::riptide_rally::apply_replay_policy(&mut initial, &self.record.riptide_rally_from, 0);
        crate::star_power::apply_replay_policy(&mut initial, &self.record.star_power_from, 0);
        crate::phantasmii_blessing_rules::apply_dream_shards_policy(&mut initial, &self.record.dream_shards_from, 0);
        crate::stone_seal_rules::apply_replay_policy(&mut initial, &self.record.stone_seal_from, 0);
        crate::adjacent_attack_sight::apply_replay_policy(&mut initial, &self.record.adjacent_attack_sight_from, 0);
        crate::river_on_stone::apply_replay_policy(&mut initial,&self.record.river_on_stone_from,0);
        crate::ichor_fire_rules::apply_replay_policy(&mut initial, &self.record.ichor_fire_rules_from, 0);
        crate::future_floor::apply_replay_policy(&mut initial, &self.record.future_floor_rules_from, 0);
        crate::future_floor::apply_retention_policy(&mut initial, &self.record.future_floor_retains_policy_from, 0);
        crate::divine_combat::apply_dr_replay_policy(&mut initial, &self.record.blood_dr_rules_from, 0);
        crate::revision50_terrain::apply_clay_displace_replay_policy(&mut initial, &self.record.clay_displace_from, 0);
        crate::revision50_terrain::apply_clay_half_damage_replay_policy(&mut initial, &self.record.clay_half_damage_from, 0);
        crate::ally_chronicle::replay(&mut initial, &self.record.ally_chronicle_from, 0);
        crate::amulet_rules::apply_unlimited_control_replay_policy(&mut initial, &self.record.unlimited_control_amulets_from, 0);
        self.engine = Engine::new_for_replay(initial)?;
        self.record.apply_policy(&mut self.engine,0).map_err(StorageError)?;
        self.cursor = 0;
        Ok(())
    }
}

fn create_initial(record: &ReplayRecord) -> Result<Run, String> {
    // A live zero-command upgrade did not generate its starting floors with shards.
    let birth = if record.phantasmii_birth_shards.value_or(false) { &record.phantasmii_blessings_from } else { &Field::Missing };
    if record.compressed_depths.value_or(false) { return crate::startup::create_avatar_run_replay_policies(&record.seed, &record.amulet_rules_from, &record.potion_rules_from, &record.potion_retirements_from, &record.ring_rules_from, &record.gas_rules_from, &record.future_floor_rules_from, birth, &record.dream_shards_from, &record.avatar_starter_policy, &record.loot_redesign_birth, &record.encounter_cycle_birth, &record.apollyon_route_birth, &record.enemy_energy_v1, &record.hemomancer_split_birth, &record.gasser_cooldown_birth, &record.child_ruin_birth, &record.pale_spitter_plain_birth, &record.screamer_twenty_birth, &record.birther_twins_birth, &record.zillennia_ruin_birth, &record.witch_cooldowns_birth, &record.long_enemy_casts_birth, &record.bombardier_cooldown_birth, &record.greater_chomper_plain_birth, &record.greater_spitter_cooldown_birth, &record.greater_gasser_cooldown_birth, &record.greater_screamer_cooldown_birth, &record.greater_birther_twins_birth, &record.river_drake_jet_birth, &record.tricorn_spells_birth, &record.pentacorn_spells_birth, &record.valta_moonbeam_birth, &record.heptacorn_spells_birth, &record.dragon_flight_cooldown_birth, &record.heartless_summons_birth, &record.no_enemy_energy_birth, &record.strong_power_potions_birth, &record.encounter_density_birth, &record.unspeak_cooldowns_birth, &record.small_power_potions_birth, &record.normal_allies_birth, &record.whole_power_potions_birth, &record.power_rings_birth, &record.no_water_stamps_birth, &record.first_sight_grace_birth, &record.danger_hearts_birth, &record.composite_bow_upgrade_birth, &record.linear_amulet_damage_birth, &record.enemy_offense_tuning_birth, &record.chimera_offense_tuning_birth, &record.rooms_first_birth, &record.rooms_first_fungus_feasts_birth, &record.rooms_first_cyclic_vents_birth, &record.rooms_first_native_birth, &record.rooms_first_everdark_birth, &record.rooms_first_linked_mechs_birth, &record.rooms_first_waterfall_slots_birth, &record.rooms_first_plant_groves_birth, &record.rooms_first_blizzard_birth, &record.rooms_first_shifting_pits_birth, &record.rooms_first_puddles_birth, &record.rooms_first_outposts_birth, &record.rooms_first_corn_outposts_birth, &record.rooms_first_pale_outposts_birth, &record.rooms_first_bee_outposts_birth, &record.rooms_first_caged_monsters_birth, &record.rooms_first_coven_outposts_birth, &record.rooms_first_loot_pacing_birth, &record.rooms_first_tongue_slides_birth, &record.rooms_first_trap_doors_birth, &record.rooms_first_cleansing_birth, &record.rooms_first_obsidian_birth, &record.rooms_first_pollen_birth, &record.rooms_first_least_used_birth, &record.rooms_first_feature_density_birth, &record.rooms_first_sphincters_birth, &record.collapse_landing_and_teeth_from); }
    if record.fast_mode.value_or(false) { return crate::startup::create_avatar_run_fast_replay_policies(&record.seed, &record.amulet_rules_from, &record.potion_rules_from, &record.potion_retirements_from, &record.ring_rules_from, &record.gas_rules_from, &record.future_floor_rules_from, birth, &record.dream_shards_from, &record.avatar_starter_policy); }
    if let Some(p) = record.playtest.as_ref() {
        if p.version == 2 {return Err("DEBUG loadout edits are not command-ledger replayable; use the saved session instead.".into());}
        let run = crate::playtest::create_run_revision_replay_policies(&record.seed, &record.mode, record.dev, p.start_floor, &p.profile, record.simulation_revision.value_or(29.), &record.amulet_rules_from, &record.potion_rules_from, &record.potion_retirements_from, &record.ring_rules_from, &record.gas_rules_from, &record.future_floor_rules_from, birth, &record.dream_shards_from)?;
        if run.playtest != record.playtest { return Err("Playtest replay starting profile does not match this build.".into()); }
        Ok(run)
    } else if record.playtest.is_missing() {
        crate::startup::create_run_revision_replay_policies(&record.seed, &record.mode, record.dev, record.simulation_revision.value_or(29.), &record.amulet_rules_from, &record.potion_rules_from, &record.potion_retirements_from, &record.ring_rules_from, &record.gas_rules_from, &record.future_floor_rules_from, birth, &record.dream_shards_from, &record.avatar_starter_policy)
    } else { Err("Invalid null playtest replay profile.".into()) }
}

include!("replay_policy_tests.rs");

#[cfg(test)]
mod avatar_starter_policy_tests {
    use super::*;

    #[test]
    fn avatar_starter_policy_survives_save_export_and_rewind() {
        let mut run: Run = serde_json::from_str(include_str!("../../../fixtures/avatar-room-v1.json")).unwrap();
        run.simulation_revision = 52.0.into();
        let legacy = serde_json::to_value(ReplayRecord::from_run(&run)).unwrap();
        assert!(legacy.get("avatarStarterPolicy").is_none());

        let before = crate::temporal::Snapshot::capture(&run);
        run.avatar_starter_policy = 1u8.into();
        assert!(crate::temporal::Snapshot::capture(&run).value().unwrap().get("avatarStarterPolicy").is_none());
        before.restore(&mut run).unwrap();
        assert_eq!(run.avatar_starter_policy, Field::Value(1));

        let saved = serde_json::to_string(&run).unwrap();
        let resumed: Run = serde_json::from_str(&saved).unwrap();
        let record = ReplayRecord::from_run(&resumed);
        assert_eq!(record.avatar_starter_policy, Field::Value(1));
        let json = serde_json::to_string(&record).unwrap();
        let mut restored: ReplayRecord = serde_json::from_str(&json).unwrap();
        assert!(restored.validate_policy().is_ok());
        restored.avatar_starter_policy = Field::Value(3);
        assert!(restored.validate_policy().is_err());
        restored.avatar_starter_policy = Field::Null;
        assert!(restored.validate_policy().is_err());
        restored.avatar_starter_policy = Field::Value(1);
        restored.mode = "Blessed".into();
        assert!(restored.validate_policy().is_err());
        restored.mode = "Avatar".into();
        restored.simulation_revision = 51.0.into();
        assert!(restored.validate_policy().is_err());
    }
}
