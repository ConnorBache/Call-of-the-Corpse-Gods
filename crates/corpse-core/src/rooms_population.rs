//! Materialize rooms-first placement receipts using the native actors and items.
use crate::{Actor, EncounterRecord, Floor, GroundItem, Item, Run};
use serde::Deserialize;
use serde_json::Value;
use std::{collections::{BTreeMap, HashSet, VecDeque}, sync::{Arc, OnceLock}};

pub(crate) const BIRTH_HP: &str = "roomsFirstBirthHp";
pub(crate) const REWARD: &str = "roomsFirstHeartBlessings";

#[derive(Deserialize)]
struct Placement {
    mobs: Vec<Mob>,
    loot: Vec<Loot>,
    objective: Option<Objective>,
    #[serde(default)]
    rooms: Vec<Room>,
    #[serde(default)]
    sphinx: Option<Sphinx>,
    #[serde(default)]
    partitions: Vec<String>,
}
#[derive(Deserialize)]
struct Room { part: usize, cells: Vec<[usize; 2]> }
#[derive(Deserialize)]
struct Sphinx { door: [usize;2], room: usize, ring_at: [usize;2] }
#[derive(Deserialize)]
struct Mob {
    species: String,
    at: [usize; 2],
    pack_instance: Option<usize>,
    #[serde(default)]
    guard_room: Option<usize>,
    scripted: bool,
    #[serde(default)]
    caged: bool,
    #[serde(default)]
    coven: bool,
    blessings: u32,
}
#[derive(Deserialize)]
struct Combat { hp: Option<f64>, offense: Option<f64> }

/// The same solo records drive the sidecar's horde payout arithmetic and
/// native rewards for any member of those species spawned by a quest later.
fn species_blessings(kind: &str) -> Option<u32> {
    #[derive(Deserialize)]
    struct Deck { hordes: Vec<Horde> }
    #[derive(Deserialize)]
    struct Horde { preset: Option<String>, members: Vec<Member>, blessings: u32 }
    #[derive(Deserialize)]
    struct Member { id: String }
    static TABLE: OnceLock<BTreeMap<String,u32>> = OnceLock::new();
    TABLE.get_or_init(|| {
        let deck:Deck = serde_json::from_str(include_str!(
            "../../../rooms-first/spawn-design/corpse-gods-hordes-active.json"
        )).expect("authored rooms-first horde deck");
        deck.hordes.into_iter().filter_map(|mut h| {
            (h.preset.as_deref()==Some("solo") && h.members.len()==1)
                .then(||(h.members.pop().unwrap().id,h.blessings))
        }).collect()
    }).get(kind).copied()
}

fn tune(a: &mut Actor, key: &str) {
    static TABLE: OnceLock<BTreeMap<String, Combat>> = OnceLock::new();
    let table = TABLE.get_or_init(|| serde_json::from_str(include_str!(
        "../../../rooms-first/spawn-design/rooms-first-combat-tuning.json"
    )).expect("authored rooms-first combat table"));
    if let Some(c) = table.get(key) {
        if let Some(hp) = c.hp { a.hp=hp; a.max_hp=hp; a.conditions.insert(BIRTH_HP.into(),hp); }
        if let Some(v) = c.offense { a.stats.offense=v; }
    }
}

#[derive(Deserialize)]
struct Loot {
    kind: String,
    id: String,
    #[serde(default)]
    tier: Option<u32>,
    at: [usize; 2],
    #[serde(default)]
    guard_room: Option<usize>,
}
#[derive(Deserialize)]
struct Objective {
    kind: String,
    at: [usize; 2],
    #[serde(default)]
    effigy: Option<[usize; 2]>,
}

fn cell(f: &Floor, [x, y]: [usize; 2]) -> Result<usize, String> {
    if x >= f.width() || y >= f.height() { return Err("Rooms-first placement outside floor".into()); }
    Ok(y * f.width() + x)
}

fn xy(f: &Floor, at: usize) -> (f64, f64) {
    ((at % f.width()) as f64, (at / f.width()) as f64)
}

fn on_floor(f: &Floor, at: usize, item: Item) -> GroundItem {
    let (x, y) = xy(f, at);
    GroundItem {x, y, item, ..Default::default()}
}

fn assign_id(r: &mut Run) -> f64 {
    let id = r.next_id;
    r.next_id += 1.;
    id
}

fn item(loot: &Loot, id: f64, revision: f64) -> Result<Item, String> {
    match loot.kind.as_str() {
        "potion" if loot.id == crate::outpost::CRYSTAL => Ok(crate::outpost::crystal(id)),
        "potion" if loot.id == crate::outpost::ELIXIR => Ok(crate::outpost::elixir(id)),
        "potion" => {
            let effect = match loot.id.as_str() {
                "caustic-gas" => "caustic gas",
                "fire-immunity" => "fire immunity",
                "confusing" => "confusion",
                other => other,
            };
            let named = matches!(effect, crate::loot_redesign::POWER | crate::loot_redesign::MAGICK);
            if !named && !crate::potions::supported(effect) { return Err(format!("Unknown rooms-first potion {effect}")); }
            let name = match effect {
                "power" => "Potion of Power".to_owned(),
                "magick" => "Potion of Magick".to_owned(),
                _ => format!("potion of {effect}"),
            };
            Ok(Item {id, name, kind: "potion".into(), glyph: "!".into(), effect: effect.to_owned().into(),
                identified: named.into(), ..Default::default()})
        },
        "amulet" if loot.guard_room.is_some() => {
            // The receipt supplies a floor reference, not the resulting tier.
            let depth = loot.tier.ok_or("Missing coven amulet depth")?;
            let mut item = crate::equipment::make_selected_amulet(&loot.id, id, revision)?;
            crate::revision52_amulet_tiers::initialize_coven_birth(&mut item,revision,depth)?;
            Ok(item)
        },
        "amulet" => {
            let mut item = crate::equipment::make_selected_amulet(&loot.id, id, revision)?;
            if loot.tier.unwrap_or(1) != 1 { return Err("Ordinary rooms-first amulets must begin at tier one".into()); }
            crate::revision52_amulet_tiers::initialize_birth(&mut item,revision,1)?;
            Ok(item)
        },
        "ordinary-ring" => {
            let mut item = Item {id,kind:"ring".into(),glyph:"=".into(),effect:loot.id.clone().into(),
                identified:true.into(),..Default::default()};
            item.name = crate::revision50_rings::display_name(&item).ok_or("Unknown rooms-first ring")?.into();
            Ok(item)
        },
        "ammo" if loot.id == "arrows" => Ok(crate::equipment::make_arrows(id,f64::from(loot.tier.unwrap_or(5)))),
        "food" if loot.id == "royal-honey" => Ok(crate::royal_honey::item(id)),
        "ring" => crate::power_rings::make_at_tier(id, &loot.id, loot.tier.unwrap_or(0))
            .ok_or_else(|| format!("Invalid rooms-first stat ring {} tier {:?}",loot.id,loot.tier)),
        "weapon" if loot.id == "composite-bow" => crate::equipment::make_equipment("Composite bow", id).map_err(|e|e.0),
        _ => Err(format!("Unknown rooms-first loot {}/{}",loot.kind,loot.id)),
    }
}

fn install_objective(r: &mut Run, f: &mut Floor, objective: Option<Objective>,
                     actors: &[Actor], ground: &mut Vec<GroundItem>, blocked: &mut HashSet<usize>) -> Result<(), String> {
    let expected = match f.depth as u32 {
        20 => Some("flesh-administrator"),
        30 => Some("pearl-of-the-flesh"),
        40 => Some("portal-to-apollyon"),
        _ => None,
    };
    if objective.as_ref().map(|o|o.kind.as_str()) != expected {
        return Err(format!("Missing or incorrect rooms-first objective on floor {}",f.depth));
    }
    let Some(o) = objective else { return Ok(()) };
    let at = cell(f,o.at)?;
    if o.kind == crate::finale::BOSS_KIND {
        let (x,y) = xy(f,at);
        if actors.iter().filter(|a| crate::finale::is_boss(a)).count() != 1
            || !actors.iter().any(|a| crate::finale::is_boss(a) && a.x == x && a.y == y) {
            return Err("Rooms-first Administrator objective must have exactly one actor".into());
        }
        return Ok(());
    }
    let dry = |at: usize| matches!(f.tiles[at].as_str(),"floor"|"grass");
    if !dry(at) || !blocked.insert(at) { return Err("Rooms-first objective tile obstructed".into()); }
    if o.kind == "pearl-of-the-flesh" {
        let effigy = cell(f,o.effigy.ok_or("Rooms-first Pearl is missing effigy")?)?;
        if (at % f.width()).abs_diff(effigy % f.width()) + (at / f.width()).abs_diff(effigy / f.width()) != 1
            || !dry(effigy) || !blocked.insert(effigy) {
            return Err("Rooms-first effigy must be adjacent to altar and unobstructed".into());
        }
        f.apollyon_landmark = crate::apollyon_features::Landmark::Pearl {altar:at,effigy}.into();
        ground.push(on_floor(f,at,crate::apollyon::make_pearl(assign_id(r))));
    } else {
        f.apollyon_landmark = crate::apollyon_features::Landmark::Portal {at}.into();
    }
    Ok(())
}

/// Shortest same-floor strides from this Inventor. Traverse closed doors,
/// use the usual diagonal rule and spatial exits, and never rely on a
/// lethal tile or on dropping to another floor. Temporary actors do not
/// change the terrain distance. No simulation turns or RNG draws.
fn inventor_walking_distances(r: &Run, f: &Floor, a: &Actor) -> Vec<usize> {
    use crate::{movement::{diagonal_step_allowed, DIRECTIONS}, portals};
    let w = f.width();
    let n = f.tiles.len();
    let start = a.y as usize * w + a.x as usize;
    let mut dist = vec![usize::MAX; n];
    let grates: HashSet<_> = f.grates.as_ref().into_iter().flatten().map(|&at| at as usize).collect();
    let allowed: Vec<_> = (0..n).map(|at| {
        let (x, y) = xy(f, at);
        !matches!(f.tiles[at].as_str(), "wall" | "tree" | "grate" | "lava" | "chasm" | "mouth" | "pit")
            && !grates.contains(&at)
            && !crate::revision51_stairs::blocked_cell(r, a, f, at)
            && !crate::borge::solid_at(f, x, y)
            && !crate::epidite::solid_at(f, x, y)
            && crate::ichor::habitat_path_allowed(f, a, at)
    }).collect();
    let exits: Vec<_> = (0..n).map(|at| portals::exits(f, at)).collect();
    let ordered: HashSet<_> = portals::ordered_pairs(f).iter().flat_map(|&(a,b)| [(a,b),(b,a)]).collect();
    let mut queue = VecDeque::from([start]);
    dist[start] = 0;
    while let Some(from) = queue.pop_front() {
        let src = portals::point(f, from);
        for delta in DIRECTIONS {
            let dst = crate::movement::Point { x: src.x + delta.x, y: src.y + delta.y };
            let Some(entry) = portals::cell(f, dst.x as f64, dst.y as f64) else { continue; };
            if !allowed[entry] || !diagonal_step_allowed(&f.tiles, w, src, dst, false) { continue; }
            let arrivals = if ordered.contains(&(from, entry)) {
                std::slice::from_ref(&entry)
            } else { exits[entry].as_slice() };
            if arrivals.iter().any(|&at| !allowed[at]) { continue; }
            for &at in arrivals {
                if dist[at] == usize::MAX {
                    dist[at] = dist[from] + 1;
                    queue.push_back(at);
                }
            }
        }
    }
    dist
}

fn place_linked_mechs(r: &mut Run, f: &Floor, actors: &mut Vec<Actor>, ground: &[GroundItem],
    blocked: &mut HashSet<usize>, revision: f64) -> Result<(), String> {
    use crate::{monster_inventor, portals};
    let inventors: Vec<_> = actors.iter().enumerate()
        .filter_map(|(i, a)| monster_inventor::is_inventor(a).then_some(i)).collect();
    if inventors.is_empty() { return Ok(()); }
    let fixture_cells = crate::spawn_heatmap::fixture_cells(f);
    for at in actors.iter().filter(|a| !a.dead.value_or(false)
        && crate::dreamwalking::physical(r, a)).filter_map(|a| portals::cell(f, a.x, a.y))
        .chain(ground.iter().filter_map(|g| portals::cell(f, g.x, g.y)))
        .chain(f.rooms_first_up_approach.as_ref().copied())
        .chain(fixture_cells)
        .collect::<Vec<_>>() {
        blocked.extend(portals::aliases(f, at));
    }
    for i in inventors {
        let dist = inventor_walking_distances(r, f, &actors[i]);
        let at = (0..f.tiles.len()).filter(|&at| dist[at] != usize::MAX && dist[at] > 0
            && !blocked.contains(&at)
            && !matches!(f.tiles[at].as_str(), "mouth" | "acid" | "water" | "brimstone")
            && !crate::terrain_runtime::hellfire_at(f, at))
            // Take the smallest grid index when two cells have equal distance.
            .max_by_key(|&at| (dist[at], std::cmp::Reverse(at)))
            .ok_or("No free reachable cell for an Inventor's linked Mech")?;
        blocked.extend(portals::aliases(f, at));
        let (x, y) = xy(f, at);
        let mut mech = crate::population::create_actor_revision("hemogoblin-mech", assign_id(r), x, y, false, revision)?;
        crate::balance52::apply_new_actor_kind(&mut mech, "hemogoblin-mech", f.depth, revision);
        crate::enemy_traits::apply_enemy_birth_rules(r, &mut mech);
        crate::enemy_energy::initialize(r, &mut mech);
        if let Some(reward) = species_blessings("hemogoblin-mech") {
            mech.conditions.insert(REWARD.into(), f64::from(reward));
        }
        tune(&mut mech, "hemogoblin-mech");
        mech.state = "neutral".into();
        monster_inventor::link(&mut actors[i], &mut mech);
        actors.push(mech);
    }
    Ok(())
}

/// Linear in placement payload plus native per-fixture initialization (see
/// rooms-first implementation notes). No gameplay RNG draws, no resampling a
/// chosen horde or item coordinate, and no legacy ordinary population pass.
pub(crate) fn install(r: &mut Run, f: &mut Floor, payload: &Value) -> Result<(), String> {
    install_classified(r,f,payload).map_err(|e|e.to_string())
}

#[derive(Debug)]
pub(crate) enum InstallError { BorgeLayout, DreamLayout, Other(String) }
impl From<String> for InstallError { fn from(s:String)->Self { Self::Other(s) } }
impl From<&str> for InstallError { fn from(s:&str)->Self { Self::Other(s.to_owned()) } }
impl std::fmt::Display for InstallError {
    fn fmt(&self, f:&mut std::fmt::Formatter<'_>)->std::fmt::Result{
        match self { Self::BorgeLayout=>f.write_str("No safe rooms-first cell for Borge"), Self::DreamLayout=>f.write_str("Insufficient reachable cells for required dream population"), Self::Other(s)=>f.write_str(s) }
    }
}
pub(crate) fn install_classified(r: &mut Run, f: &mut Floor, payload: &Value) -> Result<(), InstallError> {
    let Placement {mobs, loot, objective, rooms, sphinx, partitions} = serde_json::from_value(payload.clone()).map_err(|e|e.to_string())?;
    let revision = r.simulation_revision.value_or(52.);
    let mut rng = crate::population::population_random(&format!("{}:floor:{}:rooms-first-birth",r.seed,f.depth));
    let mut actors = Vec::with_capacity(mobs.len());
    let mut ground = Vec::with_capacity(loot.len());
    let mut blocked = HashSet::new();
    let mut actor_kinds = Vec::with_capacity(actors.capacity());
    let mut packs = BTreeMap::<usize,(Vec<f64>,Vec<String>)>::new();
    let mut outpost_rooms = BTreeMap::new();
    let mut outpost_hearts = BTreeMap::new();
    for m in mobs {
        let at = cell(f,m.at)?;
        if !blocked.insert(at) || matches!(f.tiles[at].as_str(), "up"|"down"|"wall"|"tree"|"pit") {
            return Err(format!("Illegal rooms-first position for {}: {:?}",m.species,m.at).into());
        }
        let (x,y) = xy(f,at);
        let mut a = if m.species == crate::finale::BOSS_KIND {
            crate::finale::administrator_revision(assign_id(r),x,y,revision)
        } else {
            crate::population::create_population_actor_revision(&mut r.next_id,f,&m.species,at,false,&mut rng,revision)?
        };
        if m.caged {a.heartless = false.into();}
        if let Some(room) = m.guard_room {
            if !outpost_rooms.contains_key(&room) {
                let room_cells=rooms.get(room).ok_or("Invalid outpost room index")?.cells.iter()
                    .map(|&p|cell(f,p)).collect::<Result<Vec<_>,String>>()?;
                outpost_rooms.insert(room,crate::outpost::GuardRoom::new(f,room_cells));
            }
            a.conditions.insert(crate::outpost::ROOM.into(), f.depth*10000.0+(room+1) as f64);
            a.state="wandering".into();
            let remaining=outpost_hearts.entry(room).or_insert(crate::outpost::HEART_LIMIT);
            if m.coven {
                if m.species != crate::outpost::WITCH {
                    if !crate::witch::SUMMONS.contains(&m.species.as_str()) {
                        return Err("Invalid coven summon".into());
                    }
                    a.heartless=true.into();
                    a.conditions.insert("witchSummoned".into(),1.);
                }
            } else if crate::outpost::heartless(&m.species,remaining) {
                a.heartless=true.into();
            }
        }
        if let Some(reward) = species_blessings(&m.species) {
            if reward != m.blessings { return Err(format!("Incorrect rooms-first heart payout for {}",m.species).into()); }
            a.conditions.insert(REWARD.into(),f64::from(reward));
        } else if !m.scripted { return Err(format!("Missing rooms-first heart payout for {}",m.species).into()); }
        if m.species == "sphinx" {
            let k = crate::population::create_actor_revision("killspawn",0.,0.,0.,false,revision)?;
            a.stats.offense = k.stats.offense;
            a.stats.accuracy = k.stats.accuracy;
            a.heartless = true.into();
        }
        if !m.scripted {
            if let Some(pack) = m.pack_instance {
                let (ids,kinds) = packs.entry(pack).or_default();
                ids.push(a.id);
                kinds.push(m.species.clone());
            }
        }
        actor_kinds.push(m.species);
        actors.push(a);
    }
    for p in loot {
        let at = cell(f,p.at)?;
        if !blocked.insert(at) || !matches!(f.tiles[at].as_str(),"floor"|"grass"|"shallow-water") {
            return Err(format!("Illegal rooms-first loot position: {:?}",p.at).into());
        }
        let i = item(&p,assign_id(r),revision)?;
        if let Some(room)=p.guard_room{
            let site=outpost_rooms.get_mut(&room).ok_or("Reward has no outpost")?;
            if site.crystal_id.is_some() || site.amulet_id.is_some() || site.queen_id.is_some() {
                return Err("Duplicate outpost reward".into());
            }
            if i.kind=="amulet" && p.tier==Some(f.depth as u32) {
                site.amulet_id=Some(i.id);
            } else if crate::outpost::reward(&i) {
                site.crystal_id=Some(i.id);
            } else { return Err("Invalid outpost reward link".into()); }
        }
        if p.id == "composite-bow" { r.composite_bow_generated = true.into(); }
        ground.push(on_floor(f,at,i));
    }
    if !outpost_rooms.is_empty(){f.outpost_rooms=outpost_rooms.into();}
    install_objective(r,f,objective,&actors,&mut ground,&mut blocked)?;
    if let Some(s) = sphinx {
        let door = cell(f,s.door)?;
        let reward = cell(f,s.ring_at)?;
        let (x,y) = xy(f,door);
        let cells = rooms.get(s.room).ok_or("Invalid guarded room index")?.cells.iter()
            .map(|&p| cell(f,p).map(|at|at as f64)).collect::<Result<Vec<_>,String>>()?;
        f.sphinx_room = crate::FloorSphinxRoom {x,y,cells,reward_cells:vec![reward as f64]}.into();
    }
    if !packs.is_empty() {
        let always = packs.values().map(|(_,kinds)| kinds.iter().any(|species|
            crate::population::catalog().awake.get(species)==Some(&true))).collect::<Vec<_>>();
        let sleeping = crate::population::choose_sleep_states(&always,&mut crate::population::population_random(
            &format!("{}:floor:{}:rooms-first-horde-sleep",r.seed,f.depth)));
        let actor_indices = actors.iter().enumerate().map(|(i,a)|(a.id.to_bits(),i)).collect::<std::collections::HashMap<_,_>>();
        f.encounters = packs.into_values().enumerate().map(|(i,(ids,kinds))| {
            let asleep = sleeping[i];
            if asleep {
                for who in &ids {
                    let actor = &mut actors[actor_indices[&who.to_bits()]];
                    if actor.state == "wandering" { actor.state="sleeping".into(); }
                }
            }
            let score = crate::population::encounter_score(f.depth,&kinds)?;
            Ok(EncounterRecord {id:(i+1) as f64, kind:"horde".to_owned().into(), score,
                danger:crate::population::encounter_danger(f.depth,score).into(),
                floor_threat:crate::population::floor_threat(f.depth), sleeping:asleep,
                leader_id:ids[0].into(), follower_ids:ids[1..].to_vec().into(),actor_ids:ids,
                setup_indices:vec![]})
        }).collect::<Result<Vec<_>,String>>()?.into();
    }

    blocked.extend(crate::spawn_heatmap::fixture_cells(f));
    blocked.extend(f.portals.as_ref().into_iter().flatten().flat_map(|p| [p.a,p.b]));
    for pocket in f.non_euclidean.as_ref().into_iter().flatten().chain(f.speed_up.as_ref().into_iter().flatten()) {
        blocked.extend(pocket.cells.iter().copied());
        blocked.extend(pocket.groups.iter().map(|g| g.destination));
    }
    if let Some(map)=f.rooms_first_trap_doors.as_ref() {
        for (&lever,cells) in map {
            blocked.insert(lever);
            blocked.extend(cells.iter().copied());
            blocked.extend(crate::generation::cardinal_neighbors(lever,f.width(),f.height()));
        }
    }
    for at in crate::cleansing_rooms::fixtures(f) {
        blocked.insert(at);
        if crate::cleansing_rooms::lever_at(f,at) {
            blocked.extend(crate::generation::cardinal_neighbors(at,f.width(),f.height()));
        }
    }
    if r.rooms_first_obsidian_birth.value_or(false) {
        blocked.extend((0..f.tiles.len()).filter(|&at|crate::obsidian::wall_at(f,at)));
    }
    install_godbeast(r,f,&mut actors,&mut ground,&mut blocked)?;
    install_nest(r,f,&rooms,&partitions,&mut actors,&mut ground,&blocked)?;
    if r.rooms_first_shifting_pits_birth.value_or(false) {
        reconcile_landmark_doors(f);
    }
    if r.rooms_first_sphincters_birth.value_or(false) {
        let belly_rooms=rooms.iter()
            .filter(|room|partitions.get(room.part).is_some_and(|p|p=="belly-of-the-beast"))
            .map(|room|(room.part,room.cells.as_slice()));
        // Population's blocked set includes every ordinary door. Protect actual
        // occupants/items here without excluding the very doorways we modify.
        let w=f.width();
        let occupied:HashSet<_>=actors.iter().map(|a|a.y as usize*w+a.x as usize)
            .chain(ground.iter().map(|g|g.y as usize*w+g.x as usize)).collect();
        crate::sphincters::install(f,&r.seed,r.tick as u64,belly_rooms,&occupied)?;
    }
    let seed = r.seed.clone();
    crate::phantasmii_generation::populate_revision(&seed,f,&mut actors,&mut ground,&mut r.next_id,revision)
        .map_err(|e| if e=="Insufficient reachable cells for required dream population" {InstallError::DreamLayout} else {InstallError::Other(e)})?;
    if crate::phantasmii_blessing_rules::current(r) {
        let at = crate::phantasmii_generation::floor_shard_cell(&seed,f,&actors,&ground)?;
        ground.push(on_floor(f,at,crate::phantasmii_generation::floor_shard(assign_id(r))));
        f.phantasmii_shard_seeded = true.into();
    }
    crate::startup::refresh_razorleaves(f,&actors);
    for (index,a) in actors.iter_mut().enumerate() {
        crate::enemy_traits::apply_enemy_birth_rules(r,a);
        crate::enemy_energy::initialize(r,a);
        if let Some(kind) = actor_kinds.get(index).cloned().or_else(||a.creature_kind.as_ref().cloned()) {
            if let Some(reward) = species_blessings(&kind) {
                a.conditions.insert(REWARD.into(),f64::from(reward));
            }
            tune(a,if crate::man_eating_plant::is(a) {"pale:Biter"} else {&kind});
        }
    }
    if r.rooms_first_fungus_feasts_birth.value_or(false) {
        crate::fungus_feasts::populate_rooms_first(&seed, &mut r.next_id, f, &mut actors, &ground, &blocked, revision)?;
    }
    if r.rooms_first_linked_mechs_birth.value_or(false) {
        place_linked_mechs(r, f, &mut actors, &ground, &mut blocked, revision)?;
    }
    let depth = f.depth.to_string();
    r.actors.insert(depth.clone(), Arc::new(actors));
    r.ground.insert(depth, Arc::new(ground));
    Ok(())
}

/// Landmark placement is the final topology writer in the native population
/// pipeline. A Borge body, Epidite or Verdania can overwrite a planned dry
/// approach; discard those doors without adding, moving or painting anything.
fn reconcile_landmark_doors(f:&mut Floor){
    let (w,h)=(f.width(),f.height());
    let tiles=&f.tiles;
    let valid=|at:usize|{
        if w<3 || h<3 || at>=tiles.len() || at%w==0 || at%w+1==w || at/w==0 || at/w+1>=h{return false;}
        let dry=|p:usize|matches!(tiles[p].as_str(),"floor"|"grass");
        let wall=|p:usize|tiles[p]=="wall";
        dry(at) && (
            (dry(at-1)&&dry(at+1)&&wall(at-w)&&wall(at+w))
            ||(dry(at-w)&&dry(at+w)&&wall(at-1)&&wall(at+1))
        )
    };
    if let Some(doors)=f.doors.as_mut(){
        doors.retain(|key,_|key.parse().ok().is_some_and(valid));
    }
}

/// Provisions not replaced by the new loot deck. The same sidecar lottery puts
/// these alongside the new items; native generation never duplicates these.
pub(crate) fn extras(r: &Run, depth: u32) -> Vec<Value> {
    use serde_json::json;
    let mut requests = Vec::new();
    if crate::startup::arrow_bundle_floors(&r.seed,depth).contains(&depth) {
        requests.push(json!({"kind":"ammo", "id":"arrows", "tier":5}));
    }
    let mut bow = crate::population::population_random(&format!("{}:rooms-first:composite-bow",r.seed));
    if !r.composite_bow_generated.value_or(false) && depth == bow.integer(2,5) as u32 {
        requests.push(json!({"kind":"weapon","id":"composite-bow","tier":1}));
    }
    // Ordinary jewelry remains in the pool alongside the guaranteed stat rings.
    let mut rng = crate::population::population_random(&format!("{}:floor:{depth}:retained-rings",r.seed));
    let rings = crate::equipment::ROOMS_FIRST_RING_EFFECTS;
    if rng.integer(0,1) == 0 {
        requests.push(json!({"kind":"ordinary-ring","id":rings[rng.integer(0,rings.len() as i32-1) as usize],"tier":1}));
    }
    requests
}

fn dry(f: &Floor, at: usize) -> bool {
    matches!(f.tiles.get(at).map(String::as_str),Some("floor"|"grass"))
        && !f.hellfire.as_ref().is_some_and(|v|v.get(at)==Some(&true))
}

pub(crate) fn godbeast_kind(r:&Run, depth:u32)->Option<String> {
    let slot = crate::fast_mode::apollyon_boss_depth(depth)?;
    let revision = r.simulation_revision.value_or(52.);
    let plan = crate::generation::domain_plan_revision(crate::rng::seed_hash(&r.seed),revision);
    let mut kinds: Vec<_> = plan.iter().take(5).map(|s|s.godbeast_kind.as_str()).collect();
    // Do not generate a route that never grants the Dreamwalking ritual under
    // the shortened five-Godbeast schedule; all other draws remain untouched.
    if !kinds.contains(&"Phantasmii") { kinds[4] = "Phantasmii"; }
    Some(kinds[(slot as usize / 5) - 1].to_owned())
}

/// Reserve only the already-open neighborhood around a landmark. Borge's
/// existing 5×5 body may fit around existing walls; no corridor is rerouted.
fn install_godbeast(r: &mut Run, f: &mut Floor, actors: &mut Vec<Actor>,
    ground: &mut Vec<GroundItem>, blocked: &mut HashSet<usize>) -> Result<(),InstallError> {
    let Some(kind)=godbeast_kind(r,f.depth as u32) else {return Ok(());};
    let kind=kind.as_str();
    let revision=r.simulation_revision.value_or(52.);
    let (w,h) = (f.width(),f.height());
    let up = f.tiles.iter().position(|t|t=="up").ok_or("Rooms-first godbeast floor lacks an entrance")?;
    let dist = |at:usize| (at%w).abs_diff(up%w)+(at/w).abs_diff(up/w);
    let reach = crate::generation::reachable_without_braziers(f,None);
    let waterfall_conflict = |at| kind=="Borge" && r.rooms_first_waterfall_slots_birth.value_or(false)
        && f.rooms_first_waterfalls.as_ref().is_some_and(|v|v.contains_key(&at));
    let clear = |at| reach.contains(&at) && dry(f,at) && !blocked.contains(&at) && !waterfall_conflict(at);
    let mut choices:Vec<_> = reach.iter().copied().filter(|&at|clear(at)).collect();
    choices.sort_unstable_by_key(|&at|(std::cmp::Reverse(dist(at)),at));
    // Existing wall mounts do not carve passages or consume a walkable cell.
    let mounts = if kind == "Mercuria" && r.rooms_first_trap_doors_birth.value_or(false) {
        f.tiles.iter().enumerate().filter_map(|(lever,tile)| {
            let (x,y)=(lever%w,lever/w);
            if tile!="wall" || x==0 || y==0 || x+1>=w || y+1>=h
                || blocked.contains(&lever) || crate::monster_cage::lever_at(f,lever)
                || f.rooms_first_trap_doors.as_ref().is_some_and(|m|m.contains_key(&lever))
                || f.rooms_first_terrain.as_ref().is_some_and(|ts|ts.get(lever).is_none_or(|t|t!="wall"))
                || f.light_sources.as_ref().is_some_and(|lights|lights.iter().any(|s|s.x==x as f64 && s.y==y as f64)) {
                return None;
            }
            let approaches=[lever-1,lever+1,lever-w,lever+w].into_iter().filter(|&n|
                (clear(n) || (f.tiles[n]=="shallow-water" && reach.contains(&n) && !blocked.contains(&n)))
                    && !f.rooms_first_trap_doors.as_ref().is_some_and(|m|m.values().any(|cells|cells.contains(&n))))
                .collect::<Vec<_>>();
            (!approaches.is_empty()).then_some((lever,approaches))
        }).collect::<Vec<_>>()
    } else { Vec::new() };
    let mut choice = None;
    for &at in &choices {
        let (x,y) = (at%w,at/w);
        if x < 3 || y < 3 || x+3>=w || y+3>=h { continue; }
        let orth = [at-1,at+1,at-w,at+w];
        if !orth.iter().any(|&n|clear(n)) { continue; }
        let mut landmark_cells = vec![at];
        let mut footprint = vec![];
        if kind == "Borge" {
            let altar = at+3*w;
            if !clear(altar) { continue; }
            footprint = (y-2..=y+2).flat_map(|yy|(x-2..=x+2).map(move |xx|yy*w+xx)).collect();
            if footprint.iter().any(|p| blocked.contains(p) || waterfall_conflict(*p) ||
                !matches!(f.tiles[*p].as_str(),"floor"|"grass"|"wall")) { continue; }
            landmark_cells = footprint.clone();
            landmark_cells.push(altar);
        } else if kind == "Epidite" || kind == "Veridian" {
            footprint = vec![at];
        } else if kind == "Phantasmii" {
            if !clear(at+1) { continue; }
            landmark_cells.push(at+1); // ritual dagger
        } else if kind == "Mercuria" {
            if r.rooms_first_trap_doors_birth.value_or(false) {
                let Some((_,lever,approach))=mounts.iter().filter_map(|(lever,approaches)| {
                    let (dx,dy)=(x.abs_diff(lever%w),y.abs_diff(lever/w));
                    if dx>4 || dy>4 {return None;}
                    approaches.iter().copied().find(|&p|p!=at
                        && x.abs_diff(p%w)<=4 && y.abs_diff(p/w)<=4)
                        .map(|approach|(dx+dy,*lever,approach))
                }).min() else {continue;};
                // Keep the cardinal approach open for later scripted placements.
                landmark_cells.extend([lever,approach]);
            } else {
                let Some(lever) = orth.into_iter().find(|&n|clear(n)) else { continue; };
                landmark_cells.push(lever);
            }
        }
        if !footprint.is_empty() {
            let mut copy = f.clone();
            for &p in &footprint { copy.tiles[p] = "wall".into(); }
            let after = crate::generation::reachable_without_braziers(&copy,None);
            if reach.iter().any(|p|!footprint.contains(p) && !after.contains(p)) { continue; }
        }
        choice = Some((at,landmark_cells,footprint));
        break;
    }
    let (at, fixture, footprint) = choice.ok_or_else(||if kind=="Borge"{InstallError::BorgeLayout}
        else{format!("No safe rooms-first cell for {kind}").into()})?;
    let (x,y) = xy(f,at);
    let tap = |p| { let (x,y) = xy(f,p); crate::GodbeastEventTap{x,y} };
    let mut e = crate::GodbeastEvent{kind:kind.into(),x,y,
        room:crate::GodbeastEventRoom{left:(x-4.).max(0.),right:(x+4.).min((w-1) as f64),top:(y-4.).max(0.),bottom:(y+4.).min((h-1) as f64)},..Default::default()};
    match kind {
        "Borge" => e.altar = tap(at+3*w).into(),
        "Mercuria" => {
            let (lx,ly) = xy(f,fixture[1]);
            e.well = crate::GodbeastEventWell{x,y}.into();
            e.lever = crate::GodbeastEventLever{x:lx,y:ly}.into();
        },
        "Veridian" => {
            let at = choices.into_iter().find(|&p|p!=at && {
                let (xx,yy)=xy(f,p);
                (xx-x).abs()+(yy-y).abs()>5.
            }).ok_or("No safe rooms-first cell for Verdania's tap")?;
            e.display_name = String::from("Verdania").into();
            e.tap = tap(at).into();

        },
        "Phantasmii" => e.altar = tap(at).into(),
        "Epidite" => e.epidite_age = 0.0.into(),
        "Zillennia" => {
            let mut a = crate::population::zillennia_revision(f.depth as u32,revision)?;
            a.id=assign_id(r); a.x=x; a.y=y;
            actors.push(a);
        },
        "Ahvamitt" => actors.push(crate::ahvamitt::actor_revision(assign_id(r),x,y,revision)),
        _ => return Err(format!("Unknown rooms-first Godbeast {kind}").into()),
    }
    for p in footprint { f.tiles[p] = if kind=="Veridian" {"tree"} else {"wall"}.into(); }
    blocked.extend(fixture);
    f.godbeast_event = e.into();
    f.godbeast = true;
    if kind == "Veridian" && !r.veridian_sap_harvested.value_or(false) {
        let reserved = blocked.clone();
        // The provisional tap is not occupied and may itself become the chosen tap.
        crate::verdania_guard::place(r,f,actors,&reserved)?;
        crate::verdania_guard::validate(f,actors)?;
        let tap = f.godbeast_event.as_ref().and_then(|v|v.tap.as_ref()).ok_or("Missing Verdania tap")?;
        let at = tap.y as usize*w+tap.x as usize;
        ground.push(on_floor(f,at,Item{id:assign_id(r),name:"Tree tap".into(),
            kind:"tool".into(),glyph:"¬".into(),effect:"tree-tap".to_owned().into(),
            identified:true.into(),..Default::default()}));
        blocked.insert(at);
        blocked.extend(actors.iter().map(|a|a.y as usize*w+a.x as usize));
    }
    Ok(())
}

/// Pick one walkable cluster in a room, never joining cells across hazards.
fn connected_nest_slots(f: &Floor, slots: &[usize]) -> Vec<usize> {
    let w = f.width();
    let mut unseen: HashSet<_> = slots.iter().copied().collect();
    let mut best = Vec::new();
    for &start in slots {
        if !unseen.remove(&start) {continue;}
        let mut cluster = vec![start];
        let mut scan = 0;
        while scan < cluster.len() {
            let i = cluster[scan];
            scan += 1;
            let neighbors = [
                (i%w>0).then(||i-1), (i%w+1<w).then(||i+1),
                i.checked_sub(w), (i+w<f.tiles.len()).then(||i+w),
            ];
            for j in neighbors.into_iter().flatten() {
                if unseen.remove(&j) {cluster.push(j);}
            }
        }
        if cluster.len() > best.len() {best = cluster;}
    }
    best
}

/// Preserve the scripted Queen at the original nest milestone without
/// forcing a whole partition's biome odds. Prefer a real Nest room; if none
/// fits, style a dry room as the local vault as the old scripted generator did.
fn install_nest(r: &mut Run, f: &mut Floor, rooms: &[Room], partitions: &[String],
    actors: &mut Vec<Actor>, ground: &mut Vec<GroundItem>, blocked: &HashSet<usize>) -> Result<(),String> {
    let first = crate::pocket_biomes::nest_depth(crate::rng::seed_hash(&r.seed)) as f64;
    if f.depth < first || f.depth > 34. || f.godbeast
        || r.floors.iter().any(|past|crate::pocket_biomes::nest(past).is_some()) { return Ok(()); }
    let bee_outpost = r.rooms_first_bee_outposts_birth.value_or(false);
    let reach = crate::generation::reachable_without_braziers(f,None);
    let mut choice:Option<(bool, usize, Vec<usize>)> = None;
    for (index,room) in rooms.iter().enumerate() {
        if bee_outpost && f.outpost_rooms.as_ref().is_some_and(|sites|sites.contains_key(&index)) {
            continue;
        }
        let nest = partitions.get(room.part).is_some_and(|p|p=="saidribee-nest");
        let cells = room.cells.iter().map(|&p|cell(f,p)).collect::<Result<Vec<_>,_>>()?;
        let slots:Vec<_> = cells.into_iter().filter(|i|dry(f,*i) && reach.contains(i) && !blocked.contains(i)).collect();
        let slots = if bee_outpost {connected_nest_slots(f,&slots)} else {slots};
        if slots.len()>=8 && choice.as_ref().is_none_or(|(old,_,cells)|
            (nest,slots.len()) > (*old,cells.len())) { choice=Some((nest,index,slots)); }
    }
    let Some((natural,room_index,mut suitable)) = choice else { return Ok(()); };
    suitable.sort_unstable();
    let (queen,honey,inhabitants) = if bee_outpost {
        let w=f.width();
        let n=suitable.len();
        let (sx,sy)=suitable.iter().fold((0,0),|(x,y),i|(x+i%w,y+i/w));
        let &queen=suitable.iter().min_by_key(|&&i|((i%w*n).abs_diff(sx)+(i/w*n).abs_diff(sy),i)).unwrap();
        let mut near:Vec<_>=suitable.iter().copied().filter(|&i|i!=queen).collect();
        near.sort_unstable_by_key(|&i|((i%w).abs_diff(queen%w)+(i/w).abs_diff(queen/w),i));
        // The two Guardians start nearest the Queen; keep the same total garrison size.
        (queen,near[6],near[2..6].iter().chain(&near[..2]).copied().collect())
    } else {
        (suitable[0],suitable[1],suitable[2..8].to_vec())
    };
    if !natural {
        for &at in &suitable {
            f.tiles[at]="floor".into();
            if let Some(terrain) = f.rooms_first_terrain.as_mut() { terrain[at]="honeycomb".into(); }
            if let Some(materials) = f.rooms_first_materials.as_mut() { materials[at]=None; }
        }
    }
    f.pocket_biomes = vec![crate::pocket_biomes::PocketBiome { theme:"saidribee-nest".into(),cells:suitable,
        rooms:vec![room_index], queen_cell:Some(queen),honey_cell:Some(honey),inhabitants,..Default::default() }].into();
    let queen_id = r.next_id;
    let first_actor = actors.len();
    crate::pocket_biomes::populate_with_bee_outpost(f,actors,ground,&mut r.next_id,
        r.simulation_revision.value_or(52.),bee_outpost)?;
    if bee_outpost {
        let footprint = crate::pocket_biomes::nest(f).unwrap().cells.clone();
        let mut site = crate::outpost::GuardRoom::new(f,footprint);
        site.queen_id = Some(queen_id);
        f.outpost_rooms.get_or_insert_with(BTreeMap::new).insert(room_index,site);
        for guard in &mut actors[first_actor+1..] {
            guard.conditions.insert(crate::outpost::ROOM.into(),f.depth*10000.+(room_index+1) as f64);
            guard.state="wandering".into();
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use crate::Field;

    #[test]
    fn final_door_reconciliation_culls_only_landmark_broken_geometry(){
        const W:usize=9;
        let mut f=Floor{width:(W as f64).into(),height:(W as f64).into(),tiles:vec!["wall".into();W*W],
            ..Default::default()};
        let ruined=2*W+4;
        let surviving=6*W+4;
        let mut doors=indexmap::IndexMap::new();
        for at in [ruined,surviving]{
            for p in [at-1,at,at+1]{f.tiles[p]="floor".into();}
            doors.insert(at.to_string(),crate::FloorDoorsEntry::default());
        }
        f.doors=doors.into();
        reconcile_landmark_doors(&mut f);
        assert_eq!(f.doors.as_ref().unwrap().len(),2);
        for obstacle in ["wall","tree"]{
            let mut edited=f.clone();
            edited.tiles[ruined-1]=obstacle.into();
            let tiles=edited.tiles.clone();
            reconcile_landmark_doors(&mut edited);
            let doors=edited.doors.as_ref().unwrap();
            assert_eq!(doors.len(),1);
            assert!(doors.contains_key(&surviving.to_string()));
            assert_eq!(edited.tiles,tiles);
        }
    }

    #[test]
    fn final_door_native_run_outputs_survive_landmark_installation()->Result<(),String>{
        let mut r=crate::startup::create_avatar_run_rooms_first_native("terrain-census-r52-0077")?;
        crate::rooms_first::ensure_floors(&mut r,5)?;
        let mut seen=0;
        for f in &r.floors{
            let Some(doors)=f.doors.as_ref()else{continue;};
            seen+=doors.len();
            let mut checked=f.as_ref().clone();
            reconcile_landmark_doors(&mut checked);
            assert_eq!(checked.doors.as_ref(),Some(doors));
        }
        assert!(seen>0);
        assert_eq!(r.floors[4].godbeast_event.as_ref().map(|e|e.kind.as_str()),Some("Borge"));
        Ok(())
    }

    fn run() -> Run {
        Run { seed:"rooms-receipts-test".into(), next_id:100., simulation_revision:52.0.into(),
            danger_hearts_birth:true.into(), rooms_first_birth:true.into(),..Default::default() }
    }

    fn floor(depth: f64) -> Floor {
        let mut tiles = vec!["floor".into(); 81];
        for i in 0..81 { if i%9==0 || i%9==8 || i/9==0 || i/9==8 {tiles[i]="wall".into();} }
        tiles[1]="up".into();
        Floor { depth,tiles,width:9.0.into(),height:9.0.into(),..Default::default() }
    }

    #[test]
    fn linked_mechs_choose_the_farthest_reachable_free_cell() {
        let mut r=run();
        let mut f=floor(1.);
        f.tiles.fill("wall".into());
        for [x,y] in [[1,1],[2,1],[3,1],[4,1],[4,2],[4,3],[4,4],[4,5],[5,5],[6,5],[7,5],
            [1,7],[2,7],[3,7]] { f.tiles[y*9+x]="floor".into(); }
        f.rooms_first_up_approach=(5*9+6).into();
        let spec=json!({
            "mobs":[{"species":"hemogoblin-inventor","at":[1,1],"pack_instance":1,"scripted":false,
              "blessings":species_blessings("hemogoblin-inventor").unwrap()}],
            "loot":[{"kind":"potion","id":"power","at":[7,5]}],"objective":null
        });
        install(&mut r,&mut floor(1.),&spec).unwrap();
        let old=r.actors_at(1.);
        assert!(!old.iter().any(crate::monster_inventor::is_mech),
            "an old native run keeps its original layout");
        assert!(!old[0].conditions.contains_key(crate::monster_inventor::LINKED_MECH));

        let mut r=run();
        r.rooms_first_linked_mechs_birth=true.into();
        let mut actors=vec![crate::population::create_actor_revision(
            "hemogoblin-inventor",assign_id(&mut r),1.,1.,false,52.).unwrap()];
        let ground=vec![on_floor(&f,5*9+7,Item::default())];
        place_linked_mechs(&mut r,&f,&mut actors,&ground,&mut HashSet::new(),52.).unwrap();
        let inventor=&actors[0];
        let mech=actors.iter().find(|a|crate::monster_inventor::is_mech(a)).unwrap();
        assert_eq!((mech.x,mech.y),(5.,5.));
        assert_eq!(mech.state,"neutral");
        assert_eq!((mech.max_hp, mech.stats.offense, mech.stats.dr), (268., 79., 33.));
        assert_eq!(inventor.conditions.get(crate::monster_inventor::LINKED_MECH),Some(&mech.id));
        assert_eq!(mech.conditions.get(crate::monster_inventor::LINKED_INVENTOR),Some(&inventor.id));
        let dist=inventor_walking_distances(&r,&f,inventor);
        assert_eq!(dist[5*9+5],8);
        assert_eq!(dist[7*9+3],usize::MAX);
    }

    #[test]
    fn linked_mechs_fresh_native_save_and_replay_keep_the_same_shells() -> Result<(),String> {
        use crate::{replay::{ReplayRecord, ReplaySession}, startup, storage};
        let mut r=startup::create_avatar_run_rooms_first_native("62")?;
        assert_eq!(r.rooms_first_linked_mechs_birth,Field::Value(true));
        let record=ReplayRecord::from_run(&r);
        assert_eq!(record.rooms_first_linked_mechs_birth,Field::Value(true));
        let replay=ReplaySession::create(record.clone(),true).map_err(|e|e.to_string())?;
        let replayed=replay.engine.canonical_run().map_err(|e|e.to_string())?;
        assert_eq!(replayed.rooms_first_linked_mechs_birth,Field::Value(true));
        let mut old=record;
        old.rooms_first_linked_mechs_birth=Field::Missing;
        let replay=ReplaySession::create(old,true).map_err(|e|e.to_string())?;
        let replayed=replay.engine.canonical_run().map_err(|e|e.to_string())?;
        assert_eq!(replayed.rooms_first_linked_mechs_birth,Field::Missing);
        crate::rooms_first::ensure_floors(&mut r, 10)?;
        let mut pairs=0;
        for f in &r.floors {
            let actors=r.actors_at(f.depth);
            let mut shell_ids=HashSet::new();
            for a in actors.iter().filter(|a|crate::monster_inventor::is_inventor(a)) {
                let id=a.conditions[crate::monster_inventor::LINKED_MECH];
                assert!(shell_ids.insert(id.to_bits()));
                let shell=actors.iter().find(|a|a.id==id && crate::monster_inventor::is_mech(a)).unwrap();
                assert_eq!(shell.conditions[crate::monster_inventor::LINKED_INVENTOR],a.id);
                assert_ne!((a.x,a.y),(shell.x,shell.y));
                let dist=inventor_walking_distances(&r,f,a);
                assert_ne!(dist[shell.y as usize*f.width()+shell.x as usize],usize::MAX);
                pairs+=1;
            }
        }
        assert!(pairs>0,"test seed must exercise at least one Inventor");
        let restored=storage::deserialize(&storage::serialize(&r).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
        assert_eq!(restored.rooms_first_linked_mechs_birth,Field::Value(true));
        assert_eq!(restored.actors,r.actors);
        Ok(())
    }

    #[test]
    fn rooms_first_ordinary_ring_draws_keep_all_non_flight_powers() {
        let mut r = run();
        let mut found=std::collections::BTreeSet::new();
        for seed in 0..32 {
            r.seed = format!("0-1-2:ring-roster-{seed}");
            for depth in 1..=40 {
                for entry in extras(&r,depth) {
                    if entry["kind"]=="ordinary-ring" {
                        found.insert(entry["id"].as_str().unwrap().to_owned());
                    }
                }
            }
        }
        assert_eq!(found,std::collections::BTreeSet::from([
            "stealth","light","regeneration","vampirism","reaping","willpower",
            "protection","slaying","swimming"
        ].map(str::to_owned)));
    }

    #[test]
    fn selected_native_loot_uses_actual_effect_tiers_and_resources() {
        for (record,effect) in [
            (json!({"kind":"potion","id":"power","at":[1,1]}),"power"),
            (json!({"kind":"potion","id":"magick","at":[1,1]}),"magick"),
            (json!({"kind":"potion","id":"caustic gas","at":[1,1]}),"caustic gas"),
            (json!({"kind":"amulet","id":"firebolt","tier":1,"at":[1,1]}),"firebolt"),
            (json!({"kind":"weapon","id":"composite-bow","tier":1,"at":[1,1]}),""),
        ] {
            let i = item(&serde_json::from_value(record).unwrap(),100.,52.).unwrap();
            if i.kind=="weapon" { assert!(crate::unique_composite_bow::is_composite(&i)); }
            else { assert_eq!(i.effect.value_or_default(), effect); }
            if i.kind=="amulet" { assert_eq!(i.amulet_tier, 1.0.into()); }
        }
        let i=item(&Loot {kind:"ring".into(),id:"offense".into(),tier:Some(7),at:[1,1],guard_room:None},100.,52.).unwrap();
        assert_eq!(crate::power_rings::tier(&i),Some(7));
        assert_eq!(i.bonus.as_ref().unwrap().offense,42.0.into());
    }

    #[test]
    fn install_horde_preserves_pack_order_water_positions_and_canonical_zero_blessings() {
        let mut r=run();
        let mut f=floor(1.);
        f.tiles[3*9+4]="water".into();
        f.tiles[3*9+5]="shallow-water".into();
        install(&mut r,&mut f,&json!({
            "mobs":[
                {"species":"eel","at":[4,3],"pack_instance":1,"scripted":false,"blessings":0},
                {"species":"shark","at":[5,3],"pack_instance":1,"scripted":false,"blessings":2},
                {"species":"rat","at":[6,5],"pack_instance":2,"scripted":false,"blessings":0},
                {"species":"bear","at":[2,5],"pack_instance":2,"scripted":false,"blessings":species_blessings("bear").unwrap()}
            ],
            "loot":[{"kind":"potion","id":"power","at":[7,7]}],
            "objective":null
        })).unwrap();
        let first = &r.actors_at(1.)[..4];
        assert_eq!(first.iter().map(|a|(a.x,a.y)).collect::<Vec<_>>(),[(4.,3.),(5.,3.),(6.,5.),(2.,5.)]);
        assert_eq!(first[3].max_hp,184.);
        assert_eq!(first[3].hp,184.);
        let mut revived = first[3].clone();
        revived.dead = true.into();
        revived.hp = 0.;
        crate::corpses::revive_corpse(&mut revived,0.);
        assert_eq!((revived.hp, revived.max_hp), (92.,184.));
        assert_eq!(revived.conditions.get(REWARD),first[3].conditions.get(REWARD));
        let hearts = first.iter().map(|a|crate::inventory::dropped_heart(&r,a,0.).unwrap().exp.value_or(0.)).collect::<Vec<_>>();
        assert_eq!(hearts,[0.,2.,0.,f64::from(species_blessings("bear").unwrap())]);
        assert!(crate::population::validate_encounter_metadata(&f.encounters));
        assert_eq!(f.encounters.as_ref().unwrap()[1].actor_ids,[102.,103.]);
        assert_eq!(r.ground["1"][0].item.name,"Potion of Power");
        let mut old=r.clone(); old.rooms_first_birth=Field::Missing;
        assert_eq!(crate::inventory::dropped_heart(&old,&first[2],0.).unwrap().exp,1.0.into());
    }

    #[test]
    fn bridge_objectives_are_native_interaction_landmarks_including_pearl() {
        let mut r=run();
        let mut f=floor(30.);
        install(&mut r,&mut f,&json!({"mobs":[],"loot":[],
            "objective":{"kind":"pearl-of-the-flesh","at":[4,4],"effigy":[4,3]}})).unwrap();
        assert_eq!(crate::apollyon_features::pearl_altar(&f),Some(40));
        assert_eq!(crate::apollyon_features::pearl_effigy(&f),Some(31));
        let pearl=&r.ground["30"][0];
        assert_eq!((pearl.x,pearl.y),(4.,4.));
        assert!(crate::apollyon::is_pearl(&pearl.item));
        let mut f=floor(40.);
        let dragons:Vec<_> = (2..7).map(|x|json!({"species":"dragon","at":[x,3],"scripted":true,"blessings":species_blessings("dragon").unwrap()})).collect();
        install(&mut r,&mut f,&json!({"mobs":dragons,"loot":[],
            "objective":{"kind":"portal-to-apollyon","at":[4,4]}})).unwrap();
        assert_eq!(crate::apollyon_features::portal_cell(&f),Some(40));
        assert_eq!(r.actors_at(40.).iter().filter(|a|a.creature_kind.as_ref().is_some_and(|s|s=="dragon")).count(),5);
    }
}
