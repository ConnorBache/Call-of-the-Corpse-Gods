import fs from "node:fs";
import vm from "node:vm";
import assert from "node:assert/strict";

const html=fs.readFileSync(process.argv[2],"utf8");
const scripts=[...html.matchAll(/<script[^>]*>([\s\S]*?)<\/script>/g)].map(m=>m[1]);
const catalog=JSON.parse(scripts[0]);
const rat=catalog.profiles.find(m=>m.id==="rat");
const boss=catalog.profiles.find(m=>m.id==="flesh-administrator");
assert.equal(new Set(catalog.profiles.map(r=>r.id)).size,catalog.profiles.length);
assert(catalog.profiles.length>=83);
assert.equal(rat.profiles[0].body.stats.max_hp,40);
assert.deepEqual(rat.appearances[0].game_floors,[1,2]);
assert.deepEqual(boss.appearances[0].game_floors,[20]);
assert(catalog.profiles.every(m=>m.appearances.length&&m.profiles.length));

class Element {
 constructor(tag="div"){this.tag=tag;this.children=[];this.attrs={};this.value="";this.checked=false;this.listeners={};}
 append(...nodes){this.children.push(...nodes);}
 replaceChildren(...nodes){this.children=nodes;}
 addEventListener(key,fn){this.listeners[key]=fn;}
 setAttribute(k,v){this.attrs[k]=v;}
 setCustomValidity(){}
 click(){return this.onclick?.();}
 remove(){}
 find(fn){return fn(this)?this:this.children.map(c=>c.find(fn)).find(Boolean);}
}
let downloaded, state;
function app(initialCache=new Map()) {
 const elements=new Map(), el=id=>{if(!elements.has(id))elements.set(id,new Element());return elements.get(id);};
 el("catalog").textContent=scripts[0];
 const ctx=vm.createContext({
  document:{getElementById:el,createElement:t=>new Element(t),createTextNode:text=>Object.assign(new Element("#text"),{textContent:text}),body:new Element()},
  localStorage:{getItem:k=>initialCache.get(k),setItem:(k,v)=>initialCache.set(k,v)},
  Blob,URL:{createObjectURL:b=>{downloaded=b;return "blob:mock";},revokeObjectURL(){}},setTimeout(){},confirm:()=>true
 });
 vm.runInContext(scripts[1],ctx);
 return {el,ctx,eval:s=>vm.runInContext(s,ctx)};
}
function search(term){state.el("query").value=term;state.el("query").listeners.input();}
function tab(name){state.el("editor").find(x=>x.tag==="button"&&x.textContent===name).click();}
function input(name){return state.el("editor").find(x=>x.attrs["aria-label"]===name+" replacement");}
function edit(name,value){const f=input(name);f.value=value;f.oninput();}
async function importPack(p){state.el("import").files=[{text:async()=>JSON.stringify(p)}];await state.el("import").onchange();}
state=app();
search("giant rat");tab("Stats");edit("Maximum HP","55");
search("flesh administrator");tab("Appearances");edit("Game floors","18,20");
state.el("export").click();
const pack=JSON.parse(await downloaded.text());
assert.equal(pack.changes.length,2);
assert.equal(pack.changes.find(e=>e.id==="rat").replacement[0].body.stats.max_hp,55);
assert.deepEqual(pack.changes.find(e=>e.id==="flesh-administrator").replacement[0].game_floors,[18,20]);
state=app();
await importPack(pack);
assert.match(state.el("message").textContent,/Imported 2 change/);
search("giant rat");tab("Stats");assert.equal(input("Maximum HP").value,"55");
const reject=structuredClone(pack);reject.changes[1].original=null;
await importPack(reject);assert.match(state.el("message").textContent,/No edits were imported/);
edit("Maximum HP","66");await importPack(pack);
assert.match(state.el("message").textContent,/1 local conflict/);
assert.equal(input("Maximum HP").value,"66");
console.log(`${catalog.profiles.length} monster profiles; search, stat and appearance edits, filtered bulk export, fresh import, stale-original rejection and draft conflicts passed.`);
