//! The stable native scripted-object placement rules.
use super::{biomes::biome_id, geometry::{Cells,N,Point,l1,neighbors,pos},
    loot::{self,Cell,Graph,Tile}, rng::Random, stairs::{Ground,Stairs,point}};
use std::collections::{BTreeSet,VecDeque};

#[derive(Debug,Clone,PartialEq,Eq,serde::Serialize)]
pub(super) struct Objective{
    pub kind:&'static str,
    pub at:Point,
    pub room:usize,
    pub part:usize,
    pub effigy:Option<Point>,
}
#[derive(Debug,Clone,serde::Serialize)]
pub(super) struct Sphinx{
    pub biome:&'static str,
    pub room:usize,
    pub door:Point,
    pub ring_at:Point,
    pub ring_stat:&'static str,
    pub normal_ring_tier:u32,
    pub ring_tier:u32,
    pub ring_bonus:u32,
    pub kind:&'static str,
    pub offense:f64,
    pub accuracy:f64,
    pub melee_damage:f64,
}

pub(super) fn graph_for(stairs:&Stairs,extra:&Cells)->Graph{
    graph_with_waterfalls(stairs,extra,&BTreeSet::new())
}
pub(super) fn graph_with_waterfalls(stairs:&Stairs,extra:&Cells,waterfall_rooms:&BTreeSet<usize>)->Graph{
    let m=stairs.terrain();
    let occupied:Cells=stairs.fixtures.iter().map(|t|t.at).chain(m.actors.keys().copied())
        .chain(stairs.reserved.iter().copied()).chain(extra.iter().copied()).collect();
    let cool:BTreeSet<_>=m.blank.iter().copied().chain(m.features.iter().flat_map(|f|f.rooms.iter().copied())).chain(waterfall_rooms.iter().copied()).collect();
    let cells:[Cell;N]=std::array::from_fn(|i|{
        let p=point(i);
        Cell{tile:Tile::from_material(stairs.tile_at(p)),door:stairs.doors.contains(&p),occupied:occupied.contains(&p),
            hallway:m.floor.owners.contains_key(&p),cool_room:m.floor.routes.owner.get(&p).filter(|i|cool.contains(i)).copied()}
    });
    Graph::new(&cells,pos(stairs.up.middle),pos(stairs.up.approach))
}

fn transition_marks(stairs:&Stairs)->Cells{
    [Some(&stairs.up),stairs.down.as_ref()].into_iter().flatten()
        .flat_map(|n|[n.approach,n.middle]).collect()
}

/// Floors 20 and 30 choose an objective before accepting the stair layout;
/// the end portal and Pearl's effigy can reject the entire outer attempt.
pub(super) fn primary(stairs:&Stairs)->Result<Option<Objective>,()>{
    let f=&stairs.terrain().floor;
    let kind=match f.depth{20=>"flesh-administrator",30=>"pearl-of-the-flesh",_=>return Ok(None)};
    if biome_id(f.biomes[0])!="apollyonic"{return Err(());}
    let graph=graph_for(stairs,&Cells::new());
    let reachable=graph.search(graph.up);
    let reserved=transition_marks(stairs);
    let mut best=None;
    for (i,r) in f.rooms.iter().enumerate().filter(|(_,r)|r.part==0){
        let free:Vec<_>=r.tiles.iter().copied().filter(|&p|!reserved.contains(&p)&&graph.eligible.binary_search(&pos(p)).is_ok()
            &&reachable[pos(p)].is_some_and(|q|q.steps>0)&&stairs.tile_at(p)=="otherworldly stone").collect();
        if let Some(p)=free.iter().copied().min_by_key(|&p|(l1(p,r.center),p)){
            let key=(free.len(),reachable[pos(p)].unwrap().steps,std::cmp::Reverse(i),p);
            if best.is_none_or(|a|key>a){best=Some(key);}
        }
    }
    let (_,_,std::cmp::Reverse(room),at)=best.ok_or(())?;
    Ok(Some(Objective{kind,at,room,part:0,effigy:None}))
}

pub(super) fn finalize(stairs:&Stairs,existing:Option<Objective>)->Result<Option<Objective>,()>{
    let f=&stairs.terrain().floor;
    if f.depth==40{
        let graph=graph_for(stairs,&Cells::new());
        let reachable=graph.search(graph.up);
        let mut best=None;
        for (i,r) in f.rooms.iter().enumerate(){
            for &p in &r.tiles{
                if p!=stairs.up.approach&&graph.eligible.binary_search(&pos(p)).is_ok()&&stairs.tile_at(p)=="otherworldly stone"{
                    let Some(q)=reachable[pos(p)].filter(|q|q.steps>0)else{continue;};
                    let key=(q.steps,std::cmp::Reverse(l1(p,r.center)),std::cmp::Reverse(i),p);
                    if best.is_none_or(|a|key>a){best=Some(key);}
                }
            }
        }
        let (_,_,std::cmp::Reverse(room),at)=best.ok_or(())?;
        return Ok(Some(Objective{kind:"portal-to-apollyon",at,room,part:f.rooms[room].part,effigy:None}));
    }
    let Some(mut obj)=existing else{return Ok(None);};
    if f.depth==30{
        let room=&f.rooms[obj.room];
        let mut exclude=transition_marks(stairs);
        exclude.extend(stairs.reserved.iter().copied().chain([obj.at]));
        obj.effigy=Some(neighbors(obj.at).into_iter().filter(|&p|room.tiles.contains(&p)&&!exclude.contains(&p)&&
            stairs.tile_at(p)=="otherworldly stone").min_by_key(|&p|(l1(p,room.center),pos(p))).ok_or(())?);
    }
    Ok(Some(obj))
}

fn flood(edges:&[BTreeSet<usize>],start:usize,blocked:Option<usize>)->[bool;N]{
    let mut visited=[false;N];
    if blocked==Some(start){return visited;}
    let mut q=VecDeque::from([start]);
    visited[start]=true;
    while let Some(i)=q.pop_front(){
        for &j in &edges[i]{
            if !visited[j]&&Some(j)!=blocked{visited[j]=true;q.push_back(j);}
        }
    }
    visited
}

type Guarded=(&'static str,usize,Point,Point);
fn guarded(stairs:&Stairs,extra:&Cells)->Vec<Guarded>{
    let m=stairs.terrain();
    let f=&m.floor;
    if f.depth<16{return vec![];}
    let graph=graph_for(stairs,extra);
    let mut edges:Vec<BTreeSet<_>>=graph.edges.iter().map(|n|n.iter().copied().collect()).collect();
    for feature in &m.features{
        for (&a,&b) in &feature.destinations{
            let (i,j)=(pos(a),pos(b));
            if !edges[i].is_empty()&&!edges[j].is_empty(){edges[i].insert(j);edges[j].insert(i);}
        }
    }
    let start=graph.up;
    let baseline=flood(&edges,start,None);
    let occupied:Cells=extra.iter().copied().chain(stairs.reserved.iter().copied()).chain(m.actors.keys().copied())
        .chain(stairs.fixtures.iter().map(|t|t.at)).collect();
    let transitions=transition_marks(stairs);
    let mut choices=vec![];
    for &door in &stairs.doors{
        let Some(&inside)=f.mouths.get(&door)else{continue;};
        let Some(&i)=f.routes.owner.get(&inside)else{continue;};
        if occupied.contains(&door)||transitions.contains(&door){continue;}
        let room=&f.rooms[i];
        let biome=biome_id(f.biomes[room.part]);
        if !matches!(biome,"dungeon"|"rlyeh"|"hell"|"apollyonic"){continue;}
        let k=pos(door);
        if !baseline[k]||!baseline[pos(inside)]{continue;}
        let outside=flood(&edges,start,Some(k));
        let cut=|j:usize|baseline[j]&&!outside[j]&&j!=k;
        if !cut(pos(inside))||room.tiles.iter().any(|&p|outside[pos(p)])||
            transitions.iter().chain(&occupied).any(|&p|cut(pos(p))){continue;}
        let eligible:Vec<_>=room.tiles.iter().copied().filter(|&p|cut(pos(p))&&!occupied.contains(&p)&&
            Tile::from_material(stairs.tile_at(p))==Tile::Ground&&l1(p,door)>1).collect();
        if eligible.is_empty(){continue;}
        let mut d=[-1;N];
        d[k]=0;
        let mut q=VecDeque::from([k]);
        while let Some(a)=q.pop_front(){
            for &b in &edges[a]{
                if d[b]<0&&cut(b){d[b]=d[a]+1;q.push_back(b);}
            }
        }
        if let Some(reward)=eligible.into_iter().filter(|&p|d[pos(p)]>=0).max_by_key(|&p|(d[pos(p)],l1(p,door),p)){
            choices.push((biome,i,door,reward));
        }
    }
    choices
}

/// O(D*(V+E)) connectivity probes for D doors of the finalized floor.
pub(super) fn sphinx(stairs:&Stairs,seed:&str,first:Option<u32>,extra:&Cells)->(Option<Sphinx>,Option<u32>){
    let depth=stairs.terrain().floor.depth;
    let options=guarded(stairs,extra);
    if options.is_empty(){return (None,first);}
    if first.is_some_and(|d|d<depth)&&Random::from_str(&format!("{seed}:{depth}:sphinx-arrival")).below(4)!=0{
        return (None,first);
    }
    let mut rng=Random::from_str(&format!("{seed}:{depth}:sphinx-room-and-ring"));
    let (biome,room,door,ring_at)=options[rng.below(options.len())];
    let stat=rng.below(loot::STATS.len());
    let ring_stat=loot::STATS[stat];
    let normal_ring_tier=loot::stat_ring_tier(depth,&mut rng);
    let ring_tier=normal_ring_tier+1;
    let ring_bonus=[6,5,6,32,2,30][stat]*ring_tier;
    (Some(Sphinx{biome,room,door,ring_at,ring_stat,normal_ring_tier,ring_tier,ring_bonus,kind:"sphinx",
        offense:481.,accuracy:143.,melee_damage:245.5}),Some(first.map_or(depth,|d|d.min(depth))))
}
