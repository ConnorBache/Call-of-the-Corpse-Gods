//! Geometry parity with the released Rooms First planner, before biome terrain.
use super::rng::Random;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

pub(super) const W: i16 = 79;
pub(super) const H: i16 = 29;
pub(super) type Point = (i16, i16);
pub(super) type Cells = BTreeSet<Point>;
type Sides = [Point; 2];
type Exit = (Point, Point, Sides);
type Frontier = Vec<(Point, Sides)>;
pub(super) const N: usize = W as usize * H as usize;
const DIRS: [Point; 4] = [(0,1), (1,0), (0,-1), (-1,0)];

pub(super) fn neighbors((x,y): Point) -> [Point; 4] { DIRS.map(|(dx,dy)| (x+dx,y+dy)) }
pub(super) fn pos((x,y): Point) -> usize { y as usize * W as usize + x as usize }
pub(super) fn inner((x,y): Point) -> bool { (1..W-1).contains(&x) && (1..H-1).contains(&y) }
pub(super) fn inside((x,y): Point) -> bool { (0..W).contains(&x) && (0..H).contains(&y) }
pub(super) fn l1(a: Point, b: Point) -> i16 { (a.0-b.0).abs() + (a.1-b.1).abs() }
pub(super) fn interior() -> impl Iterator<Item=Point> { (1..W-1).flat_map(|x| (1..H-1).map(move |y| (x,y))) }
fn dimensions() -> Vec<(i16,i16)> { (4..=10).flat_map(|w| (4..=10).map(move |h| (w,h))).collect() }

#[derive(Debug)]
pub(super) struct Room {
    pub part: usize,
    pub radius: i16,
    pub natural: bool,
    pub base: (i16,i16,i16,i16),
    pub center: Point,
    pub tiles: Cells,
}

/// Grow straight perimeter runs only; collision/grace clipping applies even to
/// the first pass. Preserve encounter order in newly exposed straight strips.
fn dig(mut occupied: Cells, (x,y,w,h): (i16,i16,i16,i16), free: &[bool; N], rng: &mut Random) -> Cells {
    let mut sides: Vec<(Point,Vec<Point>)> = vec![
        ((0,-1), (x+1..x+w-1).map(|a| (a,y)).collect()),
        ((0,1), (x+1..x+w-1).map(|a| (a,y+h-1)).collect()),
        ((-1,0), (y+1..y+h-1).map(|b| (x,b)).collect()),
        ((1,0), (y+1..y+h-1).map(|b| (x+w-1,b)).collect()),
    ];
    for _ in 0..3 {
        let mut following = vec![];
        for ((dx,dy), strip) in sides {
            let mut run = vec![];
            for p in strip.into_iter().map(Some).chain([None]) {
                if let Some(p) = p.filter(|_| rng.random() < 0.8) { run.push(p); continue; }
                if run.len() >= 3 {
                    let mut tips = vec![];
                    let m = run.len() / 2;
                    let first = (run.len() - m) / 2;
                    for (i,&(a,b)) in run.iter().enumerate() {
                        let steps = if (first..first+m).contains(&i) { 2.max(m) } else { 1 };
                        for j in 1..=steps as i16 {
                            let q = (a+j*dx,b+j*dy);
                            if !inside(q) || !free[pos(q)] || !occupied.insert(q) { break; }
                            if j == 1 { tips.push(q); }
                        }
                    }
                    let mut lines: Vec<(i16,Vec<Point>)> = vec![];
                    for (mut a,mut b) in tips {
                        while occupied.contains(&(a+dx,b+dy)) { a += dx; b += dy; }
                        let index = if dx != 0 { a } else { b };
                        if let Some((_,points)) = lines.iter_mut().find(|(i,_)| *i == index) {
                            points.push((a,b));
                        } else { lines.push((index,vec![(a,b)])); }
                    }
                    for (_,mut points) in lines {
                        points.sort_unstable();
                        let mut current = vec![];
                        for p in points {
                            if current.last().is_some_and(|&q| l1(q,p) != 1) {
                                following.push(((dx,dy),std::mem::take(&mut current)));
                            }
                            current.push(p);
                        }
                        if !current.is_empty() { following.push(((dx,dy),current)); }
                    }
                }
                run.clear();
            }
        }
        sides = following;
        if sides.is_empty() { break; }
    }
    occupied
}

type Sat = [[i16; W as usize + 1]; H as usize + 1];
fn integral(free: &[bool; N]) -> Sat {
    let mut sat = [[0; W as usize + 1]; H as usize + 1];
    for y in 0..H as usize {
        for x in 0..W as usize {
            sat[y+1][x+1] = sat[y+1][x] + sat[y][x+1] - sat[y][x] + i16::from(!free[y*W as usize+x]);
        }
    }
    sat
}
fn valid(sat: &Sat, w: i16, h: i16) -> impl Iterator<Item=Point> + '_ {
    (0..=H-h).flat_map(move |y| (0..=W-w).filter_map(move |x| {
        let (a,b)=(x as usize,y as usize);
        let (c,d)=((x+w) as usize,(y+h) as usize);
        (sat[d][c] + sat[b][a] == sat[d][a] + sat[b][c]).then_some((x,y))
    }))
}
fn distances_from(cells: &Cells) -> [i16; N] {
    let mut q: VecDeque<_> = cells.iter().copied().collect();
    let mut dist = [999; N];
    for &p in cells { dist[pos(p)] = 0; }
    while let Some(p) = q.pop_front() {
        for n in neighbors(p).into_iter().filter(|&n| inside(n)) {
            if dist[pos(n)] == 999 {
                dist[pos(n)] = dist[pos(p)] + 1;
                q.push_back(n);
            }
        }
    }
    dist
}
type PackedPoints = (Vec<Point>, Vec<Vec<i16>>);

/// O(R*(V + 49*K*R*V)) time and O(49*K*V) storage, fixed 79x29.
/// K is partitions (2–6), R placed rooms; every dimension pair is cached
/// within each placement iteration, and a summed-area table tests rectangles.
pub(super) fn pack(seed: u64, natural: &[bool]) -> Option<Vec<Room>> {
    let k = natural.len();
    if !(2..=6).contains(&k) { return None; }
    let mut rng = Random::from_u64(seed);
    let mut bag = dimensions();
    rng.shuffle(&mut bag);
    let mut sites = vec![(8+rng.below((W-16) as usize) as i16,6+rng.below((H-12) as usize) as i16)];
    let population: Vec<_> = interior().collect();
    for _ in 1..k {
        let mut best = (f64::NEG_INFINITY,(0,0));
        for i in rng.sample_indices(population.len(),220) {
            let p = population[i];
            let value = f64::from(sites.iter().map(|&q| l1(p,q)).min().unwrap()) + rng.random()*3.;
            if value > best.0 { best = (value,p); }
        }
        sites.push(best.1);
    }
    let mut rooms = vec![];
    let mut groups: Vec<Vec<Point>> = vec![vec![];k];
    let mut dist = [[999;N];3];
    loop {
        let want = 3 + rng.weighted(&[60.,30.,10.]) as i16;
        let mut options = [3i16,4,5].into_iter().filter(|&r| r!=want);
        let radii = [want,options.next().unwrap(),options.next().unwrap()];
        let mut available = None;
        for r in radii {
            let mut free = [false;N];
            for p in interior() {
                free[pos(p)] = dist.iter().enumerate().all(|(i,d)| d[pos(p)] > r.max(3+i as i16));
            }
            let sat = integral(&free);
            if valid(&sat,4,4).next().is_some() { available = Some((r,free,sat)); break; }
        }
        let Some((radius,free,sat)) = available else { break; };
        let mut order: Vec<_> = (0..k).collect();
        rng.shuffle(&mut order);
        order.sort_by_key(|&g| groups[g].len());
        let mut cache: BTreeMap<Point,PackedPoints> = BTreeMap::new();
        let mut fallback = None;
        let mut selected = None;
        'group: for g in order {
            for &(w,h) in &bag {
                let (pts, ds) = cache.entry((w,h)).or_insert_with(|| {
                    let pts: Vec<_> = valid(&sat,w,h).collect();
                    let ds = groups.iter().enumerate().map(|(j,group)| {
                        let refs = if group.is_empty() { &sites[j..j+1] } else { &group[..] };
                        pts.iter().map(|&(a,b)| {
                            refs.iter().map(|&p| l1((a+w/2,b+h/2),p)).min().unwrap()
                        }).collect()
                    }).collect();
                    (pts,ds)
                });
                if pts.is_empty() { continue; }
                fallback.get_or_insert((w,h));
                let nearest_other = |i| ds.iter().enumerate().filter(|&(j,_)|j!=g)
                    .map(|(_,d)|d[i]).min().unwrap();
                if !(0..pts.len()).any(|i| ds[g][i]<=nearest_other(i)+3) { continue; }
                let mut best = (f64::INFINITY,0);
                for i in 0..pts.len() {
                    let noise = rng.random()*4.;
                    let (mine,other) = (ds[g][i],nearest_other(i));
                    if mine > other+3 { continue; }
                    let score = if groups[g].is_empty() {
                        1.5*f64::from(mine) + f64::from((9-other).max(0)*2) + noise
                    } else { f64::from(mine + (mine-other+2).max(0)*4) + noise };
                    if score < best.0 { best = (score,i); }
                }
                selected = Some((g,w,h,pts[best.1]));
                break 'group;
            }
        }
        let (g,w,h,(x,y)) = if let Some(v) = selected { v }
            else if let Some((w,h)) = fallback {
                let (pts,ds) = &cache[&(w,h)];
                let (_,g,i) = ds.iter().enumerate().flat_map(|(g,row)| row.iter().enumerate()
                    .map(move |(i,&d)| (d,g,i))).min().unwrap();
                (g,w,h,pts[i])
            } else {
                bag = dimensions();
                rng.shuffle(&mut bag);
                continue;
            };
        bag.remove(bag.iter().position(|&d|d==(w,h)).unwrap());
        let base = (x,y,w,h);
        let center = (x+w/2,y+h/2);
        let mut cells: Cells = (x..x+w).flat_map(|a|(y..y+h).map(move |b|(a,b))).collect();
        if natural[g] {
            cells = dig(cells,base,&free,&mut Random::from_str(&format!("{seed}:dig:{}:{g}",rooms.len())));
        }
        for (old,new) in dist[(radius-3) as usize].iter_mut().zip(distances_from(&cells)) {
            *old = (*old).min(new);
        }
        rooms.push(Room{part:g,radius,natural:natural[g],base,center,tiles:cells});
        groups[g].push(center);
    }
    groups.iter().all(|g| !g.is_empty()).then_some(rooms)
}

pub(super) struct Routes {
    pub owner: BTreeMap<Point,usize>,
    clear: Cells,
    pub halls: Cells,
    pub doors: BTreeMap<Point,Sides>,
    pub sides: Cells,
    exits: Vec<Vec<Exit>>,
}
impl Routes {
    fn new(rooms: &[Room]) -> Self {
        let owner: BTreeMap<_,_> = rooms.iter().enumerate().flat_map(|(i,r)|r.tiles.iter().map(move |&p|(p,i))).collect();
        let clear: Cells = interior().filter(|p| !owner.contains_key(p) && !neighbors(*p).iter().any(|q|owner.contains_key(q))).collect();
        let mut exits = vec![vec![];rooms.len()];
        for p in interior().filter(|p| !owner.contains_key(p)) {
            let mut near = neighbors(p).into_iter().filter(|q|owner.contains_key(q));
            let Some(q) = near.next() else { continue; };
            if near.next().is_some() { continue; }
            let (dx,dy)=(p.0-q.0,p.1-q.1);
            let out=(p.0+dx,p.1+dy);
            let sides=[(p.0+dy,p.1+dx),(p.0-dy,p.1-dx)];
            if clear.contains(&out) && !sides.iter().any(|s|owner.contains_key(s)) {
                exits[owner[&q]].push((p,out,sides));
            }
        }
        Self {owner,clear,exits, halls:Cells::new(), doors:BTreeMap::new(), sides:Cells::new()}
    }

    fn candidates(&self, ids: &BTreeSet<usize>, blocked: &Cells) -> BTreeMap<Point,Frontier> {
        let mut out = BTreeMap::<Point,Frontier>::new();
        for &i in ids {
            for &(p,q,sides) in &self.exits[i] {
                if self.doors.contains_key(&p) || self.sides.contains(&p) || blocked.contains(&p) ||
                    blocked.contains(&q) || self.sides.contains(&q) ||
                    sides.iter().any(|s|self.halls.contains(s)||self.doors.contains_key(s)) ||
                    (-1..=1).any(|dx|(-1..=1).any(|dy|self.doors.contains_key(&(p.0+dx,p.1+dy)))) { continue; }
                out.entry(q).or_default().push((p,sides));
            }
        }
        out
    }

    fn link(&mut self, a: &BTreeSet<usize>, b: &BTreeSet<usize>, ha: &Cells, hb: &Cells, blocked: &Cells) -> Option<Cells> {
        if !ha.is_disjoint(hb) { return Some(ha.union(hb).copied().collect()); }
        let starts = self.candidates(a,blocked);
        let ends = self.candidates(b,blocked);
        let mut queue: Vec<_> = ha.iter().copied().chain(starts.keys().copied().filter(|p|!ha.contains(p))).collect();
        let mut prev = [None;N];
        let mut seen = [false;N];
        for &p in &queue { seen[pos(p)] = true; }
        let mut i = 0;
        while i < queue.len() {
            let p = queue[i];
            i += 1;
            if hb.contains(&p) || ends.contains_key(&p) {
                let mut path = vec![p];
                while let Some(q) = prev[pos(*path.last().unwrap())] { path.push(q); }
                let root = *path.last().unwrap();
                let rock: Cells = path.into_iter().collect();
                let start: Vec<_> = if ha.contains(&root) { vec![None] } else { starts[&root].iter().copied().map(Some).collect() };
                let end: Vec<_> = if hb.contains(&p) { vec![None] } else { ends[&p].iter().copied().map(Some).collect() };
                for &sa in &start {
                    for &sb in &end {
                        if let (Some((a,_)),Some((b,_)))=(sa,sb) {
                            if (a.0-b.0).abs().max((a.1-b.1).abs())<=1 { continue; }
                        }
                        let doors: Vec<_> = [sa,sb].into_iter().flatten().collect();
                        let close: Cells = doors.iter().flat_map(|&(_,s)|s).collect();
                        if !close.is_disjoint(&rock) || doors.iter().any(|(d,_)|close.contains(d)) { continue; }
                        self.halls.extend(&rock);
                        self.sides.extend(close);
                        self.doors.extend(doors);
                        return Some(ha.union(hb).copied().chain(rock.into_iter()).collect());
                    }
                }
            }
            for q in neighbors(p) {
                if self.clear.contains(&q) && !self.sides.contains(&q) && !blocked.contains(&q) && !seen[pos(q)] {
                    seen[pos(q)]=true;
                    prev[pos(q)]=Some(p);
                    queue.push(q);
                }
            }
        }
        None
    }

    fn walk(&self) -> Cells {
        self.owner.keys().chain(&self.halls).chain(self.doors.keys()).copied().collect()
    }
}
pub(super) fn distances(walk: &Cells, seed: Point) -> [i16;N] {
    let mut dist = [-1;N];
    dist[pos(seed)]=0;
    let mut q=VecDeque::from([seed]);
    while let Some(p)=q.pop_front() {
        for v in neighbors(p).into_iter().filter(|v|walk.contains(v)) {
            if dist[pos(v)] == -1 { dist[pos(v)]=dist[pos(p)]+1; q.push_back(v); }
        }
    }
    dist
}

fn basic_routes(rooms: &[Room], k: usize) -> Option<Routes> {
    let mut r = Routes::new(rooms);
    let empty = Cells::new();
    let mut groups = VecDeque::new();
    for g in 0..k {
        let mut room_ids: BTreeSet<_> = (0..rooms.len()).filter(|&i|rooms[i].part==g).collect();
        let first = room_ids.pop_first()?;
        let mut cur = BTreeSet::from([first]);
        let mut used = Cells::new();
        while !room_ids.is_empty() {
            let blocked = r.halls.difference(&used).copied().collect();
            used = r.link(&cur,&room_ids,&used,&empty,&blocked)?;
            let new: BTreeSet<_> = r.doors.keys().flat_map(|&p| neighbors(p))
                .filter_map(|q|r.owner.get(&q).copied()).filter(|i|room_ids.contains(i)).collect();
            if new.is_empty() { return None; }
            room_ids.retain(|i| !new.contains(i));
            cur.extend(new);
        }
        groups.push_back((cur,used));
    }
    let (mut have,mut used) = groups.pop_front()?;
    while !groups.is_empty() {
        let rest=groups.iter().flat_map(|(u,_)|u.iter().copied()).collect();
        let their_halls=groups.iter().flat_map(|(_,h)|h.iter().copied()).collect();
        r.link(&have,&rest,&used,&their_halls,&empty)?;
        let reach=distances(&r.walk(),rooms[*have.first()?].center);
        let count=groups.len();
        groups.retain(|(u,_)| {
            if reach[pos(rooms[*u.first().unwrap()].center)] >= 0 {
                have.extend(u);
                false
            } else { true }
        });
        if groups.len()==count { return None; }
        used=r.halls.iter().copied().filter(|&p|reach[pos(p)]>=0).collect();
    }
    Some(r)
}

fn add_shortcuts(r: &mut Routes, rooms: &[Room]) -> usize {
    let mut made=0;
    let empty=Cells::new();
    while made<8 {
        let walk=r.walk();
        let pts:Vec<_>=rooms.iter().map(|u|u.center).collect();
        let ds:Vec<_>=pts.iter().map(|&p|distances(&walk,p)).collect();
        let mut targets=vec![];
        for i in 0..pts.len() {
            for j in i+1..pts.len() {
                let m=l1(pts[i],pts[j]);
                let v=ds[i][pos(pts[j])];
                if v>=2*m && v-m>15 { targets.push((v-m,i,j)); }
            }
        }
        targets.sort_unstable_by(|a,b|b.cmp(a));
        let old=made;
        for (_,i,j) in targets {
            let saved=(r.halls.clone(),r.doors.clone(),r.sides.clone());
            let blocked=r.halls.iter().chain(r.doors.keys()).copied().collect();
            if r.link(&BTreeSet::from([i]),&BTreeSet::from([j]),&empty,&empty,&blocked).is_some() &&
                distances(&r.walk(),pts[i])[pos(pts[j])] < ds[i][pos(pts[j])] {
                made+=1;
                break;
            }
            (r.halls,r.doors,r.sides)=saved;
        }
        if made==old { break; }
    }
    made
}

pub(super) fn generate(seed: u64, natural: &[bool]) -> Option<(Vec<Room>,Routes,usize,usize)> {
    let k=2+Random::from_u64(seed).below(5);
    if natural.len()!=k { return None; }
    for attempt in 0..12 {
        if let Some(rooms)=pack(seed+attempt as u64*100_003,natural) {
            if let Some(mut r)=basic_routes(&rooms,k) {
                let loops=add_shortcuts(&mut r,&rooms);
                return Some((rooms,r,loops,attempt));
            }
        }
    }
    None
}

fn hall_neighbors((x,y): Point) -> [Point;4] { [(x-1,y),(x,y-1),(x,y+1),(x+1,y)] }
#[derive(Debug)]
pub(super) struct Contest(pub Vec<Point>,pub usize,pub usize,pub usize,pub usize,pub bool);

/// O(V log V) time and O(V) space, where V is all hallway/door cells.
pub(super) fn claim_routes(rooms: &[Room], r: &Routes, seed: u64) -> Option<(BTreeMap<Point,usize>,Vec<Contest>)> {
    let mut nearest: BTreeMap<_,_> = r.doors.keys().map(|&p| {
        let i=hall_neighbors(p).into_iter().find_map(|q|r.owner.get(&q)).unwrap();
        (p,rooms[*i].part)
    }).collect();
    let cells: Cells=r.halls.iter().chain(r.doors.keys()).copied().collect();
    let graph: BTreeMap<_,Vec<_>>=cells.iter().map(|&p|(p,hall_neighbors(p).into_iter().filter(|q|cells.contains(q)).collect())).collect();
    let mut queue:Vec<_>=nearest.keys().copied().collect();
    Random::from_str(&format!("{seed}:hall-junctions")).shuffle(&mut queue);
    let mut i=0;
    while i<queue.len() {
        let p=queue[i];
        i+=1;
        let group=nearest[&p];
        for &q in &graph[&p] {
            if let std::collections::btree_map::Entry::Vacant(e)=nearest.entry(q) {
                e.insert(group);
                queue.push(q);
            }
        }
    }
    if cells.len()!=nearest.len() { return None; }
    let fixed:Cells=cells.iter().copied().filter(|p|r.doors.contains_key(p)||graph[p].len()!=2).collect();
    let mut owner:BTreeMap<_,_>=fixed.iter().map(|&p|(p,nearest[&p])).collect();
    let mut seen=BTreeSet::new();
    let mut contests=vec![];
    for &start in &fixed {
        for &next in &graph[&start] {
            if seen.contains(&(start,next)) { continue; }
            let mut seq=vec![start,next];
            while !fixed.contains(seq.last().unwrap()) {
                let n=seq.len();
                seq.push(*graph[&seq[n-1]].iter().find(|&&p|p!=seq[n-2]).unwrap());
            }
            for w in seq.windows(2) { seen.extend([(w[0],w[1]),(w[1],w[0])]); }
            let (left,right)=(nearest[&seq[0]],nearest[seq.last().unwrap()]);
            let aligned=&seq[1..seq.len()-1];
            let mut cut=aligned.len();
            if !aligned.is_empty() && left!=right {
                let sequence=seq.iter().map(|p|format!("{p:?}")).collect::<Vec<_>>().join(", ");
                let mut rng=Random::from_str(&format!("{seed}:hall-contest:({sequence})"));
                let won=rng.bits(1)==1;
                cut=if won {aligned.len()/2+1} else {(aligned.len()-1)/2};
                let mut wins=1;
                while cut>0 && cut<aligned.len() && (rng.bits(1)==1)==won {
                    cut=if won {cut+1} else {cut-1};
                    wins+=1;
                }
                contests.push(Contest(seq.clone(),left,right,cut,wins,won));
            }
            for (j,&p) in aligned.iter().enumerate() { owner.insert(p,if j<cut {left} else {right}); }
        }
    }
    (owner.len()==cells.len()).then_some((owner,contests))
}

#[test]
fn exact_room_route_and_hall_ownership_parity() {
    // FNV-1a fingerprints of compact JSON produced by Python 3.12 and the
    // packaged NumPy/SciPy versions. Serialize in x-major tuple/set order.
    fn fingerprint(v: &impl serde::Serialize) -> u64 {
        serde_json::to_vec(v).unwrap().into_iter().fold(
            0xcbf2_9ce4_8422_2325,
            |fold,b|(fold ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
    }
    for (seed,mixed,retries,loops,room_hash,route_hash,claim_hash) in [
        (0, false, 0, 8, 0x6b96bf47dfcf4a5a, 0x7a0a27acc501caaa, 0xa298880b2210b274),
        (1, true, 0, 7, 0xff5dde84b7d2dc72, 0x3ed46fae85c80701, 0x1fe819a9d5260730),
        (62, false, 0, 5, 0x313f8daaf7575762, 0x04b28fc62e4ba25e, 0x5c2ca790b95c563a),
        (90, true, 0, 8, 0x6f231543b6d7f706, 0x437d9a7555c21929, 0x4357853e70cbe6ec),
        (851608275, true, 0, 6, 0xf53f05b16590a220, 0x0260961defedea0a, 0x11b49be3baaae7da),
        (43243282, false, 0, 7, 0x8a14d4029e6cc7d2, 0x70aa84e8996e2b2e, 0xf4bc60d1990410f7),
        (439999019, true, 0, 7, 0x79b8db93b47fdbcb, 0xe80fa65089b68061, 0x0c2111be272427a0),
        (379891001, false, 0, 6, 0x9b27c9b7658d5091, 0xec7941304cfbc02b, 0xe555c19362d3bf4a),
    ] {
        let natural:Vec<_>=(0..2+Random::from_u64(seed).below(5)).map(|i|!mixed||i%2==0).collect();
        let (rooms,r,made,attempt)=generate(seed,&natural).expect("witness layout must route");
        let published:Vec<_> = rooms.iter().map(|u| (u.part,u.radius,u.natural,u.base,u.center,&u.tiles)).collect();
        assert_eq!(fingerprint(&published),room_hash,"rooms seed {seed}");
        assert_eq!((attempt,made),(retries,loops),"path retries/shortcuts seed {seed}");
        let doors:Vec<_>=r.doors.iter().collect();
        assert_eq!(fingerprint(&(&r.halls,doors)),route_hash,"routes seed {seed}");
        let (owners,contests)=claim_routes(&rooms,&r,seed).expect("hallway cells must have an owner");
        let owners:Vec<_>=owners.iter().collect();
        let contests:Vec<_>=contests.iter().map(|c|(&c.0,c.1,c.2,c.3,c.4,c.5)).collect();
        assert_eq!(fingerprint(&(owners,contests)),claim_hash,"corridors seed {seed}");
    }
}
