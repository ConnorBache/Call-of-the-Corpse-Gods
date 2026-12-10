//! Cosmetic, orthogonal waterfalls over final room terrain; does not repaint or
//! claim any tile for simulation. One wall source per qualifying room.
use super::{biomes::Floor,geometry::{Cells,Point,inside,neighbors},lakes,stairs::{self,Ground,Stairs}};
use std::collections::{BTreeMap,BTreeSet,VecDeque};

/// Stable cardinal order also defines the saved four edge bits.
const EDGES:[Point;4]=[(0,-1),(1,0),(0,1),(-1,0)];

fn path(room:&Cells,tile:impl Fn(Point)->&'static str, reserved:&Cells)->Option<Vec<Point>>{
    let mut unvisited:Cells=room.iter().copied().filter(|&p|tile(p)=="chasm").collect();
    let mut qualifying=Cells::new();
    while let Some(seed)=unvisited.pop_first(){
        let mut region=vec![seed];
        let mut at=0;
        while at<region.len(){
            let p=region[at];at+=1;
            for n in neighbors(p){
                if unvisited.remove(&n){region.push(n);}
            }
        }
        if region.len()>=5{qualifying.extend(region);}
    }
    // Multi-source breadth-first search: the first available wall is a
    // shortest route from a qualifying chasm. Equal routes are deterministic.
    let mut toward:BTreeMap<_,_>=qualifying.iter().map(|&p|(p,None)).collect();
    let mut q:VecDeque<_>=qualifying.into_iter().filter(|p|!reserved.contains(p)).collect();
    while let Some(p)=q.pop_front(){
        for n in neighbors(p).into_iter().filter(|&v|inside(v)&&!reserved.contains(&v)){
            if tile(n)=="wall"{
                let mut trace=vec![n,p];
                let mut t=p;
                while let Some(prev)=toward[&t] {trace.push(prev);t=prev;}
                return Some(trace);
            }
            if room.contains(&n)&&stairs::approach(tile(n))&&!toward.contains_key(&n) {
                toward.insert(n,Some(p));
                q.push_back(n);
            }
        }
    }
    None
}
fn direction(a:Point,b:Point)->u8{
    EDGES.iter().position(|&q|q==(b.0-a.0,b.1-a.1)).unwrap() as u8
}
fn encode(path:&[Point])->impl Iterator<Item=(Point,u8)>+'_{
    path.iter().enumerate().map(|(i,&p)|{
        let incoming=if i>0{1<<direction(p,path[i-1])}else{0};
        let outgoing=path.get(i+1).map(|&q|{let d=direction(p,q);(1<<d)|(d<<4)}).unwrap_or(0);
        let role=if i==0{crate::rooms_first::WATERFALL_SOURCE}else if i+1==path.len(){crate::rooms_first::WATERFALL_DROP}else{0};
        (p,incoming|outgoing|role)
    })
}

pub(super) fn before_features(floor:&Floor,tile:impl Fn(Point)->&'static str,reserved:&Cells)->Vec<(usize,Vec<Point>)>{
    let mut reserved=reserved.clone();
    let mut plans=Vec::new();
    for (i,room) in floor.rooms.iter().enumerate(){
        if !lakes::lake_options(floor.biomes[room.part],true).contains(&"chasm"){continue;}
        if let Some(trace)=path(&room.tiles,&tile,&reserved){
            reserved.extend(trace.iter().copied());
            plans.push((i,trace));
        }
    }
    plans
}

pub(super) fn plan(stairs:&Stairs,occupied:&Cells,count_slots:bool)->(Vec<(Point,u8)>,BTreeSet<usize>) {
    let floor=&stairs.terrain().floor;
    let mut reserved:Cells=occupied.iter().chain(&stairs.doors).chain(&stairs.reserved).copied()
        .chain(stairs.fixtures.iter().map(|t|t.at))
        .chain(stairs.terrain().actors.keys().copied())
        .chain(stairs.terrain().features.iter().filter_map(|f|f.vent.as_ref().and_then(|v|v.face)))
        .collect();
    let mut marks=Vec::new();
    let mut rooms=BTreeSet::new();
    if count_slots {
        for (i,trace) in &stairs.terrain().waterfalls {
            marks.extend(encode(trace));
            reserved.extend(trace.iter().copied());
            rooms.insert(*i);
        }
    }
    for (i,room) in floor.rooms.iter().enumerate() {
        if rooms.contains(&i)||count_slots&&stairs.terrain().features.iter()
            .any(|f|f.kind!="chasm"&&f.rooms.contains(&i)){continue;}
        if !lakes::lake_options(floor.biomes[room.part],true).contains(&"chasm"){continue;}
        if let Some(trace)=path(&room.tiles,|p|stairs.tile_at(p),&reserved){
            marks.extend(encode(&trace));
            reserved.extend(trace);
            rooms.insert(i);
        }
    }
    (marks,rooms)
}

#[test]
fn waterfall_needs_five_contiguous_chasm_tiles_and_chooses_shortest_wall_path(){
    let room:Cells=(7..14).flat_map(|x|(7..12).map(move|y|(x,y))).collect();
    let mut chasm=Cells::from([(10,9),(11,9),(12,9),(12,10),(9,7)]);
    let tile=|p,area:&Cells| if area.contains(&p){"chasm"}else if room.contains(&p){"rocky earth"}else{"wall"};
    assert!(path(&room,|p|tile(p,&chasm),&Cells::new()).is_none(),"five separated tiles are not a cluster");
    chasm.insert((13,10));
    let path=path(&room,|p|tile(p,&chasm),&Cells::new()).unwrap();
    assert_eq!(path,[(14,10),(13,10)]);
    let marks:Vec<_>=encode(&path).collect();
    assert_eq!(marks[0].1&crate::rooms_first::WATERFALL_SOURCE,crate::rooms_first::WATERFALL_SOURCE);
    assert_eq!(marks[1].1&crate::rooms_first::WATERFALL_DROP,crate::rooms_first::WATERFALL_DROP);
}

#[test]
fn waterfall_exists_in_actual_new_floors_without_changes_to_tiles(){
    let mut count=0;
    for depth in [7,12,17,22,26,33,37,40]{
        let prepared=super::wire::prepare_with_everdark("waterfall-test","waterfall-test",depth,None,None,&[],true,true).unwrap();
        for &(p,mark) in &prepared.waterfalls{
            if mark&crate::rooms_first::WATERFALL_SOURCE!=0{assert_eq!(prepared.stairs.tile_at(p),"wall");}
            else if mark&crate::rooms_first::WATERFALL_DROP!=0{assert_eq!(prepared.stairs.tile_at(p),"chasm");count+=1;}
            else {assert!(stairs::approach(prepared.stairs.tile_at(p)));}
        }
    }
    assert!(count>0,"expected a waterfall in the actual floor generator");
}

#[test]
fn waterfall_takes_the_regular_feature_slot() {
    let mut checked=0;
    for seed in ["waterfall-test","waterfall-slots","62"] {
        for depth in [7,12,17,22,26,33,37,40]{
            let prepared=super::wire::prepare_with_terrain_options(seed,seed,depth,None,None,&[],true,true,true).unwrap();
            let terrain=prepared.stairs.terrain();
            for (room,path) in &terrain.waterfalls {
                assert!(!terrain.features.iter().any(|f|f.rooms.contains(room)),
                    "a pre-existing waterfall must spend this room's ordinary feature slot");
                assert!(prepared.waterfalls.iter().any(|&(p,_)|p==path[0]));
                assert_eq!(prepared.stairs.tile_at(path[0]),"wall");
                assert_eq!(prepared.stairs.tile_at(*path.last().unwrap()),"chasm");
                checked+=1;
            }
        }
    }
    assert!(checked>0);
}
