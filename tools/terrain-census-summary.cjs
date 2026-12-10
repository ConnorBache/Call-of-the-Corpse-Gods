const lines=require("fs").readFileSync(process.argv[2],"utf8").trim().split("\n");
const runs=lines.filter(l=>l.startsWith("RESULT ")).map(l=>JSON.parse(l.slice(7)));
const ok=new Set(runs.filter(r=>r.ok).map(r=>r.seed));
const seen=new Set(), map={};
for(const line of lines.filter(l=>l.startsWith("CENSUS "))){
  const x=JSON.parse(line.slice(7));
  const seed=x.seed.match(/terrain-census-r52-\d{4}/)?.[0];
  if(!ok.has(seed))continue;
  const key=seed+":"+x.d;if(seen.has(key))throw Error("Duplicate "+key);seen.add(key);
  for(const [name,survives,milestone,biome] of x.f){
    if(!survives)continue;
    const a=map[name]??={};a[biome]=(a[biome]??0)+1;
  }
}
if(seen.size!==ok.size*40)throw Error("Floor census incomplete: "+seen.size+" floors, "+ok.size+" runs");
console.log("RANK_CENSUS "+JSON.stringify({runs:ok.size,floors:seen.size,failures:runs.filter(r=>!r.ok),features:map}));
