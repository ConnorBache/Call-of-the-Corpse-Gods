//! Observation-gated v48 tile/creature inspection. The painter sees only Report.
//! `observe_tile` is the sole admission boundary; remembered terrain and items
//! come from detached observation snapshots, never current hidden occupants.
use crate::{
    modal_ui::{self, Rect},
    pack,
    render::{Painter, GOLD, INK, MUTED},
    statuses_ui,
    typography_ui::{Role, RoleStyle},
};
use corpse_core::{
    ai, combat, engine, half_here, progression, travel, vision, Actor, Field, Floor,
    HazardSnapshot, Item, PartialStats, Run,
};
use serde::{Deserialize, Serialize};
use std::{collections::HashSet, sync::OnceLock};

pub const BOUNDS: (i32, i32, i32, i32) = (24, 138, 520, 572);
const ENEMY_MELEE_HEADING: &str = "Enemy melee";
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Report {
    #[serde(skip)]
    pub identity_known: bool,
    #[serde(skip)]
    pub hallucination: Option<std::sync::Arc<[Report;6]>>,
    pub title: String,
    pub scene: String,
    pub lines: Vec<String>,
    pub creature: Option<CreatureReport>,
    pub details_open: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub item_hover: Vec<String>,
    #[serde(skip)]
    pub feature_hover: Option<FeatureHover>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct FeatureHover {
    pub title: String,
    pub description: String,
    pub mechanics: Vec<String>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CreatureReport {
    pub title: String,
    pub description: String,
    pub scene: String,
    pub behavior: String,
    pub resources: String,
    pub conditions: String,
    pub your_attack: String,
    pub their_attack: String,
    pub abilities: String,
    pub ability_details: String,
    pub heart: String,
    #[serde(default)]
    pub hover_resources: Vec<HoverResource>,
    #[serde(default)]
    pub hover_available: bool,
    #[serde(default)]
    pub bow_shot: String,
    #[serde(skip)]
    creature_card: Option<CreatureCard>,
}

/// The passive card has its own copy, separate from the detailed Inspector.
#[derive(Clone, Debug, PartialEq)]
struct CreatureCard {
    conditions: String,
    mechanics: Vec<String>,
    your_melee: String,
    enemy_melee: String,
    administrator: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct HoverResource {
    pub label: String,
    pub value: Option<f64>,
    pub maximum: Option<f64>,
    pub reference: f64,
    pub color: [u8; 3],
}
impl CreatureReport {
    fn report(self) -> Report {
        Report {
            hallucination: None,
            identity_known: false,
            title: self.title.clone(),
            scene: self.scene.clone(),
            lines: [
                self.description.clone(),
                self.behavior.clone(),
                self.resources.clone(),
                self.conditions.clone(),
                self.your_attack.clone(),
                self.their_attack.clone(),
                self.abilities.clone(),
                self.heart.clone(),
            ]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect(),
            creature: Some(self),
            details_open: false,
            item_hover: Vec::new(),
            feature_hover: None,
        }
    }
}
/// Only already visibility-filtered inspection belongs in the inspector footer.
/// Action notices never replace it; no additional world observation is performed.
pub fn footer_text<'a>(_notice: &str, report: Option<&'a Report>) -> &'a str {
    report.map_or("", |report| report.scene.as_str())
}
#[cfg(test)]
mod footer_tests {
    use super::*;
    #[test]
    fn inspect_footer_contains_only_observed_information() {
        let report = Report { scene: "Floor with a visible heart".into(), ..Default::default() };
        for notice in ["", "Select an enemy.", "Targeting cancelled.", "Save failed."] {
            assert_eq!(footer_text(notice, Some(&report)), report.scene);
            assert_eq!(footer_text(notice, None), "");
        }
    }
}
const ROOTS_CURRENT: &str = "Fungal roots cross the floor.";
const ROOTS_REMEMBERED: &str = "Fungal roots crossed the floor.";

/// Preserve the observed root sentence, even when it ends mixed tile prose.
/// O(L) for L bytes of detached text, including shifting a trailing suffix.
fn question_inspection_text(text: &mut String) {
    if let Some(roots) = [ROOTS_CURRENT, ROOTS_REMEMBERED].iter().find(|&&roots| text.ends_with(roots)) {
        let uncertain = text[..text.len() - roots.len()].trim_end();
        if !uncertain.is_empty() && !uncertain.ends_with('?') {
            text.insert(uncertain.len(), '?');
        }
    } else {
        crate::hallucination_ui::question(text);
    }
}

/// Detached observation uncertainty, never canonical log or inventory text.
fn question_report(r:&mut Report){
 if r.identity_known{return;}
 let q=question_inspection_text;q(&mut r.title);q(&mut r.scene);for line in &mut r.lines{q(line);}for line in &mut r.item_hover{q(line);}
 if let Some(c)=r.creature.as_mut(){for text in [&mut c.title,&mut c.description,&mut c.scene,&mut c.behavior,&mut c.resources,&mut c.conditions,&mut c.your_attack,&mut c.their_attack,&mut c.abilities,&mut c.ability_details,&mut c.heart,&mut c.bow_shot]{q(text);}}
}
pub fn apply_hallucination(r:&mut Report,phase:usize){if let Some(cache)=r.hallucination.clone(){if r.title==cache[phase].title{return;}let open=r.details_open;*r=cache[phase].clone();r.details_open=open;r.hallucination=Some(cache);}}
fn has(a: &Actor, id: &str) -> bool {
    a.abilities.iter().any(|s| s == id)
}
fn cond(a: &Actor, key: &str) -> f64 {
    engine::condition(a, key)
}
fn ability(a: &Actor, name: &str) -> bool {
    a.abilities.iter().any(|id| {
        progression::catalog()
            .iter()
            .any(|d| d.id == *id && d.name == name)
    })
}
fn active(a: &Actor, name: &str) -> bool {
    a.active.iter().any(|id| {
        progression::catalog()
            .iter()
            .any(|d| d.id == *id && d.name == name)
    })
}
fn owner<'a>(r: &'a Run, a: &'a Actor) -> &'a Actor {
    engine::actor(r, half_here::owner_id(r, a)).unwrap_or(a)
}
fn base_name(s: &str) -> &str {
    s.strip_prefix("Mercuria’s ")
        .or_else(|| s.strip_prefix("Mercuria's "))
        .unwrap_or(s)
}
#[derive(Deserialize)]
struct Definition {
    id: String,
    name: String,
    description: String,
    #[serde(rename = "ichorFamily")]
    ichor_family: bool,
    #[serde(rename = "heartOrder")]
    heart_order: Vec<String>,
}
#[derive(Deserialize)]
struct Special {
    name: String,
    description: String,
    zero: String,
}
#[derive(Deserialize)]
struct Copy {
    authored: Vec<Definition>,
    special: Vec<Special>,
    wendigo: Vec<String>,
}
fn copy() -> &'static Copy {
    static COPY: OnceLock<Copy> = OnceLock::new();
    COPY.get_or_init(|| {
        serde_json::from_str(include_str!("../assets/inspection-copy-v48.json"))
            .expect("frozen inspection copy")
    })
}
fn definition(a: &Actor) -> Option<&'static Definition> {
    let raw = corpse_core::revision50_creature_identity::legacy_name(base_name(a.creature_kind.as_ref().unwrap_or(&a.name)));
    let name = if matches!(raw, "vent-fungus" | "Vent Fungus") {
        "bastidion"
    } else {
        raw
    };
    copy()
        .authored
        .iter()
        .find(|d| d.id == name || d.name == name)
}
fn creature_title(r: &Run, a: &Actor) -> String {
    let name=creature_title_base(a);
    if corpse_core::borge::is_marked_target(r,a) {format!("{name} · Borge-marked")} else {name}
}
fn creature_title_base(a: &Actor) -> String {
    if corpse_core::dreamwalking::is_body(a) { return "Your sleeping body".into(); }
    if corpse_core::monster_vampire::flying(a) {
        return "Vampire Bat".into();
    }
    crate::display_names::present(&a.name).into_owned()
}
fn flavor(a: &Actor) -> String {
    if a.creature_kind.as_ref().is_some_and(|kind| kind=="ahvamitt") {
        return corpse_core::ahvamitt::DESCRIPTION.into();
    }
    if corpse_core::dreamwalking::is_nightmare(a) {
        return "A nightmare inhabiting the dream plane. It is always In mind, even when the waking world is out of sight.".into();
    }
    if corpse_core::dreamwalking::is_body(a) {
        return "Your sleeping body remains where you entered the dream. It shares your Health and Energy and is vulnerable to creatures in the waking world.".into();
    }
    match a.creature_kind.as_ref().map(String::as_str) {
        Some("eel")=>return corpse_core::new_creatures::EEL_INSPECTOR.into(),
        Some("shark")=>return corpse_core::new_creatures::SHARK_INSPECTOR.into(),
        Some(corpse_core::man_eating_plant::KIND) => return corpse_core::man_eating_plant::APPEARANCE.into(),
        Some("night-crawler")=>return corpse_core::new_creatures::NIGHT_HISTORY.into(),
        Some("skin-walker")=>return corpse_core::new_creatures::SKIN_HISTORY.into(),
        Some("saidribee-queen")=>return corpse_core::new_creatures::QUEEN_HISTORY.into(),
        _=>{}
    }
    let name = if half_here::is_clone(a) {
        "Half Here"
    } else {
        corpse_core::revision50_creature_identity::legacy_name(base_name(&a.name))
    };
    let mut text = if let Some(s) = copy().special.iter().find(|s| s.name == name) {
        if a.energy == 0. {
            s.zero.clone()
        } else {
            s.description.clone()
        }
    } else if let Some(d) = definition(a) {
        if d.id == "wendigo" {
            let level = a
                .conditions
                .get("monsterWendigoLevel")
                .copied()
                .unwrap_or(1.)
                .clamp(1., 5.);
            if level.fract() == 0. {
                copy().wendigo[level as usize - 1].clone()
            } else {
                d.description.clone()
            }
        } else {
            d.description.clone()
        }
    } else {
        "An unfamiliar creature.".into()
    };
    if a.born_from_birther.value_or(false) {
        text.push_str(" It is covered in placenta.")
    };
    text
}
fn gas_label(kind: &str) -> &str {
    match kind {
        "caustic" => "Caustic gas",
        "breather" => "Gasser gas",
        "paralysis" => "Paralysis gas",
        "confusion" => "Confusion gas",
        corpse_core::pollen::GAS => "Pollen",
        "bloodMist" => "Blood Mist",
        "hallucinogenic" => "Hallucinogenic gas",
        corpse_core::death_gas_rules::GAS => "Death Gas",
        "flammable" => "Flammable gas",
        corpse_core::environment::EVERDARK => "Everdark",
        "explosive" => "Explosive gas",
        "steam" => "Steam",
        "hydrogen" => "Hydrogen",
        _ => kind,
    }
}
fn gas_in_sentence(kind: &str) -> String {
    let label = gas_label(kind);
    if matches!(label, "Blood Mist" | "Death Gas" | "Everdark") { label.into() } else { label.to_lowercase() }
}
/// Every dynamic detail is sourced from the one observed snapshot.
// Presentation only: remembered terrain and later feature-title overrides remain intact.
fn terrain_report_title(name: String, current: bool) -> String {
    if current && matches!(name.as_str(),
        "Ice" | "Puddle" | "Hellfire" | "Bloody wall" | "Rock wall" | "Stone wall" | "Wall" | "Bare ground" | "Stone floor" | "Rock floor" | "Earthen floor" | "Sand" | "Soot" | "Ash" | "Grass" | "Tree" | "Deep water" | "Shallow water" | "Bloody water" | "Shallow bloody water" | "Chasm" | "Upstairs" | "Downstairs" | "Bottomless pit" | "Open door" | "Closed door" | "Grate" | "Bridge"
    ) { String::new() } else { name }
}
/// The lone caption can be replaced by the subject of the inspection;
/// hazards and other supplementary tile facts cannot.
struct TerrainCopy {
    name: String,
    lone: String,
    overlays: Vec<String>,
}
const FLESH_ENTRANCE_SCENE: &str = "The Flesh Entrance leads to the surface.";

impl TerrainCopy {
    fn lone_is_enduring(&self) -> bool {
        matches!(self.name.as_str(),"Ice"|"Puddle"|"Hellfire"|"Bottomless pit"|crate::observe::FLESH_ENTRANCE)
            || matches!(self.name.as_str(), "Incineration trap" | "Everdark trap" | "Death gas trap" | "Ground arms")
    }
    fn caption(&self, occupied: Option<&str>) -> String {
        let lone = if occupied.is_none() || self.lone_is_enduring() {Some(self.lone.as_str())}else{None};
        occupied.into_iter().chain(lone).chain(self.overlays.iter().map(String::as_str))
            .filter(|line| !line.is_empty()).collect::<Vec<_>>().join(" ")
    }
}
#[cfg(test)]
fn terrain_copy(f: &Floor, o: &vision::ObservedCell) -> (String, String) {
    let copy = terrain_copy_parts(f, o);
    let caption = copy.caption(None);
    (copy.name, caption)
}
fn bloody_water(o: &vision::ObservedCell) -> bool {
    matches!(o.tile.as_deref(), Some("water" | "shallow-water"))
        && o.hazards.as_ref().is_some_and(|h| h.water_blood.as_ref().is_some_and(|amount| *amount > 0.))
}
/// Immutable room finishes and known hazard surfaces are tile descriptions,
/// never biome labels. Mutable states are included only in direct observation.
fn rooms_surface(o: &vision::ObservedCell) -> Option<(&'static str, &'static str)> {
    Some(match o.tile.as_deref()? {
        "lava" => ("Lava", "molten lava"),
        "acid" => ("Acid", "caustic acid"),
        "brimstone" => match o.rooms_brimstone {
            Some(corpse_core::terrain_runtime::Brimstone::WindingDown) => ("Brimstone", "brimstone winding down"),
            Some(corpse_core::terrain_runtime::Brimstone::WindingUp) => ("Brimstone", "brimstone winding up"),
            Some(corpse_core::terrain_runtime::Brimstone::OnFire) => ("Brimstone", "brimstone on fire"),
            None => ("Brimstone", "brimstone"),
        },
        "mouth" => if o.rooms_mouth_closed == Some(true) {
            ("Ground mouth", "a closed mouth")
        } else { ("Ground mouth", "a ground mouth") },
        "teeth" => ("Ground teeth", "the ground teeth"),
        "brush" => ("Brush", "the brush"),
        "floor" if !o.snow => match o.rooms_first_terrain.as_deref()? {
            "chiseled stone" => ("Chiseled stone", "chiseled stone"),
            "rocky earth" => ("Rocky earth", "rocky earth"),
            "flesh" => ("Flesh", "flesh"),
            "uneven stone" => ("Uneven stone", "uneven stone"),
            "honeycomb" => ("Honeycomb", "honeycomb"),
            "Extradimensional Space" => ("Extradimensional space", "extradimensional space"),
            "contorted flesh" => ("Contorted flesh", "contorted flesh"),
            "stomach lining" => ("Stomach lining", "stomach lining"),
            "tongue" => ("Tongue", "a tongue"),
            "trap door" => ("Trap door", "a closed wooden trap door"),
            "tongue slide" => ("Tongue slide", "A tongue, impossible to grip, and angled harshly."),
            "gums" => ("Gums", "fleshy gums"),
            "otherworldly stone" => ("Otherworldly stone", "otherworldly stone"),
            "honey" => ("Honey", "honey"),
            _ => return None,
        },
        "wall" if o.rooms_first_material.as_deref()==Some(corpse_core::obsidian::MATERIAL) => {
            ("Obsidian wall", "an obsidian wall")
        },
        "wall" if !o.hazards.as_ref().is_some_and(|h| h.bloody_wall.value_or(false)) => {
            match o.rooms_first_material.as_deref()? {
                "Chiseled stone" => ("Chiseled stone wall", "a chiseled stone wall"),
                "Flesh" => ("Flesh wall", "a wall of flesh"),
                "Moss-covered wall" => ("Moss-covered wall", "a moss-covered wall"),
                "Honeycomb" => ("Honeycomb wall", "a honeycomb wall"),
                "Extradimensional wall" => ("Extradimensional wall", "an extradimensional wall"),
                "Ice wall" => ("Ice wall", "a wall of ice"),
                "Contorted flesh" => ("Contorted flesh wall", "a wall of contorted flesh"),
                "Stomach lining" => ("Stomach lining", "a wall of stomach lining"),
                "Otherworldly stone" | "Apollyonic stone" => ("Otherworldly stone wall", "a wall of otherworldly stone"),
                "Rock" => ("Rock wall", "a rock wall"),
                _ => return None,
            }
        }
        _ => return None,
    })
}
fn terrain_copy_parts(f: &Floor, o: &vision::ObservedCell) -> TerrainCopy {
    let mut details = Vec::new();
    let h = o.hazards.as_ref();
    let tile = o.tile.as_deref();
    if o.rooms_blizzard {
        details.push(if o.current { "A blizzard rages here." }
            else { "You remember a blizzard raging here." }.into());
    }
    let natural = f
        .generation
        .as_ref()
        .and_then(|g| g.natural_walls.as_ref())
        .map_or_else(
            || {
                o.substrate
                    .as_ref()
                    .map_or(f.domain != "Dungeon", |s| s != "tiled")
            },
            |v| v.contains(&(o.index as f64)),
        );
    let ichor = if o.current {
        h.is_some_and(|h| h.ichor.value_or(false))
    } else {
        f.remembered_ichor
            .as_ref()
            .and_then(|v| v.get(o.index))
            .copied()
            .unwrap_or(0.)
            != 0.
    };
    let bridge = o.bridge && o.door_open.is_none() && !o.grate && tile == Some("floor") && !ichor;
    let key = if tile.is_none() {
        ""
    } else if let Some(open) = o.door_open {
        match (open,o.rooms_first_material.as_deref()==Some(corpse_core::sphincters::MATERIAL)) {
            (true,true)=>"open-sphincter", (false,true)=>"closed-sphincter",
            (true,false)=>"open-door", (false,false)=>"closed-door",
        }
    } else if o.grate {
        "grate"
    } else if bridge {
        "bridge"
    } else if tile == Some("wall") {
        if h.is_some_and(|h| h.bloody_wall.value_or(false)) {
            "bloody-wall"
        } else if natural {
            "natural-wall"
        } else {
            "stone-wall"
        }
    } else if tile == Some("floor") {
        o.substrate.as_deref().unwrap_or("floor")
    } else {
        tile.unwrap()
    };
    let enduring_feature = o.hellfire && matches!(key, "up" | "down" | "chasm");
    let key = if o.shifting_pit { "shifting-pit" }
        else if o.entrance { "entrance" }
        else if enduring_feature { key }
        else if o.hellfire { "hellfire" } else if o.ice { "ice" } else if o.puddles { "puddle" } else { key };
    let tile_finish = if o.door_open.is_none() && !o.grate && !bridge && !o.ice && !o.puddles && !o.hellfire { rooms_surface(o) } else { None };
    let fixture = crate::observe::observed_floor_fixture(o);
    let (name, scene, memory) = if let Some((_, name, words, _)) = fixture { (name, words, "") }
    else if let Some((name, words)) = tile_finish { (name, words, words) } else { match key {
        "ice" => ("Ice", "Ice covers the ground.", "ice"),
        "puddle" => ("Puddle", "a puddle sits on the ground.", "a puddle"),
        "hellfire" => ("Hellfire", "Hellfire is fire that never stops burning.", "Hellfire"),
        "entrance" => (crate::observe::FLESH_ENTRANCE, FLESH_ENTRANCE_SCENE, "the Flesh Entrance"),
        "bloody-wall" => ("Bloody wall", "Blood coats the wall.", "a bloody wall"),
        "natural-wall" => (
            "Rock wall",
            "A wall of rough rock blocks the way.",
            "a wall of rough rock",
        ),
        "stone-wall" => (
            "Stone wall",
            "A wall of fitted stone blocks the way.",
            "a wall of fitted stone",
        ),
        "wall" => ("Wall", "A wall blocks the way.", "a wall blocking the way"),
        "speed-up" => ("Speed-up area", "Speed-up tiles form ordered linked space.", "Speed-up tiles"),
        "floor" => ("Bare ground", "Bare ground lies underfoot.", "bare ground"),
        "tiled" => (
            "Stone floor",
            "Worn stone tiles cover the floor.",
            "worn stone tiles",
        ),
        "rock" => (
            "Rock floor",
            "Bare rock lies underfoot.",
            "a floor of bare rock",
        ),
        "earth" => (
            "Earthen floor",
            "Packed earth forms the floor.",
            "a floor of packed earth",
        ),
        "sand" => (
            "Sand",
            "Pale sand covers the ground.",
            "pale sand covering the ground",
        ),
        "soot" => ("Soot", "Soot blackens the ground.", "soot-blackened ground"),
        "ash" => ("Ash", "Ash blankets the ground.", "ash covering the ground"),
        "grass" => (
            "Grass",
            "Grass grows across the ground.",
            "grass growing across the ground",
        ),
        "tree" => (
            "Tree",
            "A tree rises from the ground.",
            "a tree growing here",
        ),
        "water" if bloody_water(o) => ("Bloody water", "Bloody water fills this part of the dungeon.", "bloody water"),
        "shallow-water" if bloody_water(o) => ("Shallow bloody water", "Shallow bloody water covers the ground.", "shallow bloody water"),
        "water" => (
            "Deep water",
            "Deep water fills this part of the dungeon.",
            "deep water",
        ),
        "shallow-water" => (
            "Shallow water",
            "Shallow water covers the ground.",
            "shallow water covering the ground",
        ),
        "shifting-pit" => ("Shifting Pit", "A shifting pit opens here.", "a shifting pit"),
        "chasm" => (
            "Chasm",
            "The ground falls away into a chasm.",
            "a chasm opening here",
        ),
        "up" => ("Upstairs", "A stairway leads up.", "a stairway leading up"),
        "down" => (
            "Downstairs",
            "A stairway leads deeper into the dungeon.",
            "a stairway leading deeper into the dungeon",
        ),
        "pit" => (
            "Bottomless pit",
            "A bottomless pit opens before you. Jump in to win.",
            "the bottomless pit. Jump in to win",
        ),
        "open-sphincter" => ("Open sphincter","An open sphincter.","an open sphincter"),
        "closed-sphincter" => ("Closed sphincter","A closed sphincter.","a closed sphincter"),
        "open-door" => (
            "Open door",
            "A wooden door stands open.",
            "an open wooden door",
        ),
        "closed-door" => (
            "Closed door",
            "A closed wooden door bars the way.",
            "a closed wooden door",
        ),
        "grate" => (
            "Grate",
            "A metal grate covers the opening.",
            "a metal grate",
        ),
        "bridge" => (
            "Bridge",
            "A bridge crosses the gap.",
            "a bridge crossing the gap",
        ),
        _ => ("Unclear memory", "", ""),
    }};
    let scene = if o.current {
        if tile_finish.is_some() && fixture.is_none() { format!("{}.", upper_first(scene)) } else { scene.to_string() }
    } else if memory.is_empty() {
        "You have been here before, but cannot recall the ground.".into()
    } else {
        format!("You remember {memory}.")
    };
    if enduring_feature {
        details.push(if o.current { "Unextinguishable hellfire burns here." }
            else { "You remember hellfire burning here." }.into());
    }
    if tile.is_some() && o.flowers {
        details.push("Colorful flowers grow here.".into());
    }
    if tile.is_some() && o.puddles && (o.ice || o.hellfire) {
        details.push(if o.current { "a puddle sits on the ground." } else { "You remember a puddle." }.into());
    }
    if tile.is_some() && o.snow {
        details.push(
            if o.current {
                "A trail of snow lies here."
            } else {
                "A trail of snow lay here."
            }
            .into(),
        )
    }
    if let Some(h) = h {
        if tile == Some("water") && !h.ichor.value_or(false) {
            if let Some(code) = h.current.as_ref() {
                let names = [
                    "still",
                    "north",
                    "northeast",
                    "east",
                    "southeast",
                    "south",
                    "southwest",
                    "west",
                    "northwest",
                ];
                if code.fract() == 0. && (1. ..=8.).contains(code) {
                    details.push(format!(
                        "A current {} {}.",
                        if o.current { "flows" } else { "flowed" },
                        names[*code as usize]
                    ))
                }
            }
        }
        for (present, now, past) in [
            (
                h.blood.value_or(false),
                "There is blood on the floor.",
                "There was blood on the floor.",
            ),
            (
                h.slime.value_or(false),
                "Green slime coats the ground.",
                "Green slime coated the ground.",
            ),
            (
                h.mud.value_or(false),
                "Mud covers the ground.",
                "Mud covered the ground.",
            ),
            (
                h.roots.value_or(false),
                ROOTS_CURRENT,
                ROOTS_REMEMBERED,
            ),
            (
                h.ichor.value_or(false),
                "Mercuria’s ichor covers the ground.",
                "Mercuria’s ichor covered the ground.",
            ),
            (
                h.razorleaves.value_or(false),
                "Falling razorleaves fill the air.",
                "Falling razorleaves filled the air.",
            ),
        ] {
            if present {
                details.push(if o.current { now } else { past }.into())
            }
        }
        if h.bulwark.as_ref().is_some() {
            details.push(if o.current { "Bulwark of Mind wards this square." }
                else { "You remember a Bulwark of Mind here." }.into());
        }
        if !o.hellfire {
            let fire = h.fire.as_ref().map(String::as_str);
            let permanent = h.permanent_fire.value_or(false);
            if o.current && fire == Some("ichor") {
                details.push("The flame is ichor fire.".into());
            } else if o.current && permanent && observed_flame(o) == Some(TileFlame::Open) {
                details.push("The fire never burns out.".into());
            } else if !o.current && (permanent || fire.is_some_and(|s| s != "embers")) {
                let kind = if fire == Some("ichor") { "Ichor fire" }
                    else if permanent { "An undying fire" }
                    else { "Fire" };
                details.push(format!("{kind} burned here."));
            } else if fire == Some("embers") && observed_flame(o).is_none() {
                details.push(if o.current { "Spent embers remain here." }
                    else { "Spent embers remained here." }.into());
            }
        }
        if let Some(v) = h.vent.as_ref() {
            let gas = gas_label(&v.gas);
            details.push(if o.current { format!("{gas} vent.") }
                else { format!("You remember a {} vent.", gas_in_sentence(&v.gas)) });
        }
        if let Some(g) = h.gas.as_ref() {
            if !o.current {
                details.push(format!(
                    "{} hung in the air{}.", gas_label(&g.r#type),
                    if g.concentration == 0. { " in a lingering haze" } else { "" },
                ));
            } else if g.concentration == 0. {
                details.push("Only a lingering haze remains.".into());
            }
        }
        if !o.current {
            if let Some(feature) = h.feature.as_ref() {
                details.push(format!("You last saw {} here.", feature.name));
                if !feature_description_off_footer(&feature.name) {
                    details.push(feature.description.replace("Walk into the lever to open the ichor well.","The lever was ready to open the ichor well.").replace("An ancient tree. Apply a tree tap while adjacent to collect Veridian Sap.","A tree tap could draw Veridian Sap from it.").replace("has ","had ").replace("rises ","rose ").replace("waits ","stood "));
                }
            }
            if let Some(light) = h.light_source.as_ref() {
                details.push(
                    match light.as_str() {
                        "beacon" => "A magical beacon glowed here.",
                        "torch" => "A wall torch flickered here.",
                        _ => "A brazier burned here.",
                    }
                    .into(),
                );
            }
        }
    }
    let name = if !o.current {
        h.and_then(|h| h.feature.as_ref())
            .map(|f| f.name.clone())
            .unwrap_or(name.into())
    } else {
        name.into()
    };
    TerrainCopy { name, lone: scene, overlays: details }
}
fn scene_sleeping(a: &Actor) -> bool {
    !a.dead.value_or(false) && a.hp > 0. && ai::sleeping(a)
}

fn scene_subject(r: &Run, a: &Actor) -> String {
    let name = creature_title(r, a);
    if corpse_core::dreamwalking::is_body(a) {
        return "Your sleeping body".into();
    }
    if corpse_core::dreamwalking::is_nightmare(a) {
        return format!("A {}{name}", if scene_sleeping(a) { "sleeping " } else { "" });
    }
    if scene_sleeping(a) {
        for prefix in ["Mercuria’s ", "Mercuria's ", "Your ", "The "] {
            if let Some(rest) = name.strip_prefix(prefix) {
                return format!("{prefix}sleeping {rest}");
            }
        }
        if ["Ursa Minor", "Ursa Major", "Bastidion", "Half Here", "Mini-Me"].contains(&name.as_str()) {
            return format!("Sleeping {name}");
        }
        return format!("A sleeping {}", name.to_lowercase().replace("zillennia", "Zillennia"));
    }
    if name.starts_with("Mercuria’s ")
        || name.starts_with("Mercuria's ")
        || name.starts_with("Your ")
        || name.starts_with("The ")
        || ["Ursa Minor", "Ursa Major", "Bastidion"].contains(&name.as_str())
    {
        name.clone()
    } else if ["Half Here", "Mini-Me"].contains(&name.as_str()) {
        format!("Your {name}")
    } else {
        format!(
            "{} {}",
            if name
                .chars()
                .next()
                .is_some_and(|c| "aeiouAEIOU".contains(c))
            {
                "An"
            } else {
                "A"
            },
            name.to_lowercase().replace("zillennia", "Zillennia")
        )
    }
}
fn creature_scene(r: &Run, a: &Actor, o: Option<&vision::ObservedCell>) -> String {
    let subject = scene_subject(r, a);
    let dead = a.dead.value_or(false) || a.hp <= 0.;
    let Some(o) = o.filter(|o| o.current) else {
        return format!("{subject} {}.", if dead || scene_sleeping(a) || corpse_core::dreamwalking::is_body(a) { "lies still" } else { "is here" });
    };
    let h = o.hazards.as_ref();
    let has = |f: fn(&HazardSnapshot) -> &Field<bool>| h.is_some_and(|h| f(h).value_or(false));
    let ichor = has(|h| &h.ichor);
    let tile = o.tile.as_deref().unwrap_or("");
    let liquid = ichor || matches!(tile, "water" | "shallow-water");
    let terrain = if let Some(open)=o.door_open.filter(|_|o.rooms_first_material.as_deref()==Some(corpse_core::sphincters::MATERIAL)) {
        if open {"an open sphincter"} else {"a closed sphincter"}
    } else if o.door_open.is_some() {
        "the threshold"
    } else if o.grate {
        "the grate"
    } else if ichor {
        "ichor"
    } else if o.bridge && tile == "floor" {
        "a bridge"
    } else if has(|h| &h.slime) {
        "green slime"
    } else if has(|h| &h.mud) {
        "mud"
    } else if has(|h| &h.roots) {
        "fungal roots"
    } else if o.hellfire {
        "Hellfire"
    } else if o.ice {
        "ice"
    } else if o.puddles {
        "a puddle"
    } else if o.snow && matches!(tile, "floor" | "grass") {
        "snow"
    } else if tile == "floor" {
        match o.substrate.as_deref() {
            Some("tiled") => "stone tiles",
            Some("rock") => "the rock",
            Some("earth") => "the soil",
            Some("sand") => "sand",
            Some("soot") => "soot-covered ground",
            Some("ash") => "ash",
            _ => "the ground",
        }
    } else {
        match tile {
            "grass" => "grass",
            "wall" if has(|h| &h.bloody_wall) => "a bloody wall",
            "wall" => "a wall",
            "tree" => "a tree",
            "speed-up" => "the wrongspace",
            "water" if bloody_water(o) => "bloody water",
            "shallow-water" if bloody_water(o) => "shallow bloody water",
            "water" => "water",
            "shallow-water" => "shallow water",
            "chasm" => "a chasm",
            "up" | "down" => "the stairs",
            "pit" => "the bottomless pit",
            _ => "",
        }
    };
    if terrain.is_empty() {
        return format!("{subject} {}.", if dead || scene_sleeping(a) || corpse_core::dreamwalking::is_body(a) { "lies still" } else { "is here" });
    }
    if dead {
        let preposition = if liquid { "in" } else { "on" };
        format!("{subject} lies {preposition} {terrain}.")
    } else {
        scene_motion(r, a, o).describe(&subject, terrain)
    }
}
fn crate_has_aquatic(a: &Actor) -> bool {
    has(a, "enemy:beast:aquatic")
}
fn compact_condition(s: &statuses_ui::Status) -> String {
    let mut name = statuses_ui::display_name(&s.name).to_string();
    if let Some((stat, n)) = name.rsplit_once(' ') {
        if let Ok(n) = n.parse::<f64>() {
            let labels = match stat {
                "Defense" => Some(("Fortified", "More vulnerable")),
                "Accuracy" => Some(("Steadier aim", "Impaired aim")),
                "Dodge" => Some(("More evasive", "Less evasive")),
                "Damage Reduction" => Some(("Reinforced armor", "Weakened armor")),
                "Perception" => Some(("Keen senses", "Dulled senses")),
                "Stealth" => Some(("Better concealed", "More conspicuous")),
                "Max Energy" => Some(("Expanded Energy", "Reduced Energy")),
                "Max HP" => Some(("Bolstered Health", "Reduced Health")),
                _ => None,
            };
            if let Some((positive, negative)) = labels {
                name = if n > 0. { positive } else { negative }.into()
            }
        }
    }
    if let Some(d) = s.duration {
        format!("{name} ({}t)", crate::stat_presentation::whole_number(d))
    } else {
        name
    }
}
fn heart(r: &Run, a: &Actor) -> String {
    // The observed ground stack describes hearts around corpses. The reward
    // preview below is for a living creature, not the corpse's tile.
    if a.dead.value_or(false) || a.hp <= 0. {
        return String::new();
    }
    if a.heartless.value_or(false) {
        return "Heart: none".into();
    }
    let reward = if r.danger_hearts_birth.value_or(false) {
        corpse_core::inventory::dropped_heart(r, a, 0.)
    } else {
        corpse_core::inventory::heart_for_revision(a, 0., r.simulation_revision.value_or(29.))
    };
    let Ok(i) = reward else {
        return "Heart reward is not yet supported natively.".into();
    };
    let blessings = i.exp.value_or(0.);
    let mut parts = vec![format!(
        "{blessings} {}",
        if blessings == 1. {
            "blessing"
        } else {
            "blessings"
        }
    )];
    if let Some(b) = i.bonus.as_ref() {
        let mut values = stat_values(b);
        if let Some(d) = definition(a) {
            values.sort_by_key(|(key, _)| {
                d.heart_order.iter().position(|k| k.as_str() == *key).unwrap_or(usize::MAX)
            });
        }
        for (name, v) in values {
            if let Some(v) = v.as_ref().filter(|&&n| n != 0.) {
                let (name,v)=crate::stat_presentation::bonus(name,*v);
                parts.push(format!("{}{} {name}", if v >= 0. { "+" } else { "" }, crate::stat_presentation::whole_number(v)));
            }
        }
    }
    let energy = corpse_core::inventory::effective_heart_rewards(r, &i).energy;
    let energy = if r.danger_hearts_birth.value_or(false) {
        energy.to_string()
    } else {
        crate::stat_presentation::whole_number(energy)
    };
    parts.push(format!("{energy} Energy"));
    format!("Heart: {}", parts.join(" · "))
}
fn stat_values(b: &PartialStats) -> [(&str, &Field<f64>); 8] {
    [
        ("offense", &b.offense),
        ("defense", &b.defense),
        ("accuracy", &b.accuracy),
        ("dodge", &b.dodge),
        ("dr", &b.dr),
        ("perception", &b.perception),
        ("maxEnergy", &b.max_energy),
        ("maxHp", &b.max_hp),
    ]
}
/// Internal observed-actor formatter. Caller must already admit the actor by
/// perception. `tile` permission remains independent from actor observation.
fn creature(r: &Run, a: &Actor, tile: Option<&vision::ObservedCell>) -> CreatureReport {
    let shown=crate::creature_presentation::project(r,a);
    let view=shown.as_ref().map(|a|crate::creature_presentation::projected_run(r,a));
    let r=view.as_ref().unwrap_or(r);
    let a=shown.as_ref().unwrap_or(a);
    creature_presented(r,a,tile,shown.is_some())
}
fn creature_presented(r:&Run,a:&Actor,tile:Option<&vision::ObservedCell>, projected:bool)->CreatureReport {
    let (your, their) = attacks(r, a);
    let owner = owner(r, a);
    let stats = combat::effective_stats(r, owner);
    let title = creature_title(r, a);
    let mut behavior: String = if corpse_core::dreamwalking::is_nightmare(a) {
        "In mind".into()
    } else if corpse_core::dreamwalking::is_body(a) {
        "Sleeping".into()
    } else if a.dead.value_or(false) || a.hp <= 0. {
        "Dead".into()
    } else if ai::sleeping(a) {
        "Sleeping".into()
    } else {
        let mut c = a.state.chars();
        c.next().map_or(String::new(), |f| {
            f.to_uppercase().collect::<String>() + c.as_str()
        })
    };
    let feeding=crate::monster_status_ui::feeding_description(r,a,
        !projected && vision::directly_visible_actor(r,a),projected);
    if let Some(activity)=feeding.filter(|activity|*activity!="Feeding") {
        behavior.push_str(&format!(" · {activity}"));
    }
    let illumination = tile
        .filter(|o| o.current)
        .and_then(|o| o.illumination)
        .map_or("unknown".into(), |n| js_round(n).to_string());
    let (abilities, ability_details) = crate::creature_abilities_ui::describe(r, a);
    let mut statuses = statuses_ui::observe(r, a);
    if feeding == Some("Feeding") {
        statuses.push(statuses_ui::Status { name: "Feeding".into(), duration: None });
    }
    let creature_card = (r.simulation_revision.value_or(29.) >= 52.
        && a.id != r.player.id && !half_here::is_clone(a) && !corpse_core::dreamwalking::is_body(a))
        .then(|| {
            // Range changes accuracy, not per-hit damage. Report a hit forecast,
            // not a promise that the current sight line is unobstructed.
            let ranged = |base| {
                let low = strike_damage(r, a, &r.player, base, 0.75, 0., true);
                let high = strike_damage(r, a, &r.player, base, 1.25, 0., true);
                (low, high)
            };
            let conditions = statuses.iter().filter_map(|status| {
                let label = match status.name.as_str() {
                    "Ranged recovery" | "Charging moonbeam: next normal action" => return None,
                    "Slow: acts every other turn" => "Slow",
                    "Slowed: acts every other turn" => "Slowed",
                    "Lucky: next attack" => "Lucky",
                    "Unlucky: next attack" => "Unlucky",
                    "Distracted: next attack" => "Distracted",
                    "Stuck: next move escapes" => "Stuck",
                    _ => return Some(compact_condition(status)),
                };
                Some(status.duration.map_or_else(|| label.into(), |t| format!("{label} ({t}t)")))
            }).collect::<Vec<_>>().join(", ");
            let mechanics = crate::creature_abilities_ui::hover::describe(
                r, a, [their.strike.minimum, their.strike.maximum], ranged);
            CreatureCard {
                conditions, mechanics,
                your_melee: if corpse_core::ahvamitt::is_actor(a) { String::new() }
                    else { format_hover_melee(&your, true) },
                enemy_melee: if corpse_core::ahvamitt::is_actor(a) { String::new() }
                    else { format_hover_melee(&their, false) },
                administrator: corpse_core::finale::is_boss(a),
            }
        });
    CreatureReport {
        title,
        description: flavor(a),
        scene: creature_scene(r, a, tile),
        behavior: if corpse_core::dreamwalking::is_nightmare(a) { behavior }
            else if let Some(range)=crate::perception_ui::range_label(r,a) {
                let modifier=tile.and_then(|o|crate::perception_ui::tile_label(r,o)).map_or(String::new(),|s|format!(" · {s}"));
                format!("{behavior} · {range}{modifier}")
            }
            else { format!("{behavior} · Illumination {illumination}") },
        resources: {
            let mut text = format!("{}Health {}/{}",
                if owner.id != a.id { "Shared with you · " } else { "" },
                crate::stat_presentation::current_health(owner.hp), crate::stat_presentation::whole_number(owner.max_hp));
            if owner.id == r.player.id || crate::monster_status_ui::energy_capable_in(r, a) {
                text.push_str(&format!(" · Energy {}/{}", owner.energy.ceil(),
                    if ability(owner, "Boundless Hunger") { "∞".into() }
                    else { stats.max_energy.ceil().to_string() }));
            }
            text
        },
        conditions: statuses.iter().map(compact_condition).collect::<Vec<_>>().join(", "),
        your_attack: if !projected && corpse_core::ahvamitt::is_actor(a)
            && corpse_core::dreamwalking::same_plane(r, &r.player, a) {
            "Attack him to continue his game; he teleports away instead of taking ordinary attack damage.".into()
        } else { format_attack(&your, true) },
        their_attack: if !projected && corpse_core::ahvamitt::is_actor(a) {
            "Ahvamitt does not move or attack.".into()
        } else { format_attack(&their, false) },
        abilities,
        ability_details,
        heart: heart(r, a),
        hover_resources: hover_resources(r, a),
        hover_available: !a.dead.value_or(false),
        bow_shot: String::new(),
        creature_card,
    }
}
fn hover_resources(r: &Run, a: &Actor) -> Vec<HoverResource> {
    if half_here::is_clone(a) || corpse_core::dreamwalking::is_body(a) {
        return vec![HoverResource {
            label: "Shares your Health and Energy".into(),
            ..Default::default()
        }];
    }
    let maximum = combat::effective_stats(r, a).max_energy;
    let boundless = ability(a, "Boundless Hunger");
    let mut resources = vec![
        if has(a, "enemy:beast:sphinx") {
            HoverResource {
                label: "Health · Invulnerable".into(),
                ..Default::default()
            }
        } else {
            HoverResource {
                label: "Health".into(),
                value: Some(a.hp),
                maximum: Some(a.max_hp),
                reference: a.max_hp,
                color: [255, 48, 85],
            }
        },
    ];
    if a.id == r.player.id || crate::monster_status_ui::energy_capable_in(r, a) {
        resources.push(HoverResource {
            label: "Energy".into(),
            value: Some(a.energy),
            maximum: (!boundless).then_some(maximum),
            reference: if boundless { 100. } else { maximum },
            color: [36, 223, 255],
        });
    }
    resources
}
fn item_magic(i: &Item) -> bool {
    corpse_core::inventory::is_magical(i)
}
fn remembered_items<'a>(
    r: &'a Run,
    x: usize,
    y: usize,
    observation: &vision::TerrainObservation,
) -> Vec<(&'a Item, bool)> {
    let depth = r.depth.to_string();
    let width = observation.width;
    let mut ids = HashSet::new();
    let mut result = Vec::new();
    // Source deduplicates globally by identity, before filtering the chosen cell.
    if let Some(ground) = r.ground.get(&depth) {
        for g in ground.iter().filter(|g| crate::dream_ui::item_visible(r, &g.item)) {
            if observation
                .cells
                .get(g.y as usize * width + g.x as usize)
                .is_some_and(|o| o.current)
            {
                ids.insert(g.item.id.to_bits());
            }
        }
    }
    let sensitivity = half_here::origins(r)
        .iter()
        .any(|a| !a.dead.value_or(false) && cond(a, "magicSensitive") > 0.);
    if let Some(entries) = r.detected_items.as_ref().and_then(|m| m.get(&depth)) {
        for magical in [true, false] {
            for g in entries.iter().filter(|g| crate::dream_ui::item_visible(r, &g.item)) {
                if item_magic(&g.item) != magical {
                    continue;
                }
                if observation
                    .cells
                    .get(g.y as usize * width + g.x as usize)
                    .is_some_and(|o| !o.current)
                    && ids.insert(g.item.id.to_bits())
                    && g.x == x as f64
                    && g.y == y as f64
                {
                    result.push((&g.item, magical && sensitivity));
                }
            }
        }
    }
    if let Some(entries) = r.remembered_items.as_ref().and_then(|m| m.get(&depth)) {
        for g in entries.iter().filter(|g| crate::dream_ui::item_visible(r, &g.item)) {
            if observation
                .cells
                .get(g.y as usize * width + g.x as usize)
                .is_some_and(|o| !o.current)
                && ids.insert(g.item.id.to_bits())
                && g.x == x as f64
                && g.y == y as f64
            {
                result.push((&g.item, false));
            }
        }
    }
    result
}
/// O(ground entries + observed alias queries), O(matching items) references.
/// Caller must admit the observed cell before consulting live ground records.
fn observed_ground_at<'a>(r: &'a Run, observation: &vision::TerrainObservation, x: usize, y: usize) -> Vec<&'a corpse_core::GroundItem> {
    let Some(f) = r.floor() else { return Vec::new(); };
    if !observation.cells.get(y*f.width()+x).is_some_and(|o|o.current) { return Vec::new(); }
    let mate=crate::portal_ui::observed_item_mate(r,observation,y*f.width()+x);
    let aliases=crate::non_euclidean_ui::observed_item_aliases(r,observation,y*f.width()+x);
    r.ground.get(&r.depth.to_string()).into_iter().flat_map(|items|items.iter()).filter(|g|
        ((g.x==x as f64&&g.y==y as f64)
            ||mate.is_some_and(|m|g.x==(m%f.width())as f64&&g.y==(m/f.width())as f64)
            ||aliases.contains(&(g.y as usize*f.width()+g.x as usize)))
            &&crate::dream_ui::item_visible(r,&g.item)).collect()
}
/// The short scene names the entire known stack; existing detail paragraphs
/// retain specific behavior (vent timers, item effects, altar instructions).
struct TileFixture {
    phrase: String,
    supersedes_surface: bool,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum TileFlame { Brazier, Open }
impl TileFlame {
    fn phrase(self) -> &'static str {
        match self {
            Self::Brazier => "the brazier's roaring flame",
            Self::Open => "the roaring flame",
        }
    }
}
fn observed_flame(o: &vision::ObservedCell) -> Option<TileFlame> {
    if !o.current { return None; }
    let h = o.hazards.as_ref();
    if !o.hellfire && !h.is_some_and(|h| h.permanent_fire.value_or(false)
        || h.fire.as_ref().map(String::as_str).is_some_and(|kind| kind != "embers"))
    {
        return None;
    }
    // The core also uses its "brazier" fire kind for persistent fire without
    // a brazier fixture (e.g. Hellfire). Name the fixture only when observed.
    Some(if h.is_some_and(|h| h.light_source.as_ref().map(String::as_str) == Some("brazier")) {
        TileFlame::Brazier
    } else {
        TileFlame::Open
    })
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TileSpace { Ground, Portal, Wrongspace }
impl TileSpace {
    fn location(self) -> &'static str {
        match self {
            Self::Ground => "",
            Self::Portal => " in a portal",
            Self::Wrongspace => " on the wrongspace",
        }
    }
    fn creature_location(self, remote: bool) -> &'static str {
        match (self, remote) {
            (Self::Portal, true) => " from within a portal",
            (Self::Portal, false) => " while emerging from a portal",
            _ => self.location(),
        }
    }
    fn empty_scene(self) -> &'static str {
        match self {
            Self::Ground => "",
            Self::Portal => crate::portal_ui::INSPECTOR_SCENE,
            Self::Wrongspace => "This is the wrongspace.",
        }
    }
    fn remembered_scene(self) -> &'static str {
        match self {
            Self::Ground => "",
            Self::Portal => "You remember a portal here.",
            Self::Wrongspace => "You remember the wrongspace here.",
        }
    }
}

fn feature_description_off_footer(name: &str) -> bool {
    matches!(name, "Epidite" | "Borge sacrifice altar" | "Altar of the Phantasmii" | "Verdania" | "Veridian")
}

fn observed_feature_card(r: &Run, o: &vision::ObservedCell, width: usize) -> Option<FeatureHover> {
    if !o.current { return None; }
    let feature = o.hazards.as_ref()?.feature.as_ref()?;
    let (description, mechanics) = match feature.name.as_str() {
        "Epidite" => {
            let mut mechanics = Vec::new();
            if let Some(n) = crate::observe::observed_epidite_countdown(r, o, width) {
                let unit = if n == 1 { "turn" } else { "turns" };
                mechanics.push(format!("{n} {unit} until judgement."));
            }
            mechanics.push(format!("Every {} turns, it blesses exposed hearts and deals {} damage through damage reduction to creatures in sight.",
                corpse_core::epidite::PERIOD, corpse_core::epidite::DAMAGE));
            ("A tower of cleansing light. It cannot be destroyed.".into(), mechanics)
        }
        "Borge sacrifice altar" => {
            let mut mechanics = Vec::new();
            let description = if feature.description == "The Borge has accepted its one sacrifice." {
                feature.description.clone()
            } else {
                mechanics.push("Carry the marked heart and walk into the altar to offer it.".into());
                if corpse_core::borge::throw_offering_enabled(r) {
                    mechanics.push("Or throw the marked heart onto the altar. The Shard of the Borge will be left there.".into());
                }
                "The altar accepts only the exact heart marked by the Borge.".into()
            };
            (description, mechanics)
        }
        "Verdania" | "Veridian" => (feature.description.clone(), vec![]),
        _ => return None,
    };
    Some(FeatureHover { title: feature.name.clone(), description, mechanics })
}

struct TileStack<'a> {
    accompaniment: &'static str,
    fixtures: Vec<TileFixture>,
    named_feature: bool,
    local_items: Vec<String>,
    corpses: Vec<String>,
    space: TileSpace,
    gas: Option<&'a str>,
    flame: Option<TileFlame>,
    steam: bool,
}
fn article(name: &str) -> String {
    if name.starts_with("The ") || name.starts_with("the ") {
        return name.into();
    }
    let prefix=if name.chars().next().is_some_and(|c|"aeiouAEIOU".contains(c)) {"an"} else {"a"};
    format!("{prefix} {name}")
}
fn upper_first(s: &str) -> String {
    let mut chars=s.chars();
    chars.next().map_or_else(String::new,|c|format!("{}{}",c.to_uppercase(),chars.as_str()))
}
fn prose_list(parts: &[String]) -> String {
    match parts {
        [] => String::new(),
        [only] => only.clone(),
        [a,b] => format!("{a} and {b}"),
        _ => format!("{}, and {}",parts[..parts.len()-1].join(", "),parts.last().unwrap()),
    }
}
impl<'a> TileStack<'a> {
    fn new(r:&Run,o:&'a vision::ObservedCell,x:usize,y:usize,space:TileSpace,items:&[&corpse_core::GroundItem],actors:&[&Actor],phase:usize)->Self {
        let accompaniment=rooms_surface(o).map(|(_, phrase)| phrase).unwrap_or_else(|| match o.tile.as_deref() {
            Some("floor"|"speed-up") => match o.substrate.as_deref() {
                Some("tiled")=>"the stone tiles",Some("rock")=>"bare rock",Some("earth")=>"packed earth",
                Some("sand")=>"the sand",Some("ash")=>"the ash",Some("soot")=>"the soot",
                Some("wood")=>"wooden flooring",_=>"the ground",
            },
            Some("wall") if o.hazards.as_ref().is_some_and(|h| h.bloody_wall.value_or(false)) => "a bloody wall",
            Some("grass")=>"the grass",Some("wall")=>"a wall",Some("tree")=>"a tree",
            Some("water") if bloody_water(o) => "bloody water",
            Some("shallow-water") if bloody_water(o) => "shallow bloody water",
            Some("water")=>"deep water",Some("shallow-water")=>"shallow water",
            Some("chasm")=>"a chasm",Some("pit")=>"the bottomless pit",
            Some("up") if o.entrance => "the Flesh Entrance",
            Some("up")=>"an upward stairway",Some("down")=>"a downward stairway",_=>"",
        });
        let flame = observed_flame(o);
        let mut fixtures=Vec::new();
        let mut fixture=|phrase:String,supersedes_surface|fixtures.push(TileFixture{phrase,supersedes_surface});
        if let Some(h)=&o.hazards {
            if let Some(f)=h.feature.as_ref(){fixture(article(&f.name),false);}
            if h.vent.as_ref().is_some_and(|v|v.gas==corpse_core::environment::EVERDARK) {
                fixture("an Everdark vent".into(),false);
            }
            if let Some(source)=h.light_source.as_ref().filter(|_| flame != Some(TileFlame::Brazier)){fixture(match source.as_str(){
                "beacon"=>"a magical beacon","torch"=>"a wall torch",_=>"a brazier",
            }.into(),false);}
        }
        if o.entrance {fixture("the Flesh Entrance".into(),true);}
        if let Some(open)=o.door_open {
            let living=o.rooms_first_material.as_deref()==Some(corpse_core::sphincters::MATERIAL);
            fixture(match (open,living) {
                (true,true)=>"an open sphincter", (false,true)=>"a closed sphincter",
                (true,false)=>"an open door", (false,false)=>"a closed door",
            }.into(),true);
        }
        if o.grate {fixture("a grate".into(),true);}
        if o.bridge {fixture("a bridge".into(),true);}
        if o.rooms_waterfall!=0 {fixture("a waterfall".into(),false);}
        if rally_here(r, x, y) { fixture("a rally point".into(), false); }
        let local_items=items.iter().filter(|g|g.x==x as f64&&g.y==y as f64).map(|g|{
            let name=pack::ground_name(r,&g.item);
            article(&if g.item.kind=="heart" {name.to_lowercase()}else{name})
        }).collect();
        let corpses=actors.iter().filter(|a|a.x==x as f64&&a.y==y as f64&&(a.dead.value_or(false)||a.hp<=0.)).map(|a|{
            let shown=if crate::hallucination_ui::affects(r,a) {
                crate::creature_presentation::project_kind(r,a,crate::hallucination_ui::kind(r,a,phase))
            }else{crate::creature_presentation::project(r,a)};
            let name=creature_title_base(shown.as_ref().unwrap_or(a));
            format!("the corpse of {}", article(&name))
        }).collect();
        let gas = o.hazards.as_ref().and_then(|h| h.gas.as_ref()).map(|g| g.r#type.as_str());
        let named_feature = o.rooms_waterfall!=0 || o.hazards.as_ref().is_some_and(|h| h.feature.as_ref().is_some());
        Self{accompaniment,fixtures,named_feature,local_items,corpses,space,gas:gas.filter(|&g| g != "steam"),flame,steam:gas == Some("steam")}
    }
    fn placement(&self) -> String {
        let fixtures:Vec<_>=self.fixtures.iter().map(|f|f.phrase.clone()).collect();
        if self.space == TileSpace::Ground && fixtures.is_empty(){return self.accompaniment.into();}
        let result=prose_list(&fixtures);
        if self.space != TileSpace::Ground || self.accompaniment.is_empty()
            || self.fixtures.iter().any(|f|f.supersedes_surface) {
            result
        }else{
            format!("{result} {} {}",self.preposition(),self.accompaniment)
        }
    }
    fn preposition(&self)->&'static str {
        if self.accompaniment.contains("water") || matches!(self.accompaniment, "molten lava" | "caustic acid" | "honey" | "the brush") {"in"} else {"on"}
    }
    fn finish(&self, mut sentence: String) -> String {
        if self.steam {
            if sentence.is_empty() { return "Steam rises here.".into(); }
            if sentence.ends_with('.') { sentence.pop(); }
            sentence.push_str(" as steam rises.");
        }
        sentence
    }
    fn creature_atmosphere(&self) -> String {
        match (self.flame, self.gas) {
            (Some(f), Some(g)) => format!(" in {} amid the {}.", f.phrase(), gas_in_sentence(g)),
            (Some(f), None) => format!(" in {}.", f.phrase()),
            (None, Some(g)) => format!(" in the {}.", gas_in_sentence(g)),
            (None, None) => ".".into(),
        }
    }
    fn objects(&self) -> Option<String> {
        let place = self.placement();
        let items = &self.local_items;
        let corpses = &self.corpses;
        let ending = if place.is_empty() || (self.flame.is_some() && self.fixtures.is_empty()) {
            String::new()
        } else {
            let prep = if !self.fixtures.is_empty() { "atop" } else { self.preposition() };
            format!(" {prep} {place}")
        };
        let gas = self.gas;
        let location = self.space.location();
        let suffix = if self.flame.is_some() {
            format!("{}{location}.", self.creature_atmosphere().trim_end_matches('.'))
        } else {
            gas.map_or_else(|| format!("{location}."), |g| format!("{location} as {} floats above.", gas_in_sentence(g)))
        };
        if !items.is_empty() {
            let below = if corpses.is_empty() { String::new() } else { format!(" atop {}", prose_list(corpses)) };
            let verb = if items.len() == 1 { "lies" } else { "lie" };
            return Some(self.finish(format!("{} {verb}{below}{ending}{suffix}", upper_first(&prose_list(items)))));
        }
        if !corpses.is_empty() {
            let verb = if corpses.len() == 1 { "lies" } else { "lie" };
            return Some(self.finish(format!("{} {verb}{ending}{suffix}", upper_first(&prose_list(corpses)))));
        }
        if let Some(f) = self.flame {
            let main = match f {
                TileFlame::Brazier => "The brazier burns with roaring flame",
                TileFlame::Open if self.space != TileSpace::Ground => "A roaring fire rages",
                TileFlame::Open => "The roaring flame burns here",
            };
            let gas = gas.map_or_else(String::new, |g| format!(" amid the {}", gas_in_sentence(g)));
            let scene = self.finish(format!("{main}{location}{gas}."));
            if self.fixtures.is_empty() { return Some(scene); }
            let fixtures: Vec<_> = self.fixtures.iter().map(|f| f.phrase.clone()).collect();
            return Some(format!("{scene} {} {} here.", upper_first(&prose_list(&fixtures)),
                if fixtures.len() == 1 { "is" } else { "are" }));
        }
        if let Some(g) = gas {
            let name = gas_label(g);
            return Some(if self.space != TileSpace::Ground {
                if self.named_feature && !place.is_empty() { format!("{name} floats above {place}{location}.") }
                else { format!("{name} floats{location}.") }
            } else if place.is_empty() {
                format!("{name} floats here.")
            } else {
                format!("{name} floats above {place}.")
            });
        }
        if self.space != TileSpace::Ground {
            let scene = if self.steam {
                format!("Steam rises{location}.")
            } else {
                self.space.empty_scene().into()
            };
            return Some(if place.is_empty() { scene } else { format!("{scene} {} is here.", upper_first(&place)) });
        }
        if self.fixtures.len()==1 && self.fixtures[0].phrase=="a waterfall" {
            let line=if self.accompaniment.contains("chasm"){"A waterfall pours into the chasm."}
                else if self.accompaniment.to_ascii_lowercase().contains("wall"){"A waterfall flows from the wall."}
                else{"Water from a waterfall runs here."};
            return Some(self.finish(line.into()));
        }
        if self.named_feature && !place.is_empty() {
            let phrases: Vec<_> = self.fixtures.iter().map(|f| f.phrase.clone()).collect();
            let subject = upper_first(&prose_list(&phrases));
            let verb = if phrases.len() == 1 { "stands" } else { "stand" };
            let location = if self.accompaniment.is_empty() || self.fixtures.iter().any(|f| f.supersedes_surface) {
                "here".to_string()
            } else { format!("{} {}", self.preposition(), self.accompaniment) };
            return Some(self.finish(format!("{subject} {verb} {location}.")));
        }
        if !place.is_empty() && self.fixtures.iter().any(|f| f.phrase == "a rally point") {
            return Some(self.finish("A rally point is set here.".into()));
        }
        None
    }
    fn occupied(&self, subject: &str, motion: SceneMotion, default: &str) -> String {
        let below = if !self.local_items.is_empty() {
            let items = prose_list(&self.local_items);
            if self.corpses.is_empty() { items } else {
                format!("{items} atop {}", prose_list(&self.corpses))
            }
        } else {
            prose_list(&self.corpses)
        };
        let has_atmosphere = self.flame.is_some() || self.gas.is_some();
        let atmosphere = self.creature_atmosphere();
        if self.space != TileSpace::Ground {
            let verb = motion.verb_for(subject);
            let location = self.space.creature_location(false);
            let objects = if below.is_empty() { String::new() } else {
                let prep = if matches!(motion, SceneMotion::Lies) { "atop" } else { "over" };
                format!(" {prep} {below}")
            };
            let place = self.placement();
            let fixture = if place.is_empty() { String::new() } else { format!(" beside {place}") };
            return self.finish(format!("{subject} {verb}{objects}{fixture}{}{location}.", atmosphere.trim_end_matches('.')));
        }
        if let SceneMotion::Liquid { place, .. } = motion {
            let verb = motion.verb_for(subject);
            let mut scene = format!("{subject} {verb} {place}");
            if !below.is_empty() { scene.push_str(&format!(" over {below}")); }
            if !self.fixtures.is_empty() {
                let fixtures: Vec<_> = self.fixtures.iter().map(|f| f.phrase.clone()).collect();
                scene.push_str(&format!(" beside {}", prose_list(&fixtures)));
            }
            scene.push_str(&atmosphere);
            return self.finish(scene);
        }
        let place = self.placement();
        if has_atmosphere && matches!(motion, SceneMotion::Stands | SceneMotion::Flies) {
            let mut scene = format!("{subject} {}", motion.verb_for(subject));
            if !below.is_empty() {
                scene.push_str(&format!(" over {below}"));
                if !self.fixtures.is_empty() && !place.is_empty() {
                    scene.push_str(&format!(" on {place}"));
                }
            } else if !self.fixtures.is_empty() && !place.is_empty() {
                let prep = if matches!(motion, SceneMotion::Flies) { "over" } else { "on" };
                scene.push_str(&format!(" {prep} {place}"));
            }
            scene.push_str(&atmosphere);
            return self.finish(scene);
        }
        if !below.is_empty() {
            let positioning = if place.is_empty() { String::new() } else {
                format!(" {} {place}", if self.fixtures.is_empty() { self.preposition() } else { "on" })
            };
            return self.finish(match motion {
                SceneMotion::Lies => format!("{subject} {} atop {below}{positioning}{atmosphere}", motion.verb_for(subject)),
                SceneMotion::Grows if !place.is_empty() => {
                    format!("{subject} {} from {place} over {below}{atmosphere}", motion.verb_for(subject))
                }
                SceneMotion::GrowsOut => {
                    let place = if place.is_empty() { "the ground" } else { &place };
                    format!("{subject} {} out of {place} over {below}{atmosphere}", motion.verb_for(subject))
                }
                _ => format!("{subject} {} over {below}{positioning}{atmosphere}", motion.verb_for(subject)),
            });
        }
        let sentence = if matches!(motion, SceneMotion::GrowsOut) || (!self.fixtures.is_empty() && !place.is_empty()) {
            motion.describe(subject, &place)
        } else {
            default.into()
        };
        self.finish(if has_atmosphere {
            format!("{}{atmosphere}", sentence.trim_end_matches('.'))
        } else {
            sentence
        })
    }
}

#[derive(Clone, Copy)]
enum SceneMotion {
    Stands,
    Flies,
    Floats,
    Grows,
    GrowsOut,
    Lies,
    Liquid { verb: &'static str, place: &'static str },
}
impl SceneMotion {
    fn verb(self) -> &'static str {
        match self {
            Self::Stands => "stands",
            Self::Flies => "flies",
            Self::Floats => "floats",
            Self::Grows | Self::GrowsOut => "grows",
            Self::Lies => "lies",
            Self::Liquid { verb, .. } => verb,
        }
    }
    fn verb_for(self, subject: &str) -> &'static str {
        let verb = self.verb();
        if subject != "You" {
            return verb;
        }
        match verb {
            "flies" => "fly",
            "lies" => "lie",
            _ => verb.strip_suffix('s').unwrap_or(verb),
        }
    }
    fn describe(self, subject: &str, terrain: &str) -> String {
        let (preposition, place) = match self {
            Self::Stands => ("on", terrain),
            Self::Flies | Self::Floats => ("over", terrain),
            Self::Grows => ("from", terrain),
            Self::GrowsOut => ("out of", if terrain.is_empty() { "the ground" } else { terrain }),
            Self::Lies => ("atop", terrain),
            Self::Liquid { place, .. } => ("", place),
        };
        let verb = self.verb_for(subject);
        if preposition.is_empty() {
            return format!("{subject} {verb} {place}.");
        }
        if place.is_empty() {
            return if matches!(self, Self::Lies) {
                format!("{subject} {verb} here.")
            } else {
                let be = if subject == "You" { "are" } else { "is" };
                format!("{subject} {be} here.")
            };
        }
        let article = if matches!(self, Self::Lies) && !["the ", "a ", "an "].iter().any(|p| place.starts_with(p)) {
            "the "
        } else {
            ""
        };
        format!("{subject} {verb} {preposition} {article}{place}.")
    }
}

// The same observed state drives map, creature-card, and player wording.
// No movement or submersion behavior is inferred back into simulation.
fn scene_motion(r: &Run, a: &Actor, o: &vision::ObservedCell) -> SceneMotion {
    use SceneMotion::*;
    let basic = scene_motion_without_terrain(r, a);
    if !matches!(basic, Stands) { return basic; }
    let aquatic = crate_has_aquatic(a);
    if o.hazards.as_ref().is_some_and(|h| h.ichor.value_or(false)) {
        let swims = aquatic || definition(a).is_some_and(|d| d.ichor_family);
        return Liquid { verb: if swims { "swims" } else { "wades" }, place: "through ichor" };
    }
    match o.tile.as_deref() {
        Some("water") if aquatic && cond(a, "underwater") > 0. => {
            Liquid { verb: "lurks", place: if bloody_water(o) { "in the bloody water" } else { "in the deep water" } }
        }
        Some("water") => Liquid { verb: "swims", place: if bloody_water(o) { "through bloody water" } else { "through deep water" } },
        Some("shallow-water") => Liquid {
            verb: if aquatic { "swims" } else { "wades" },
            place: if bloody_water(o) { "through shallow bloody water" } else { "through shallow water" },
        },
        _ => Stands,
    }
}
fn append_scene(scene:&mut String,text:&str) {
    let text=text.trim();
    if !text.is_empty(){if !scene.is_empty(){scene.push(' ');}scene.push_str(text);}
}
fn rally_here(r: &Run, x: usize, y: usize) -> bool {
    r.rally.as_ref().is_some_and(|flag| flag.x == x as f64 && flag.y == y as f64)
}

// Compose only already-admitted occupants. The other plane never borrows
// a surface, hazard, portal, or other fixture from the observed plane.
fn dream_tile_scene(
    r: &Run, o: &vision::ObservedCell, x: usize, y: usize, space: TileSpace,
    ground: &[&corpse_core::GroundItem], observed: &[&Actor], phase: usize,
    primary: Option<&Actor>,
) -> String {
    use corpse_core::dreamwalking as dream;
    let mut parts = Vec::with_capacity(2);
    for plane in [true, false] {
        let terrain_known = !plane && !o.dream_plane && (o.current || o.remembered);
        let actors: Vec<_> = observed.iter().copied().filter(|a| dream::dream_actor(r, a) == plane).collect();
        let items: Vec<_> = ground.iter().copied().filter(|g| dream::dream_item(r, &g.item) == plane).collect();
        let player_here = r.player.x == x as f64 && r.player.y == y as f64 && dream::dream_actor(r, &r.player) == plane;
        if !terrain_known && actors.is_empty() && items.is_empty() && !player_here { continue; }
        let mut stack = TileStack::new(r, o, x, y, if terrain_known { space } else { TileSpace::Ground }, &items, &actors, phase);
        if !terrain_known || !o.current {
            stack.space = TileSpace::Ground;
            stack.accompaniment = "";
            stack.fixtures.clear();
            stack.named_feature = false;
            stack.gas = None;
            stack.flame = None;
            stack.steam = false;
        }
        let subjects = player_here.then_some(&r.player).into_iter().chain(actors.iter().copied())
            .filter(|a| !a.dead.value_or(false) && a.hp > 0.);
        let mut scene = String::new();
        let mut used_objects = false;
        for actor in subjects {
            let projected = if primary.is_some_and(|p| p.id == actor.id) { None }
                else if crate::hallucination_ui::affects(r, actor) {
                    crate::creature_presentation::project_kind(r, actor, crate::hallucination_ui::kind(r, actor, phase))
                } else { crate::creature_presentation::project(r, actor) };
            let shown = primary.filter(|p| p.id == actor.id).or(projected.as_ref()).unwrap_or(actor);
            let subject = if actor.id == r.player.id { "You".into() } else { scene_subject(r, shown) };
            let local = actor.x == x as f64 && actor.y == y as f64;
            let motion = if terrain_known && o.current && local { scene_motion(r, shown, o) }
                else { scene_motion_without_terrain(r, shown) };
            let line = if local {
                used_objects = true;
                let fallback = if plane {
                    format!("{subject} {}.", motion.verb_for(&subject))
                } else if stack.accompaniment.is_empty() && matches!(motion, SceneMotion::Lies) {
                    format!("{subject} {} atop the ground.", motion.verb_for(&subject))
                } else if stack.accompaniment.is_empty() {
                    format!("{subject} {} here.", motion.verb_for(&subject))
                } else { motion.describe(&subject, stack.accompaniment) };
                stack.occupied(&subject, motion, &fallback)
            } else {
                format!("{subject} {}{}.", motion.verb_for(&subject), stack.space.creature_location(true))
            };
            let (line, _) = if local && terrain_known && o.current {
                wall_feeding_line(r, actor, shown, &subject, line)
            } else { (line, false) };
            append_scene(&mut scene, &line);
        }
        if !used_objects {
            let objects = if terrain_known && !o.current && space != TileSpace::Ground {
                Some(space.remembered_scene().into())
            } else { stack.objects() };
            if let Some(objects) = objects { append_scene(&mut scene, &objects); }
        }
        if terrain_known {
            if let Some(floor) = dream::floor_in_plane(r, plane) {
                let copy = terrain_copy_parts(floor, o);
                if scene.is_empty() || copy.lone_is_enduring() {
                    append_scene(&mut scene, &copy.lone);
                } else if !o.current && space != TileSpace::Ground && used_objects {
                    append_scene(&mut scene, space.remembered_scene());
                }
                for overlay in &copy.overlays { append_scene(&mut scene, overlay); }
                if o.current { append_visible_features(&mut scene, o); }
            }
        }
        for item in items.into_iter().filter(|g| g.x != x as f64 || g.y != y as f64) {
            append_scene(&mut scene, &format!("{} lies{}.", upper_first(&article(&pack::ground_name(r, &item.item))), stack.space.location()));
        }
        if !scene.is_empty() {
            let prefix = if plane { "In the dream world" } else { "In reality" };
            let proper_name = ["Mercuria", "Ursa ", "Bastidion", "Blood Mist", "Death Gas", "Hellfire"]
                .iter().any(|name| scene.starts_with(name));
            let line = if proper_name { scene } else {
                let mut chars = scene.chars();
                let first = chars.next().unwrap();
                format!("{}{}", first.to_lowercase(), chars.as_str())
            };
            parts.push(format!("{prefix}, {line}"));
        }
    }
    parts.join(" ")
}

fn scene_motion_without_terrain(r: &Run, a: &Actor) -> SceneMotion {
    if corpse_core::dreamwalking::is_body(a) || scene_sleeping(a) { SceneMotion::Lies }
    else if corpse_core::dreamwalking::is_nightmare(a) { SceneMotion::Floats }
    else if travel::flying(r, a) { SceneMotion::Flies }
    else if corpse_core::man_eating_plant::is(a) { SceneMotion::GrowsOut }
    else if has(a, "enemy:beast:rooted") { SceneMotion::Grows }
    else { SceneMotion::Stands }
}
/// Reuse the same direct-sight and disguise gates as the roster's Feeding mark.
fn wall_feeding_line(r: &Run, a: &Actor, shown: &Actor, subject: &str, line: String) -> (String, bool) {
    if !std::ptr::eq(a, shown) || scene_sleeping(a)
        || corpse_core::creature_feeding::description(r, a) != Some("Eating")
        || !vision::directly_visible_actor(r, a)
    {
        return (line, false);
    }
    let Some(posture) = line.strip_prefix(subject).and_then(|rest| rest.strip_prefix(' ')) else {
        return (line, false);
    };
    (format!("{subject} licks the bloody wall as it {posture}"), true)
}
fn append_visible_features(scene:&mut String,o:&vision::ObservedCell) {
    if let Some(h)=o.hazards.as_ref(){
        if let Some(feature)=h.feature.as_ref().filter(|f| !feature_description_off_footer(&f.name)) {
            append_scene(scene,&feature.description);
        }
        if let Some(source)=h.light_source.as_ref().filter(|_| observed_flame(o) != Some(TileFlame::Brazier)){append_scene(scene,match source.as_str(){
            "beacon"=>"A magical beacon glows here.","torch"=>"A wall torch flickers here.",_=>"A brazier is here.",
        });}
    }
}
pub fn hover_available(report: &Report) -> bool {
    report.feature_hover.is_some() || !report.item_hover.is_empty()
        || report.creature.as_ref().is_some_and(|c|c.hover_available)
}
pub fn observe_tile(r: &Run, x: usize, y: usize) -> Report {
    let mut report=observe_tile_inner(r,x,y,None);
    if crate::hallucination_ui::active(r){question_report(&mut report);}
    report
}
/// Reuse only terrain observed from this exact unchanged world's dream projection.
/// Dimensions are checked defensively; freshness belongs to the caller, not tick.
pub fn observe_tile_with_terrain(r: &Run, x: usize, y: usize, terrain: &vision::TerrainObservation) -> Report {
    let mut report=observe_tile_inner(r,x,y,Some(terrain));
    if crate::hallucination_ui::active(r){question_report(&mut report);}
    report
}
fn observe_tile_inner(r: &Run, x: usize, y: usize, terrain: Option<&vision::TerrainObservation>) -> Report {
    let _timing = corpse_core::timing::span("desktop.inspect");
    let dream_view = crate::dream_ui::observation_run(r);
    let r = dream_view.as_ref();
    let unknown = Report::default;
    let Some(f) = r.floor() else { return unknown() };
    if x >= f.width() || y >= f.height() {
        return unknown();
    }
    let owned;
    let observation = match terrain.filter(|o| o.width == f.width() && o.height == f.height() && o.cells.len() == f.tiles.len()) {
        Some(o) => o,
        None => { owned = vision::observe_terrain(r); let Some(o) = owned.as_ref() else { return unknown(); }; o }
    };
    let o = &observation.cells[y * f.width() + x];
    if let Some(landmark) = crate::apollyon_ui::known(f,o) {
        use crate::apollyon_ui::Kind;
        let description = match landmark {
            Kind::Portal => corpse_core::apollyon_features::PORTAL_DESCRIPTION,
            Kind::Effigy => "An effigy of the Flesh.",
            Kind::Altar if o.current && observed_ground_at(r,observation,x,y).iter().any(|g|
                corpse_core::apollyon::is_pearl(&g.item))
                => "The Pearl of the Flesh sits on this altar.",
            Kind::Altar => "A stone altar stands in front of the effigy.",
        };
        return Report { title: landmark.name().into(), scene: description.into(),
            lines: vec![description.into()], ..Report::default() };
    }
    let inspect_terrain = !o.dream_plane;
    let feature_hover = inspect_terrain.then(|| observed_feature_card(r, o, f.width())).flatten();
    let portal_name = inspect_terrain.then(|| crate::portal_ui::known_name(r, o)).flatten();
    let pocket = inspect_terrain.then(|| crate::non_euclidean_ui::description(r, observation, x, y)).flatten();
    let space = if portal_name.is_some() { TileSpace::Portal }
        else if pocket.is_some() || (inspect_terrain && (o.current || o.remembered) && o.tile.as_deref() == Some("speed-up")) { TileSpace::Wrongspace }
        else { TileSpace::Ground };
    let portal_alias = crate::portal_ui::observed_alias_with_terrain(r, x, y, observation);
    let pocket_alias = crate::non_euclidean_ui::observed_alias_with_terrain(r, x, y, observation);
    let alias = portal_alias.or(pocket_alias);
    let ground=observed_ground_at(r,observation,x,y);
    let observed: Vec<_> = r
        .actors_at(r.depth)
        .iter()
        .filter(|a| ((a.x == x as f64 && a.y == y as f64) || alias.is_some_and(|other| a.id == other.id)) && vision::visible_actor(r, a))
        .collect();
    let local = |a: &Actor| a.x == x as f64 && a.y == y as f64;
    let mate = crate::portal_ui::observed_item_mate(r, observation, o.index);
    let remote_item_line = |g: &corpse_core::GroundItem| {
        let linked_space = if mate == Some(g.y as usize * f.width() + g.x as usize) {
            TileSpace::Portal
        } else { TileSpace::Wrongspace };
        let item = pack::ground_name(r, &g.item);
        format!("{} lies{}.", upper_first(&article(&item)), linked_space.location())
    };
    if let Some(a) = observed.iter().copied()
        .min_by_key(|a| (a.dead.value_or(false), !local(a), !corpse_core::dreamwalking::is_nightmare(a)))
    {
        let decorate=|mut detail:CreatureReport,shown:&Actor,phase:usize| {
        let mut stacked=false;
        let dream_split = corpse_core::dreamwalking::dream_view(r);
        if dream_split {
            detail.scene = dream_tile_scene(r, o, x, y, space, &ground, &observed, phase, Some(shown));
            stacked = !detail.scene.is_empty();
        } else if o.current {
            let stack=TileStack::new(r,o,x,y,space,&ground,&observed,phase);
            let copy=terrain_copy_parts(f,o);
            let dead=a.dead.value_or(false)||a.hp<=0.;
            if !local(a) {
                let at = a.y as usize * observation.width + a.x as usize;
                let remote = observation.cells.get(at).filter(|cell| cell.current);
                let verb = if dead { "lies" } else {
                    remote.map_or_else(|| scene_motion_without_terrain(r, shown).verb(),
                        |cell| scene_motion(r, shown, cell).verb())
                };
                let location = if dead { space.location() } else { space.creature_location(true) };
                detail.scene = format!("{} {verb}{location}.", scene_subject(r, shown));
                if stack.named_feature || !stack.local_items.is_empty() || !stack.corpses.is_empty() || stack.flame.is_some() || stack.gas.is_some() || stack.steam {
                    if let Some(objects) = stack.objects() { append_scene(&mut detail.scene, &objects); }
                }
                stacked = true;
            } else if dead {
                if let Some(objects) = stack.objects() { detail.scene = objects; stacked = true; }
            } else {
                let subject = scene_subject(r, shown);
                let line = stack.occupied(&subject, scene_motion(r, shown, o), &detail.scene);
                let (line, licking) = wall_feeding_line(r, a, shown, &subject, line);
                detail.scene = line;
                stacked=licking||scene_sleeping(a)||!stack.local_items.is_empty()||!stack.corpses.is_empty()||!stack.fixtures.is_empty()||stack.gas.is_some()||stack.flame.is_some()||stack.steam;
            }
            if r.player.x==x as f64 && r.player.y==y as f64 && corpse_core::dreamwalking::same_plane(r,&r.player,a) {
                append_scene(&mut detail.scene,"You are here too.");
            }
            if copy.lone_is_enduring() {
                append_scene(&mut detail.scene,&copy.lone);
                stacked=true;
            }
            for overlay in &copy.overlays {append_scene(&mut detail.scene,overlay);}
            stacked|=!copy.overlays.is_empty();
            append_visible_features(&mut detail.scene,o);
        } else if space != TileSpace::Ground {
            append_scene(&mut detail.scene, space.remembered_scene());
        }
        if !dream_split {
            for other in observed.iter().copied().filter(|other| other.id!=a.id
                && other.x==x as f64 && other.y==y as f64 && !other.dead.value_or(false) && other.hp>0.
                && corpse_core::dreamwalking::dream_actor(r,other)==corpse_core::dreamwalking::dream_actor(r,a)) {
                let shown=if crate::hallucination_ui::affects(r,other) {
                    crate::creature_presentation::project_kind(r,other,crate::hallucination_ui::kind(r,other,phase))
                } else {crate::creature_presentation::project(r,other)};
                let shown = shown.as_ref().unwrap_or(other);
                let line = if o.current { creature_scene(r, shown, Some(o)) }
                    else { format!("{} {} here too.", scene_subject(r, shown), scene_motion_without_terrain(r, shown).verb()) };
                let (line, _) = if o.current { wall_feeding_line(r, other, shown, &scene_subject(r, shown), line) }
                    else { (line, false) };
                append_scene(&mut detail.scene, &line);
            }
        }
        let has_stack = corpse_core::dreamwalking::is_body(a) || space != TileSpace::Ground || stacked || !ground.is_empty()
            || observed.len()>1 || alias.is_some() || (r.player.x==x as f64&&r.player.y==y as f64)
            || pocket.is_some();
        if has_stack {detail.description=format!("{}\n{}",detail.scene,detail.description);}
        for g in &ground {
            if g.x!=x as f64 || g.y!=y as f64 {
                let text = remote_item_line(g);
                if !dream_split {
                    append_scene(&mut detail.scene, &text);
                    detail.description.push_str(&format!("\n{text}"));
                }
            }
            if corpse_core::revision50::enabled(r) {
                detail.description.push_str(&format!("\n{}",pack::ground_description(r,&g.item)));
            }
        }
        if let Some(text) = &pocket { detail.description.push_str(&format!("\n{text}")); }
        let mut report = detail.report();
        report.feature_hover = feature_hover.clone();
        report
        };
        if crate::hallucination_ui::affects(r,a) {
            // One detached scratch Run, one admitted terrain observation; no Run retained.
            let mut scratch=r.clone();
            let variants=std::array::from_fn(|phase| {
                let shown=crate::creature_presentation::project_kind(r,a,crate::hallucination_ui::kind(r,a,phase)).unwrap();
                if let Some(slot)=scratch.actors_at_mut(r.depth).iter_mut().find(|v|v.id==a.id){*slot=shown.clone();}
                let mut report=decorate(creature_presented(&scratch,&shown,inspect_terrain.then_some(o),true),&shown,phase);
                question_report(&mut report);report
            });
            let mut report=variants[0].clone();report.hallucination=Some(std::sync::Arc::new(variants));return report;
        }
        let projected=crate::creature_presentation::project(r,a);
        let mut report=decorate(creature(r,a,inspect_terrain.then_some(o)),projected.as_ref().unwrap_or(a),0);
        report.identity_known=corpse_core::actor_presentation::identity_known(r,a);
        return report;
    }
    // Observe stone only where the terrain snapshot confirms current optical
    // sight. No synthetic actors enter the world's scheduling or target scans.
    if o.direct && o.current && !o.dream_plane {
        if let Some(hp)=corpse_core::river_on_stone::wall_health(r,f,o.index) {
            let max=corpse_core::river_on_stone::HP as f64;
            let min=corpse_core::river_on_stone::attack_damage(r,&r.player,0.75);
            let high=corpse_core::river_on_stone::attack_damage(r,&r.player,1.25);
            let damage=if min==high {format!("{min:.0} HP/hit.")}
                else {format!("{min:.0}–{high:.0} HP/hit.")};
            let card=CreatureReport {
                title: "Wall".into(), description: "A wall.".into(), scene: "A wall.".into(),
                resources: format!("Health {hp} / {max:.0}"),
                hover_available: true, your_attack: format!("Your melee · {damage}"),
                hover_resources: vec![HoverResource {
                    label:"Health".into(), value:Some(hp as f64), maximum:Some(max),
                    reference:max, color:[255,48,85],
                }],
                creature_card:Some(CreatureCard {
                    conditions:String::new(), mechanics:Vec::new(),
                    your_melee:damage, enemy_melee:String::new(), administrator:false,
                }),
                ..Default::default()
            };
            let mut report=card.report();
            report.identity_known=true;
            return report;
        }
    }
    let mut report = unknown();
    if o.current || (o.remembered && inspect_terrain) {
        let mut copy = if inspect_terrain { terrain_copy_parts(f, o) } else {
            TerrainCopy { name: String::new(), lone: String::new(), overlays: vec![] }
        };
        let player = o.current && r.player.x == x as f64 && r.player.y == y as f64;
        let occupied = if o.current && inspect_terrain {
            let stack=TileStack::new(r,o,x,y,space,&ground,&[],0);
            if player {
                let motion = scene_motion(r, &r.player, o);
                let fallback = motion.describe("You", stack.accompaniment);
                Some(stack.occupied("You",motion,&fallback))
            } else {
                let objects = if !ground.is_empty() && stack.local_items.is_empty()
                    && stack.gas.is_none() && stack.flame.is_none() && !stack.steam
                    && stack.fixtures.is_empty() && space != TileSpace::Ground
                {
                    Some(String::new())
                } else { stack.objects() };
                if objects.is_none() && stack.steam {
                    copy.lone = stack.finish(copy.lone);
                }
                objects
            }
        } else if space != TileSpace::Ground { Some(space.remembered_scene().into()) } else { None };
        let text=copy.caption(occupied.as_deref());
        report = Report {
            title: terrain_report_title(copy.name.clone(), o.current),
            scene: text.clone(),
            lines: if text.is_empty() { vec![] } else { vec![text] },
            ..Default::default()
        };
        if let Some(name) = &portal_name { report.title = name.clone(); }
        else if space == TileSpace::Wrongspace { report.title = "Wrongspace".into(); }
        if let Some(text) = &pocket { report.lines.push(text.clone()); }
        if o.current {
            if let Some(h) = o.hazards.as_ref().filter(|_| inspect_terrain) {
                if let Some(feature) = h.feature.as_ref() {
                    report.title = feature.name.clone();
                    if !feature_description_off_footer(&feature.name) {
                        report.lines.push(feature.description.clone());
                        append_scene(&mut report.scene, &feature.description);
                    }
                }
                if let Some(source) = h.light_source.as_ref() {
                    let (name, text) = if source == "beacon" {
                        ("Magical beacon", "A magical beacon glows here.")
                    } else if o.tile.as_deref() == Some("wall") {
                        ("Wall torch", "A torch set into the wall flickers yellow.")
                    } else {
                        ("Brazier", "A brazier is here.")
                    };
                    report.title = name.into();
                    if observed_flame(o) != Some(TileFlame::Brazier) {
                        report.lines.push(text.into());
                        append_scene(&mut report.scene, text);
                    }
                }
            }
            if let Some(label) = inspect_terrain.then(|| crate::perception_ui::tile_label(r,o)).flatten() { report.lines.push(label); }
            if player && inspect_terrain && !corpse_core::revision51_perception::enabled(r) {
                report.lines.push(format!(
                    "Illumination {}.",
                    js_round(o.illumination.unwrap_or(0.))
                ));
            }
            for g in &ground {
                let description=pack::ground_description(r,&g.item);
                if corpse_core::revision50::enabled(r) {report.item_hover.push(description.clone());}
                if inspect_terrain && (g.x!=x as f64 || g.y!=y as f64) {
                    let text = remote_item_line(g);
                    append_scene(&mut report.scene,&text);
                    report.lines.push(text);
                }
                report.lines.push(description);
            }
            if player {
                report.title = "You".into();
                report.lines.push(format!(
                    "Health {:.0}/{} · Energy {}",
                    crate::stat_presentation::current_health(r.player.hp), r.player.max_hp, r.player.energy
                ));
                let statuses = statuses_ui::observe(r, &r.player)
                    .iter()
                    .map(|s| {
                        format!(
                            "{}: {}",
                            statuses_ui::display_name(&s.name),
                            s.duration
                                .map_or("ongoing".into(), |d| format!("{d} turns"))
                        )
                    })
                    .collect::<Vec<_>>()
                    .join(" · ");
                if !statuses.is_empty() {
                    report.lines.push(statuses);
                }
                if let Some(g) = o.hazards.as_ref().filter(|_| inspect_terrain).and_then(|h| h.gas.as_ref()) {
                    report.lines.push(gas_exposure(r, &r.player, g));
                }
            }
            if inspect_terrain && ability(&r.player, "Ascend")
                && r.depth > 1.
                && r.floors
                    .iter()
                    .find(|f| f.depth == r.depth - 1.)
                    .is_some_and(|f| {
                        x < f.width() && y < f.height() && f.tiles[y * f.width() + x] == "chasm"
                    })
            {
                report.lines.push("Chasm above; Ascend here.".into());
            }
        }
    }
    if corpse_core::dreamwalking::dream_view(r) && (o.current || o.remembered) {
        let scene = dream_tile_scene(r, o, x, y, space, &ground, &observed, 0, None);
        if inspect_terrain {
            if let Some(first) = report.lines.first_mut() { first.clone_from(&scene); }
        } else if !scene.is_empty() {
            report.lines.insert(0, scene.clone());
        }
        report.scene = scene;
    } else if o.remembered && !o.current && rally_here(r, x, y) {
        append_scene(&mut report.scene, "A rally point is set here.");
        report.lines.push("A rally point is set here.".into());
    }
    if !o.current {
        let items = remembered_items(r, x, y, &observation);
        if !items.is_empty() {
            let ground = if o.remembered && space == TileSpace::Ground { report.lines.clone() } else { vec![] };
            report.title = "Items".into();
            report.scene = items.iter().map(|(item, magical)| {
                let name = pack::ground_name(r, item);
                let location = space.location();
                if *magical && location.is_empty() { format!("{name}.") }
                else if *magical { format!("{} lies{location}.", upper_first(&article(&name))) }
                else if location.is_empty() { format!("You remember {name} here.") }
                else { format!("You remember {name}{location}.") }
            }).collect::<Vec<_>>().join(" ");
            if items.iter().all(|(_, magical)| !*magical) { report.title = "Remembered items".into(); }
            report.lines = vec![report.scene.clone()];
            if corpse_core::revision50::enabled(r) && report.title == "Remembered items" {
                report.item_hover.push("You last saw these items here; they may have moved.".into());
            }
            for (i, _) in items {
                let description=pack::ground_description(r,i);
                if corpse_core::revision50::enabled(r) { report.item_hover.push(description.clone()); }
                report.lines.push(description);
            }
            if report.title == "Remembered items" {
                for text in &ground {append_scene(&mut report.scene,text);}
            }
            report.lines.extend(ground);
        }
    }
    report.feature_hover = feature_hover;
    report
}
/// Bow targeting enriches an already-observed creature report only. No hidden
/// collision query participates: source bow hitChance ignores pathClear, while
/// the separately gated UI trace supplies obstruction/unknown prose.
pub fn observe_bow_tile(r: &Run, x: usize, y: usize, bow_id: f64) -> Report {
    observe_bow_tile_inner(r,x,y,bow_id,None)
}
/// Only the initial inspection terrain is reused; bow identity/trace logic is unchanged.
/// The supplied terrain must describe this exact unchanged world's dream projection.
pub fn observe_bow_tile_with_terrain(r: &Run, x: usize, y: usize, bow_id: f64, terrain: &vision::TerrainObservation) -> Report {
    observe_bow_tile_inner(r,x,y,bow_id,Some(terrain))
}
fn observe_bow_tile_inner(r: &Run, x: usize, y: usize, bow_id: f64, terrain: Option<&vision::TerrainObservation>) -> Report {
    let dream_view=crate::dream_ui::observation_run(r);let r=dream_view.as_ref();
    let mut report=terrain.map_or_else(||observe_tile(r,x,y),|o|observe_tile_with_terrain(r,x,y,o));
    if report.creature.is_some(){
      if let Some(actor)=r.actors_at(r.depth).iter().filter(|a|a.x==x as f64&&a.y==y as f64&&vision::visible_actor(r,a)&&corpse_core::dreamwalking::same_plane(r,&r.player,a)).min_by_key(|a|(a.dead.value_or(false),!corpse_core::dreamwalking::is_nightmare(a))){
       if let Some(bow)=r.inventory.iter().find(|i|i.id==bow_id){
        let trace=crate::targeting_ui::observe(r,Some(crate::targeting_ui::Point{x,y}));
        if let Some(cache)=report.hallucination.as_mut(){
          let mut scratch=r.clone();
          for (phase,entry) in std::sync::Arc::make_mut(cache).iter_mut().enumerate(){
            let shown=crate::creature_presentation::project_kind(r,actor,crate::hallucination_ui::kind(r,actor,phase)).unwrap();
            if let Some(slot)=scratch.actors_at_mut(r.depth).iter_mut().find(|a|a.id==actor.id){*slot=shown.clone();}
            if let Some(c)=entry.creature.as_mut(){c.bow_shot=bow_text_presented(&scratch,bow,&shown,&trace);crate::hallucination_ui::question(&mut c.bow_shot);}
          }
          report.creature=cache[0].creature.clone();
        }else if let Some(c)=report.creature.as_mut(){c.bow_shot=bow_text(r,bow,actor,&trace);}
       }
      }
    }report
}
fn bow_text(r: &Run, bow: &Item, a: &Actor, trace: &crate::targeting_ui::Trace) -> String {
    let shown=crate::creature_presentation::project(r,a);
    let view=shown.as_ref().map(|a|crate::creature_presentation::projected_run(r,a));
    let r=view.as_ref().unwrap_or(r);
    let a=shown.as_ref().unwrap_or(a);
    bow_text_presented(r,bow,a,trace)
}
fn bow_text_presented(r:&Run,bow:&Item,a:&Actor,trace:&crate::targeting_ui::Trace)->String {
    if let Some(reason) = corpse_core::projectiles::blocker(
        r,
        &corpse_core::Command::Shoot {
            id: bow.id,
            x: a.x,
            y: a.y,
        },
    ) {
        return format!("Bow shot unavailable: {reason}");
    }
    match trace.stop_reason {
        crate::targeting_ui::StopReason::Terrain|crate::targeting_ui::StopReason::Creature=>return "Bow shot: blocked by visible terrain or another visible creature. The arrow stops at the first obstruction.".into(),
        crate::targeting_ui::StopReason::Unknown=>return "Bow shot: the full projectile path is not currently visible.".into(),
        _=>{}
    }
    let mut view = combat_view(r);
    let mut actor = a.clone();
    if actor.id != view.player.id && !matches!(actor.state.as_str(), "ally" | "neutral" | "hunting")
    {
        actor.state = "hunting".into();
        if let Some(entry) = view
            .actors_at_mut(r.depth)
            .iter_mut()
            .find(|b| b.id == a.id)
        {
            *entry = actor.clone();
        }
    }
    let base = corpse_core::engine::player_weapon_strike_base(&view, bow);
    let extra = if corpse_core::revision50::enabled(&view) { 0. }
        else { corpse_core::crafting::preview_fury_bonus(&view, view.player.energy).0 };
    let range = (view.player.x - actor.x).hypot(view.player.y - actor.y);
    let normal = corpse_core::projectiles::normal_bow_accuracy(&view, bow);
    let mut shot = strike_preview_accuracy(&view, &view.player, &actor, base, 1., extra,
        range, if normal {1.} else {0.5}, normal);
    let scale = corpse_core::engine::bow_damage_multiplier(view.simulation_revision.value_or(29.), bow);
    shot.minimum *= scale;
    shot.maximum *= scale;
    if corpse_core::divine_reactions::nightmare_absorbs(&view, &actor, Some(&view.player)) {
        shot.minimum = 0.;
        shot.maximum = 0.;
    }
    format!(
        "Bow shot: {}% hit · {}–{} damage · uses 1 arrow.",
        crate::stat_presentation::whole_number(shot.chance * 100.),
        crate::stat_presentation::whole_number(shot.minimum),
        crate::stat_presentation::whole_number(shot.maximum)
    )
}
#[derive(Clone)]
struct PaintLine {
    text: String,
    color: [u8; 3],
    size: u16,
    disclosure: bool,
}
pub fn bounds(profile: &crate::appearance_profile::Profile) -> (i32, i32, i32, i32) {
    modal_ui::inspection_bounds(profile).tuple()
}
fn role_line(p: &Painter, role: Role, size: u16, baseline: i32) -> i32 {
    let mut base = RoleStyle::baseline(size as f64);
    base.line_height = baseline as f64 / size as f64;
    let style = p.ui_text_style(role, base);
    (style.font_size * style.line_height).round().max(1.) as i32
}
fn content_top(p: &Painter) -> i32 {
    78.max(42 + role_line(p, Role::Headings, 21, 28))
}
fn role_lines(p: &Painter, role: Role, text: &str, width: i32, size: u16) -> Vec<String> {
    p.compact_text_rows(role, text, width.max(1), size)
}
fn paint_prose_role(
    p: &mut Painter,
    role: Role,
    text: &str,
    x: i32,
    y: i32,
    size: u16,
    color: [u8; 3],
) {
    // The source inspection interface uses the bundled monospace reading face,
    // including unchanged defaults; the manual's serif prose is separate.
    p.text_role(role, text, x, y, size, color)
}

fn ui_color(p: &Painter, color: [u8; 3]) -> [u8; 3] {
    if color == INK {
        p.profile.rgb("ui.colors.primary")
    } else if color == MUTED {
        p.profile.rgb("ui.colors.secondary")
    } else if color == GOLD {
        p.profile.rgb("ui.colors.headings")
    } else {
        color
    }
}
fn drawer_width(report: &Report, p: &Painter) -> i32 {
    let mut width = p.widest_text_line(Role::Headings, &report.title, 21) + 65;
    let prose = if let Some(c) = &report.creature {
        vec![&c.description, &c.behavior, &c.resources, &c.conditions, &c.your_attack,
            &c.their_attack, &c.abilities, &c.heart]
    } else { report.lines.iter().collect() };
    for text in prose {
        width = width.max(p.widest_text_line(Role::Primary, text, 15) + 32);
    }
    if report.details_open {
        if let Some(c) = &report.creature {
            width = width.max(p.widest_text_line(Role::Primary, &c.ability_details, 15) + 32);
        }
    }
    width.max(168).min(bounds(&p.profile).2)
}
fn drawer_top(report: &Report, p: &Painter) -> i32 {
    if report.title.trim().is_empty() { 46 } else { content_top(p) }
}
fn drawer_rect(report: &Report, p: &Painter, width: i32, rows: usize) -> Rect {
    let Rect(x,y,_,max_h) = modal_ui::inspection_bounds(&p.profile);
    let height = drawer_top(report, p) + rows as i32 * role_line(p, Role::Primary, 15, 21) + 31;
    Rect(x, y, width, height.min(max_h))
}
pub fn drawer_bounds(report: &Report, p: &Painter) -> Rect {
    let width = drawer_width(report, p);
    drawer_rect(report, p, width, wrapped(report, p, width).len())
}
fn wrapped(report: &Report, p: &Painter, width: i32) -> Vec<PaintLine> {
    let mut rows = Vec::new();
    let mut add = |text: &str, color: [u8; 3], size: u16| {
        if text.is_empty() {
            return;
        };
        for text in role_lines(p, Role::Primary, text, width - 32, size) {
            rows.push(PaintLine {
                text,
                color,
                size,
                disclosure: false,
            });
        }
    };
    if let Some(c) = &report.creature {
        add(&c.description, MUTED, 15);
        add(&c.behavior, MUTED, 15);
        add(&c.resources, INK, 15);
        add(&c.conditions, [193, 138, 255], 14);
        if !c.your_attack.trim().is_empty() {
            add("Your attacks", [36, 223, 255], 15);
            add(&c.your_attack, [36, 223, 255], 15);
        }
        if !c.their_attack.trim().is_empty() {
            add(ENEMY_MELEE_HEADING, [255, 82, 120], 15);
            add(&c.their_attack, [255, 82, 120], 15);
        }
        add(&c.abilities, MUTED, 15);
        add(&c.heart, GOLD, 14);
        if !c.ability_details.is_empty() && c.ability_details != c.abilities {
            rows.push(PaintLine {
                text: format!(
                    "{} Full mechanics",
                    if report.details_open { "▾" } else { "▸" }
                ),
                color: MUTED,
                size: 15,
                disclosure: true,
            });
            if report.details_open {
                for text in role_lines(
                    p,
                    Role::Primary,
                    &c.ability_details,
                    width - 32,
                    15,
                ) {
                    rows.push(PaintLine {
                        text,
                        color: MUTED,
                        size: 15,
                        disclosure: false,
                    });
                }
            }
        }
    } else {
        for text in &report.lines {
            add(text, INK, 15);
        }
    }
    rows
}
pub fn scroll_line_count(report: &Report, p: &Painter) -> usize {
    let width = drawer_width(report, p);
    let rows = wrapped(report, p, width).len();
    let height = drawer_rect(report, p, width, rows).3;
    rows.saturating_sub(((height - drawer_top(report, p) - 31).max(0)
        / role_line(p, Role::Primary, 15, 21)).max(1) as usize)
}
pub fn toggle_details(report: &mut Report) -> bool {
    if report
        .creature
        .as_ref()
        .is_some_and(|c| !c.ability_details.is_empty() && c.ability_details != c.abilities)
    {
        report.details_open = !report.details_open;
        true
    } else {
        false
    }
}
/// Drawer owns its hit testing. Parent consumes every mouse input while open.
pub fn click(report: &mut Report, p: &Painter, scroll: usize, x: i32, y: i32) -> bool {
    let Rect(bx, by, w, h) = drawer_bounds(report, p);
    let top = drawer_top(report, p);
    if x < bx || x >= bx + w || y < by + top || y >= by + h - 25 {
        return false;
    }
    let row = scroll.min(scroll_line_count(report, p)) + ((y - by - top) / role_line(p, Role::Primary, 15, 21)) as usize;
    if wrapped(report, p, w).get(row).is_some_and(|r| r.disclosure) {
        return toggle_details(report);
    }
    false
}
pub fn close_hit(x: i32, y: i32) -> bool {
    let (bx, by, w, _) = BOUNDS;
    x >= bx + w - 40 && x < bx + w - 8 && y >= by + 8 && y < by + 36
}
pub fn close_hit_profile(report: &Report, p: &Painter, x: i32, y: i32) -> bool {
    let Rect(bx, by, w, _) = drawer_bounds(report, p);
    x >= bx + w - 40 && x < bx + w - 8 && y >= by + 8 && y < by + 36
}
pub fn paint(report: &Report, p: &mut Painter, scroll: usize) {
    let w = drawer_width(report, p);
    let rows = wrapped(report, p, w);
    let Rect(x, y, w, h) = drawer_rect(report, p, w, rows.len());
    let top = drawer_top(report, p);
    let room = ((h - top - 31).max(0) / role_line(p, Role::Primary, 15, 21)).max(1) as usize;
    let old = p.clip;
    p.clip = Some((x, y, w, h));
    p.rect(x, y, w, h, p.profile.rgb("ui.colors.panel"));
    modal_ui::border(p, Rect(x, y, w, h), p.profile.rgb("ui.colors.border"));
    p.text_role(
        Role::Primary,
        "Inspect",
        x + 13,
        y + 12,
        16,
        p.profile.rgb("ui.colors.primary"),
    );
    p.text("×", x + w - 30, y + 10, 19, MUTED);
    p.text_role(
        Role::Headings,
        &p.fit_text_role(Role::Headings, &report.title, (w-54).max(1), 21),
        x + 13,
        y + 42,
        21,
        p.profile.rgb("ui.colors.headings"),
    );
    p.clip = Some((
        x + 12,
        y + top - 1,
        (w - 24).max(0),
        (h - top - 24).max(0),
    ));
    for (n, line) in rows.iter()
        .skip(scroll.min(rows.len().saturating_sub(room)))
        .take(room)
        .enumerate()
    {
        paint_prose_role(
            p,
            Role::Primary,
            &line.text,
            x + 14,
            y + top + n as i32 * role_line(p, Role::Primary, 15, 21),
            line.size,
            ui_color(p, line.color),
        )
    }
    p.clip = Some((x,y,w,h));
    p.close_hint(x+14,y+h-22);
    p.clip = old;
}
/// Exact source enemyHoverPlacement geometry, with its viewport supplied by
/// the desktop integration. The tooltip never creates a hit region.
fn hover_bounds(
    tile: (i32, i32, i32, i32),
    height: i32,
    viewport: (i32, i32),
) -> (i32, i32, i32, i32) {
    let (left, top, right, bottom) = tile;
    let (vw, vh) = viewport;
    let w = 520.min((vw - 16).max(0));
    let h = height.max(0).min(620.min((vh - 16).max(0)));
    let below = bottom + 5;
    let y = if below + h <= vh - 8 {
        below
    } else {
        top - 5 - h
    };
    (
        ((left + right - w) / 2).clamp(8, (vw - 8 - w).max(8)),
        y.clamp(8, (vh - 8 - h).max(8)),
        w,
        h,
    )
}
/// Paint the passive, bottom-right gameplay card. It creates no input region.
pub fn paint_hover(report: &Report, p: &mut Painter) {
    paint_hover_card(report,p,None,None)
}
pub fn paint_pinned_hover(report: &Report, p: &mut Painter, anchor:modal_ui::DetailAnchor) {
    paint_hover_card(report,p,Some(anchor),None)
}
struct HoverCard<'a> {
    bounds: Rect,
    title: String,
    rows: Vec<(String,[u8;3],u16,i32)>,
    resources: &'a [HoverResource],
    resource_y: i32,
}

pub fn pinned_hover_bounds(report:&Report,p:&Painter,anchor:modal_ui::DetailAnchor)->Option<Rect> {
    hover_card_layout(report,p,Some(anchor),None).map(|card|card.bounds)
}

pub fn paint_ground_hover(report:&Report,p:&mut Painter,row:Rect) {
    paint_hover_card(report,p,None,Some(row));
}

pub fn ground_hover_bounds(report:&Report,p:&Painter,row:Rect)->Option<Rect> {
    hover_card_layout(report,p,None,Some(row)).map(|card|card.bounds)
}

fn hover_card_layout<'a>(report: &'a Report, p: &Painter, anchor:Option<modal_ui::DetailAnchor>,row:Option<Rect>) -> Option<HoverCard<'a>> {
    let fixture_card;
    let creature = report.creature.as_ref().filter(|c| c.hover_available);
    let c = if let Some(c) = creature { c }
    else if let Some(feature) = &report.feature_hover {
        // Reuse the creature card compositor; a fixture has no fabricated
        // health bar, melee forecast, conditions, or combat identity.
        fixture_card = CreatureReport {
            title: feature.title.clone(),
            description: feature.description.clone(),
            creature_card: Some(CreatureCard {
                mechanics: feature.mechanics.clone(),
                conditions: String::new(),
                your_melee: String::new(),
                enemy_melee: String::new(),
                administrator: false,
            }),
            ..Default::default()
        };
        &fixture_card
    } else { return None; };
    let pinned=anchor.is_some();
    let max_width = if row.is_some() {
        modal_ui::hover_bounds_painter(p,0).2.min(p.frame().map.2)
    } else {anchor.map_or_else(||modal_ui::hover_bounds_painter(p,0).2,|a|a.enemy_bounds(p,1).2)};
    let card = c.creature_card.as_ref();
    let flavor = if card.is_some_and(|v| v.administrator) { crate::creature_abilities_ui::hover::ADMIN_FLAVOR } else { &c.description };
    let mut natural = p.widest_text_line(Role::Tooltips, &c.title, 18)
        .max(if c.hover_resources.is_empty() { 110 } else { 198 * c.hover_resources.len() as i32 });
    let mut measure = |s: &str| { natural = natural.max(p.widest_text_line(Role::Tooltips, s, 15)); };
    for text in [flavor, &c.behavior, &c.resources, &c.heart, &c.bow_shot] { measure(text); }
    if let Some(card) = card {
        for text in [&card.conditions, &format!("Your melee · {}", card.your_melee), &format!("Enemy melee · {}", card.enemy_melee)] { measure(text); }
        for text in &card.mechanics { measure(text); }
    } else { for text in [&c.conditions, &c.abilities, &c.your_attack, &c.their_attack] { measure(text); } }
    if creature.is_some() { if let Some(feature) = &report.feature_hover {
        measure(&feature.title); measure(&feature.description);
        for text in &feature.mechanics { measure(text); }
    }}
    let hover_width = (natural + 30 + if pinned { 28 } else { 0 }).min(max_width);
    let place = |p: &Painter, height: i32| if let Some(row)=row {
        modal_ui::ground_hover_bounds(p,row,hover_width,height)
    } else {anchor.map_or_else(
        ||modal_ui::compact_hover_bounds(p,hover_width,height),
        |a|a.place(p,hover_width,height.clamp(1,620)))};
    if hover_width <= 30 { return None; }
    let line_height = role_line(p, Role::Tooltips, 15, 21);
    let mut rows: Vec<(String, [u8; 3], u16, i32)> = vec![];
    let mut offset = 36.max(12 + role_line(p, Role::Tooltips, 18, 24));
    let mut add = |text: &str, color: [u8; 3], size: u16, gap: i32| {
        if text.is_empty() {
            return;
        }
        for line in role_lines(p, Role::Tooltips, text, hover_width - 30, size) {
            rows.push((line, color, size, offset));
            offset += line_height;
        }
        offset += gap;
    };
    add(flavor, MUTED, 15, 4);
    add(&c.behavior, MUTED, 15, 4);
    // Resource meters are an observed detached projection, never parsed from prose.
    let resource_y = offset + 4;
    offset += if c.hover_resources.is_empty() { 0 } else { 41 };
    let mut add = |text: &str, color: [u8; 3], size: u16, gap: i32| {
        if text.is_empty() {
            return;
        }
        for line in role_lines(p, Role::Tooltips, text, hover_width - 30, size) {
            rows.push((line, color, size, offset));
            offset += line_height;
        }
        offset += gap;
    };
    if c.hover_resources.is_empty() {
        add(&c.resources, INK, 15, 4)
    }
    if let Some(card) = card {
        add(&card.conditions, [193, 138, 255], 14, 7);
        for (index, row) in card.mechanics.iter().enumerate() {
            add(row, if index == 0 { INK } else { MUTED }, 15, 2);
        }
        if !card.your_melee.is_empty() {
            add(&format!("Your melee · {}", card.your_melee), [36, 223, 255], 15, 3);
        }
        if !card.enemy_melee.is_empty() {
            add(&format!("Enemy melee · {}", card.enemy_melee), [255, 82, 120], 15, 4);
        }
    } else {
        add(&c.conditions, [193, 138, 255], 14, 7);
        if !c.your_attack.trim().is_empty() {
            add("Your attacks", [36, 223, 255], 15, 2);
            add(&c.your_attack, [36, 223, 255], 15, 7);
        }
        if !c.their_attack.trim().is_empty() {
            add(ENEMY_MELEE_HEADING, [255, 82, 120], 15, 2);
            add(&c.their_attack, [255, 82, 120], 15, 7);
        }
        add(&c.abilities, MUTED, 15, 4);
    }
    add(&c.heart, GOLD, 14, 0);
    add(&c.bow_shot, INK, 15, 7);
    if creature.is_some() {
        if let Some(feature) = &report.feature_hover {
            add(&feature.title, INK, 15, 2);
            add(&feature.description, MUTED, 15, 2);
            for mechanic in &feature.mechanics { add(mechanic, MUTED, 15, 2); }
        }
    }
    let row_bottom = rows.last().map_or(36, |row| row.3 + line_height);
    let meter_bottom = if c.hover_resources.is_empty() { 0 } else { resource_y + 26 };
    let bounds=place(p, row_bottom.max(meter_bottom) + 10 + if pinned {18}else{0});
    (bounds.3>0).then(||HoverCard {
        bounds, title:c.title.clone(), rows, resource_y,
        resources:creature.map_or(&[][..],|c|c.hover_resources.as_slice()),
    })
}

fn paint_hover_card(report: &Report, p: &mut Painter, anchor:Option<modal_ui::DetailAnchor>,row:Option<Rect>) {
    let Some(HoverCard{bounds,title,rows,resources,resource_y})=hover_card_layout(report,p,anchor,row)
        else { paint_item_hover(report,p); return; };
    let pinned=anchor.is_some();
    let Rect(x,y,w,h)=bounds;
    let old = p.clip;
    p.clip = Some((x, y, w, h));
    // Source #151923f5 composited over the already-painted scene.
    // O(clipped native rectangle area), O(1) extra memory; same logical preclip.
    let left=x.max(0); let top=y.max(0);
    p.blend_rect(left,top,(x+w).min(p.logical_width())-left,
        (y+h).min(p.logical_height())-top,p.profile.rgb("ui.colors.tooltip"),245);
    modal_ui::border(p, Rect(x, y, w, h), p.profile.rgb("ui.colors.border"));
    paint_prose_role(
        p,
        Role::Tooltips,
        &if pinned || row.is_some() {
            p.fit_text_role(Role::Tooltips,&title,(w-if pinned {53}else{28}).max(1),18)
        } else {title},
        x + 14,
        y + 12,
        18,
        p.profile.rgb("ui.colors.primary"),
    );
    for (text, color, size, yy) in rows {
        paint_prose_role(
            p,
            Role::Tooltips,
            &text,
            x + 14,
            y + yy,
            size,
            ui_color(p, color),
        )
    }
    let cell = (w - 38) / 2;
    for (i, r) in resources.iter().enumerate() {
        let xx = x + 14 + i as i32 * (cell + 10);
        let yy = y + resource_y;
        if let Some(value) = r.value {
            p.text(&r.label, xx, yy, 14, r.color);
            let count = format!(
                "{} / {}",
                if r.label == "Health" {crate::stat_presentation::current_health(value)} else {value.ceil()},
                r.maximum.map_or("∞".into(), |n| n.ceil().to_string())
            );
            p.text(&count, xx + cell - 110, yy, 14, INK);
            p.rect(xx, yy + 20, cell, 5, [36, 41, 53]);
            let fraction = if r.reference.is_finite() && r.reference > 0. {
                (value / r.reference).clamp(0., 1.)
            } else {
                1.
            };
            p.rect(
                xx,
                yy + 20,
                (cell as f64 * fraction).round() as i32,
                5,
                r.color,
            );
        } else {
            p.text(&r.label, xx, yy, 14, MUTED)
        }
    }
    if pinned {
        modal_ui::paint_close(p,bounds);
        p.rect(x+1,y+h-20,w-2,19,p.profile.rgb("ui.colors.tooltip"));
        p.close_hint(x+14,y+h-17);
    }
    p.clip = old;
}
/// Detached item text uses the existing tooltip geometry and typography.
/// O(text wrapping/font work + clipped tooltip pixels), no world observation.
fn paint_item_hover(report: &Report, p: &mut Painter) {
    if report.item_hover.is_empty() { return; }
    let natural = report.item_hover.iter().map(|s| p.widest_text_line(Role::Tooltips, s, 15)).max().unwrap_or(0);
    let width = (natural + 28).max(66).min(modal_ui::hover_bounds_painter(p,0).2);
    if width<=28{return;}
    let line_height=role_line(p,Role::Tooltips,15,21);
    let rows: Vec<_> = report.item_hover.iter().flat_map(|s| role_lines(p,Role::Tooltips,s,width-28,15)).collect();
    if rows.is_empty() { return; }
    let (x,y,w,h)=modal_ui::compact_hover_bounds(p,width,rows.len()as i32*line_height+24).tuple();
    if h<=0{return;}
    let old=p.clip;p.clip=Some((x,y,w,h));
    let left=x.max(0);let top=y.max(0);
    p.blend_rect(left,top,(x+w).min(p.logical_width())-left,
        (y+h).min(p.logical_height())-top,p.profile.rgb("ui.colors.tooltip"),245);
    modal_ui::border(p,Rect(x,y,w,h),p.profile.rgb("ui.colors.border"));
    for (index,line) in rows.iter().enumerate() {
        paint_prose_role(p,Role::Tooltips,line,x+14,y+12+index as i32*line_height,15,p.profile.rgb("ui.colors.primary"));
    }
    p.clip=old;
}
fn js_round(n: f64) -> f64 {
    (n + 0.5).floor() + 0.
}
fn gas_exposure(r: &Run, a: &Actor, g: &corpse_core::GasPresence) -> String {
    let prefix = format!(
        "{} present (volume {}{})",
        gas_label(&g.r#type),
        crate::stat_presentation::whole_number(g.concentration),
        if g.concentration == 0. {
            "; lingering gas layer"
        } else {
            ""
        }
    );
    if g.r#type == "steam" && corpse_core::steam_rules::current(r) {
        return if corpse_core::environment::steam_can_scald(r, a) {
            format!("{prefix}: scalds each normal turn while inside, for the same damage as Burning. It does not ignite you.")
        } else {
            format!("{prefix}: your fire immunity prevents scalding.")
        };
    }
    if g.r#type == corpse_core::death_gas_rules::GAS {
        let (damage, hallucination) = corpse_core::death_gas_rules::effects(a);
        if !damage && !hallucination { return format!("{prefix}: immune."); }
        let mut effects = Vec::new();
        if damage {
            let raw = a.max_hp * (1. / 15.) * (1. + cond(a, "gasVulnerable").max(0.));
            let packet = combat::damage_packet(r, a, raw, corpse_core::death_gas_rules::GAS, true);
            effects.push(format!("{} HP per normal turn while present", crate::stat_presentation::whole_number(packet)));
        }
        if hallucination {
            let duration = corpse_core::monster_statuses::willpower_duration(r, a, if corpse_core::gas_rules::current(r) { 5. } else { 2. });
            effects.push(format!("refreshes hallucinations to {duration} turns while present"));
        }
        return format!("{prefix}: {}.", effects.join("; "));
    }
    let corrosive = matches!(g.r#type.as_str(), "caustic" | "breather");
    let immunity = if has(a, "enemy:beast:gas-immunity") {
        Some("Gas Immunity")
    } else if corrosive && ability(a, "Entropy") {
        Some("Entropy")
    } else if (corrosive || g.r#type=="hallucinogenic") && has(a, "enemy:pale:gas-immunity") {
        Some(if g.r#type=="hallucinogenic" {"Pale hallucination-gas immunity"} else {"Pale caustic-gas immunity"})
    } else {
        None
    };
    if let Some(reason) = immunity {
        return format!("{prefix}: immune ({reason}).");
    }
    if corrosive {
        if combat::nearest_damage_enabled(r) {
            let raw = a.max_hp * (1. / 15.) * (1. + cond(a, "gasVulnerable").max(0.));
            let kind = if g.r#type == "caustic" { "caustic" } else { "breatherGas" };
            return format!("{prefix}: {} HP per normal turn while present, after damage resistance.",
                crate::stat_presentation::whole_number(combat::damage_packet(r, a, raw, kind, true)));
        }
        return format!(
            "{prefix}: {} HP per normal turn while present, before damage prevention.",
            (a.max_hp / 15. * (1. + cond(a, "gasVulnerable").max(0.))).ceil()
        );
    }
    if corpse_core::gas_rules::current(r) {
        let status = match g.r#type.as_str() {
            "paralysis" => Some(("paralysis", corpse_core::monster_statuses::status_duration(r, a, 5.))),
            "confusion" => Some(("confusion", corpse_core::monster_statuses::willpower_duration(r, a, 5.))),
            "hallucinogenic" => Some(("hallucinations", corpse_core::monster_statuses::willpower_duration(r, a, 5.))),
            _ => None,
        };
        if let Some((name, turns)) = status {
            return format!("{prefix}: refreshes {name} to at least {turns} turns while present.");
        }
    }
    match g.r#type.as_str() {
        "paralysis" => format!("{prefix}: refreshes paralysis to 2 turns while present."),
        "confusion" => format!("{prefix}: refreshes confusion to 8 turns while present."),
        "hallucinogenic" => format!("{prefix}: refreshes hallucinations to 2 turns while present; perceived creature identities change, not their true statistics."),
        kind => format!(
            "{prefix}: harmless on contact{}.",
            if kind == "steam" || (kind == "bloodMist" && corpse_core::blood_mist::nonflammable(r)) {
                " and nonflammable"
            } else {
                "; dangerous if ignited"
            }
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn base() -> Run {
        serde_json::from_str(include_str!("../../../fixtures/avatar-room-v1.json")).unwrap()
    }
    #[test]
    fn authored_traps_use_native_squares_and_exact_inspector_copy() {
        let mut r=base();
        let depth=r.depth;
        r.player.x=12.;r.player.y=14.;
        r.player.conditions.insert("allSeeingReveal".into(),1.);
        r.player.conditions.insert("allSeeingDepth".into(),depth);
        r.actors_at_mut(depth).clear();
        r.ground_at_mut(depth).clear();
        let f=r.floor_mut().unwrap();
        let width=f.width();
        f.environment=Field::Missing;f.doors=Field::Missing;f.vents=Field::Missing;
        let mut markers=vec![String::new();f.tiles.len()];
        let cases=[
            (13,"incineration trap","Incineration trap","An incineration trap is here."),
            (14,"everdark trap","Everdark trap","An everdark trap is here."),
            (15,"death gas trap","Death gas trap","A death gas trap is here."),
        ];
        for (x,key,_,_) in cases {
            assert_eq!(f.tiles[14*width+x],"floor");
            markers[14*width+x]=key.into();
        }
        f.rooms_first_terrain=markers.into();
        let view=crate::observe::observe(&r);
        let mut without=view.clone();
        let mut colors=std::collections::HashSet::new();
        for (x,_,title,scene) in cases {
            let layer=without.cells.iter_mut().take(without.terrain_count).find(|c| c.x==x&&c.y==14).unwrap();
            assert_eq!(layer.glyph,crate::observe::TRAP_GLYPH);
            assert_eq!(layer.label,title);
            colors.insert(layer.fg);
            layer.glyph.clear();
            let report=observe_tile(&r,x,14);
            assert_eq!(report.title,title);
            assert_eq!(report.scene,scene);
        }
        assert_eq!(colors.len(),3);
        let mut native=Painter::new();
        native.game_at(&view,"",false,0.);
        let pixels=native.pixels.clone();
        native.game_at(&without,"",false,0.);
        let (cw,ch,ox,oy)=native.map_layout(view.width,view.height);
        let side=(cw.min(ch)/3).max(1);
        for x in 13..=15 {
            let x=ox+x*cw;let y=oy+14*ch;
            let tile=native.logical_damage_rect(x,y,cw,ch).unwrap();
            let square=native.logical_damage_rect(x+(cw-side)/2,y+(ch-side)/2,side,side).unwrap();
            let mut changed=0;
            for py in tile.y as usize..tile.bottom() as usize {
                for px in tile.x as usize..tile.right() as usize {
                    let i=4*(py*native.width+px);
                    if pixels[i..i+4]!=native.pixels[i..i+4] {
                        assert!(square.contains(px,py));
                        changed+=1;
                    }
                }
            }
            assert_eq!(changed,square.w*square.h);
        }
        // An item can cover a square, but does not erase the inspector line.
        r.ground_at_mut(depth).push(corpse_core::GroundItem{x:13.,y:14.,
            item:corpse_core::equipment::make_equipment("Ring",900.).unwrap(),
            ..Default::default()});
        assert!(observe_tile(&r,13,14).scene.ends_with(cases[0].3));
    }

    #[test]
    fn remembered_tile_does_not_reveal_a_live_trap_marker() {
        let (mut r,x,y)=hidden_scene();
        let before=observe_tile(&r,x,y);
        let f=r.floor_mut().unwrap();
        let index=y*f.width()+x;
        let mut markers=vec![String::new();f.tiles.len()];
        markers[index]="everdark trap".into();
        f.rooms_first_terrain=markers.into();
        assert_eq!(observe_tile(&r,x,y),before);
        let view=crate::observe::observe(&r);
        assert!(!view.cells.iter().any(|c| c.x==x&&c.y==y&&c.glyph==crate::observe::TRAP_GLYPH));
    }
    #[test]
    fn danger_heart_preview_matches_live_drop() {
        let mut r = base();
        r.danger_hearts_birth = true.into();
        r.simulation_revision = 52.0.into();
        r.whole_heart_energy_from = 0usize.into();
        let actor = corpse_core::population::create_actor_revision(
            "hemogoblin", 51., 4., 3., false, 52.,
        ).unwrap();
        let text = heart(&r, &actor);
        assert_eq!(text, "Heart: 1 blessing · 4 Energy");
        let mut heartless = actor;
        heartless.heartless = true.into();
        assert_eq!(heart(&r, &heartless), "Heart: none");
    }
    #[test]
    fn current_gas_inspector_reports_actual_lingering_refresh_floor() {
        let mut r = base();
        r.simulation_revision = 52.0.into();
        r.gas_rules_from = 0usize.into();
        r.player.abilities.clear();
        r.inventory.clear();
        for (kind, name) in [("paralysis", "paralysis"), ("confusion", "confusion"),
            ("hallucinogenic", "hallucinations")] {
            let gas = corpse_core::GasPresence { r#type: kind.into(), concentration: 0. };
            let text = gas_exposure(&r, &r.player, &gas);
            assert!(text.contains("lingering gas layer"));
            assert!(text.contains(&format!("{name} to at least 5 turns")), "{text}");
        }
    }
    fn merge(target: &mut serde_json::Value, patch: &serde_json::Value) {
        for (k, v) in patch.as_object().unwrap() {
            target[k] = v.clone();
        }
    }
    fn cell(f: &Floor, at: usize, current: bool, tick: f64) -> vision::ObservedCell {
        let array = |v: &Field<Vec<String>>| {
            v.as_ref()
                .and_then(|v| v.get(at))
                .cloned()
                .filter(|s| !s.is_empty())
        };
        vision::ObservedCell {
            shifting_pit: false,
            dream_plane: false,
            index: at,
            current,
            remembered: true,
            knowledge: if current { "direct" } else { "remembered" }.into(),
            direct: current,
            tile: if current {
                Some(f.tiles[at].clone())
            } else {
                array(&f.remembered_tiles)
            },
            substrate: if current {
                array(&f.substrates)
            } else {
                array(&f.remembered_substrates)
            },
            rooms_first_terrain: None,
            rooms_first_material: None,
        rooms_waterfall:0,
        rooms_blizzard:false,
            rooms_brimstone: None,
            rooms_mouth_closed: None,
            door_open: if current {
                f.doors
                    .as_ref()
                    .and_then(|m| m.get(&at.to_string()))
                    .map(|d| d.open)
            } else {
                f.remembered_doors
                    .as_ref()
                    .and_then(|m| m.get(&at.to_string()))
                    .map(|d| d.open)
            },
            biome: corpse_core::pocket_biomes::at(f,at).map(|b|b.theme.clone()),
            flowers: corpse_core::pocket_biomes::flower_at(f,at) && if current {f.tiles[at]=="grass"} else {f.remembered_tiles.as_ref().and_then(|v|v.get(at)).is_some_and(|t|t=="grass")},
            snow: if current {
                f.snow.as_ref()
            } else {
                f.remembered_snow.as_ref()
            }
            .and_then(|v| v.get(at))
            .copied()
            .unwrap_or(false),
            ice: if current { f.ice.as_ref() } else { f.remembered_ice.as_ref() }
                .and_then(|v|v.get(at)).copied().unwrap_or(false),
            puddles: if current { f.puddles.as_ref() } else { f.remembered_puddles.as_ref() }
                .and_then(|v|v.get(at)).copied().unwrap_or(false),
            hellfire: if current { f.hellfire.as_ref() } else { f.remembered_hellfire.as_ref() }
                .and_then(|v|v.get(at)).copied().unwrap_or(false),
            grate: f.grates.as_ref().is_some_and(|v| v.contains(&(at as f64))),
            wall_lever_pulled: if current {
                corpse_core::hazard_memory::rooms_first_wall_lever_state(f, at)
            } else { None },
            bridge: f
                .generation_bridges
                .as_ref()
                .is_some_and(|v| v.contains(&(at as f64))),
            entrance: false,
            chance: 100.,
            direct_chance: 100.,
            illumination: current.then_some(21.6),
            ambient: None,
            distance: 1.,
            hazards: if current {
                Some(corpse_core::hazard_memory::observed_hazards_at(f, at, tick))
            } else {
                f.remembered_hazards
                    .as_ref()
                    .and_then(|m| m.get(&at.to_string()))
                    .cloned()
            },
        }
    }
    #[test]
    fn ice_hover_describes_ice_without_explaining_slipping() {
        let r=base();
        let f=r.floor().unwrap();
        for (tile,ice) in [("ice",false),("floor",true)] {
            let mut o=cell(f,0,true,r.tick);
            o.tile=Some(tile.into());o.biome=None;o.ice=ice;o.puddles=false;o.hellfire=false;
            o.hazards=None;o.door_open=None;o.grate=false;o.bridge=false;o.entrance=false;
            let (name,scene)=terrain_copy(f,&o);
            assert_eq!(name,"Ice");
            assert_eq!(scene,"Ice covers the ground.");
        }
    }
    #[test]
    fn current_plain_tree_title_is_hidden_without_changing_terrain_copy() {
        let r = base();
        let mut f = r.floor().unwrap().clone();
        let at = 0;
        f.tiles[at] = "tree".into();
        let mut o = cell(&f, at, true, r.tick);
        o.hazards = None; o.biome = None; o.flowers = false;
        o.snow = false; o.ice = false; o.puddles = false; o.hellfire = false;
        let (name, text) = terrain_copy(&f, &o);
        assert_eq!(name, "Tree");
        assert_eq!(text, "A tree rises from the ground.");
        assert_eq!(terrain_report_title(name, true), "");
        assert_eq!(terrain_report_title("Tree".into(), false), "Tree");
        assert_eq!(terrain_report_title("Wall".into(), true), "");
        assert_eq!(terrain_report_title("Portal".into(), true), "Portal");
        for name in ["Ice", "Puddle", "Hellfire", "Bloody wall", "Rock wall", "Stone wall", "Wall", "Bare ground", "Stone floor", "Rock floor", "Earthen floor", "Sand", "Soot", "Ash", "Grass", "Tree", "Deep water", "Shallow water", "Chasm", "Upstairs", "Downstairs", "Bottomless pit", "Open door", "Closed door", "Grate", "Bridge"] {
            assert_eq!(terrain_report_title(name.into(), true), "", "{name}");
            assert_eq!(terrain_report_title(name.into(), false), name, "{name}");
        }
        for name in ["Speed-up area", "Unclear memory", "Non-Euclidean space", "Brazier", "Magical beacon"] {
            assert_eq!(terrain_report_title(name.into(), true), name);
        }
    }
    #[test]
    fn hover_copy_omits_biome_labels_but_keeps_terrain_details() {
        let r = base();
        let f = r.floor().unwrap();
        for current in [true, false] {
            let mut o = cell(f, 0, current, r.tick);
            o.tile = Some("floor".into());
            o.hellfire = true;
            let plain = terrain_copy(f, &o);
            assert_eq!(plain.0, "Hellfire");
            assert!(plain.1.contains("Hellfire"));
            for biome in ["mountainous", "corn-dimension", "permafrost", "flower-grove", "saidribee-nest"] {
                o.biome = Some(biome.into());
                assert_eq!(terrain_copy(f, &o), plain, "{biome}");
            }
        }
    }
    #[test]
    fn inspect_stack_names_corpse_altar_sand_and_hazards_together() {
        let mut r=crate::non_euclidean_ui::tests::scene();
        r.simulation_revision=52.0.into();
        r.player.stats.perception=100.;
        let f=r.floor_mut().unwrap();let at=12*f.width()+11;
        f.substrates=vec!["sand".into();f.tiles.len()].into();
        f.razorleaves=vec![1.0;f.tiles.len()].into();
        f.godbeast_event=corpse_core::GodbeastEvent{
            kind:"Phantasmii".into(),altar:corpse_core::GodbeastEventTap{x:11.,y:12.}.into(),
            ..Default::default()
        }.into();
        let mut rat=corpse_core::population::create_actor_revision("rat",901.,11.,12.,false,52.).unwrap();
        rat.dead=true.into();rat.hp=0.;
        r.actors_at_mut(r.depth).push(rat);
        let report=observe_tile(&r,11,12);
        assert!(report.scene.starts_with("The corpse of a Giant Rat lies atop an Altar of the Phantasmii on the sand."),"{}",report.scene);
        assert!(report.scene.contains("Falling razorleaves"));
        assert!(!report.creature.unwrap().description.contains("begin the ritual"));
        assert!(report.feature_hover.is_none());
    }

    #[test]
    fn landmark_explanations_use_a_rendered_hover_card_not_the_footer() {
        let mut r = crate::non_euclidean_ui::tests::scene();
        r.simulation_revision = 52.0.into();
        r.player.stats.perception = 100.;
        for (kind, name, needle) in [
            ("Epidite", "Epidite", "It cannot be destroyed."),
            ("Borge", "Borge sacrifice altar", "accepts only the exact heart"),
            ("Veridian", "Verdania", "Apply a tree tap"),
        ] {
            let f = r.floor_mut().unwrap();
            f.godbeast_event = corpse_core::GodbeastEvent {
                kind: kind.into(), x: if kind == "Borge" { 17. } else { 11. }, y: 12.,
                altar: corpse_core::GodbeastEventTap{x:11.,y:12.}.into(),
                display_name: if kind == "Veridian" { "Verdania".to_string().into() } else { Field::Missing },
                epidite_age: 27.0.into(),
                ..Default::default()
            }.into();
            let report = observe_tile(&r, 11, 12);
            assert!(hover_available(&report));
            assert!(report.creature.is_none());
            let card = report.feature_hover.as_ref().unwrap();
            assert_eq!(card.title, name);
            assert!(card.description.contains(needle));
            assert!(report.scene.contains(name));
            assert!(!report.scene.contains(needle) && !report.scene.contains("until judgement"));
            if kind == "Epidite" {
                assert!(card.mechanics.iter().any(|s| s.contains("3 turns until judgement")));
                assert!(card.mechanics.iter().any(|s| s.contains("blesses exposed hearts") && s.contains("100 damage")));
            }
            let mut painter = Painter::new();
            painter.clear([20, 30, 40]);
            let blank = painter.pixels.clone();
            paint_hover(&report, &mut painter);
            assert_ne!(painter.pixels, blank, "{name}");
            assert!(painter.clip.is_none());
            let mut fog = vision::observe_terrain(&r).unwrap();
            let cell = &mut fog.cells[12 * fog.width + 11];
            cell.current = false;
            cell.direct = false;
            assert!(observe_tile_with_terrain(&r, 11, 12, &fog).feature_hover.is_none());
        }
    }

    #[test]
    fn phantasmii_altar_outlasts_portal_and_gas_without_instructions() {
        let mut r = crate::non_euclidean_ui::tests::scene();
        r.simulation_revision = 52.0.into();
        r.player.stats.perception = 100.;
        let f = r.floor_mut().unwrap();
        let at = 12 * f.width() + 11;
        f.godbeast_event = corpse_core::GodbeastEvent {
            kind: "Phantasmii".into(), altar: corpse_core::GodbeastEventTap {x:11.,y:12.}.into(),
            ..Default::default()
        }.into();
        f.portals = vec![corpse_core::portals_generation::PortalPair{a:at,b:at+3,color_index:0}].into();
        assert!(corpse_core::environment::add_gas(f, at, "confusion", 12., -1.).unwrap());
        let report = observe_tile(&r, 11, 12);
        assert!(report.scene.contains("Altar of the Phantasmii") && report.scene.contains("in a portal"), "{}", report.scene);
        assert!(report.feature_hover.is_none());
        assert!(!report.scene.contains("ritual"));
    }

    #[test]
    fn occupied_tile_composes_the_creature_item_surface_and_protected_overlays() {
        let mut r=crate::non_euclidean_ui::tests::scene();
        r.simulation_revision=52.0.into();
        r.player.stats.perception=100.;
        let (x,y)=(11,12);
        let f=r.floor_mut().unwrap();
        f.substrates=vec!["sand".into();f.tiles.len()].into();
        assert_eq!(observe_tile(&r,x,y).scene,"Pale sand covers the ground.");
        let item=corpse_core::Item{id:902.,name:"Giant Rat Heart".into(),kind:"heart".into(),..Default::default()};
        r.ground_at_mut(r.depth).push(corpse_core::GroundItem{x:x as f64,y:y as f64,item,..Default::default()});
        assert_eq!(observe_tile(&r,x,y).scene,"A giant rat heart lies on the sand.");
        let rat=corpse_core::population::create_actor_revision("rat",901.,x as f64,y as f64,false,52.).unwrap();
        r.actors_at_mut(r.depth).push(rat);
        let f=r.floor_mut().unwrap();
        f.razorleaves=vec![1.0;f.tiles.len()].into();
        let report=observe_tile(&r,x,y);
        assert!(report.scene.starts_with("A giant rat stands over a giant rat heart on the sand."),"{}",report.scene);
        assert!(report.scene.contains("Falling razorleaves"));
        assert!(!report.scene.contains("Pale sand covers the ground"));
    }

    #[test]
    fn water_inspector_puts_water_before_the_visible_item() {
        let cases = [
            ("rat", "shallow-water", false, "A giant rat wades through shallow water"),
            ("rat", "water", false, "A giant rat swims through deep water"),
            ("kelpie", "shallow-water", false, "A kelpie swims through shallow water"),
            ("kelpie", "water", false, "A kelpie swims through deep water"),
            ("kelpie", "water", true, "A kelpie lurks in the deep water"),
            ("river-drake", "shallow-water", false, "A river drake swims through shallow water"),
            ("river-drake", "water", false, "A river drake swims through deep water"),
            ("river-drake", "water", true, "A river drake lurks in the deep water"),
            ("cave-bat", "water", false, "A cave bat flies over water"),
        ];
        for (kind, tile, submerged, expected) in cases {
            let mut r = crate::non_euclidean_ui::tests::scene();
            r.simulation_revision = 52.0.into();
            r.player.stats.perception = 100.;
            let f = r.floor_mut().unwrap();
            let at = 12 * f.width() + 11;
            f.tiles[at] = tile.into();
            let mut a = corpse_core::population::create_actor_revision(kind, 901., 11., 12., false, 52.).unwrap();
            if submerged {
                a.conditions.insert("underwater".into(), 1.);
            } else {
                a.conditions.shift_remove("underwater");
            }
            r.actors_at_mut(r.depth).push(a);
            assert_eq!(observe_tile(&r, 11, 12).scene, format!("{expected}."));
            let item = corpse_core::Item {
                id: 902., name: "Giant Rat Heart".into(), kind: "heart".into(), ..Default::default()
            };
            r.ground_at_mut(r.depth).push(corpse_core::GroundItem { x: 11., y: 12., item, ..Default::default() });
            let expected = if kind == "cave-bat" {
                "A cave bat flies over a giant rat heart in deep water.".into()
            } else {
                format!("{expected} over a giant rat heart.")
            };
            let report = observe_tile(&r, 11, 12);
            assert_eq!(report.scene, expected);
            assert!(report.creature.unwrap().description.starts_with(&expected));
        }
    }

    #[test]
    fn grove_plant_inspector_uses_rooted_growth_and_previews_bite() {
        let mut r = crate::non_euclidean_ui::tests::scene();
        r.simulation_revision = 52.0.into();
        r.player.stats.perception = 100.;
        let f = r.floor_mut().unwrap();
        f.substrates = vec!["sand".into(); f.tiles.len()].into();
        let plant = corpse_core::population::create_actor_revision(
            corpse_core::man_eating_plant::KIND, 901., 11., 12., false, 52.).unwrap();
        r.actors_at_mut(r.depth).push(plant);
        let report = observe_tile(&r, 11, 12);
        assert_eq!(report.scene, "A man eating plant grows out of the sand.");
        let card = report.creature.unwrap().creature_card.unwrap();
        assert!(card.mechanics.iter().any(|s| s.contains("enters an adjacent tile")));
        assert!(card.enemy_melee.contains("HP/hit"));
    }

    #[test]
    fn scene_motion_keeps_rooted_and_ichor_wording_and_uses_flies_for_phasing() {
        let mut r = crate::non_euclidean_ui::tests::scene();
        r.simulation_revision = 52.0.into();
        r.player.stats.perception = 100.;
        let f = r.floor_mut().unwrap();
        let at = 12 * f.width() + 11;
        f.substrates = vec!["sand".into(); f.tiles.len()].into();
        let plant = corpse_core::population::create_actor_revision("samara", 901., 11., 12., false, 52.).unwrap();
        r.actors_at_mut(r.depth).push(plant);
        assert_eq!(observe_tile(&r, 11, 12).scene, "A devil's samara tree grows from sand.");
        let f = r.floor_mut().unwrap();
        let mut ichor = vec![0.; f.tiles.len()];
        ichor[at] = 1.;
        f.ichor = ichor.into();
        let fish = corpse_core::ichor::make_fish_revision(901., 11., 12., 1., 0., 52.);
        r.actors_at_mut(r.depth)[0] = fish;
        let line = observe_tile(&r, 11, 12).scene;
        assert!(line.contains("swims through ichor."), "{line}");
        r.player.active.push("etill-phase-through".into());
        let line = observe_tile(&r, 10, 10).scene;
        assert!(line.contains("You fly over the sand."), "{line}");
    }

    #[test]
    fn gas_inspector_names_the_cloud_for_each_occupancy() {
        let mut r = crate::non_euclidean_ui::tests::scene();
        r.simulation_revision = 52.0.into();
        r.player.stats.perception = 100.;
        let f = r.floor_mut().unwrap();
        let at = 12 * f.width() + 11;
        f.substrates = vec!["sand".into(); f.tiles.len()].into();
        assert!(corpse_core::environment::add_gas(f, at, "confusion", 12., -1.).unwrap());
        assert_eq!(observe_tile(&r, 11, 12).scene, "Confusion gas floats above the sand.");

        let item = corpse_core::Item {
            id: 902., name: "Giant Rat Heart".into(), kind: "heart".into(), ..Default::default()
        };
        r.ground_at_mut(r.depth).push(corpse_core::GroundItem { x: 11., y: 12., item, ..Default::default() });
        assert_eq!(observe_tile(&r, 11, 12).scene,
            "A giant rat heart lies on the sand as confusion gas floats above.");

        let rat = corpse_core::population::create_actor_revision("rat", 901., 11., 12., false, 52.).unwrap();
        r.actors_at_mut(r.depth).push(rat);
        let report = observe_tile(&r, 11, 12);
        assert_eq!(report.scene, "A giant rat stands over a giant rat heart in the confusion gas.");
        assert!(report.creature.unwrap().description.starts_with(&report.scene));

        let f = r.floor_mut().unwrap();
        f.tiles[at] = "shallow-water".into();
        assert_eq!(observe_tile(&r, 11, 12).scene,
            "A giant rat wades through shallow water over a giant rat heart in the confusion gas.");

        let f = r.floor_mut().unwrap();
        f.tiles[at] = "floor".into();
        let ground = r.ground_at_mut(r.depth).pop().unwrap();
        assert_eq!(observe_tile(&r, 11, 12).scene, "A giant rat stands in the confusion gas.");
        let bat = corpse_core::population::create_actor_revision("cave-bat", 901., 11., 12., false, 52.).unwrap();
        r.actors_at_mut(r.depth)[0] = bat;
        assert_eq!(observe_tile(&r, 11, 12).scene, "A cave bat flies in the confusion gas.");
        r.ground_at_mut(r.depth).push(ground);
        let f = r.floor_mut().unwrap();
        assert!(corpse_core::environment::add_gas(f, at, corpse_core::death_gas_rules::GAS, 12., -1.).unwrap());
        let report = observe_tile(&r, 11, 12);
        assert_eq!(report.scene, "A cave bat flies over a giant rat heart in the Death Gas.");
    }

    #[test]
    fn fire_inspector_uses_occupancy_brazier_and_steam() {
        for brazier in [false, true] {
            let mut r = crate::non_euclidean_ui::tests::scene();
            r.simulation_revision = 52.0.into();
            r.player.stats.perception = 100.;
            let f = r.floor_mut().unwrap();
            let at = 12 * f.width() + 11;
            f.substrates = vec!["sand".into(); f.tiles.len()].into();
            if brazier {
                corpse_core::environment::place_sparkle(&mut r, 11., 12.).unwrap();
            } else {
                corpse_core::environment::ignite(&mut r, 11., 12., Some(5.), None).unwrap();
            }
            let flame = if brazier { "the brazier's roaring flame" } else { "the roaring flame" };
            let empty = if brazier { "The brazier burns with roaring flame" } else { "The roaring flame burns here" };
            let ground = corpse_core::GroundItem { x: 11., y: 12., item: corpse_core::Item {
                id: 902., name: "Giant Rat Heart".into(), kind: "heart".into(), ..Default::default()
            }, ..Default::default() };
            let rat = corpse_core::population::create_actor_revision("rat", 901., 11., 12., false, 52.).unwrap();
            for steam in [false, true] {
                if steam {
                    assert!(corpse_core::environment::add_gas(r.floor_mut().unwrap(), at, "steam", 12., -1.).unwrap());
                }
                let end = if steam { " as steam rises." } else { "." };
                for (item, creature, expected) in [
                    (false, false, empty.into()),
                    (true, false, format!("A giant rat heart lies in {flame}")),
                    (false, true, format!("A giant rat stands in {flame}")),
                    (true, true, format!("A giant rat stands over a giant rat heart in {flame}")),
                ] {
                    r.ground_at_mut(r.depth).clear();
                    r.actors_at_mut(r.depth).clear();
                    if item { r.ground_at_mut(r.depth).push(ground.clone()); }
                    if creature { r.actors_at_mut(r.depth).push(rat.clone()); }
                    assert_eq!(observe_tile(&r, 11, 12).scene, format!("{expected}{end}"));
                }
            }
        }
    }

    #[test]
    fn inspector_distinguishes_embers_and_steam_without_fire() {
        let mut r = crate::non_euclidean_ui::tests::scene();
        r.simulation_revision = 52.0.into();
        r.player.stats.perception = 100.;
        let f = r.floor_mut().unwrap();
        let at = 12 * f.width() + 11;
        f.substrates = vec!["sand".into(); f.tiles.len()].into();
        assert!(corpse_core::environment::add_gas(f, at, "steam", 12., -1.).unwrap());
        assert_eq!(observe_tile(&r, 11, 12).scene, "Pale sand covers the ground as steam rises.");
        let f = r.floor_mut().unwrap();
        f.environment.as_mut().unwrap().fire_kind.as_mut().unwrap()[at] = Some("embers".into());
        let line = observe_tile(&r, 11, 12).scene;
        assert!(line.contains("Spent embers remain here."), "{line}");
        assert!(!line.contains("flame"), "{line}");
    }

    #[test]
    fn superseding_occupant_hides_only_the_ordinary_surface() {
        let stack=TileStack {
            accompaniment:"the sand",
            fixtures:vec![TileFixture{phrase:"a bridge".into(),supersedes_surface:true}],
            named_feature:false, local_items:vec!["a heart".into()], corpses:vec![], space:TileSpace::Portal, gas:None, flame:None, steam:false,
        };
        assert_eq!(stack.occupied("A bat",SceneMotion::Flies,""),"A bat flies over a heart beside a bridge while emerging from a portal.");
        assert_eq!(stack.objects().unwrap(),"A heart lies atop a bridge in a portal.");
        let copy=TerrainCopy{name:"Sand".into(),lone:"Pale sand covers the ground.".into(),overlays:vec!["Fire burns here.".into()]};
        assert_eq!(copy.caption(stack.objects().as_deref()),"A heart lies atop a bridge in a portal. Fire burns here.");
    }

    #[test]
    fn portal_and_wrongspace_replace_ordinary_surfaces_but_keep_fire_and_steam() {
        for portal in [false, true] {
            let mut r = crate::non_euclidean_ui::tests::scene();
            r.simulation_revision = 52.0.into();
            r.player.stats.perception = 100.;
            let (x, y) = if portal { (11, 12) } else { (11, 10) };
            let f = r.floor_mut().unwrap();
            let at = y * f.width() + x;
            f.substrates = vec!["sand".into(); f.tiles.len()].into();
            if portal {
                f.portals = vec![corpse_core::portals_generation::PortalPair { a: at, b: at + 3, color_index: 0 }].into();
            }
            let empty = if portal { "Reality warps around this portal." } else { "This is the wrongspace." };
            assert_eq!(observe_tile(&r, x, y).scene, empty);
            let here = if portal { "in a portal" } else { "on the wrongspace" };
            let creature_here = if portal { "while emerging from a portal" } else { here };
            let item = corpse_core::Item {
                id: 902., name: "Giant Rat Heart".into(), kind: "heart".into(), ..Default::default()
            };
            corpse_core::environment::ignite(&mut r, x as f64, y as f64, Some(5.), None).unwrap();
            assert_eq!(observe_tile(&r, x, y).scene, format!("A roaring fire rages {here}."));
            r.ground_at_mut(r.depth).push(corpse_core::GroundItem { x: x as f64, y: y as f64, item, ..Default::default() });
            assert_eq!(observe_tile(&r, x, y).scene, format!("A giant rat heart lies in the roaring flame {here}."));
            let rat = corpse_core::population::create_actor_revision("rat", 901., x as f64, y as f64, false, 52.).unwrap();
            r.actors_at_mut(r.depth).push(rat);
            assert!(corpse_core::environment::add_gas(r.floor_mut().unwrap(), at, "steam", 12., -1.).unwrap());
            assert_eq!(observe_tile(&r, x, y).scene,
                format!("A giant rat stands over a giant rat heart in the roaring flame {creature_here} as steam rises."));
        }
    }

    #[test]
    fn sleeping_creatures_lie_until_they_wake_even_when_they_can_fly() {
        let mut r = crate::non_euclidean_ui::tests::scene();
        r.simulation_revision = 52.0.into();
        r.player.stats.perception = 100.;
        let f = r.floor_mut().unwrap();
        f.substrates = vec!["sand".into(); f.tiles.len()].into();
        let bat = corpse_core::population::create_actor_revision("cave-bat", 901., 11., 12., true, 52.).unwrap();
        r.actors_at_mut(r.depth).push(bat);
        let line = observe_tile(&r, 11, 12).scene;
        assert_eq!(line, "A sleeping cave bat lies atop the sand.");
        corpse_core::ai::wake(&mut r.actors_at_mut(r.depth)[0], false);
        assert_eq!(observe_tile(&r, 11, 12).scene, "A cave bat flies over sand.");
    }

    #[test]
    fn bloody_water_and_walls_keep_descriptive_copy() {
        let mut r = crate::non_euclidean_ui::tests::scene();
        r.simulation_revision = 52.0.into();
        r.player.stats.perception = 100.;
        let f = r.floor_mut().unwrap();
        let at = 12 * f.width() + 11;
        f.tiles[at] = "shallow-water".into();
        let mut blood = vec![0.; f.tiles.len()];
        blood[at] = 37.;
        f.water_blood = blood.into();
        let line = observe_tile(&r, 11, 12).scene;
        assert_eq!(line, "Shallow bloody water covers the ground.");
        let f = r.floor_mut().unwrap();
        f.tiles[at] = "wall".into();
        f.water_blood = Field::Missing;
        let mut walls = vec![false; f.tiles.len()];
        walls[at] = true;
        f.bloody_walls = walls.into();
        assert_eq!(observe_tile(&r, 11, 12).scene, "Blood coats the wall.");
    }

    #[test]
    fn inspector_phase_solids_corpses_and_rally_use_regular_placement() {
        let mut r = crate::non_euclidean_ui::tests::scene();
        r.simulation_revision = 52.0.into();
        r.player.stats.perception = 100.;
        let (x,y) = (11,12);
        let f = r.floor_mut().unwrap();
        let at = y*f.width()+x;
        for (tile, word) in [("wall", "wall"), ("tree", "tree")] {
            r.floor_mut().unwrap().tiles[at] = tile.into();
            r.actors_at_mut(r.depth).clear();
            let mut rat = corpse_core::population::create_actor_revision("rat",901.,11.,12.,false,52.).unwrap();
            rat.active.push("etill-phase-through".into());
            r.actors_at_mut(r.depth).push(rat);
            assert_eq!(observe_tile(&r,x,y).scene, format!("A giant rat flies over a {word}."));
        }
        r.floor_mut().unwrap().tiles[at] = "floor".into();
        r.actors_at_mut(r.depth)[0].active.clear();
        let mut corpse = corpse_core::population::create_actor_revision("hemogoblin",902.,11.,12.,false,52.).unwrap();
        corpse.dead = true.into(); corpse.hp = 0.;
        r.actors_at_mut(r.depth).push(corpse);
        let line = observe_tile(&r,x,y).scene;
        assert!(line.starts_with("A giant rat stands over the corpse of a Hemogoblin"), "{line}");
        r.actors_at_mut(r.depth).clear();
        r.rally = Some(corpse_core::RunRally {x:11.,y:12.});
        assert_eq!(observe_tile(&r,x,y).scene,"A rally point is set here.");
    }

    #[test]
    fn inspector_separates_dream_and_waking_occupants_without_borrowing_terrain() {
        let mut r = crate::non_euclidean_ui::tests::scene();
        r.simulation_revision = 52.0.into();
        r.player.stats.perception = 100.;
        let at = 12 * r.floor().unwrap().width() + 11;
        let mut waking = corpse_core::population::create_actor_revision("rat",901.,11.,12.,false,52.).unwrap();
        waking.conditions.insert("phantasmiiBody".into(),1.);
        r.actors_at_mut(r.depth).push(waking);
        r.dreamwalking = corpse_core::dreamwalking::State { active:true, depth:r.depth, body_id:Some(901.), ..Default::default() }.into();
        corpse_core::dreamwalking::ensure_layer(&mut r);
        corpse_core::dreamwalking::with_plane(&mut r,true,|r| {
            r.floor_mut().unwrap().tiles[at] = "shallow-water".into();
        });
        let run_before = serde_json::to_vec(&r).unwrap();
        let line = observe_tile(&r,11,12).scene;
        assert_eq!(line,"In reality, your sleeping body lies atop the ground.");
        assert_eq!(serde_json::to_vec(&r).unwrap(),run_before);
    }

    #[test]
    fn dream_inspector_names_the_nightmare_but_never_names_dream_terrain() {
        let mut r = crate::non_euclidean_ui::tests::scene();
        r.simulation_revision = 52.0.into();
        r.player.stats.perception = 100.;
        r.dreamwalking = corpse_core::dreamwalking::State { active:true, depth:r.depth, ..Default::default() }.into();
        corpse_core::dreamwalking::ensure_layer(&mut r);
        corpse_core::dreamwalking::with_plane(&mut r, true, |r| {
            let f = r.floor_mut().unwrap();
            let at = 12 * f.width() + 11;
            f.substrates = vec!["sand".into(); f.tiles.len()].into();
            f.godbeast_event = corpse_core::GodbeastEvent { kind:"Epidite".into(), x:11., y:12., ..Default::default() }.into();
            f.portals = vec![corpse_core::portals_generation::PortalPair{a:at,b:at+3,color_index:0}].into();
        });
        let empty = observe_tile(&r, 11, 12);
        assert!(empty.title.is_empty() && empty.scene.is_empty() && empty.lines.is_empty());
        assert!(empty.feature_hover.is_none());
        r.actors_at_mut(r.depth).push(corpse_core::phantasmii_generation::nightmare(20, 901., 11., 12.));
        let report = observe_tile(&r, 11, 12);
        assert_eq!(report.scene, "In the dream world, a Nightmare floats.");
        assert!(report.feature_hover.is_none());
        assert!(!report.lines.join(" ").contains("portal"));
    }

    #[test]
    fn inspector_long_sentence_can_combine_an_item_fire_portal_and_steam() {
        let mut r = crate::non_euclidean_ui::tests::scene();
        r.simulation_revision = 52.0.into();
        r.player.stats.perception = 100.;
        let at = 12 * r.floor().unwrap().width() + 11;
        r.floor_mut().unwrap().portals = vec![corpse_core::portals_generation::PortalPair{a:at,b:at+3,color_index:0}].into();
        let monster = corpse_core::population::create_actor_revision("pale:Greater Screamer",901.,11.,12.,false,52.).unwrap();
        r.actors_at_mut(r.depth).push(monster);
        let item = Item { id:902., name:"Potion of Fire Immunity".into(), kind:"potion".into(),
            effect:"fire immunity".to_string().into(), diluted:true.into(), ..Default::default() };
        r.ground_at_mut(r.depth).push(corpse_core::GroundItem{x:11.,y:12.,item,..Default::default()});
        corpse_core::environment::place_sparkle(&mut r,11.,12.).unwrap();
        assert!(corpse_core::environment::add_gas(r.floor_mut().unwrap(),at,"steam",12.,-1.).unwrap());
        let line = observe_tile(&r,11,12).scene;
        assert_eq!(line,"A greater pale screamer stands over a Potion of Fire Immunity (diluted) in the brazier's roaring flame while emerging from a portal as steam rises.");
    }

    #[test]
    fn inspect_stack_names_heart_and_corpse_on_portal() {
        let mut r=crate::non_euclidean_ui::tests::scene();
        r.simulation_revision=52.0.into();
        r.player.stats.perception=100.;
        let f=r.floor_mut().unwrap();let at=12*f.width()+11;
        f.portals=vec![corpse_core::portals_generation::PortalPair{a:at,b:at+3,color_index:0}].into();
        let mut rat=corpse_core::population::create_actor_revision("rat",901.,11.,12.,false,52.).unwrap();
        let item=corpse_core::Item{id:902.,name:"Giant Rat Heart".into(),kind:"heart".into(),..Default::default()};
        rat.dead=true.into();rat.hp=0.;
        r.actors_at_mut(r.depth).push(rat);
        r.ground_at_mut(r.depth).push(corpse_core::GroundItem{x:11.,y:12.,item,..Default::default()});
        let report=observe_tile(&r,11,12);
        assert!(report.scene.contains("lies atop the corpse of a Giant Rat in a portal"),"{}",report.scene);
        assert!(!report.scene.contains("Reality warps"));
        assert!(report.creature.unwrap().description.contains("heart"));
    }
    #[test]
    fn wendigo_inspector_title_omits_growth_level() {
        let mut a = Actor { name: "Wendigo".into(), creature_kind: "wendigo".to_string().into(), ..Default::default() };
        a.conditions.insert("monsterWendigoLevel".into(), 4.);
        assert_eq!(creature_title_base(&a), "Wendigo");
    }
    #[test]
    fn source_58_terrain_reports() {
        let fixtures: serde_json::Value =
            serde_json::from_str(include_str!("../../../fixtures/inspection-ui-v48.json")).unwrap();
        let r = base();
        for case in fixtures["terrain"].as_array().unwrap() {
            let mut f = serde_json::to_value(r.floor().unwrap()).unwrap();
            merge(&mut f, &case["patch"]);
            let f: Floor =
                serde_json::from_value(f).unwrap_or_else(|e| panic!("{} {e}", case["name"]));
            let o = cell(
                &f,
                case["at"].as_u64().unwrap() as usize,
                case["current"].as_bool().unwrap(),
                r.tick,
            );
            let (name, description) = terrain_copy(&f, &o);
            assert_eq!(
                name,
                case["expected"]["name"].as_str().unwrap(),
                "{}",
                case["name"]
            );
            let expected = case["expected"]["description"].as_str().unwrap()
                .replace("Bulwark of Mind had 4 turns of protection left here.", "You remember a Bulwark of Mind here.")
                .replace("Paralysis gas vent. Its next burst was due in 7 normal turns.", "You remember a paralysis gas vent.")
                .replace("Steam vent. It was waiting for gas to clear.", "You remember a steam vent.")
                .replace(" A tree tap could draw Veridian Sap from it.", "");
            assert_eq!(description, expected, "{}", case["name"]);
        }
    }
    #[test]
    fn source_creature_flavor_scene_resources_conditions_and_forecasts() {
        let fixtures: serde_json::Value =
            serde_json::from_str(include_str!("../../../fixtures/inspection-ui-v48.json")).unwrap();
        for case in fixtures["creatures"].as_array().unwrap() {
            let mut source = base();
            source.inventory.clear();
            let mut value = serde_json::to_value(source).unwrap();
            merge(&mut value, &case["patch"]);
            let mut r: Run = serde_json::from_value(value).unwrap();
            let a: Actor = serde_json::from_value(case["actor"].clone()).unwrap();
            *r.actors_at_mut(r.depth) = vec![a.clone()];
            let before = r.clone();
            let f = r.floor().unwrap();
            let o = cell(
                f,
                a.y as usize * f.width() + a.x as usize,
                case["tileObserved"].as_bool().unwrap(),
                r.tick,
            );
            let got = creature(&r, &a, Some(&o));
            let e = &case["expected"];
            for (key, actual) in [
                ("title", got.title),
                ("description", got.description),
                ("scene", got.scene),
                ("behavior", got.behavior),
                ("resources", got.resources),
                ("conditions", got.conditions),
                ("yourAttack", got.your_attack),
                ("theirAttack", got.their_attack),
                ("abilities", got.abilities),
                ("abilityDetails", got.ability_details),
                ("heart", got.heart),
            ] {
                let expected=e[key].as_str().unwrap();
                let expected=if key=="description" {
                    // Preserve the frozen fixture; apply only approved grammar corrections.
                    expected.replace("whom has", "who has").replace("It's head", "Its head")
                }else if matches!(key, "title" | "scene") && a.creature_kind.as_ref().is_some_and(|kind| kind == "wendigo") {
                    let level = a.conditions.get("monsterWendigoLevel").copied().unwrap_or(1.);
                    expected.replace(&format!("Wendigo level {level}"), "Wendigo")
                        .replace(&format!("wendigo level {level}"), "wendigo")
                }else if key=="conditions" {
                    expected.replace("Slow: acts every other turn","Slow")
                        .replace("Slowed: acts every other turn","Slowed")
                        .replace("Lucky: next attack","Lucky").replace("Unlucky: next attack","Unlucky")
                        .replace("Distracted: next attack","Distracted").replace("Stuck: next move escapes","Stuck")
                        .replace("Charging moonbeam: next normal action","Charging moonbeam")
                        .replace("Riptide: rooted","Riptide")
                        .replace("Squirming helplessly: outside habitat","Squirming helplessly")
                        .replace(" · ", ", ")
                }else if key=="resources" && a.id != r.player.id
                    && !corpse_core::half_here::is_clone(&a)
                    && !crate::monster_status_ui::energy_capable(r.simulation_revision.value_or(29.), &a) {
                    expected.split(" · Energy").next().unwrap().to_string()
                }else if key=="heart" {
                    // Presentation units changed, not the frozen heart reward.
                    // Compute this oracle from fixture numbers, independently
                    // of the live stat-presentation helpers.
                    expected.split(" · ").map(|part| {
                        if let Some(n)=part.strip_suffix(" Defense") {
                            format!("{:+} HP",n.parse::<f64>().unwrap()*6.)
                        }else{part.replace(" Offense"," Damage")}
                    }).collect::<Vec<_>>().join(" · ")
                }else{expected.to_string()};
                assert_eq!(actual, expected, "{} {key}", case["name"]);
            }
            assert_eq!(r, before);
        }
    }
    #[test]
    fn source_gas_exposure_copy() {
        let cases: serde_json::Value =
            serde_json::from_str(include_str!("../../../fixtures/inspection-ui-v48.json")).unwrap();
        for c in cases["gas"].as_array().unwrap() {
            let a: Actor = serde_json::from_value(c["actor"].clone()).unwrap();
            let gas = serde_json::from_value(c["presence"].clone()).unwrap();
            // Internal gas key remains breather; the display name follows Gasser.
            let expected = c["expected"].as_str().unwrap().replace("Breather gas", "Gasser gas");
            assert_eq!(gas_exposure(&base(), &a, &gas), expected);
        }
    }
    fn hidden_scene() -> (Run, usize, usize) {
        let mut r = base();
        r.player.conditions.clear();
        r.player.abilities.clear();
        r.player.active.clear();
        r.actors_at_mut(r.depth).clear();
        let f = r.floor_mut().unwrap();
        let x = f.width() - 2;
        let y = f.height() - 2;
        let at = y * f.width() + x;
        f.seen.fill(false);
        f.seen[at] = true;
        f.remembered_tiles = vec!["floor".into(); f.tiles.len()].into();
        f.remembered_substrates = vec!["earth".into(); f.tiles.len()].into();
        f.remembered_hazards = Default::default();
        f.lights.fill(-100.);
        assert!(!vision::observe_terrain(&r).unwrap().cells[at].current);
        (r, x, y)
    }
    #[test]
    fn r50_item_hover_ground_names_and_effects_are_known_without_identification() {
        let mut r = base();
        r.simulation_revision=50.0.into();r.player.abilities.clear();r.player.active.clear();r.player.conditions.clear();
        r.actors=Default::default();r.ground.clear();r.known_potions.clear();
        r.player.x=10.;r.player.y=10.;
        let f=r.floor_mut().unwrap();f.tiles.fill("floor".into());f.lights.fill(100.);f.seen.fill(true);
        f.doors=Field::Missing;f.portals=Field::Missing;f.environment=Field::Missing;
        for effect in corpse_core::revision50_potions::ORDINARY.into_iter().chain(["Veridian Sap"]) {
            let item=Item{id:900.,kind:"potion".into(),name:"Unidentified potion".into(),
                effect:effect.to_string().into(),identified:false.into(),..Default::default()};
            *r.ground_at_mut(r.depth)=vec![corpse_core::GroundItem{x:11.,y:10.,item,..Default::default()}];
            let before=serde_json::to_vec(&r).unwrap();
            let report=observe_tile(&r,11,10);let text=report.lines.join("\n");
            assert!(text.contains(corpse_core::revision50_item_knowledge::potion_name(effect).unwrap()),"{effect}: {text}");
            assert!(text.contains(&corpse_core::revision50_item_knowledge::potion_effect_description(effect,false).unwrap()));
            assert!(!text.contains("Unidentified")&&!text.contains("Identified when used"));
            assert!(hover_available(&report));assert!(report.item_hover.join("\n").contains(&corpse_core::revision50_item_knowledge::potion_effect_description(effect,false).unwrap()));
            let view=crate::observe::observe(&r);
            assert!(view.cells.iter().any(|c|c.x==11&&c.y==10&&c.label==corpse_core::revision50_item_knowledge::potion_name(effect).unwrap()));
            assert_eq!(observe_tile(&r,11,10),report);
            assert_eq!(serde_json::to_vec(&r).unwrap(),before);
        }
    }
    #[test]
    fn r50_item_hover_ground_painter_is_versioned_and_leaves_no_clip() {
        let mut r=base();r.simulation_revision=50.0.into();r.actors=Default::default();r.ground.clear();
        r.player.abilities.clear();r.player.active.clear();r.player.conditions.clear();r.player.x=10.;r.player.y=10.;
        let f=r.floor_mut().unwrap();f.tiles.fill("floor".into());f.lights.fill(100.);f.seen.fill(true);f.environment=Field::Missing;
        let item=Item{id:900.,kind:"potion".into(),name:"Unidentified potion".into(),effect:"healing".to_string().into(),..Default::default()};
        r.ground_at_mut(r.depth).push(corpse_core::GroundItem{x:11.,y:10.,item,..Default::default()});
        let report=observe_tile(&r,11,10);let mut p=Painter::new();p.clear([20,30,40]);let blank=p.pixels.clone();
        paint_hover(&report,&mut p);assert_ne!(p.pixels,blank);assert_eq!(p.clip,None);
        r.simulation_revision=49.0.into();let legacy=observe_tile(&r,11,10);assert!(!hover_available(&legacy));
        p.clear([20,30,40]);paint_hover(&legacy,&mut p);assert_eq!(p.pixels,blank);
    }
    #[test]
    fn r50_item_hover_remembered_properties_do_not_reveal_live_hidden_world() {
        let (mut r,x,y)=hidden_scene();r.simulation_revision=50.0.into();
        let remembered=Item{id:900.,kind:"potion".into(),name:"Unidentified potion".into(),
            effect:"healing".to_string().into(),identified:false.into(),..Default::default()};
        r.remembered_items.get_or_insert_with(Default::default).insert(r.depth.to_string(),
            vec![corpse_core::RunRememberedItemsEntryEntry{x:x as f64,y:y as f64,item:remembered.clone()}]);
        let before=observe_tile(&r,x,y);let text=before.lines.join("\n");
        assert_eq!(before.title,"Remembered items");assert!(text.contains("Potion of Healing")&&text.contains("50 HP"));
        assert!(hover_available(&before));assert!(before.item_hover[0].contains("may have moved"));
        let mut hidden=remembered;hidden.effect="discord".to_string().into();
        r.ground_at_mut(r.depth).push(corpse_core::GroundItem{x:x as f64,y:y as f64,item:hidden,..Default::default()});
        assert_eq!(observe_tile(&r,x,y),before);
        r.remembered_items=Field::Missing;
        let text=observe_tile(&r,x,y).lines.join("\n");assert!(!text.contains("Potion of Discord")&&!text.contains("Potion of Healing"));
    }
    #[test]
    fn hidden_live_terrain_items_actors_never_enrich_memory() {
        let (mut r, x, y) = hidden_scene();
        let remembered = corpse_core::equipment::make_equipment("Ring", 900.).unwrap();
        r.remembered_items
            .get_or_insert_with(Default::default)
            .insert(
                r.depth.to_string(),
                vec![corpse_core::RunRememberedItemsEntryEntry {
                    x: x as f64,
                    y: y as f64,
                    item: remembered.clone(),
                }],
            );
        let before = observe_tile(&r, x, y);
        assert_eq!(before.title, "Remembered items");
        assert!(before.scene.contains("Ring"));
        let original = r.clone();
        assert_eq!(observe_tile(&r, x, y), before);
        assert_eq!(r, original);
        let mut hidden = r.player.clone();
        hidden.id = 950.;
        hidden.x = x as f64;
        hidden.y = y as f64;
        hidden.name = "Hidden secret creature".into();
        hidden.hp = 999.;
        r.actors_at_mut(r.depth).push(hidden);
        let f = r.floor_mut().unwrap();
        let at = y * f.width() + x;
        f.tiles[at] = "water".into();
        f.substrates = vec!["sand".into(); f.tiles.len()].into();
        f.slime = vec![5.; f.tiles.len()].into();
        let mut new_item = remembered.clone();
        new_item.name = "Hidden secret item".into();
        new_item.enchantment = 99.0.into();
        r.ground_at_mut(r.depth).push(corpse_core::GroundItem {
            x: x as f64,
            y: y as f64,
            item: new_item,
            ..Default::default()
        });
        assert_eq!(observe_tile(&r, x, y), before);
        r.floor_mut().unwrap().remembered_tiles = Field::Missing;
        r.remembered_items = Field::Missing;
        let memory = observe_tile(&r, x, y);
        assert_eq!(memory.title, "Unclear memory");
        assert_eq!(
            memory.scene,
            "You have been here before, but cannot recall the ground."
        );
    }
    #[test]
    fn detected_items_keep_snapshot_identity_and_per_item_deduplication() {
        let (mut r, x, y) = hidden_scene();
        r.player.conditions.insert("magicSensitive".into(), 4.);
        let i = Item {
            id: 900.,
            name: "Hidden identity".into(),
            kind: "potion".into(),
            effect: "healing".to_string().into(),
            magic_nature: "good".to_string().into(),
            ..Default::default()
        };
        let j = Item {
            id: 901.,
            name: "Old heart".into(),
            kind: "heart".into(),
            ..Default::default()
        };
        r.detected_items
            .get_or_insert_with(Default::default)
            .insert(
                r.depth.to_string(),
                vec![
                    corpse_core::RunDetectedItemsEntryEntry {
                        x: x as f64,
                        y: y as f64,
                        item: i.clone(),
                    },
                    corpse_core::RunDetectedItemsEntryEntry {
                        x: x as f64,
                        y: y as f64,
                        item: j.clone(),
                    },
                ],
            );
        r.remembered_items
            .get_or_insert_with(Default::default)
            .insert(
                r.depth.to_string(),
                vec![corpse_core::RunRememberedItemsEntryEntry {
                    x: x as f64,
                    y: y as f64,
                    item: i,
                }],
            );
        let report = observe_tile(&r, x, y);
        assert_eq!(report.title, "Items");
        assert!(!report.scene.contains("You sense"));
        assert!(report.scene.contains("Old heart"));
        assert!(!report.scene.contains("healing"));
        assert_eq!(report.lines.len(), 4);
        r.player.conditions.clear();
        assert_eq!(observe_tile(&r, x, y).title, "Remembered items");
    }
    #[test]
    fn unheard_tile_inspection_ignores_banshee_sound_marker() {
        let (mut r, x, y) = hidden_scene();
        let remembered = observe_tile(&r, x, y);
        let mut a = r.player.clone();
        a.id = 999.;
        a.name = "Banshee".into();
        a.creature_kind = "banshee".to_string().into();
        a.x = x as f64;
        a.y = y as f64;
        a.conditions.insert("monsterAudibleX".into(), x as f64);
        a.conditions.insert("monsterAudibleY".into(), y as f64);
        a.conditions
            .insert("monsterAudibleUntil".into(), r.tick + 1.);
        r.actors_at_mut(r.depth).push(a);
        let report = observe_tile(&r, x, y);
        assert_eq!(report, remembered);
        r.floor_mut().unwrap().seen.fill(false);
        r.floor_mut().unwrap().remembered_tiles = Field::Missing;
        let unknown = observe_tile(&r, x, y);
        assert_eq!(unknown, Report::default());
    }
    #[test]
    fn drawer_paint_bounds_scroll_disclosure_and_repeat_open() {
        let mut p = Painter::new();
        let mut report = CreatureReport {
            title: "Observed creature".into(),
            description: "Authored flavor.".into(),
            behavior: "Hunting · Illumination 20".into(),
            resources: "Health 40/40 · Energy 50/50".into(),
            your_attack: "You cannot damage them.".into(),
            their_attack: "They cannot damage you.".into(),
            abilities: "An ability.".into(),
            ability_details: "A full explanation. ".repeat(100),
            heart: "Heart: none".into(),
            ..Default::default()
        }
        .report();
        let lines = wrapped(&report, &p, drawer_width(&report, &p));
        let row = lines.iter().position(|l| l.disclosure).unwrap();
        let Rect(x, y, w, _) = drawer_bounds(&report, &p);
        assert!(!click(&mut report, &p, 0, x - 1, y + 78 + row as i32 * 21));
        assert!(click(&mut report, &p, 0, x + 20, y + 78 + row as i32 * 21));
        assert!(report.details_open);
        assert!(scroll_line_count(&report, &p) > 0);
        assert!(close_hit_profile(&report,&p,x + drawer_bounds(&report,&p).2 - 20, y + 20));
        assert!(!close_hit_profile(&report,&p,x + drawer_bounds(&report,&p).2, y + 20));
        for _ in 0..10 {
            p.rect(
                0,
                0,
                crate::render::WIDTH as i32,
                crate::render::HEIGHT as i32,
                [93, 31, 113],
            );
            paint(&report, &mut p, 0);
            let Rect(x,y,w,h) = drawer_bounds(&report,&p);
            for (px, py) in [
                (x - 1, y),
                (x + w, y),
                (x, y - 1),
                (x, y + h),
                (1000, 300),
                (0, 748),
            ] {
                let at = (py as usize * crate::render::WIDTH + px as usize) * 4;
                assert_eq!(&p.pixels[at..at + 3], &[93, 31, 113]);
            }
            assert_eq!(p.clip, None);
            toggle_details(&mut report);
        }
    }
}

// Source combat projections: private actor copies, no resolver, RNG, log or
// lifecycle calls. Adjacency is an explicit inspection policy, never movement.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
struct Strike {
    chance: f64,
    minimum: f64,
    maximum: f64,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
struct Offhand {
    after_hit: Option<Strike>,
    after_miss: Option<Strike>,
    sequences: f64,
    intervening_effects: bool,
    stops_on_hit: bool,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
struct Attack {
    strike: Strike,
    defender_hp: f64,
    defender_max_hp: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    hanged_energy: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    hanged_surrender_main_cost: Option<[f64; 2]>,
    reason: Option<String>,
    offhand: Option<Offhand>,
}
fn allied(r: &Run, a: &Actor) -> bool {
    a.id == r.player.id || a.state == "ally"
}
fn hostile(r: &Run, a: &Actor, b: &Actor) -> bool {
    a.id != b.id && allied(r, a) != allied(r, b)
}
fn is_active(r: &Run, a: &Actor, name: &str) -> bool {
    active(owner(r, a), name)
}
fn surprise(r: &Run, a: &Actor, b: &Actor) -> bool {
    allied(r, a) && matches!(b.state.as_str(), "sleeping" | "wandering")
}
fn angel_ready(r: &Run, a: &Actor) -> bool {
    let round = r.tick
        + if r.resolving_tick.value_or(false) {
            0.
        } else {
            1.
        };
    ability(a, "The Number of Blood")
        && round % 5. == 0.
        && owner(r, a).conditions.get("angelUsedRound") != Some(&round)
}
fn strike_damage(
    r: &Run,
    a: &Actor,
    b: &Actor,
    base: f64,
    variance: f64,
    extra: f64,
    apply_surrender: bool,
) -> f64 {
    let mut n = base + extra;
    if surprise(r, a, b) {
        n *= if ability(a, "Silent Strike") { 6. } else { 3. }
    } else if cond(b, "paralyzed") > 0. {
        n *= 3.
    }
    if ability(a, "Drown")
        && r.floor().is_some_and(|f| {
            f.tiles
                .get(a.y as usize * f.width() + a.x as usize)
                .is_some_and(|s| matches!(s.as_str(), "water" | "shallow-water"))
        })
    {
        n *= 3.
    }
    if angel_ready(r, a) {
        n *= 2.
    }
    if corpse_core::divine_combat::blood_weapon_ready(r, a) {
        n *= 2.
    }
    let defense = combat::effective_stats(r, b);
    let pool = owner(r, b);
    // Share actual hit admission: own reserve first on R50+, main energy on legacy
    // runs, and the canonical owner's once-per-tick/endpoint eligibility checks.
    let surrender = corpse_core::divine_reactions::surrender_bonus(
        r, b, defense.defense, apply_surrender,
    );
    let mitigation = if has(a, "enemy:beast:armor-piercing") {
        0.
    } else {
        defense.dr + combat::adaptive_armor_dr(pool, a) + surrender
    };
    if has(b, "enemy:beast:sphinx") {
        0.
    } else {
        combat::tuned_damage_for_run(r, n * variance - mitigation, Some("attack"))
    }
}
fn strike_preview(r: &Run, a: &Actor, b: &Actor, base: f64, multiplier: f64, extra: f64) -> Strike {
    strike_preview_ranged(r, a, b, base, multiplier, extra, 0., 1.)
}
fn strike_preview_ranged(
    r: &Run,
    a: &Actor,
    b: &Actor,
    base: f64,
    multiplier: f64,
    extra: f64,
    range: f64,
    miss_multiplier: f64,
) -> Strike {
    strike_preview_accuracy(r, a, b, base, multiplier, extra, range, miss_multiplier, false)
}
fn strike_preview_accuracy(
    r: &Run,
    a: &Actor,
    b: &Actor,
    base: f64,
    multiplier: f64,
    extra: f64,
    range: f64,
    miss_multiplier: f64,
    normal_accuracy: bool,
) -> Strike {
    let stats = combat::effective_stats(r, a);
    let mut accuracy = stats.accuracy;
    if ability(a, "Shine") {
        accuracy += combat::integer_stat(vision::light(r, b));
    }
    let mut chance =
        combat::hit_chance_for_run(r, accuracy, combat::effective_stats(r, b).dodge, if normal_accuracy {0.} else {range}) * multiplier;
    let guaranteed = (surprise(r, a, b) && !(a.id == r.player.id && range > 0.))
        || angel_ready(r, a)
        || corpse_core::divine_combat::blood_weapon_ready(r, a);
    if guaranteed {
        chance = 1.
    }
    if !corpse_core::revision50::enabled(r) && is_active(r, b, "Missed Me")
        && owner(r, b).reactions.value_or(0.) > 0.
        && cond(owner(r, b), "reacted") == 0.
    {
        chance *= 0.5;
    }
    if miss_multiplier != 1. {
        chance = 1. - (1. - chance.clamp(0., 1.)) * miss_multiplier;
    }
    if cond(a, "unlucky") != 0. && !guaranteed {
        chance = 0.
    }
    if cond(a, "lucky") != 0. {
        chance = 1.
    }
    if cond(a, "distracted") != 0. {
        chance = 0.
    }
    if cond(b, "paralyzed") > 0. {
        chance = 1.
    }
    if hostile(r, a, b)
        && (is_active(r, b, "Turning the Wheel")
            || (range > 0. && (a.x - b.x).hypot(a.y - b.y) > 5. && is_active(r, b, "Not There")))
    {
        chance = 0.
    }
    if definition(a).is_some_and(|d| d.id == "hemogoblin-mech")
        && !a
            .monster_state
            .as_ref()
            .is_some_and(|s| s.pilot.as_ref().is_some())
    {
        chance = 0.
    }
    Strike {
        chance: chance.clamp(0., 1.),
        minimum: strike_damage(r, a, b, base, 0.75, extra, true),
        maximum: strike_damage(r, a, b, base, 1.25, extra, true),
    }
}
fn weapon_hands(r: &Run) -> (Option<&Item>, Option<&Item>) {
    if corpse_core::revision50::enabled(r) { return (None, None); }
    let find = |slot: &str| {
        r.inventory.iter().find(|i| {
            i.kind == "weapon"
                && !corpse_core::projectiles::is_bow(i)
                && i.equipped.as_ref().is_some_and(|s| s == slot)
        })
    };
    (find("hand1"), find("hand2"))
}
fn weapon_base(item: Option<&Item>, offense: f64) -> f64 {
    item.map_or(30., |i| i.damage.value_or(30.) + i.enchantment.value_or(0.))
        + offense * item.map_or(1., |i| i.offense_multiplier.value_or(1.))
}
fn ordinary_base(r: &Run, a: &Actor, offense: f64) -> f64 {
    if corpse_core::revision50::enabled(r)
        && (owner(r, a).id == r.player.id
            || (r.simulation_revision.value_or(29.) < 51. && cond(a, "miniMe") != 0.))
    { return corpse_core::revision50_player_attack::with_offense_for_run(r, offense); }
    // R51 independent copies preview their stored baseline, including old snapshots.
    if owner(r, a).id == r.player.id {
        30. + offense
    } else {
        combat::creature_attack_base(r.simulation_revision.value_or(29.), a, offense)
    }
}
fn preparation(r: &Run) -> (f64, f64, f64) {
    if corpse_core::revision50::enabled(r) { return (r.player.energy, 0., 1.); }
    let assault = is_active(r, &r.player, "Unyielding Assault") && r.player.energy >= 10.;
    let available = r.player.energy - if assault { 10. } else { 0. };
    let (fury, spent) = corpse_core::crafting::preview_fury_bonus(r, available);
    let energy = available - spent;
    (energy, fury, if assault { 2. } else { 1. })
}
fn blocked(r: &Run, a: &Actor, b: &Actor) -> Option<&'static str> {
    if !corpse_core::dreamwalking::same_plane(r, a, b) { return Some("different-plane"); }
    if corpse_core::dreamwalking::is_body(a) { return Some("sleeping-body"); }
    let pa = owner(r, a);
    let pb = owner(r, b);
    if pa.dead.value_or(false) || pa.hp <= 0. {
        return Some("attacker-dead");
    }
    if pb.dead.value_or(false) || pb.hp <= 0. {
        return Some("defender-dead");
    }
    if a.dead.value_or(false) || a.hp <= 0. {
        return Some("attacker-dead");
    }
    if half_here::is_clone(a) {
        return Some("nonattacking-clone");
    }
    if half_here::is_clone(b) && !r.actors_at(r.depth).iter().any(|p| p.id == b.id) {
        return Some("removed-clone");
    }
    if r.floor()
        .is_some_and(|f| !travel::habitat_valid(f, a, a.x, a.y))
    {
        return Some("stranded");
    }
    if b.dead.value_or(false) || b.hp <= 0. {
        return Some("defender-dead");
    }
    if definition(a).is_some_and(|d| d.id == "hemogoblin-mech")
        && !a
            .monster_state
            .as_ref()
            .is_some_and(|s| s.pilot.as_ref().is_some())
    {
        return Some("inactive-mech");
    }
    if has(a, "enemy:beast:hold-only") {
        return Some("harmless");
    }
    if has(a, "enemy:beast:rooted") && !corpse_core::man_eating_plant::is(a) {
        return Some("rooted");
    }
    if hostile(r, a, b) && is_active(r, b, "Turning the Wheel") {
        return Some("protected");
    }
    if r.status != "playing" {
        return Some("not-playing");
    }
    if cond(a, "paralyzed") > 0. {
        return Some("paralyzed");
    }
    if a.id == r.player.id {
        if cond(a, "riptide") != 0. && cond(a, "forcedMove") == 0. {
            return Some("immobilized");
        }
        if !travel::passable(r, a, b.x, b.y)
            || (cond(a, "forcedMove") == 0.
                && (has(a, "enemy:beast:rooted")
                    || r.floor().is_some_and(|f| {
                        !travel::habitat_valid(f, a, a.x, a.y)
                            || !travel::habitat_valid(f, a, b.x, b.y)
                    })))
        {
            return Some("inaccessible");
        }
    }
    None
}
/// Deliberately incomplete read-only combat context. Exact queried fields are
/// carried; replay/history/archive/log payloads are never cloned for a hover.
/// Must never be handed to a simulation resolver or persisted.
fn combat_view(r: &Run) -> Run {
    let mut view = Run {
        player: r.player.clone(),
        dreamwalking: r.dreamwalking.clone(),
        simulation_revision: r.simulation_revision.clone(),
        inventory: r.inventory.clone(),
        floors: r.floors.clone(),
        depth: r.depth,
        tick: r.tick,
        status: r.status.clone(),
        resolving_tick: r.resolving_tick.clone(),
        ..Run::default()
    };
    if let Some(actors) = r.actors.get(&r.depth.to_string()) {
        view.actors.insert(r.depth.to_string(), actors.clone());
    }
    view
}
/// Read-only main-bar payment at each damage endpoint, before Hanged converts
/// the remaining packet. Zero ordinary damage never triggers Surrender payment.
/// At most two existing strike/stat queries; no state, event or RNG mutation.
fn hanged_surrender_main_cost(
    r: &Run, a: &Actor, b: &Actor, base: f64, extra: f64,
) -> Option<[f64; 2]> {
    let pool = owner(r, b);
    if !corpse_core::hanged::protects(r, b)
        || has(a, "enemy:beast:armor-piercing")
        || !corpse_core::abilities::endpoint_active(r, b, corpse_core::divine_reactions::SURRENDER)
        || pool.conditions.get("surrenderTick") == Some(&r.tick)
    {
        return None;
    }
    let plan = corpse_core::revision50_ability_energy::plan_payment_with_soul(
        pool.ability_reserves.as_ref(), corpse_core::divine_reactions::SURRENDER,
        pool.energy, 8., r.simulation_revision.value_or(29.), corpse_core::soul_stone::energy(r,pool),
    ).ok()?;
    let main_cost = plan.actor_energy_spent();
    if main_cost == 0. { return None; }
    Some([0.75, 1.25].map(|variance| {
        if strike_damage(r, a, b, base, variance, extra, false) > 0. { main_cost } else { 0. }
    }))
}
fn project_attack(r: &Run, a: &Actor, b: &Actor) -> Attack {
    let pool = owner(r, b);
    let mut out = Attack {
        defender_hp: pool.hp.max(0.),
        defender_max_hp: pool.max_hp,
        hanged_energy: corpse_core::hanged::protects(r, b).then_some(pool.energy.max(0.)),
        ..Default::default()
    };
    if let Some(reason) = blocked(r, a, b) {
        out.reason = Some(reason.into());
        return out;
    }
    if corpse_core::revision50::enabled(r)
        && !corpse_core::hanged::enabled(r.simulation_revision.value_or(29.))
        && corpse_core::abilities::endpoint_active(r, b, "isheilah-missed-me")
        && owner(r, b).reactions.value_or(0.) > 0.
    {
        // A legal retreat replaces the attack; portal/forced-movement arrival
        // effects belong to simulation. Do not invent a probabilistic forecast.
        out.reason = Some("missed-me-retreat".into());
        return out;
    }
    let strike = if a.id == r.player.id {
        let mut view = combat_view(r);
        let (energy, fury, _) = preparation(r);
        view.player.energy = energy;
        let defender = if b.id == r.player.id { &view.player } else { b };
        let base = if corpse_core::revision50::enabled(r) {
            corpse_core::revision50_player_attack::base(r)
        } else {
            weapon_base(weapon_hands(r).0, combat::effective_stats(r, &r.player).offense)
        };
        out.hanged_surrender_main_cost = hanged_surrender_main_cost(
            &view, &view.player, defender, base, fury,
        );
        let mut strike = strike_preview(&view, &view.player, defender, base, 1., fury);
        if corpse_core::divine_reactions::nightmare_absorbs(&view, defender, Some(&view.player)) {
            strike.minimum = 0.;
            strike.maximum = 0.;
        }
        strike
    } else {
        let base = ordinary_base(r, a, combat::effective_stats(r, a).offense);
        out.hanged_surrender_main_cost = hanged_surrender_main_cost(r, a, b, base, 0.);
        strike_preview(r, a, b, base, 1., 0.)
    };
    out.strike = strike;
    if corpse_core::divine_reactions::nightmare_absorbs(r, b, Some(a)) {
        out.strike.minimum = 0.;
        out.strike.maximum = 0.;
    }
    out.offhand = offhand(r, a, b, strike.chance);
    out
}
fn offhand(r: &Run, a: &Actor, b: &Actor, chance: f64) -> Option<Offhand> {
    if corpse_core::revision50::enabled(r) { return None; }
    let player = a.id == r.player.id;
    let (main, second) = weapon_hands(r);
    if if player {
        second.is_none()
    } else {
        cond(a, "miniMe") == 0. || cond(a, "offhandDamage") <= 0.
    } {
        return None;
    }
    let offense = combat::effective_stats(r, a).offense;
    let primary = if player {
        weapon_base(main, offense)
    } else {
        ordinary_base(r, a, offense)
    };
    let secondary = if player {
        weapon_base(second, offense)
    } else {
        cond(a, "offhandDamage")
            + offense
                * a.conditions
                    .get("offhandOffenseMultiplier")
                    .copied()
                    .unwrap_or(1.)
    };
    let (energy, fury, sequences) = if player {
        preparation(r)
    } else {
        (a.energy, 0., 1.)
    };
    let mut initial = combat_view(r);
    if player {
        initial.player.energy = energy;
    }
    let ia = engine::actor(&initial, a.id).unwrap_or(a);
    let ib = engine::actor(&initial, b.id).unwrap_or(b);
    let target = owner(&initial, ib);
    let absorbed = corpse_core::divine_reactions::nightmare_absorbs(&initial, ib, Some(ia));
    let low = if absorbed {
        0.
    } else {
        strike_damage(&initial, ia, ib, primary, 0.75, fury, true)
    };
    let high = if absorbed {
        0.
    } else {
        strike_damage(&initial, ia, ib, primary, 1.25, fury, true)
    };
    let ragelight = if corpse_core::ragelight_rules::current(&initial) {
        let id = corpse_core::divine_rescues::RAGE;
        target.abilities.iter().any(|owned| owned == id)
            && corpse_core::revision50_ability_energy::can_pay(
                &initial, target.id, id, cond(target, "rageCost"),
            )
    } else {
        is_active(&initial, ib, "Rage at the Dying of the Light")
            && target.energy >= cond(target, "rageCost")
    };
    let revive = chance > 0.
        && high >= target.hp
        && (ragelight || ability(target, "Overflowing")
            || (is_active(&initial, ib, "You Shall Never Be Rid of Me")
                && cond(target, "pelianUsed") == 0.));
    let stops = chance > 0. && low >= target.hp && !revive;
    let intervening = revive
        || (is_active(&initial, ia, "Nova")
            && energy >= corpse_core::abilities::nova_attack_cost(initial.simulation_revision.value_or(29.)))
        || (chance > 0.
            && is_active(&initial, ia, "Erase Metaphysical")
            && energy >= 10.
            && !target.abilities.is_empty())
        || (is_active(&initial, ib, "Never Without a Fight") && target.energy >= 10.)
        || (chance > 0. && ability(ib, "I Hit Back") && cond(target, "hitBack") == 0.)
        || (chance < 1.
            && is_active(&initial, ib, "Are You Sure About That?")
            && target.reactions.value_or(0.) > 0.)
        || (chance > 0. && high > 0. && is_active(&initial, ib, "Float Away"))
        || is_active(&initial, ia, "Bonded By Unseen Threads")
        || is_active(&initial, ib, "Bonded By Unseen Threads");
    if intervening && !(stops && chance == 1.) {
        return Some(Offhand {
            sequences,
            intervening_effects: true,
            ..Default::default()
        });
    }
    let branch = |hit: bool, variance: f64| -> Strike {
        let mut view = combat_view(r);
        if player {
            view.player.energy = energy;
        }
        let aa = engine::actor(&view, a.id).unwrap_or(a).clone();
        let bb = engine::actor(&view, b.id).unwrap_or(b).clone();
        let owner_id = half_here::owner_id(&view, &aa);
        let target_id = half_here::owner_id(&view, &bb);
        let main_damage = if hit {
            strike_damage(&view, &aa, &bb, primary, variance, fury, true)
        } else {
            0.
        };
        let ordinary = if hit {
            strike_damage(&view, &aa, &bb, primary, variance, fury, false)
        } else {
            0.
        };
        let absorbed = hit
            && main_damage > 0.
            && corpse_core::divine_reactions::nightmare_absorbs(&view, &bb, Some(&aa));
        let angel = angel_ready(&view, &aa);
        let blood = corpse_core::divine_combat::blood_weapon_ready(&view, &aa);
        let miss = is_active(&view, &bb, "Missed Me")
            && owner(&view, &bb).reactions.value_or(0.) > 0.
            && cond(owner(&view, &bb), "reacted") == 0.;
        let surrender = hit
            && ordinary > 0.
            && is_active(&view, &bb, "Never Surrender")
            && owner(&view, &bb).conditions.get("surrenderTick") != Some(&r.tick)
            && owner(&view, &bb).energy >= 8.;
        if let Some(aa) = engine::actor_mut(&mut view, a.id) {
            for key in ["lucky", "unlucky", "distracted"] {
                aa.conditions.shift_remove(key);
            }
        }
        if miss {
            let t = engine::actor_mut(&mut view, target_id).unwrap();
            t.reactions = (t.reactions.value_or(0.) - 1.).into();
            t.conditions.insert("reacted".into(), 1.);
        }
        if angel {
            let round = r.tick
                + if r.resolving_tick.value_or(false) {
                    0.
                } else {
                    1.
                };
            let o = engine::actor_mut(&mut view, owner_id).unwrap();
            o.conditions.insert("angelUsed".into(), 1.);
            o.conditions.insert("angelUsedRound".into(), round);
        }
        if blood {
            engine::actor_mut(&mut view, owner_id)
                .unwrap()
                .conditions
                .shift_remove("bloodWeaponReady");
        }
        if hit {
            if surrender {
                let t = engine::actor_mut(&mut view, target_id).unwrap();
                t.energy -= 8.;
                t.conditions.insert("surrenderTick".into(), r.tick);
            }
            engine::actor_mut(&mut view, b.id)
                .unwrap()
                .conditions
                .shift_remove("paralyzed");
            let t = engine::actor_mut(&mut view, target_id).unwrap();
            if absorbed {
                t.nightmares = (t.nightmares.value_or(0.) - 1.).into();
            } else {
                let rem = t.hp % 1.;
                t.hp = (if rem == 0. { 1. } else { rem }).max(t.hp - main_damage);
            }
            let hp = t.hp;
            if target_id != b.id {
                engine::actor_mut(&mut view, b.id).unwrap().hp = hp;
            }
            let bb = engine::actor_mut(&mut view, b.id).unwrap();
            if ability(&aa, "Beat to Death") {
                let hits = cond(bb, "beatToDeathHits");
                bb.conditions.insert("beatToDeathHits".into(), hits + 1.);
            }
            if bb.state == "sleeping" {
                bb.state = "wandering".into()
            }
            if bb.state != "ally" && !has(bb, "enemy:beast:sphinx") {
                bb.state = "hunting".into()
            }
        }
        let aa = engine::actor(&view, a.id).unwrap();
        let bb = engine::actor(&view, b.id).unwrap();
        let mut result = strike_preview(&view, aa, bb, secondary, 0.5, 0.);
        if corpse_core::divine_reactions::nightmare_absorbs(&view, bb, Some(aa)) {
            result.minimum = 0.;
            result.maximum = 0.;
        }
        result
    };
    let mut hit_branches = Vec::new();
    if chance > 0. && !stops {
        hit_branches.push(branch(true, 0.75));
        hit_branches.push(branch(true, 1.25));
        if is_active(&initial, ib, "Never Surrender")
            && target.energy >= 8.
            && target.conditions.get("surrenderTick") != Some(&r.tick)
        {
            let activates = |v| strike_damage(&initial, ia, ib, primary, v, fury, false) > 0.;
            let low_activates = activates(0.75);
            if low_activates != activates(1.25) {
                let (mut l, mut h) = (0.75, 1.25);
                for _ in 0..48 {
                    let mid = (l + h) / 2.;
                    if activates(mid) == low_activates {
                        l = mid
                    } else {
                        h = mid
                    }
                }
                hit_branches.push(branch(true, l));
                hit_branches.push(branch(true, h));
            }
        }
    }
    Some(Offhand {
        after_hit: hit_branches.first().map(|first| Strike {
            chance: first.chance,
            minimum: hit_branches
                .iter()
                .map(|s| s.minimum)
                .fold(f64::INFINITY, f64::min),
            maximum: hit_branches
                .iter()
                .map(|s| s.maximum)
                .fold(f64::NEG_INFINITY, f64::max),
        }),
        after_miss: (chance < 1.).then(|| branch(false, 0.75)),
        sequences,
        intervening_effects: false,
        stops_on_hit: stops,
    })
}
fn attacks(r: &Run, a: &Actor) -> (Attack, Attack) {
    if matches!(a.state.as_str(), "ally" | "neutral" | "hunting") || a.id == r.player.id {
        return (
            project_attack(r, &r.player, a),
            project_attack(r, a, &r.player),
        );
    }
    let mut view = combat_view(r);
    let mut projected = a.clone();
    projected.state = "hunting".into();
    if let Some(entry) = view
        .actors_at_mut(r.depth)
        .iter_mut()
        .find(|b| b.id == a.id)
    {
        *entry = projected.clone();
    }
    (
        project_attack(&view, &view.player, &projected),
        project_attack(&view, &projected, &view.player),
    )
}
/// Reuse unrounded Health damage endpoints and current Health. Counts are
/// landed ordinary hits at the displayed matchup, not attempts or attack turns.
fn melee_kill_forecast(a: &Attack, yours: bool, minimum: f64, maximum: f64) -> String {
    if a.defender_hp <= 0. {
        return String::new();
    }
    let subject = if yours { "You kill it" } else { "They kill you" };
    if a.strike.chance <= 0. || a.strike.maximum <= 0. {
        return if yours { " You cannot kill it with this melee attack." }
            else { " They cannot kill you with this melee attack." }.into();
    }
    if maximum <= 0. {
        return " Hit count varies as Hanged drains Energy.".into();
    }
    let best = (a.defender_hp / maximum).ceil().max(1.);
    let count = if minimum <= 0. {
        format!("at least {best:.0} {}", if best == 1. { "hit" } else { "hits" })
    } else {
        let worst = (a.defender_hp / minimum).ceil().max(best);
        if best == worst {
            format!("{best:.0} {}", if best == 1. { "hit" } else { "hits" })
        } else {
            format!("{best:.0}–{worst:.0} hits")
        }
    };
    let conditional = if a.hanged_energy.is_some() { " at current Hanged protection" } else { "" };
    format!(" {subject} in {count}{conditional}.")
}

fn format_hover_melee(a: &Attack, yours: bool) -> String {
    use crate::creature_abilities_ui::hover::percent;
    if let Some(reason) = a.reason.as_deref() {
        return match reason {
            "harmless" | "rooted" | "inactive-mech" | "attacker-dead" => String::new(),
            "missed-me-retreat" => "Missed Me may evade the hit.".into(),
            "paralyzed" => "Paralyzed.".into(),
            "different-plane" => "Different plane.".into(),
            "stranded" => "Out of habitat.".into(),
            "out-of-reach" | "inaccessible" => "Out of reach.".into(),
            _ => format_attack(a, yours),
        };
    }
    if a.offhand.is_some() {
        return format_attack(a, yours);
    }
    if a.strike.maximum <= 0. {
        return format!("0% HP/hit.{}", melee_kill_forecast(a, yours, 0., 0.));
    }
    let mut n = [a.strike.minimum, a.strike.maximum];
    let mut energy = String::new();
    if let Some(nrg) = a.hanged_energy {
        let paid = a.hanged_surrender_main_cost.unwrap_or([0., 0.]);
        let low = corpse_core::hanged::split(a.defender_hp, nrg - paid[0], n[0]);
        let high = corpse_core::hanged::split(a.defender_hp, nrg - paid[1], n[1]);
        n = [low.hp, high.hp];
        energy = format!(" + {}–{} NRG (Hanged)", (low.energy + paid[0]).round(), (high.energy + paid[1]).round());
    }
    let (lo, hi) = (percent(n[0], a.defender_max_hp), percent(n[1], a.defender_max_hp));
    let damage = if lo == hi { hi } else { format!("{}–{hi}", lo.trim_end_matches('%')) };
    let count = melee_kill_forecast(a, yours, n[0], n[1]);
    format!("{:.0}% hit · {damage} HP/hit{energy}.{count}", a.strike.chance.clamp(0., 1.) * 100.)
}

fn format_attack(a: &Attack, yours: bool) -> String {
    if let Some(reason) = a.reason.as_deref() {
        let pair = match reason {
            "different-plane" => ("They are in another plane; your projection cannot touch them.", "They are in another plane and cannot touch your projection."),
            "missed-me-retreat" => (
                "They have a Missed Me reaction available and may retreat instead of taking this melee attack. If no legal retreat exists, the attack proceeds.",
                "You have a Missed Me reaction available and may retreat instead of taking this melee attack. If no legal retreat exists, the attack proceeds.",
            ),
            "sleeping-body" => ("Your sleeping body cannot attack.", "Your sleeping body cannot attack."),
            "out-of-reach" => ("They are out of reach.", "You are out of their reach."),
            "inactive-mech" => (
                "You cannot attack until piloted.",
                "They cannot attack until piloted.",
            ),
            "attacker-dead" => (
                "You cannot attack while dead.",
                "They cannot attack while dead.",
            ),
            "defender-dead" => ("They are already dead.", "You are already dead."),
            "paralyzed" => (
                "You cannot attack while paralyzed.",
                "They cannot attack while paralyzed.",
            ),
            "immobilized" => (
                "You cannot attack while held in place by Riptide.",
                "They cannot attack while held in place by Riptide.",
            ),
            "stranded" => (
                "You cannot attack outside your habitat.",
                "They cannot attack outside their habitat.",
            ),
            "nonattacking-clone" => ("This body cannot attack.", "This body cannot attack."),
            "removed-clone" => (
                "This body is no longer present.",
                "This body is no longer present.",
            ),
            "harmless" => (
                "You have no ordinary damaging attack.",
                "They have no ordinary damaging attack.",
            ),
            "rooted" => (
                "You cannot make an ordinary attack while rooted.",
                "They cannot make an ordinary attack while rooted.",
            ),
            "protected" => (
                "You cannot currently attack them through their protection.",
                "They cannot currently attack you through your protection.",
            ),
            "blocked-projectile" => (
                "Your projectile is blocked.",
                "Their projectile is blocked.",
            ),
            "inaccessible" => (
                "You cannot reach them from this terrain.",
                "They cannot reach you from their terrain.",
            ),
            "not-playing" => (
                "You cannot attack after the descent has ended.",
                "They cannot attack after the descent has ended.",
            ),
            _ => (
                "You cannot currently attack them.",
                "They cannot currently attack you.",
            ),
        };
        return if yours { pair.0 } else { pair.1 }.into();
    }
    let percent = |n: f64| (n / a.defender_max_hp * 100.).max(0.).round();
    let hit = (a.strike.chance.clamp(0., 1.) * 100.).round();
    if let Some(off) = &a.offhand {
        let strike = |s: Strike| {
            format!(
                "{}% hit · {}–{}% health/hit",
                (s.chance.clamp(0., 1.) * 100.).round(),
                percent(s.minimum),
                percent(s.maximum)
            )
        };
        let hits = if a.strike.maximum > 0. && a.strike.chance > 0. {
            (a.defender_hp / a.strike.maximum).ceil()
        } else {
            0.
        };
        let main = format!(
            "Main hand: {}{}",
            strike(a.strike),
            if hits > 0. {
                format!(
                    " · best: {hits} main {}",
                    if hits == 1. { "hit" } else { "hits" }
                )
            } else {
                String::new()
            }
        );
        let h = off.after_hit.map(strike);
        let m = off.after_miss.map(strike);
        let second = if off.intervening_effects {
            "Offhand: extra strike; hit chance and damage depend on intervening effects.".into()
        } else if off.stops_on_hit {
            m.as_ref()
                .map_or("Offhand: no strike; main hand is lethal.".into(), |s| {
                    format!("Offhand only after main miss: {s}")
                })
        } else if h.is_some() && m.is_some() && h != m {
            format!(
                "Offhand after main hit: {}\nOffhand after main miss: {}",
                h.unwrap(),
                m.clone().unwrap()
            )
        } else {
            format!("Offhand: {}", h.or(m.clone()).unwrap_or_default())
        };
        return format!(
            "{main}\n{second}{}{}",
            if off.intervening_effects || (off.stops_on_hit && m.is_none()) {
                ""
            } else {
                "\nOffhand requires both to survive."
            },
            if off.sequences > 1. {
                "\nUnyielding Assault: two sequences; first shown."
            } else {
                ""
            }
        );
    }
    if a.strike.maximum <= 0. {
        return if yours {
            "You cannot damage them."
        } else {
            "They cannot damage you."
        }
        .into();
    }
    if let Some(energy) = a.hanged_energy {
        let paid = a.hanged_surrender_main_cost.unwrap_or([0., 0.]);
        let low = corpse_core::hanged::split(a.defender_hp, energy - paid[0], a.strike.minimum);
        let high = corpse_core::hanged::split(a.defender_hp, energy - paid[1], a.strike.maximum);
        let subject = if yours { "You hit them" } else { "They hit you" };
        let count = melee_kill_forecast(a, yours, low.hp, high.hp);
        return format!("{subject} {hit}% of the time for {}–{} damage. With Hanged, this hit removes {}–{} HP and {}–{} main energy.{count}",
            crate::stat_presentation::whole_number(a.strike.minimum), crate::stat_presentation::whole_number(a.strike.maximum),
            crate::stat_presentation::whole_number(low.hp.min(a.defender_hp)), crate::stat_presentation::whole_number(high.hp.min(a.defender_hp)),
            crate::stat_presentation::whole_number(low.energy + paid[0]), crate::stat_presentation::whole_number(high.energy + paid[1]));
    }
    let count = melee_kill_forecast(a, yours, a.strike.minimum, a.strike.maximum);
    let range = format!(
        "{}–{}%",
        percent(a.strike.minimum),
        percent(a.strike.maximum)
    );
    if yours {
        format!("You hit {hit}% of the time and deal {range} of their health per hit.{count}")
    } else {
        format!("They hit you {hit}% of the time and deal {range} of your health per hit.{count}")
    }
}

#[cfg(test)]
#[path = "monster_hover_render_tests.rs"]
mod monster_hover_render_tests;

#[cfg(test)]
mod hover_tests {
    use super::*;
    #[test]
    fn melee_kill_forecast_uses_current_health_and_landed_damage() {
        let mut attack = Attack {
            strike: Strike { chance: 0.4, minimum: 6., maximum: 12. },
            defender_hp: 25., defender_max_hp: 100., ..Default::default()
        };
        assert_eq!(format_hover_melee(&attack, true), "40% hit · 6–12% HP/hit. You kill it in 3–5 hits.");
        assert_eq!(format_hover_melee(&attack, false), "40% hit · 6–12% HP/hit. They kill you in 3–5 hits.");
        assert!(format_attack(&attack, true).ends_with("You kill it in 3–5 hits."));
        attack.defender_hp = 6.;
        assert!(format_hover_melee(&attack, true).ends_with("You kill it in 1 hit."));
        attack.strike.minimum = 0.;
        assert!(format_hover_melee(&attack, false).ends_with("They kill you in at least 1 hit."));
        attack.strike.chance = 0.;
        assert!(format_hover_melee(&attack, true).ends_with("You cannot kill it with this melee attack."));
        attack.strike.maximum = 0.;
        assert_eq!(format_hover_melee(&attack, false), "0% HP/hit. They cannot kill you with this melee attack.");
    }

    #[test]
    fn live_creature_card_uses_both_actual_melee_matchups() {
        let mut run = crate::non_euclidean_ui::tests::scene();
        run.simulation_revision = 52.0.into();
        run.player.hp = 31.;
        run.player.stats.accuracy = 100.;
        let mut rat = corpse_core::population::create_actor_revision("rat", 891., 11., 10., false, 52.).unwrap();
        rat.state = "hunting".into();
        rat.hp = 17.;
        let (your, their) = attacks(&run, &rat);
        let details = creature(&run, &rat, None);
        let card = details.creature_card.unwrap();
        for (text, attack, subject) in [
            (card.your_melee, your, "You kill it"),
            (card.enemy_melee, their, "They kill you"),
        ] {
            assert!(attack.strike.minimum > 0. && attack.strike.chance > 0., "{attack:?}");
            let best = (attack.defender_hp / attack.strike.maximum).ceil();
            let worst = (attack.defender_hp / attack.strike.minimum).ceil();
            let expected = if best == worst {
                format!("{subject} in {best} {}.", if best == 1. { "hit" } else { "hits" })
            } else { format!("{subject} in {best}–{worst} hits.") };
            assert!(text.ends_with(&expected), "{text:?} did not end with {expected:?}");
        }
    }

    #[test]
    fn revision52_enemy_melee_heading_is_shared_without_changing_special_previews() {
        assert_eq!(ENEMY_MELEE_HEADING, "Enemy melee");
        // Both render paths use one label; their existing attack/special text is untouched.
        let binding = ["add(", "ENEMY_MELEE_HEADING,"].concat();
        assert_eq!(include_str!("inspection_ui.rs").matches(&binding).count(), 2);
        let p = Painter::new();
        for (reason, expected) in [
            ("inactive-mech", "They cannot attack until piloted."),
            ("harmless", "They have no ordinary damaging attack."),
            ("attacker-dead", "They cannot attack while dead."),
        ] {
            let attack = Attack { reason: Some(reason.into()), ..Default::default() };
            let their_attack = format_attack(&attack, false);
            assert_eq!(their_attack, expected);
            let report = CreatureReport { their_attack, ..Default::default() }.report();
            let lines = wrapped(&report, &p, drawer_width(&report, &p));
            assert_eq!(lines.iter().filter(|line| line.text == ENEMY_MELEE_HEADING).count(), 1);
            assert!(!lines.iter().any(|line| line.text == "Enemy attacks"));
            assert!(lines.iter().any(|line| line.text == expected));
        }
    }

    #[test]
    fn revision52_accuracy_preview_shares_ratio_range_and_bow_adjustment() {
        let mut r: Run = serde_json::from_str(include_str!("../../../fixtures/avatar-room-v1.json")).unwrap();
        r.simulation_revision = 52.0.into(); r.inventory.clear();
        r.player.conditions.clear(); r.player.abilities.clear(); r.player.active.clear();
        r.player.stats.accuracy = 20.;
        let enemy = Actor { id: 991., state: "hunting".into(), hp: 100., max_hp: 100.,
            stats: corpse_core::Stats { dodge: 20., ..Default::default() }, ..Default::default() };
        let before = serde_json::to_vec(&r).unwrap();
        assert_eq!(strike_preview(&r, &r.player, &enemy, 30., 1., 0.).chance, 0.5);
        for miss in [1., 0.5] {
            let expected = 1. - (1. - 0.5 * 0.9f64.powf(4.)) * miss;
            assert!((strike_preview_ranged(&r, &r.player, &enemy, 30., 1., 0., 4., miss).chance - expected).abs() < 1e-12);
        }
        assert_eq!(serde_json::to_vec(&r).unwrap(), before);
        r.simulation_revision = 51.0.into();
        assert_eq!(strike_preview(&r, &r.player, &enemy, 30., 1., 0.).chance, 0.65);
    }
    #[test]
    fn revision52_accuracy_preview_keeps_zero_stat_and_status_overrides() {
        let mut r: Run = serde_json::from_str(include_str!("../../../fixtures/avatar-room-v1.json")).unwrap();
        r.simulation_revision = 52.0.into(); r.inventory.clear();
        r.player.conditions.clear(); r.player.abilities.clear(); r.player.active.clear();
        r.player.stats.accuracy = 0.;
        let mut enemy = Actor { id: 991., state: "hunting".into(), hp: 100., max_hp: 100., ..Default::default() };
        assert_eq!(strike_preview(&r, &r.player, &enemy, 30., 1., 0.).chance, 0.);
        enemy.state = "wandering".into();
        assert_eq!(strike_preview(&r, &r.player, &enemy, 30., 1., 0.).chance, 1.);
        enemy.state = "hunting".into();
        r.player.conditions.insert("lucky".into(), 1.);
        assert_eq!(strike_preview(&r, &r.player, &enemy, 30., 1., 0.).chance, 1.);
        r.player.conditions.insert("distracted".into(), 1.);
        assert_eq!(strike_preview(&r, &r.player, &enemy, 30., 1., 0.).chance, 0.);
        enemy.conditions.insert("paralyzed".into(), 2.);
        assert_eq!(strike_preview(&r, &r.player, &enemy, 30., 1., 0.).chance, 1.);
    }
    #[test]
    fn revision50_missed_me_forecast_is_conditional_retreat_not_halved_odds() {
        let mut r: Run = serde_json::from_str(include_str!("../../../fixtures/avatar-room-v1.json")).unwrap();
        r.simulation_revision = 50.0.into(); r.inventory.clear(); r.player.conditions.clear();
        r.player.abilities = vec!["isheilah-missed-me".into()]; r.player.active = r.player.abilities.clone();
        r.player.reactions = 1.0.into(); r.player.stats.dodge = 0.0;
        let enemy = Actor { id: 991.0, x: r.player.x + 1.0, y: r.player.y,
            hp: 100.0, max_hp: 100.0, state: "hunting".into(), ..Default::default() };
        r.actors_at_mut(r.depth).clear(); r.actors_at_mut(r.depth).push(enemy.clone());
        let f = r.floor_mut().unwrap(); f.tiles.fill("floor".into());
        f.environment = Field::Missing; f.doors = Field::Missing;
        let before = serde_json::to_vec(&r).unwrap();
        assert_eq!(strike_preview(&r, &enemy, &r.player, 30.0, 1.0, 0.0).chance, 0.65);
        let forecast = project_attack(&r, &enemy, &r.player);
        assert_eq!(forecast.reason.as_deref(), Some("missed-me-retreat"));
        let text = format_attack(&forecast, false);
        assert!(text.contains("reaction available")); assert!(text.contains("If no legal retreat exists"));
        assert!(!text.contains('%'));
        assert_eq!(serde_json::to_vec(&r).unwrap(), before);
        r.player.reactions = 0.0.into();
        assert_ne!(project_attack(&r, &enemy, &r.player).reason.as_deref(), Some("missed-me-retreat"));
        r.player.reactions = 1.0.into(); r.simulation_revision = 46.0.into();
        assert_eq!(strike_preview(&r, &enemy, &r.player, 30.0, 1.0, 0.0).chance, 0.325);
    }
    #[test]
    fn revision50_melee_previews_share_greatsword_base_but_bow_stays_explicit() {
        let mut r: Run = serde_json::from_str(include_str!("../../../fixtures/avatar-room-v1.json")).unwrap();
        r.simulation_revision = 50.0.into(); r.inventory.clear();
        r.player.stats.offense = 20.0; r.player.conditions.clear();
        for (id, slot) in [(901.0, "hand1"), (902.0, "hand2")] {
            r.inventory.push(Item { id, kind: "weapon".into(), damage: 999.0.into(),
                equipped: slot.to_string().into(), ..Default::default() });
        }
        let mut copy = r.player.clone(); copy.id = 903.0;
        copy.conditions.insert("miniMe".into(), 1.0);
        copy.conditions.insert("offhandDamage".into(), 999.0);
        let before = serde_json::to_vec(&r).unwrap();
        assert_eq!(weapon_hands(&r), (None, None));
        assert_eq!(ordinary_base(&r, &r.player, 20.0), 85.0);
        assert_eq!(ordinary_base(&r, &copy, 20.0), 85.0);
        assert_eq!(preparation(&r), (r.player.energy, 0.0, 1.0));
        assert!(offhand(&r, &r.player, &copy, 1.0).is_none());
        assert!(offhand(&r, &copy, &r.player, 1.0).is_none());
        let bow = Item { kind: "weapon".into(), damage: 15.0.into(),
            offense_multiplier: 0.5.into(), ranged_weapon: "bow".to_string().into(),
            ..Default::default() };
        assert_eq!(weapon_base(Some(&bow), 20.0), 25.0);
        assert_eq!(serde_json::to_vec(&r).unwrap(), before);
        r.simulation_revision = 46.0.into();
        assert!(weapon_hands(&r).0.is_some());
        assert!(weapon_hands(&r).1.is_some());
        assert_eq!(ordinary_base(&r, &r.player, 20.0), 50.0);
    }
    #[test]
    fn nova_intervening_offhand_preview_uses_revision_funding_threshold() {
        for (revision, energy, intervenes) in [(44.,29.,false),(44.,30.,true),(45.,39.,false),(45.,40.,true)] {
            let mut r: Run = serde_json::from_str(include_str!("../../../fixtures/avatar-room-v1.json")).unwrap();
            r.simulation_revision = revision.into(); r.inventory.clear();
            r.player.abilities = vec!["anavani-nova".into()]; r.player.active = r.player.abilities.clone();
            r.player.conditions.clear(); r.player.energy = energy; r.player.stats.offense = 0.;
            r.inventory.push(Item {id:500.,name:"QA offhand".into(),kind:"weapon".into(),hands:1.0.into(),
                damage:0.0.into(),equipped:"hand2".to_string().into(),..Default::default()});
            let mut b = r.player.clone(); b.id = 1000.; b.x += 1.; b.state = "hunting".into();
            b.abilities.clear(); b.active.clear(); b.hp = 1000000.; b.max_hp = b.hp;
            *r.actors_at_mut(r.depth) = vec![b.clone()];
            let before = serde_json::to_value(&r).unwrap();
            let forecast = offhand(&r, &r.player, &b, 0.5).unwrap();
            assert_eq!(forecast.intervening_effects, intervenes, "revision={revision}, energy={energy}");
            assert_eq!(serde_json::to_value(&r).unwrap(), before);
        }
    }
    #[test]
    fn source_hover_geometry_80_cases() {
        let cases: serde_json::Value =
            serde_json::from_str(include_str!("../../../fixtures/hover-ui-v48.json")).unwrap();
        for c in cases.as_array().unwrap() {
            let t = &c["tile"];
            let v = &c["viewport"];
            let e = &c["expected"];
            let n = |v: &serde_json::Value, k: &str| v[k].as_i64().unwrap() as i32;
            let got = hover_bounds(
                (n(t, "left"), n(t, "top"), n(t, "right"), n(t, "bottom")),
                n(c, "height"),
                (n(v, "width"), n(v, "height")),
            );
            assert_eq!(got.0, e["left"].as_f64().unwrap().floor() as i32);
            assert_eq!(got.1, e["top"].as_f64().unwrap().floor() as i32);
            assert_eq!(got.2, n(e, "width"));
            assert_eq!(got.3, n(c, "height").min(n(e, "maxHeight")));
        }
    }
    #[test]
    fn resource_projection_preserves_clone_sphinx_and_infinity() {
        let mut r = corpse_core::storage::deserialize(include_str!(
            "../../../fixtures/avatar-room-v1.json"
        ))
        .unwrap();
        let mut a = r.player.clone();
        a.id = 777.;
        a.hp = 2.25;
        a.energy = 23.5;
        a.abilities = vec![
            "enemy:beast:sphinx".into(),
            "grisha-boundless-hunger".into(),
        ];
        a.active = vec!["anavani-nova".into()];
        r.inventory.clear();
        let meters = hover_resources(&r, &a);
        assert_eq!(meters[0].label, "Health · Invulnerable");
        assert_eq!(meters[0].value, None);
        assert_eq!(meters[1].maximum, None);
        assert_eq!(meters[1].reference, 100.);
        assert_eq!(meters[1].value, Some(23.5));
        a.conditions.insert("halfHereClone".into(), 1.);
        a.conditions.insert("halfHereOwner".into(), r.player.id);
        let shared = hover_resources(&r, &a);
        assert_eq!(shared.len(), 1);
        assert_eq!(shared[0].label, "Shares your Health and Energy");
    }
    #[test]
    fn hover_is_detached_bounded_and_has_no_disclosure_hitbox() {
        let mut p = Painter::new();
        p.rect(
            0,
            0,
            crate::render::WIDTH as i32,
            crate::render::HEIGHT as i32,
            [93, 31, 113],
        );
        let original = p.pixels.clone();
        paint_hover(&Report::default(), &mut p);
        assert_eq!(p.pixels, original);
        let report = CreatureReport {
            title: "Observed creature".into(),
            hover_available: true,
            description: "Authored flavor. ".repeat(200),
            ability_details: "FULL PRIVATE DISCLOSURE".repeat(100),
            hover_resources: vec![HoverResource {
                label: "Energy".into(),
                value: Some(50.),
                maximum: None,
                reference: 100.,
                color: [36, 223, 255],
            }],
            ..Default::default()
        }
        .report();
        let before = report.clone();
        for (width,height) in [(1280,800),(960,1200),(320,200)] {
            p.resize(width,height);
            p.set_responsive_canvas(true);
            p.clear([93,31,113]);
            let original=p.pixels.clone();
            let bounds=modal_ui::hover_bounds_painter(&p, i32::MAX);
            let native=p.logical_damage_rect(bounds.0,bounds.1,bounds.2,bounds.3).unwrap();
            let map=p.frame().map;
            assert_eq!(bounds.0+bounds.2,p.logical_width()-8);
            assert_eq!(bounds.1+bounds.3,map.1+map.3-8);
            assert!(bounds.0+bounds.2>p.hud_left());
            assert!(bounds.1>=8);
            paint_hover(&report, &mut p);
            assert_ne!(p.pixels,original);
            assert_eq!(p.clip,None);
            for (index,(after,before)) in p.pixels.chunks_exact(4).zip(original.chunks_exact(4)).enumerate() {
                if !native.contains(index%width,index/width) {assert_eq!(after,before);}
            }
        }
        assert_eq!(report, before);
        let mut dead = report.clone();
        dead.creature.as_mut().unwrap().hover_available = false;
        let pixels = p.pixels.clone();
        paint_hover(&dead, &mut p);
        assert_eq!(p.pixels, pixels);
    }
}
#[cfg(test)]
mod bow_tests {
    use super::*;
    #[test]
    fn source_141_bow_hover_forecasts() {
        let cases: serde_json::Value =
            serde_json::from_str(include_str!("../../../fixtures/targeting-ui-v48.json")).unwrap();
        for c in cases["bows"].as_array().unwrap() {
            let r: Run = serde_json::from_value(c["run"].clone())
                .unwrap_or_else(|e| panic!("{}: {e}", c["name"]));
            let before = r.clone();
            let a = r
                .actors_at(r.depth)
                .iter()
                .find(|a| a.id == c["actor"].as_f64().unwrap())
                .unwrap();
            let bow = r
                .inventory
                .iter()
                .find(|i| i.id == c["bow"].as_f64().unwrap())
                .unwrap();
            let trace = serde_json::from_value(c["trace"].clone()).unwrap();
            // Integer-only display was approved after the v48 forecast oracle.
            let original=c["expected"].as_str().unwrap();
            let expected=if let Some((chance, suffix))=original.strip_prefix("Bow shot: ").and_then(|rest| rest.split_once('%')) {
                format!("Bow shot: {:.0}%{suffix}",chance.parse::<f64>().unwrap().round())
            } else { original.to_string() };
            assert_eq!(
                bow_text(&r, bow, a, &trace),
                expected,
                "{}",
                c["name"]
            );
            assert_eq!(r, before);
        }
    }
}

#[cfg(test)]
mod appearance_tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn authored_inspector_scroll_disclosure_and_hover_share_resolved_geometry() {
        let mut p = Painter::new();
        let mut report = CreatureReport {
            title: "Observed creature".into(),
            description: "A detailed observed creature description with several wrapped lines. "
                .repeat(4),
            abilities: "One observed ability.".into(),
            ability_details:
                "Complete mechanics remain reachable through disclosure and scrolling. ".repeat(40),
            hover_available: true,
            ..Default::default()
        }
        .report();
        for appearance in [
            json!({}),
            json!({"ui":{"layout":{"rightSidebarWidth":600,"sidebarWidthPercent":40,"chronicleHeight":260,"tooltipMaxWidth":240,"borderWidth":4}},"typography":{"primary":{"fontSize":24,"lineHeight":1.8},"headings":{"fontSize":30},"tooltips":{"fontSize":24,"lineHeight":1.8}}}),
        ] {
            p.profile = crate::appearance_profile::Profile::from_value(appearance).unwrap();
            report.details_open = false;
            let Rect(bx, by, w, _) = drawer_bounds(&report, &p);
            assert!(close_hit_profile(&report, &p, bx + w - 20, by + 20));
            assert!(!close_hit_profile(&report, &p, bx + w, by + 20));
            let rows = wrapped(&report, &p, drawer_width(&report, &p));
            let disclosure = rows.iter().position(|r| r.disclosure).unwrap();
            let line = role_line(&p, Role::Primary, 15, 21);
            let scroll = disclosure.min(scroll_line_count(&report, &p));
            assert!(click(
                &mut report,
                &p,
                scroll,
                bx + 20,
                by + content_top(&p) + (disclosure-scroll) as i32 * line + line / 2
            ));
            assert!(report.details_open);
            assert!(scroll_line_count(&report, &p) > 0);
            p.clear([93, 31, 113]);
            let visible_scroll = scroll.min(scroll_line_count(&report, &p));
            paint(&report, &mut p, visible_scroll);
            let Rect(bx,by,w,h) = drawer_bounds(&report,&p);
            for (x, y) in [(bx - 1, by), (bx + w, by), (bx, by - 1), (bx, by + h)] {
                let at = (y as usize * crate::render::WIDTH + x as usize) * 4;
                assert_eq!(&p.pixels[at..at + 3], &[93, 31, 113]);
            }
            if let Ok(dir) = std::env::var("CORPSE_MODAL_SCREENSHOTS") {
                std::fs::create_dir_all(&dir).unwrap();
                let file = std::fs::File::create(std::path::Path::new(&dir).join(
                    if p.profile == crate::appearance_profile::Profile::default() {
                        "inspect-default.png"
                    } else {
                        "inspect-authored.png"
                    },
                ))
                .unwrap();
                let mut e = png::Encoder::new(
                    file,
                    crate::render::WIDTH as u32,
                    crate::render::HEIGHT as u32,
                );
                e.set_color(png::ColorType::Rgba);
                e.set_depth(png::BitDepth::Eight);
                e.write_header()
                    .unwrap()
                    .write_image_data(&p.pixels)
                    .unwrap();
            }
            let hover = modal_ui::hover_bounds_painter(&p, 1000);
            assert!(hover.2 <= p.profile.number("ui.layout.tooltipMaxWidth") as i32);
            let original = report.clone();
            paint_hover(&report, &mut p);
            assert_eq!(report, original);
        }
    }
}

#[cfg(test)]
mod supplied_terrain_tests {
    use super::*;
    fn assert_parity(r: &Run) {
        let before=serde_json::to_vec(r).unwrap();
        let view=crate::observe::observe(r);
        let terrain=view.terrain_snapshot.as_deref().unwrap();
        for (x,y) in [(10,10),(11,10),(12,10),(13,10),(14,10),(60,20),(usize::MAX,0)] {
            assert_eq!(observe_tile_with_terrain(r,x,y,terrain),observe_tile(r,x,y),"tile {x},{y}");
            assert_eq!(observe_bow_tile_with_terrain(r,x,y,0.,terrain),observe_bow_tile(r,x,y,0.),"bow tile {x},{y}");
        }
        let mut invalid=terrain.clone(); invalid.width+=1;
        assert_eq!(observe_tile_with_terrain(r,11,10,&invalid),observe_tile(r,11,10));
        assert_eq!(serde_json::to_vec(r).unwrap(),before);
    }
    #[test]
    fn supplied_terrain_matches_fresh_reports_including_hallucination_and_same_tick_changes() {
        let mut r=crate::non_euclidean_ui::tests::scene();
        r.simulation_revision=43.0.into();
        r.actors_at_mut(r.depth).push(corpse_core::population::create_actor_revision("rat",900.,13.,10.,false,43.).unwrap());
        assert_parity(&r);
        // Same-tick changes require a fresh descriptor; tick alone is not a key.
        let tick=r.tick;
        r.player.conditions.insert("hallucinating".into(),100.);
        r.player.conditions.insert("telepathic".into(),100.);
        assert_parity(&r);
        r.player.conditions.clear();
        let f=r.floor_mut().unwrap();let w=f.width();
        for y in 1..f.height()-1 {f.tiles[y*w+20]="wall".into();}
        f.seen.fill(false);f.remembered_tiles=Field::Missing;
        assert_parity(&r);
        assert_eq!(r.tick,tick);
    }
    #[test]
    fn supplied_terrain_matches_bow_forecast_fixture_and_hallucinated_variants() {
        let cases:serde_json::Value=serde_json::from_str(include_str!("../../../fixtures/targeting-ui-v48.json")).unwrap();
        for c in cases["bows"].as_array().unwrap() {
            let mut r:Run=serde_json::from_value(c["run"].clone()).unwrap();
            let id=c["actor"].as_f64().unwrap();let bow=c["bow"].as_f64().unwrap();
            let a=r.actors_at(r.depth).iter().find(|a|a.id==id).unwrap();let (x,y)=(a.x as usize,a.y as usize);
            for hallucinating in [false,true] {
                if hallucinating {r.simulation_revision=43.0.into();r.player.conditions.insert("hallucinating".into(),100.);}
                let before=serde_json::to_vec(&r).unwrap();let view=crate::observe::observe(&r);let terrain=view.terrain_snapshot.as_deref().unwrap();
                assert_eq!(observe_bow_tile_with_terrain(&r,x,y,bow,terrain),observe_bow_tile(&r,x,y,bow),"{}",c["name"]);
                assert_eq!(serde_json::to_vec(&r).unwrap(),before);
            }
        }
    }
    #[test]
    fn supplied_terrain_matches_dream_projection_and_half_here() {
        let mut r=crate::non_euclidean_ui::tests::scene();
        r.simulation_revision=43.0.into();
        let mut body=r.player.clone();body.id=901.;body.conditions.insert("phantasmiiBody".into(),1.);
        body.conditions.insert("halfHereOwner".into(),r.player.id);r.actors_at_mut(r.depth).push(body);
        r.dreamwalking=corpse_core::dreamwalking::State {active:true,depth:r.depth,body_id:Some(901.),anchor_x:r.player.x,anchor_y:r.player.y,..Default::default()}.into();
        corpse_core::dreamwalking::ensure_layer(&mut r);
        assert_parity(&r);
        let mut clone=r.player.clone();clone.id=902.;clone.x=14.;clone.y=10.;clone.conditions.insert("halfHereClone".into(),1.);clone.conditions.insert("halfHereOwner".into(),r.player.id);
        r.actors_at_mut(r.depth).push(clone);
        assert_parity(&r);
    }
}

#[cfg(test)]
mod revision51_rounding_tests {
    use super::*;
    #[test]
    fn revision51_previews_use_reduced_player_base_and_stored_copy_baselines() {
        let mut r:Run=serde_json::from_str(include_str!("../../../fixtures/avatar-room-v1.json")).unwrap();
        r.simulation_revision=51.0.into();r.inventory.clear();r.player.conditions.clear();
        r.player.abilities.clear();r.player.active.clear();r.player.stats.offense=20.;
        let fresh=corpse_core::mini_me::preview(&r,7.,7.);
        assert_eq!(ordinary_base(&r,&r.player,20.),71.5);
        assert_eq!(ordinary_base(&r,&fresh,20.),71.5);
        let mut saved=fresh.clone();saved.conditions.insert("weaponDamage".into(),45.);
        assert_eq!(ordinary_base(&r,&saved,20.),85.);
        let enemy=Actor{id:901.,stats:corpse_core::Stats{offense:20.,..Default::default()},..Default::default()};
        assert_eq!(ordinary_base(&r,&enemy,20.),30.);
        let bow=Item{kind:"weapon".into(),damage:15.0.into(),enchantment:3.0.into(),
            offense_multiplier:0.5.into(),ranged_weapon:"bow".to_string().into(),..Default::default()};
        assert_eq!(corpse_core::engine::player_weapon_strike_base(&r,&bow),23.5);
    }
    #[test]
    fn revision51_attack_and_gas_previews_share_packet_rounding() {
        let mut r:Run=serde_json::from_str(include_str!("../../../fixtures/avatar-room-v1.json")).unwrap();
        r.simulation_revision=51.0.into();r.player.abilities.clear();r.player.active.clear();r.player.conditions.clear();r.inventory.clear();
        let a=Actor{id:901.,hp:100.,max_hp:100.,state:"hunting".into(),..Default::default()};
        let b=Actor{id:902.,hp:100.,max_hp:100.,state:"hunting".into(),stats:corpse_core::Stats{dr:10.,..Default::default()},..Default::default()};
        *r.actors_at_mut(r.depth)=vec![a.clone(),b.clone()];
        assert_eq!(strike_damage(&r,&a,&b,30.,0.75,0.,false),6.);
        r.simulation_revision=50.0.into();assert_eq!(strike_damage(&r,&a,&b,30.,0.75,0.,false),7.);
        r.simulation_revision=51.0.into();r.player.max_hp=100.;
        r.inventory.push(Item{id:800.,name:"Ring of Corrosion Resistance".into(),kind:"ring".into(),effect:corpse_core::revision50_rings::CORROSION_RESISTANCE.to_string().into(),..Default::default()});
        let gas=corpse_core::GasPresence{r#type:"caustic".into(),..Default::default()};
        let before=r.clone();assert!(gas_exposure(&r,&r.player,&gas).contains("3 HP per normal turn"));assert_eq!(r,before);
    }
}

#[cfg(test)]
mod revision52_hanged_preview_tests {
    use super::*;
    #[test]
    fn hanged_forecast_uses_shared_energy_and_never_promises_a_retreat() {
        let mut r:Run=serde_json::from_str(include_str!("../../../fixtures/avatar-room-v1.json")).unwrap();
        r.simulation_revision=52.0.into();r.player.x=10.;r.player.y=10.;r.player.hp=1.;r.player.energy=8.;
        r.player.abilities=vec![corpse_core::hanged::ID.into()];r.player.active=r.player.abilities.clone();
        r.player.reactions=1.0.into();r.player.conditions.clear();r.inventory.clear();
        let mut enemy=r.player.clone();enemy.id=900.;enemy.x=11.;enemy.state="hunting".into();
        enemy.abilities.clear();enemy.active.clear();enemy.conditions.insert("weaponDamage".into(),20.);
        r.actors_at_mut(r.depth).clear();r.actors_at_mut(r.depth).push(enemy.clone());
        let f=r.floor_mut().unwrap();f.tiles.fill("floor".into());f.lights.fill(100.);f.doors=Field::Missing;
        let before=serde_json::to_string(&r).unwrap();let forecast=project_attack(&r,&enemy,&r.player);
        assert_ne!(forecast.reason.as_deref(),Some("missed-me-retreat"));assert_eq!(forecast.hanged_energy,Some(8.));
        let text=format_attack(&forecast,false);assert!(text.contains("With Hanged"),"{text}");
        assert!(text.contains("main energy"));assert!(!text.contains("could kill you in"));
        assert_eq!(before,serde_json::to_string(&r).unwrap());
        r.simulation_revision=51.0.into();assert_eq!(project_attack(&r,&enemy,&r.player).reason.as_deref(),Some("missed-me-retreat"));
    }
}

#[cfg(test)]
mod never_surrender_preview_tests {
    use super::*;
    use corpse_core::{divine_reactions as reactions, revision50_ability_energy as energy};

    fn room(revision: f64, reserve: Option<f64>, main_energy: f64) -> Run {
        let mut r: Run = serde_json::from_str(include_str!("../../../fixtures/avatar-room-v1.json")).unwrap();
        r.simulation_revision = revision.into();
        r.player.x = 10.; r.player.y = 10.; r.player.hp = 100.; r.player.max_hp = 100.;
        r.player.stats.defense = 12.; r.player.stats.dr = 0.; r.player.stats.dodge = 15.;
        r.player.energy = main_energy;
        r.player.abilities = vec![reactions::SURRENDER.into()];
        r.player.active = r.player.abilities.clone(); r.player.conditions.clear();
        r.player.ability_reserves = Field::Missing; r.player.ability_order = Field::Missing;
        r.player.equipment_abilities = Field::Missing;
        if let Some(value) = reserve {
            energy::initialize_reserve(&mut r.player, reactions::SURRENDER, 10., value).unwrap();
        }
        r.inventory.clear(); r.actors.clear(); r.ground.clear(); r.offers.clear();
        let f = r.floor_mut().unwrap(); f.tiles.fill("floor".into()); f.lights.fill(100.); f.seen.fill(true);
        f.environment = Field::Missing; f.doors = Field::Missing; f.portals = Field::Missing;
        f.non_euclidean = Field::Missing;
        let mut attacker = r.player.clone();
        attacker.id = 900.; attacker.x = 11.; attacker.name = "Audit attacker".into();
        attacker.state = "hunting".into(); attacker.abilities.clear(); attacker.active.clear();
        attacker.ability_reserves = Field::Missing; attacker.conditions.clear();
        attacker.stats.offense = 0.; attacker.stats.defense = 0.; attacker.stats.accuracy = 100.;
        attacker.conditions.insert("weaponDamage".into(), 40.);
        r.actors_at_mut(r.depth).push(attacker);
        r
    }

    fn range(r: &Run, defender: &Actor) -> [f64; 2] {
        let attacker = engine::actor(r, 900.).unwrap();
        [0.75, 1.25].map(|variance| strike_damage(r, attacker, defender, 40., variance, 0., true))
    }

    #[test]
    fn own_reserve_split_fallback_and_missing_reserve_match_hit_admission() {
        for revision in [50., 51., 52.] {
            for (reserve, main_energy, expected) in [
                (Some(10.), 0., [9., 19.]),
                (Some(3.), 5., [9., 19.]),
                (Some(0.), 8., [9., 19.]),
                (Some(7.), 0., [15., 25.]),
                (None, 100., [15., 25.]),
            ] {
                // Explicit weaponDamage=40 is already raw in R52; no post-DR halving.
                let expected = if revision == 52. { expected.map(|n| n * 2.) } else { expected };
                let r = room(revision, reserve, main_energy);
                let before = serde_json::to_vec(&r).unwrap();
                assert_eq!(range(&r, &r.player), expected, "revision={revision}, reserve={reserve:?}, main={main_energy}");
                let report = observe_tile(&r, 11, 10).creature.unwrap();
                assert!(report.their_attack.contains(&format!("{}–{}%", expected[0], expected[1])));
                assert_eq!(serde_json::to_vec(&r).unwrap(), before, "hover is read-only");
            }
        }
        for (reserve, main_energy, expected) in [
            (None, 8., [9., 19.]), (Some(10.), 0., [15., 25.]),
        ] {
            let r = room(49., reserve, main_energy);
            assert_eq!(range(&r, &r.player), expected, "legacy uses main energy only");
        }
    }

    #[test]
    fn spent_turn_and_toggle_state_match_hit_admission() {
        let mut r = room(52., Some(10.), 100.);
        r.player.conditions.insert("surrenderTick".into(), r.tick);
        assert_eq!(range(&r, &r.player), [30., 50.]);
        r.tick += 1.;
        assert_eq!(range(&r, &r.player), [18., 38.]);
        r.player.active.clear();
        assert_eq!(range(&r, &r.player), [30., 50.]);
    }

    #[test]
    fn half_here_uses_owner_reserve_but_sleeping_body_has_no_toggle() {
        let mut r = room(52., Some(10.), 0.);
        let mut body = r.player.clone(); body.id = 901.; body.active.clear();
        body.energy = 0.; body.ability_reserves = Field::Missing;
        body.conditions.insert("halfHereOwner".into(), r.player.id);
        body.conditions.insert("halfHereClone".into(), 1.);
        r.actors_at_mut(r.depth).push(body.clone());
        assert_eq!(range(&r, &body), [18., 38.]);
        r.dreamwalking = corpse_core::dreamwalking::State { active: true, depth: r.depth, ..Default::default() }.into();
        body.conditions.shift_remove("halfHereClone");
        body.conditions.insert("phantasmiiBody".into(), 1.);
        assert_eq!(range(&r, &body), [30., 50.]);
    }
}

#[cfg(test)]
mod never_surrender_hanged_preview_tests {
    use super::*;
    use corpse_core::{divine_reactions as reactions, revision50_ability_energy as energy};

    fn room(reserve: f64, main_energy: f64, defense: f64, base: f64) -> Run {
        let mut r: Run = serde_json::from_str(include_str!("../../../fixtures/avatar-room-v1.json")).unwrap();
        r.simulation_revision = 52.0.into(); r.inventory.clear(); r.actors.clear();
        r.player.abilities = vec![reactions::SURRENDER.into(), corpse_core::hanged::ID.into()];
        r.player.active = vec![reactions::SURRENDER.into()]; r.player.conditions.clear();
        r.player.ability_order = Field::Missing; r.player.equipment_abilities = Field::Missing;
        r.player.ability_reserves = Field::Missing;
        energy::initialize_reserve(&mut r.player, reactions::SURRENDER, 10., reserve).unwrap();
        r.player.x = 10.; r.player.y = 10.; r.player.hp = 1.; r.player.energy = main_energy;
        r.player.stats.defense = defense; r.player.stats.dr = 0.; r.player.stats.dodge = 15.;
        let f = r.floor_mut().unwrap(); f.tiles.fill("floor".into()); f.lights.fill(100.);
        f.environment = Field::Missing; f.doors = Field::Missing; f.portals = Field::Missing;
        f.non_euclidean = Field::Missing;
        let mut attacker = r.player.clone(); attacker.id = 900.; attacker.x = 11.;
        attacker.state = "hunting".into(); attacker.name = "Audit attacker".into();
        attacker.abilities.clear(); attacker.active.clear(); attacker.conditions.clear();
        attacker.ability_reserves = Field::Missing; attacker.hp = 100.;
        attacker.stats.offense = 0.; attacker.stats.accuracy = 100.;
        attacker.conditions.insert("weaponDamage".into(), base);
        r.actors_at_mut(r.depth).push(attacker);
        r
    }

    #[test]
    fn surrender_main_payment_precedes_hanged_and_total_energy_is_shown() {
        for (reserve, main, cost) in [(0., 8., 8.), (3., 5., 5.), (10., 8., 0.)] {
            let mut r = room(reserve, main, 12., 20.);
            let before = serde_json::to_vec(&r).unwrap();
            let forecast = project_attack(&r, engine::actor(&r, 900.).unwrap(), &r.player);
            assert_eq!(forecast.hanged_surrender_main_cost.unwrap_or([0., 0.]), [cost, cost]);
            let text = format_attack(&forecast, false);
            if cost > 0. {
                assert!(text.contains("removes 1–1 HP"), "{text}");
                assert!(text.contains(&format!("{main}–{main} main energy")), "{text}");
            } else {
                assert!(text.contains("removes 1–1 HP"), "{text}");
            }
            assert_eq!(serde_json::to_vec(&r).unwrap(), before);
            engine::attack(&mut r, 900., 0., 1.).unwrap();
            if cost > 0. { assert_eq!(r.status, "dead"); assert_eq!(r.player.hp, 0.); }
        }
    }

    #[test]
    fn payment_is_variance_specific_and_not_charged_when_already_used_or_off() {
        let mut r = room(0., 8., 12., 16.);
        r.player.stats.dr = 12.;
        let attacker = engine::actor(&r, 900.).unwrap();
        assert_eq!(hanged_surrender_main_cost(&r, attacker, &r.player, 16., 0.), Some([0., 8.]));
        r.player.conditions.insert("surrenderTick".into(), r.tick);
        let attacker = engine::actor(&r, 900.).unwrap();
        assert_eq!(hanged_surrender_main_cost(&r, attacker, &r.player, 16., 0.), None);
        r.player.conditions.clear(); r.player.active.clear();
        let attacker = engine::actor(&r, 900.).unwrap();
        assert_eq!(hanged_surrender_main_cost(&r, attacker, &r.player, 16., 0.), None);
    }

    #[test]
    fn armor_piercing_leaves_all_main_energy_for_hanged() {
        let mut r = room(0., 8., 12., 2.);
        engine::actor_mut(&mut r, 900.).unwrap().abilities.push("enemy:beast:armor-piercing".into());
        let forecast = project_attack(&r, engine::actor(&r, 900.).unwrap(), &r.player);
        assert_eq!(forecast.hanged_surrender_main_cost, None);
        assert!(format_attack(&forecast, false).contains("removes 0–1 HP"));
    }

    #[test]
    fn negative_defense_does_not_invent_payment_for_a_zero_ordinary_packet() {
        let r = room(0., 8., -12., 0.);
        let attacker = engine::actor(&r, 900.).unwrap();
        let forecast = project_attack(&r, attacker, &r.player);
        assert_eq!((forecast.strike.minimum, forecast.strike.maximum), (12., 12.));
        assert_eq!(forecast.hanged_surrender_main_cost, Some([0., 0.]));
        assert!(format_attack(&forecast, false).contains("8–8 main energy"));
    }
}

#[cfg(test)]
mod revision52_composite_accuracy_tests {
    use super::*;
    #[test]
    fn bow_forecast_uses_normal_accuracy_but_stays_ranged() {
        let mut r:Run=serde_json::from_str(include_str!("../../../fixtures/avatar-room-v1.json")).unwrap();
        r.simulation_revision=52.0.into();r.player.x=10.;r.player.y=10.;
        r.player.stats.accuracy=15.;r.player.abilities.clear();r.player.active.clear();
        r.player.conditions.clear();r.inventory.clear();
        let mut target=Actor{id:901.,x:11.,y:10.,hp:1000.,max_hp:1000.,state:"hunting".into(),
            stats:corpse_core::Stats{dodge:15.,..Default::default()},..Default::default()};
        for range in [1.,4.,10.] {
            target.x=10.+range;*r.actors_at_mut(r.depth)=vec![target.clone()];
            let shot=strike_preview_accuracy(&r,&r.player,&target,30.,1.,0.,range,1.,true);
            assert_eq!(shot.chance,0.5);
            for name in ["Bow","Composite bow"] {
                let item=corpse_core::equipment::make_equipment(name,950.).unwrap();
                assert!(corpse_core::projectiles::normal_bow_accuracy(&r,&item));
            }
            // Generic legacy projectile preview is unchanged.
            let regular=strike_preview_ranged(&r,&r.player,&target,30.,1.,0.,range,0.5);
            assert!((regular.chance-(0.5+0.25*0.9f64.powf(range))).abs()<1e-12);
        }
        r.player.stats.accuracy=0.;target.state="wandering".into();
        assert_eq!(strike_preview_accuracy(&r,&r.player,&target,30.,1.,0.,10.,1.,true).chance,0.);
    }
}

#[cfg(test)]
mod revision52_bow_tier_preview_tests {
    use super::*;
    #[test]
    fn target_forecast_doubles_composite_after_armor_and_rounding() {
        let mut r: Run=serde_json::from_str(include_str!("../../../fixtures/avatar-room-v1.json")).unwrap();
        r.simulation_revision=52.0.into(); r.player.x=10.; r.player.y=10.;
        r.player.stats.offense=0.; r.player.abilities.clear(); r.player.active.clear();
        r.player.conditions.clear(); r.inventory.clear();
        let target=Actor{id:901.,x:11.,y:10.,hp:1000.,max_hp:1000.,state:"hunting".into(),
            stats:corpse_core::Stats{dr:10.,..Default::default()},..Default::default()};
        *r.actors_at_mut(r.depth)=vec![target.clone()];
        r.inventory.push(Item{id:951.,kind:"ammo".into(),effect:"arrows".to_string().into(),
            quantity:2.0.into(),..Default::default()});
        let trace=crate::targeting_ui::Trace{path:vec![],stop_reason:crate::targeting_ui::StopReason::Target,possible_exits:vec![]};
        r.player.stats.accuracy=15.;
        for distance in [1.,4.,10.] {
            let mut target=target.clone(); target.x=10.+distance; target.stats.dodge=15.;
            *r.actors_at_mut(r.depth)=vec![target.clone()];
            for (name,range) in [("Bow","4–14 damage"),("Composite bow","8–28 damage")] {
                let mut bow=corpse_core::equipment::make_equipment(name,950.).unwrap();
                // R52 damage is melee-based, not stale enchantment/damage item fields.
                bow.damage=999.0.into(); bow.enchantment=999.0.into(); bow.offense_multiplier=999.0.into();
                r.inventory.retain(|item| item.id!=950.);r.inventory.push(bow.clone());
                let before=serde_json::to_vec(&r).unwrap();
                let text=bow_text_presented(&r,&bow,&target,&trace);
                assert!(text.contains(range),"{text}");
                assert!(text.contains("50% hit"),"{text}");
                assert_eq!(serde_json::to_vec(&r).unwrap(),before);
            }
        }
    }
}

#[cfg(test)]
mod integer_combat_presentation_tests {
    use super::*;
    #[test]
    fn fractional_hanged_forecast_rounds_only_the_displayed_endpoints() {
        let attack=Attack { strike:Strike {chance:0.483333333,minimum:2.49,maximum:4.51},
            defender_hp:1.25,defender_max_hp:12.5,hanged_energy:Some(100.),
            hanged_surrender_main_cost:Some([0.1,0.2]),..Default::default() };
        let before=attack.clone();
        let text=format_attack(&attack,false);
        assert!(text.contains("48% of the time for 2–5 damage"), "{text}");
        assert!(text.contains("0–0 HP and 9–17 main energy"), "{text}");
        assert_eq!(attack,before);
        assert!(!text.as_bytes().windows(3).any(|w|w[0].is_ascii_digit()&&w[1]==b'.'&&w[2].is_ascii_digit()), "{text}");
    }
}
