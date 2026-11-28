#!/usr/bin/env python3
"""Build the offline editor from reviewed text surfaces and a native snapshot."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import subprocess

ROOT = Path(__file__).resolve().parents[2]
UI = "crates/corpse-desktop/src/"
ASSETS = "crates/corpse-desktop/assets/"
CORE = "crates/corpse-core/src/"
# Ignore Rust comments and quoted character literals; keep string offsets for provenance.
LEX = re.compile(r'/\*.*?\*/|//[^\n]*|"(?:\\.|[^"\\])*"|\'(?:\\.|[^\'\\\n])\'', re.S)
STRING = r'"(?:\\.|[^"\\])*"'

def decode(literal):
    return json.loads(literal)

def index(runtime):
    rows = {r["id"]: r for r in runtime}
    if len(rows) != len(runtime):
        raise ValueError("Duplicate native export identity")
    def add(kind, key, label, old, source, template=False):
        if not isinstance(old, str) or not old.strip():
            return
        ident = f"{kind.lower().replace(' ', '-')}:{key}"
        if ident in rows:
            raise ValueError(f"Duplicate {ident}")
        rows[ident] = dict(id=ident, kind=kind, label=label, old=old, source=source, template=template)

    def read(path):
        return (ROOT / path).read_text(encoding="utf-8")

    def loc(path, src, at):
        return f"{path}:{src.count(chr(10), 0, at)+1}"

    def portion(path, start, end):
        src = read(path)
        a=src.index(start)
        return src, a, src.index(end, a+len(start))

    def strings(kind, path, start, end, label, predicate):
        src, a, b = portion(path, start, end)
        counts = {}
        for m in LEX.finditer(src, a, b):
            lit=m.group()
            if not lit.startswith('"'):
                continue
            try:
                val=decode(lit)
            except ValueError:
                continue
            if not predicate(val):
                continue
            token=hashlib.sha256(val.encode()).hexdigest()[:12]
            counts[token]=counts.get(token,0)+1
            add(kind, f"{label}/{token}/{counts[token]}", label, val, loc(path,src,m.start()),
                template="{" in val or val!=val.strip())

    p=UI+"inspection_ui.rs"
    src,a,b=portion(p,"let (name, scene, memory) = match key", "let scene = if o.current")
    for m in re.finditer(rf'({STRING})\s*=>\s*\(\s*({STRING})\s*,\s*({STRING})\s*,\s*({STRING})',src[a:b],re.S):
        key,label,live,memory=map(decode,m.groups())
        if not live:
            continue
        add("Inspect (tile)",f"{key}.live",label,live,loc(p,src,a+m.start(3)))
        add("Inspect (tile)",f"{key}.memory",f"{label} · remembered phrase",memory,loc(p,src,a+m.start(4)),True)

    prose=lambda t: " " in t and bool(re.search(r"[A-Za-z]{3}",t)) and not re.fullmatch(r"[#A-Fa-f0-9]+",t)
    strings("Inspect (tile)",p,"if enduring_feature {\n        details.push","TerrainCopy { name, lone: scene",
        "Terrain overlays and memory",prose)
    strings("Inspect (tile)",p,"impl TileSpace {","fn feature_description_off_footer",
        "Portal and Wrongspace wording",prose)
    strings("Inspect (tile)",p,"impl<'a> TileStack<'a>","fn scene_motion(",
        "Tile sentence templates",prose)
    strings("Inspect (creature)",p,"fn dream_tile_scene(","pub fn hover_available",
        "Dreamwalking and creature actions",prose)
    strings("Inspect (creature)",p,"fn flavor(a:","fn gas_label(",
        "Special creature flavor",lambda s: prose(s) and "." in s)
    strings("Inspect (tile)",p,"fn observed_feature_card(","struct TileStack",
        "Landmark hover",lambda s: prose(s) and "." in s)
    pp=UI+"portal_ui.rs"
    src=read(pp)
    m=re.search(rf'INSPECTOR_SCENE: &str = ({STRING})',src)
    add("Inspect (tile)","portal.empty","Empty portal",decode(m[1]),loc(pp,src,m.start(1)))

    name_source=read(UI+"display_names.rs").split("#[cfg(test)]")[0]
    names={decode(x):decode(y) for x,y in re.findall(rf'\(({STRING})\s*,\s*({STRING})\)',name_source)}
    def shown(name):
        pat="|".join(map(re.escape,sorted(names,key=len,reverse=True)))
        return re.sub(pat,lambda m:names[m[0]],name)
    f=ASSETS+"inspection-copy-v48.json"
    data=json.loads(read(f))
    for row in data["authored"]:
        add("Inspect (creature)",f'{row["id"]}.flavor', shown(row["name"]),
            row["description"],f'{f} · authored/{row["id"]}/description')
    for row in data["special"]:
        for field in ("description","zero"):
            key=row["name"]
            add("Inspect (creature)",f"{key}.{field}",f"{shown(key)} · {'zero energy' if field=='zero' else 'flavor'}",
                row[field],f"{f} · special/{key}/{field}")
    for i,line in enumerate(data["wendigo"],1):
        add("Inspect (creature)",f"wendigo.{i}",f"Wendigo · form {i}",line,f"{f} · wendigo/{i-1}")
    f=ASSETS+"manual.json"
    for row in json.loads(read(f))["entries"]:
        key=row["id"]; title=shown(row["name"]); source=f"{f} · entries/{key}"
        add("Names",f"creature.{key}",f"Bestiary · {title}",title,f"{source}/name")
        for field in ("description","naturalHistory"):
            add("Bestiary",f"{key}.{field}",title,row.get(field),f"{source}/{field}")
        for i,form in enumerate(row.get("forms",[])):
            add("Bestiary",f"{key}.form.{i}",f"{title} · {form['label']}",form.get("description"),f"{source}/forms/{i}")
    f=UI+"pack.rs"
    src,a,b=portion(f,"fn supply_note(","fn describe_potion(")
    for m in re.finditer(rf'(?m)^\s*({STRING})(?:\|{STRING})?\s*=>\s*(?:return format!\()?\s*({STRING})',src[a:b]):
        key,copy=decode(m[1]),decode(m[2])
        if key in ("freezing","discord"):
            continue
        add("Items",f"potion.{key}",f"{key.title()} potion · short description",copy,loc(f,src,a+m.start(2)),"{" in copy)

    f=UI+"creature_hover.rs"
    strings("Inspect (creature)",f,"pub const","pub fn describe(",
        "Signature and threat labels",lambda s: prose(s) and not s.startswith("The creature responsible"))
    src=read(f)
    admin=re.search(rf'({STRING})',src[src.index('"The creature responsible'):])
    at=src.index('"The creature responsible')
    add("Inspect (creature)","flesh-administrator.current","Flesh Administrator · current flavor",
        decode(admin[1]),loc(f,src,at))
    strings("Inspect (creature)",f,"pub fn describe(","rows.dedup();",
        "Creature card mechanics",prose)
    strings("Chronicle",CORE+"travel.rs","fn log_floor_transition","fn depth_view",
        "Travel messages",lambda s: s.startswith(("You ","Floor ")))
    f=UI+"menu_ui.rs"
    src,a,b=portion(f,"const ALL_ITEMS:","pub const ITEMS:")
    for m in re.finditer(rf'label:\s*({STRING})',src[a:b]):
        label=decode(m[1])
        if label.startswith("PLAY FROM"):
            continue
        add("Menus and HUD","main."+label.lower().replace(" ","-"),"Main menu",label,loc(f,src,a+m.start(1)))
    strings("Menus and HUD",UI+"game_hud.rs","pub const NAV:","#[derive(Clone, Debug, Default",
        "Navigation labels",lambda s: bool(re.fullmatch(r"[A-Z][a-z]+(?: [A-Za-z]+)*|\?",s)))
    for row in rows.values():
        row.setdefault("template",False)
    return sorted(rows.values(),key=lambda r:(r["kind"],r["label"].casefold(),r["id"]))

def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--runtime",type=Path,required=True)
    p.add_argument("--output",type=Path,required=True)
    args=p.parse_args()
    commit=subprocess.check_output(["git","rev-parse","HEAD"],cwd=ROOT,text=True).strip()
    if not re.fullmatch(r"[0-9a-f]{40}",commit):
        raise ValueError("Invalid source revision")
    data={"schema":1,"source_commit":commit,"rows":index(json.loads(args.runtime.read_text()))}
    payload=json.dumps(data,ensure_ascii=True,separators=(",",":")).replace("<","\\u003c")
    shell=Path(__file__).with_name("editor.html").read_text(encoding="utf-8")
    assert shell.count("__CORPSE_CATALOG__")==1
    args.output.write_text(shell.replace("__CORPSE_CATALOG__",payload),encoding="utf-8")
    from collections import Counter
    print(dict(sorted(Counter(r["kind"] for r in data["rows"]).items())))

if __name__=="__main__":
    main()
