//! Materialize rooms-first placement receipts using the native actors and items.
use crate::{Actor, EncounterRecord, Floor, GroundItem, Item, Run};
use serde::Deserialize;
use serde_json::Value;
use std::{collections::{BTreeMap, HashSet}, sync::{Arc, OnceLock}};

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
    scripted: bool,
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

/// Linear in placement payload plus native per-fixture initialization (see
/// rooms-first implementation notes). No gameplay RNG draws, no resampling a
/// chosen horde or item coordinate, and no legacy ordinary population pass.
pub(crate) fn install(r: &mut Run, f: &mut Floor, payload: &Value) -> Result<(), String> {
    let Placement {mobs, loot, objective, rooms, sphinx, partitions} = serde_json::from_value(payload.clone()).map_err(|e|e.to_string())?;
    let revision = r.simulation_revision.value_or(52.);
    let mut rng = crate::population::population_random(&format!("{}:floor:{}:rooms-first-birth",r.seed,f.depth));
    let mut actors = Vec::with_capacity(mobs.len());
    let mut ground = Vec::with_capacity(loot.len());
    let mut blocked = HashSet::new();
    let mut actor_kinds = Vec::with_capacity(actors.capacity());
    let mut packs = BTreeMap::<usize,(Vec<f64>,Vec<String>)>::new();
    for m in mobs {
        let at = cell(f,m.at)?;
        if !blocked.insert(at) || matches!(f.tiles[at].as_str(), "up"|"down"|"wall"|"tree"|"pit") {
            return Err(format!("Illegal rooms-first position for {}: {:?}",m.species,m.at));
        }
        let (x,y) = xy(f,at);
        let mut a = if m.species == crate::finale::BOSS_KIND {
            crate::finale::administrator_revision(assign_id(r),x,y,revision)
        } else {
            crate::population::create_population_actor_revision(&mut r.next_id,f,&m.species,at,false,&mut rng,revision)?
        };
        if let Some(reward) = species_blessings(&m.species) {
            if reward != m.blessings { return Err(format!("Incorrect rooms-first heart payout for {}",m.species)); }
            a.conditions.insert(REWARD.into(),f64::from(reward));
        } else if !m.scripted { return Err(format!("Missing rooms-first heart payout for {}",m.species)); }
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
            return Err(format!("Illegal rooms-first loot position: {:?}",p.at));
        }
        let i = item(&p,assign_id(r),revision)?;
        if p.id == "composite-bow" { r.composite_bow_generated = true.into(); }
        ground.push(on_floor(f,at,i));
    }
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
    install_godbeast(r,f,&mut actors,&mut ground,&mut blocked)?;
    install_nest(r,f,&rooms,&partitions,&mut actors,&mut ground,&blocked)?;
    let seed = r.seed.clone();
    crate::phantasmii_generation::populate_revision(&seed,f,&mut actors,&mut ground,&mut r.next_id,revision)?;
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
            tune(a,&kind);
        }
    }
    if r.rooms_first_fungus_feasts_birth.value_or(false) {
        crate::fungus_feasts::populate_rooms_first(&seed, &mut r.next_id, f, &mut actors, &ground, &blocked, revision)?;
    }
    let depth = f.depth.to_string();
    r.actors.insert(depth.clone(), Arc::new(actors));
    r.ground.insert(depth, Arc::new(ground));
    Ok(())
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

/// Reserve only the already-open neighborhood around a landmark. Borge's
/// existing 5×5 body may fit around existing walls; no corridor is rerouted.
fn install_godbeast(r: &mut Run, f: &mut Floor, actors: &mut Vec<Actor>,
    ground: &mut Vec<GroundItem>, blocked: &mut HashSet<usize>) -> Result<(),String> {
    let Some(slot) = crate::fast_mode::apollyon_boss_depth(f.depth as u32) else { return Ok(()) };
    let revision = r.simulation_revision.value_or(52.);
    let plan = crate::generation::domain_plan_revision(crate::rng::seed_hash(&r.seed),revision);
    let mut kinds: Vec<_> = plan.iter().take(5).map(|s|s.godbeast_kind.as_str()).collect();
    // Do not generate a route that never grants the Dreamwalking ritual under
    // the shortened five-Godbeast schedule; all other draws remain untouched.
    if !kinds.contains(&"Phantasmii") { kinds[4] = "Phantasmii"; }
    let kind = kinds[(slot as usize / 5) - 1];
    let (w,h) = (f.width(),f.height());
    let up = f.tiles.iter().position(|t|t=="up").ok_or("Rooms-first godbeast floor lacks an entrance")?;
    let dist = |at:usize| (at%w).abs_diff(up%w)+(at/w).abs_diff(up/w);
    let reach = crate::generation::reachable_without_braziers(f,None);
    let clear = |at| reach.contains(&at) && dry(f,at) && !blocked.contains(&at);
    let mut choices:Vec<_> = reach.iter().copied().filter(|&at|clear(at)).collect();
    choices.sort_unstable_by_key(|&at|(std::cmp::Reverse(dist(at)),at));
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
            if footprint.iter().any(|p| blocked.contains(p) ||
                !matches!(f.tiles[*p].as_str(),"floor"|"grass"|"wall")) { continue; }
            landmark_cells = footprint.clone();
            landmark_cells.push(altar);
        } else if kind == "Epidite" || kind == "Veridian" {
            footprint = vec![at];
        } else if kind == "Phantasmii" {
            if !clear(at+1) { continue; }
            landmark_cells.push(at+1); // ritual dagger
        } else if kind == "Mercuria" {
            let Some(lever) = orth.into_iter().find(|&n|clear(n)) else { continue; };
            landmark_cells.push(lever);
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
    let (at, fixture, footprint) = choice.ok_or_else(||format!("No safe rooms-first cell for {kind}"))?;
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
        _ => return Err(format!("Unknown rooms-first Godbeast {kind}")),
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

/// Preserve the scripted Queen at the original nest milestone without
/// forcing a whole partition's biome odds. Prefer a real Nest room; if none
/// fits, style a dry room as the local vault as the old scripted generator did.
fn install_nest(r: &mut Run, f: &mut Floor, rooms: &[Room], partitions: &[String],
    actors: &mut Vec<Actor>, ground: &mut Vec<GroundItem>, blocked: &HashSet<usize>) -> Result<(),String> {
    let first = crate::pocket_biomes::nest_depth(crate::rng::seed_hash(&r.seed)) as f64;
    if f.depth < first || f.depth > 34. || f.godbeast
        || r.floors.iter().any(|past|crate::pocket_biomes::nest(past).is_some()) { return Ok(()); }
    let reach = crate::generation::reachable_without_braziers(f,None);
    let mut choice:Option<(bool, usize, Vec<usize>)> = None;
    for (index,room) in rooms.iter().enumerate() {
        let nest = partitions.get(room.part).is_some_and(|p|p=="saidribee-nest");
        let cells = room.cells.iter().map(|&p|cell(f,p)).collect::<Result<Vec<_>,_>>()?;
        let slots:Vec<_> = cells.into_iter().filter(|i|dry(f,*i) && reach.contains(i) && !blocked.contains(i)).collect();
        if slots.len()>=8 && choice.as_ref().is_none_or(|(old,_,cells)|
            (nest,slots.len()) > (*old,cells.len())) { choice=Some((nest,index,slots)); }
    }
    let Some((natural,room_index,mut suitable)) = choice else { return Ok(()); };
    suitable.sort_unstable();
    let queen=suitable[0]; let honey=suitable[1]; let inhabitants=suitable[2..8].to_vec();
    if !natural {
        for &at in &suitable {
            f.tiles[at]="floor".into();
            if let Some(terrain) = f.rooms_first_terrain.as_mut() { terrain[at]="honeycomb".into(); }
            if let Some(materials) = f.rooms_first_materials.as_mut() { materials[at]=None; }
        }
    }
    f.pocket_biomes = vec![crate::pocket_biomes::PocketBiome { theme:"saidribee-nest".into(),cells:suitable,
        rooms:vec![room_index], queen_cell:Some(queen),honey_cell:Some(honey),inhabitants,..Default::default() }].into();
    crate::pocket_biomes::populate_revision(f,actors,ground,&mut r.next_id,r.simulation_revision.value_or(52.))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use crate::Field;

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
        let i=item(&Loot {kind:"ring".into(),id:"offense".into(),tier:Some(7),at:[1,1]},100.,52.).unwrap();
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
