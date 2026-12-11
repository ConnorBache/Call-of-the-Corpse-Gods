//! Room features and milestone placement from the shipped Rooms First planner.
use super::{biomes::{self, Control, Floor, shallow_entrance},
    geometry::{self, Cells, Point, interior, neighbors, pos}, rng::Random};
use std::{collections::{BTreeMap, BTreeSet, VecDeque}, sync::OnceLock};

const FUNGUS: &str = "corpse fungus";
const FUNGUS_KIND: &str = "bastidion";
const PLANT_GROVE: &str = "man eating plant grove";
pub(super) const PLANT_KIND: &str = "man-eating-plant";
const BASE_OPTIONS: [&[&str];14] = [
    &["ground vent","wall vent"], &["river","chasm","ground vent"],
    &["mouth","teeth"], &["river","brush"], &["river","brush"], &[],
    &["chasm"], &[], &["portal","wrongspace","speed-up"], &["chasm"],
    &["portal","wrongspace","speed-up","hellfire river"],
    &["ground vent","mouth","teeth","acid river"],
    &["ground vent","wall vent","portal","wrongspace","speed-up","hellfire river"],
    &["portal","wrongspace","speed-up","hellfire river"],
];
fn options(b:usize)->&'static [&'static str]{
    static ALL:OnceLock<[Vec<&'static str>;14]>=OnceLock::new();
    &ALL.get_or_init(|| {
        let habitats:serde_json::Value=serde_json::from_str(include_str!(
            "../../../../../rooms-first/spawn-design/monster-biomes.json")).expect("authored fungus habitats");
        let rule=&habitats["assignments"][FUNGUS_KIND];
        let allow=rule["allow"].as_array().expect("fungus habitat allow list");
        let deny=rule["deny"].as_array();
        std::array::from_fn(|i| {
            let mut list=BASE_OPTIONS[i].to_vec();
            let b=biomes::biome_id(i);
            if allow.iter().any(|v|v==b)&&!deny.is_some_and(|a|a.iter().any(|v|v==b)) {list.push(FUNGUS);}
            list
        })
    })[b]
}
// Old seed worlds keep their original pool; modern Hell drops waterfalls.
fn waterfall_option(biome:usize,modern:bool)->bool {
    super::waterfalls::eligible(biome) && (!modern || biome!=10)
}
static TRAPS:[&str;3]=["incineration trap","everdark trap","death gas trap"];

pub(super) fn is_trap(tile:&str)->bool { TRAPS.contains(&tile) }

fn traps_for(biome:usize,modern:bool)->&'static [&'static str] {
    if !modern{return &[];}
    match biome {
        10|12 => &TRAPS,
        13 => &TRAPS[1..],
        _ => &[],
    }
}

pub(super) const GROUND_ARMS:&str="ground arms";

fn ground_arms_eligible(biome:usize,current:bool,early_flesh:bool)->bool{
    current && (matches!(biome,10|11) || early_flesh && biome==2)
}

// O(F log F) per patch site scan, O(F) scratch, with at most thirteen
// lookups per candidate center. Roll the radius uniformly when both fit.
fn ground_arms_patch(free:&Cells,rng:&mut Random)->Option<(Point,Cells)>{
    const OFFSETS:[Point;13]=[
        (0,0),(-1,0),(1,0),(0,-1),(0,1),
        (-2,0),(2,0),(0,-2),(0,2),(-1,-1),(-1,1),(1,-1),(1,1),
    ];
    let fits=|p:Point,area:usize|OFFSETS[..area].iter().all(|&d|free.contains(&add(p,d)));
    let small:Vec<_>=free.iter().copied().filter(|&p|fits(p,5)).collect();
    if small.is_empty(){return None;}
    let large:Vec<_>=small.iter().copied().filter(|&p|fits(p,13)).collect();
    let (area,centers)=if !large.is_empty() && rng.below(2)==1 {(13,large)}else{(5,small)};
    let p=centers[rng.below(centers.len())];
    Some((p,OFFSETS[..area].iter().copied().map(|d|add(p,d)).collect()))
}


pub(super) const OUTPOST:&str="hemogoblin outpost";
pub(super) const CORN_OUTPOST:&str="corn outpost";
pub(super) const PALE_OUTPOST:&str="pale outpost";
pub(super) const COVEN:&str="witch coven";
pub(super) fn is_outpost(kind:&str)->bool{matches!(kind,OUTPOST|CORN_OUTPOST|PALE_OUTPOST|COVEN)}
fn outpost_eligible(biome:usize,expanded:bool)->bool {matches!(biome,1|3|4|6|9)||(expanded&&matches!(biome,2|11))}
fn pale_outpost_eligible(biome:usize)->bool{matches!(biome,0|1|2|3|4|6|9|11)}

pub(super) const CAGE:&str="caged monster";
pub(super) const TRAP_DOOR:&str="trap door";
pub(super) const TONGUE_SLIDE:&str="tongue slide";
const PUDDLE:&str="puddle";
fn puddle_eligible(biome:usize)->bool {matches!(biome,1|6|9)}

/// Requires a full Euclidean circle; no door mouths or existing features.
fn puddle_patch(free:&Cells,rng:&mut Random)->Option<(Point,Cells)>{
    let roll=2+rng.below(2) as i16;
    for r in [roll,5-roll] {
        let offsets:Vec<_>=(-r..=r).flat_map(|dy|
            (-r..=r).filter_map(move |dx|(dx*dx+dy*dy<=r*r).then_some((dx,dy)))).collect();
        let centers:Vec<_>=free.iter().copied().filter(|&p|
            offsets.iter().all(|&d| free.contains(&add(p,d)))).collect();
        if !centers.is_empty() {
            let center=centers[rng.below(centers.len())];
            return Some((center,offsets.iter().map(|&d|add(center,d)).collect()));
        }
    }
    None
}

fn hazardous(t:&str)->bool {matches!(t,"chasm"|"mouth"|"hellfire river"|"acid river"|"acid")}
fn safe(t:&str)->bool {
    matches!(t,"chiseled stone"|"rocky earth"|"flesh"|"grass"|"sand"|"uneven stone"|
        "honeycomb"|"Extradimensional Space"|"snow"|"ice"|"contorted flesh"|
        "stomach lining"|"tongue"|"otherworldly stone"|"gums")
}
fn add(p:Point,q:Point)->Point{(p.0+q.0,p.1+q.1)}
fn sub(p:Point,q:Point)->Point{(p.0-q.0,p.1-q.1)}
fn ring(ps:&Cells)->Cells{ps.iter().flat_map(|&p|neighbors(p)).filter(|p|!ps.contains(p)).collect()}
fn disk(p:Point)->Cells{
    (-2..=2).flat_map(|i|(-2..=2).filter(move |&j|i*i+j*j<=4).map(move |j|add(p,(i,j)))).collect()
}
fn paint(ps:&Cells,t:&'static str)->BTreeMap<Point,&'static str>{ps.iter().map(|&p|(p,t)).collect()}

#[derive(Default,Clone)]
pub(super) struct Feature{
    pub kind:&'static str,
    pub rooms:Vec<usize>,
    pub tiles:BTreeMap<Point,&'static str>,
    pub anchor:Point,
    pub actor:Option<&'static str>,
    /// Wall-mounted lever and the one grate that seals the recess.
    pub cage:Option<(Point,Point)>,
    pub trap_lever:Option<Point>,
    pub obsidian:Cells,
    pub cleansing:Option<(crate::cleansing_rooms::Kind,Point,Option<Point>,usize)>,
    pub plants:Cells,
    pub garrison:Vec<(Point,&'static str)>,
    pub vent:Option<Vent>,
    pub destinations:BTreeMap<Point,Point>,
    pub flow:BTreeMap<Point,Point>,
    pub river_caps:Cells,
    pub removed_doors:Cells,
    pub waterfall:Vec<Point>,
    pub blizzard:Cells,
}
#[derive(Clone)]
pub(super) struct Vent{
    pub gas:&'static str,
    pub period:u32,
    pub first_pulse:u32,
    pub radius:u32,
    pub grate:Option<Point>,
    pub face:Option<Point>,
}
pub(super) struct Terrain{
    pub floor:Floor,
    pub features:Vec<Feature>,
    pub waterfalls:Vec<(usize,Vec<Point>)>,
    pub goal:Vec<usize>,
    pub blank:BTreeSet<usize>,
    pub graph:Vec<BTreeSet<usize>>,
    pub kept_free:Cells,
    pub removed_doors:Cells,
    pub paint:BTreeMap<Point,&'static str>,
    pub extra:BTreeMap<Point,(usize,&'static str)>,
    pub actors:BTreeMap<Point,&'static str>,
    pub control:Control,
    pub milestone:Option<usize>,
}
impl Terrain{
    pub fn tile_at(&self,p:Point)->&'static str{
        self.paint.get(&p).or_else(||self.floor.terrain.get(&p)).copied()
            .unwrap_or(if self.floor.trees.contains(&p){"tree"}else{"wall"})
    }
}

type RoomGraph=Vec<BTreeSet<usize>>;
type Chains=Vec<Vec<Vec<Point>>>;
fn geometry(f:&Floor)->(RoomGraph,Vec<Cells>,Chains) {
    let rooms_at:BTreeMap<_,_>=f.mouths.iter().map(|(&p,q)|(p,f.routes.owner[q])).collect();
    let mut by_room=vec![Cells::new();f.rooms.len()];
    let mut graph=vec![BTreeSet::new();f.rooms.len()];
    let mut chains=vec![vec![];f.rooms.len()];
    for (&p,&i) in &rooms_at {
        by_room[i].insert(p);
        let mut queue:VecDeque<_>=neighbors(p).into_iter().filter(|q|f.owners.contains_key(q)&&!rooms_at.contains_key(q)).collect();
        let mut seen:Cells=queue.iter().copied().chain([p]).collect();
        while let Some(q)=queue.pop_front() {
            if let Some(&j)=rooms_at.get(&q) {
                if j!=i {graph[i].insert(j);}
                continue;
            }
            for z in neighbors(q) {
                if f.owners.contains_key(&z)&&seen.insert(z) {queue.push_back(z);}
            }
        }
        for first in neighbors(p).into_iter().filter(|q|f.owners.contains_key(q)) {
            let mut path=vec![p,first];
            while !rooms_at.contains_key(path.last().unwrap()){
                let n=path.len();
                let mut nexts=neighbors(path[n-1]).into_iter().filter(|q|*q!=path[n-2]&&f.owners.contains_key(q));
                let Some(v)=nexts.next() else{break;};
                if nexts.next().is_some(){break;}
                path.push(v);
            }
            if path.last()!=Some(&p) {chains[i].push(path);}
        }
    }
    (graph,by_room,chains)
}

fn spread(mut frontier:Cells,allowed:&Cells,chance:f64,generations:usize,rng:&mut Random)->Cells{
    let mut grown=frontier.clone();
    for _ in 0..generations {
        frontier=ring(&frontier).into_iter().filter(|p|allowed.contains(p)&&!grown.contains(p))
            .filter(|_|rng.random()<chance).collect();
        if frontier.is_empty(){break;}
        grown.extend(&frontier);
    }
    grown
}

fn river_geometry(f:&Floor,i:usize,free:&Cells,forbid:&Cells,caps:Option<&dyn Fn(Point)->bool>,
    slide:bool,rng:&mut Random)->Option<(Vec<Point>,Point)> {
    let cells=&f.rooms[i].tiles;
    let x0=cells.first()?.0;
    let x1=cells.last()?.0;
    let y0=cells.iter().map(|p|p.1).min()?;
    let y1=cells.iter().map(|p|p.1).max()?;
    let axes:&[_] = if x1-x0>y1-y0 {&[(1,0)]} else if y1-y0>x1-x0 {&[(0,1)]}else{&[(1,0),(0,1)]};
    if (x1-x0).max(y1-y0)<(if slide{4}else{6}){return None;}
    let open_other:Cells=f.routes.owner.keys().filter(|p|!cells.contains(p)).copied().collect();
    let rim=ring(&open_other);
    let rock=interior().filter(|p|!f.terrain.contains_key(p)&&!f.routes.sides.contains(p)&&
        !f.trees.contains(p)&&!rim.contains(p));
    let permitted:Cells=rock.chain(free.iter().copied())
        .chain(f.routes.halls.iter().copied().filter(|_|caps.is_none()))
        .filter(|p|!forbid.contains(p)).collect();
    let mut clipped:Option<(i16,Vec<Point>,Point)>=None;
    for _ in 0..24 {
        let u=axes[rng.below(axes.len())];
        let v=(-u.1,u.0);
        let proj=|p:Point|p.0*u.0+p.1*u.1;
        let side=|p:Point|p.0*v.0+p.1*v.1;
        let lo=cells.iter().copied().map(proj).min()?;
        let hi=cells.iter().copied().map(proj).max()?;
        let lv=cells.iter().copied().map(side).min()?-2;
        let hv=cells.iter().copied().map(side).max()?+2;
        let starts:Vec<_>=free.iter().copied().filter(|&p|proj(p)==lo&&permitted.contains(&add(p,u))
            &&caps.is_none_or(|wall|wall(sub(p,u)))).collect();
        if starts.is_empty(){continue;}
        let p=starts[rng.below(starts.len())];
        let mut trace=vec![p,add(p,u)];
        let mut lateral=0;
        while proj(*trace.last()?)<hi{
            let p=*trace.last()?;
            let d=if rng.bits(1)==1{
                if lateral==0{lateral=[-1,1][rng.below(2)];}
                (lateral*v.0,lateral*v.1)
            }else{lateral=0;u};
            let n=add(p,d);
            if forbid.contains(&n)||open_other.contains(&n)||trace.contains(&n)||!(lv..=hv).contains(&side(n))||!permitted.contains(&n){break;}
            trace.push(n);
            if f.routes.halls.contains(&n){break;}
        }
        let last=*trace.last()?;
        let advance=proj(last)-lo;
        if proj(last)==hi&&trace.len()>=5&&caps.is_none_or(|wall|wall(add(last,u))){
            return Some((trace,u));
        }
        if caps.is_none()&&trace.len()>=5&&advance>=(if slide{3}else{4})&&clipped.as_ref().is_none_or(|p|advance>p.0){
            clipped=Some((advance,trace,u));
        }
    }
    clipped.map(|(_,path,axis)|(path,axis))
}

pub(super) struct Shore<'a>{
    pub tiles:&'a BTreeMap<Point,&'static str>,
    pub waterline:&'a BTreeMap<Point,&'static str>,
    pub diagonal_repairs:&'a BTreeMap<Point,&'static str>,
    pub trees:&'a Cells,
}
impl Shore<'_>{
    fn protects(&self,p:&Point)->bool{
        self.waterline.contains_key(p)||self.diagonal_repairs.contains_key(p)
    }
}
struct Features<'a>{
    f:&'a Floor,
    shore:Option<Shore<'a>>,
    features:Vec<Feature>,
    goal:Vec<usize>,
    blank:BTreeSet<usize>,
    graph:RoomGraph,
    by_room:Vec<Cells>,
    chains:Chains,
    fixed:Cells,
    removed_doors:Cells,
    paint:BTreeMap<Point,&'static str>,
    extra:BTreeMap<Point,(usize,&'static str)>,
    actors:BTreeMap<Point,&'static str>,
    used:BTreeSet<usize>,
    waterfall_rooms:BTreeSet<usize>,
    waterfall_slots:bool,
    plant_groves:bool,
    blizzards:bool,
    shifting_pits:bool,
    puddles:bool,
    outposts:bool,corn_outposts:bool,pale_outposts:bool,bee_outposts:bool,caged_monsters:bool,coven_from:Option<u32>,tongue_slides:bool,trap_doors:bool,cleansing:bool,obsidian:bool,pollen:bool,
    blizzard_shapes:std::cell::OnceCell<Vec<super::lakes::Blob>>,
    waterfall_exits:Cells,
    count:Vec<usize>,
    milestone:Option<usize>,
}
impl Features<'_>{
    fn part(&self,i:usize)->usize{self.f.rooms[i].part}
    fn biome(&self,i:usize)->usize{self.f.biomes[self.part(i)]}
    fn options(&self,i:usize,everdark:bool)->Vec<&'static str>{
        let biome=self.biome(i);
        let mut list=options(biome).to_vec();
        if self.pollen && crate::pollen::eligible(biome) {list.push(crate::pollen::FLOWERS);}
        if self.obsidian && crate::obsidian::eligible(biome) {list.push("obsidian wall");}
        if self.cleansing {list.extend(crate::cleansing_rooms::kinds(biome).iter().map(|k|k.label()));}
        if self.trap_doors && matches!(biome,0|12) {list.push(TRAP_DOOR);}
        if self.caged_monsters && biome==0 && self.f.depth<=35 {list.push(CAGE);}
        if everdark && matches!(biome,10|13) {
            list.extend(["everdark vent","torture pit"]);
        }
        if self.waterfall_slots && waterfall_option(biome,self.blizzards){list.push("waterfall");}
        if self.plant_groves && matches!(biome,3|4){list.push(PLANT_GROVE);}
        if self.puddles && puddle_eligible(biome) {list.push(PUDDLE);}
        if self.tongue_slides && matches!(biome,10..=12){list.push(TONGUE_SLIDE);}
        if self.shifting_pits && matches!(biome,10|12|13) {list.push("shifting pit");}
        list.extend(traps_for(biome,self.shifting_pits));
        if ground_arms_eligible(biome,self.shifting_pits,self.bee_outposts){list.push(GROUND_ARMS);}
        if self.blizzards && matches!(biome,6|9) {list.push("blizzard");}
        if self.outposts && outpost_eligible(biome,self.pale_outposts) {list.push(OUTPOST);}
        if self.pale_outposts && pale_outpost_eligible(biome){list.push(PALE_OUTPOST);}
        if self.coven_from.is_some_and(|from|super::hordes::coven_allowed(self.f.depth,biome,from)){list.push(COVEN);}
        if self.corn_outposts && biome==8 && self.f.depth>=25 {list.push(CORN_OUTPOST);}
        list
    }
    fn adjacent_clean(&self,ids:&[usize])->bool{
        self.used.iter().copied().chain(ids.iter().copied()).all(|i|
            self.graph[i].iter().any(|j|!self.used.contains(j)&&!ids.contains(j)))
    }
    fn can_mark(&self,ids:&[usize])->bool{
        ids.iter().all(|i|!self.used.contains(i))&&self.adjacent_clean(ids)
    }
    fn vent_faces(&self)->Cells{
        self.features.iter().filter_map(|f|f.vent.as_ref().and_then(|v|v.face)).collect()
    }
    fn ground(&self,i:usize)->Cells{
        let faces=self.vent_faces();
        self.f.rooms[i].tiles.iter().copied().filter(|p|safe(self.f.terrain[p])&&!self.fixed.contains(p)&&
            !self.paint.contains_key(p)&&!self.actors.contains_key(p)&&!faces.contains(p)).collect()
    }
    fn keeps_exits(&self,i:usize,hazard:&Cells)->bool{
        let mouths:Cells=self.by_room[i].iter().map(|p|self.f.mouths[p]).collect();
        let Some(&first)=mouths.first()else{return true;};
        if let Some(shore)=&self.shore {
            let before:Cells=self.f.rooms[i].tiles.iter().copied().filter(|p|{
                let tile=self.paint.get(p).or_else(||shore.tiles.get(p)).copied().unwrap_or("wall");
                !super::lakes::blocked(tile)&&tile!="deep water"&&!self.actors.contains_key(p)
            }).collect();
            let after:Cells=before.difference(hazard).copied().collect();
            let mouths:Vec<_>=mouths.intersection(&before).copied().collect();
            return mouths.iter().all(|&p|{
                if !after.contains(&p){return false;}
                let old=geometry::distances(&before,p);
                let new=geometry::distances(&after,p);
                mouths.iter().all(|&q|old[pos(q)]<0||new[pos(q)]>=0)
            });
        }
        let legal:Cells=self.f.rooms[i].tiles.iter().copied().filter(|p|self.f.terrain[p]!="chasm"&&
            !self.paint.get(p).is_some_and(|t|hazardous(t))&&!self.actors.contains_key(p)&&!hazard.contains(p)).collect();
        if !mouths.is_subset(&legal){return false;}
        let d=geometry::distances(&legal,first);
        mouths.iter().all(|&p|d[pos(p)]>=0)
    }
    fn vent(&self,p:Point,gas:&'static str,grate:Option<Point>,face:Option<Point>)->Vent{
        let mut rng=Random::from_str(&format!("{}:{}:vent:{p:?}",self.f.seed,self.f.depth));
        let period=(10+rng.below(21)) as u32;
        Vent{gas,period,first_pulse:1+rng.below(period as usize) as u32,radius:2+rng.below(3) as u32,grate,face}
    }
    fn fixture(&self,i:usize,kind:&'static str,teeth_disks:bool,portal_ok:impl Fn(usize,usize)->bool,rng:&mut Random)->Option<Feature>{
        let room=&self.f.rooms[i];
        if kind=="waterfall" {
            let shore=self.shore.as_ref()?;
            let mut avoid=self.waterfall_exits.clone();
            avoid.extend(self.paint.keys().chain(self.actors.keys()).copied());
            avoid.extend(self.vent_faces());
            avoid.extend(self.features.iter().flat_map(|f|f.waterfall.iter().copied()));
            let trace=super::waterfalls::path(&room.tiles,|p|shore.tiles.get(&p).copied()
                .unwrap_or(if shore.trees.contains(&p){"tree"}else{"wall"}),&avoid)?;
            return Some(Feature{kind,rooms:vec![i],anchor:trace[0],waterfall:trace,..Default::default()});
        }
        if kind=="blizzard" {
            let biome=self.biome(i);
            let shore=self.shore.as_ref()?;
            let allowed=room.tiles.iter().copied().filter(|p| !self.fixed.contains(p)
                && !self.paint.contains_key(p) && !self.actors.contains_key(p)
                && blizzard_surface(biome,shore.tiles.get(p).copied())).collect();
            let shapes=self.blizzard_shapes.get_or_init(||super::lakes::blizzard_shapes(self.f.seed,self.f.depth));
            let blizzard=super::lakes::blizzard_patch(shapes,&allowed,room.center)?;
            return Some(Feature{kind,rooms:vec![i],anchor:*blizzard.first()?,blizzard,..Default::default()});
        }
        let free=self.ground(i);
        if free.is_empty(){return None;}
        let foreign:Cells=self.f.routes.owner.keys().filter(|p|!room.tiles.contains(p)).copied()
            .chain(self.f.owners.keys().copied()).collect();
        let boundary=ring(&foreign);
        let rock=|p:&Point|!self.f.terrain.contains_key(p)&&!self.f.trees.contains(p)&&
            !self.fixed.contains(p)&&!self.paint.contains_key(p);
        let carve:Cells=interior().filter(|p|rock(p)&&!self.actors.contains_key(p)&&!boundary.contains(p)).collect();
        let new=|tiles,p|Feature{kind,rooms:vec![i],tiles,anchor:p,..Default::default()};
        let pick=|xs:&Cells,r:&mut Random|xs.iter().nth(r.below(xs.len())).copied().unwrap();
        let gas_roll=|r:&mut Random|{ let gas=["caustic","paralysis","flammable"][r.below(3)];r.below(12);gas };
        match kind {
            crate::pollen::FLOWERS=>{
                let shore=self.shore.as_ref()?;
                let grass:Cells=free.iter().copied().filter(|p|shore.tiles.get(p)==Some(&"grass")).collect();
                let mut centers:Vec<_>=grass.iter().copied().collect();
                rng.shuffle(&mut centers);
                for p in centers {
                    let patch:Cells=disk(p).intersection(&grass).copied().collect();
                    if patch.len()>=5{return Some(new(paint(&patch,kind),p));}
                }
                None
            },
            "obsidian wall"=>{
                let shore=self.shore.as_ref()?;
                let masonry:Cells=free.iter().flat_map(|&p|neighbors(p)).filter(|&p|
                    geometry::inner(p)&&rock(&p)&&!shore.protects(&p)
                        &&!shore.tiles.contains_key(&p)).collect();
                if masonry.is_empty(){return None;}
                let p=pick(&masonry,rng);
                let mut slab=Cells::from([p]);
                for _ in 0..2 {
                    let edges:Cells=ring(&slab).intersection(&masonry).copied().collect();
                    if edges.is_empty(){break;}
                    slab.insert(pick(&edges,rng));
                }
                Some(Feature{obsidian:slab,..new(BTreeMap::new(),p)})
            },
            name if crate::cleansing_rooms::Kind::from_label(name).is_some() => {
                let kind=crate::cleansing_rooms::Kind::from_label(name)?;
                let shore=self.shore.as_ref()?;
                let room_floor:Cells=free.iter().copied().filter(|p|
                    shore.tiles.get(p).is_some_and(|&t|safe(t))).collect();
                let wall=|p:Point| geometry::inner(p)&&rock(&p)&&!shore.protects(&p)
                    &&!shore.tiles.contains_key(&p);
                let mut corners:Vec<_>=room_floor.iter().copied().filter(|&p|{
                    let n=neighbors(p);
                    (0..4).any(|d|wall(n[d])&&wall(n[(d+1)%4]))
                }).collect();
                rng.shuffle(&mut corners);
                let mut switches:Vec<_>=room_floor.iter().flat_map(|&face|neighbors(face)
                    .into_iter().filter(|&p|wall(p)).map(move |p|(p,face))).collect();
                rng.shuffle(&mut switches);
                for source in corners {
                    let mut fires:Vec<Option<Point>>=if kind==crate::cleansing_rooms::Kind::Fire {
                        room_floor.iter().copied().filter(|&p|geometry::l1(p,source)>=2).map(Some).collect()
                    }else{vec![None]};
                    rng.shuffle(&mut fires);
                    for ignition in fires.into_iter().take(12) {
                        let mut hazard:Cells=ignition.into_iter().collect();
                        if kind==crate::cleansing_rooms::Kind::Acid {hazard.insert(source);}
                        if !self.keeps_exits(i,&hazard){continue;}
                        let tiles:Cells=room.tiles.iter().copied().filter(|p|!hazard.contains(p)
                            && !self.actors.contains_key(p)
                            && self.paint.get(p).or_else(||shore.tiles.get(p)).is_some_and(|&t|
                                !super::lakes::blocked(t)&&t!="deep water")).collect();
                        let start=self.by_room[i].iter().map(|m|self.f.mouths[m])
                            .find(|p|tiles.contains(p)).or_else(||tiles.first().copied());
                        let Some(start)=start else{continue;};
                        let distance=geometry::distances(&tiles,start);
                        let Some(&(lever,_))=switches.iter().find(|(_,face)|*face!=source&&distance[pos(*face)]>=0)
                            else{continue;};
                        if !neighbors(source).iter().any(|q|distance[pos(*q)]>=0){continue;}
                        let mut paint=BTreeMap::from([(source,kind.source_tile())]);
                        if let Some(p)=ignition{paint.insert(p,"cleansing brazier");}
                        return Some(Feature{trap_lever:Some(lever),
                            cleansing:Some((kind,source,ignition,room.tiles.len())),..new(paint,source)});
                    }
                }
                None
            },
            TRAP_DOOR=>{
                let shore=self.shore.as_ref()?;
                let room_floor:Cells=free.iter().copied()
                    .filter(|p|shore.tiles.get(p).is_some_and(|&t|safe(t))).collect();
                let mut candidates:Vec<_>=room_floor.iter().copied().collect();
                rng.shuffle(&mut candidates);
                let mut levers:Vec<_>=room_floor.iter().flat_map(|&face|neighbors(face)
                    .into_iter().filter(|&p|geometry::inner(p)&&rock(&p)&&!shore.protects(&p)
                        &&!shore.tiles.contains_key(&p)).map(move|p|(p,face))).collect();
                rng.shuffle(&mut levers);
                for p in candidates {
                    let patch=Cells::from([p,add(p,(1,0)),add(p,(0,1)),add(p,(1,1))]);
                    if !patch.is_subset(&room_floor)||!self.keeps_exits(i,&patch){continue;}
                    let walkable:Cells=room.tiles.iter().copied().filter(|p|
                        !patch.contains(p)&&!self.actors.contains_key(p)
                        &&self.paint.get(p).or_else(||shore.tiles.get(p)).is_some_and(|&t|
                            !super::lakes::blocked(t)&&t!="deep water")).collect();
                    let origin=self.by_room[i].iter().map(|q|self.f.mouths[q])
                        .find(|q|walkable.contains(q)).or_else(||walkable.first().copied())?;
                    let distance=geometry::distances(&walkable,origin);
                    if let Some(&(lever,_))=levers.iter().find(|(_,face)|distance[pos(*face)]>=0) {
                        return Some(Feature{trap_lever:Some(lever),..new(paint(&patch,kind),p)});
                    }
                }
                None
            },
            CAGE=>{
                let roster=super::hordes::cage_candidates(self.f.depth);
                if roster.is_empty(){return None;}
                let rock=|p:&Point|rock(p) && self.shore.as_ref().is_none_or(|z|
                    !z.protects(p) && z.tiles.get(p).is_none_or(|&t|t=="wall") && !z.trees.contains(p));
                let mut candidates=vec![];
                for &face in &free {
                    for grate in neighbors(face).into_iter().filter(|p|geometry::inner(*p)&&rock(p)) {
                        let step=sub(grate,face);
                        let pen=add(grate,step);
                        if !geometry::inner(pen)||!rock(&pen)||
                            !neighbors(pen).into_iter().all(|p|p==grate||rock(&p))||
                            !neighbors(grate).into_iter().all(|p|p==face||p==pen||rock(&p)){continue;}
                        for side in [(step.1,-step.0),(-step.1,step.0)] {
                            let lever=add(grate,side);
                            if geometry::inner(lever)&&rock(&lever)&&free.contains(&add(face,side)){
                                candidates.push((pen,grate,lever));
                            }
                        }
                    }
                }
                if candidates.is_empty(){return None;}
                let (pen,grate,lever)=candidates[rng.below(candidates.len())];
                Some(Feature{actor:Some(roster[rng.below(roster.len())]),cage:Some((lever,grate)),
                    ..new(BTreeMap::from([(pen,"chiseled stone"),(grate,"grate")]),pen)})
            },
            GROUND_ARMS=>{
                let (p,patch)=ground_arms_patch(&free,rng)?;
                Some(new(paint(&patch,kind),p))
            },
            kind if is_trap(kind) => {
                let p=pick(&free,rng);
                Some(new(BTreeMap::from([(p,kind)]),p))
            },
            "shifting pit"=>{
                let candidates:Cells=free.iter().copied().filter(|&p|{
                    let footprint:Cells=std::iter::once(p).chain(neighbors(p)).collect();
                    footprint.len()==5 && footprint.is_subset(&free) && self.keeps_exits(i,&footprint)
                        && self.features.iter().filter(|x|x.kind=="shifting pit").all(|x|{
                            let (dx,dy)=sub(p,x.anchor); dx*dx+dy*dy>36
                        })
                }).collect();
                if candidates.is_empty(){return None;}
                Some(new(BTreeMap::new(),pick(&candidates,rng)))
            },
            PUDDLE=>{
                let shore=self.shore.as_ref()?;
                let dry:Cells=free.into_iter().filter(|p|
                    shore.tiles.get(p).is_some_and(|&tile|safe(tile))).collect();
                let (p,patch)=puddle_patch(&dry,rng)?;
                // Walkable shallows around the eel always leave a bypass.
                let mut roll=Random::from_str(&format!("{}:{}:puddle-eel:{p:?}",self.f.seed,self.f.depth));
                let actor=(roll.below(2)==0).then_some("eel");
                Some(Feature{actor,..new(patch.into_iter().map(|q|(q,"shallow water")).collect(),p)})
            },
            OUTPOST|CORN_OUTPOST|PALE_OUTPOST|COVEN=>{
                if self.coven_from.is_some() && self.features.iter().any(|f| is_outpost(f.kind) && f.rooms.contains(&i)) {return None;}
                let depth=self.f.depth;
                let corn=if kind==CORN_OUTPOST{Some(super::hordes::corn_guard_pair(depth)?)}else{None};
                let pale=(kind==PALE_OUTPOST).then(||super::hordes::pale_outpost_roster(depth));
                let coven=kind==COVEN;
                if coven && !self.coven_from.is_some_and(|from|super::hordes::coven_allowed(depth,self.biome(i),from)){return None;}
                if self.pale_outposts && corn.is_none() && !coven{
                    let allowed=|species|super::hordes::outpost_member_allowed(depth,species);
                    let all_allowed=if let Some(roster)=pale{roster.into_iter().all(allowed)}
                        else{allowed(crate::outpost::HEMOMANCER)&&allowed("hemogoblin")};
                    if !all_allowed{return None;}
                }
                let shore=self.shore.as_ref()?;
                let walk:Cells=room.tiles.iter().copied().filter(|p| {
                    self.paint.get(p).or_else(||shore.tiles.get(p)).is_some_and(|&tile|
                        safe(tile)||tile=="shallow water")
                }).collect();
                let inside=self.by_room[i].iter().map(|p|self.f.mouths[p]).find(|p|walk.contains(p))?;
                let distances=geometry::distances(&walk,inside);
                let mut dry:Vec<_>=free.into_iter().filter(|p|distances[pos(*p)]>=0
                    && shore.tiles.get(p).is_some_and(|&tile|safe(tile))).collect();
                let count=if coven || corn.is_some(){4}else if let Some(roster)=pale{roster.len()}else{5*self.f.depth as usize};
                // Never reduce the garrison or put guards outside the room.
                if dry.len()<=count {return None;}
                let j=rng.below(dry.len());
                let p=dry.swap_remove(j);
                let mut garrison=Vec::with_capacity(count);
                for i in 0..count{
                    let j=rng.below(dry.len()); let at=dry.swap_remove(j);
                    let species=if coven {
                        if i==0 {crate::outpost::WITCH} else {crate::witch::SUMMONS[rng.below(crate::witch::SUMMONS.len())]}
                    }else if let Some([even,odd])=corn {
                        if i<3{even}else{odd}
                    }else if let Some(roster)=pale{roster[i]}
                    else if i<self.f.depth as usize {crate::outpost::HEMOMANCER}
                    else{"hemogoblin"};
                    garrison.push((at,species));
                }
                Some(Feature{garrison,..new(BTreeMap::new(),p)})
            },
            FUNGUS=>{
                let candidates:Cells=free.iter().copied().filter(|&p|self.keeps_exits(i,&Cells::from([p]))).collect();
                if candidates.is_empty(){return None;}
                let p=pick(&candidates,rng);
                Some(Feature{actor:Some(FUNGUS_KIND),..new(BTreeMap::new(),p)})
            }
            "everdark vent"=>{
                let p=pick(&free,rng);
                Some(Feature{vent:Some(self.vent(p,"everdark",None,None)),
                    ..new(BTreeMap::from([(p,"ground vent")]),p)})
            }
            "torture pit"=>{
                let candidates:Cells=free.iter().copied().filter(|&p|{
                    let area=disk(p);
                    area.is_subset(&free)&&self.keeps_exits(i,&area)
                }).collect();
                if candidates.is_empty(){return None;}
                let p=pick(&candidates,rng);
                Some(Feature{vent:Some(self.vent(p,"everdark",None,None)),
                    ..new(paint(&disk(p),"acid"),p)})
            }
            "ground vent"=>{
                let p=pick(&free,rng);
                let v=self.vent(p,gas_roll(rng),None,None);
                Some(Feature{vent:Some(v),..new(BTreeMap::from([(p,kind)]),p)})
            }
            "wall vent"=>{
                let rocks:Cells=interior().filter(rock).collect();
                let mut candidates=vec![];
                for &face in &free{
                    for grate in neighbors(face){
                        let vent=add(grate,sub(grate,face));
                        if rocks.contains(&grate)&&rocks.contains(&vent)&&
                            neighbors(grate).into_iter().filter(|p|self.f.terrain.contains_key(p)).eq([face])&&
                            !neighbors(vent).iter().any(|p|self.f.terrain.contains_key(p)){
                            candidates.push((grate,vent,face));
                        }
                    }
                }
                if candidates.is_empty(){return None;}
                let (p,v,face)=candidates[rng.below(candidates.len())];
                Some(Feature{vent:Some(self.vent(v,gas_roll(rng),Some(p),Some(face))),
                    ..new(BTreeMap::from([(p,"grate"),(v,kind)]),v)})
            }
            "teeth" if teeth_disks=>{
                let fits=|p:&Point|free.contains(p)||self.shore.as_ref().is_some_and(|z|
                    room.tiles.contains(p)&&z.waterline.contains_key(p));
                let candidates:Cells=free.iter().copied().filter(|&p|disk(p).iter().all(fits)).collect();
                if candidates.is_empty(){return None;}
                let p=pick(&candidates,rng);
                let teeth:Cells=disk(p).intersection(&free).copied().collect();
                Some(new(paint(&teeth,kind),p))
            }
            "teeth"|"mouth"=>{
                let safe:Cells=if kind=="teeth"{free}else{free.into_iter().filter(|&p|self.keeps_exits(i,&Cells::from([p]))).collect()};
                if safe.is_empty(){return None;}
                let p=pick(&safe,rng);
                Some(new(BTreeMap::from([(p,kind)]),p))
            }
            "chasm"=>{
                let mut pts:Vec<_>=free.iter().copied().collect();
                rng.shuffle(&mut pts);
                for p in pts {
                    let ch=disk(p);
                    let rim=ring(&ch);
                    if ch.is_subset(&free)&&rim.iter().all(|q|free.contains(q)||carve.contains(q))&&self.keeps_exits(i,&ch){
                        let mut tiles=paint(&rim,"uneven stone");
                        tiles.extend(paint(&ch,"chasm"));
                        return Some(new(tiles,p));
                    }
                }
                None
            }
            "brush"|"wrongspace"|PLANT_GROVE=>{
                let is_brush=kind!="wrongspace";
                let eligible:Cells=if is_brush{free.iter().copied().filter(|p|self.f.terrain[p]=="grass").collect()}
                    else{free.iter().copied().chain(self.f.owners.iter().filter_map(|(&p,&g)|
                        (options(self.f.biomes[g]).contains(&"wrongspace")&&!self.fixed.contains(&p)&&!self.paint.contains_key(&p)).then_some(p))).collect()};
                let candidates:Cells=if is_brush{&eligible}else{&free}.iter().copied().filter(|&p|disk(p).is_subset(&eligible)).collect();
                if candidates.is_empty(){return None;}
                let p=pick(&candidates,rng);
                let area=spread(disk(p),&eligible,0.50,if is_brush{5}else{10},rng);
                let mut result=new(paint(&area,if is_brush{"brush"}else{kind}),p);
                if kind==PLANT_GROVE {
                    // Brush itself is walkable; its rooted occupants are not.
                    // Keep the exact density or try another feature / room.
                    let count=area.len()/5;
                    let mut picks:Vec<_>=area.into_iter().collect();
                    rng.shuffle(&mut picks);
                    for q in picks {
                        result.plants.insert(q);
                        if !self.keeps_exits(i,&result.plants){result.plants.remove(&q);}
                        if result.plants.len()==count{break;}
                    }
                    if result.plants.len()!=count{return None;}
                }else if kind=="wrongspace"{
                    let mut order:Vec<_>=area.into_iter().collect();
                    rng.shuffle(&mut order);
                    result.destinations=order.iter().copied().zip(order.iter().copied().cycle().skip(1)).collect();
                }
                Some(result)
            }
            "portal"=>{
                let options:Vec<_>=(0..self.f.rooms.len()).filter(|&j|self.biome(j)!=self.biome(i)&&
                    self.options(j, false).contains(&"portal")&&portal_ok(i,j)&&!self.ground(j).is_empty()).collect();
                if options.is_empty(){return None;}
                let j=options[rng.below(options.len())];
                let p=pick(&free,rng);
                let q=pick(&self.ground(j),rng);
                Some(Feature{rooms:vec![i,j],destinations:BTreeMap::from([(p,q),(q,p)]),
                    ..new(BTreeMap::from([(p,kind),(q,kind)]),p)})
            }
            "speed-up"=>{
                let faces=self.vent_faces();
                let options:Vec<_>=self.chains[i].iter().filter(|chain|chain.iter().all(|p|
                    !self.paint.contains_key(p)&&!self.actors.contains_key(p)&&!faces.contains(p)&&
                    !self.shore.as_ref().is_some_and(|z|z.protects(p))&&self.f.biomes[self.f.owners[p]]!=5&&
                    self.f.mouths.get(p).is_none_or(|q|self.biome(self.f.routes.owner[q])!=5))).collect();
                if options.is_empty(){return None;}
                let chain=options[rng.below(options.len())];
                let strip=if self.f.mouths.contains_key(chain.last()?){&chain[..]}else{&chain[..chain.len()-1]};
                if strip.len()<2{return None;}
                let destinations=strip.chunks_exact(2).flat_map(|pair|[(pair[0],pair[1]),(pair[1],pair[0])]).collect();
                let removed_doors=strip.iter().copied().filter(|p|self.f.doors.contains(p)).collect();
                Some(Feature{destinations,removed_doors,..new(strip.iter().map(|&p|(p,kind)).collect(),strip[strip.len()/2])})
            }
            "river"|"hellfire river"|"acid river"|TONGUE_SLIDE=>{
                let slide=kind==TONGUE_SLIDE;
                let faces=self.vent_faces();
                let mut forbid:Cells=self.fixed.iter().chain(self.paint.keys()).chain(self.actors.keys())
                    .chain(&faces).chain(room.tiles.iter().filter(|p|self.f.terrain[p]=="chasm")).copied().collect();
                if slide{forbid.extend(&self.f.routes.halls);}
                // The shifting-pit flag is also the new native layout birth boundary.
                // Keep the old river algorithm for historical maps and non-water rivers.
                let water_caps=kind=="river"&&self.shifting_pits;
                let wall=|p:Point| !self.f.routes.halls.contains(&p)
                    && !self.f.mouths.contains_key(&p) && !self.paint.contains_key(&p)
                    && self.shore.as_ref().map_or_else(
                        || !self.f.terrain.contains_key(&p),
                        |shore| matches!(shore.tiles.get(&p).copied().unwrap_or("wall"),"wall"|"tree"));
                for attempt in 0..if slide{8}else{4}{
                    // Slides prefer wall-to-wall paths. If these strand an
                    // entrance, retry with the existing shorter river shape.
                    let wall_to_wall=water_caps || slide && attempt<4;
                    let caps=wall_to_wall.then_some(&wall as &dyn Fn(Point)->bool);
                    let Some((path,axis))=river_geometry(self.f,i,&free,&forbid,caps,slide,rng)else{
                        if slide{continue;}else{return None;}
                    };
                    let river:Cells=path.iter().copied().collect();
                    if slide {
                        let mut no_footing=river.clone();
                        no_footing.remove(path.last()?);
                        if !self.keeps_exits(i,&no_footing){continue;}
                    }else if kind!="river"&&!self.keeps_exits(i,&river){continue;}
                    let proj=|p:Point|p.0*axis.0+p.1*axis.1;
                    let spans=proj(path[0])..=proj(*path.last()?);
                    // Banks may widen onto the sides, never across the inlet or outlet.
                    let bank=|p:&Point| (free.contains(p)||carve.contains(p))
                        && (!(wall_to_wall||slide)||spans.contains(&proj(*p)));
                    let inner:Cells=ring(&river).into_iter().filter(bank).collect();
                    let outer:Cells=ring(&river.union(&inner).copied().collect()).into_iter().filter(bank).collect();
                    let mut wet:Cells=outer.iter().copied().filter(|_|rng.random()<0.50).collect();
                    for _ in 0..3 {
                        wet=outer.iter().copied().filter(|&q|neighbors(q).iter().filter(|p|river.contains(p)||inner.contains(p)||wet.contains(p)).count()>=3).collect();
                    }
                    let mut tiles=paint(&inner.union(&wet).copied().collect(),if slide{"gums"}else{"shallow water"});
                    tiles.extend(paint(&river,if kind=="river"{"deep water"}else{kind}));
                    let mut flow:BTreeMap<_,_>=path.windows(2).map(|w|(w[0],sub(w[1],w[0]))).collect();
                    flow.insert(*path.last()?,flow[&path[path.len()-2]]);
                    let river_caps=if wall_to_wall{
                        Cells::from([sub(path[0],axis),add(*path.last()?,axis)])
                    }else{Cells::new()};
                    return Some(Feature{flow,river_caps,..new(tiles,path[path.len()/2])});
                }
                None
            }
            _=>None
        }
    }
    fn install(&mut self,f:Feature){
        if !f.waterfall.is_empty(){
            self.fixed.extend(f.waterfall.iter().copied());
            self.waterfall_rooms.extend(f.rooms.iter().copied());
        }
        self.fixed.extend(f.blizzard.iter().copied());
        self.fixed.extend(f.river_caps.iter().copied());
        self.fixed.extend(f.trap_lever);
        self.fixed.extend(f.obsidian.iter().copied());
        if f.kind=="shifting pit" {self.fixed.extend(std::iter::once(f.anchor).chain(neighbors(f.anchor)));}
        if let Some((lever,grate))=f.cage {
            // Keep later wall carving away from the seals, lever and approach.
            self.fixed.extend(std::iter::once(lever).chain(neighbors(grate)).chain(neighbors(f.anchor)));
        }
        self.paint.extend(f.tiles.iter().map(|(&p,&t)|(p,t)));
        if let Some(kind)=f.actor{self.actors.insert(f.anchor,kind);}
        self.actors.extend(f.plants.iter().map(|&p|(p,PLANT_KIND)));
        if is_outpost(f.kind) {self.fixed.insert(f.anchor); self.actors.extend(f.garrison.iter().copied());}
        self.removed_doors.extend(&f.removed_doors);
        let part=self.part(f.rooms[0]);
        self.extra.extend(f.tiles.iter().filter_map(|(&p,&t)|(!self.f.terrain.contains_key(&p)).then_some((p,(part,t)))));
        self.features.push(f);
    }
    fn mark(&mut self,i:usize){self.used.insert(i);let p=self.part(i);self.count[p]+=1;}
}

/// Geometry of room-to-room feature adjacency is computed once. Feature
/// selection has two passes over the at most six partitions plus one optional
/// milestone. Candidate scans are bounded by map cells, room count, and the
/// authored river/spread limits (24 attempts and 10 generations respectively).
#[cfg(test)]
pub(super) fn decorate(f:Floor)->Option<Terrain>{decorate_with_everdark(f,false,false)}

pub(super) fn decorate_with_everdark(f:Floor,teeth_disks:bool,everdark:bool)->Option<Terrain>{
    decorate_inner(f,teeth_disks,everdark,None,false,false,false,false,false,false,false,false,false,false,None,false,false,false,false,false,None)
}
pub(super) fn bare(floor:Floor)->Option<Terrain>{
    let extra=BTreeMap::new();
    let control=biomes::classify(&floor,&extra)?;
    Some(Terrain{floor,control,extra,features:vec![],waterfalls:vec![],goal:vec![],blank:BTreeSet::new(),graph:vec![],
        kept_free:Cells::new(),removed_doors:Cells::new(),paint:BTreeMap::new(),actors:BTreeMap::new(),milestone:None})
}
pub(super) fn decorate_on_lakes(f:Floor,teeth_disks:bool,shore:Shore<'_>,waterfall_slots:bool,plant_groves:bool,blizzards:bool,shifting_pits:bool,puddles:bool,outposts:bool,corn_outposts:bool,pale_outposts:bool,bee_outposts:bool,caged_monsters:bool,coven_from:Option<u32>,tongue_slides:bool,trap_doors:bool,cleansing:bool,obsidian:bool,pollen:bool,feature_counts:Option<super::FeaturePick<'_>>)->Option<Terrain>{
    decorate_inner(f,teeth_disks,true,Some(shore),waterfall_slots,plant_groves,blizzards,shifting_pits,puddles,outposts,corn_outposts,pale_outposts,bee_outposts,caged_monsters,coven_from,tongue_slides,trap_doors,cleansing,obsidian,pollen,feature_counts)
}
pub(super) fn standalone_vent(kind:&str)->bool{matches!(kind,"ground vent"|"wall vent"|"everdark vent")}
fn least_for_rooms(
    prior:&BTreeMap<String,u32>, s:&Features<'_>, ids:&[usize], everdark:bool, teeth_disks:bool,
    may_pair:impl Fn(usize,usize)->bool+Copy, may_place:impl Fn(usize,&str)->bool,
    rng:&mut Random, fallback:Option<Feature>,
)->Option<Feature>{
    let mut counts=prior.clone();
    for feat in &s.features {if !standalone_vent(feat.kind){*counts.entry(feat.kind.to_owned()).or_default()+=1;}}
    let by_room:Vec<_>=ids.iter().map(|&i|(i,s.options(i,everdark))).collect();
    let mut kinds:Vec<_>=by_room.iter().flat_map(|(_,kinds)|kinds.iter().copied())
        .filter(|&k|!standalone_vent(k)).collect::<BTreeSet<_>>().into_iter().collect();
    rng.shuffle(&mut kinds); // Stable sort preserves a seeded random tie-break.
    kinds.sort_by_key(|k|counts.get(*k).copied().unwrap_or(0));
    for kind in kinds {
        for (i,options) in &by_room {
            if options.contains(&kind)&&may_place(*i,kind) {
                if let Some(f)=s.fixture(*i,kind,teeth_disks,may_pair,rng){return Some(f);}
            }
        }
        if fallback.as_ref().is_some_and(|x|x.kind==kind) {return fallback;}
    }
    fallback
}

/// Keep the existing base placements and milestone, then fill only the
/// remaining non-vent budget. Spread into unused rooms before stacking.
fn fill_depth_features(s:&mut Features<'_>,prior:&BTreeMap<String,u32>,target:usize,everdark:bool,teeth_disks:bool){
    let mut actual=vec![0;s.f.rooms.len()];
    let mut here=vec![BTreeSet::new();s.f.rooms.len()];
    let mut placed=0;
    for z in &s.features {
        if !standalone_vent(z.kind){placed+=1;}
        for &i in &z.rooms{actual[i]+=1;here[i].insert(z.kind);}
    }
    if placed>=target{return;}
    let mut rng=Random::from_str(&format!("{}:{}:depth-features",s.f.seed,s.f.depth));
    let mut ids:Vec<_>=(0..s.f.rooms.len()).collect();
    rng.shuffle(&mut ids);
    // Protect route connectivity via the individual fit checks. The original
    // blank-neighbor spacing applies to base placements but would cap this pass
    // far below the late-game target.
    for occupancy in 0..=2 {
        while placed<target {
            let open:Vec<_>=ids.iter().copied().filter(|&i|
                actual[i]==occupancy&&!s.waterfall_rooms.contains(&i)).collect();
            let Some(feat)=least_for_rooms(prior,s,&open,everdark,teeth_disks,
                |a,b|actual[b]<=occupancy&&!s.waterfall_rooms.contains(&b)&&!here[a].contains("portal")&&!here[b].contains("portal"),
                |i,k|!here[i].contains(k)&&(k!="waterfall"||actual[i]==0)
                    &&(!is_outpost(k)||!here[i].iter().any(|x|is_outpost(x)))
                    &&(crate::cleansing_rooms::Kind::from_label(k).is_none()
                        ||!here[i].iter().any(|x|crate::cleansing_rooms::Kind::from_label(x).is_some())),
                &mut rng,None) else {break;};
            for &i in &feat.rooms {actual[i]+=1;here[i].insert(feat.kind);}
            s.blank.retain(|i|!feat.rooms.contains(i));
            s.install(feat);
            placed+=1;
        }
    }
}

fn decorate_inner(f:Floor,teeth_disks:bool,everdark:bool,shore:Option<Shore<'_>>,waterfall_slots:bool,plant_groves:bool,blizzards:bool,shifting_pits:bool,puddles:bool,outposts:bool,corn_outposts:bool,pale_outposts:bool,bee_outposts:bool,caged_monsters:bool,coven_from:Option<u32>,tongue_slides:bool,trap_doors:bool,cleansing:bool,obsidian:bool,pollen:bool,feature_counts:Option<super::FeaturePick<'_>>)->Option<Terrain>{
    let mut rng=Random::from_str(&format!("{}:{}:meaningful-terrain",f.seed,f.depth));
    let (graph,by_room,chains)=geometry(&f);
    let goal:Vec<_>=f.biomes.iter().map(|_|1+rng.below(2)).collect();
    let mut fixed:Cells=f.routes.doors.iter().flat_map(|(&p,s)|[p,s[0],s[1]]).collect();
    for (&p,&q) in &f.mouths {
        let room=&f.rooms[f.routes.owner[&q]];
        fixed.insert(q);
        if f.biomes[room.part]==5 {fixed.extend(shallow_entrance(&room.tiles,p,q));}
    }
    let waterfall_exits=if waterfall_slots{fixed.clone()}else{Cells::new()};
    if let Some(z)=&shore {fixed.extend(z.waterline.keys().chain(z.diagonal_repairs.keys()).copied());}
    let mut s=Features{f:&f,shore,features:vec![],blank:BTreeSet::new(),graph,by_room,chains,fixed,
        removed_doors:Cells::new(),paint:BTreeMap::new(),extra:BTreeMap::new(),actors:BTreeMap::new(),
        used:BTreeSet::new(),waterfall_rooms:BTreeSet::new(),waterfall_slots,plant_groves,blizzards,shifting_pits,puddles,outposts,corn_outposts,pale_outposts,bee_outposts,caged_monsters,coven_from,tongue_slides,trap_doors,cleansing,obsidian,pollen,blizzard_shapes:Default::default(),waterfall_exits,count:vec![0;goal.len()],goal,milestone:None};
    let target=feature_counts.and_then(|p|p.target);
    let ordinary_cap=target.map(|n|n.saturating_sub(usize::from(f.depth%5==0)));
    let mut non_vents=0;
    let mut order:Vec<_>=(0..f.biomes.len()).collect();
    rng.shuffle(&mut order);
    for _ in 0..2{
        for &g in &order{
            if s.count[g]>=s.goal[g]||s.blank.iter().any(|&i|s.part(i)==g){continue;}
            let mut ids:Vec<_>=(0..f.rooms.len()).filter(|&i|s.part(i)==g&&s.can_mark(&[i])).collect();
            rng.shuffle(&mut ids);
            let mut found=None;
            let may_pair=|a,b|s.count[s.part(b)]<s.goal[s.part(b)]&&s.can_mark(&[a,b]);
            if (waterfall_slots && f.biomes[g]==6) || (plant_groves && matches!(f.biomes[g],3|4)) || (blizzards && matches!(f.biomes[g],6|9)) || (puddles && puddle_eligible(f.biomes[g])) {
                // Roll the feature before the room. Otherwise easy-to-place
                // fungus can win before a valid waterfall, grove or blizzard is tried.
                if let Some(&first)=ids.first(){
                    let mut options=s.options(first,everdark);
                    rng.shuffle(&mut options);
                    'kind:for kind in options {
                        for &i in &ids {
                            found=s.fixture(i,kind,teeth_disks,may_pair,&mut rng);
                            if found.is_some(){break 'kind;}
                        }
                    }
                }
            } else {
                'room:for &i in &ids{
                    let mut options=s.options(i,everdark);
                    rng.shuffle(&mut options);
                    for kind in options {
                        found=s.fixture(i,kind,teeth_disks,may_pair,&mut rng);
                        if found.is_some(){break 'room;}
                    }
                }
            }
            // Keep ordinary vent winner selection on the baseline rules.
            if let Some(prior)=feature_counts.map(|pick|pick.prior).filter(|_| found.as_ref().is_none_or(|f|!standalone_vent(f.kind))) {
                let mut choice=Random::from_str(&format!("{}:{}:{g}:{}:least-used",
                    f.seed,f.depth,s.features.len()));
                found=least_for_rooms(prior,&s,&ids,everdark,teeth_disks,may_pair,|_,_|true,&mut choice,found);
            }
            if let Some(feature)=found{
                for &i in &feature.rooms{s.mark(i);}
                if standalone_vent(feature.kind) {
                    s.install(feature);
                } else if ordinary_cap.is_none_or(|cap|non_vents<cap) {
                    non_vents+=1;
                    s.install(feature);
                }
            }else if s.count[g]==0{
                if let Some(&i)=ids.first(){s.blank.insert(i);s.mark(i);}
            }
        }
    }
    if f.depth%5==0{
        let mut rng=Random::from_str(&format!("{}:{}:milestone-feature",f.seed,f.depth));
        let mut actual=vec![0;f.rooms.len()];
        for z in &s.features {for &i in &z.rooms{actual[i]+=1;}}
        let mut ids:Vec<_>=(0..f.rooms.len()).collect();
        rng.shuffle(&mut ids);
        'stacking:for stacking in [false,true]{
            for &i in &ids {
                let admits=|rooms:&[usize]|rooms.iter().all(|&i|!s.waterfall_rooms.contains(&i)&&actual[i]<=usize::from(stacking))&&s.adjacent_clean(rooms);
                if !admits(&[i])||(stacking&&actual[i]==0){continue;}
                let mut options=s.options(i,everdark);
                rng.shuffle(&mut options);
                for kind in options {
                    if kind=="waterfall" && actual[i]>0{continue;}
                    if !standalone_vent(kind)&&target.is_some_and(|cap|non_vents>=cap){continue;}
                    if let Some(mut feature)=s.fixture(i,kind,teeth_disks,|a,b|admits(&[a,b]),&mut rng){
                        if let Some(prior)=feature_counts.map(|pick|pick.prior).filter(|_|!standalone_vent(feature.kind)) {
                            let open:Vec<_>=ids.iter().copied().filter(|&i|
                                admits(&[i])&&(!stacking||actual[i]>0)).collect();
                            let mut choice=Random::from_str(&format!("{}:{}:least-used-milestone",f.seed,f.depth));
                            feature=least_for_rooms(prior,&s,&open,everdark,teeth_disks,
                                |a,b|admits(&[a,b]),|i,k|k!="waterfall"||actual[i]==0,&mut choice,Some(feature)).unwrap();
                        }
                        s.blank.retain(|i|!feature.rooms.contains(i));
                        s.milestone=Some(s.features.len());
                        s.install(feature);
                        break 'stacking;
                    }
                }
            }
        }
    }
    if let Some(pick)=feature_counts.filter(|p|p.target.is_some()){
        fill_depth_features(&mut s,pick.prior,pick.target.unwrap(),everdark,teeth_disks);
    }
    let control=biomes::classify(&f,&s.extra)?;
    let Features{features,goal,blank,graph,fixed,removed_doors,paint,extra,actors,milestone,..}=s;
    let waterfalls=features.iter().filter(|f|!f.waterfall.is_empty()).map(|f|(f.rooms[0],f.waterfall.clone())).collect();
    Some(Terrain{floor:f,features,waterfalls,goal,blank,graph,kept_free:fixed,removed_doors,paint,extra,actors,control,milestone})
}

#[test]
fn matches_shipped_meaningful_features() {
    fn hash(data:&impl serde::Serialize)->u64 {
        serde_json::to_vec(data).unwrap().into_iter().fold(0xcbf2_9ce4_8422_2325,
            |h,b| (h^u64::from(b)).wrapping_mul(0x0100_0000_01b3))
    }
    for (seed,depth,forced,expected) in [
        (62,1,None,0x1308f251978721e6),
        (90,13,None,0x87d87383c2dde91f),
        (851608275,20,None,0xddd40d55da68a150),
        (43243282,30,None,0xd0be8d54a24d60e6),
        (439999019,40,None,0x81c73eefd7790758),
        (201,12,Some(5),0xf00bd30d954a79ff),
        (202,12,Some(6),0x440644bd01a75185),
        (203,12,Some(4),0xe5c04867c6e5103e),
        (204,12,Some(9),0x44cc3ee6c5a92691),
        (205,26,Some(8),0x4acf83a6499b578e),
        (206,12,Some(0),0x1b10cc9cdd2b7568),
        (207,12,Some(1),0x26f935e28bec194a),
        (208,12,Some(2),0xa76deb815073fce1),
        (209,12,Some(3),0xbdd1dd76c6973fb4),
        (210,12,Some(7),0x914c03c11c2a763c),
        (211,12,Some(10),0x2850217cb560e53f),
        (212,12,Some(11),0x5d1b1cfae36ce029),
        (213,12,Some(12),0x3aa1373b31954972),
        (7,8,None,0x6e8efc43bb976207),
        (11,25,None,0x10d9d3cb811d43d8),
        (4,16,None,0x20393ceb8188f4f7),
        (99,40,None,0x4e7943e0d6556a7b),
    ] {
        let base=biomes::build(seed,depth,forced.map(|b|vec![b;2+Random::from_u64(seed).below(5)])).unwrap();
        let t=decorate(base).unwrap();
        let features:Vec<_>=t.features.iter().map(|f|{
            let vent=f.vent.as_ref().map(|v|(v.gas,v.period,v.first_pulse,v.radius,v.grate,v.face));
            (f.kind,&f.rooms,f.tiles.iter().collect::<Vec<_>>(),f.anchor,f.actor,vent,
                f.destinations.iter().collect::<Vec<_>>(),f.flow.iter().collect::<Vec<_>>(),&f.removed_doors)
        }).collect();
        assert_eq!(hash(&(features,&t.goal,&t.blank,&t.graph,&t.kept_free,&t.removed_doors,
            t.paint.iter().collect::<Vec<_>>(),t.extra.iter().collect::<Vec<_>>(),
            t.actors.iter().collect::<Vec<_>>(),t.milestone)),expected,"seed {seed} depth {depth}");
        assert_eq!(t.floor.seed,seed);
        assert_eq!(t.tile_at((0,0)),"wall");
        assert!(t.control.distance.iter().all(|&x|x>=0));
    }
}

#[test]
fn everdark_sites_are_biome_gated_and_pits_survive_lakes(){
    for b in [0,10,13] {
        let mut sites=[0usize;2];
        for seed in 200..216 {
            let Some(f)=biomes::build(seed,26,Some(vec![b;2+Random::from_u64(seed).below(5)])) else {continue;};
            let Some(t)=decorate_with_everdark(f,true,true).and_then(super::lakes::install) else {continue;};
            for feat in &t.terrain.features {
                let Some(vent)=feat.vent.as_ref().filter(|v|v.gas=="everdark") else {continue;};
                assert!(matches!(b,10|13));
                assert!(vent.grate.is_none() && vent.face.is_none());
                match feat.kind {
                    "everdark vent"=>{
                        assert_eq!(feat.tiles.len(),1);
                        assert_eq!(t.tile_at(feat.anchor),"ground vent");
                        sites[0]+=1;
                    }
                    "torture pit"=>{
                        let area=disk(feat.anchor);
                        assert_eq!(area.len(),13);
                        assert_eq!(feat.tiles.len(),13);
                        for p in area {assert_eq!(t.tile_at(p),"acid");}
                        sites[1]+=1;
                    }
                    name=>panic!("Unexpected Everdark source: {name}"),
                }
            }
        }
        if matches!(b,10|13) {assert!(sites.iter().all(|&n|n>0),"biome {b}: {sites:?}");}
    }
}

#[test]
fn plant_groves_root_one_actor_per_five_final_brush_tiles(){
    use super::lakes;
    for b in [0,3,4] {
        let mut seen=0;
        for seed in 200..224 {
            let layout=||{
                let f=biomes::build(seed,6,Some(vec![b;2+Random::from_u64(seed).below(5)]))?;
                lakes::install_current(bare(f)?,true)
            };
            let Some(old)=layout().and_then(|z|lakes::finish_features_current(z,true,true,false))else{continue;};
            assert!(old.terrain.features.iter().all(|f|f.plants.is_empty()));
            let Some(z)=layout().and_then(|z|lakes::finish_features_current(z,true,true,true))else{continue;};
            let terrain=&z.terrain;
            let map=&terrain.floor;
            for feature in terrain.features.iter().filter(|f|f.kind==PLANT_GROVE) {
                assert!(matches!(b,3|4));
                let room=&map.rooms[feature.rooms[0]];
                assert_eq!(map.biomes[room.part],b);
                let brush:Cells=feature.tiles.keys().copied().collect();
                assert!(brush.len()>=13 && brush.is_subset(&room.tiles));
                assert!(brush.iter().all(|&p|z.tile_at(p)=="brush"));
                assert_eq!(feature.plants.len(),brush.len()/5);
                assert!(feature.plants.is_subset(&brush));
                assert!(feature.plants.iter().all(|p|terrain.actors.get(p)==Some(&PLANT_KIND)));
                let without:Cells=room.tiles.iter().copied().filter(|&p|{
                    let tile=z.tile_at(p);
                    !lakes::blocked(tile)&&tile!="deep water"&&
                        (feature.plants.contains(&p)||!terrain.actors.contains_key(&p))
                }).collect();
                let with:Cells=without.difference(&feature.plants).copied().collect();
                let exits:Cells=map.mouths.values().copied().filter(|p|without.contains(p)).collect();
                for p in exits.iter().copied(){
                    let before=geometry::distances(&without,p);
                    let after=geometry::distances(&with,p);
                    assert!(with.contains(&p));
                    assert!(exits.iter().all(|&q|before[pos(q)]<0||after[pos(q)]>=0));
                }
                seen+=1;
            }
        }
        assert_eq!(seen>0,matches!(b,3|4),"biome {b}: {seen} groves");
    }
}

fn blizzard_surface(biome:usize,surface:Option<&str>)->bool {
    matches!((biome,surface),(6,Some("uneven stone"))|(9,Some("snow"|"ice")))
}

#[test]
fn blizzard_is_a_native_mountain_and_tundra_feature_without_terrain_paint() {
    for biome in [6,9] {
        let mut seen=0;
        for seed in 1..=12 {
            let Some(f)=biomes::build(seed,18,Some(vec![biome;3])) else {continue};
            let Some(z)=bare(f).and_then(|m|super::lakes::install_current(m,true)) else {continue};
            let base=z.tiles.clone();
            let Some(z)=super::lakes::finish_features_with_blizzard(z,true,true,true,true) else {continue};
            for f in z.terrain.features.iter().filter(|f|f.kind=="blizzard") {
                seen+=1;
                assert_eq!(z.terrain.floor.biomes[z.terrain.floor.rooms[f.rooms[0]].part],biome);
                assert!(f.blizzard.len()>=4 && f.tiles.is_empty() && f.actor.is_none());
                assert!(f.blizzard.iter().all(|p| blizzard_surface(biome,base.get(p).copied())
                    && base.get(p)==z.tiles.get(p) && !z.doors.contains(p)));
            }
            if seen>=2 {break;}
        }
        assert!(seen>=2,"expected separate fixtures with blizzard masks for biome {biome}");
    }
}

#[test]
fn current_hell_waterfall_exclusion_preserves_other_biomes() {
    let prior:Vec<_>=(0..14).filter(|&b|waterfall_option(b,false)).collect();
    assert!(prior.contains(&10) && prior.contains(&13));
    assert_eq!((0..14).filter(|&b|waterfall_option(b,true)).collect::<Vec<_>>(),
        prior.into_iter().filter(|&b|b!=10).collect::<Vec<_>>());
}
#[test]
fn current_hell_has_no_waterfall_on_regular_or_milestone_floors() {
    let mut generated=0;
    for depth in [15,16] {
        for seed in 1..=6 {
            let Some(f)=biomes::build(seed,depth,Some(vec![10;3])) else {continue;};
            let Some(z)=bare(f).and_then(|m|super::lakes::install_current(m,true))
                .and_then(|z|super::lakes::finish_features_with_blizzard(z,true,true,true,true)) else{continue;};
            generated+=1;
            assert!(z.terrain.waterfalls.is_empty());
            assert!(!z.terrain.features.iter().any(|f|f.kind=="waterfall"));
        }
    }
    assert!(generated>0);
}

#[test]
fn water_rivers_have_wall_to_wall_currents_and_only_side_banks() {
    use super::lakes;
    let mut seen=0;
    let mut with_banks=0;
    for seed in 1..=48 {
        let Some(floor)=biomes::build(seed,6,Some(vec![1,3,4])) else {continue;};
        let Some(base)=bare(floor).and_then(|z|lakes::install_current(z,true)) else {continue;};
        let Some(result)=lakes::finish_features_with_shifting(base,true,true,true,true,true) else {continue;};
        for river in result.terrain.features.iter().filter(|f|f.kind=="river") {
            seen+=1;
            assert_eq!(river.river_caps.len(),2);
            let caps:Vec<_>=river.river_caps.iter().copied().collect();
            let axis=if river.flow.keys().map(|p|p.0).min()==Some(caps[0].0+1) {(1,0)} else {(0,1)};
            let proj=|p:Point|p.0*axis.0+p.1*axis.1;
            let source_cap=*caps.iter().min_by_key(|&&p|proj(p)).unwrap();
            let outlet_cap=*caps.iter().max_by_key(|&&p|proj(p)).unwrap();
            let source=add(source_cap,axis);
            let outlet=sub(outlet_cap,axis);
            assert_eq!(river.flow.get(&source),Some(&axis));
            assert_eq!(river.flow.get(&outlet),Some(&axis));
            assert!(caps.iter().all(|&p|matches!(result.tile_at(p),"wall"|"tree")&&!result.doors.contains(&p)));
            let mut visited=Cells::new();
            let mut at=source;
            loop{
                assert!(visited.insert(at),"river current must not loop");
                assert_eq!(result.tile_at(at),"deep water");
                if at==outlet{break;}
                at=add(at,river.flow[&at]);
            }
            assert_eq!(visited.len(),river.flow.len());
            for (&p,&tile) in &river.tiles{
                assert!(proj(source)<=proj(p)&&proj(p)<=proj(outlet));
                if tile=="shallow water"{with_banks+=1;}
            }
        }
    }
    assert!(seen>=4&&with_banks>0,"expected water rivers with side banks, saw {seen}/{with_banks}");
}

#[test]
fn thrown_landing_traps_use_only_the_authored_biomes_and_modern_rules(){
    for biome in 0..14{
        assert!(traps_for(biome,false).is_empty());
        assert_eq!(traps_for(biome,true),match biome{
            10|12=>&TRAPS[..],
            13=>&TRAPS[1..],
            _=>&[],
        });
    }
}

#[test]
fn thrown_landing_traps_generate_intact_after_lakes_and_before_stairs(){
    for biome in [10,12,13]{
        let mut observed=BTreeSet::new();
        for seed in 220..260{
            let Some(f)=biomes::build(seed,26,Some(vec![biome;3]))else{continue;};
            let Some(base)=bare(f).and_then(|t|super::lakes::install_before_doors(t,true,true))else{continue;};
            let Some(z)=super::lakes::finish_features_with_shifting(base,true,true,true,true,true)else{continue;};
            for trap in z.terrain.features.iter().filter(|f|is_trap(f.kind)){
                assert!(traps_for(biome,true).contains(&trap.kind));
                assert_eq!(trap.tiles,BTreeMap::from([(trap.anchor,trap.kind)]));
                assert_eq!(z.tile_at(trap.anchor),trap.kind);
                assert!(z.terrain.floor.rooms[trap.rooms[0]].tiles.contains(&trap.anchor));
                assert!(!z.overlay.contains_key(&trap.anchor));
                assert!(!z.doors.contains(&trap.anchor));
                assert!(!super::lakes::blocked(trap.kind));
                assert!(super::loot::Tile::from_material(trap.kind)!=super::loot::Tile::Ground);
                observed.insert(trap.kind);
            }
            if observed.len()==traps_for(biome,true).len(){break;}
        }
        assert_eq!(observed,traps_for(biome,true).iter().copied().collect(),"biome {biome}");
    }
}

#[test]
fn ground_arms_generation_limits_biomes_and_uses_complete_circular_footprints(){
    for biome in 0..14{
        assert!(!ground_arms_eligible(biome,false,true));
        assert_eq!(ground_arms_eligible(biome,true,false),matches!(biome,10|11));
        assert_eq!(ground_arms_eligible(biome,true,true),matches!(biome,2|10|11));
    }
    let free=disk((5,5));
    let mut rng=Random::from_str("ground arms disk size");
    let mut sizes=BTreeSet::new();
    for _ in 0..64{
        let (anchor,patch)=ground_arms_patch(&free,&mut rng).unwrap();
        sizes.insert(patch.len());
        assert!(patch.is_subset(&free));
        let want=if patch.len()==13{disk(anchor)}else{std::iter::once(anchor).chain(neighbors(anchor)).collect()};
        assert_eq!(patch,want);
    }
    assert_eq!(sizes,BTreeSet::from([5,13]));
    let small:Cells=std::iter::once((1,1)).chain(neighbors((1,1))).collect();
    assert_eq!(ground_arms_patch(&small,&mut rng).unwrap().1,small);
    let line=Cells::from([(1,1),(1,2),(1,3)]);
    assert!(ground_arms_patch(&line,&mut rng).is_none());
    assert!(ground_arms_patch(&Cells::new(),&mut rng).is_none());
    assert!(!super::lakes::blocked(GROUND_ARMS));
}

#[test]
fn ground_arms_generation_respects_real_post_lake_placement(){
    let mut sizes=BTreeSet::new();
    for b in [2,10,11]{
        let mut found=false;
        for seed in 260..350{
            let Some(f)=biomes::build(seed,26,Some(vec![b;3]))else{continue;};
            let Some(base)=bare(f).and_then(|t|super::lakes::install_before_doors(t,true,true))else{continue;};
            let Some(z)=super::lakes::finish_features_with_puddles(base,true,true,true,true,true,false,false,false,false,true,false,None,false,false,false,false,false,None)else{continue;};
            for arms in z.terrain.features.iter().filter(|f|f.kind==GROUND_ARMS){
                found=true;
                let area=arms.tiles.len();
                sizes.insert(area);
                assert!(matches!(area,5|13));
                let expected=if area==13{disk(arms.anchor)}
                    else{std::iter::once(arms.anchor).chain(neighbors(arms.anchor)).collect()};
                assert_eq!(arms.tiles.keys().copied().collect::<Cells>(),expected);
                assert!(arms.tiles.keys().all(|&p|z.tile_at(p)==GROUND_ARMS
                    &&z.terrain.floor.rooms[arms.rooms[0]].tiles.contains(&p)
                    &&!z.overlay.contains_key(&p)&&!z.doors.contains(&p)));
            }
            if found&&sizes.len()==2{break;}
        }
        assert!(found,"biome {b} should generate at least one patch");
    }
    assert_eq!(sizes,BTreeSet::from([5,13]),"sample must exercise both radii");
}

#[test]
fn puddle_footprint_needs_complete_circles_and_rolls_both_radii() {
    let allowed:Cells=(5..=17).flat_map(|y|(5..=17).map(move |x|(x,y))).collect();
    let mut rng=Random::from_str("puddle-radii");
    let mut sizes=BTreeSet::new();
    for _ in 0..40 {
        let (p,patch)=puddle_patch(&allowed,&mut rng).unwrap();
        sizes.insert(patch.len());
        let r=if patch.len()==13 {2} else {3};
        assert!(patch.is_subset(&allowed) && patch.iter().all(|&q|{let (x,y)=sub(q,p);x*x+y*y<=r*r}));
    }
    assert_eq!(sizes,BTreeSet::from([13,29]));
    assert_eq!((0..14).filter(|&b|puddle_eligible(b)).collect::<Vec<_>>(),vec![1,6,9]);
    let undersize:Cells=(5..9).flat_map(|y|(5..9).map(move |x|(x,y))).collect();
    assert!(puddle_patch(&undersize,&mut rng).is_none());
}

#[test]
fn pale_outpost_habitats_and_shared_flesh_biomes(){
    assert_eq!((0..14).filter(|&b|pale_outpost_eligible(b)).collect::<Vec<_>>(),vec![0,1,2,3,4,6,9,11]);
    assert_eq!((0..14).filter(|&b|outpost_eligible(b,true)).collect::<Vec<_>>(),vec![1,2,3,4,6,9,11]);
    assert_eq!((0..14).filter(|&b|outpost_eligible(b,false)).collect::<Vec<_>>(),vec![1,3,4,6,9]);
    for d in 1..=40{
        let expected=if matches!(d,23..=27|29|30){crate::outpost::GREATER_PALES}else{crate::outpost::PALES};
        assert_eq!(super::hordes::pale_outpost_roster(d),expected,"floor {d}");
    }
    let allowed=super::hordes::outpost_member_allowed;
    for d in 1..=3{assert!(!allowed(d,crate::outpost::HEMOMANCER));}
    assert!(allowed(4,crate::outpost::HEMOMANCER)&&allowed(4,"hemogoblin"));
    for d in 1..=9{assert!(crate::outpost::PALES.iter().any(|m|!allowed(d,m)));}
    assert!(crate::outpost::PALES.iter().all(|m|allowed(10,m)));
    assert!(!crate::outpost::GREATER_PALES.iter().all(|m|allowed(25,m)));
    assert!(crate::outpost::GREATER_PALES.iter().all(|m|allowed(26,m)));
}

#[test]
fn tongue_slides_use_native_river_shapes_in_each_authored_biome() {
    let mut seen=Cells::new();
    for n in 0..240{
        let depth=18+n%12;
        let target=10+n as usize%3;
        let Some(f)=biomes::build(n as u64,depth,Some(vec![target;3]))else{continue;};
        let Some(z)=bare(f).and_then(|m|super::lakes::install_current(m,true))
            .and_then(|m|super::lakes::finish_features_with_puddles(m,true,true,true,true,true,true,true,true,true,true,true,Some(10),true,false,false,false,false,None))else{continue;};
        for f in z.terrain.features.iter().filter(|f|f.kind==TONGUE_SLIDE){
            let biome=z.terrain.floor.biomes[z.terrain.floor.rooms[f.rooms[0]].part];
            assert!(matches!(biome,10..=12));
            let slide:Cells=f.tiles.iter().filter_map(|(&p,&t)|(t==TONGUE_SLIDE).then_some(p)).collect();
            assert!(slide.len()>=5);
            assert_eq!(slide.len(),f.flow.len());
            assert!(matches!(f.river_caps.len(),0|2));
            assert!(f.tiles.values().any(|&t|t=="gums"));
            let last=f.flow.iter().filter(|&(&p,&d)|!slide.contains(&add(p,d))).count();
            assert_eq!(last,1);
            seen.insert((biome as i16,0));
        }
        if seen.len()==3{return;}
    }
    panic!("Tongue Slide did not generate in each biome: {seen:?}");
}

#[test]
fn trap_door_rooms_generate_in_dungeon_and_rlyeh() {
    let mut seen=BTreeSet::new();
    for n in 0..64 {
        let target=if n%2==0 {0} else {12};
        let Some(layout)=biomes::build(n,18,Some(vec![target;3])) else{continue;};
        let Some(terrain)=bare(layout).and_then(|m|super::lakes::install_current(m,true))
            .and_then(|m|super::lakes::finish_features_with_puddles(m,true,true,true,true,true,
                true,true,true,true,true,true,Some(10),true,true,false,false,false,None)) else{continue;};
        for feature in terrain.terrain.features.iter().filter(|f|f.kind==TRAP_DOOR) {
            let room=&terrain.terrain.floor.rooms[feature.rooms[0]];
            assert_eq!(terrain.terrain.floor.biomes[room.part],target);
            let lever=feature.trap_lever.unwrap();
            assert!(!terrain.tiles.contains_key(&lever));
            assert_eq!(feature.tiles.len(),4);
            assert!(feature.tiles.keys().all(|p|room.tiles.contains(p)&&terrain.tiles.get(p)==Some(&TRAP_DOOR)));
            assert!(neighbors(lever).into_iter().any(|p|room.tiles.contains(&p)&&!feature.tiles.contains_key(&p)));
            seen.insert(target);
        }
        if seen.len()==2 {break;}
    }
    assert_eq!(seen,BTreeSet::from([0,12]));
}

#[test]
fn cleansing_room_candidates_match_authored_biomes() {
    use crate::cleansing_rooms::{kinds,Kind};
    for biome in 0..14 {
        assert_eq!(kinds(biome).contains(&Kind::Fire),matches!(biome,0|10..=13));
        assert_eq!(kinds(biome).contains(&Kind::Acid),matches!(biome,10..=13));
        assert_eq!(kinds(biome).contains(&Kind::Dark),matches!(biome,10|12|13));
    }
    for biome in [0,10,11,12,13] {
        let mut observed=vec![];
        for seed in 0..44 {
            let Some(layout)=biomes::build(seed,25,Some(vec![biome;3])) else{continue;};
            let Some(z)=bare(layout).and_then(|m|super::lakes::install_current(m,true))
                .and_then(|m|super::lakes::finish_features_with_puddles(m,true,true,true,true,true,
                    true,true,true,true,true,true,Some(10),true,true,true,false,false,None))else{continue;};
            for f in &z.terrain.features {
                if let Some((kind,source,ignition,area))=f.cleansing {
                    assert!(kinds(biome).contains(&kind));
                    let room=&z.terrain.floor.rooms[f.rooms[0]];
                    assert_eq!(room.tiles.len(),area);
                    assert!(room.tiles.contains(&source));
                    assert!(f.trap_lever.is_some_and(|p|!z.tiles.contains_key(&p)));
                    assert_eq!(ignition.is_some(),kind==Kind::Fire);
                    assert!(ignition.is_none_or(|p|p!=source&&room.tiles.contains(&p)));
                    if !observed.contains(&kind){observed.push(kind);}
                }
            }
            if observed.len()==kinds(biome).len(){break;}
        }
        assert_eq!(observed.len(),kinds(biome).len(),"Missing kind for biome {biome}: {observed:?}");
    }
}

#[test]
fn obsidian_wall_generates_only_in_authored_biomes_as_solid_rock() {
    for biome in 0..14 {
        assert_eq!(crate::obsidian::eligible(biome),matches!(biome,10|12|13));
    }
    for biome in [10,12,13] {
        let mut found=false;
        for seed in 0..36 {
            let Some(layout)=biomes::build(seed,28,Some(vec![biome;3])) else{continue;};
            let Some(z)=bare(layout).and_then(|m|super::lakes::install_current(m,true))
                .and_then(|m|super::lakes::finish_features_with_puddles(m,true,true,true,true,true,
                    true,true,true,true,true,true,Some(10),true,true,true,true,false,None))else{continue;};
            for f in z.terrain.features.iter().filter(|f|f.kind=="obsidian wall") {
                let room=&z.terrain.floor.rooms[f.rooms[0]];
                assert_eq!(z.terrain.floor.biomes[room.part],biome);
                assert!((1..=3).contains(&f.obsidian.len()));
                assert!(f.obsidian.iter().all(|p|!z.tiles.contains_key(p)
                    &&neighbors(*p).into_iter().any(|q|room.tiles.contains(&q))));
                found=true;
            }
            if found{break;}
        }
        assert!(found,"No obsidian found for biome {biome}");
    }
}

#[test]
fn flowers_pollen_generate_on_grass_in_meadow_and_forest() {
    for biome in 0..14 {
        assert_eq!(crate::pollen::eligible(biome),matches!(biome,3|4));
    }
    for biome in [3,4] {
        let mut found=false;
        for seed in 0..36 {
            let Some(layout)=biomes::build(seed,6,Some(vec![biome;3])) else{continue;};
            let Some(z)=bare(layout).and_then(|m|super::lakes::install_current(m,true))
                .and_then(|m|super::lakes::finish_features_with_puddles(m,true,true,true,true,true,
                    true,true,true,true,true,true,Some(10),true,true,true,true,true,None))else{continue;};
            for f in z.terrain.features.iter().filter(|f|f.kind==crate::pollen::FLOWERS) {
                let room=&z.terrain.floor.rooms[f.rooms[0]];
                assert_eq!(z.terrain.floor.biomes[room.part],biome);
                assert!((5..=13).contains(&f.tiles.len()));
                assert!(f.tiles.keys().all(|p|room.tiles.contains(p)
                    && z.terrain.floor.terrain.get(p)==Some(&"grass")
                    && z.tiles.get(p)==Some(&crate::pollen::FLOWERS)));
                found=true;
            }
            if found{break;}
        }
        assert!(found,"No pollen flowers found for biome {biome}");
    }
}
