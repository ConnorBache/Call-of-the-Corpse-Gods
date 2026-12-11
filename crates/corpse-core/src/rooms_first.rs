//! The packaged rooms-first planner is the only layout generator for new desktop runs.
//! It sends a versioned, deterministic plan; Rust remains authoritative for every turn.
use crate::{Field, Floor, FloorDoorsEntry, FloorLightSourcesEntry, GasVent, Run};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{collections::BTreeMap, io::{Read, Write}, path::PathBuf, process::{Command, Stdio}, sync::Arc, time::{Duration, Instant}};

mod native;

const WIDTH: usize = 79;
const HEIGHT: usize = 29;
const MAX_REPLY: u64 = 2 * 1024 * 1024;
const GENERATION_TIMEOUT: Duration = Duration::from_secs(90);
type Pos = [usize; 2];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct History {
    pub next_up_anchor: Option<Pos>,
    pub sphinx_first_depth: Option<u32>,
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub feature_counts: Option<BTreeMap<String,u32>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Link {
    pub at: usize,
    pub to: Option<usize>,
    pub group: usize,
    pub speed: bool,
}

#[derive(Deserialize)]
struct Stair {
    middle: Pos,
    approach: Pos,
    sides: Vec<Pos>,
}

#[derive(Deserialize)]
struct Torch {
    at: Pos,
    power: f64,
    falloff: f64,
}

#[derive(Deserialize)]
struct Current {
    at: Pos,
    direction: [isize; 2],
}

#[derive(Deserialize)]
struct Portal {
    at: Pos,
    to: Pos,
}

#[derive(Deserialize)]
struct Warp {
    at: Pos,
    to: Option<Pos>,
    group: usize,
    kind: String,
}

#[derive(Deserialize)]
struct Vent {
    at: Pos,
    gas: String,
    radius: u32,
    period: u32,
    first_pulse: u32,
}

#[derive(Deserialize)]
struct Plan {
    width: usize,
    height: usize,
    depth: u32,
    tiles: Vec<String>,
    materials: Vec<Option<String>>,
    ground: Vec<String>,
    up: Stair,
    down: Option<Stair>,
    doors: Vec<Pos>,
    torches: Vec<Torch>,
    currents: Vec<Current>,
    #[serde(default)]
    waterfalls: Vec<(Pos,u8)>,
    #[serde(default)]
    blizzards: Vec<usize>,
    #[serde(default)]
    shifting_pits: Vec<(usize,Vec<usize>)>,
    #[serde(default)]
    cages: Vec<(Pos,Pos)>,
    #[serde(default)]
    trap_doors: Vec<(usize,Vec<usize>)>,
    #[serde(default)]
    cleansing_rooms: Vec<crate::cleansing_rooms::Site>,
    portals: Vec<Portal>,
    wrongspace: Vec<Warp>,
    vents: Vec<Vent>,
    history: History,
}

fn planner(r: &Run, depth: u32, history: Option<&History>) -> Result<Value, String> {
    if r.rooms_first_native_birth.value_or(false) {
        return native::generate_with_population_check_and_puddles(&r.seed, depth, history, &crate::rooms_population::extras(r, depth), crate::finale::landing_and_teeth_current(r), r.rooms_first_everdark_birth.value_or(false), r.rooms_first_waterfall_slots_birth.value_or(false), r.rooms_first_plant_groves_birth.value_or(false), r.rooms_first_blizzard_birth.value_or(false),r.rooms_first_shifting_pits_birth.value_or(false),r.rooms_first_puddles_birth.value_or(false),r.rooms_first_outposts_birth.value_or(false),r.rooms_first_corn_outposts_birth.value_or(false),r.rooms_first_pale_outposts_birth.value_or(false),r.rooms_first_bee_outposts_birth.value_or(false),r.rooms_first_caged_monsters_birth.value_or(false),r.rooms_first_coven_outposts_birth.value_or(false),r.rooms_first_loot_pacing_birth.value_or(false),r.rooms_first_tongue_slides_birth.value_or(false),r.rooms_first_trap_doors_birth.value_or(false),r.rooms_first_cleansing_birth.value_or(false),r.rooms_first_obsidian_birth.value_or(false),r.rooms_first_pollen_birth.value_or(false),r.rooms_first_least_used_birth.value_or(false),r.rooms_first_feature_density_birth.value_or(false),|_|Ok(true));
    }

    let location = std::env::current_exe().map_err(|e| e.to_string())?;
    let runtime = location.parent().ok_or("Could not locate the game executable")?.join("rooms-first");
    let script = std::env::var_os("CORPSE_ROOMS_FIRST_SCRIPT").map(PathBuf::from)
        .unwrap_or_else(|| runtime.join("game_bridge").join("generate.py"));
    let python = std::env::var_os("CORPSE_ROOMS_FIRST_PYTHON").map(PathBuf::from)
        .unwrap_or_else(|| runtime.join("python").join(if cfg!(windows) { "python.exe" } else { "python3" }));
    if !script.is_file() || !python.is_file() {
        return Err("Rooms-first dungeon generator is missing. Extract the complete game archive into one folder.".into());
    }
    let mut command = Command::new(&python);
    command.args(["-I", "-B", "-X", "utf8", "-u"]).arg(&script)
        .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000); // CREATE_NO_WINDOW for the private console Python.
    }
    let request = serde_json::json!({"version":1,"seed":r.seed,"depth":depth,"history":history,"extras":crate::rooms_population::extras(r,depth)});
    let mut child = command.spawn().map_err(|e| format!("Could not start the dungeon generator: {e}"))?;
    let out = child.stdout.take().unwrap();
    let err = child.stderr.take().unwrap();
    // Drain both streams before waiting so an unexpectedly long result cannot deadlock.
    let read = |stream: &mut dyn Read, limit| {
        let mut bytes = Vec::new();
        stream.take(limit).read_to_end(&mut bytes).map(|_| bytes).map_err(|e| e.to_string())
    };
    let stdout = std::thread::spawn(move || read(&mut out.take(MAX_REPLY + 1), MAX_REPLY + 1));
    let stderr = std::thread::spawn(move || read(&mut err.take(8192), 8192));
    let write = writeln!(child.stdin.take().unwrap(), "{request}");
    let started = Instant::now();
    let status = loop {
        if write.is_err() || started.elapsed() >= GENERATION_TIMEOUT {
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!("Rooms-first generator did not complete floor {depth}"));
        }
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => std::thread::sleep(Duration::from_millis(5)),
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("Could not wait for floor {depth}: {e}"));
            }
        }
    };
    let stdout = stdout.join().map_err(|_| "Dungeon generator output reader stopped")??;
    let stderr = stderr.join().map_err(|_| "Dungeon generator error reader stopped")??;
    if !status.success() || stdout.len() as u64 > MAX_REPLY {
        return Err(format!("Dungeon generation failed on floor {depth}: {}", String::from_utf8_lossy(&stderr)));
    }
    let result: Value = serde_json::from_slice(&stdout)
        .map_err(|e| format!("Invalid dungeon generator response for floor {depth}: {e}; {}", String::from_utf8_lossy(&stderr)))?;
    if result["version"].as_u64() != Some(1) { return Err("Unsupported rooms-first generator protocol".into()); }
    if result["ok"].as_bool() != Some(true) {
        return Err(format!("Could not populate rooms-first floor {depth}: {}", result["error"].as_str().unwrap_or("Unknown generator error")));
    }
    Ok(result)
}

fn index([x,y]: Pos) -> Result<usize, String> {
    if x < WIDTH && y < HEIGHT { Ok(y * WIDTH + x) }
    else { Err(format!("Rooms-first planner produced out-of-bounds tile ({x},{y})")) }
}

// The authored terrain marks the slide, while the material records the local
// facing and whether it is the last tile. The floor already saves both arrays.
const TONGUE_FACINGS: [((isize,isize), &str, &str, &str);4] = [
    ((0,-1),"Tongue north","Tongue end north","↑"),
    ((1,0),"Tongue east","Tongue end east","→"),
    ((0,1),"Tongue south","Tongue end south","↓"),
    ((-1,0),"Tongue west","Tongue end west","←"),
];

pub(super) fn tongue_finish(d:(isize,isize),continues:bool)->Option<&'static str> {
    TONGUE_FACINGS.iter().find(|a|a.0==d).map(|a|if continues {a.1} else {a.2})
}

pub fn tongue_glyph(finish:&str)->Option<&'static str> {
    TONGUE_FACINGS.iter().find(|a|finish==a.1||finish==a.2).map(|a|a.3)
}

pub(crate) fn tongue_at(f:&Floor, at:usize)->bool {
    f.tiles.get(at).is_some_and(|t|t=="floor") &&
        f.rooms_first_terrain.as_ref().and_then(|v|v.get(at)).is_some_and(|t|t=="tongue slide")
}

/// A committed entry follows the river trace in the same move. Stop before
/// a blocked or occupied tile; never push an occupant or exit onto the bank.
/// O(L * A) worst-case contact queries, O(1) scratch; L is bounded by floor size.
pub(crate) fn slide_tongue(r:&mut Run,id:f64,old:usize) {
    if crate::dreamwalking::context_dream(r) {return;}
    let Some(f)=r.floor() else{return;};
    let Some(a)=crate::engine::actor(r,id) else{return;};
    let Some(mut at)=crate::portals::cell(f,a.x,a.y) else{return;};
    if at==old||!tongue_at(f,at)||crate::environment::is_flying_in(r,a){return;}
    let start=at;
    let Some(finishes)=f.rooms_first_materials.as_ref() else{return;};
    let w=f.width();
    for _ in 0..f.tiles.len(){
        let Some(Some(finish))=finishes.get(at) else{break;};
        let Some(&((dx,dy),_,_,_))=TONGUE_FACINGS.iter().find(|v|finish==v.1) else{break;};
        let x=(at%w) as f64+dx as f64;
        let y=(at/w) as f64+dy as f64;
        let Some(next)=crate::portals::cell(f,x,y) else{break;};
        if !tongue_at(f,next)
            || !crate::engine::actor_passable(r,a,x,y)||crate::engine::bulwark_blocks(r,a,x,y)
            || !crate::ichor::movement_allowed(r,a,x,y)
            || f.doors.as_ref().and_then(|d|d.get(&next.to_string())).is_some_and(|d|!d.open)
            || std::iter::once(&r.player).chain(r.actors_at(r.depth)).any(|other|
                other.id!=id&&!other.dead.value_or(false)&&other.hp>0.
                &&crate::dreamwalking::same_plane(r,a,other)&&crate::portals::same_position(r,other,x,y))
        {break;}
        at=next;
    }
    if at!=start {
        if let Some(a)=crate::engine::actor_mut_trusted(r,id){
            a.x=(at%w) as f64;
            a.y=(at/w) as f64;
        }
    }
}

fn base_tile(tile: &str) -> Result<&str, String> {
    Ok(match tile {
        "wall"|"tree"|"grass"|"chasm"|"speed-up"|"lava"|"acid"|"brimstone"|"teeth"|"mouth"|"brush"|"grate"|"wrongspace"|"up"|"down" => tile,
        "pollen flowers" => "grass",
        "deep water" => "water",
        "shallow water" => "shallow-water",
        "acid river" => "acid",
        "incineration trap"|"everdark trap"|"death gas trap"|"ground arms"|
        "wall vent"|"ground vent"|"portal"|"hellfire"|"hellfire river"|
        "chiseled stone"|"rocky earth"|"flesh"|"sand"|"uneven stone"|"honeycomb"|"Extradimensional Space"|
        "snow"|"ice"|"contorted flesh"|"stomach lining"|"tongue"|"otherworldly stone"|"honey"|"tongue slide"|"gums"|"trap door"|"cleansing dark vent"|"cleansing fire vent"|"cleansing brazier" => "floor",
        _ => return Err(format!("Unsupported rooms-first terrain: {tile}")),
    })
}

fn open_for_stair(s: &str) -> bool {
    matches!(s, "floor" | "grass" | "shallow-water" | "speed-up")
}

fn floor_from_plan(p: Plan, depth: u32, cyclic_vents: bool) -> Result<Floor, String> {
    let n = WIDTH * HEIGHT;
    if (p.width, p.height, p.depth) != (WIDTH, HEIGHT, depth)
        || [p.tiles.len(),p.materials.len(),p.ground.len()].into_iter().any(|len| len != n)
        || (depth < 40) != p.down.is_some()
        || p.history.next_up_anchor.map(index).transpose()?.is_some() != (depth < 40)
        || p.history.sphinx_first_depth.is_some_and(|d| !(16..=depth).contains(&d)) {
        return Err(format!("Rooms-first floor {depth} has malformed dimensions, stairs or history"));
    }
    let mut tiles = p.tiles.iter().map(|t| base_tile(t).map(str::to_owned)).collect::<Result<Vec<_>,_>>()?;
    if p.up.sides.len() != 2 || p.down.as_ref().is_some_and(|s| s.sides.len() != 2) {
        return Err("Rooms-first stair frame did not contain two sides".into());
    }
    let up_approach = index(p.up.approach)?;
    for (s, kind) in std::iter::once((&p.up, "up")).chain(p.down.as_ref().map(|s| (s, "down"))) {
        let middle = index(s.middle)?;
        let approach = index(s.approach)?;
        if tiles[middle] != kind || !open_for_stair(&tiles[approach])
            || s.middle[0].abs_diff(s.approach[0])+s.middle[1].abs_diff(s.approach[1]) != 1
            || s.sides.iter().any(|&side| index(side).map_or(true,|i| tiles[i] != "wall"))
            || tiles.iter().filter(|&t| t == kind).count() != 1 {
            return Err(format!("Invalid {kind} stair on rooms-first floor {depth}"));
        }
    }

    let mut doors = indexmap::IndexMap::new();
    for point in p.doors {
        let i = index(point)?;
        if tiles[i] == "wall" { tiles[i] = "floor".into(); }
        if !open_for_stair(&tiles[i]) || doors.insert(i.to_string(), FloorDoorsEntry::default()).is_some() {
            return Err("Invalid or repeated rooms-first door".into());
        }
    }
    let substrates = p.ground.iter().map(|base| {
        match base.as_str() {
            "chiseled stone" => "tiled",
            "rocky earth" | "uneven stone" | "otherworldly stone" => "rock",
            "sand" => "sand",
            _ => "earth",
        }.into()
    }).collect::<Vec<_>>();
    let lights = tiles.iter().map(|t| (-2.0 * (depth as f64 - 1.) + match t.as_str() {
        "wall" | "tree" => -35., "chasm" => -45., "brush" => -90., _ => 0.,
    }).max(-99.)).collect();
    let mut sources = Vec::new();
    for t in p.torches {
        index(t.at)?;
        if !t.power.is_finite() || t.power <= 0. || !t.falloff.is_finite() || t.falloff <= 0. {
            return Err("Invalid rooms-first torch lighting".into());
        }
        sources.push(FloorLightSourcesEntry { x:t.at[0] as f64,y:t.at[1] as f64,power:t.power,falloff:t.falloff,kind:"torch".to_string().into() });
    }
    let mut waterfalls=indexmap::IndexMap::new();
    for (p,mark) in p.waterfalls {
        let at=index(p)?;
        let source=mark&WATERFALL_SOURCE!=0;
        let drop=mark&WATERFALL_DROP!=0;
        if mark&15==0 || (source&&drop) || (source&&tiles[at]!="wall") ||
            (drop&&tiles[at]!="chasm") || (!source&&!drop&&matches!(tiles[at].as_str(),"wall"|"tree"|"chasm")) ||
            waterfalls.insert(at,mark).is_some() {
            return Err("Invalid or repeated rooms-first waterfall mark".into());
        }
    }
    if !valid_blizzard_tiles(&p.blizzards,&p.tiles) {
        return Err("Invalid or repeated rooms-first blizzard tile".into());
    }
    let mut currents = vec![0.0; n];
    for c in p.currents {
        let at = index(c.at)?;
        if tiles[at] != "water" { return Err("Rooms-first depth current exists outside deep water".into()); }
        currents[at] = crate::currents::DIRECTIONS.iter().position(|&d| d == (c.direction[0],c.direction[1]))
            .ok_or("Invalid rooms-first current direction")? as f64;
    }

    let mut portal_dest = BTreeMap::new();
    for link in p.portals {
        let at = index(link.at)?;
        let to = index(link.to)?;
        if at == to || p.tiles[at] != "portal" || p.tiles[to] != "portal" || portal_dest.insert(at, to).is_some() {
            return Err("Invalid or repeated rooms-first portal".into());
        }
    }
    let mut portals = Vec::new();
    for (&a, &b) in &portal_dest {
        if portal_dest.get(&b) != Some(&a) { return Err("Unpaired rooms-first portal".into()); }
        if a < b {
            let color_index = portals.len() as u8;
            portals.push(crate::portals_generation::PortalPair { a,b,color_index });
        }
    }
    if portals.len() > crate::portals_generation::MAX_PAIRS { return Err("Too many rooms-first portal pairs".into()); }
    let mut links = BTreeMap::new();
    for w in p.wrongspace {
        let at = index(w.at)?;
        let to = w.to.map(index).transpose()?;
        if w.group == 0 || to == Some(at) || !matches!(w.kind.as_str(), "wrongspace"|"speed-up")
            || p.tiles[at] != w.kind || to.is_some_and(|i| p.tiles[i] != w.kind)
            || links.insert(at, Link { at, to, group:w.group, speed:w.kind=="speed-up" }).is_some() {
            return Err("Invalid or repeated rooms-first Wrongspace link".into());
        }
    }

    let mut vents = Vec::new();
    let mut hazards = crate::terrain_runtime::RoomsHazardState::default();
    for (i, tile) in tiles.iter().enumerate() {
        if tile == "brimstone" {
            hazards.brimstone.insert(i,crate::terrain_runtime::Brimstone::WindingDown);
        }
    }
    for v in p.vents {
        let at = index(v.at)?;
        if !(10..=30).contains(&v.period) || v.first_pulse > v.period || !(1..=12).contains(&v.radius)
            || !matches!(v.gas.as_str(),"caustic"|"paralysis"|"flammable"|"everdark")
            || hazards.vents.insert(at,crate::terrain_runtime::RoomsVent {radius:v.radius,period:v.period,cyclic:cyclic_vents}).is_some() {
            return Err("Invalid or repeated rooms-first gas vent".into());
        }
        // Do not consume/rearrange any of the planner's seed rolls. Retain
        // caustic/paralysis; deterministically split its old third choice.
        let gas=if cyclic_vents && v.gas=="flammable" {
            if (at + v.period as usize) % 2 == 0 {"caustic".into()} else {"paralysis".into()}
        } else {v.gas};
        vents.push(GasVent { at: at as f64, gas, countdown:v.first_pulse as f64,
            phase:"waiting".into(), ..Default::default() });
    }
    let grates = p.tiles.iter().enumerate().filter(|(_, t)| *t=="grate").map(|(i,_)| i as f64).collect::<Vec<_>>();
    let ice = p.tiles.iter().map(|t| t=="ice").collect::<Vec<_>>();
    let snow = p.tiles.iter().map(|t| t=="snow").collect::<Vec<_>>();
    let hellfire = p.tiles.iter().map(|t| t=="hellfire" || t=="hellfire river").collect::<Vec<_>>();
    for (at,_) in tiles.iter().enumerate().filter(|(_,t)| *t=="lava") {
        sources.push(FloorLightSourcesEntry { x:(at%WIDTH) as f64,y:(at/WIDTH) as f64,
            power:52.,falloff:13.,kind:"lava".to_string().into() });
    }

    let mut floor=Floor {
        width:(WIDTH as f64).into(), height:(HEIGHT as f64).into(), depth:depth as f64,
        domain:"Dungeon".into(), dirty:true, lights, seen:vec![false;n], tiles,
        substrates:substrates.into(), light_sources:sources.into(),
        entrance: if depth==1 { crate::entrance::Entrance {x:p.up.middle[0] as f64,y:p.up.middle[1] as f64}.into() } else { Field::Missing },
        doors: doors.into(), currents: currents.into(), ice: ice.into(), snow:snow.into(), speed_up_terrain: true.into(),
        hellfire:hellfire.into(), portals:portals.into(), grates:grates.into(), vents:vents.into(),
        rooms_hazard_state:hazards.into(),
        rooms_first_terrain:p.tiles.into(), rooms_first_materials:p.materials.into(),
        rooms_first_waterfalls:if waterfalls.is_empty(){Field::Missing}else{waterfalls.into()},
        rooms_first_blizzards:if p.blizzards.is_empty(){Field::Missing}else{p.blizzards.into()},
        rooms_first_history:p.history.into(), rooms_first_up_approach:up_approach.into(),
        rooms_first_links:links.into_values().collect::<Vec<_>>().into(),
        ..Default::default()
    };
    crate::shifting_pit::install(&mut floor,&p.shifting_pits)?;
    for (lever,grate) in p.cages {
        let (lever,grate)=(index(lever)?,index(grate)?);
        if floor.tiles[lever]!="wall" || floor.tiles[grate]!="grate"
            || !crate::monster_cage::adjacent(lever,grate,WIDTH)
            || floor.rooms_first_cages.get_or_insert_with(BTreeMap::new).insert(lever,grate).is_some(){
            return Err("Invalid rooms-first cage lever or grate".into());
        }
    }
    crate::trap_doors::install(&mut floor,p.trap_doors)?;
    crate::cleansing_rooms::install(&mut floor,p.cleansing_rooms)?;
    crate::pollen::install(&mut floor);
    Ok(floor)
}

pub(crate) fn ensure_floors(r: &mut Run, to: u32) -> Result<(), String> {
    crate::creature_index::check_player(r)?;
    let mut draft = r.clone();
    let from = draft.floors.last().map_or(1, |f| f.depth as u32 + 1);
    if from > to.min(40) { return Ok(()); }
    for depth in from..=to.min(40) {
        let floor = if draft.rooms_first_least_used_birth.value_or(false) || (draft.rooms_first_waterfall_slots_birth.value_or(false)
            && crate::rooms_population::godbeast_kind(&draft,depth).as_deref()==Some("Borge"))
        {
            let (accepted,floor)=populate_checked(&draft,depth)?;
            draft=accepted;
            floor
        } else {
            let payload = planner(&draft, depth, draft.floors.last().and_then(|f| f.rooms_first_history.as_ref()))?;
            let mut floor = floor_from_payload(&draft,depth,&payload)?;
            crate::rooms_population::install(&mut draft, &mut floor, &payload)
                .map_err(|e| format!("Invalid rooms-first population for floor {depth}: {e}"))?;
            floor
        };
        draft.floors.push(Arc::new(floor));
        crate::water_blood::register_kelpie_sources(&mut draft, depth as f64);
        crate::zillennia_ground::initialize_floor(&mut draft, depth as f64);
    }
    draft.actors.validate_allocator(draft.player.id,draft.depth,draft.next_id)?;
    draft.actors.adopt_epoch_from(&r.actors);
    *r = draft;
    Ok(())
}

fn floor_from_payload(r:&Run,depth:u32,payload:&Value)->Result<Floor,String>{
    let plan: Plan=serde_json::from_value(payload.clone())
        .map_err(|e| format!("Invalid rooms-first layout for floor {depth}: {e}"))?;
    floor_from_plan(plan,depth,r.rooms_first_cyclic_vents_birth.value_or(false))
}

/// Legacy runs retry only Borge; new runs also retry failed dream placement. Candidate population is
/// transactional, so a rejected layout cannot spend actor/item IDs.
fn populate_checked(draft:&Run,depth:u32)->Result<(Run,Floor),String>{
    let mut accepted=None;
    native::generate_with_population_check_and_puddles(&draft.seed,depth,
        draft.floors.last().and_then(|f|f.rooms_first_history.as_ref()),&crate::rooms_population::extras(draft,depth),
        crate::finale::landing_and_teeth_current(draft),draft.rooms_first_everdark_birth.value_or(false),
        true,draft.rooms_first_plant_groves_birth.value_or(false),draft.rooms_first_blizzard_birth.value_or(false),draft.rooms_first_shifting_pits_birth.value_or(false),draft.rooms_first_puddles_birth.value_or(false),draft.rooms_first_outposts_birth.value_or(false),draft.rooms_first_corn_outposts_birth.value_or(false),draft.rooms_first_pale_outposts_birth.value_or(false),draft.rooms_first_bee_outposts_birth.value_or(false),draft.rooms_first_caged_monsters_birth.value_or(false),draft.rooms_first_coven_outposts_birth.value_or(false),draft.rooms_first_loot_pacing_birth.value_or(false),draft.rooms_first_tongue_slides_birth.value_or(false),draft.rooms_first_trap_doors_birth.value_or(false),draft.rooms_first_cleansing_birth.value_or(false),draft.rooms_first_obsidian_birth.value_or(false),draft.rooms_first_pollen_birth.value_or(false),draft.rooms_first_least_used_birth.value_or(false),draft.rooms_first_feature_density_birth.value_or(false),|payload|{
            let mut floor=floor_from_payload(draft,depth,payload)?;
            let mut trial=draft.clone();
            match crate::rooms_population::install_classified(&mut trial,&mut floor,payload) {
                Ok(())=>{accepted=Some((trial,floor));Ok(true)}
                Err(crate::rooms_population::InstallError::BorgeLayout)=>Ok(false),
                Err(crate::rooms_population::InstallError::DreamLayout) if draft.rooms_first_least_used_birth.value_or(false)=>Ok(false),
                Err(e)=>Err(format!("Invalid rooms-first population for floor {depth}: {e}")),
            }
        })?;
    accepted.ok_or_else(||format!("Rooms-first accepted population missing for floor {depth}"))
}

#[test]
fn waterfall_borge_seed_retries_and_generates_all_40_floors()->Result<(),String>{
    let mut run=crate::startup::create_avatar_run_rooms_first_native("terrain-census-r52-0077")?;
    ensure_floors(&mut run,40)?;
    assert_eq!(run.floors.len(),40);
    let f=&run.floors[4];
    let e=f.godbeast_event.as_ref().expect("the retry must install Borge");
    assert_eq!(e.kind,"Borge");
    assert!(e.altar.as_ref().is_some());
    assert!(validate_waterfalls(f,true));
    assert!(f.rooms_first_waterfalls.as_ref().into_iter().flat_map(|m|m.keys()).all(|at| {
        let x=(at%f.width()) as f64;
        let y=(at/f.width()) as f64;
        (e.x-x).abs()>crate::borge::RADIUS as f64 || (e.y-y).abs()>crate::borge::RADIUS as f64
    }));
    assert!(crate::storage::serialize(&run).is_ok());
    Ok(())
}

pub(crate) fn active_link(f:&Floor, at:usize) -> Option<&Link> {
    let links=f.rooms_first_links.as_ref()?;
    let l=&links[links.binary_search_by_key(&at, |v|v.at).ok()?];
    let live=f.tiles.get(at)?.as_str();
    (live==if l.speed { "speed-up" } else { "wrongspace" }
        && l.to.is_none_or(|to|crate::shifting_pit::covering(f,to).is_none())).then_some(l)
}

/// Saved overlays are tiny, immutable, disjoint wall-to-chasm paths.
fn validate_waterfalls(f:&Floor,enabled:bool)->bool{
    if f.rooms_first_waterfalls.is_missing(){return true;}
    let Some(marks)=f.rooms_first_waterfalls.as_ref().filter(|m|!m.is_empty()&&enabled)else{return false;};
    let Some(terrain)=f.rooms_first_terrain.as_ref()else{return false;};
    let (w,h)=(f.width(),f.height());
    if w==0||h==0{return false;}
    let neighbor=|i:usize,d:u8|->Option<usize>{
        let &(dx,dy)=[(0,-1),(1,0),(0,1),(-1,0)].get(usize::from(d))?;
        let x=(i%w).checked_add_signed(dx)?;
        let y=(i/w).checked_add_signed(dy)?;
        (x<w&&y<h).then_some(y*w+x)
    };
    for (&i,&mark) in marks{
        let Some(tile)=terrain.get(i).map(String::as_str)else{return false;};
        let source=mark&WATERFALL_SOURCE!=0;
        let drop=mark&WATERFALL_DROP!=0;
        let directions=mark&15;
        let down=(mark>>4)&3;
        if source&&drop || directions.count_ones()!=if source||drop{1}else{2} ||
            (!drop&&directions&(1<<down)==0) || (drop&&down!=0) ||
            (source&&tile!="wall") || (drop&&tile!="chasm") ||
            (!source&&!drop&&matches!(tile,"wall"|"tree"|"chasm"|"pit")){
            return false;
        }
        for dir in 0u8..4 {
            if directions&(1<<dir)!=0 &&
                !neighbor(i,dir).and_then(|j|marks.get(&j)).is_some_and(|v|v&(1<<((dir+2)%4))!=0){
                return false;
            }
        }
    }
    let mut visited=std::collections::BTreeSet::new();
    for (&source,&mark) in marks.iter().filter(|(_,mark)|**mark&WATERFALL_SOURCE!=0){
        let (mut i,mut mark)=(source,mark);
        loop{
            if !visited.insert(i){return false;}
            if mark&WATERFALL_DROP!=0{break;}
            let Some(j)=neighbor(i,(mark>>4)&3)else{return false;};
            let Some(&next)=marks.get(&j)else{return false;};
            if next&WATERFALL_SOURCE!=0{return false;}
            (i,mark)=(j,next);
        }
    }
    visited.len()==marks.len()
}

pub(crate) fn blizzard_base_tile(tile:&str)->bool {
    matches!(tile,"snow"|"ice"|"uneven stone")
}

fn valid_blizzard_tiles(overlay:&[usize],base:&[String])->bool {
    overlay.windows(2).all(|w|w[0]<w[1])
        && overlay.iter().all(|&i|base.get(i).is_some_and(|t|blizzard_base_tile(t)))
}

/// Sparse, deterministic tile overlay. Kept separate so movement, appearance
/// and materials of the underlying tile retain their native meaning.
pub fn blizzard_at(f:&Floor,index:usize)->bool {
    f.rooms_first_blizzards.as_ref().is_some_and(|tiles|tiles.binary_search(&index).is_ok())
}

/// Blizzard Slow is derived from position. Yetis and Wendigos ignore it;
/// Slow from other sources remains independent.
pub fn blizzard_slows(r:&Run,a:&crate::Actor)->bool {
    if matches!(a.creature_kind.as_ref().map(String::as_str),Some("yeti"|"wendigo")) {return false;}
    !a.dead.value_or(false) && a.hp>0.
        && !crate::dreamwalking::dream_actor(r,a)
        && a.x>=0. && a.y>=0.
        && crate::dreamwalking::floor_in_plane(r,false).is_some_and(|f|
            a.x < f.width() as f64 && a.y < f.height() as f64
                && blizzard_at(f,a.y as usize*f.width()+a.x as usize))
}

#[test]
fn blizzard_does_not_slow_yetis_or_wendigos() {
    let f=Floor{depth:1.,tiles:vec!["snow".into();64],rooms_first_blizzards:vec![10usize].into(),..Default::default()};
    let r=Run{depth:1.,tick:2.,simulation_revision:52.0.into(),rooms_first_blizzard_birth:true.into(),
        floors:vec![std::sync::Arc::new(f)],..Default::default()};
    for species in ["yeti","wendigo","rat"] {
        let mut a=crate::population::create_actor_revision(species,2.,2.,1.,false,52.).unwrap();
        assert_eq!(a.creature_kind.as_ref().map(String::as_str),Some(species));
        assert_eq!(blizzard_slows(&r,&a),species=="rat");
        a.conditions.insert("slowed".into(),2.);
        assert!(crate::ai::slow_source(&r,&a),"Ordinary Slow still affects {species}");
    }
}

pub(crate) fn valid_shifting_substrate(tile:&str)->bool {
    matches!(tile,"floor"|"water"|"shallow-water"|"bridge") || base_tile(tile).is_ok()
}

pub(crate) fn validate(r:&Run) -> bool {
    if r.rooms_first_birth.is_missing() { return r.floors.iter().all(|f| f.rooms_first_history.is_missing()&&f.rooms_first_waterfalls.is_missing()&&f.rooms_first_blizzards.is_missing()&&f.rooms_first_shifting_pits.is_missing()&&f.rooms_first_cages.is_missing()&&f.rooms_first_trap_doors.is_missing()&&f.rooms_first_cleansing_rooms.is_missing()&&f.sphincter_schedule.is_missing()&&f.rooms_first_pollen_sources.is_missing()); }
    if r.rooms_first_birth != Field::Value(true) || !crate::apollyon::current(r) || r.floors.is_empty() { return false; }
    r.floors.iter().enumerate().all(|(d,f)| {
        let depth=d as u32+1;
        let len=f.tiles.len();
        let Some(history)=f.rooms_first_history.as_ref() else {return false;};
        let Some(links)=f.rooms_first_links.as_ref() else {return false;};
        f.depth==depth as f64 && f.width()==WIDTH && f.height()==HEIGHT && len==WIDTH*HEIGHT
        && f.rooms_first_terrain.as_ref().is_some_and(|v| v.len()==len && v.iter().all(|s| base_tile(s).is_ok()))
        && f.rooms_first_materials.as_ref().is_some_and(|v| v.len()==len)
        && (f.rooms_first_blizzards.is_missing()||f.rooms_first_blizzards.as_ref().is_some_and(|v|
            !v.is_empty()&&valid_blizzard_tiles(v,f.rooms_first_terrain.as_ref().unwrap())))
        && crate::cleansing_rooms::validate(f,r.rooms_first_cleansing_birth.value_or(false))
        && crate::pollen::validate(f,r.rooms_first_pollen_birth.value_or(false))
        && crate::sphincters::validate(f,r.rooms_first_sphincters_birth.value_or(false))
        && crate::trap_doors::validate(f,r.rooms_first_trap_doors_birth.value_or(false))
        && crate::monster_cage::validate(f,r.rooms_first_caged_monsters_birth.value_or(false))
        && crate::shifting_pit::validate(f,r.rooms_first_shifting_pits_birth.value_or(false))
        && validate_waterfalls(f,r.rooms_first_everdark_birth.value_or(false))
        && crate::terrain_runtime::validate_vent_clouds(f,r.rooms_first_cyclic_vents_birth.value_or(false))
        && f.rooms_first_up_approach.as_ref().is_some_and(|&i| i<len)
        && history.next_up_anchor.is_some_and(|p|index(p).is_ok())==(depth<40)
        && history.feature_counts.is_some()==r.rooms_first_least_used_birth.value_or(false)
        && history.feature_counts.as_ref().is_none_or(|m| m.len()<=128 && m.iter().all(|(k,&n)| !k.is_empty() && k.len()<=80 && n>0 && n<=depth*64))
        && history.sphinx_first_depth.is_none_or(|v|(16..=depth).contains(&v))
        && links.windows(2).all(|w|w[0].at<w[1].at)
        && links.iter().all(|l|l.group>0 && l.at<len && l.to.is_none_or(|to|to<len && to!=l.at))
    })
}

/// Old fixtures always used a fixed 10-unit attenuation in the native game.
pub(crate) fn source_falloff(f: &Floor, source: &FloorLightSourcesEntry) -> f64 {
    if f.rooms_first_history.is_missing() { 10. } else { source.falloff }
}

pub(crate) fn source_active(f: &Floor, source: &FloorLightSourcesEntry) -> bool {
    source.kind.as_ref().is_none_or(|kind|kind!="lava")
        || crate::portals::cell(f,source.x,source.y).is_some_and(|i|f.tiles[i]=="lava")
}

/// Saved waterfall overlay bits; the low nibble contains the four cardinal edges.
pub const WATERFALL_SOURCE:u8=64;
pub const WATERFALL_DROP:u8=128;

#[test]
fn puddle_eel_reaches_the_native_run_as_a_submerged_actor() {
    use crate::Field;
    // Outpost options change the world seed's feature sequence. Search the
    // fixed census cohort for a scripted eel without relaxing the live checks.
    for i in 0..24 {
        let seed=format!("terrain-census-r52-{i:04}");
        let Ok(mut r)=crate::startup::create_avatar_run_rooms_first_native(&seed) else {continue};
        if ensure_floors(&mut r,2).is_err(){continue;}
        for depth in 3..=12 {
            let Ok(payload)=planner(&r,depth,r.floors.last().and_then(|f|f.rooms_first_history.as_ref())) else {break};
            let eel=payload["mobs"].as_array().unwrap().iter().find(|a|a["species"]=="eel" && a["scripted"]==true);
            if let Some(eel)=eel {
                let [x,y]=serde_json::from_value::<[usize;2]>(eel["at"].clone()).unwrap();
                ensure_floors(&mut r,depth).unwrap();
                let f=r.floors.last().unwrap();
                let at=y*f.width()+x;
                assert_eq!(f.tiles[at],"shallow-water");
                assert_eq!(r.actors_at(depth as f64).iter().filter(|a|a.x==x as f64&&a.y==y as f64).count(),1);
                let eel=r.actors_at(depth as f64).iter().find(|a|a.x==x as f64&&a.y==y as f64).unwrap();
                assert_eq!(eel.glyph,"e");
                assert_eq!(crate::engine::condition(eel,"underwater"),1.);
                assert!(crate::travel::habitat_valid(f,eel,eel.x,eel.y));
                assert_eq!(crate::replay::ReplayRecord::from_run(&r).rooms_first_puddles_birth,Field::Value(true));
                return;
            }
            if ensure_floors(&mut r,depth).is_err(){break;}
        }
    }
    panic!("native campaign seeds did not yield a scripted puddle eel");
}

#[test]
fn outpost_reaches_native_run_with_exact_guards_and_unique_crystal() {
    for i in 0..32 {
        let Ok(mut r)=crate::startup::create_avatar_run_rooms_first_native(&format!("outpost-start-{i}")) else {continue};
        assert!(!r.actors_at(r.depth).iter().any(|a|crate::outpost::guards(&r,a)));
        if ensure_floors(&mut r,4).is_err(){continue;}
        r.depth=4.;
        let guards:Vec<_>=r.actors_at(r.depth).iter().filter(|a|crate::outpost::guards(&r,a)).collect();
        if guards.is_empty(){continue;}
        let mut counts=std::collections::BTreeMap::<i64,(usize,usize)>::new();
        for a in guards {
            let site=crate::engine::condition(a,crate::outpost::ROOM) as i64;
            let entry=counts.entry(site).or_default();
            match a.creature_kind.as_ref().map(String::as_str) {
                Some("hemogoblin")=>{assert!(a.heartless.value_or(false));entry.0+=1;},
                Some("hemogoblin-bloodmancer")=>{entry.1+=1;},
                other=>panic!("Unexpected outpost guard {other:?}"),
            }
        }
        assert!(counts.values().all(|&n|n==(16,4)));
        for &id in counts.keys(){
            assert_eq!(r.actors_at(r.depth).iter().filter(|a|
                crate::engine::condition(a,crate::outpost::ROOM) as i64==id
                && !a.heartless.value_or(false)).count(),3);
        }
        let crystals=r.ground.get(&r.depth.to_string()).unwrap().iter().filter(|g|
            g.item.effect.as_ref().is_some_and(|e|e==crate::outpost::CRYSTAL));
        let crystals=crystals.cloned().collect::<Vec<_>>();
        assert_eq!(crystals.len(),counts.len());
        let taken=&crystals[0];
        let before=r.actors_at(r.depth).iter().filter(|a|crate::outpost::guards(&r,a)).count();
        r.player.x=taken.x;
        r.player.y=taken.y;
        // Deliberately merge the pickup into an existing stack.
        r.inventory.push(crate::outpost::crystal(999_001.));
        assert!(crate::inventory::collect_underfoot(&mut r,20.).unwrap()>0);
        assert_eq!(r.actors_at(r.depth).iter().filter(|a|crate::outpost::guards(&r,a)).count(),before-20);
        assert!(r.inventory.iter().any(|i|i.id==999_001. && crate::inventory::quantity(i)==2.));
        assert!(crate::replay::ReplayRecord::from_run(&r).rooms_first_outposts_birth.value_or(false));
        return;
    }
    panic!("No Hemogoblin outpost on floor four among 32 native seeds");
}

#[test]
fn pale_outpost_real_pickup_and_heart_rules(){
    for seed in 0..48{
        let Ok(mut r)=crate::startup::create_avatar_run_rooms_first_native(&format!("pale-outpost-start-{seed}"))else{continue};
        if ensure_floors(&mut r,10).is_err(){continue;}
        r.depth=10.;
        let Some(a)=r.actors_at(r.depth).iter().find(|a|crate::outpost::guards(&r,a)
            && a.abilities.iter().any(|id|id=="enemy:pale:gas-immunity"))else{continue};
        let site=crate::engine::condition(a,crate::outpost::ROOM);
        let room_id=site as usize%10000-1;
        let mut roster=vec![];
        for a in r.actors_at(r.depth).iter().filter(|a|crate::engine::condition(a,crate::outpost::ROOM)==site){
            let species=crate::revision50_creature_identity::display_name(&a.name);
            assert_eq!(a.heartless.value_or(false),!matches!(species.as_ref(),"Pale Gasser"|"Pale Screamer"));
            roster.push(species.into_owned());
        }
        roster.sort_unstable();
        assert_eq!(roster,["Pale Chomper","Pale Chomper","Pale Gasser","Pale Screamer","Pale Spitter","Pale Spitter"]);
        let id=r.floor().unwrap().outpost_rooms.as_ref().unwrap()[&room_id].crystal_id.unwrap();
        let g=r.ground[&r.depth.to_string()].iter().find(|g|g.item.id==id).unwrap();
        assert_eq!(g.item.effect.as_ref().map(String::as_str),Some(crate::outpost::CRYSTAL));
        r.player.x=g.x;r.player.y=g.y;
        assert!(crate::inventory::collect_underfoot(&mut r,20.).unwrap()>0);
        assert!(!r.actors_at(r.depth).iter().any(|a|crate::engine::condition(a,crate::outpost::ROOM)==site&&crate::outpost::guards(&r,a)));
        return;
    }
    panic!("No Pale outpost in native depth-ten samples");
}

#[test]
fn bee_outpost_native_queen_and_guard_roster_survive_save() {
    for i in 0..12 {
        let seed=format!("bee-outpost-native-{i}");
        let Ok(mut r)=crate::startup::create_avatar_run_rooms_first_native(&seed) else {continue;};
        if ensure_floors(&mut r,34).is_err(){continue;}
        let mut nests=r.floors.iter().filter_map(|f|crate::pocket_biomes::nest(f).map(|_|f.depth));
        let depth=nests.next().expect("scripted Queen Nest by depth 34");
        assert_eq!(nests.next(),None);
        r.depth=depth;
        let r:crate::Run=serde_json::from_slice(&serde_json::to_vec(&r).unwrap()).unwrap();
        assert!(crate::replay::ReplayRecord::from_run(&r).rooms_first_bee_outposts_birth.value_or(false));
        let f=r.floor().unwrap();
        assert!(crate::pocket_biomes::validate(f));
        let nest=crate::pocket_biomes::nest(f).unwrap();
        let site=&f.outpost_rooms.as_ref().unwrap()[&nest.rooms[0]];
        assert!(site.valid(f));
        let queen=crate::engine::actor(&r,site.queen_id.unwrap()).unwrap();
        assert_eq!(queen.creature_kind.as_ref().map(String::as_str),Some("saidribee-queen"));
        assert_eq!(r.actors_at(depth).iter().filter(|a|a.creature_kind.as_ref().map(String::as_str)==Some("saidribee-queen")).count(),1);
        assert_eq!(nest.queen_cell,Some(queen.y as usize*f.width()+queen.x as usize));
        let guard_id=depth*10000.+(nest.rooms[0]+1) as f64;
        let guards:Vec<_>=r.actors_at(depth).iter().filter(|a|crate::engine::condition(a,crate::outpost::ROOM)==guard_id).collect();
        assert_eq!(guards.len(),6);
        assert_eq!(guards.iter().filter(|a|a.creature_kind.as_ref().map(String::as_str)==Some("long-saidri")).count(),4);
        assert_eq!(guards.iter().filter(|a|a.creature_kind.as_ref().map(String::as_str)==Some("saidri-guardian")).count(),2);
        assert!(guards.iter().all(|a|crate::outpost::guards(&r,a)));
        let honey=nest.honey_cell.unwrap();
        assert!(r.ground[&depth.to_string()].iter().any(|g|g.y as usize*f.width()+g.x as usize==honey));
        let queen_id=queen.id;
        let mut r=r;
        crate::engine::actor_mut_trusted(&mut r,queen_id).unwrap().dead=true.into();
        assert!(!r.actors_at(depth).iter().any(|a|crate::engine::condition(a,crate::outpost::ROOM)==guard_id && crate::outpost::guards(&r,a)));
        return;
    }
    panic!("No completed native route through depth 34");
}

#[test]
fn caged_monster_native_lever_bump_opens_one_grate_and_keeps_heart() {
    use crate::{engine::dispatch, model::Command as GameCommand};
    for i in 0..20 {
        let seed=format!("caged-monster-native-{i}");
        let Ok(mut r)=crate::startup::create_avatar_run_rooms_first_native(&seed) else {continue;};
        let Some(f)=r.floor() else {continue;};
        let Some((&lever,&grate))=f.rooms_first_cages.as_ref().and_then(|m|m.first_key_value()) else{continue;};
        let w=f.width();
        let captives:Vec<_>=r.actors_at(r.depth).iter().filter(|a|
            crate::monster_cage::adjacent(a.y as usize*w+a.x as usize,grate,w)
            && !pocket_room_has_access(f,a.y as usize*w+a.x as usize)).collect();
        assert_eq!(captives.len(),1);
        let a=captives[0];
        assert!(!a.heartless.value_or(false));
        assert!(native::is_cage_candidate(r.depth as u32,a.creature_kind.as_ref().unwrap()));
        let (gx,gy)=((grate%w) as f64,(grate/w) as f64);
        assert!(!crate::travel::can_traverse(&r,a,gx,gy));
        let (x,y)=((lever%w) as f64,(lever/w) as f64);
        let access=crate::generation::reachable_without_braziers(f,None);
        let p=access.iter().copied().find(|&p|crate::monster_cage::adjacent(p,lever,w)&&f.tiles[p]=="floor").unwrap();
        let (px,py)=((p%w) as f64,(p/w) as f64);
        r.player.x=px;r.player.y=py;
        let r2:crate::Run=serde_json::from_slice(&serde_json::to_vec(&r).unwrap()).unwrap();
        assert!(crate::monster_cage::pending(r2.floor().unwrap(),x,y));
        assert!(dispatch(&mut r,&GameCommand::Move{dx:x-px,dy:y-py}).unwrap().took_turn);
        assert_eq!((r.player.x,r.player.y),(px,py));
        let f=r.floor().unwrap();
        assert_eq!(f.tiles[grate],"floor");
        assert!(!f.grates.as_ref().unwrap().contains(&(grate as f64)));
        assert!(r.log.iter().any(|s|s=="The grate rises into a slot in the ceiling."));
        assert!(!crate::monster_cage::pull(&mut r,x,y));
        return;
    }
    panic!("No Caged Monster observed on any of 20 native first floors");
}

#[cfg(test)]
fn pocket_room_has_access(f:&Floor,at:usize)->bool {
    crate::generation::reachable_without_braziers(f,None).contains(&at)
}

#[test]
fn witch_coven_native_dungeon_garrison_and_amulet_pickup() {
    for seed in 0..64 {
        let Ok(mut r)=crate::startup::create_avatar_run_rooms_first_native(&format!("witch-coven-native-{seed}")) else{continue;};
        if ensure_floors(&mut r,20).is_err(){continue;}
        r.depth=20.;
        let f=r.floor().unwrap();
        let Some(sites)=f.outpost_rooms.as_ref() else{continue;};
        let mut found=None;
        for (&room,site) in sites {
            let Some(id)=site.amulet_id else{continue;};
            let e=r.ground[&r.depth.to_string()].iter().find(|e|e.item.id==id).unwrap();
            let at=e.y as usize*f.width()+e.x as usize;
            if f.rooms_first_terrain.as_ref().unwrap()[at]!="chiseled stone"{continue;}
            found=Some((room,e.x,e.y,e.item.clone()));break;
        }
        let Some((room,x,y,item))=found else{continue;};
        let site=r.depth*10000.+(room+1) as f64;
        let guards:Vec<_>=r.actors_at(r.depth).iter().filter(|a|crate::engine::condition(a,crate::outpost::ROOM)==site).collect();
        assert_eq!(guards.len(),4);
        assert_eq!(guards.iter().filter(|a|a.creature_kind.as_ref().map(String::as_str)==Some("witch")).count(),1);
        assert!(guards.iter().all(|a|crate::outpost::guards(&r,a)));
        for a in guards {
            let kind=a.creature_kind.as_ref().unwrap().as_str();
            if kind=="witch"{assert!(!a.heartless.value_or(false));}
            else {
                assert!(crate::witch::SUMMONS.contains(&kind));
                assert!(a.heartless.value_or(false));
                assert_eq!(crate::engine::condition(a,"witchSummoned"),1.);
            }
        }
        assert_eq!(item.amulet_tier,6.0.into());
        let mut r:crate::Run=serde_json::from_slice(&serde_json::to_vec(&r).unwrap()).unwrap();
        assert!(crate::replay::ReplayRecord::from_run(&r).rooms_first_coven_outposts_birth.value_or(false));
        r.inventory.clear();
        r.player.x=x;r.player.y=y;
        assert!(crate::inventory::collect_underfoot(&mut r,20.).unwrap()>0);
        assert!(r.inventory.iter().any(|i|i.id==item.id));
        assert!(!r.floor().unwrap().outpost_rooms.as_ref().is_some_and(|sites|sites.contains_key(&room)));
        assert!(!r.actors_at(r.depth).iter().any(|a|crate::engine::condition(a,crate::outpost::ROOM)==site && crate::outpost::guards(&r,a)));
        return;
    }
    panic!("No Dungeon Witch Coven on floor 20 among 64 native seeds");
}

#[test]
fn least_used_picker_round_trips_and_continues_deterministically() -> Result<(), String> {
    let mut run = crate::startup::create_avatar_run_rooms_first_native("terrain-census-r52-0011")?;
    ensure_floors(&mut run, 10)?;
    assert_eq!(run.rooms_first_least_used_birth, Field::Value(true));
    let counts = |floor: &Floor| floor.rooms_first_history.as_ref().unwrap().feature_counts.clone().unwrap();
    let before = counts(&run.floors[9]);
    assert!(!before.is_empty());
    assert!(before.keys().all(|k| !["ground vent", "wall vent", "everdark vent"].contains(&k.as_str())));
    let raw = crate::storage::serialize(&run).map_err(|e| e.to_string())?;
    let mut resumed = crate::storage::deserialize(&raw).map_err(|e| e.to_string())?;
    assert_eq!(before, counts(&resumed.floors[9]));
    ensure_floors(&mut run, 20)?;
    ensure_floors(&mut resumed, 20)?;
    assert_eq!(counts(&run.floors[19]), counts(&resumed.floors[19]));
    assert_eq!(run.floors[19].tiles, resumed.floors[19].tiles);
    assert!(before.iter().all(|(k, v)| counts(&resumed.floors[19])[k] >= *v));
    assert_eq!(crate::replay::ReplayRecord::from_run(&resumed).rooms_first_least_used_birth, Field::Value(true));
    Ok(())
}
