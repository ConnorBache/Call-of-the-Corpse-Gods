import fs from "node:fs";
import vm from "node:vm";
import assert from "node:assert/strict";

const html=fs.readFileSync(process.argv[2],"utf8");
const scripts=[...html.matchAll(/<script[^>]*>([\s\S]*?)<\/script>/g)].map(m=>m[1]);
const catalog=JSON.parse(scripts[0]);
assert.equal(new Set(catalog.rows.map(r=>r.id)).size,catalog.rows.length);
for(const kind of ["Inspect (tile)","Inspect (creature)","Ability Right Click","Names","Items","Bestiary","Menus and HUD","Chronicle"])
 assert(catalog.rows.some(row=>row.kind===kind),kind);
assert(catalog.rows.find(row=>row.id==="ability.shrail-fight-long.description").old.includes("3%"));
assert(catalog.rows.some(row=>row.old==="Reality warps around this portal."));
assert(catalog.rows.some(row=>row.old==="Ichor Kraken"));
assert(catalog.rows.some(row=>row.old==="Vanish Amulet"));

class Element {
 constructor(tag="div"){this.tag=tag;this.children=[];this.value="";this.checked=false;this.listeners={};this.classList={toggle(){}};}
 append(...nodes){this.children.push(...nodes);}
 replaceChildren(...nodes){this.children=nodes;}
 addEventListener(key,fn){this.listeners[key]=fn;}
 click(){return this.onclick?.();}
 remove(){}
 scrollIntoView(){}
 find(tag){if(this.tag===tag)return this;for(const x of this.children){const hit=x.find(tag);if(hit)return hit;}}
}
const elements=new Map();
const el=id=>{if(!elements.has(id))elements.set(id,new Element());return elements.get(id);};
el("catalog").textContent=scripts[0];
let exported;
const cache=new Map();
const ctx=vm.createContext({document:{getElementById:el,createElement:t=>new Element(t),body:new Element()},
 localStorage:{getItem:k=>cache.get(k),setItem:(k,v)=>cache.set(k,v)},
 Blob,URL:{createObjectURL:b=>{exported=b;return "blob:test";},revokeObjectURL(){}},setTimeout(){}});
vm.runInContext(scripts[1],ctx);
const run=s=>vm.runInContext(s,ctx);
assert.equal(el("results").children.length,24);
el("kind").value="Ability Right Click";el("kind").listeners.change();
el("query").value="fight long";el("query").listeners.input();
assert.equal(el("results").children.length,1);
const a=el("results").children[0], f=a.find("textarea");f.value="Test replacement.";f.listeners.input();
assert.equal(run("edits.size"),1);
el("query").value="wrongspace";el("query").listeners.input();
el("kind").value="Inspect (tile)";el("kind").listeners.change();
assert(el("results").children.some(row=>row.find("textarea")));
const f2=el("results").children[0].find("textarea");f2.value="Second replacement.";f2.listeners.input();
el("download").click();
const changes=JSON.parse(await exported.text());
assert.equal(changes.changes.length,2,"Export must include edits hidden by filters");
assert.equal(changes.changes[0].new,"Test replacement.");
assert(changes.changes[0].old.includes("3%"));
ctx.imported=changes;
assert.equal(run("decodeEdits(imported).size"),2);
ctx.stale=structuredClone(changes);ctx.stale.changes[0].old="Stale original.";
assert.throws(()=>run("decodeEdits(stale)"),/changed original/);
el("import").files=[{text:async()=>JSON.stringify(changes)}];
await el("import").onchange();
assert.match(el("message").textContent,/No conflicts/);
assert.equal(run("edits.size"),2);
console.log("Verified categories, authoritative examples, search, editing, cross-filter export, round-trip and stale import rejection.");
