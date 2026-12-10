//! Native Rooms First horde selection. The budget search works on horde counts;
//! a separate rectangular assignment allocates individual creatures to cells.
use super::{geometry::{H, W}, rng::Random};
use serde::Deserialize;
use std::{collections::{BTreeMap, BTreeSet}, sync::OnceLock};

const N: usize = W as usize * H as usize;
const LIMIT: usize = 6;
const EPS: f64 = 1e-7;
const BIOMES: [&str; 14] = ["dungeon", "cave", "early-flesh", "meadow", "forest",
    "archipelago", "mountain", "saidribee-nest", "corn-dimension", "icey-tundra",
    "hell", "belly-of-the-beast", "rlyeh", "apollyonic"];

#[cfg_attr(test, derive(Deserialize))]
pub(super) struct Room {
    pub biome: String,
    pub center: usize,
    pub cells: Vec<usize>,
}

pub(super) struct Input<'a> {
    pub seed: &'a str,
    pub depth: u32,
    pub tiles: &'a [&'a str],
    pub rooms: &'a [Room],
    pub doors: &'a [usize],
    /// Fixtures, preplaced actors, scripted items, and stair approaches.
    pub reserved: &'a [usize],
    pub up: usize,
    pub loot: &'a [usize],
}

#[derive(Debug)]
pub(super) struct Body {
    pub species: String,
    pub at: usize,
}

#[derive(Debug)]
pub(super) struct Group {
    pub pack_id: String,
    pub room: usize,
    pub anchor: usize,
    pub tag: &'static str,
    pub bodies: Vec<Body>,
}

#[derive(Debug)]
pub(super) struct Plan {
    pub groups: Vec<Group>,
    pub points: f64,
    pub blessings: u32,
    pub count: usize,
    pub tier_match: Option<&'static str>,
    pub lair_match: Option<&'static str>,
}

#[derive(Deserialize)]
struct Catalog { hordes: Vec<Horde> }

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Horde {
    id: String,
    preset: Option<String>,
    members: Vec<Member>,
    monster_points: Option<f64>,
    blessings: u32,
    allowed_biomes: Option<Vec<String>>,
}

#[derive(Deserialize)]
struct Member { id: String, quantity: usize }

#[derive(Deserialize)]
struct Habitat { allow: Vec<String>, deny: Vec<String> }

#[derive(Deserialize)]
struct Habitats { assignments: BTreeMap<String, Habitat> }

#[derive(Deserialize)]
struct Aquatic { aquatic: BTreeSet<String> }

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ThreatTable { reference_player_dpr: f64, rows: BTreeMap<String, Threat> }

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Threat { effective_hp: f64, dpr: f64, pilot_dpr: Option<f64> }

type Members = Vec<(String, usize)>;
type Capacity = [usize; 4];
const DATA: &str = include_str!("../../../../../rooms-first/spawn-design/corpse-gods-hordes-active.json");
const HABITATS: &str = include_str!("../../../../../rooms-first/spawn-design/monster-biomes.json");
const AQUATIC: &str = include_str!("../../../../../rooms-first/spawn-design/r52-recipes.json");
const THREATS: &str = include_str!("../../../../../rooms-first/spawn-design/horde-threat-rows.json");

struct Deck {
    packs: Vec<Pack>,
    authored: usize,
    aquatic: BTreeSet<String>,
    rewards: BTreeMap<String,u32>,
}

struct Pack {
    id: String,
    points: f64,
    blessings: u32,
    members: Members,
    biomes: u16,
    demand: Capacity,
    extra: usize,
}

fn biome_bit(id: &str) -> u16 {
    BIOMES.iter().position(|&b| b == id).map_or(0, |i| 1 << i)
}

fn ordinary_species(species: &str) -> bool {
    !matches!(species, "flesh-administrator" | "saidribee-queen" | "ahvamitt" | "sphinx")
        && !species.starts_with("zillennia:") && !species.starts_with("phantasmii-nightmare")
}

fn flying(s: &str) -> bool {
    matches!(s, "cave-bat" | "short-saidri" | "giant-beetle" | "phoenix" | "chimera")
}

fn demand(members: &Members, aquatic: &BTreeSet<String>) -> Capacity {
    let (mut ground, mut wet, mut fly) = (0, 0, 0);
    for (id, n) in members {
        if aquatic.contains(id) { wet += n; }
        else if flying(id) { fly += n; }
        else { ground += n; }
    }
    [ground, wet, ground + wet, ground + wet + fly]
}

fn generated_price(members: &Members, table: &ThreatTable) -> f64 {
    let pilot = members.iter().any(|(id, _)| id == "hemogoblin-inventor");
    let mut attacks = [0.0_f64; 2];
    let mut hp = 0.;
    for (id, n) in members {
        let row = &table.rows[id];
        let dpr = if pilot { row.pilot_dpr.unwrap_or(row.dpr) } else { row.dpr };
        hp += row.effective_hp * *n as f64;
        for _ in 0..(*n).min(2) {
            if dpr > attacks[0] { attacks[1] = attacks[0]; attacks[0] = dpr; }
            else if dpr > attacks[1] { attacks[1] = dpr; }
        }
    }
    let raw = attacks.iter().sum::<f64>() * hp / table.reference_player_dpr;
    (raw * 100. + 0.5).floor() / 100. / 0.60
}

fn deck() -> &'static Deck {
    static DECK: OnceLock<Deck> = OnceLock::new();
    DECK.get_or_init(|| {
        let raw: Catalog = serde_json::from_str(DATA).expect("authored horde deck");
        let rules: Habitats = serde_json::from_str(HABITATS).expect("authored habitats");
        let aquatic = serde_json::from_str::<Aquatic>(AQUATIC).expect("authored aquatic roster").aquatic;
        let threat = serde_json::from_str::<ThreatTable>(THREATS).expect("authored threat table");
        let rewards: BTreeMap<_,_> = raw.hordes.iter().filter(|p| p.preset.as_deref() == Some("solo"))
            .map(|p| (p.members[0].id.clone(), p.blessings)).collect();
        let mut packs = Vec::new();
        for row in raw.hordes {
            let Some(points) = row.monster_points else { continue };
            if row.members.is_empty() || !row.members.iter().all(|m| ordinary_species(&m.id)) { continue; }
            let mut biomes = row.allowed_biomes.map_or((1 << BIOMES.len()) - 1,
                |v| v.iter().fold(0, |mask, id| mask | biome_bit(id)));
            for m in &row.members {
                let rule = &rules.assignments[&m.id];
                biomes &= rule.allow.iter().fold(0, |mask,id| mask | biome_bit(id)) &
                    !rule.deny.iter().fold(0, |mask,id| mask | biome_bit(id));
            }
            if biomes == 0 { continue; }
            let members: Members = row.members.into_iter().map(|m| (m.id, m.quantity)).collect();
            let blessings = members.iter().map(|(id,n)| rewards[id] * *n as u32).sum();
            assert_eq!(row.blessings, blessings, "stale reward for {}", row.id);
            packs.push(Pack { id: row.id, points: points / 0.6, blessings,
                demand: demand(&members, &aquatic), members, biomes, extra: 0 });
        }
        let authored = packs.len();
        let sorted = |mut m: Members| { m.sort(); m };
        let original: BTreeSet<_> = packs.iter().map(|p| sorted(p.members.clone())).collect();
        let solo: BTreeSet<_> = packs.iter().filter(|p| p.id.starts_with("solo:"))
            .map(|p| p.members[0].0.clone()).collect();
        let mut generated = BTreeMap::<Members,(u16,usize)>::new();
        for base in &packs {
            let count: usize = base.members.iter().map(|(_,n)| n).sum();
            if count == 0 || count >= LIMIT || base.members.iter().any(|(id,_)|
                !solo.contains(id) || !threat.rows.contains_key(id)) { continue; }
            let mut frontier = BTreeSet::from([sorted(base.members.clone())]);
            for extra in 1..=LIMIT-count {
                let mut next = BTreeSet::new();
                for m in frontier {
                    for i in 0..m.len() {
                        let mut a = m.clone();
                        a[i].1 += 1;
                        next.insert(a);
                    }
                }
                for m in next.difference(&original) {
                    let entry = generated.entry(m.clone()).or_insert((0, extra));
                    entry.0 |= base.biomes;
                    entry.1 = entry.1.min(extra);
                }
                frontier = next;
            }
        }
        for (members, (biomes,extra)) in generated {
            let tag = members.iter().map(|(id,n)| format!("{id}*{n}")).collect::<Vec<_>>().join("+");
            let blessings = members.iter().map(|(id,n)| rewards[id] * *n as u32).sum();
            packs.push(Pack { id: format!("generated:{tag}"), points: generated_price(&members,&threat),
                blessings, demand: demand(&members,&aquatic), members, biomes, extra });
        }
        Deck { packs, authored, aquatic, rewards }
    })
}

pub(super) fn species_blessings(kind: &str) -> u32 {
    deck().rewards.get(kind).copied().unwrap_or(0)
}

#[derive(Clone,Copy)]
struct Budget { lo: f64, hi: f64, bless_lo: usize, bless_hi: usize }

fn budget(depth: u32) -> Budget {
    let mut points = 400.;
    for d in 2..=depth {
        points *= if d % 5 == 0 { if d > 30 { 2. } else { 1.5 } }
            else if d > 30 { 1.3 } else if d > 20 { 1.2 } else { 1.1 };
    }
    let bless = if depth >= 20 { 80 } else { (2. * 40_f64.powf(f64::from(depth-1) / 19.)).round() as usize };
    Budget { lo: points, hi: points * 1.5, bless_lo: bless, bless_hi: bless * 3 / 2 }
}

#[derive(Clone, Copy)]
enum Tier { Heavy, Average, Light }

impl Tier {
    fn name(self) -> &'static str {
        match self { Self::Heavy => "heavy",Self::Average => "average", Self::Light => "light" }
    }

    fn band(self, strict: bool) -> (f64,f64,f64) {
        match (self, strict) {
            (Self::Heavy,true) => (1.5, 2., 2.5),
            (Self::Average,true) => (0.75,1.,1.25),
            (Self::Light,true) => (0.375,0.5,0.625),
            (Self::Heavy,false) => (1.,2.,f64::INFINITY),
            (Self::Average,false) => (0.,1.,f64::INFINITY),
            (Self::Light,false) => (0.,0.5,1.),
        }
    }
}

fn slot_count(depth:u32)->usize{6+depth as usize/5}

fn average_slot_budget(b:Budget, slots:usize)->f64{(b.lo+b.hi)/(2.*slots as f64)}

/// Rate each even corn as a solo threat; adding bodies to a pack can't make
/// an otherwise weak individual eligible. Use the authored bands, not the
/// solver's last-resort relaxed bands, whose Medium ceiling is unbounded.
pub(super) fn corn_guard_pair(depth:u32)->Option<[&'static str;2]>{
    let b=budget(depth);
    let average=average_slot_budget(b,slot_count(depth));
    let mask=biome_bit("corn-dimension");
    let pairs=[["horn-6","horn-7"],["horn-4","horn-5"],["horn-2","horn-3"]];
    for tier in [Tier::Average,Tier::Heavy]{
        let (low,_,high)=tier.band(true);
        if let Some(pair)=pairs.into_iter().find(|[even,_]|
            deck().packs.iter().any(|p|p.id.strip_prefix("solo:")==Some(*even) &&
                p.biomes&mask!=0 && p.points<=b.hi+EPS && p.blessings as usize<=b.bless_hi &&
                p.points+EPS>=low*average && p.points<=high*average+EPS))
        {return Some(pair);}
    }
    None
}

/// The scripted biome exception is scoped to the outpost only. A band
/// match for any of its four Greater solo species upgrades the entire group.
pub(super) fn pale_outpost_roster(depth:u32)->[&'static str;6]{
    let b=budget(depth);
    let average=average_slot_budget(b,slot_count(depth));
    let (low,_,high)=Tier::Average.band(true);
    let has_greater=deck().packs.iter().any(|p|
        p.id.strip_prefix("solo:").is_some_and(|id|crate::outpost::GREATER_PALES.contains(&id)) &&
        p.points<=b.hi+EPS && p.blessings as usize<=b.bless_hi &&
        p.points+EPS>=low*average && p.points<=high*average+EPS);
    if has_greater {crate::outpost::GREATER_PALES}else{crate::outpost::PALES}
}

/// The scripted outposts keep their authored habitats, but no individual
/// guard may exceed the ordinary maximum solo threat for this depth.
pub(super) fn outpost_member_allowed(depth:u32,species:&str)->bool{
    let b=budget(depth);
    let maximum=Tier::Heavy.band(true).2*average_slot_budget(b,slot_count(depth));
    deck().packs.iter().any(|p|p.id.strip_prefix("solo:")==Some(species)
        && p.points<=maximum+EPS && p.points<=b.hi+EPS && p.blessings as usize<=b.bless_hi)
}

/// Covens follow the Witch's habitat. New runs use an explicit floor 10
/// debut; retain the original solo threat gate for recorded legacy runs.
pub(super) fn coven_allowed(depth:u32, biome:usize, from:u32)->bool {
    if depth<from || depth>=40 || !super::biomes::active_at(depth,biome) {return false;}
    let bit=biome_bit(BIOMES[biome]);
    (from == 10 || outpost_member_allowed(depth,crate::outpost::WITCH))
        && deck().packs.iter().any(|p|p.id=="solo:witch" && p.biomes&bit!=0)
}

/// Authored solos only, at the exact future floor's native threat and biome bands.
pub(super) fn cage_candidates(depth:u32)->Vec<&'static str> {
    let target=depth+5;
    if target>40 {return Vec::new();}
    let d=deck();
    let b=budget(target);
    let average=average_slot_budget(b,slot_count(target));
    let active=BIOMES.iter().enumerate().filter(|(i,_)|super::biomes::active_at(target,*i))
        .fold(0,|mask,(_,id)|mask|biome_bit(id));
    d.packs[..d.authored].iter().filter_map(|p|{
        let kind=p.id.strip_prefix("solo:")?;
        // Aquatics and rooted or scripted bodies aren't appropriate for a walk-in stone cell.
        if d.aquatic.contains(kind) || matches!(kind,"dryad"|"bastidion"|"vent-fungus"|"man-eating-plant"|"hemogoblin-mech"|"hemogoblin-inventor"|"samara") {
            return None;
        }
        let admitted=if target==40 {kind=="dragon"} else {
            p.biomes&active!=0 && p.blessings as usize<=b.bless_hi &&
                [Tier::Light,Tier::Average,Tier::Heavy].into_iter().any(|tier|{
                    let (lo,_,hi)=tier.band(true);
                    p.points>=lo*average && p.points<=hi*average
                })
        };
        admitted.then_some(kind)
    }).collect()
}

fn tiers(depth:u32,rng:&mut Random) -> Vec<Tier> {
    let n = slot_count(depth);
    let high = n/5 + usize::from(rng.below(5) < n%5);
    let low = n/5 + usize::from(rng.below(5) < n%5);
    (0..n).map(|i| if i < high { Tier::Heavy } else if i < n-low { Tier::Average }
        else { Tier::Light }).collect()
}

fn xy(at:usize) -> (usize,usize) { (at % W as usize, at / W as usize) }
fn index(x:usize,y:usize) -> usize { y * W as usize + x }
fn l1(a:usize,b:usize) -> usize {
    let ((x,y),(u,v)) = (xy(a),xy(b));
    x.abs_diff(u) + y.abs_diff(v)
}

fn visible(from:usize,to:usize,opaque:&[bool]) -> bool {
    let ((x,y),(u,v)) = (xy(from),xy(to));
    let (ax,ay) = (x.abs_diff(u),y.abs_diff(v));
    let (sx,sy) = (if u>x {1} else {-1},if v>y {1} else {-1});
    let (mut x,mut y,mut i,mut j) = (x as isize,y as isize,0,0);
    while i<ax || j<ay {
        let (a,b) = ((1+2*i)*ay,(1+2*j)*ax);
        if a==b {
            if opaque[index((x+sx) as usize,y as usize)] &&
                opaque[index(x as usize,(y+sy) as usize)] { return false; }
            x+=sx;y+=sy;i+=1;j+=1;
        } else if a<b { x+=sx;i+=1; }
        else { y+=sy;j+=1; }
        if (x as usize,y as usize)!=(u,v) && opaque[index(x as usize,y as usize)] { return false; }
    }
    true
}

fn solid(tile:&str)->bool { matches!(tile,"wall"|"tree"|"grate"|"wall vent") }
fn graph_impassable(tile:&str)->bool {
    solid(tile) || matches!(tile,"chasm"|"lava"|"hellfire"|"acid"|"hellfire river"|"acid river"|"mouth")
}

fn unsafe_tile(tile:&str)->bool {
    matches!(tile,"deep water"|"tongue slide"|"lava"|"acid"|"acid river"|"hellfire"|"hellfire river"|"brimstone"|
        "ground vent"|"wrongspace"|"speed-up"|"brush"|"portal"|"chasm"|"mouth"|"teeth"|"ice")
}

#[derive(Clone,Copy,PartialEq,Eq)]
enum HabitatCell { Dry, Shallow, Deep, Fly }

fn habitat(tile:&str)->Option<HabitatCell> {
    match tile {
        "shallow water" => Some(HabitatCell::Shallow),
        "deep water" => Some(HabitatCell::Deep),
        "chasm"|"mouth"|"teeth"|"ice" => Some(HabitatCell::Fly),
        "chiseled stone"|"rocky earth"|"flesh"|"grass"|"sand"|"uneven stone"|
        "honeycomb"|"Extradimensional Space"|"snow"|"contorted flesh"|"stomach lining"|
        "tongue"|"otherworldly stone"|"honey"|"floor" => Some(HabitatCell::Dry),
        _ => None,
    }
}

#[derive(Clone,PartialEq,Eq)]
struct Pool { cells:Vec<(usize,HabitatCell)>, cap: Capacity }

impl Pool {
    fn from_cells(cells:Vec<(usize,HabitatCell)>) -> Self {
        let mut cap = [0;4];
        for &(_,kind) in &cells {
            if matches!(kind,HabitatCell::Dry|HabitatCell::Shallow) { cap[0]+=1; }
            if matches!(kind,HabitatCell::Shallow|HabitatCell::Deep) { cap[1]+=1; }
            if kind != HabitatCell::Fly { cap[2]+=1; }
            cap[3]+=1;
        }
        Self {cells,cap}
    }
}

struct Board<'a> {
    input:&'a Input<'a>,
    hidden:Vec<bool>,
    all:Vec<Pool>,
    edges:Vec<Vec<usize>>,
    owners:Vec<Option<usize>>,
}

impl<'a> Board<'a> {
    fn build(input:&'a Input<'a>)->Self {
        let mut occupied=vec![false;N];
        let mut opaque:Vec<_>=input.tiles.iter().map(|t|matches!(*t,"wall"|"tree"|"brush"|"wall vent")).collect();
        for &i in input.reserved.iter().chain(input.loot) { occupied[i]=true; }
        for &i in input.doors { occupied[i]=true; opaque[i]=true; }
        occupied[input.up]=true;
        let mut hidden=vec![false;N];
        let mut owners=vec![None;N];
        for (room,r) in input.rooms.iter().enumerate() {
            for &at in &r.cells {
                hidden[at]=!visible(input.up,at,&opaque);
                owners[at]=Some(room);
            }
        }
        let all=input.rooms.iter().map(|r| {
            let mut cells:Vec<_>=r.cells.iter().filter_map(|&at|
                (!occupied[at]).then(||habitat(input.tiles[at]).map(|h|(at,h))).flatten()).collect();
            cells.sort_unstable_by_key(|&(p,_)|xy(p));
            Pool::from_cells(cells)
        }).collect();
        const DIRS:[(isize,isize);8]=[(0,-1),(1,0),(0,1),(-1,0),(1,-1),(1,1),(-1,1),(-1,-1)];
        let mut edges=vec![vec![];N];
        for (i,tile) in input.tiles.iter().enumerate() {
            if graph_impassable(tile) { continue; }
            let (x,y)=xy(i);
            for (dx,dy) in DIRS {
                let (a,b)=(x as isize+dx,y as isize+dy);
                if !(0..W as isize).contains(&a)||!(0..H as isize).contains(&b) { continue; }
                let (a,b)=(a as usize,b as usize);
                let j=index(a,b);
                if graph_impassable(input.tiles[j]) || (dx!=0 && dy!=0 &&
                    (solid(input.tiles[index(a,y)]) || solid(input.tiles[index(x,b)]))) { continue; }
                edges[i].push(j);
            }
        }
        Self {input,hidden,all,edges,owners}
    }

    fn distances(&self,start:usize)->Vec<i32> {
        let mut dist=vec![-1;N];
        let mut queue=vec![start];
        dist[start]=0;
        let mut i=0;
        while let Some(&at)=queue.get(i) {
            i+=1;
            for &next in &self.edges[at] {
                if dist[next]<0 {dist[next]=dist[at]+1;queue.push(next);}
            }
        }
        dist
    }

    fn hidden_pools(&self)->Vec<Pool> {
        self.all.iter().map(|p|Pool::from_cells(p.cells.iter().copied()
            .filter(|(at,_)|self.hidden[*at]).collect())).collect()
    }

    /// O(L(V+E)+T+R^2) for L ranked lairs, map graph, T candidate room cells
    /// plus local treasure-distance sorting. No distances through solid corners.
    fn order(&self,pools:&[Pool],count:usize)->Vec<Lair> {
        let mut treasure=BTreeMap::<usize,Vec<usize>>::new();
        for &at in self.input.loot {
            if let Some(room)=self.owners[at].filter(|&i|!pools[i].cells.is_empty()&&self.hidden[at]) {
                treasure.entry(room).or_default().push(at);
            }
        }
        let representatives:Vec<_>=pools.iter().enumerate().map(|(i,p)|p.cells.iter()
            .min_by_key(|&&(at,_)|(l1(at,self.input.rooms[i].center),xy(at))).map(|&(at,_)|at)).collect();
        let mut order=Vec::new();
        let mut sortable:Vec<_>=treasure.into_iter().collect();
        sortable.sort_by_key(|(room,loot)|(std::cmp::Reverse(loot.len()),*room));
        let mut seen=vec![false;pools.len()];
        for (room,loot) in sortable {
            let anchor=pools[room].cells.iter().min_by_key(|&&(at,_)|
                (loot.iter().map(|&t|l1(at,t)).min().unwrap(),xy(at))).unwrap().0;
            order.push(Lair{room,anchor,treasure:true});
            seen[room]=true;
        }
        let choose=|d:&[i32],seen:&[bool]| (0..pools.len()).filter(|&i|!seen[i]&&representatives[i].is_some())
            .max_by_key(|&i|(d[if d.len()==pools.len(){i}else{representatives[i].unwrap()}],std::cmp::Reverse(i)));
        if order.is_empty() {
            let dist=self.distances(self.input.up);
            let Some(room)=choose(&dist,&seen) else {return order;};
            order.push(Lair{room,anchor:representatives[room].unwrap(),treasure:false});
            seen[room]=true;
        }
        let mut sums=vec![0;pools.len()];
        let update=|a,sums:&mut [i32]| {
            let dist=self.distances(a);
            for (i,at) in representatives.iter().enumerate() {
                if let Some(p)=at {sums[i]+=dist[*p].max(0);}
            }
        };
        for l in &order {update(l.anchor,&mut sums);}
        while order.len()<count {
            let Some(room)=choose(&sums,&seen) else {break;};
            let anchor=representatives[room].unwrap();
            order.push(Lair{room,anchor,treasure:false});
            seen[room]=true;
            update(anchor,&mut sums);
        }
        let original=order.len();
        while order.len()<count {
            let l=order[order.len()%original];
            order.push(Lair{treasure:false,..l});
        }
        order.truncate(count);
        order
    }
}

#[derive(Clone,Copy)]
struct Lair { room:usize, anchor:usize, treasure:bool }

#[derive(Clone,Copy)]
struct Choice { lair:Lair, pack:usize, score:f64 }

#[derive(Clone,Copy)]
struct Interval { min:f64, max:f64 }

impl Interval {
    const EMPTY: Self=Self{min:f64::INFINITY,max:f64::NEG_INFINITY};
    fn include(&mut self,s:Self,points:f64) {
        self.min=self.min.min(s.min+points);
        self.max=self.max.max(s.max+points);
    }
    fn allows(self,min:f64,max:f64)->bool { self.min<=max+EPS && self.max+EPS>=min }
}

fn fits(d:Capacity,c:Capacity)->bool { d.into_iter().zip(c).all(|(v,cap)|v<=cap) }

/// Build exact-by-blessing suffix bounds, ignoring per-room capacity. The
/// resulting point ranges are necessary, not sufficient. They avoid a retry
/// simply because distinct terrain-legal packs have the same blessing value.
fn suffix_intervals(options:&[Vec<Choice>], packs:&[Pack], cap:usize)->Vec<Vec<Interval>> {
    let n=options.len();
    let mut table=vec![vec![Interval::EMPTY;cap+1];n+1];
    table[n][0]=Interval{min:0.,max:0.};
    for index in (0..n).rev() {
        // Identical packs in multiple alternative rooms need one DP entry.
        let unique:BTreeSet<_>=options[index].iter().map(|c|c.pack).collect();
        for pack in unique.into_iter().map(|p|&packs[p]) {
            let b=pack.blessings as usize;
            if b>cap {continue;}
            for tail in 0..=cap-b {
                let previous=table[index+1][tail];
                table[index][b+tail].include(previous,pack.points);
            }
        }
    }
    table
}

/// A deterministic node budget protects single-room pathological layouts from
/// monopolizing a floor load. This distinguishes a bound from infeasibility.
enum Solved { Chosen(Vec<Choice>), Infeasible, Limit }

struct Search<'a> {
    packs:&'a [Pack],
    budget:Budget,
    options:&'a [Vec<Choice>],
    suffix:&'a [Vec<Interval>],
    rooms:Vec<Capacity>,
    use_count:Vec<usize>,
    selected:Vec<Choice>,
    checks:usize,
    limit:usize,
    alternative:bool,
}

impl Search<'_> {
    fn can_finish(&self,level:usize,points:f64,blessings:usize)->bool {
        if points>self.budget.hi+EPS || blessings>self.budget.bless_hi {return false;}
        let low=self.budget.bless_lo.saturating_sub(blessings);
        let high=self.budget.bless_hi-blessings;
        self.suffix[level][low..=high].iter().any(|r|
            r.allows(self.budget.lo-points,self.budget.hi-points))
    }

    fn visit(&mut self,level:usize,points:f64,blessings:usize)->bool {
        if !self.can_finish(level,points,blessings) {return false;}
        if level==self.options.len() {return true;}
        // In alternative phases, using a previously unused room has priority.
        // Keeping two stable scans avoids reallocating/sorting at each DFS node.
        for scan in 0..=usize::from(self.alternative) {
            for &candidate in &self.options[level] {
                let room=candidate.lair.room;
                if self.alternative && (self.use_count[room]>0)!=(scan==1) {continue;}
                if self.checks>=self.limit {return false;}
                self.checks+=1;
                let pack=&self.packs[candidate.pack];
                if !fits(pack.demand,self.rooms[room]) {continue;}
                let (p,b)=(points+pack.points,blessings+pack.blessings as usize);
                if !self.can_finish(level+1,p,b) {continue;}
                for j in 0..4 {self.rooms[room][j]-=pack.demand[j];}
                self.use_count[room]+=1;
                self.selected.push(candidate);
                if self.visit(level+1,p,b) {return true;}
                self.selected.pop();
                self.use_count[room]-=1;
                for j in 0..4 {self.rooms[room][j]+=pack.demand[j];}
            }
        }
        false
    }
}

struct SolveInput<'a> {
    board:&'a Board<'a>, pools:&'a [Pool], preferred:&'a [Lair], alternatives:&'a [Lair],
    slots:&'a [Tier], budget:Budget, strict:bool, expand:bool, preserve_treasure:bool,
}

fn solve(s:SolveInput<'_>,rng:&mut Random)->Solved {
    let d=deck();
    let average=average_slot_budget(s.budget,s.slots.len());
    let end=if s.expand {d.packs.len()} else {d.authored};
    let local:Vec<Vec<usize>>=s.pools.iter().enumerate().map(|(i,room)| {
        let mask=biome_bit(&s.board.input.rooms[i].biome);
        d.packs[..end].iter().enumerate().filter_map(|(i,p)|
            (p.biomes&mask!=0 && p.points<=s.budget.hi+EPS && p.blessings as usize<=s.budget.bless_hi &&
            fits(p.demand,room.cap)).then_some(i)).collect()
    }).collect();
    let mut all=Vec::with_capacity(s.slots.len());
    for (&preferred,&tier) in s.preferred.iter().zip(s.slots) {
        let (low,target,high)=tier.band(s.strict);
        let alternatives=if s.alternatives.is_empty() || (s.preserve_treasure && preferred.treasure) {
            std::slice::from_ref(&preferred)
        } else {s.alternatives};
        let mut choices=Vec::new();
        for (rank,&alternative) in alternatives.iter().enumerate() {
            let preferred_room=alternative.room==preferred.room;
            let lair=if preferred_room {preferred} else {alternative};
            let distance_cost=if preferred_room {0.} else {3.+rank as f64/alternatives.len() as f64};
            for &i in &local[lair.room] {
                let pack=&d.packs[i];
                if pack.points+EPS<low*average || pack.points>high*average+EPS {continue;}
                let score=(pack.points/average-target).abs()+distance_cost+
                    (8*pack.extra*pack.extra) as f64+rng.random()*1e-5;
                choices.push(Choice{lair,pack:i,score});
            }
        }
        if choices.is_empty() {return Solved::Infeasible;}
        choices.sort_by(|a,b|a.score.total_cmp(&b.score));
        all.push(choices);
    }
    let suffix=suffix_intervals(&all,&d.packs,s.budget.bless_hi);
    let mut search=Search{
        packs:&d.packs,budget:s.budget,options:&all,suffix:&suffix,
        rooms:s.pools.iter().map(|p|p.cap).collect(),use_count:vec![0;s.pools.len()],
        selected:Vec::with_capacity(s.slots.len()),checks:0,limit:150_000,
        alternative:!s.alternatives.is_empty(),
    };
    if search.visit(0,0.,0) {Solved::Chosen(search.selected)}
    else if search.checks>=search.limit {Solved::Limit}
    else {Solved::Infeasible}
}

/// Rectangular Hungarian assignment. Unavailable body/cell pairs are excluded
/// rather than rounded to a cheap cost. Objective is most hidden, then closest
/// to the originating treasure/lair. O(B²C) time and O(B+C) extra memory,
/// with B bodies and C eligible cells in a single room.
fn assignment(bodies:usize,cells:usize,mut cost:impl FnMut(usize,usize)->Option<i32>)->Option<Vec<usize>> {
    if bodies>cells {return None;}
    let mut u=vec![0;bodies+1];
    let mut v=vec![0;cells+1];
    let mut matched=vec![0;cells+1];
    let mut way=vec![0;cells+1];
    for i in 1..=bodies {
        matched[0]=i;
        let mut cur=0;
        let mut slack=vec![i32::MAX;cells+1];
        let mut seen=vec![false;cells+1];
        loop {
            seen[cur]=true;
            let row=matched[cur];
            let (mut best,mut next)=(i32::MAX,0);
            for j in 1..=cells {
                if seen[j] {continue;}
                if let Some(c)=cost(row-1,j-1) {
                    let reduced=c-u[row]-v[j];
                    if reduced<slack[j] {slack[j]=reduced;way[j]=cur;}
                }
                if slack[j]<best {best=slack[j];next=j;}
            }
            if next==0 {return None;}
            for j in 0..=cells {
                if seen[j] {u[matched[j]]+=best;v[j]-=best;}
                else if slack[j]!=i32::MAX {slack[j]-=best;}
            }
            cur=next;
            if matched[cur]==0 {break;}
        }
        while cur!=0 {
            let prior=way[cur];
            matched[cur]=matched[prior];
            cur=prior;
        }
    }
    let mut output=vec![usize::MAX;bodies];
    for j in 1..=cells {
        if matched[j]!=0 {output[matched[j]-1]=j-1;}
    }
    output.iter().all(|&at|at!=usize::MAX).then_some(output)
}

fn place(board:&Board<'_>,pools:&[Pool],choices:&[Choice],slots:&[Tier])->Result<Vec<Group>,String> {
    let d=deck();
    let mut by_room=vec![vec![];pools.len()];
    let mut groups=Vec::with_capacity(choices.len());
    for (i,(&c,&tier)) in choices.iter().zip(slots).enumerate() {
        let p=&d.packs[c.pack];
        groups.push(Group {pack_id:p.id.clone(),room:c.lair.room,anchor:c.lair.anchor,
            tag:tier.name(),bodies:Vec::with_capacity(p.demand[3])});
        for (species,n) in &p.members {
            by_room[c.lair.room].extend(std::iter::repeat_n((i,species,c.lair.anchor),*n));
        }
    }
    for (room,bodies) in by_room.iter().enumerate() {
        if bodies.is_empty() {continue;}
        let cells=&pools[room].cells;
        let max=l1(0,N-1);
        let hide_weight=((1+max)*bodies.len()) as i32;
        let target=assignment(bodies.len(),cells.len(),|i,j| {
            let (_,species,anchor)=bodies[i];
            let (at,habitat)=cells[j];
            let eligible=if d.aquatic.contains(species) {matches!(habitat,HabitatCell::Shallow|HabitatCell::Deep)}
                else if flying(species) {true}
                else {matches!(habitat,HabitatCell::Dry|HabitatCell::Shallow)};
            eligible.then(||l1(anchor,at) as i32+if board.hidden[at] {0}else{hide_weight})
        }).ok_or_else(||format!("rooms-first horde bodies cannot fit room {room}"))?;
        for (&(group,species,_),j) in bodies.iter().zip(target) {
            groups[group].bodies.push(Body{species:species.clone(),at:cells[j].0});
        }
    }
    Ok(groups)
}

pub(super) fn populate(input:&Input<'_>)->Result<Plan,String> {
    if input.tiles.len()!=N || !(1..=40).contains(&input.depth) {
        return Err("Invalid native horde planner dimensions or depth".into());
    }
    let board=Board::build(input);
    let depth=input.depth;
    if depth==40 {
        let mut land:Vec<_>=board.all.iter().flat_map(|p|p.cells.iter().copied())
            .filter_map(|(at,t)|(t==HabitatCell::Dry).then_some(at)).collect();
        if land.len()<5 {return Err("Floor 40 needs five dry dragon spawn squares".into());}
        land.sort_by_key(|&i|std::cmp::Reverse((board.hidden[i],l1(input.up,i),xy(i))));
        return Ok(Plan{groups:vec![Group{pack_id:"fixed floor 40".into(), room:board.owners[land[0]].unwrap(),
            anchor:land[0],tag:"fixed",bodies:land.into_iter().take(5).map(|at|Body{species:"dragon".into(),at}).collect()}],
            points:0.,blessings:5*species_blessings("dragon"),count:5,tier_match:None,lair_match:None});
    }
    let budget=budget(depth);
    let mut rng=Random::from_str(&format!("{}:{depth}:ordinary-hordes",input.seed));
    let slots=tiers(depth,&mut rng);
    let mut pools=board.hidden_pools();
    let mut preferred=board.order(&pools,slots.len());
    let mut timeout=false;
    for (fallback,expand) in [(false,false),(false,true),(true,false),(true,true)] {
        if fallback&&!expand {
            if timeout {
                return Err("Hidden horde search reached its deterministic limit".into());
            }
            let mut gained=false;
            for (i,room) in input.rooms.iter().enumerate() {
                if room.cells.iter().any(|&at|unsafe_tile(input.tiles[at])) && pools[i]!=board.all[i] {
                    pools[i]=board.all[i].clone();
                    gained=true;
                }
            }
            if !gained {break;}
            if preferred.is_empty() {preferred=board.order(&pools,slots.len());}
        }
        if preferred.is_empty() {continue;}
        let mut ranked=None::<Vec<Lair>>;
        for phase in ["preferred","keep-treasure","any-room"] {
            let alternatives=if phase=="preferred" {&[][..]} else {
                if phase=="keep-treasure"&&preferred.iter().all(|l|l.treasure) {continue;}
                if phase=="any-room"&&!preferred.iter().any(|l|l.treasure) {break;}
                let opt=ranked.get_or_insert_with(|| board.order(&pools,pools.iter()
                    .filter(|p|!p.cells.is_empty()).count()));
                if opt.len()<=1 {break;}
                opt
            };
            for strict in [true,false] {
                let result=solve(SolveInput{board:&board,pools:&pools,preferred:&preferred,alternatives,
                    slots:&slots,budget,strict,expand,preserve_treasure:phase=="keep-treasure"},&mut rng);
                match result {
                    Solved::Chosen(choices)=>{
                        let d=deck();
                        let groups=place(&board,&pools,&choices,&slots)?;
                        let points=choices.iter().map(|c|d.packs[c.pack].points).sum();
                        let blessings=choices.iter().map(|c|d.packs[c.pack].blessings).sum();
                        let tier_match=match (strict,fallback) {(true,false)=>"strict",(false,false)=>"closest",
                            (true,true)=>"strict-visible",(false,true)=>"closest-visible"};
                        return Ok(Plan{groups,points,blessings,count:slots.len(),
                            tier_match:Some(tier_match),lair_match:Some(phase)});
                    }
                    Solved::Limit if !fallback=>timeout=true,
                    Solved::Infeasible|Solved::Limit=>{}
                }
            }
        }
    }
    Err(format!("No native horde lineup fits depth {depth} points, blessings, and habitat"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Deserialize)]
    struct Witness {
        seed:String, run:String, depth:u32, tiles:String, symbols:Vec<String>, rooms:Vec<Room>,
        doors:Vec<usize>,reserved:Vec<usize>,up:usize,loot:Vec<usize>,
        oracle_tier:Option<String>, oracle_lair:Option<String>,
    }

    #[test]
    fn witch_coven_follows_witch_only_not_the_summon_depth_ceiling() {
        assert!((1..10).all(|depth|!coven_allowed(depth,0,10)));
        assert!(coven_allowed(10,0,10));
        assert!(coven_allowed(10,1,10)); // Cave is still active.
        assert!(!coven_allowed(15,1,10)); // Cave has stopped generating.
        assert!((1..20).all(|depth|!coven_allowed(depth,0,20)));
        assert!(coven_allowed(20,0,20));
        assert!(coven_allowed(20,12,20));
        assert!(!outpost_member_allowed(20,crate::witch::SUMMONS[0]));
        assert!(!coven_allowed(21,0,20)); // Dungeon's authored odds did not change.
        assert!((1..40).all(|depth|!coven_allowed(depth,9,20))); // Icy Tundra excludes Witches.
        assert!(!coven_allowed(40,13,20)); // Scripted Dragon finale.
    }

    #[test]
    fn caged_monster_roster_excludes_rooted_samara() {
        // A depth-7 cage draws from depth 12, where the authored Samara
        // otherwise fits the future floor's biome and threat bands.
        let candidates = cage_candidates(7);
        assert!(!candidates.is_empty(), "mobile captives should still be available");
        assert!(!candidates.contains(&"samara"));
    }

    #[test]
    fn budgets_match_reference_and_scripted_dragons() {
        for (depth,points,bless) in [(1,400.,2),(2,440.,2),(5,798.6,4),(10,1753.84539,11),
            (20,8458.927543066693275,80),(39,1_335_133.2311796175,80)] {
            let b=budget(depth);
            assert!((b.lo-points).abs()<1e-6,"floor {depth}: {}",b.lo);
            assert_eq!(b.bless_lo,bless);
            assert_eq!(b.bless_hi,bless*3/2);
        }
        assert_eq!((1..=39).map(|d|budget(d).bless_lo).sum::<usize>()+100,2063);
        assert_eq!(species_blessings("dragon"),20);
    }

    #[test]
    fn body_matching_reassigns_shared_shallows_and_prioritizes_hiding() {
        let cost=|row,col| match (row,col) {
            (0,0)=>Some(0), (0,1)=>Some(1), (1,0)=>Some(2), _=>None
        };
        assert_eq!(assignment(2,2,cost),Some(vec![1,0]));
        assert_eq!(assignment(2,1,cost),None);
        assert_eq!(assignment(2,2,|row,col|(row==0&&col==0).then_some(0)),None);
        let cost=|row,col| match (row,col) {
            (0,0)=>Some(0), (0,1)=>Some(20), (1,0)=>Some(1), (1,1)=>Some(23), _=>None
        };
        assert_eq!(assignment(2,2,cost),Some(vec![1,0]));
    }

    #[test]
    fn generated_packs_use_authored_species_rewards_and_limit() {
        let d=deck();
        assert!(d.authored>100 && d.packs.len()>d.authored);
        assert!(d.packs[d.authored..].iter().all(|p| p.extra>0 && p.demand[3]<=LIMIT && p.biomes!=0 &&
            p.blessings==p.members.iter().map(|(species,n)|species_blessings(species)*(*n as u32)).sum::<u32>()));
    }

    #[test]
    fn only_hazard_rooms_may_relax_stair_visibility() {
        let mut tiles=vec!["wall";N];
        let mut interior=Vec::new();
        for y in 2..8 {
            for x in 2..9 {
                let at=index(x,y);
                interior.push(at);
                tiles[at]=if x>=5 {"deep water"}else{"shallow water"};
            }
        }
        let up=index(2,2);
        let approach=index(3,2);
        let rooms=vec![Room {biome:"archipelago".into(),center:index(5,5),cells:interior}];
        let make_input=|tiles|Input{seed:"test-archipelago-1",depth:1,tiles,rooms:&rooms,
            doors:&[],reserved:std::slice::from_ref(&approach),up,loot:&[]};
        tiles[up]="up";
        let plan=populate(&make_input(&tiles)).unwrap();
        assert!(plan.tier_match.unwrap().ends_with("-visible"));
        assert_eq!(plan.count,6);
        assert!((2..=3).contains(&plan.blessings));
        assert!(plan.groups.iter().flat_map(|g|&g.bodies).all(|b|
            b.at!=up && b.at!=approach && matches!(b.species.as_str(),"eel"|"shark") &&
            matches!(tiles[b.at],"shallow water"|"deep water")));
        let mut dry = tiles.clone();
        dry.iter_mut().filter(|t|**t=="deep water"||**t=="shallow water")
            .for_each(|t|*t="sand");
        assert!(populate(&make_input(&dry)).is_err());
    }

    /// Slices of released Python layouts (r52-apollyon-20261205-rooms-first),
    /// including floor 90:11 whose plan requires reconsidering lair rooms.
    /// Exact optimizer tie-breaks are not part of the native birth policy.
    #[test]
    fn released_layouts_support_native_horde_placements() {
        const KEYS:&[u8]=b"0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ";
        for line in include_str!("hordes_witness.json").lines() {
            let w:Witness=serde_json::from_str(line).unwrap();
            let tiles:Vec<_>=w.tiles.bytes().map(|c|w.symbols[KEYS.iter().position(|&k|k==c).unwrap()].as_str()).collect();
            let input=Input{seed:&w.seed,depth:w.depth,tiles:&tiles,rooms:&w.rooms,doors:&w.doors,
                reserved:&w.reserved,up:w.up,loot:&w.loot};
            let plan=populate(&input).unwrap_or_else(|e|panic!("{} depth {}: {e}",w.run,w.depth));
            assert_eq!(plan.tier_match,w.oracle_tier.as_deref(),"{}:{}",w.run,w.depth);
            assert_eq!(plan.lair_match,w.oracle_lair.as_deref(),"{}:{}",w.run,w.depth);
            let board=Board::build(&input);
            let d=deck();
            let mut occupied:BTreeSet<_>=w.reserved.iter().chain(&w.loot).chain(&w.doors).copied()
                .chain([w.up]).collect();
            if w.depth==40 {
                assert_eq!(plan.count,5);
                assert_eq!(plan.blessings,100);
                assert_eq!(plan.groups.len(),1);
                assert_eq!(plan.groups[0].bodies.len(),5);
            } else {
                let b=budget(w.depth);
                assert!((b.lo-EPS..=b.hi+EPS).contains(&plan.points));
                assert!((b.bless_lo..=b.bless_hi).contains(&(plan.blessings as usize)));
                assert_eq!(plan.count,6+w.depth as usize/5);
                assert_eq!(plan.groups.len(),plan.count);
            }
            let mut reward=0;
            for g in &plan.groups {
                if w.depth!=40 {
                    let pack=d.packs.iter().find(|p|p.id==g.pack_id).unwrap();
                    assert_ne!(pack.biomes&biome_bit(&w.rooms[g.room].biome),0);
                    assert!(w.rooms[g.room].cells.contains(&g.anchor));
                    assert_eq!(pack.demand[3],g.bodies.len());
                    if g.pack_id.starts_with("generated:"){assert!(g.bodies.len()<=LIMIT);}
                }
                for body in &g.bodies {
                    assert!(occupied.insert(body.at));
                    reward+=species_blessings(&body.species);
                    let tile=habitat(input.tiles[body.at]).expect("spawnable tile");
                    if w.depth==40 {
                        assert_eq!(body.species,"dragon");
                        assert!(tile==HabitatCell::Dry);
                    } else {
                        assert!(w.rooms[g.room].cells.contains(&body.at));
                        if d.aquatic.contains(&body.species) {
                            assert!(matches!(tile,HabitatCell::Shallow|HabitatCell::Deep));
                        } else if !flying(&body.species) {
                            assert!(matches!(tile,HabitatCell::Dry|HabitatCell::Shallow));
                        }
                        if !plan.tier_match.unwrap().ends_with("-visible") {assert!(board.hidden[body.at]);}
                    }
                }
            }
            assert_eq!(reward,plan.blessings);
        }
    }
}
