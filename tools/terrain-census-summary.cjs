const fs=require('fs');const lines=fs.readFileSync(process.argv[2],'utf-8').split('\n');
const get=(p)=>lines.filter(l=>l.startsWith(p)).map(l=>JSON.parse(l.slice(p.length)));
const results=get('RESULT '), good=new Set(results.filter(x=>x.ok).map(x=>x.seed));
const perRun={}, kinds={}, outposts={}, unique=new Set();
function inc(x,k){x[k]=(x[k]||0)+1;}
for (const row of get('CENSUS ')){
 const seed=row.seed.match(/terrain-census-r52-\d{4}/)?.[0]; if(!good.has(seed))continue;
 const key=seed+':'+row.d; if(unique.has(key))throw Error('Duplicate '+key);unique.add(key);
 const run=perRun[seed]??={};
 function count(k,biome,bonus){
  const a=kinds[k]??={count:0,bonus:0,biome:{},depth:{}};
  a.count++;if(bonus)a.bonus++;inc(a.biome,biome);inc(a.depth,row.d);
  const c=run[k]??={n:0,first:row.d};c.n++;c.first=Math.min(c.first,row.d);
 }
 let waterfalls=0;
 for(const [kind,installed,bonus,biome,eel,garrison] of row.f){
  if(!installed)continue;count(kind,biome,bonus);
  if(garrison.length){const t=outposts[kind]??={members:0,rosters:{}};t.members+=garrison.length;if(kind!=='hemogoblin outpost')inc(t.rosters,[...new Set(garrison)].sort().join('/'));}
  if(kind==='puddle')count(eel?'puddle with eel':'empty puddle',biome,bonus);
  if(kind==='waterfall')waterfalls++;
 }
 for(let n=waterfalls;n<row.waterfalls;n++)count('waterfall','not a room-feature slot',false);
 for(const [liquid,,biome] of row.l)count('lake: '+liquid,biome,false);
}
if(unique.size!==good.size*40)throw Error('Incomplete accepted floor census');
if(results.length!==40 || new Set(results.map(r=>r.seed)).size!==40)throw Error('Expected 40 distinct seeds');
for(const k of Object.keys(kinds)){
 const seeds=Object.values(perRun).map(r=>r[k]).filter(Boolean);
 Object.assign(kinds[k],{hit:seeds.length,twoplus:seeds.filter(a=>a.n>=2).length,first:seeds.map(x=>x.first).sort((a,b)=>a-b)});
}
console.log('FEATURE_CENSUS '+JSON.stringify({runs:good.size,floors:unique.size,failures:results.filter(x=>!x.ok),kinds,outposts}));
