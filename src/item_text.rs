//! `ItemStack.getDisplayName`, `getRarity` and `getTooltip` with the item
//! overrides that do not read NBT (`ItemPotion`, `ItemMonsterPlacer`,
//! `ItemRecord`, `ItemEnchantedBook`, `ItemAppleGold`), and
//! `GuiScreen.renderToolTip`'s colouring.

use crate::item::Stack;
use crate::item_data::{EGGS, ENCHANTMENTS, NAMES};
use crate::lang::Lang;

fn entry(s: &Stack) -> Option<&'static (u16, i32, i8, &'static str, u8, f32)> {
    NAMES
        .iter()
        .find(|e| e.0 == s.id && e.1 == s.meta)
        .or_else(|| NAMES.iter().find(|e| e.0 == s.id))
}

/// `getUnlocalizedName(stack)`
pub fn unlocalized(s: &Stack) -> Option<&'static str> {
    entry(s).map(|e| e.3)
}

/// The creative tab of the item, -1 for none.
pub fn creative_tab(id: crate::item::ItemId) -> i8 {
    NAMES.iter().find(|e| e.0 == id).map_or(-1, |e| e.2)
}

/// `GameSettings.advancedItemTooltips` (F3+H), read by every tooltip.
static ADVANCED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn set_advanced(on: bool) {
    ADVANCED.store(on, std::sync::atomic::Ordering::Relaxed);
}

pub fn advanced() -> bool {
    ADVANCED.load(std::sync::atomic::Ordering::Relaxed)
}

/// `ItemDye.dyeColorNames`
const DYE_NAMES: [&str; 16] = [
    "black", "red", "green", "brown", "blue", "purple", "cyan", "silver", "gray", "pink", "lime",
    "yellow", "lightBlue", "magenta", "orange", "white",
];

fn int_array(t: &crate::world::anvil::Nbt, k: &str) -> Vec<i32> {
    match t.get(k) {
        Some(crate::world::anvil::Nbt::IntArray(v)) => v.clone(),
        _ => Vec::new(),
    }
}

/// `ItemFireworkCharge.addExplosionInfo`
fn explosion_info(e: &crate::world::anvil::Nbt, lang: &Lang, v: &mut Vec<String>) {
    let ty = e.int("Type").unwrap_or(0) as i8;
    if (0..=4).contains(&ty) {
        v.push(tr(lang, &format!("item.fireworksCharge.type.{ty}")));
    } else {
        v.push(tr(lang, "item.fireworksCharge.type"));
    }
    let names = |c: &[i32]| -> String {
        c.iter()
            .map(|c| match crate::crafting::DYE_COLORS.iter().position(|d| d == c) {
                Some(i) => lang.get(&format!("item.fireworksCharge.{}", DYE_NAMES[i])).to_string(),
                None => lang.get("item.fireworksCharge.customColor").to_string(),
            })
            .collect::<Vec<_>>()
            .join(", ")
    };
    let c = int_array(e, "Colors");
    if !c.is_empty() {
        v.push(names(&c));
    }
    let f = int_array(e, "FadeColors");
    if !f.is_empty() {
        v.push(format!("{} {}", lang.get("item.fireworksCharge.fadeTo"), names(&f)));
    }
    if e.int("Trail").unwrap_or(0) != 0 {
        v.push(lang.get("item.fireworksCharge.trail").to_string());
    }
    if e.int("Flicker").unwrap_or(0) != 0 {
        v.push(lang.get("item.fireworksCharge.flicker").to_string());
    }
}

fn tr(lang: &Lang, k: &str) -> String {
    lang.get(k).trim().to_string()
}

/// `Item.getItemStackDisplayName`
pub fn display_name(s: &Stack, lang: &Lang) -> String {
    // ItemStack.getDisplayName: the display.Name tag first
    if let Some(n) = s.custom_name() {
        return n;
    }
    match s.id {
        373 => return potion_name(s, lang),
        // ItemEditableBook.getItemStackDisplayName: the title
        387 => {
            if let Some(t) = s.nbt().and_then(|t| t.string("title").map(|x| x.to_string())) {
                return t;
            }
        }
        383 => {
            let mut n = tr(lang, "item.monsterPlacer.name");
            if let Some((_, e, _, _)) = EGGS.iter().find(|e| e.0 == s.meta) {
                n = format!("{} {}", n, lang.get(&format!("entity.{e}.name")));
            }
            return n;
        }
        _ => {}
    }
    match unlocalized(s) {
        Some(k) => tr(lang, &format!("{k}.name")),
        None => crate::item::display_name(s),
    }
}

/// `ItemPotion.getItemStackDisplayName`
fn potion_name(s: &Stack, lang: &Lang) -> String {
    if s.meta == 0 {
        return tr(lang, "item.emptyPotion.name");
    }
    let mut pre = String::new();
    if s.meta & 16384 != 0 {
        pre = format!("{} ", tr(lang, "potion.prefix.grenade"));
    }
    let fx = crate::potion::effects_of(s.meta, false);
    if let Some(e) = fx.first() {
        return pre + &tr(lang, &format!("{}.postfix", e.potion().name));
    }
    let p = crate::potion::PREFIXES[crate::potion::prefix_index(s.meta)];
    format!("{} {}", tr(lang, p), tr(lang, "item.potion.name"))
}

/// `EnumRarity` index: common, uncommon, rare, epic.
pub fn rarity(s: &Stack) -> u8 {
    let base = entry(s).map_or(0, |e| e.4);
    match s.id {
        // ItemAppleGold and ItemRecord ignore enchantments
        322 | 2256..=2267 => base,
        // ItemEnchantedBook: stored enchantments make it uncommon
        403 if !s.enchantments().is_empty() => 1,
        // Item.getRarity
        _ if s.is_enchanted() => 2,
        _ => base,
    }
}

/// `EnumRarity.rarityColor`
pub fn rarity_color(r: u8) -> char {
    ['f', 'e', 'b', 'd'][r as usize & 3]
}

/// `ItemStack.DECIMALFORMAT` (`#.###`)
pub fn decimal(v: f64) -> String {
    let s = format!("{:.3}", v);
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" {
        "0".into()
    } else {
        s.to_string()
    }
}

/// `StringUtils.ticksToElapsedTime`
pub fn elapsed(ticks: i32) -> String {
    let s = ticks / 20;
    let m = s / 60;
    let s = s % 60;
    if s < 10 {
        format!("{m}:0{s}")
    } else {
        format!("{m}:{s}")
    }
}

/// `Enchantment.getTranslatedName`
pub fn enchantment_name(id: i32, lvl: i32, lang: &Lang) -> String {
    let n = ENCHANTMENTS
        .iter()
        .find(|e| e.0 == id)
        .map_or("enchantment.unknown", |e| e.1);
    format!(
        "{} {}",
        lang.get(n),
        lang.get(&format!("enchantment.level.{lvl}"))
    )
}

const RECORDS: [&str; 12] = [
    "13", "cat", "blocks", "chirp", "far", "mall", "mellohi", "stal", "strad", "ward", "11", "wait",
];

fn attr_name(a: crate::potion::Attr) -> &'static str {
    use crate::potion::Attr;
    match a {
        Attr::MaxHealth => "generic.maxHealth",
        Attr::MovementSpeed => "generic.movementSpeed",
        Attr::AttackDamage => "generic.attackDamage",
    }
}

fn modifier_line(lang: &Lang, op: i32, amount: f64, attr: &str) -> Option<String> {
    let shown = if op == 1 || op == 2 {
        amount * 100.0
    } else {
        amount
    };
    let name = lang.get(&format!("attribute.name.{attr}")).to_string();
    if amount > 0.0 {
        Some(format!(
            "\u{a7}9{}",
            lang.format(
                &format!("attribute.modifier.plus.{op}"),
                &[decimal(shown), name]
            )
        ))
    } else if amount < 0.0 {
        Some(format!(
            "\u{a7}c{}",
            lang.format(
                &format!("attribute.modifier.take.{op}"),
                &[decimal(-shown), name]
            )
        ))
    } else {
        None
    }
}

/// `ItemStack.getTooltip(player, false)`
pub fn tooltip(s: &Stack, lang: &Lang) -> Vec<String> {
    tooltip_with(s, lang, advanced())
}

/// `ItemStack.getTooltip(player, advanced)`
pub fn tooltip_with(s: &Stack, lang: &Lang, adv: bool) -> Vec<String> {
    let mut v = Vec::new();
    let mut name = display_name(s, lang);
    if s.custom_name().is_some() {
        name = format!("\u{a7}o{name}\u{a7}r");
    }
    if adv {
        let mut close = "";
        if !name.is_empty() {
            name.push_str(" (");
            close = ")";
        }
        if crate::item::has_subtypes(s.id) {
            name = format!("{name}#{:04}/{}{close}", s.id, s.meta);
        } else {
            name = format!("{name}#{:04}{close}", s.id);
        }
    } else if s.custom_name().is_none() && s.id == 358 {
        name = format!("{name} #{}", s.meta);
    }
    v.push(name);
    // Item.addInformation
    match s.id {
        // ItemEditableBook.addInformation: the author
        387 => {
            if let Some(a) = s.nbt().and_then(|t| t.string("author").map(|x| x.to_string())) {
                v.push(format!("\u{a7}7{}", lang.format("book.byAuthor", &[a])));
            }
        }
        373 if s.meta != 0 => {
            let fx = crate::potion::effects_of(s.meta, false);
            let mut mods = Vec::new();
            if fx.is_empty() {
                v.push(format!("\u{a7}7{}", tr(lang, "potion.empty")));
            }
            for e in &fx {
                let p = e.potion();
                let mut t = tr(lang, p.name);
                if let Some((attr, _, base, op)) = p.modifier {
                    mods.push((attr_name(attr), p.modifier_amount(e.amplifier, base), op));
                }
                if e.amplifier > 0 {
                    t = format!(
                        "{} {}",
                        t,
                        tr(lang, &format!("potion.potency.{}", e.amplifier))
                    );
                }
                if e.duration > 20 {
                    let d = if e.duration_max {
                        "**:**".to_string()
                    } else {
                        elapsed(e.duration)
                    };
                    t = format!("{t} ({d})");
                }
                v.push(format!("\u{a7}{}{t}", if p.bad { 'c' } else { '7' }));
            }
            if !mods.is_empty() {
                v.push(String::new());
                v.push(format!("\u{a7}5{}", lang.get("potion.effects.whenDrank")));
                for (attr, amount, op) in mods {
                    if let Some(l) = modifier_line(lang, op, amount, attr) {
                        v.push(l);
                    }
                }
            }
        }
        // ItemMap.addInformation
        358 if adv => match crate::map::known_scale(s.meta as i32) {
            None => v.push("Unknown map".into()),
            Some(sc) => {
                v.push(format!("Scaling at 1:{}", 1 << sc));
                v.push(format!("(Level {sc}/4)"));
            }
        },
        // ItemFirework.addInformation
        401 => {
            if let Some(f) = s.nbt().as_ref().and_then(|t| t.get("Fireworks")) {
                if let Some(fl) = f.int("Flight") {
                    v.push(format!("{} {}", lang.get("item.fireworks.flight"), fl as i8));
                }
                for e in f.list("Explosions") {
                    let mut x = Vec::new();
                    explosion_info(e, lang, &mut x);
                    for (i, l) in x.into_iter().enumerate() {
                        v.push(if i == 0 { l } else { format!("  {l}") });
                    }
                }
            }
        }
        // ItemFireworkCharge.addInformation
        402 => {
            if let Some(e) = s.nbt().as_ref().and_then(|t| t.get("Explosion")) {
                explosion_info(e, lang, &mut v);
            }
        }
        2256..=2267 => {
            let r = RECORDS[(s.id - 2256) as usize];
            v.push(format!(
                "\u{a7}7{}",
                lang.get(&format!("item.record.{r}.desc"))
            ));
        }
        _ => {}
    }
    for (id, lvl) in s.enchantments() {
        v.push(enchantment_name(id, lvl, lang));
    }
    // display.color and display.Lore
    if let Some(t) = s.nbt() {
        if let Some(d) = t.get("display") {
            if let Some(c) = d.int("color") {
                if adv {
                    v.push(format!("Color: #{:X}", c as i32));
                } else {
                    v.push(format!("\u{a7}o{}", lang.get("item.dyed")));
                }
            }
            for l in d.list("Lore") {
                if let crate::world::anvil::Nbt::String(x) = l {
                    v.push(format!("\u{a7}5\u{a7}o{x}"));
                }
            }
        }
    }
    // getAttributeModifiers: the weapon damage, with Sharpness
    let atk = entry(s).map_or(0.0, |e| e.5) as f64;
    if atk != 0.0 {
        v.push(String::new());
        let sharp = s
            .enchantments()
            .iter()
            .find(|e| e.0 == 16)
            .map_or(0.0, |e| e.1 as f32 * 1.25);
        if let Some(l) = modifier_line(lang, 0, atk + sharp as f64, "generic.attackDamage") {
            v.push(l);
        }
    }
    v
}

/// `GuiScreen.renderToolTip`: the first line in the rarity colour, the
/// rest grey.
pub fn render_lines(s: &Stack, lang: &Lang) -> Vec<String> {
    let c = rarity_color(rarity(s));
    tooltip(s, lang)
        .into_iter()
        .enumerate()
        .map(|(i, l)| {
            if i == 0 {
                format!("\u{a7}{c}{l}")
            } else {
                format!("\u{a7}7{l}")
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats() {
        assert_eq!(decimal(7.0), "7");
        assert_eq!(decimal(8.25), "8.25");
        assert_eq!(decimal(0.15000000596046448), "0.15");
        assert_eq!(elapsed(3600), "3:00");
        assert_eq!(elapsed(900), "0:45");
    }

    /// Against `getDisplayName` of every sub-item with the game's en_US.
    #[test]
    fn english_names_match_the_game() {
        let Ok(jar) = std::env::var("MC1710_JAR") else {
            return;
        };
        let Ok(f) = std::fs::File::open(&jar) else {
            return;
        };
        let Ok(mut j) = zip::ZipArchive::new(f) else {
            return;
        };
        let lang = Lang::load(&mut j);
        assert_eq!(lang.get("tile.stone.name"), "Stone");
        let want = include_str!("../tools/item_names_en.txt");
        let mut bad = Vec::new();
        for l in want.lines() {
            let mut f = l.splitn(3, ' ');
            let id: u16 = f.next().unwrap().parse().unwrap();
            let meta: i32 = f.next().unwrap().parse().unwrap();
            let name = f.next().unwrap_or("");
            let got = display_name(&Stack::new(id, meta, 1), &lang);
            if got != name {
                bad.push(format!("{id}:{meta} {got:?} != {name:?}"));
            }
        }
        eprintln!("checked {} names", want.lines().count());
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    }
    /// `getTooltip(player, true)`: the id after the name, the dye colour
    /// in hex; rockets and stars list their explosions either way.
    #[test]
    fn advanced_and_firework_lines() {
        use crate::world::anvil::{compound, list, Nbt};
        let lang = Lang::default();
        let wool = Stack::new(35, 14, 1);
        assert!(tooltip_with(&wool, &lang, true)[0].ends_with("(#0035/14)"));
        let sword = Stack::new(276, 0, 1);
        assert!(tooltip_with(&sword, &lang, true)[0].ends_with("(#0276)"));
        let map = Stack::new(358, 7, 1);
        assert!(tooltip_with(&map, &lang, false)[0].ends_with(" #7"));
        let adv = tooltip_with(&map, &lang, true);
        assert!(adv[0].ends_with("(#0358/7)"), "{adv:?}");
        let cap = Stack::new(298, 0, 1).edit_tag(|t| {
            t.set("display", compound(vec![("color", Nbt::Int(0xA06540))]))
        });
        assert!(tooltip_with(&cap, &lang, true).contains(&"Color: #A06540".to_string()));
        let star = compound(vec![
            ("Type", Nbt::Byte(1)),
            ("Colors", Nbt::IntArray(vec![11743532, 123])),
            ("FadeColors", Nbt::IntArray(vec![15790320])),
            ("Trail", Nbt::Byte(1)),
        ]);
        let rocket = Stack::new(401, 0, 1).edit_tag(|t| {
            t.set(
                "Fireworks",
                compound(vec![("Flight", Nbt::Byte(2)), ("Explosions", list(vec![star.clone()]))]),
            )
        });
        let v = tooltip_with(&rocket, &lang, false);
        assert_eq!(
            &v[1..],
            [
                "item.fireworks.flight 2",
                "item.fireworksCharge.type.1",
                "  item.fireworksCharge.red, item.fireworksCharge.customColor",
                "  item.fireworksCharge.fadeTo item.fireworksCharge.white",
                "  item.fireworksCharge.trail",
            ]
        );
        let charge = Stack::new(402, 0, 1).edit_tag(|t| t.set("Explosion", star));
        assert_eq!(tooltip_with(&charge, &lang, false).len(), 5);
    }
}
