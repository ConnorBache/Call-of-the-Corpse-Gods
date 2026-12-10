//! HUD-only aliases. Never feed these names back into the simulation.
//! In particular “Ichor Leviathan” is both an old label and a new label, so
//! each original span is rewritten once; replacements are not scanned again.
use std::borrow::Cow;

const RENAMES: &[(&str,&str)] = &[
    // Legacy names and journal entries are projected without rewriting the stored item.
    ("Bastidion <heart>", "Corpse Fungus Heart"),
    ("Bastidion Heart", "Corpse Fungus Heart"),
    ("Bastidion heart", "Corpse Fungus Heart"),
    ("Vent Fungus <heart>", "Corpse Fungus Heart"),
    ("Vent Fungus Heart", "Corpse Fungus Heart"),
    ("Vent Fungus heart", "Corpse Fungus Heart"),
    ("Corpse Fungus <heart>", "Corpse Fungus Heart"),
    ("Corpse Fungus heart", "Corpse Fungus Heart"),
    ("Greater Ichor Leviathan","Ichor Leviathan"),
    ("Lesser Ichor Leviathan","Ichor Monster"),
    ("Ichor Leviathan","Ichor Kraken"),
    ("Short-legged Saidribee","Saidribee"),
    ("Short-Legged Saidribee","Saidribee"),
    ("Hemogoblin Bloodmancer","Hemomancer"),
    ("Teleportation Amulet","Vanish Amulet"),
    ("Amulet of Teleportation","Vanish Amulet"),
    ("Obstruction Amulet","Wall Amulet"),
    ("Amulet of Obstruction","Wall Amulet"),
];

/// O(L) for L input bytes with a fixed table. Borrow if no label changes.
pub fn present(text:&str)->Cow<'_,str> {
    if !RENAMES.iter().any(|(old,_)|text.contains(old)){return Cow::Borrowed(text);}
    let mut rest=text;
    let mut out=String::with_capacity(text.len());
    while !rest.is_empty() {
        if let Some((from,to))=RENAMES.iter().find(|(from,_)|rest.starts_with(from)) {
            out.push_str(to);
            rest=&rest[from.len()..];
        } else {
            let ch=rest.chars().next().unwrap();
            out.push(ch);
            rest=&rest[ch.len_utf8()..];
        }
    }
    Cow::Owned(out)
}

// Old saved item names and log entries keep their authored spellings.
// Only their player-facing projection uses the new tier notation.
const AMULETS: &[(&str,&str)] = &[
    ("Acid","Acid"), ("Beckoning","Beckoning"), ("Blinking","Blinking"),
    ("Discord","Discord"), ("Firebolt","Firebolt"), ("Floods","Floods"),
    ("Iceblast","Iceblast"), ("Lightning","Lightning"), ("Poison","Poison"), ("Roots","Roots"),
    ("Obstruction","Wall"), ("Teleportation","Vanish"),
];

pub(crate) fn amulet_suffix(tier:Option<u8>)->String {
    tier.map_or_else(String::new,|n|format!(" +{}",n.saturating_sub(1)))
}

fn legacy_amulet(text:&str)->Option<(bool,u8,&'static str,&str)> {
    let retired=text.starts_with("Retired ");
    let text=text.strip_prefix("Retired ").unwrap_or(text);
    let (tier,label)=if let Some(raw)=text.strip_prefix("Tier ") {
        let (tier,name)=raw.split_once(' ')?;
        (tier.parse().ok()?,name)
    }else{(1,text)};
    let name=label.strip_prefix("Amulet of ")?;
    AMULETS.iter().find_map(|&(old,new)|{
        let suffix=name.strip_prefix(old)?;
        if suffix.starts_with(|c:char|c.is_alphanumeric()||c=='_'){return None;}
        Some((retired,tier,new,suffix))
    })
}

pub(crate) fn amulet_base(label:&str)->Option<String> {
    let (_,_,stem,rest)=legacy_amulet(label)?;
    rest.is_empty().then(||format!("{stem} Amulet"))
}

pub(crate) fn amulet_item(label:&str)->Option<String> {
    let (retired,tier,stem,rest)=legacy_amulet(label)?;
    let prefix=if retired{"Retired "}else{""};
    Some(format!("{prefix}{stem} Amulet{}{rest}",amulet_suffix(Some(tier))))
}

/// Rewrite only the projection of known ledger names. Source Run.log bytes,
/// replay digests, and non-amulet entries are untouched even in old saves.
pub(crate) fn amulet_chronicle(text:&str)->Cow<'_,str> {
    if !text.contains("Amulet of "){return Cow::Borrowed(text);}
    if let Some((retired,tier,stem,rest))=text.strip_prefix("You pick up ").and_then(legacy_amulet) {
        let prefix=if retired{"retired "}else{""};
        let article=if !retired&&stem.starts_with(['A','E','I','O','U']){"an"}else{"a"};
        return Cow::Owned(format!("You picked up {article} {prefix}{} amulet{}{rest}",
            stem.to_ascii_lowercase(),amulet_suffix(Some(tier))));
    }
    let mut out=String::new();
    let mut rest=text;
    while !rest.is_empty() {
        if let Some((retired,tier,stem,tail))=legacy_amulet(rest){
            if retired{out.push_str("Retired ");}
            out.push_str(stem);
            out.push_str(" Amulet");
            out.push_str(&amulet_suffix(Some(tier)));
            rest=tail;
        }else{
            let ch=rest.chars().next().unwrap();
            out.push(ch);
            rest=&rest[ch.len_utf8()..];
        }
    }
    Cow::Owned(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fungus_heart_names_cover_legacy_and_current_spelling_without_renaming_species() {
        for old in ["Bastidion <heart>", "Bastidion Heart", "Bastidion heart", "Vent Fungus <heart>",
                    "Corpse Fungus <heart>", "Corpse Fungus Heart"] {
            assert_eq!(present(&format!("Blessed {old} (marked)")), "Blessed Corpse Fungus Heart (marked)");
        }
        assert_eq!(present("Bastidion from a vent; Giant Rat <heart>."), "Bastidion from a vent; Giant Rat <heart>.");
    }

    #[test]
    fn fungus_heart_drop_is_named_on_floor_inspector_pack_and_pickup_chronicle() {
        use corpse_core::{GroundItem, inventory, population};
        let mut r = crate::non_euclidean_ui::tests::scene();
        r.simulation_revision = 52.0.into();
        r.player.stats.perception = 100.;
        r.inventory.clear();
        r.offers.clear();
        let (x, y) = (11, 12);
        let f = r.floor_mut().unwrap();
        f.substrates = vec!["sand".into(); f.tiles.len()].into();
        let depth = r.depth;
        let mut fungus = population::create_actor_revision("bastidion", 901., x as f64, y as f64, false, 52.).unwrap();
        fungus.name = "Bastidion".into(); // A historical saved actor.
        let heart = inventory::dropped_heart(&r, &fungus, 902.).unwrap();
        let stored = corpse_core::revision50_item_knowledge::display_name(&r, &heart);
        assert_eq!(inventory::heart_creature_type(&heart).as_deref(), Some("Bastidion"));
        assert_eq!(crate::pack::floor_panel_name(&r, &heart), "Corpse Fungus Heart");
        r.ground_at_mut(depth).clear();
        r.ground_at_mut(depth).push(GroundItem { x: x as f64, y: y as f64, item: heart.clone(), ..Default::default() });
        assert_eq!(crate::inspection_ui::observe_tile(&r, x, y).scene, "A corpse fungus heart lies on the sand.");
        r.player.x = x as f64;
        r.player.y = y as f64;
        assert_eq!(inventory::collect_underfoot(&mut r, 100.).unwrap(), 1);
        let carried = &r.inventory[0];
        assert_eq!(carried, &heart);
        assert_eq!(crate::pack::displayed_name(&r, carried), "Corpse Fungus Heart");
        let raw = format!("You pick up {stored}.");
        assert!(r.log.contains(&raw));
        assert_eq!(crate::chronicle::present(&raw), "You pick up Corpse Fungus Heart.");
    }

    #[test]
    fn hud_rename_leviathan_chain_only_rewrites_original_spans() {
        assert_eq!(present("Greater Ichor Leviathan meets Ichor Leviathan and Lesser Ichor Leviathan"),
            "Ichor Leviathan meets Ichor Kraken and Ichor Monster");
        assert_eq!(present("Blessed Greater Ichor Leviathan <heart> (marked)"),"Blessed Ichor Leviathan <heart> (marked)");
        assert_eq!(present("Mercuria’s Short-legged Saidribee"),"Mercuria’s Saidribee");
    }
}
