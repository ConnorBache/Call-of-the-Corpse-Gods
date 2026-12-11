//! Complete light/torch and stair-niche placement before objectives and loot.
use super::{features, geometry::{Cells,H,N,Point,W,inside,interior,l1,neighbors,pos},
    biomes, lakes::{self,Lakes}, rng::Random};
use std::collections::{BTreeMap,BTreeSet};

pub(super) fn point(i:usize)->Point{((i%W as usize) as i16,(i/W as usize) as i16)}
const TORCH_POWER:f64=86.;
const TORCH_FALLOFF:f64=11.;
const LAVA_GLOW:f64=52.;
const LAVA_FALLOFF:f64=13.;
pub(super) fn approach(t:&str)->bool{
    matches!(t,"chiseled stone"|"rocky earth"|"flesh"|"grass"|"sand"|"uneven stone"|
        "honeycomb"|"Extradimensional Space"|"snow"|"ice"|"contorted flesh"|"stomach lining"|
        "tongue"|"otherworldly stone"|"shallow water"|"honey"|"gums")
}

pub(super) trait Ground{
    fn tile_at(&self,p:Point)->&'static str;
    fn doors(&self)->&Cells;
    fn painted(&self)->&BTreeMap<Point,&'static str>;
    fn opaque(&self,p:Point)->bool{
        matches!(self.tile_at(p),"wall"|"tree"|"brush")||self.doors().contains(&p)
    }
}
impl Ground for Lakes{
    fn tile_at(&self,p:Point)->&'static str{self.tile_at(p)}
    fn doors(&self)->&Cells{&self.doors}
    fn painted(&self)->&BTreeMap<Point,&'static str>{&self.tiles}
}

#[derive(Debug,Clone,PartialEq,Eq,PartialOrd,Ord)]
struct Subject{
    kind:&'static str,
    id:usize,
    tiles:Cells,
}
#[derive(Debug,Clone)]
pub(super) struct Torch{
    pub at:Point,
    pub facing:Point,
    subject:Subject,
    previous_light:f64,
    pub power:f64,
    pub falloff:f64,
}

fn hallways(z:&Lakes)->Vec<Vec<Point>>{
    let f=&z.terrain.floor;
    let graph:BTreeMap<_,Vec<_>>=f.owners.keys().map(|&p|(p,neighbors(p).into_iter().filter(|q|f.owners.contains_key(q)).collect())).collect();
    let fixed:Cells=graph.iter().filter_map(|(&p,adj)|(f.mouths.contains_key(&p)||adj.len()!=2).then_some(p)).collect();
    let mut edges=BTreeSet::new();
    let mut paths=vec![];
    for start in fixed.iter().filter(|p|graph.contains_key(p)){
        for &next in &graph[start]{
            if edges.contains(&(*start,next)){continue;}
            let mut path=vec![*start,next];
            while !fixed.contains(path.last().unwrap()) {
                let n=path.len();
                let q=*graph[&path[n-1]].iter().find(|&&p|p!=path[n-2]).unwrap();
                path.push(q);
            }
            for w in path.windows(2){edges.extend([(w[0],w[1]),(w[1],w[0])]);}
            paths.push(path);
        }
    }
    debug_assert_eq!(edges.len(),graph.values().map(Vec::len).sum::<usize>());
    paths
}
fn subjects(z:&Lakes)->Vec<Subject>{
    let f=&z.terrain.floor;
    let mut s:Vec<_>=f.rooms.iter().enumerate().filter_map(|(id,room)|(!room.natural)
        .then(||Subject{kind:"room",id,tiles:room.tiles.clone()})).collect();
    let artificial:BTreeMap<_,_>=f.rooms.iter().map(|u|(u.part,!u.natural)).collect();
    for (id,hall) in hallways(z).into_iter().enumerate(){
        let tiles:Cells=hall.into_iter().filter(|p|!f.mouths.contains_key(p)&&artificial[&f.owners[p]]).collect();
        if !tiles.is_empty(){s.push(Subject{kind:"hallway",id,tiles});}
    }
    s
}

pub(super) fn lit_ray(z:&impl Ground,(mut x,mut y):Point,target:Point)->bool{
    let (tx,ty)=target;
    let (dx,dy)=((tx-x).abs(),-(ty-y).abs());
    let (sx,sy)=(if tx>x{1}else{-1},if ty>y{1}else{-1});
    let mut err=dx+dy;
    while (x,y)!=target{
        let (oldx,oldy)=(x,y);
        let d=2*err;
        if d>=dy{err+=dy;x+=sx;}
        if d<=dx{err+=dx;y+=sy;}
        if x!=oldx&&y!=oldy&&z.opaque((x,oldy))&&z.opaque((oldx,y)){return false;}
        if (x,y)!=target&&z.opaque((x,y)){return false;}
    }
    true
}
fn walls(z:&Lakes,subject:&Subject,occupied:&Cells)->BTreeMap<Point,Vec<Point>>{
    let mut walls=BTreeMap::<_,Vec<_>>::new();
    for &face in &subject.tiles{
        if z.opaque(face)||matches!(z.tile_at(face),"grate"|"wall vent"){continue;}
        for p in neighbors(face){
            if inside(p)&&!occupied.contains(&p)&&z.tile_at(p)=="wall"{walls.entry(p).or_default().push(face);}
        }
    }
    walls
}
fn add_light(z:&impl Ground,f:&Torch,light:&mut [f64;N]){
    let (sx,sy)=f.at;
    let radius=(f.power/f.falloff).ceil() as i16;
    for y in (sy-radius).max(0)..(sy+radius+1).min(H){
        for x in (sx-radius).max(0)..(sx+radius+1).min(W){
            let p=(x,y);
            let charge=f.power-f.falloff*f64::from(x-sx).hypot(f64::from(y-sy));
            if charge>0.&&(p==f.at||lit_ray(z,f.facing,p)){
                light[pos(p)]=(light[pos(p)]+charge).min(100.);
            }
        }
    }
}
fn lava_glow(z:&impl Ground,light:&mut [f64;N])->[f64;N]{
    let radius=(LAVA_GLOW/LAVA_FALLOFF).ceil() as i16;
    let mut glow=[0.;N];
    for (&(sx,sy),&tile) in z.painted(){
        if tile!="lava"{continue;}
        for y in (sy-radius).max(0)..(sy+radius+1).min(H){
            for x in (sx-radius).max(0)..(sx+radius+1).min(W){
                let p=(x,y);
                let power=LAVA_GLOW-LAVA_FALLOFF*f64::from(x-sx).hypot(f64::from(y-sy));
                if power>glow[pos(p)]&&lit_ray(z,(sx,sy),p){glow[pos(p)]=power;}
            }
        }
    }
    for (level,power) in light.iter_mut().zip(glow){*level=(*level+power).min(100.);}
    glow
}
pub(super) struct Lighting{
    pub lakes:Lakes,
    fixtures:Vec<Torch>,
    light:[f64;N],
}

fn lighting(z:Lakes)->Lighting{
    let (seed,depth)=(z.terrain.floor.seed,z.terrain.floor.depth);
    let mut roll=Random::from_str(&format!("{seed}:{depth}:torch-roll"));
    let mut tie=Random::from_str(&format!("{seed}:{depth}:torch-positions"));
    let rolled:Vec<_>=subjects(&z).into_iter().filter(|_|roll.random()<0.50).collect();
    let mut light=[0.;N];
    lava_glow(&z,&mut light);
    let mut fixtures=vec![];
    let mut occupied:Cells=z.terrain.waterfalls.iter().filter_map(|(_,trace)|trace.first().copied()).collect();
    occupied.extend(z.terrain.features.iter().filter_map(|f|f.trap_lever));
    occupied.extend(z.terrain.features.iter().flat_map(|f|f.obsidian.iter().copied()));
    for subject in rolled{
        let options=walls(&z,&subject,&occupied);
        let Some(low)=options.keys().map(|&p|light[pos(p)]).min_by(f64::total_cmp)else{continue;};
        let choices:Vec<_>=options.keys().copied().filter(|&p|light[pos(p)]==low).collect();
        let p=choices[tie.below(choices.len())];
        let q=options[&p][tie.below(options[&p].len())];
        let f=Torch{at:p,facing:q,subject,previous_light:low,power:TORCH_POWER,falloff:TORCH_FALLOFF};
        occupied.insert(p);
        add_light(&z,&f,&mut light);
        fixtures.push(f);
    }
    Lighting{lakes:z,fixtures,light}
}

#[derive(Debug,Clone,PartialEq,Eq,serde::Serialize)]
pub(super) struct Niche{
    pub middle:Point,
    pub sides:[Point;2],
    pub approach:Point,
    pub part:usize,
}
pub(super) struct Stairs{
    pub lighting:Lighting,
    pub up:Niche,
    pub down:Option<Niche>,
    pub anchor:Point,
    pub tiles:BTreeMap<Point,&'static str>,
    pub doors:Cells,
    pub fixtures:Vec<Torch>,
    pub light:[f64;N],
    pub lava_light:[f64;N],
    pub reserved:Cells,
}
impl Ground for Stairs{
    fn tile_at(&self,p:Point)->&'static str{
        self.tiles.get(&p).copied().unwrap_or_else(||self.lighting.lakes.tile_at(p))
    }
    fn doors(&self)->&Cells{&self.doors}
    fn painted(&self)->&BTreeMap<Point,&'static str>{&self.tiles}
}
impl Stairs{
    pub fn terrain(&self)->&features::Terrain{&self.lighting.lakes.terrain}
}

fn candidates(z:&Lakes)->Vec<Niche>{
    let f=&z.terrain.floor;
    let puddles:Cells=z.terrain.features.iter().filter(|f|f.kind=="puddle").flat_map(|f|f.tiles.keys().copied()).collect();
    let outposts:Cells=z.terrain.features.iter().filter(|f|features::is_outpost(f.kind)).map(|f|f.anchor).collect();
    let cage_walls:Cells=z.terrain.features.iter().filter_map(|f|f.cage)
        .flat_map(|(lever,grate)|std::iter::once(lever).chain(neighbors(grate))).collect();
    let walk:[bool;N]=std::array::from_fn(|i|z.tiles.get(&point(i)).is_some_and(|&v|!lakes::blocked(v)));
    let rooms=lakes::components(&walk,&z.terrain);
    let common:BTreeSet<_>=rooms.first().into_iter().flatten().copied()
        .filter(|v|rooms.iter().all(|u|u.contains(v))).collect();
    if common.is_empty(){return vec![];}
    let (labels,_)=lakes::labels(&walk,W as usize,H as usize);
    let mut out=vec![];
    for p@(x,y) in interior(){
        if z.tile_at(p)!="wall"||cage_walls.contains(&p){continue;}
        for q@(a,b) in neighbors(p){
            if !approach(z.tile_at(q))||!common.contains(&labels[pos(q)])||z.doors.contains(&q)||z.terrain.actors.contains_key(&q)||puddles.contains(&q)||outposts.contains(&q){
                continue;
            }
            let (dx,dy)=(a-x,b-y);
            let mut sides=[(x+dy,y-dx),(x-dy,y+dx)];
            if sides.iter().any(|s|z.tile_at(*s)!="wall"||cage_walls.contains(s)){continue;}
            if !matches!(z.tile_at((x-dx,y-dy)),"wall"|"tree"){continue;}
            if sides.iter().any(|&(x,y)|!matches!(z.tile_at((x-dx,y-dy)),"wall"|"tree"|"wall vent"|"grate")){continue;}
            let part=z.terrain.control.partition[pos(q)];
            if z.terrain.control.partition[pos(p)]!=part{continue;}
            sides.sort_unstable();
            out.push(Niche{middle:p,sides,approach:q,part});
        }
    }
    debug_assert!(!f.rooms.is_empty());
    out
}

// First resolve the entrance geometry on the completed terrain. A door should
// read as a framed opening with dry, ordinary approaches, not span a lake,
// feature, stair niche, intersection, or a wall that was carved away.
fn framed_door(p:Point,inside:Point,tile:impl Fn(Point)->&'static str,excluded:&Cells)->bool{
    let (x,y)=p;
    let (dx,dy)=(inside.0-x,inside.1-y);
    if dx.abs()+dy.abs()!=1{return false;}
    let outside=(x-dx,y-dy);
    let dry=|p|!excluded.contains(&p)&&matches!(tile(p),
        "floor"|"chiseled stone"|"rocky earth"|"flesh"|"grass"|"sand"|"uneven stone"|
        "honeycomb"|"Extradimensional Space"|"snow"|"ice"|"contorted flesh"|"stomach lining"|
        "tongue"|"otherworldly stone"|"gums");
    dry(p)&&dry(inside)&&dry(outside)
        &&tile((x-dy,y+dx))=="wall"&&tile((x+dy,y-dx))=="wall"
}

/// One pass over D reserved geometry mouths, plus existing terrain and fixture
/// lookups. No new placement rolls, walls, or walkable cells are generated.
fn final_doors(stairs:&Stairs,candidates:Cells)->Cells{
    let z=&stairs.lighting.lakes;
    let m=&z.terrain;
    let mut excluded:Cells=stairs.reserved.iter().copied().chain(z.overlay.keys().copied())
        .chain(m.actors.keys().copied()).chain(m.waterfalls.iter().flat_map(|(_,trace)|trace.iter().copied()))
        .chain([stairs.up.approach]).chain(stairs.down.iter().map(|d|d.approach)).collect();
    for f in &m.features {
        if f.kind=="shifting pit"{excluded.extend(std::iter::once(f.anchor).chain(neighbors(f.anchor)));}
    }
    let mut doors=Cells::new();
    for p in candidates {
        if neighbors(p).into_iter().any(|q|doors.contains(&q)){continue;}
        if m.floor.mouths.get(&p)
            .is_some_and(|&inside|framed_door(p,inside,|q|stairs.tile_at(q),&excluded)) {
            doors.insert(p);
        }
    }
    doors
}

fn place_stairs(lighting:Lighting,anchor:Option<Point>,reserved:&Cells,door_candidates:Option<Cells>)->Option<Stairs>{
    let z=&lighting.lakes;
    let f=&z.terrain.floor;
    let anchor=anchor.unwrap_or(f.rooms[0].center);
    let waterfall:Cells=z.terrain.waterfalls.iter().flat_map(|(_,trace)|trace.iter().copied()).collect();
    let river_caps:Cells=z.terrain.features.iter().flat_map(|f|f.river_caps.iter().copied()).collect();
    let trap_sites:Cells=z.terrain.features.iter().filter(|f|f.trap_lever.is_some())
        .flat_map(|f|f.tiles.keys().copied().chain(f.trap_lever)).collect();
    let obsidian:Cells=z.terrain.features.iter().flat_map(|f|f.obsidian.iter().copied()).collect();
    let options:Vec<_>=candidates(z).into_iter().filter(|n|n.sides.iter().copied()
        .chain([n.middle,n.approach]).all(|p|!reserved.contains(&p)&&!waterfall.contains(&p)&&!trap_sites.contains(&p)&&!obsidian.contains(&p)&&!(p==n.middle&&river_caps.contains(&p)))).collect();
    let up=options.iter().min_by_key(|s|(l1(anchor,s.middle),s.middle.1,s.middle.0,s.approach))?.clone();
    let mut stairs_reserved:Cells=up.sides.into_iter().chain([up.middle]).collect();
    let down=if f.depth<40 {
        let other:Vec<_>=options.iter().filter(|p|p.part!=up.part&&p.sides.iter().copied().chain([p.middle])
            .all(|v|!stairs_reserved.contains(&v))).collect();
        if other.is_empty(){return None;}
        let mut rng=Random::from_str(&format!("{}:{}:down-stair",f.seed,f.depth));
        let n=other[rng.below(other.len())].clone();
        stairs_reserved.extend(n.sides.into_iter().chain([n.middle]));
        Some(n)
    }else{None};
    let positions=[Some(&up),down.as_ref()];
    let mut fixtures:Vec<_>=lighting.fixtures.iter().filter(|t|!stairs_reserved.contains(&t.at)).cloned().collect();
    let mut tiles=z.tiles.clone();
    for (id,n) in positions.into_iter().enumerate().filter_map(|(i,n)|n.map(|n|(i,n))){
        tiles.insert(n.middle,if id==0{"up"}else{"down"});
        let subject=Subject{kind:"stair",id,tiles:Cells::from([n.middle])};
        for p in n.sides{
            fixtures.push(Torch{at:p,facing:n.middle,subject:subject.clone(),previous_light:lighting.light[pos(p)],
                power:TORCH_POWER,falloff:TORCH_FALLOFF});
        }
    }
    let doors=z.doors.clone();
    let mut out=Stairs{lighting,up,down,anchor,tiles,doors,fixtures,light:[0.;N],lava_light:[0.;N],reserved:reserved.clone()};
    if let Some(candidates)=door_candidates{
        // Loot, guarding Sphinxes and horde visibility all consume this final
        // set; nothing in terrain generation has treated these as closed doors.
        out.doors=final_doors(&out,candidates);
    }
    let mut light=[0.;N];
    out.lava_light=lava_glow(&out,&mut light);
    for fixture in &out.fixtures{add_light(&out,fixture,&mut light);}
    out.light=light;
    Some(out)
}

/// A caller can reject a stair attempt for objective placement and roll the
/// next deterministic candidate without restarting the stair-layout stream.
#[cfg(test)]
pub(super) fn generate(
    seed:&str,depth:u32,anchor:Option<Point>,reserved:&Cells,teeth_disks:bool,
    admit:impl FnMut(&mut Stairs)->bool,
)->Option<(Stairs,usize)>{
    generate_with_everdark(seed,depth,anchor,reserved,teeth_disks,false,false,false,false,admit)
}

pub(super) fn generate_with_everdark(
    seed:&str,depth:u32,anchor:Option<Point>,reserved:&Cells,teeth_disks:bool,everdark:bool,waterfall_slots:bool,plant_groves:bool,blizzards:bool,
    admit:impl FnMut(&mut Stairs)->bool,
)->Option<(Stairs,usize)>{
    generate_with_shifting(seed,depth,anchor,reserved,teeth_disks,everdark,waterfall_slots,plant_groves,blizzards,false,admit)
}
pub(super) fn generate_with_shifting(
    seed:&str,depth:u32,anchor:Option<Point>,reserved:&Cells,teeth_disks:bool,everdark:bool,waterfall_slots:bool,plant_groves:bool,blizzards:bool,shifting_pits:bool,
    admit:impl FnMut(&mut Stairs)->bool,
)->Option<(Stairs,usize)>{
    generate_with_puddles(seed,depth,anchor,reserved,teeth_disks,everdark,waterfall_slots,plant_groves,blizzards,shifting_pits,false,false,false,false,false,false,None,false,false,false,false,false,None,admit)
}
pub(super) fn generate_with_puddles(
    seed:&str,depth:u32,anchor:Option<Point>,reserved:&Cells,teeth_disks:bool,everdark:bool,waterfall_slots:bool,plant_groves:bool,blizzards:bool,shifting_pits:bool,puddles:bool,outposts:bool,corn_outposts:bool,pale_outposts:bool,bee_outposts:bool,caged_monsters:bool,coven_from:Option<u32>,tongue_slides:bool,trap_doors:bool,cleansing:bool,obsidian:bool,pollen:bool,feature_counts:Option<&std::collections::BTreeMap<String,u32>>,
    mut admit:impl FnMut(&mut Stairs)->bool,
)->Option<(Stairs,usize)>{
    let mut roll=Random::from_str(&format!("{seed}:{depth}:stair-layout"));
    for attempt in 0..20{
        let seed=1+roll.below((1<<30)-1) as u64;
        let draft=biomes::build(seed,depth,None).and_then(|f|if everdark {
            // All new native starts use the new terrain pipeline; historical
            // seeds keep their exact room-feature-before-lake layout.
            features::bare(f).and_then(|t|lakes::install_before_doors(t,true,shifting_pits))
                .and_then(|z|lakes::finish_features_with_puddles(z,teeth_disks,waterfall_slots,plant_groves,blizzards,shifting_pits,puddles,outposts,corn_outposts,pale_outposts,bee_outposts,caged_monsters,coven_from,tongue_slides,trap_doors,cleansing,obsidian,pollen,feature_counts))
        } else {
            features::decorate_with_everdark(f,teeth_disks,false).and_then(|t|lakes::install_current(t,false))
        });
        let Some(mut m)=draft else{continue;};
        // Older saved seeds intentionally retain the legacy door timing.
        let door_candidates=shifting_pits.then(||std::mem::take(&mut m.doors));
        if let Some(mut stairs)=place_stairs(lighting(m),anchor,reserved,door_candidates){
            if admit(&mut stairs){return Some((stairs,attempt));}
        }
    }
    None
}

#[test]
fn matches_shipped_stair_lighting_objectives_and_sphinx(){
    use super::objectives;
    fn hash(data:&impl serde::Serialize)->u64 {
        serde_json::to_vec(data).unwrap().into_iter().fold(0xcbf2_9ce4_8422_2325,
            |h,b| (h^u64::from(b)).wrapping_mul(0x0100_0000_01b3))
    }
    fn niche(n:&Niche)->(Point,[Point;2],Point,usize){(n.middle,n.sides,n.approach,n.part)}
    let rounded=|v:f64|(v*1_000_000_000.).round_ties_even() as u64;
    for (seed,depth,anchor,first,expected) in [
        ("4",1,None,None,0x3353a3f7625db18e),
        ("62",20,None,None,0x1e9bd481d9342080),
        ("62",30,None,None,0xf6a7001af710008f),
        ("62",40,None,None,0xefe824f3933ca8de),
        ("0-1-2:4",1,None,None,0x5f49a23e0be253d9),
        ("62",11,Some((78, 19)),None,0xbac0553f105e9943),
        ("90",12,Some((4, 8)),None,0x33332f40809eb63b),
        ("64",16,None,None,0x8a3511b3a09b912e),
        ("90",17,None,Some(16),0x0f8747013e6d5b23),
        ("4",18,None,None,0x56c426d3fe7838ed),
        ("anchors",26,Some((7, 11)),Some(21),0x5d2be124c53d1d62),
        ("4",25,None,None,0x9e50f757df6de76a),
        ("4",38,None,None,0xd43881ddae3eaeb8),
    ] {
        let mut initial=None;
        let (s,attempt)=generate(seed,depth,anchor,&Cells::new(),false,|s| match objectives::primary(s){
            Ok(v)=>{initial=v;true}, Err(())=>false
        }).unwrap();
        let objective=objectives::finalize(&s,initial).unwrap();
        let extra:Cells=objective.iter().flat_map(|o|[Some(o.at),o.effigy]).flatten().collect();
        let (sphinx,history)=objectives::sphinx(&s,seed,first,&extra);
        let objective=objective.map(|o|(o.kind,o.at,o.room,o.part,o.effigy));
        let sphinx=sphinx.map(|z|(z.biome,z.room,z.door,z.ring_at,z.ring_stat,z.normal_ring_tier,z.ring_tier,z.ring_bonus));
        let fixtures:Vec<_>=s.fixtures.iter().map(|f|(f.at,f.facing,f.subject.kind,f.subject.id,rounded(f.previous_light))).collect();
        let live:Vec<_>=s.light.iter().copied().map(rounded).collect();
        let lava:Vec<_>=s.lava_light.iter().copied().map(rounded).collect();
        assert_eq!(hash(&(attempt,s.terrain().floor.seed,niche(&s.up),s.down.as_ref().map(niche),s.anchor,
            s.tiles.iter().collect::<Vec<_>>(),&s.doors,fixtures,live,lava,objective,sphinx,history)),
            expected,"stairs for {seed} at depth {depth}");
    }
}

#[test]
fn final_door_requires_dry_opposed_approaches_and_two_stone_frames(){
    let door=(20,10);
    let room=(19,10);
    let hall=(21,10);
    let sides=[(20,9),(20,11)];
    let ordinary=BTreeMap::from([(door,"chiseled stone"),(room,"chiseled stone"),(hall,"rocky earth")]);
    let query=|p|ordinary.get(&p).copied().unwrap_or("wall");
    assert!(framed_door(door,room,query,&Cells::new()));
    assert!(framed_door(door,hall,query,&Cells::new()));
    for (p,tile) in [
        (door,"speed-up"),
        (room,"up"),
        (hall,"shallow water"),
        (hall,"wall"),
        (hall,"portal"),
        (sides[0],"chiseled stone"),
        (sides[1],"tree"),
    ] {
        assert!(!framed_door(door,room,|q|if q==p{tile}else{query(q)},&Cells::new()),
            "{tile} at {p:?} must veto the door");
    }
    assert!(!framed_door(door,room,query,&Cells::from([hall])));
}

#[test]
fn final_door_native_stairs_admits_only_surviving_finished_mouths(){
    let mut admitted=0;
    for (seed,depth) in [("4",1),("62",20),("62",30),("90",39)] {
        let (s,_)=generate_with_shifting(seed,depth,None,&Cells::new(),true,true,true,true,true,true,|_|true)
            .expect("generate current floor through stairs");
        let f=&s.terrain().floor;
        // Neither lighting's preparation nor the stair candidate scan used
        // installed doors. The downstream consumers see only final doors.
        assert!(s.lighting.lakes.doors.is_empty());
        for &(x,y) in &s.doors{
            admitted+=1;
            let p=(x,y);
            assert!(f.doors.contains(&p),"legacy no-door biome mask remains authoritative");
            assert!(!s.terrain().removed_doors.contains(&p),"speed-up removes the doorway");
            let room=f.mouths[&p];
            let (dx,dy)=(room.0-x,room.1-y);
            let outside=(x-dx,y-dy);
            let approach=[p,room,outside];
            assert!(approach.into_iter().all(|q|inside(q)&&!s.lighting.lakes.overlay.contains_key(&q)
                &&!s.terrain().actors.contains_key(&q)
                &&!s.terrain().waterfalls.iter().any(|(_,trace)|trace.contains(&q))));
            assert!(approach.into_iter().all(|q|q!=s.up.approach&&q!=s.up.middle
                &&s.down.as_ref().is_none_or(|d|q!=d.approach&&q!=d.middle)));
            assert!(framed_door(p,room,|q|s.tile_at(q),&Cells::new()));
            assert!(s.opaque(p));
            assert!(neighbors(p).into_iter().all(|q|!s.doors.contains(&q)));
        }
    }
    assert!(admitted>0,"sample must exercise actual doors");
}

#[test]
fn puddles_in_the_native_entry_use_shallows_and_scripted_eels() {
    let mut biomes=std::collections::BTreeSet::new();
    let mut has_eel=false;
    let mut empty=false;
    for (depth,limit) in [(3,18),(9,14),(12,14),(16,14)] {
        for i in 0..limit {
            let seed=format!("puddle-entry-{depth}-{i}");
            let Some((s,_))=generate_with_puddles(&seed,depth,None,&Cells::new(),true,true,true,true,true,true,true,false,false,false,false,false,None,false,false,false,false,false,None,|_|true) else {continue};
            let terrain=s.terrain();
            for f in terrain.features.iter().filter(|f|f.kind=="puddle") {
                let biome=terrain.floor.biomes[terrain.floor.rooms[f.rooms[0]].part];
                assert!(matches!(biome,1|6|9));
                biomes.insert(biome);
                assert!(matches!(f.tiles.len(),13|29));
                assert!(f.tiles.keys().all(|&p|s.tile_at(p)=="shallow water" && !s.doors.contains(&p)));
                assert!(!f.tiles.contains_key(&s.up.approach));
                assert!(s.down.as_ref().is_none_or(|d|!f.tiles.contains_key(&d.approach)));
                match f.actor {
                    Some("eel")=>{assert_eq!(terrain.actors.get(&f.anchor),Some(&"eel"));has_eel=true;},
                    None=>{assert!(!terrain.actors.contains_key(&f.anchor));empty=true;},
                    _=>panic!("unexpected puddle actor")
                }
            }
            if biomes.len()==3 && has_eel && empty {return;}
        }
    }
    panic!("missing coverage: {biomes:?}, eel={has_eel}, empty={empty}");
}
