//! Shared version-1 serialization preserves the existing validation/
//! installation boundary between dungeon generation and the game engine.
use super::{biomes::{biome_id,substrate},geometry::{Cells,H,N,Point,W,neighbors,pos},
    loot::{self,Draw},objectives::{self,Objective,Sphinx},stairs::{self,Ground,Stairs,point}};
use serde_json::{Value,json};
use std::collections::{BTreeMap,BTreeSet,VecDeque};

const WALLS:[&str;14]=["Chiseled stone","Rock","Flesh","Moss-covered wall","Trees","Rock","Rock",
    "Honeycomb","Extradimensional wall","Ice wall","Contorted flesh","Stomach lining",
    "Otherworldly stone","Apollyonic stone"];
const PREFIX:&str="@native:";
fn add(a:Point,b:Point)->Point {(a.0+b.0,a.1+b.1)}
fn sub(a:Point,b:Point)->Point {(a.0-b.0,a.1-b.1)}
fn bank_neighbors((x,y):Point)->[Point;4]{[(x,y-1),(x+1,y),(x,y+1),(x-1,y)]}
fn s_tile_slide(stairs:&Stairs,p:Point)->bool {
    stairs.tile_at(p)==super::features::TONGUE_SLIDE
}
fn current_bank(stairs:&Stairs,p:Point)->bool{
    !stairs.doors.contains(&p)&&matches!(stairs.tile_at(p),"shallow water"|"floor"|"grass"|"sand"|
        "chiseled stone"|"rocky earth"|"flesh"|"uneven stone"|"honeycomb"|"Extradimensional Space"|"snow"|
        "contorted flesh"|"stomach lining"|"tongue"|"otherworldly stone"|"honey")
}
fn current_water(stairs:&Stairs,p:Point)->bool{!stairs.doors.contains(&p)&&stairs.tile_at(p)=="deep water"}
fn currents(stairs:&Stairs)->BTreeMap<Point,Point>{
    let z=&stairs.lighting.lakes;
    let mut proposed=z.currents.clone();
    for f in &z.terrain.features {
        if f.kind=="river"{
            proposed.extend(f.flow.iter().filter_map(|(&p,&d)|(stairs.tile_at(p)=="deep water"&&!z.overlay.contains_key(&p)).then_some((p,d))));
        }
    }
    let mut water:Cells=proposed.keys().copied().filter(|&p|current_water(stairs,p)).collect();
    let mut q:VecDeque<_>=water.iter().copied().collect();
    while let Some(p)=q.pop_front(){
        for v in neighbors(p){if current_water(stairs,v)&&water.insert(v){q.push_back(v);}}
    }
    let mut fallback=BTreeMap::new();
    for &p in &water{
        if let Some(bank)=bank_neighbors(p).into_iter().find(|&q|current_bank(stairs,q)){
            fallback.insert(p,bank);q.push_back(p);
        }
    }
    while let Some(p)=q.pop_front(){
        for v in bank_neighbors(p){
            if water.contains(&v){
                if let std::collections::btree_map::Entry::Vacant(e)=fallback.entry(v){e.insert(p);q.push_back(v);}
            }
        }
    }
    let mut good=BTreeMap::new();
    for &start in &water{
        let mut p=Some(start);
        let mut trail=Cells::new();
        while let Some(at)=p.filter(|&v|current_water(stairs,v)&&!good.contains_key(&v)&&trail.insert(v)){
            p=proposed.get(&at).map(|&d|add(at,d)).filter(|&q|
                current_water(stairs,q)||current_bank(stairs,q));
        }
        let drains=p.is_some_and(|v|current_bank(stairs,v)||good.get(&v)==Some(&true));
        good.extend(trail.into_iter().map(|p|(p,drains)));
    }
    water.into_iter().filter_map(|p|{
        if good[&p]{Some((p,proposed[&p]))}else{fallback.get(&p).map(|&q|(p,sub(q,p)))}
    }).collect()
}
fn links(stairs:&Stairs)->(Vec<Value>,Vec<Value>){
    let mut portals=vec![];
    let mut direct=BTreeMap::new();
    let mut adjacent=BTreeMap::<usize,Cells>::new();
    let mut kinds=BTreeMap::new();
    for f in &stairs.terrain().features{
        if !matches!(f.kind,"portal"|"wrongspace"|"speed-up"){continue;}
        for (&p,&q) in &f.destinations{
            if stairs.tile_at(p)!=f.kind||stairs.tile_at(q)!=f.kind{continue;}
            if f.kind=="portal"{portals.push((p,q));}
            else{
                direct.insert(p,q);
                adjacent.entry(pos(p)).or_default().insert(q);
                adjacent.entry(pos(q)).or_default().insert(p);
            }
        }
        if f.kind!="portal"{
            for &p in f.tiles.keys().filter(|&&p|stairs.tile_at(p)==f.kind){
                adjacent.entry(pos(p)).or_default();
                kinds.insert(p,f.kind);
            }
        }
    }
    portals.sort_by_key(|&(p,_)|pos(p));
    let portals=portals.into_iter().map(|(at,to)|json!({ "at":at,"to":to })).collect();
    let mut groups=BTreeMap::<usize,usize>::new();
    let mut group=0;
    for &p in adjacent.keys(){
        if groups.contains_key(&p){continue;}
        group+=1;
        groups.insert(p,group);
        let mut q=VecDeque::from([p]);
        while let Some(i)=q.pop_front(){
            for j in adjacent[&i].iter().map(|&p|pos(p)){
                if let std::collections::btree_map::Entry::Vacant(e)=groups.entry(j){
                    e.insert(group);
                    q.push_back(j);
                }
            }
        }
    }
    let wrongspace=groups.into_iter().map(|(i,group)|{
        let p=point(i);
        json!({"at":p,"to":direct.get(&p),"group":group,"kind":kinds[&p]})
    }).collect();
    (portals,wrongspace)
}
fn material(tile:&str,b:usize)->Option<&'static str>{
    match tile{
        "tree"=>Some("Trees"),
        "wall"=>Some(WALLS[b]),
        "tongue"=>Some("Tongue"),
        "Extradimensional Space" if b==8=>Some("Extradimensional Space"),
        "contorted flesh" if b==10=>Some("Contorted floor"),
        "stomach lining" if b==11=>Some("Stomach floor"),
        "otherworldly stone" if b==12=>Some("Otherworldly floor"),
        "otherworldly stone" if b==13=>Some("Apollyonic floor"),
        _=>None,
    }
}
fn stat_id(stat:&str)->Option<&'static str>{
    match stat{
        "Damage"=>Some("offense"),"Accuracy"=>Some("accuracy"),"Dodge"=>Some("dodge"),"Max HP"=>Some("maxHp"),
        "Damage Reduction"=>Some("dr"),"Max Energy"=>Some("maxEnergy"),_=>None,
    }
}
fn loot_item(draw:&Draw,extras:&[Value])->Option<Value>{
    let Draw{name,index,..}=draw;
    let at=point(*index);
    if let Some(i)=name.strip_prefix(PREFIX){
        let mut item=extras.get(i.parse::<usize>().ok()?)?.as_object()?.clone();
        item.insert("at".into(),json!(at));
        return Some(Value::Object(item));
    }
    if let Some(effect)=name.strip_prefix("Potion of "){
        let id=if effect=="Confusing"{"confusion".into()}else{effect.to_lowercase()};
        return Some(json!({"kind":"potion","id":id,"tier":1,"at":at}));
    }
    if let Some(effect)=name.strip_suffix(" Amulet"){
        let id=loot::amulet_id(effect);
        return Some(json!({"kind":"amulet","id":id,"tier":1,"at":at}));
    }
    let (stat,tier)=name.split_once(" Ring · tier ")?;
    Some(json!({"kind":"ring","id":stat_id(stat)?,"tier":tier.parse::<u32>().ok()?,"at":at}))
}
fn mob(species:&str,at:Point,pack:Option<&str>,instance:Option<usize>,scripted:bool,blessings:u32)->Value{
    json!({"species":species,"at":at,"pack":pack,"pack_instance":instance,"scripted":scripted,"blessings":blessings})
}

pub(super) struct Prepared{
    pub(super) waterfalls:Vec<(Point,u8)>,
    pub(super) shifting_pits:Vec<(usize,Vec<usize>)>,
    pub stairs:Stairs,
    pub objective:Option<Objective>,
    pub sphinx:Option<Sphinx>,
    pub sphinx_first_depth:Option<u32>,
    pub occupied:Cells,
    pub draws:Vec<Draw>,
}
#[cfg(test)]
pub(super) fn prepare(seed:&str,terrain_seed:&str,depth:u32,anchor:Option<Point>,first:Option<u32>,extras:&[Value],teeth_disks:bool)->Option<Prepared>{
    prepare_with_everdark(seed,terrain_seed,depth,anchor,first,extras,teeth_disks,false)
}

#[cfg(test)]
pub(super) fn prepare_with_everdark(seed:&str,terrain_seed:&str,depth:u32,anchor:Option<Point>,first:Option<u32>,extras:&[Value],teeth_disks:bool,everdark:bool)->Option<Prepared>{
    prepare_with_terrain_options(seed,terrain_seed,depth,anchor,first,extras,teeth_disks,everdark,false,false,false)
}
pub(super) fn prepare_with_terrain_options(seed:&str,terrain_seed:&str,depth:u32,anchor:Option<Point>,first:Option<u32>,extras:&[Value],teeth_disks:bool,everdark:bool,waterfall_slots:bool,plant_groves:bool,blizzards:bool)->Option<Prepared>{
    prepare_with_shifting(seed,terrain_seed,depth,anchor,first,extras,teeth_disks,everdark,waterfall_slots,plant_groves,blizzards,false)
}
pub(super) fn prepare_with_shifting(seed:&str,terrain_seed:&str,depth:u32,anchor:Option<Point>,first:Option<u32>,extras:&[Value],teeth_disks:bool,everdark:bool,waterfall_slots:bool,plant_groves:bool,blizzards:bool,shifting_pits:bool)->Option<Prepared>{
    prepare_with_puddles(seed,terrain_seed,depth,anchor,first,extras,teeth_disks,everdark,waterfall_slots,plant_groves,blizzards,shifting_pits,false,false,false,false,false,false,None,false,false,false,false,false,false,None)
}
pub(super) fn prepare_with_puddles(seed:&str,terrain_seed:&str,depth:u32,anchor:Option<Point>,first:Option<u32>,extras:&[Value],teeth_disks:bool,everdark:bool,waterfall_slots:bool,plant_groves:bool,blizzards:bool,shifting_pits:bool,puddles:bool,outposts:bool,corn_outposts:bool,pale_outposts:bool,bee_outposts:bool,caged_monsters:bool,coven_from:Option<u32>,loot_pacing:bool,tongue_slides:bool,trap_doors:bool,cleansing:bool,obsidian:bool,pollen:bool,feature_counts:Option<&std::collections::BTreeMap<String,u32>>)->Option<Prepared>{
    let mut primary=None;
    let (stairs,_inner_attempt)=stairs::generate_with_puddles(terrain_seed,depth,anchor,&Cells::new(),teeth_disks,everdark,waterfall_slots,plant_groves,blizzards,shifting_pits,puddles,outposts,corn_outposts,pale_outposts,bee_outposts,caged_monsters,coven_from,tongue_slides,trap_doors,cleansing,obsidian,pollen,feature_counts,|s|match objectives::primary(s){
        Ok(obj)=>{primary=obj;true}
        Err(())=>false,
    })?;
    let objective=objectives::finalize(&stairs,primary).ok()?;
    let mut occupied:Cells=objective.iter().flat_map(|o|[Some(o.at),o.effigy]).flatten().collect();
    if stairs.terrain().features.iter().filter(|f|super::features::is_outpost(f.kind)).any(|f| occupied.contains(&f.anchor)||f.garrison.iter().any(|(p,_)|occupied.contains(p))){return None;}
    occupied.extend(stairs.terrain().features.iter().filter(|f|super::features::is_outpost(f.kind)).map(|f|f.anchor));
    for feature in stairs.terrain().features.iter().filter(|f|f.cage.is_some()){
        let (lever,grate)=feature.cage.unwrap();
        if occupied.contains(&feature.anchor)||occupied.contains(&lever)||occupied.contains(&grate)
            || stairs.tile_at(feature.anchor)!="chiseled stone" || stairs.tile_at(grate)!="grate"
            || stairs.tile_at(lever)!="wall"{return None;}
        occupied.extend([feature.anchor,lever,grate]);
    }
    for feature in stairs.terrain().features.iter().filter(|f|f.trap_lever.is_some()) {
        let lever=feature.trap_lever.unwrap();
        if stairs.tile_at(lever)!="wall" || occupied.contains(&lever)
            || feature.tiles.iter().any(|(p,&tile)|occupied.contains(p)||stairs.tile_at(*p)!=tile) {
            return None;
        }
        occupied.insert(lever);
        occupied.extend(feature.tiles.keys().copied());
    }
    let (sphinx,sphinx_first_depth)=objectives::sphinx(&stairs,seed,first,&occupied);
    if let Some(z)=&sphinx {occupied.extend([z.door,z.ring_at]);}
    let (waterfalls,waterfall_rooms)=if everdark{waterfalls::plan(&stairs,&occupied,waterfall_slots)}else{Default::default()};
    let mut protected=occupied.clone();
    protected.extend(stairs.reserved.iter().copied());
    protected.extend(stairs.doors.iter().flat_map(|&p|std::iter::once(p).chain(neighbors(p))));
    protected.extend(std::iter::once(stairs.up.approach));
    protected.extend(stairs.down.iter().map(|s|s.approach));
    protected.extend(stairs.terrain().actors.keys().copied());
    protected.extend(stairs.terrain().features.iter()
        .filter(|f|super::features::is_trap(f.kind)).map(|f|f.anchor));
    protected.extend(stairs.terrain().features.iter()
        .filter(|f|f.kind==super::features::GROUND_ARMS).flat_map(|f|f.tiles.keys().copied()));
    protected.extend(waterfalls.iter().map(|&(p,_)|p));
    let mut pit_sites=Vec::new();
    for f in stairs.terrain().features.iter().filter(|f|f.kind=="shifting pit") {
        if protected.contains(&f.anchor){continue;}
        let mut guards:Vec<_>=protected.iter().copied().filter(|&p|{
            let (dx,dy)=sub(p,f.anchor); dx*dx+dy*dy<=9
        }).map(pos).collect();
        guards.sort_unstable();
        occupied.extend(std::iter::once(f.anchor).chain(neighbors(f.anchor)).filter(|p|!protected.contains(p)));
        pit_sites.push((pos(f.anchor),guards));
    }
    let g=if waterfall_slots{objectives::graph_with_waterfalls(&stairs,&occupied,&waterfall_rooms)}else{objectives::graph_for(&stairs,&occupied)};
    let mut items=loot::deck(seed,depth,loot_pacing);
    items.extend((0..extras.len()).map(|i|format!("{PREFIX}{i}")));
    let draws=g.place(seed,items).ok()?;
    Some(Prepared{waterfalls,shifting_pits:pit_sites,stairs,objective,sphinx,sphinx_first_depth,occupied,draws})
}

pub(super) fn express(pre:&Prepared,outer_attempt:usize,extras:&[Value],mut mobs:Vec<Value>,horde:Value,
    blessing:impl Fn(&str)->u32)->Option<Value>{
    let stairs=&pre.stairs;
    let m=stairs.terrain();
    let f=&m.floor;
    let obsidian:Cells=m.features.iter().flat_map(|f|f.obsidian.iter().copied()).collect();
    let mut slide_facings=BTreeMap::new();
    for feature in m.features.iter().filter(|f|f.kind==super::features::TONGUE_SLIDE) {
        for (&p,&d) in &feature.flow {
            if s_tile_slide(stairs,p) {
                let continues=feature.flow.contains_key(&add(p,d))&&s_tile_slide(stairs,add(p,d));
                slide_facings.insert(p,crate::rooms_first::tongue_finish((d.0 as isize,d.1 as isize),continues)?);
            }
        }
    }
    let mut tiles=Vec::with_capacity(N);
    let mut ground=Vec::with_capacity(N);
    let mut materials=Vec::with_capacity(N);
    let mut biomes=Vec::with_capacity(N);
    for i in 0..N{
        let p=point(i);
        let tile=stairs.tile_at(p);
        let b=f.biomes[m.control.partition[i]];
        let old=f.terrain.get(&p).copied().unwrap_or("wall");
        let base=if matches!(tile,"wall"|"tree"){tile}
            else if matches!(old,"wall"|"tree"|"chasm"|"deep water"){substrate(b,f.owners.contains_key(&p))}
            else{old};
        tiles.push(tile);
        ground.push(base);
        materials.push(if tile=="wall"&&obsidian.contains(&p){Some(crate::obsidian::MATERIAL)}
            else{slide_facings.get(&p).copied().or_else(||material(tile,b))});
        biomes.push(biome_id(b));
    }
    let mut feature_actors:Vec<_>=m.actors.iter().collect();
    feature_actors.sort_by_key(|&(&p,_)|pos(p));
    let guard_rooms:BTreeMap<_,_>=m.features.iter().filter(|f|super::features::is_outpost(f.kind))
        .flat_map(|f|f.garrison.iter().map(move |&(at,_)|(at,(f.rooms[0],f.kind==super::features::COVEN)))).collect();
    let captives:Cells=m.features.iter().filter(|f|f.cage.is_some()).map(|f|f.anchor).collect();
    mobs.extend(feature_actors.into_iter().map(|(&at,species)|{
        let mut value=mob(species,at,None,None,true,if *species==super::features::PLANT_KIND{0}else{blessing(species)});
        if let Some(&(room,coven))=guard_rooms.get(&at) {
            value["guard_room"]=json!(room);
            if coven {value["coven"]=json!(true);}
        }
        if captives.contains(&at) {value["caged"]=json!(true);}
        value
    }));
    if let Some(o)=pre.objective.as_ref().filter(|o|o.kind=="flesh-administrator"){
        mobs.push(mob(o.kind,o.at,None,None,true,blessing(o.kind)));
    }
    let mut loot=pre.draws.iter().map(|draw|loot_item(draw,extras)).collect::<Option<Vec<_>>>()?;
    loot.extend(m.features.iter().filter(|f|super::features::is_outpost(f.kind)).map(|feature|{
        if feature.kind==super::features::COVEN {
            json!({"kind":"amulet","id":loot::coven_amulet(f.seed,f.depth,feature.anchor),
                "tier":f.depth,"at":feature.anchor,"guard_room":feature.rooms[0]})
        }else{
            json!({"kind":"potion","id":if feature.kind==super::features::CORN_OUTPOST{crate::outpost::ELIXIR}else{crate::outpost::CRYSTAL},
                "at":feature.anchor,"guard_room":feature.rooms[0]})
        }
    }));
    if let Some(s)=&pre.sphinx{
        mobs.push(mob("sphinx",s.door,None,None,true,blessing("sphinx")));
        loot.push(json!({"kind":"ring","id":stat_id(s.ring_stat)?,"tier":s.ring_tier,"at":s.ring_at}));
    }
    let (portals,wrongspace)=links(stairs);
    let mut doors:Vec<_>=stairs.doors.iter().copied().collect();
    doors.sort_by_key(|&p|pos(p));
    let torches:Vec<_>=stairs.fixtures.iter().map(|t|json!({"at":t.at,"facing":t.facing,"power":t.power,"falloff":t.falloff})).collect();
    let currents:Vec<_>=currents(stairs).into_iter().map(|(at,direction)|json!({"at":at,"direction":direction})).collect();
    let mut lava:Vec<_>=(0..N).filter_map(|i|(stairs.lava_light[i]>0.).then(||(point(i),stairs.lava_light[i]))).collect();
    lava.sort_by_key(|&(p,_)|p);
    let lava_light:Vec<_>=lava.into_iter().map(|((x,y),v)|(x,y,v)).collect();
    let vents_by_at:BTreeMap<_,_>=m.features.iter().filter_map(|f|{
        let vent=f.vent.as_ref()?;
        f.tiles.iter().all(|(&p,&t)|stairs.tile_at(p)==t).then_some((f.anchor,(f.kind,vent)))
    }).collect();
    let vents:Vec<_>=vents_by_at.into_iter().map(|(at,(kind,v))|
        json!({"at":at,"kind":kind,"gas":v.gas,"radius":v.radius,"period":v.period,"first_pulse":v.first_pulse,
            "grate":v.grate,"face":v.face})).collect();
    let partitions:Vec<_>=f.biomes.iter().copied().map(biome_id).collect();
    let rooms:Vec<_>=f.rooms.iter().map(|r|{
        let mut cells:Vec<_>=r.tiles.iter().copied().collect();cells.sort_by_key(|&p|pos(p));
        json!({"part":r.part,"center":r.center,"cells":cells})
    }).collect();
    let mut output=json!({
        "version":1,"ok":true,"width":W,"height":H,"depth":f.depth,"geometry_seed":f.seed,"geometry_retry":outer_attempt,
        "tiles":tiles,"ground":ground,"materials":materials,"biomes":biomes,"up":stairs.up,"down":stairs.down,"doors":doors,
        "torches":torches,"currents":currents,"lava_light":lava_light,"portals":portals,"wrongspace":wrongspace,
        "vents":vents,"mobs":mobs,"loot":loot,"objective":pre.objective,
        "history":{"next_up_anchor":stairs.down.as_ref().map(|n|n.middle),"sphinx_first_depth":pre.sphinx_first_depth},
        "horde":horde,"partitions":partitions,"rooms":rooms,"sphinx":pre.sphinx
    });
    let cages:Vec<_>=m.features.iter().filter_map(|f|f.cage.map(|(lever,grate)|(lever,grate))).collect();
    if !cages.is_empty(){output["cages"]=json!(cages);}
    let traps:Vec<_>=m.features.iter().filter(|f|f.cleansing.is_none()).filter_map(|f|f.trap_lever.map(|lever|{
        let mut cells:Vec<_>=f.tiles.keys().copied().map(pos).collect();
        cells.sort_unstable();
        (pos(lever),cells)
    })).collect();
    if !traps.is_empty(){output["trap_doors"]=json!(traps);}
    let cleansing:Vec<_>=m.features.iter().filter_map(|f|{
        let (kind,source,ignition,area)=f.cleansing?;
        Some(crate::cleansing_rooms::Site{lever:pos(f.trap_lever?),kind,source:pos(source),
             ignition:ignition.map(pos),area})
    }).collect();
    if !cleansing.is_empty(){output["cleansing_rooms"]=json!(cleansing);}
    if !pre.waterfalls.is_empty(){ output["waterfalls"]=json!(pre.waterfalls); }
    let blizzards: BTreeSet<_> = m.features.iter().flat_map(|f| f.blizzard.iter().copied())
        .filter(|p| !pre.occupied.contains(p) && !stairs.reserved.contains(p)
            && *p!=stairs.up.approach && stairs.down.as_ref().is_none_or(|s|*p!=s.approach)
            && crate::rooms_first::blizzard_base_tile(stairs.tile_at(*p)))
        .map(pos).collect();
    if !pre.shifting_pits.is_empty() { output["shifting_pits"]=json!(pre.shifting_pits); }
    if !blizzards.is_empty() { output["blizzards"]=json!(blizzards); }
    Some(output)
}

/// Commit counts only for features that survived final terrain and population.
pub(super) fn feature_counts(pre:&Prepared,v:&Value,prior:&std::collections::BTreeMap<String,u32>)->std::collections::BTreeMap<String,u32>{
    let mut counts=prior.clone();
    let s=&pre.stairs;
    let z=&s.lighting.lakes;
    for a in &z.terrain.features {
        if super::features::standalone_vent(a.kind) {continue;}
        let surviving=match a.kind{
            "hemogoblin outpost"|"pale outpost"|"corn outpost"|"witch coven"=>v["loot"].as_array().unwrap().iter().any(|item| item["at"]==json!(a.anchor) && item["guard_room"]==json!(a.rooms[0])),
            "caged monster"=>a.cage.is_some_and(|(lever,grate)| v["cages"].as_array().is_some_and(|cells| cells.contains(&json!([lever,grate]))) && v["mobs"].as_array().unwrap().iter().any(|m| m["at"]==json!(a.anchor) && m["caged"]==true)),
            "obsidian wall"=>!a.obsidian.is_empty() && a.obsidian.iter().all(|&at|
                v["tiles"][pos(at)]=="wall" && v["materials"][pos(at)]==crate::obsidian::MATERIAL),
            "trap door"=>a.trap_lever.is_some_and(|lever|v["trap_doors"].as_array().is_some_and(|x|
                x.iter().any(|entry|entry[0]==json!(pos(lever))))),
            "dark cleansing room"|"fire cleansing room"|"acid cleansing room"=>a.trap_lever.is_some_and(|lever|
                v["cleansing_rooms"].as_array().is_some_and(|x|x.iter().any(|site|site["lever"]==json!(pos(lever))))),
            "puddle"=>!a.tiles.is_empty() && a.tiles.keys().all(|&p|s.tile_at(p)=="shallow water"),
            "shifting pit"=>pre.shifting_pits.iter().any(|(center, _)| *center==pos(a.anchor)),
            "portal"=>a.destinations.iter().all(|(&p,&q)|s.tile_at(p)=="portal" && s.tile_at(q)=="portal"),
            "ground vent"|"wall vent"|"everdark vent"|"torture pit"=>a.tiles.iter().all(|(&p,&t)|s.tile_at(p)==t),
            "corpse fungus"=>v["mobs"].as_array().unwrap().iter().any(|m|m["species"]=="bastidion"&&m["at"]==json!(a.anchor)&&m["scripted"]==true),
            "waterfall"=>pre.waterfalls.iter().any(|(p,mark)|a.waterfall.first()==Some(p)
                && mark&crate::rooms_first::WATERFALL_SOURCE!=0),
            "blizzard"=>v["blizzards"].as_array().is_some_and(|cells|a.blizzard.iter().any(|&p|cells.contains(&json!(pos(p))))),
            "man eating plant grove"=>v["mobs"].as_array().unwrap().iter().any(|m|m["species"]=="man-eating-plant"
                && a.plants.iter().any(|&p|m["at"]==json!(p))),
            _=>a.tiles.iter().any(|(&p,&t)|t==if a.kind=="river"{"deep water"}else{a.kind}
                &&!z.overlay.contains_key(&p)&&s.tile_at(p)==t)
        };
        if surviving {*counts.entry(a.kind.to_owned()).or_default()+=1;}
    }
    counts
}

pub(super) fn express_horde_mob(species:&str,at:usize,pack:Option<&str>,instance:Option<usize>,scripted:bool,blessings:u32)->Value{
    mob(species,point(at),pack,instance,scripted,blessings)
}

#[test]
fn keeps_mountain_blizzard_indices_in_the_native_floor_plan() {
    for seed in ["terrain-census-r52-0024","terrain-census-r52-0133"] {
        for depth in 5..=22 {
            let Some(pre)=prepare_with_terrain_options(seed,seed,depth,None,None,&[],true,true,true,true,true) else {continue;};
            let s=&pre.stairs;
            let expected:BTreeSet<_>=s.terrain().features.iter().flat_map(|f|f.blizzard.iter().copied())
                .filter(|p| s.tile_at(*p)=="uneven stone" && !pre.occupied.contains(p) && !s.reserved.contains(p)
                    && *p!=s.up.approach && s.down.as_ref().is_none_or(|d|*p!=d.approach)).map(pos).collect();
            if expected.is_empty() {continue;}
            let plan=express(&pre,0,&[],vec![],Value::Null,|_|0).unwrap();
            let actual:BTreeSet<usize>=serde_json::from_value(plan["blizzards"].clone()).unwrap();
            assert!(expected.is_subset(&actual));
            let tiles=plan["tiles"].as_array().unwrap();
            assert!(expected.iter().all(|&i|tiles[i]=="uneven stone"));
            return;
        }
    }
    panic!("expected a real Mountain blizzard in the regression seeds");
}

#[test]
fn matches_shipped_wire_fields_except_versioned_ordinary_horde_selection(){
    fn canonical(v:&Value)->Value{
        match v{
            Value::Object(o)=>{
                let sorted:BTreeMap<_,_>=o.iter().collect();
                json!(sorted.into_iter().map(|(k,v)|json!([k,canonical(v)])).collect::<Vec<_>>())
            },
            Value::Array(a)=>json!(a.iter().map(canonical).collect::<Vec<_>>()),
            Value::Number(n)=>json!((n.as_f64().unwrap()*100_000_000.).round_ties_even() as i64),
            v=>v.clone(),
        }
    }
    fn hash(data:&Value)->u64 {
        serde_json::to_vec(&canonical(data)).unwrap().into_iter().fold(0xcbf2_9ce4_8422_2325,
            |h,b| (h^u64::from(b)).wrapping_mul(0x0100_0000_01b3))
    }
    let extra=[json!({"kind":"ring","id":"accuracy","tier":6}),json!({"kind":"amulet","id":"iceblast","tier":3})];
    let fields=["geometry_seed","tiles","ground","materials","biomes","up","down","doors","torches","currents",
        "lava_light","portals","wrongspace","vents","loot","objective","history","partitions","rooms","sphinx"];
    for (seed,depth,anchor,first,attempt,expected) in [
        ("4",1,None,None,0,0x452e4ea41dc7f598),
        ("62",20,None,None,0,0x06ed6ee31f4f0f7b),
        ("62",30,None,None,0,0x9e4329e75fab9509),
        ("62",40,None,None,0,0x168a668be9a8648e),
        ("0-1-2:4",1,None,None,0,0xc8a03c9989e77435),
    ] {
        let terrain=if attempt==0{seed.to_string()}else{format!("{seed}:horde-layout-retry:{attempt}")};
        let pre=prepare(seed,&terrain,depth,anchor,first,&extra,false).unwrap();
        let v=express(&pre,attempt,&extra,vec![],Value::Null,|_|0).unwrap();
        let kept=Value::Array(fields.iter().map(|k|v[k].clone()).collect());
        assert_eq!(hash(&kept),expected,"wire parity seed {seed} depth {depth}");
    }
}

use super::waterfalls;
