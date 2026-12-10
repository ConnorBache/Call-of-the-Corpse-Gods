//! Shipped Rooms First biome rolls, base floor material, and geometric ownership.
use super::{geometry::{self, Cells, Contest, H, N, Point, Room, Routes, W, inner, inside, l1, neighbors, pos},
    rng::Random};
use std::{cmp::Reverse, collections::{BTreeMap, BinaryHeap, VecDeque}, sync::OnceLock};

struct Biome {
    id: &'static str,
    artificial: bool,
    room: &'static str,
    hall: &'static str,
}
const CATALOG: [Biome; 14] = [
    Biome {id:"dungeon", artificial:true, room:"chiseled stone", hall:"chiseled stone"},
    Biome {id:"cave", artificial:false, room:"rocky earth", hall:"rocky earth"},
    Biome {id:"early-flesh", artificial:false, room:"flesh", hall:"flesh"},
    Biome {id:"meadow", artificial:false, room:"grass", hall:"grass"},
    Biome {id:"forest", artificial:false, room:"grass", hall:"grass"},
    Biome {id:"archipelago", artificial:false, room:"sand", hall:"shallow water"},
    Biome {id:"mountain", artificial:false, room:"uneven stone", hall:"uneven stone"},
    Biome {id:"saidribee-nest", artificial:true, room:"honeycomb", hall:"honeycomb"},
    Biome {id:"corn-dimension", artificial:false, room:"Extradimensional Space", hall:"Extradimensional Space"},
    Biome {id:"icey-tundra", artificial:false, room:"snow", hall:"snow"},
    Biome {id:"hell", artificial:false, room:"contorted flesh", hall:"contorted flesh"},
    Biome {id:"belly-of-the-beast", artificial:false, room:"stomach lining", hall:"tongue"},
    Biome {id:"rlyeh", artificial:true, room:"otherworldly stone", hall:"otherworldly stone"},
    Biome {id:"apollyonic", artificial:false, room:"otherworldly stone", hall:"otherworldly stone"},
];
const FALLBACK: [[u16;4];14] = [
    [32,16,8,3],[24,16,8,3],[15,22,14,6],[17,10,4,1],[15,14,6,2],
    [5,13,12,7],[5,12,14,8],[0,4,10,6],[0,2,8,11],[0,5,10,8],
    [0,0,9,18],[0,0,11,19],[0,0,5,13],[0,0,0,16],
];
const ODDS: &str = include_str!("../../../../../rooms-first/spawn-design/corpse-gods-biome-odds.json");
const APOLLYONIC: usize = 13;
const CORN: usize = 8;
const FOREST: usize = 4;
const ARCHIPELAGO: usize = 5;
const MOUNTAIN: usize = 6;
const TUNDRA: usize = 9;

fn authored() -> &'static [[f64; 14]; 40] {
    static ODDS_CACHE: OnceLock<[[f64; 14]; 40]> = OnceLock::new();
    ODDS_CACHE.get_or_init(||{
        let result:serde_json::Value = serde_json::from_str(ODDS).expect("authored biome odds JSON");
        assert_eq!(result["schema"],"cotcg.biome-odds/v1");
        let mut odds=[[0.;14];40];
        for (i,row) in odds.iter_mut().enumerate() {
            let Some(src) = result["depths"][(i+1).to_string()].as_object() else {
                *row=FALLBACK.map(|x|f64::from(x[(i/10).min(3)]));
                continue;
            };
            assert_eq!(src.len(),14);
            for (v,b) in row.iter_mut().zip(CATALOG.iter()) {
                *v=src[b.id].as_f64().expect("odds are numeric");
                assert!((0.0..=100.0).contains(v));
            }
            assert!((row.iter().sum::<f64>()-100.).abs()<1e-9);
        }
        odds
    })
}
fn force_biomes(mut biomes:Vec<usize>,depth:u32)->Vec<usize> {
    if depth==40 { biomes.fill(APOLLYONIC); }
    else if depth==20||depth==30 { biomes[0]=APOLLYONIC; }
    biomes
}
pub(super) fn active_at(depth:u32, biome:usize)->bool {
    match depth {
        40=>biome==APOLLYONIC,
        1..=39=>(biome!=CORN || depth>=25)
            && (authored()[depth as usize-1][biome]>0. || biome==APOLLYONIC && matches!(depth,20|30)),
        _=>false,
    }
}
fn roll(seed:u64,depth:u32)->Vec<usize> {
    let k=2+Random::from_u64(seed).below(5);
    if depth==40 { return vec![APOLLYONIC;k]; }
    let mut weights=authored()[depth as usize-1];
    if depth<25 { weights[CORN]=0.; }
    let mut rng=Random::from_str(&format!("{seed}:{depth}:biomes"));
    force_biomes((0..k).map(|_|rng.weighted(&weights)).collect(),depth)
}
fn automaton(cells:&Cells,rng:&mut Random,p:f64,threshold:usize,passes:usize,protected:&Cells)->Cells {
    let mut active:Cells=cells.difference(protected).copied().filter(|_|rng.random()<p).collect();
    for _ in 0..passes {
        active=active.iter().copied().filter(|&(x,y)| {
            (-1..=1).flat_map(|i|(-1..=1).map(move|j|(i,j)))
                .filter(|&(i,j)|(i!=0||j!=0)&&active.contains(&(x+i,y+j))).count()>=threshold
        }).collect();
    }
    active
}

pub(super) fn shallow_entrance(cells:&Cells,p:Point,mut q:Point)->Vec<Point> {
    let (dx,dy)=(q.0-p.0,q.1-p.1);
    let mut result=vec![];
    while cells.contains(&q) {
        result.push(q);
        if cells.contains(&(q.0-dy,q.1+dx))&&cells.contains(&(q.0+dy,q.1-dx)) {break;}
        q=(q.0+dx,q.1+dy);
    }
    result
}
fn enclosed_water(cells:&Cells,land:&Cells,entrances:&Cells)->Cells {
    let water:Cells=cells.difference(land).copied().collect();
    let mut exterior:Cells=water.iter().copied().filter(|&p|entrances.contains(&p)||
        neighbors(p).into_iter().any(|q|!cells.contains(&q))).collect();
    let mut q:VecDeque<_>=exterior.iter().copied().collect();
    while let Some(p)=q.pop_front() {
        for v in neighbors(p) {
            if water.contains(&v)&&exterior.insert(v) { q.push_back(v); }
        }
    }
    water.difference(&exterior).copied().collect()
}

#[derive(Clone,Copy)]
struct Mask([u64;N.div_ceil(64)]);
impl Mask {
    const EMPTY: Self=Self([0;N.div_ceil(64)]);
    fn insert(&mut self,i:usize) {self.0[i/64]|=1u64<<(i%64);}
    fn has(&self,i:usize)->bool {self.0[i/64]&(1u64<<(i%64))!=0}
    fn union(&self,other:&Self)->Self {Self(std::array::from_fn(|i|self.0[i]|other.0[i]))}
    fn count(&self)->usize {self.0.iter().map(|x|x.count_ones() as usize).sum()}
}

/// Min-count repair of door-to-door connectivity (node-weighted Steiner tree).
/// C room cells; G disconnected dry terminal groups. O(3^G*C +
/// 2^G*C*log(C)) time and O(2^G*C) cost/witness records, with a bounded
/// full-map bitset per witness. Tie order matches the released planner.
fn mountain_repair(cells:&Cells,chasms:&Cells,terminals:&Cells)->Option<Cells> {
    let mut paid:Cells=terminals.intersection(chasms).copied().collect();
    let chasms:Cells=chasms.difference(&paid).copied().collect();
    let dry:Cells=cells.difference(&chasms).copied().collect();
    let mut unseen=terminals.clone();
    let mut reps=vec![];
    while let Some(&p)=unseen.first() {
        let reach=geometry::distances(&dry,p);
        unseen.retain(|&q|reach[pos(q)]<0);
        reps.push(p);
    }
    if reps.len()<=1 {return Some(paid)}
    let coords:Vec<_>=cells.iter().copied().collect();
    let ix:BTreeMap<_,_>=coords.iter().copied().zip(0..coords.len()).collect();
    let adj:Vec<Vec<_>>=coords.iter().map(|&p|neighbors(p).iter().filter_map(|q|ix.get(q).copied()).collect()).collect();
    let cost:Vec<_>=coords.iter().map(|p|usize::from(chasms.contains(p))).collect();
    let bits:Vec<_>=cost.iter().enumerate().map(|(i,&c)|{let mut m=Mask::EMPTY;if c!=0 {m.insert(i)}m}).collect();
    let big=coords.len()+1;
    let n=1usize.checked_shl(reps.len() as u32)?;
    let mut dp:Vec<(Vec<usize>,Vec<Mask>)>=vec![(vec![],vec![])]; // index zero is not a reachable group.
    dp.try_reserve(n-1).ok()?;
    for mask in 1..n {
        let mut dd=vec![big;coords.len()];
        let mut bb=vec![Mask::EMPTY;coords.len()];
        if mask.is_power_of_two() {
            let i=ix[&reps[mask.trailing_zeros() as usize]];
            dd[i]=cost[i];
            bb[i]=bits[i];
        } else {
            let mut a=(mask-1)&mask;
            while a!=0 {
                let b=mask^a;
                if a<b {
                    let (da,ba)=&dp[a];
                    let (db,bc)=&dp[b];
                    for (i,&c) in cost.iter().enumerate() {
                        let value=da[i]+db[i]-c;
                        if value<dd[i] {dd[i]=value;bb[i]=ba[i].union(&bc[i]);}
                    }
                }
                a=(a-1)&mask;
            }
        }
        let mut todo:BinaryHeap<_>=dd.iter().enumerate().filter(|&(_,v)|*v<big)
            .map(|(i,&v)|Reverse((v,i))).collect();
        while let Some(Reverse((v,i)))=todo.pop() {
            if v!=dd[i] {continue;}
            for &j in &adj[i] {
                let value=v+cost[j];
                if value<dd[j] {dd[j]=value;bb[j]=bb[i].union(&bits[j]);todo.push(Reverse((value,j)));}
            }
        }
        dp.push((dd,bb));
    }
    let (dd,bb)=dp.last()?;
    let (i,&needed)=dd.iter().enumerate().min_by_key(|&(i,d)|(*d,i))?;
    if needed>=big||bb[i].count()!=needed {return None;}
    paid.extend(coords.into_iter().enumerate().filter_map(|(j,p)|bb[i].has(j).then_some(p)));
    Some(paid)
}

pub(super) struct Floor {
    pub seed:u64,
    pub depth:u32,
    pub biomes:Vec<usize>,
    pub rooms:Vec<Room>,
    pub routes:Routes,
    pub owners:BTreeMap<Point,usize>,
    pub fights:Vec<Contest>,
    pub terrain:BTreeMap<Point,&'static str>,
    pub doors:Cells,
    pub mouths:BTreeMap<Point,Point>,
    pub restored:Cells,
    pub raw_chasms:Cells,
    pub trees:Cells,
}

/// W*T floor dimensions are fixed. Work is room geometry plus up to two
/// in-room automata (2 rounds × 8 neighbors) and one door repair per Mountain.
pub(super) fn build(seed:u64,depth:u32,biomes:Option<Vec<usize>>)->Option<Floor> {
    if !(1..=40).contains(&depth) {return None;}
    let biomes=match biomes {
        Some(v) if v.is_empty()||v.iter().any(|&b|b>=CATALOG.len())=>return None,
        Some(v)=>force_biomes(v,depth),
        None=>roll(seed,depth),
    };
    let natural:Vec<_>=biomes.iter().map(|&b|!CATALOG[b].artificial).collect();
    let (rooms,routes,_,_)=geometry::generate(seed,&natural)?;
    let (owners,fights)=geometry::claim_routes(&rooms,&routes,seed)?;
    let mouths:BTreeMap<_,_>=routes.doors.keys().map(|&p|(p,neighbors(p).into_iter().find(|q|routes.owner.contains_key(q)).unwrap())).collect();
    let mut entrances=vec![Cells::new();rooms.len()];
    for (&p,&q) in &mouths {
        let i=routes.owner[&q];
        let room=&rooms[i];
        if biomes[room.part]==ARCHIPELAGO {
            entrances[i].extend(shallow_entrance(&room.tiles,p,q));
        } else { entrances[i].insert(q); }
    }
    let mut terrain=BTreeMap::new();
    let mut restored=Cells::new();
    let mut raw_chasms=Cells::new();
    let empty=Cells::new();
    for (i,room) in rooms.iter().enumerate() {
        let b=biomes[room.part];
        let cells=&room.tiles;
        terrain.extend(cells.iter().map(|&p|(p,CATALOG[b].room)));
        let mut rng=Random::from_str(&format!("{seed}:{depth}:terrain-room:{i}"));
        match b {
            ARCHIPELAGO=>{
                let land=automaton(cells,&mut rng,0.62,3,2,&entrances[i]);
                let water=cells.difference(&land).copied().collect();
                let deep=automaton(&water,&mut rng,0.66,3,2,&entrances[i]);
                terrain.extend(water.iter().map(|&p|(p,"shallow water")));
                terrain.extend(deep.into_iter().map(|p|(p,"deep water")));
                terrain.extend(enclosed_water(cells,&land,&entrances[i]).into_iter().map(|p|(p,"sand")));
            }
            MOUNTAIN=>{
                let chasms=automaton(cells,&mut rng,0.41,2,2,&empty);
                let repairs=mountain_repair(cells,&chasms,&entrances[i])?;
                terrain.extend(chasms.difference(&repairs).map(|&p|(p,"chasm")));
                restored.extend(repairs);
                raw_chasms.extend(chasms);
            }
            TUNDRA=>{
                let ice=automaton(cells,&mut rng,0.52,3,2,&empty);
                terrain.extend(ice.into_iter().map(|p|(p,"ice")));
            }
            _=>(),
        }
    }
    for (&p,&g) in &owners {
        let b=biomes[g];
        let mat=if b==TUNDRA&&Random::from_str(&format!("{seed}:{depth}:hall-ice:{p:?}")).random()<0.18 {"ice"} else { CATALOG[b].hall };
        terrain.insert(p,mat);
    }
    let mut trees=Cells::new();
    for room in rooms.iter().filter(|u|biomes[u.part]==FOREST) {
        for &(x,y) in &room.tiles {
            for dx in -room.radius..=room.radius {
                for dy in -room.radius..=room.radius {
                    let p=(x+dx,y+dy);
                    if l1((x,y),p)<=room.radius&&inner(p)&&!terrain.contains_key(&p) {trees.insert(p);}
                }
            }
        }
    }
    let doors=routes.doors.keys().copied().filter(|p|
        ![FOREST,ARCHIPELAGO].contains(&biomes[rooms[routes.owner[&mouths[p]]].part])).collect();
    Some(Floor{seed,depth,biomes,rooms,routes,owners,fights,terrain,doors,mouths,restored,raw_chasms,trees})
}

pub(super) struct Control {
    pub source: [Point;N],
    pub partition: [usize;N],
    pub distance: [i16;N],
}
/// O(V) grid BFS after collecting seeds. A fixed row-major initial queue
/// gives tie ownership to the topmost then leftmost open tile.
pub(super) fn classify(floor:&Floor,extra:&BTreeMap<Point,(usize,&str)>)->Option<Control> {
    let mut seeds:BTreeMap<_,_>=floor.routes.owner.iter().map(|(&p,&i)|(p,floor.rooms[i].part)).collect();
    seeds.extend(floor.owners.iter().map(|(&p,&g)|(p,g)));
    seeds.extend(extra.iter().filter_map(|(&p,&(g,t))|(!matches!(t,"grate"|"wall vent")).then_some((p,g))));
    seeds.retain(|p,_|!floor.trees.contains(p));
    let mut q=VecDeque::new();
    let mut source=[(0,0);N];
    let mut partition=[0;N];
    let mut distance=[-1;N];
    for y in 0..H {
        for x in 0..W {
            let p=(x,y);
            if let Some(&g)=seeds.get(&p) {
                source[pos(p)]=p;
                partition[pos(p)]=g;
                distance[pos(p)]=0;
                q.push_back(p);
            }
        }
    }
    if q.is_empty()||q.len()!=seeds.len() {return None;}
    while let Some(p)=q.pop_front() {
        let i=pos(p);
        for v in neighbors(p).into_iter().filter(|&q|inside(q)) {
            let j=pos(v);
            if distance[j]<0 {
                source[j]=source[i];
                partition[j]=partition[i];
                distance[j]=distance[i]+1;
                q.push_back(v);
            }
        }
    }
    Some(Control{source,partition,distance})
}

#[test]
fn matches_shipped_biome_terrain_and_control() {
    fn hash(data:&impl serde::Serialize)->u64 {
        serde_json::to_vec(data).unwrap().into_iter().fold(0xcbf2_9ce4_8422_2325,
            |h,b| (h^u64::from(b)).wrapping_mul(0x0100_0000_01b3))
    }
    for (seed,d,forced,terrain,control) in [
        (62,1,None,0xf2db1af1e1b4d0a0,0xb7c195ff6ccf0300),
        (90,13,None,0xcc0c2912b22606a5,0x5c7801d334d1db53),
        (851608275,20,None,0xb96e85ea0bcaf9ee,0xed2b8f5448b09644),
        (43243282,30,None,0xd76fdff87209fa2e,0xc83b28945b34abb0),
        (439999019,40,None,0x687e710f53746ce0,0x6b22c40bb1a0fd56),
        (201,12,Some(5),0xeae369540b1065e7,0x8d86f3c1ad53f932),
        (202,12,Some(6),0xe39db110be2757df,0x0f69fe4a45092e29),
        (203,12,Some(4),0xa3533d847ac0750f,0x3107267f9494e87f),
        (204,12,Some(9),0x5449b092296f7e22,0x8d57f9ebaee4a499),
        (205,26,Some(8),0x363e998c007c1afe,0xb941c87405cad87e),
        (206,12,Some(0),0xf524f694e96c85d0,0xccac67ca9c3ef424),
        (207,12,Some(1),0x05903e2ce9d487d4,0xca0aeb391e9f1b1b),
        (208,12,Some(2),0x700745f5e9c8eb4b,0x6d0f0abd3521b6fc),
        (209,12,Some(3),0xbf60d0f8717b38a4,0x7fbbdbe9e893e0a2),
        (210,12,Some(7),0xc671e5a715d462ea,0x65c505ab6ed64fcd),
        (211,12,Some(10),0xc8267fa34a9c9bdc,0xc132e011a2e66c45),
        (212,12,Some(11),0xe9ed43d3898dc2b9,0x3e82d695ee8099ea),
        (213,12,Some(12),0xfd4a9bcc27fb2b91,0xa5a6f687964fae9e),
    ] {
        let f=build(seed,d,forced.map(|b|vec![b;2+Random::from_u64(seed).below(5)])).unwrap();
        assert_eq!((f.seed,f.depth),(seed,d));
        let ground:Vec<_>=f.terrain.iter().collect();
        let mouths:Vec<_>=f.mouths.iter().collect();
        let _=&f.fights;
        assert_eq!(hash(&(&f.biomes,ground,&f.doors,mouths,&f.restored,&f.raw_chasms,&f.trees)),
            terrain,"terrain seed {seed} at depth {d}");
        let c=classify(&f,&BTreeMap::new()).unwrap();
        assert_eq!(hash(&(&c.source[..],&c.partition[..],&c.distance[..])),
            control,"control seed {seed} at depth {d}");
    }
}

pub(super) fn substrate(b:usize,hall:bool)->&'static str{
    if hall {CATALOG[b].hall} else {CATALOG[b].room}
}
pub(super) fn is_substrate(tile:&str)->bool {
    CATALOG.iter().any(|b|tile==b.room||tile==b.hall)
}

pub(super) fn biome_id(index:usize)->&'static str {CATALOG[index].id}
