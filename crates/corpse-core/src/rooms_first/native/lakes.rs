//! Native lake blobs, placement constraints, and map-scale currents.
use super::{biomes::{is_substrate, substrate},features::Terrain,
    geometry::{Cells,H,N,Point,W,inner,interior,neighbors,pos},rng::{Pcg64,Random}};
use std::collections::{BTreeMap,BTreeSet};
use std::f64::consts::{FRAC_PI_4,TAU};

const LIQUIDS:[&[&str];14]=[
    &[],&["water","chasm","lava"],&["water","acid","chasm"],&["water"],&["water"],
    &["water"],&["chasm"],&["honey"],&[],&["chasm","ice"],
    &["brimstone","lava","hellfire","chasm"],&["acid"],&[],&["hellfire","lava","chasm","acid"],
];
pub(super) fn lake_options(biome:usize, new_layout:bool)->&'static [&'static str] {
    if new_layout {
        match biome {
            2 => return &["water","acid","chasm","teeth"], // Early Flesh
            11 => return &["acid","teeth"], // Belly of the Beast
            _ => {}
        }
    }
    LIQUIDS[biome]
}
const STEP8:[Point;8]=[(1,0),(1,1),(0,1),(-1,1),(-1,0),(-1,-1),(0,-1),(1,-1)];
pub(super) fn blocked(t:&str)->bool{
    matches!(t,"wall"|"tree"|"chasm"|"lava"|"hellfire"|"acid"|"hellfire river"|"acid river"|"mouth"|"grate"|"wall vent"|"cleansing brazier")
}

fn point(i:usize)->Point {((i%W as usize) as i16,(i/W as usize) as i16)}
#[derive(Clone,Debug,PartialEq,Eq)]
pub(super) struct Blob{w:usize,h:usize,cells:Vec<Point>}
impl Blob{
    fn center(&self)->Point {
        let (sx,sy)=self.cells.iter().fold((0usize,0usize),|(x,y),p|(x+p.0 as usize,y+p.1 as usize));
        let n=self.cells.len();
        (((2*sx+n)/(2*n)) as i16,((2*sy+n)/(2*n)) as i16)
    }
    fn deep(&self)->Cells{
        let cells:Cells=self.cells.iter().copied().collect();
        // Padding outside the blob is water's distance-zero shore. Keep
        // only cells with both of their first two orthogonal rings intact.
        let d2:Cells=cells.iter().copied().filter(|&p|neighbors(p).iter().all(|v|cells.contains(v))).collect();
        d2.iter().copied().filter(|&p|neighbors(p).iter().all(|v|d2.contains(v))).collect()
    }
}

pub(super) fn labels(alive:&[bool],w:usize,h:usize)->(Vec<usize>,Vec<Vec<usize>>) {
    let mut label=vec![0;alive.len()];
    let mut bodies=vec![];
    for i in 0..alive.len() {
        if !alive[i]||label[i]!=0 {continue;}
        let id=bodies.len()+1;
        let mut members=vec![i];
        label[i]=id;
        let mut k=0;
        while k<members.len(){
            let p=members[k];k+=1;
            let (x,y)=(p%w,p/w);
            for (a,b) in [(x.wrapping_sub(1),y),(x+1,y),(x,y.wrapping_sub(1)),(x,y+1)] {
                if a<w&&b<h{
                    let j=b*w+a;
                    if alive[j]&&label[j]==0{label[j]=id;members.push(j);}
                }
            }
        }
        bodies.push(members);
    }
    (label,bodies)
}

fn candidates(allowed:&[bool],w:usize,h:usize,rng:&mut Pcg64)->Vec<Blob>{
    let mut unique=vec![];
    for i in 0..10usize{
        let (cap_w,cap_h)=(30-2*i.min(5),15-i.min(5));
        for _ in 0..20 {
            let mut live:Vec<_>=allowed.iter().map(|&a|{let hit=rng.random()<0.55;a&&hit}).collect();
            let mut next=vec![false;live.len()];
            for _ in 0..5 {
                for c in 0..next.len() {
                    let (x,y)=(c%w,c/w);
                    let mut k=0;
                    for dy in -1..=1i16{
                        for dx in -1..=1i16{
                            if dx==0&&dy==0{continue;}
                            let (a,b)=(x as i16+dx,y as i16+dy);
                            if a>=0&&b>=0&&(a as usize)<w&&(b as usize)<h&&live[b as usize*w+a as usize]{k+=1;}
                        }
                    }
                    next[c]=allowed[c]&&(k>=5||(k==4&&live[c]));
                }
                std::mem::swap(&mut live,&mut next);
            }
            let (_,bodies)=labels(&live,w,h);
            let mut best=None::<(Vec<usize>,usize,usize,usize,usize)>;
            for body in bodies {
                let xmin=body.iter().map(|i|i%w).min().unwrap();
                let xmax=body.iter().map(|i|i%w).max().unwrap();
                let ymin=body.iter().map(|i|i/w).min().unwrap();
                let ymax=body.iter().map(|i|i/w).max().unwrap();
                let (bw,bh)=(xmax+1-xmin,ymax+1-ymin);
                if (5..cap_w).contains(&bw)&&(5..cap_h).contains(&bh)&&best.as_ref().is_none_or(|a|body.len()>a.0.len()){
                    best=Some((body,xmin,ymin,bw,bh));
                }
            }
            if let Some((mut body,xmin,ymin,w2,h2))=best{
                body.sort_unstable();
                let blob=Blob{w:w2,h:h2,cells:body.into_iter().map(|i|((i%w-xmin)as i16,(i/w-ymin)as i16)).collect()};
                if !unique.contains(&blob){unique.push(blob);}
                break;
            }
        }
    }
    unique.sort_by_key(|b|std::cmp::Reverse(b.cells.len()));
    unique
}

/// Sample the same lake automaton in a bounded buffer; placement later clips
/// the blob to currently open tundra. The caller caches masks per floor.
pub(super) fn blizzard_shapes(seed:u64,depth:u32)->Vec<Blob>{
    let mut rng=Random::from_str(&format!("{seed}:{depth}:blizzard-shape"));
    candidates(&[true;24*16],24,16,&mut Pcg64::new(rng.bits(64)))
}
pub(super) fn blizzard_patch(blobs:&[Blob],allowed:&Cells,center:Point)->Option<Cells>{
    let open:[bool;N]=std::array::from_fn(|i|allowed.contains(&point(i)));
    let mut best=Cells::new();
    for blob in blobs {
        let (cx,cy)=blob.center();
        // Try the center first, then shift the weather system up to two
        // squares in either direction to find a connected open footprint.
        for (dx,dy) in [(0,0),(1,0),(-1,0),(0,1),(0,-1),(2,0),(-2,0),(0,2),(0,-2)] {
            let origin=((center.0-cx+dx).clamp(1,W-1-blob.w as i16),
                (center.1-cy+dy).clamp(1,H-1-blob.h as i16));
            if let Some(cells)=overlap(blob,origin,&open) {
                if cells.len()>best.len(){best=cells;}
            }
        }
    }
    (!best.is_empty()).then_some(best)
}

fn add(a:Point,b:Point)->Point {(a.0+b.0,a.1+b.1)}
fn overlap(blob:&Blob,origin:Point,open:&[bool;N])->Option<Cells> {
    let mut bits=vec![false;blob.w*blob.h];
    let mut count=0;
    for &p in &blob.cells {
        if open[pos(add(p,origin))] {bits[p.1 as usize*blob.w+p.0 as usize]=true;count+=1;}
    }
    if count<4{return None;}
    let (_,bodies)=labels(&bits,blob.w,blob.h);
    let mut best=vec![];
    for body in bodies{if body.len()>best.len(){best=body;}}
    (best.len()>=4).then(||best.into_iter().map(|i|add(origin,((i%blob.w)as i16,(i/blob.w)as i16))).collect())
}
pub(super) type RoomIds=Vec<BTreeSet<usize>>;
pub(super) fn components(passable:&[bool;N],m:&Terrain)->RoomIds{
    let (labels,_)=labels(passable,W as usize,H as usize);
    m.floor.rooms.iter().map(|r|r.tiles.iter().map(|&p|labels[pos(p)]).filter(|&i|i>0).collect()).collect()
}
fn reach_pairs(ids:&RoomIds)->BTreeSet<(usize,usize)> {
    (0..ids.len()).flat_map(|i|(i..ids.len()).filter(move |&j|!ids[i].is_disjoint(&ids[j])).map(move |j|(i,j))).collect()
}
fn all_reachable(ids:&RoomIds)->bool{
    ids.first().is_some_and(|r|r.iter().any(|id|ids.iter().all(|u|u.contains(id))))
}

#[derive(Clone)]
pub(super) struct Lake{
    pub part:usize,
    pub liquid:&'static str,
    pub tiles:BTreeMap<Point,&'static str>,
    pub origin:Point,
    pub shape:(usize,usize),
    pub open_overlap:Cells,
    pub center:Point,
}
#[derive(Clone)]
struct Spiral{center:(f64,f64),turn:f64,pitch:f64,phase:f64}
impl Spiral{
    fn step(&self,p:Point)->Point{
        let (x,y)=(f64::from(p.0)-self.center.0,f64::from(p.1)-self.center.1);
        let r=x.hypot(y);
        let (dx,dy)=if r==0.{(self.phase.cos(),self.phase.sin())} else {
            let (ux,uy)=(x/r,y/r);
            (self.pitch*ux-self.turn*r*uy,self.pitch*uy+self.turn*r*ux)
        };
        STEP8[(dy.atan2(dx)/FRAC_PI_4).round_ties_even().rem_euclid(8.) as usize]
    }
    fn distance_squared(&self,p:Point)->f64 {
        (f64::from(p.0)-self.center.0).powi(2)+(f64::from(p.1)-self.center.1).powi(2)
    }
}
fn field(seed:u64,depth:u32)->[Spiral;5]{
    let mut rng=Random::from_str(&format!("{seed}:{depth}:spiral-field"));
    let uniform=|rng:&mut Random,a,b|a+(b-a)*rng.random();
    std::array::from_fn(|i|Spiral{
        center:(uniform(&mut rng,(i as f64)*f64::from(W)/5.+3.,((i+1) as f64)*f64::from(W)/5.-3.),
            uniform(&mut rng,6.,f64::from(H)-6.)),
        turn:[-1.,1.][rng.below(2)],
        pitch:uniform(&mut rng,1.5,2.7),
        phase:uniform(&mut rng,0.,TAU),
    })
}

pub(super) struct Lakes{
    pub terrain:Terrain,
    pub lakes:Vec<Lake>,
    pub overlay:BTreeMap<Point,&'static str>,
    pub currents:BTreeMap<Point,Point>,
    pub attempts:BTreeMap<usize,(&'static str,usize,usize)>,
    pub tiles:BTreeMap<Point,&'static str>,
    pub trees:Cells,
    pub doors:Cells,
    pub carved_walls:Cells,
    pub cleared_trees:Cells,
    pub rolls:BTreeMap<usize,bool>,
    pub requested:usize,
    pub attempt_order:Vec<usize>,
    pub opened_diagonals:BTreeMap<Point,&'static str>,
}
impl Lakes{
    pub fn tile_at(&self,p:Point)->&'static str{
        self.tiles.get(&p).copied().unwrap_or(if self.trees.contains(&p){"tree"}else{"wall"})
    }
}

fn crack(a:&[bool;N],p:Point)->bool{
    let nw=a[pos(p)];
    let ne=a[pos(add(p,(1,0)))];
    let sw=a[pos(add(p,(0,1)))];
    let se=a[pos(add(p,(1,1)))];
    nw==se&&ne==sw&&nw!=ne
}
fn open_diagonals(mut opened:[bool;N],tiles:&mut BTreeMap<Point,&'static str>,ground:impl Fn(Point)->&'static str,
    protected:&Cells,frames:&Cells)->Option<BTreeMap<Point,&'static str>>{
    let mut out=BTreeMap::new();
    loop{
        let mut options=Cells::new();
        let mut found=false;
        for y in 0..H-1{
            for x in 0..W-1{
                let p=(x,y);
                if !crack(&opened,p){continue;}
                found=true;
                for q in [p,add(p,(1,0)),add(p,(0,1)),add(p,(1,1))]{
                    if !opened[pos(q)]&&inner(q)&&!protected.contains(&q)
                        &&matches!(tiles.get(&q).copied().unwrap_or("wall"),"wall"|"tree"){options.insert(q);}
                }
            }
        }
        if !found{return Some(out);}
        let score=|p:Point,grid:&[bool;N]|[p,add(p,(-1,0)),add(p,(0,-1)),add(p,(-1,-1))]
            .into_iter().filter(|&q|crack(grid,q)).count() as i8;
        let mut selected=None;
        for p in options{
            let before=score(p,&opened);
            opened[pos(p)]=true;
            let after=score(p,&opened);
            opened[pos(p)]=false;
            let cost=(frames.contains(&p),after-before,p.1,p.0);
            if selected.as_ref().is_none_or(|&(c,_)|cost<c){selected=Some((cost,p));}
        }
        let (_,p)=selected?;
        opened[pos(p)]=true;
        let tile=ground(p);
        out.insert(p,tile);
        tiles.insert(p,tile);
    }
}
fn corner_ground(m:&Terrain,p:Point)->&'static str{
    let source=m.control.source[pos(p)];
    let b=m.floor.biomes[m.control.partition[pos(p)]];
    let base=substrate(b,!m.floor.routes.owner.contains_key(&source)&&m.floor.owners.contains_key(&source));
    let local=m.floor.terrain.get(&source).copied();
    if b==5 {
        match local {Some("sand")=>return "sand",Some("shallow water"|"deep water")=>return "shallow water",_=>()}
    }
    local.filter(|t|is_substrate(t)).unwrap_or(base)
}

/// Lake probes may scan every legal translation of at most ten candidate
/// blobs for each eligible partition. Each check floods a fixed map, i.e.
/// O(B*T*(V + R²*C)) worst case, B candidates, T translations, V map cells,
/// R rooms and C distinct components. Diagonal cleanup opens at most V cells.
pub(super) fn install(m:Terrain)->Option<Lakes>{install_current(m,false)}

pub(super) fn install_current(m:Terrain,new_layout:bool)->Option<Lakes>{
    install_before_doors(m,new_layout,false)
}

pub(super) fn install_before_doors(m:Terrain,new_layout:bool,late_doors:bool)->Option<Lakes>{
    let f=&m.floor;
    let eligibility:Vec<_>=f.biomes.iter().enumerate().filter_map(|(g,&b)|(!lake_options(b,new_layout).is_empty()).then_some(g)).collect();
    let mut roll_rng=Random::from_str(&format!("{}:{}:lake-count",f.seed,f.depth));
    let rolls:BTreeMap<_,_>=eligibility.iter().map(|&g|(g,roll_rng.random()<0.25)).collect();
    let requested=rolls.values().filter(|&&v|v).count();
    let mut order_rng=Random::from_str(&format!("{}:{}:lake-spacing",f.seed,f.depth));
    let controlled:BTreeMap<usize,Cells>=eligibility.into_iter().map(|g|(g,interior().filter(|&p|m.control.partition[pos(p)]==g).collect())).collect();
    let centers:BTreeMap<_,_>=controlled.iter().filter(|&(_,p)|!p.is_empty()).map(|(&g,p)|{
        let n=p.len() as f64;
        (g,(p.iter().map(|p|f64::from(p.0)).sum::<f64>()/n,p.iter().map(|p|f64::from(p.1)).sum::<f64>()/n))
    }).collect();
    let mut remaining:Vec<_>=centers.keys().copied().collect();
    order_rng.shuffle(&mut remaining);
    let mut geometry=f.terrain.clone();
    geometry.extend(m.paint.iter().map(|(&p,&t)|(p,t)));
    let mut reserved=Cells::new();
    if let Some(i)=m.milestone{
        let feature=&m.features[i];
        // Lakes can cut new teeth disks down, including the milestone feature.
        // Preserve the prior milestone footprint rule for old one-cell teeth.
        if feature.kind!="teeth" || feature.tiles.len()==1 {
            reserved.extend(feature.tiles.keys().copied());
        }
        if let Some(face)=feature.vent.as_ref().and_then(|v|v.face){reserved.insert(face);}
    }
    // Everdark fixtures must keep a complete acid basin (if present) and their vent inlet.
    for feature in &m.features {
        if matches!(feature.kind,"everdark vent"|"torture pit") {
            reserved.extend(feature.tiles.keys().copied());
        }
    }
    let open:[bool;N]=std::array::from_fn(|i|m.control.source[i]==point(i));
    let mut wet_route:[bool;N]=std::array::from_fn(|i|geometry.get(&point(i)).is_some_and(|&t|!blocked(t)));
    let mut dry_route:[bool;N]=std::array::from_fn(|i|wet_route[i]&&geometry[&point(i)]!="deep water");
    let mut attempt_order=vec![];
    let mut lakes:Vec<Lake>=vec![];
    let mut overlay=BTreeMap::new();
    let mut attempts=BTreeMap::new();
    while !remaining.is_empty()&&lakes.len()<requested{
        let mut chosen=(f64::NEG_INFINITY,0);
        for (i,&g) in remaining.iter().enumerate(){
            let (x,y)=centers[&g];
            let distance=if lakes.is_empty(){0.}else{lakes.iter().map(|lake|{
                let (a,b)=centers[&lake.part];(x-a).abs()+(y-b).abs()
            }).sum::<f64>()/lakes.len() as f64};
            if distance>chosen.0{chosen=(distance,i);}
        }
        let g=remaining.remove(chosen.1);
        attempt_order.push(g);
        let mut rng=Random::from_str(&format!("{}:{}:lake-shape:{g}",f.seed,f.depth));
        let liquids=lake_options(f.biomes[g],new_layout);
        let liquid=liquids[rng.below(liquids.len())];
        let home=&controlled[&g];
        let x0=home.first()?.0;
        let x1=home.last()?.0;
        let y0=home.iter().map(|p|p.1).min()?;
        let y1=home.iter().map(|p|p.1).max()?;
        let shape=((x1+1-x0)as usize,(y1+1-y0)as usize);
        let mut mask=vec![false;shape.0*shape.1];
        for &(x,y) in home{mask[(y-y0)as usize*shape.0+(x-x0)as usize]=true;}
        let blobs=candidates(&mask,shape.0,shape.1,&mut Pcg64::new(rng.bits(64)));
        let keep_pairs=reach_pairs(&components(&dry_route,&m));
        let allowed:[bool;N]=std::array::from_fn(|i| {
            let p=point(i);
            inner(p)&&(!open[i]||m.control.partition[i]==g)&&!overlay.contains_key(&p)
                &&!m.actors.contains_key(&p)&&!reserved.contains(&p)
        });
        let mut tried=0;
        let mut found=None;
        'blob:for blob in &blobs{
            let bc=blob.center();
            let mut origins=vec![];
            for y in 0..=H-blob.h as i16{
                for x in 0..=W-blob.w as i16{
                    let origin=(x,y);
                    if home.contains(&add(origin,bc))&&blob.cells.iter().all(|&p|allowed[pos(add(origin,p))]){
                        origins.push(origin);
                    }
                }
            }
            rng.shuffle(&mut origins);
            let deep=if liquid=="water"{blob.deep()}else{Cells::new()};
            let live=!blocked(liquid);
            for origin in origins {
                tried+=1;
                let Some(open_overlap)=overlap(blob,origin,&open)else{continue;};
                let mut wet=wet_route;
                let mut dry=dry_route;
                for &p in &blob.cells{
                    let i=pos(add(p,origin));
                    wet[i]=live;
                    dry[i]=live&&!deep.contains(&p);
                }
                if !all_reachable(&components(&wet,&m))||!keep_pairs.is_subset(&reach_pairs(&components(&dry,&m))){continue;}
                wet_route=wet;
                dry_route=dry;
                let tiles=blob.cells.iter().map(|&p|(add(p,origin),if liquid=="water"{
                    if deep.contains(&p){"deep water"}else{"shallow water"}
                }else{liquid})).collect();
                found=Some(Lake{part:g,liquid,tiles,origin,shape:(blob.w,blob.h),open_overlap,center:add(origin,bc)});
                break 'blob;
            }
        }
        attempts.insert(g,(liquid,blobs.len(),tried));
        if let Some(lake)=found{
            overlay.extend(lake.tiles.iter().map(|(&p,&t)|(p,t)));
            lakes.push(lake);
        }
    }
    let spirals=field(f.seed,f.depth);
    let water=overlay.iter().filter_map(|(&p,&t)|(t=="deep water").then_some(p)).chain(
        geometry.iter().filter_map(|(&p,&t)|(t=="deep water"&&!overlay.contains_key(&p)&&!m.paint.contains_key(&p)
            &&f.biomes[m.control.partition[pos(p)]]==5).then_some(p)));
    let currents=water.map(|p|{
        let s=spirals.iter().min_by(|a,b|a.distance_squared(p).total_cmp(&b.distance_squared(p))).unwrap();
        (p,s.step(p))
    }).collect();
    let carved_walls=overlay.keys().copied().filter(|p|!geometry.contains_key(p)&&!f.trees.contains(p)).collect();
    let cleared_trees=overlay.keys().copied().filter(|p|f.trees.contains(p)).collect();
    let mut tiles=geometry;
    tiles.extend(overlay.iter().map(|(&p,&t)|(p,t)));
    let doors:Cells=f.doors.iter().copied().filter(|p|!m.removed_doors.contains(p)&&!overlay.contains_key(p)).collect();
    let frames:Cells=doors.iter().filter(|_|!late_doors).flat_map(|p|f.routes.doors[p]).collect();
    let mut opened=open;
    for &p in overlay.keys(){opened[pos(p)]=true;}
    let protected=m.paint.keys().chain(m.actors.keys()).chain(&reserved).copied().collect();
    let opened_diagonals=open_diagonals(opened,&mut tiles,|p|corner_ground(&m,p),&protected,&frames)?;
    let trees=f.trees.iter().copied().filter(|p|!overlay.contains_key(p)&&!opened_diagonals.contains_key(p)).collect();
    Some(Lakes{terrain:m,lakes,overlay,currents,attempts,tiles,trees,doors,carved_walls,cleared_trees,rolls,requested,attempt_order,opened_diagonals})
}

/// Decorate surviving dry ground without moving or repainting a lake.
/// Preserve every traversable route. Land-only routes may gain an ordinary
/// swimmable river crossing, as before, but not another liquid or a chasm.
/// Rocks newly carved by fixtures then get a second diagonal-only check.
#[cfg(test)]
pub(super) fn finish_features(z:Lakes,teeth_disks:bool)->Option<Lakes>{finish_features_current(z,teeth_disks,false,false)}
pub(super) fn finish_features_current(z:Lakes,teeth_disks:bool,waterfall_slots:bool,plant_groves:bool)->Option<Lakes>{
    finish_features_with_blizzard(z,teeth_disks,waterfall_slots,plant_groves,false)
}
pub(super) fn finish_features_with_blizzard(z:Lakes,teeth_disks:bool,waterfall_slots:bool,plant_groves:bool,blizzards:bool)->Option<Lakes>{
    finish_features_with_shifting(z,teeth_disks,waterfall_slots,plant_groves,blizzards,false)
}
pub(super) fn finish_features_with_shifting(z:Lakes,teeth_disks:bool,waterfall_slots:bool,plant_groves:bool,blizzards:bool,shifting_pits:bool)->Option<Lakes>{
    finish_features_with_puddles(z,teeth_disks,waterfall_slots,plant_groves,blizzards,shifting_pits,false,false,false,false,false,false,None,false,false,false,false,false,None)
}
pub(super) fn finish_features_with_puddles(mut z:Lakes,teeth_disks:bool,waterfall_slots:bool,plant_groves:bool,blizzards:bool,shifting_pits:bool,puddles:bool,outposts:bool,corn_outposts:bool,pale_outposts:bool,bee_outposts:bool,caged_monsters:bool,coven_from:Option<u32>,tongue_slides:bool,trap_doors:bool,cleansing:bool,obsidian:bool,pollen:bool,feature_counts:Option<&std::collections::BTreeMap<String,u32>>)->Option<Lakes>{
    let walk=|tiles:&BTreeMap<Point,&'static str>,dry:bool|{
        std::array::from_fn::<bool,N,_>(|i|tiles.get(&point(i)).is_some_and(|&t|
            !blocked(t)&&(!dry||t!="deep water")))
    };
    let before= [false,true].map(|dry|reach_pairs(&components(&walk(&z.tiles,dry),&z.terrain)));
    let m=super::features::decorate_on_lakes(z.terrain.floor,teeth_disks,
        super::features::Shore{tiles:&z.tiles,waterline:&z.overlay,diagonal_repairs:&z.opened_diagonals,trees:&z.trees},waterfall_slots,plant_groves,blizzards,shifting_pits,puddles,outposts,corn_outposts,pale_outposts,bee_outposts,caged_monsters,coven_from,tongue_slides,trap_doors,cleansing,obsidian,pollen,feature_counts)?;
    if m.paint.keys().chain(m.actors.keys()).any(|p|z.overlay.contains_key(p)||z.opened_diagonals.contains_key(p)){return None;}
    z.terrain=m;
    z.tiles.extend(z.terrain.paint.iter().map(|(&p,&t)|(p,t)));
    z.doors.retain(|p|!z.terrain.removed_doors.contains(p));
    let opened=std::array::from_fn(|i|z.tiles.contains_key(&point(i))&&
        !matches!(z.tiles[&point(i)],"wall"|"tree"|"grate"|"wall vent"));
    let protected=z.terrain.paint.keys().chain(z.terrain.actors.keys())
        .chain(z.overlay.keys()).chain(z.opened_diagonals.keys())
        .chain(z.terrain.features.iter().flat_map(|f|f.river_caps.iter().chain(f.trap_lever.iter()).chain(f.obsidian.iter())))
        .chain(z.terrain.waterfalls.iter().flat_map(|(_,trace)|trace)).copied().collect();
    let frames=z.doors.iter().filter(|_|!shifting_pits).flat_map(|p|z.terrain.floor.routes.doors[p]).collect();
    let diagonals=open_diagonals(opened,&mut z.tiles,|p|corner_ground(&z.terrain,p),&protected,&frames)?;
    z.trees.retain(|p|!diagonals.contains_key(p));
    z.opened_diagonals.extend(diagonals);
    let wet=components(&walk(&z.tiles,false),&z.terrain);
    if !all_reachable(&wet)||!before[0].is_subset(&reach_pairs(&wet)){return None;}
    let mut dry=walk(&z.tiles,true);
    for f in z.terrain.features.iter().filter(|f|f.kind=="river"){
        for (&p,&t) in &f.tiles {
            if t=="deep water"{dry[pos(p)]=true;}
        }
    }
    if !before[1].is_subset(&reach_pairs(&components(&dry,&z.terrain))){return None;}
    Some(z)
}

#[test]
fn lakes_first_keeps_exact_footprints_and_places_complete_features(){
    let mut completed=0;
    let mut lake_count=0;
    let mut feature_count=0;
    for seed in 0..60 {
        let depth=1+(seed%39) as u32;
        let Some(layout)=super::biomes::build(seed+1,depth,None).and_then(super::features::bare)
            .and_then(|t|install_current(t,true))else{continue;};
        let footprint=layout.overlay.clone();
        let Some(finalized)=finish_features(layout,true)else{continue;};
        completed+=1;
        lake_count+=finalized.lakes.len();
        assert_eq!(finalized.overlay,footprint);
        assert!(footprint.iter().all(|(&p,&t)|finalized.tile_at(p)==t));
        for f in &finalized.terrain.features {
            feature_count+=1;
            assert!(f.tiles.iter().all(|(&p,&t)|finalized.tile_at(p)==t&&!footprint.contains_key(&p)));
            if f.kind=="torture pit"{assert_eq!(f.tiles.len(),13);}
        }
    }
    assert!(completed>=15&&lake_count>0&&feature_count>0,
        "completed {completed}; lakes {lake_count}; features {feature_count}");
}

#[test]
fn matches_shipped_lake_carving_currents_and_diagonals(){
    fn hash(data:&impl serde::Serialize)->u64 {
        serde_json::to_vec(data).unwrap().into_iter().fold(0xcbf2_9ce4_8422_2325,
            |h,b| (h^u64::from(b)).wrapping_mul(0x0100_0000_01b3))
    }
    for (seed,depth,forced,expected,count) in [
        (62,1,None,0x46bbe491268831bd,0),
        (90,13,None,0xe6d7cf70377fe80b,0),
        (851608275,20,None,0xe0e3619857af85fe,0),
        (43243282,30,None,0x230d7ae53f5b5560,0),
        (439999019,40,None,0xa772160b5cf7ba72,1),
        (201,12,Some(5),0x8959c79e75dfc952,0),
        (202,12,Some(6),0xbf303045a986a141,1),
        (203,12,Some(4),0x547a20df8af609a4,0),
        (204,12,Some(9),0x170d4dcf795ddfd1,2),
        (205,26,Some(8),0x54c7fd46b1e58211,0),
        (206,12,Some(0),0x78732ae4667957a5,0),
        (207,12,Some(1),0x2c2fcde3485d4376,1),
        (208,12,Some(2),0x8beacd695d85f518,1),
        (209,12,Some(3),0x1f5e7ed253eb5177,3),
        (210,12,Some(7),0xdcaa2646c3dd3b69,1),
        (211,12,Some(10),0x758ef223f8155b3f,1),
        (212,12,Some(11),0xa352736844e80a2b,0),
        (213,12,Some(12),0x871d93ae3ca0bd0a,0),
        (7,8,None,0x561974ebe0aa5bb4,0),
        (11,25,None,0x82c74cbe0e8243da,0),
        (4,16,None,0x5cf6a3099941d21e,1),
        (99,40,None,0x79312ddf705a98e6,3),
    ] {
        let base=super::biomes::build(seed,depth,forced.map(|b|vec![b;2+Random::from_u64(seed).below(5)])).unwrap();
        let z=install(super::features::decorate(base).unwrap()).unwrap();
        let lakes:Vec<_>=z.lakes.iter().map(|l|(l.part,l.liquid,l.tiles.iter().collect::<Vec<_>>(),l.origin,l.shape,&l.open_overlap,l.center)).collect();
        assert_eq!(lakes.len(),count,"lake count for {seed}:{depth}");
        assert_eq!(hash(&(lakes,z.overlay.iter().collect::<Vec<_>>(),z.currents.iter().collect::<Vec<_>>(),
            z.attempts.iter().collect::<Vec<_>>(),z.tiles.iter().collect::<Vec<_>>(),&z.trees,&z.doors,
            &z.carved_walls,&z.cleared_trees,z.rolls.iter().collect::<Vec<_>>(),z.requested,
            &z.attempt_order,z.opened_diagonals.iter().collect::<Vec<_>>())),expected,"lake output for {seed}:{depth}");
        assert_eq!(z.terrain.floor.seed,seed);
        assert_eq!(z.tile_at((0,0)),"wall");
    }
}

#[test]
fn ground_teeth_lake_only_added_to_early_flesh_and_belly() {
    for (biome,previous) in LIQUIDS.iter().enumerate() {
        let current=lake_options(biome,true);
        assert_eq!(lake_options(biome,false),*previous);
        assert_eq!(current.contains(&"teeth"),matches!(biome,2|11));
        assert_eq!(&current[..previous.len()],*previous);
    }
    // Teeth remain a walkable physical hazard rather than a liquid.
    assert!(!blocked("teeth"));
    for biome in [2,11] {
        let mut found=false;
        for seed in 200..224 {
            let Some(floor)=super::biomes::build(seed,22,Some(vec![biome;2+Random::from_u64(seed).below(5)])) else {continue};
            let Some(lakes)=super::features::decorate_with_everdark(floor,true,true)
                .and_then(|m|install_current(m,true)) else {continue};
            if let Some(lake)=lakes.lakes.iter().find(|l|l.liquid=="teeth") {
                assert!(lake.tiles.len()>=5 && lake.open_overlap.len()>=4);
                assert!(lake.tiles.iter().all(|(&p,&terrain)|terrain=="teeth"&&lakes.tile_at(p)=="teeth"&&!lakes.currents.contains_key(&p)));
                found=true;
                break;
            }
        }
        assert!(found,"no Ground Teeth lake generated for biome {biome}");
    }
}
