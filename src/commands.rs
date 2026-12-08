//! `ServerCommandManager` and the vanilla commands a single player uses:
//! `C01PacketChatMessage` with a leading slash runs one, anything else is
//! `chat.type.text`.

use super::*;
use crate::chat::ChatMsg;
use crate::entity::living::{Difficulty, Source, SourceKind};
use crate::item::Stack;
use crate::item_data::{BLOCK_NAMES, ITEM_NAMES};
use crate::world::anvil::Nbt;

/// `EntityPlayer.getCommandSenderName` of the local player.
pub const PLAYER_NAME: &str = "Player";

/// A failed command: `CommandException` (red), with the usage key wrapped
/// in `commands.generic.usage` for `WrongUsageException`.
struct Fail(ChatMsg);

fn fail(key: &str, args: Vec<String>) -> Fail {
    Fail(ChatMsg::red(key, args))
}

fn usage(key: &str) -> Fail {
    Fail(ChatMsg::red("commands.generic.usage", vec![tr(key)]))
}

/// `WrongUsageException(key, args)`: the usage line with its arguments.
fn usage_with(key: &str, args: Vec<String>) -> Fail {
    let mut a = format!("\u{6}{key}");
    for x in args {
        a.push('\u{1f}');
        a.push_str(&x);
    }
    Fail(ChatMsg::red("commands.generic.usage", vec![a]))
}

/// `CommandBase.getPlayerName`: a selector is the player, any other
/// name is taken as it is (a fake player).
fn player_name(s: &str) -> String {
    if s.starts_with('@') {
        PLAYER_NAME.to_string()
    } else {
        s.to_string()
    }
}

/// A `ChatComponentTranslation` argument (plain strings stay as they are).
fn tr(key: &str) -> String {
    format!("\u{1}{key}")
}

/// `CommandBase.parseInt` / `parseIntBounded` / `parseIntWithMin`
fn parse_int(s: &str, min: i32, max: i32) -> Result<i32, Fail> {
    let v: i32 = s
        .parse()
        .map_err(|_| fail("commands.generic.num.invalid", vec![s.into()]))?;
    if v < min {
        return Err(fail(
            "commands.generic.num.tooSmall",
            vec![v.to_string(), min.to_string()],
        ));
    }
    if v > max {
        return Err(fail(
            "commands.generic.num.tooBig",
            vec![v.to_string(), max.to_string()],
        ));
    }
    Ok(v)
}

/// `Double.toString` for the numbers a message shows.
fn jdouble(v: f64) -> String {
    if v.fract() == 0.0 && v.abs() < 1e7 {
        format!("{v:.1}")
    } else {
        format!("{v}")
    }
}

fn parse_double(s: &str) -> Result<f64, Fail> {
    let v: f64 = s
        .parse()
        .map_err(|_| fail("commands.generic.num.invalid", vec![s.into()]))?;
    if !v.is_finite() {
        return Err(fail("commands.generic.num.invalid", vec![s.into()]));
    }
    Ok(v)
}

/// `CommandBase.func_110665_a`: `~` relative, and whole numbers to the
/// block centre.
fn coord(base: f64, s: &str, min: i32, max: i32) -> Result<f64, Fail> {
    let rel = s.starts_with('~');
    let mut v = if rel { base } else { 0.0 };
    if !rel || s.len() > 1 {
        let dot = s.contains('.');
        let t = if rel { &s[1..] } else { s };
        v += parse_double(t)?;
        if !dot && !rel {
            v += 0.5;
        }
    }
    if min != 0 || max != 0 {
        if v < min as f64 {
            return Err(fail(
                "commands.generic.double.tooSmall",
                vec![format!("{v:.2}"), min.to_string()],
            ));
        }
        if v > max as f64 {
            return Err(fail(
                "commands.generic.double.tooBig",
                vec![format!("{v:.2}"), max.to_string()],
            ));
        }
    }
    Ok(v)
}

/// `CommandBase.func_110666_a` for block coordinates (`~` from the
/// player's block, no centring).
fn block_coord(base: i32, s: &str) -> Result<i32, Fail> {
    let rel = s.starts_with('~');
    let mut v = if rel { base } else { 0 };
    if !rel || s.len() > 1 {
        let t = if rel { &s[1..] } else { s };
        v += parse_int(t, i32::MIN, i32::MAX)?;
    }
    Ok(v)
}

/// `CommandBase.getItemByText`
fn item_by_text(s: &str, notes: &mut Vec<ChatMsg>) -> Result<u16, Fail> {
    let name = if s.contains(':') {
        s.to_string()
    } else {
        format!("minecraft:{s}")
    };
    if let Some(e) = ITEM_NAMES.iter().find(|e| e.1 == name) {
        return Ok(e.0);
    }
    if let Ok(id) = s.parse::<u16>() {
        if let Some(e) = ITEM_NAMES.iter().find(|e| e.0 == id) {
            let mut m = ChatMsg::tr("commands.generic.deprecatedId", vec![e.1.to_string()]);
            m.color = Some('7');
            notes.push(m);
            return Ok(id);
        }
    }
    Err(fail("commands.give.notFound", vec![s.into()]))
}

/// `CommandBase.getBlockByText`
fn block_by_text(s: &str, notes: &mut Vec<ChatMsg>) -> Result<u16, Fail> {
    let name = if s.contains(':') {
        s.to_string()
    } else {
        format!("minecraft:{s}")
    };
    if let Some(e) = BLOCK_NAMES.iter().find(|e| e.1 == name) {
        return Ok(e.0);
    }
    if let Ok(id) = s.parse::<u16>() {
        if let Some(e) = BLOCK_NAMES.iter().find(|e| e.0 == id) {
            let mut m = ChatMsg::tr("commands.generic.deprecatedId", vec![e.1.to_string()]);
            m.color = Some('7');
            notes.push(m);
            return Ok(id);
        }
    }
    Err(fail("commands.give.notFound", vec![s.into()]))
}

/// The commands `help` lists, by name, with their usage key.
const COMMANDS: [(&str, &str); 30] = [
    ("achievement", "commands.achievement.usage"),
    ("clear", "commands.clear.usage"),
    ("defaultgamemode", "commands.defaultgamemode.usage"),
    ("difficulty", "commands.difficulty.usage"),
    ("effect", "commands.effect.usage"),
    ("enchant", "commands.enchant.usage"),
    ("gamemode", "commands.gamemode.usage"),
    ("gamerule", "commands.gamerule.usage"),
    ("give", "commands.give.usage"),
    ("help", "commands.help.usage"),
    ("kill", "commands.kill.usage"),
    ("me", "commands.me.usage"),
    ("playsound", "commands.playsound.usage"),
    ("say", "commands.say.usage"),
    ("scoreboard", "commands.scoreboard.usage"),
    ("seed", "commands.seed.usage"),
    ("setblock", "commands.setblock.usage"),
    ("setworldspawn", "commands.setworldspawn.usage"),
    ("spawnpoint", "commands.spawnpoint.usage"),
    ("spreadplayers", "commands.spreadplayers.usage"),
    ("summon", "commands.summon.usage"),
    ("tell", "commands.message.usage"),
    ("tellraw", "commands.tellraw.usage"),
    ("testfor", "commands.testfor.usage"),
    ("testforblock", "commands.testforblock.usage"),
    ("time", "commands.time.usage"),
    ("toggledownfall", "commands.downfall.usage"),
    ("tp", "commands.tp.usage"),
    ("weather", "commands.weather.usage"),
    ("xp", "commands.xp.usage"),
];

/// `EntityList.func_151515_b`: the names `/summon` offers.
const ENTITY_NAMES: [&str; 57] = [
    "Arrow", "Bat", "Blaze", "Boat", "CaveSpider", "Chicken", "Cow", "Creeper", "EnderCrystal",
    "EnderDragon", "Enderman", "EntityHorse", "EyeOfEnderSignal", "FallingSand", "Fireball",
    "FireworksRocketEntity", "Ghast", "Giant", "Item", "ItemFrame", "LavaSlime", "LeashKnot",
    "MinecartChest", "MinecartCommandBlock", "MinecartFurnace", "MinecartHopper", "MinecartRideable",
    "MinecartSpawner", "MinecartTNT", "Mob", "Monster", "MushroomCow", "Ozelot", "Painting", "Pig",
    "PigZombie", "PrimedTnt", "Sheep", "Silverfish", "Skeleton", "Slime", "SmallFireball", "SnowMan",
    "Snowball", "Spider", "Squid", "ThrownEnderpearl", "ThrownExpBottle", "ThrownPotion", "Villager",
    "VillagerGolem", "Witch", "WitherBoss", "WitherSkull", "Wolf", "XPOrb", "Zombie",
];

/// What `/summon` made: a mob (which can ride or be ridden) or another
/// entity.
#[derive(Clone, Copy)]
pub(super) enum Summoned {
    Mob(u32),
    /// A boat or minecart, which a mob can ride
    Vehicle(u32),
    Other,
}

/// Sound names from `/playsound` as the `&'static str` the events carry.
fn intern(s: &str) -> &'static str {
    use std::sync::Mutex;
    static NAMES: Mutex<Vec<&'static str>> = Mutex::new(Vec::new());
    let mut v = NAMES.lock().unwrap();
    if let Some(n) = v.iter().find(|n| **n == s) {
        return n;
    }
    let n: &'static str = Box::leak(s.to_string().into_boxed_str());
    v.push(n);
    n
}

/// `CommandTestForBlock.matchesNbt`: every key of `want` matches in `have`.
fn matches_nbt(want: &Nbt, have: Option<&Nbt>) -> bool {
    let Some(have) = have else { return false };
    if want.id() != have.id() {
        return false;
    }
    match (want, have) {
        (Nbt::Compound(w), Nbt::Compound(_)) => w.iter().all(|(k, v)| matches_nbt(v, have.get(k))),
        _ => nbt_equal(want, have),
    }
}

/// `NBTBase.equals` (a compound compares as a map)
fn nbt_equal(a: &Nbt, b: &Nbt) -> bool {
    match (a, b) {
        (Nbt::Compound(x), Nbt::Compound(y)) => {
            x.len() == y.len() && x.iter().all(|(k, v)| b.get(k).is_some_and(|w| nbt_equal(v, w)))
        }
        (Nbt::List(t, x), Nbt::List(u, y)) => {
            t == u && x.len() == y.len() && x.iter().zip(y).all(|(v, w)| nbt_equal(v, w))
        }
        _ => a == b,
    }
}

/// `CommandBase.joinNiceString`
fn join_nice(v: &[String]) -> String {
    let mut s = String::new();
    for (i, x) in v.iter().enumerate() {
        if i > 0 {
            s.push_str(if i == v.len() - 1 { " and " } else { ", " });
        }
        s.push_str(x);
    }
    s
}

/// `CommandBase.doesStringStartWith`: case-insensitive prefix.
fn starts_with(prefix: &str, s: &str) -> bool {
    s.len() >= prefix.len() && s[..prefix.len()].eq_ignore_ascii_case(prefix)
}

/// `getListOfStringsMatchingLastWord`
fn matching_last(args: &[&str], options: &[&str]) -> Vec<String> {
    let last = args.last().copied().unwrap_or("");
    options
        .iter()
        .filter(|o| starts_with(last, o))
        .map(|o| o.to_string())
        .collect()
}

/// `MinecraftServer.getPossibleCompletions`: what Tab offers for the chat
/// line up to the cursor. A command line lists command names (with the
/// slash while it is the only word) or that command's
/// `addTabCompletionOptions`; anything else, the player names. The command
/// names come in name order (the game's own order is its `HashMap`'s).
pub fn tab_complete(text: &str) -> Vec<String> {
    let players = [PLAYER_NAME];
    let Some(line) = text.strip_prefix('/') else {
        let last = text.split(' ').last().unwrap_or("");
        return players
            .iter()
            .filter(|p| starts_with(last, p))
            .map(|p| p.to_string())
            .collect();
    };
    let single = !line.contains(' ');
    let words: Vec<&str> = line.split(' ').collect();
    // CommandHandler.getPossibleCommands
    let mut out: Vec<String> = if words.len() == 1 {
        let mut names: Vec<&str> = COMMANDS.iter().map(|c| c.0).collect();
        names.sort_unstable();
        names
            .into_iter()
            .filter(|n| starts_with(words[0], n))
            .map(|n| n.to_string())
            .collect()
    } else {
        let a = &words[1..];
        let n = a.len();
        let item_names = || ITEM_NAMES.iter().map(|e| e.1).collect::<Vec<_>>();
        let block_names = || BLOCK_NAMES.iter().map(|e| e.1).collect::<Vec<_>>();
        match words[0].to_lowercase().as_str() {
            "clear" | "effect" | "enchant" | "testfor" | "tell" | "msg" | "w" | "tellraw" if n == 1 => {
                matching_last(a, &players)
            }
            "playsound" if n == 2 => matching_last(a, &players),
            "summon" if n == 1 => matching_last(a, &ENTITY_NAMES),
            // CommandScoreboard.addTabCompletionOptions (the parts that need
            // no scoreboard: sub-commands, criteria, slots, options)
            "scoreboard" => {
                let sub = a[0].to_lowercase();
                let sub2 = a.get(1).map(|x| x.to_lowercase()).unwrap_or_default();
                let colours: Vec<&str> = crate::scoreboard::COLORS.iter().map(|c| c.0).collect();
                match (n, sub.as_str(), sub2.as_str()) {
                    (1, ..) => matching_last(a, &["objectives", "players", "teams"]),
                    (2, "objectives", _) => matching_last(a, &["list", "add", "remove", "setdisplay"]),
                    (2, "players", _) => matching_last(a, &["set", "add", "remove", "reset", "list"]),
                    (2, "teams", _) => {
                        matching_last(a, &["add", "remove", "join", "leave", "empty", "list", "option"])
                    }
                    (4, "objectives", "add") => {
                        let mut v: Vec<&str> = crate::scoreboard::FIXED_CRITERIA.to_vec();
                        v.extend(crate::stats::ACHIEVEMENTS.iter().map(|e| e.0));
                        matching_last(a, &v)
                    }
                    (3, "objectives", "setdisplay") => matching_last(a, &["list", "sidebar", "belowName"]),
                    (3, "players", _) => matching_last(a, &players),
                    (n, "teams", "join") if n >= 4 => matching_last(a, &players),
                    (n, "teams", "leave") if n >= 3 => matching_last(a, &players),
                    (4, "teams", "option") => {
                        matching_last(a, &["color", "friendlyfire", "seeFriendlyInvisibles"])
                    }
                    (5, "teams", "option") => {
                        if a[3].eq_ignore_ascii_case("color") {
                            matching_last(a, &colours)
                        } else {
                            matching_last(a, &["true", "false"])
                        }
                    }
                    _ => Vec::new(),
                }
            }
            "achievement" if n == 1 => matching_last(a, &["give"]),
            "achievement" if n == 2 => {
                let v: Vec<&str> = crate::stats::ACHIEVEMENTS.iter().map(|e| e.0).collect();
                matching_last(a, &v)
            }
            "achievement" if n == 3 => matching_last(a, &players),
            "testforblock" if n == 4 => matching_last(a, &block_names()),
            "difficulty" if n == 1 => matching_last(a, &["peaceful", "easy", "normal", "hard"]),
            "defaultgamemode" if n == 1 => matching_last(a, &["survival", "creative", "adventure"]),
            "gamemode" if n == 1 => matching_last(a, &["survival", "creative", "adventure"]),
            "gamemode" if n == 2 => matching_last(a, &players),
            "gamerule" if n == 1 => {
                let names = crate::gamerules::names();
                let v: Vec<&str> = names.iter().map(|s| s.as_str()).collect();
                matching_last(a, &v)
            }
            "gamerule" if n == 2 => matching_last(a, &["true", "false"]),
            "give" if n == 1 => matching_last(a, &players),
            "give" if n == 2 => matching_last(a, &item_names()),
            "help" if n == 1 => {
                let v: Vec<&str> = COMMANDS.iter().map(|c| c.0).collect();
                matching_last(a, &v)
            }
            "me" | "say" => matching_last(a, &players),
            "setblock" if n == 4 => matching_last(a, &block_names()),
            "spawnpoint" | "tp" if n == 1 || n == 2 => matching_last(a, &players),
            "time" if n == 1 => matching_last(a, &["set", "add"]),
            "time" if n == 2 && a[0] == "set" => matching_last(a, &["day", "night"]),
            "weather" if n == 1 => matching_last(a, &["clear", "rain", "thunder"]),
            "xp" if n == 2 => matching_last(a, &players),
            _ => Vec::new(),
        }
    };
    if single {
        for s in out.iter_mut() {
            s.insert(0, '/');
        }
    }
    out
}

/// `CommandGameMode.getGameModeFromCommand`
/// `CommandGameMode.getGameModeFromCommand` as the id kept in level.dat
/// (0 survival, 1 creative, 2 adventure).
fn game_type_id(s: &str) -> Result<i32, Fail> {
    match s.to_lowercase().as_str() {
        "survival" | "s" => Ok(0),
        "creative" | "c" => Ok(1),
        "adventure" | "a" => Ok(2),
        o => parse_int(o, 0, 2).map(|v| v as i32),
    }
}

fn game_mode(s: &str) -> Result<GameMode, Fail> {
    match s.to_lowercase().as_str() {
        "survival" | "s" | "0" => Ok(GameMode::Survival),
        "creative" | "c" | "1" => Ok(GameMode::Creative),
        "adventure" | "a" | "2" => Ok(GameMode::Survival),
        o => {
            parse_int(o, 0, 3)?;
            Ok(GameMode::Survival)
        }
    }
}

impl Sim {
    /// `NetHandlerPlayServer.processChatMessage`
    pub(super) fn chat_message(&mut self, text: &str) {
        // StringUtils.normalizeSpace
        let t: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
        if let Some(cmd) = t.strip_prefix('/') {
            let mut out = Vec::new();
            match self.run_command(cmd, &mut out) {
                Ok(()) => {}
                Err(Fail(m)) => out.push(m),
            }
            self.chat_out.extend(out);
        } else {
            self.chat_out
                .push(ChatMsg::tr("chat.type.text", vec![self.display_name(), t]));
        }
    }

    /// `CommandHandler.executeCommand`
    fn run_command(&mut self, line: &str, out: &mut Vec<ChatMsg>) -> Result<(), Fail> {
        let args: Vec<&str> = line.split(' ').collect();
        let name = args[0].to_lowercase();
        let a = &args[1..];
        let feet = self.play.player.0;
        // ICommandSender.getPlayerCoordinates: a command block's own
        let bpos = match &self.cmd_sender {
            Some((p, _)) => *p,
            None => [
                feet[0].floor() as i32,
                (feet[1] + 0.5).floor() as i32,
                feet[2].floor() as i32,
            ],
        };
        match name.as_str() {
            "help" | "?" => {
                // CommandHelp: seven usages a page
                let page = match a.first() {
                    Some(s) => {
                        if let Some(c) = COMMANDS.iter().find(|c| c.0 == *s) {
                            return Err(usage(c.1));
                        }
                        parse_int(s, 1, (COMMANDS.len() as i32 - 1) / 7 + 1)? - 1
                    }
                    None => 0,
                };
                let pages = (COMMANDS.len() as i32 - 1) / 7 + 1;
                let mut h = ChatMsg::tr(
                    "commands.help.header",
                    vec![(page + 1).to_string(), pages.to_string()],
                );
                h.color = Some('2');
                out.push(h);
                for c in COMMANDS.iter().skip(page as usize * 7).take(7) {
                    out.push(ChatMsg::tr(c.1, vec![]));
                }
                if page == 0 {
                    let mut f = ChatMsg::tr("commands.help.footer", vec![]);
                    f.color = Some('a');
                    out.push(f);
                }
            }
            "give" => {
                if a.len() < 2 {
                    return Err(usage("commands.give.usage"));
                }
                if a[0] != PLAYER_NAME && a[0] != "@p" {
                    return Err(fail("commands.generic.player.notFound", vec![]));
                }
                let id = item_by_text(a[1], out)?;
                let n = match a.get(2) {
                    Some(s) => parse_int(s, 1, 64)?,
                    None => 1,
                };
                let meta = match a.get(3) {
                    Some(s) => parse_int(s, i32::MIN, i32::MAX)?,
                    None => 0,
                };
                let st = Stack::new(id, meta, n as u32);
                // EntityPlayer.dropPlayerItemWithRandomChoice at the feet,
                // picked up at once
                let mut rnd = std::mem::replace(&mut self.world.rand, JavaRandom::new(0));
                self.play.throw(st, &mut rnd);
                if let Some(e) = self.play.items.last_mut() {
                    e.pickup_delay = 0;
                }
                self.world.rand = rnd;
                // ItemStack.func_151000_E: "[name]" in the rarity colour
                let c = crate::item_text::rarity_color(crate::item_text::rarity(&st));
                let item = format!("\u{2}{c}{}:{}", st.id, st.meta);
                out.push(ChatMsg::tr(
                    "commands.give.success",
                    vec![item, n.to_string(), PLAYER_NAME.into()],
                ));
            }
            "time" => {
                if a.len() < 2 {
                    return Err(usage("commands.time.usage"));
                }
                match a[0] {
                    "set" => {
                        let v = match a[1] {
                            "day" => 1000,
                            "night" => 13000,
                            s => parse_int(s, 0, i32::MAX)?,
                        };
                        self.world_time = v as i64;
                        out.push(ChatMsg::tr("commands.time.set", vec![v.to_string()]));
                    }
                    "add" => {
                        let v = parse_int(a[1], 0, i32::MAX)?;
                        self.world_time += v as i64;
                        out.push(ChatMsg::tr("commands.time.added", vec![v.to_string()]));
                    }
                    _ => return Err(usage("commands.time.usage")),
                }
            }
            "defaultgamemode" => {
                // CommandDefaultGameMode: the world's game type, for players
                // joining without one of their own
                if a.is_empty() {
                    return Err(usage("commands.defaultgamemode.usage"));
                }
                let t = game_type_id(a[0])?;
                self.default_mode = Some(t);
                let name = ["gameMode.survival", "gameMode.creative", "gameMode.adventure"][t as usize];
                out.push(ChatMsg::tr("commands.defaultgamemode.success", vec![tr(name)]));
            }
            "gamemode" => {
                if a.is_empty() {
                    return Err(usage("commands.gamemode.usage"));
                }
                let m = game_mode(a[0])?;
                self.play.mode = m;
                self.play.inv_dirty = true;
                self.mode_changed = true;
                let mode = match m {
                    GameMode::Creative => "gameMode.creative",
                    _ => "gameMode.survival",
                };
                out.push(ChatMsg::tr(
                    "commands.gamemode.success.self",
                    vec![tr(mode)],
                ));
            }
            "tp" => {
                if a.is_empty() {
                    return Err(usage("commands.tp.usage"));
                }
                let a = if a.len() == 4 || a.len() == 2 {
                    &a[1..]
                } else {
                    a
                };
                if a.len() == 3 {
                    let x = coord(feet[0], a[0], -30_000_000, 30_000_000)?;
                    let y = coord(feet[1], a[1], 0, 0)?;
                    let z = coord(feet[2], a[2], -30_000_000, 30_000_000)?;
                    self.teleport_to = Some([x, y, z]);
                    self.splayer.e.fall_distance = 0.0;
                    out.push(ChatMsg::tr(
                        "commands.tp.success.coordinates",
                        vec![
                            PLAYER_NAME.into(),
                            format!("{x:.2}"),
                            format!("{y:.2}"),
                            format!("{z:.2}"),
                        ],
                    ));
                } else if a.len() == 1 && (a[0] == PLAYER_NAME || a[0] == "@p") {
                    out.push(ChatMsg::tr(
                        "commands.tp.success",
                        vec![PLAYER_NAME.into(), PLAYER_NAME.into()],
                    ));
                } else {
                    return Err(fail("commands.generic.player.notFound", vec![]));
                }
            }
            "weather" => {
                if a.is_empty() || a.len() > 2 {
                    return Err(usage("commands.weather.usage"));
                }
                let mut t = (300 + self.world.rand.next_int_n(600)) * 20;
                if let Some(s) = a.get(1) {
                    t = parse_int(s, 1, 1_000_000)? * 20;
                }
                let w = &mut self.weather;
                match a[0].to_lowercase().as_str() {
                    "clear" => {
                        w.rain_time = 0;
                        w.thunder_time = 0;
                        w.raining = false;
                        w.thundering = false;
                        out.push(ChatMsg::tr("commands.weather.clear", vec![]));
                    }
                    "rain" => {
                        w.rain_time = t;
                        w.raining = true;
                        w.thundering = false;
                        out.push(ChatMsg::tr("commands.weather.rain", vec![]));
                    }
                    "thunder" => {
                        w.thunder_time = t;
                        w.raining = true;
                        w.thundering = true;
                        out.push(ChatMsg::tr("commands.weather.thunder", vec![]));
                    }
                    _ => return Err(usage("commands.weather.usage")),
                }
            }
            "toggledownfall" => {
                // WorldServer.toggleRain
                self.weather.rain_time = 1;
                out.push(ChatMsg::tr("commands.downfall.success", vec![]));
            }
            "kill" => {
                // onKillCommand: outOfWorld for Float.MAX_VALUE
                let d = self.difficulty;
                self.splayer.attack(
                    &self.world,
                    Source::named(SourceKind::OutOfWorld),
                    f32::MAX,
                    d,
                );
                out.push(ChatMsg::tr(
                    "commands.kill.success",
                    vec![PLAYER_NAME.into()],
                ));
            }
            "effect" => {
                if a.len() < 2 {
                    return Err(usage("commands.effect.usage"));
                }
                if a[0] != PLAYER_NAME && a[0] != "@p" {
                    return Err(fail("commands.generic.player.notFound", vec![]));
                }
                if a[1] == "clear" {
                    let ids: Vec<i32> = self.splayer.living.effects.iter().map(|e| e.id).collect();
                    if ids.is_empty() {
                        return Err(fail(
                            "commands.effect.failure.notActive.all",
                            vec![PLAYER_NAME.into()],
                        ));
                    }
                    for id in ids {
                        self.splayer.living.remove_effect(id);
                    }
                    out.push(ChatMsg::tr(
                        "commands.effect.success.removed.all",
                        vec![PLAYER_NAME.into()],
                    ));
                    return Ok(());
                }
                let id = parse_int(a[1], 1, i32::MAX)?;
                let Some(p) = crate::potion::potion(id) else {
                    return Err(fail("commands.effect.notFound", vec![id.to_string()]));
                };
                let mut secs = 600;
                let mut ticks = 30;
                if let Some(s) = a.get(2) {
                    ticks = parse_int(s, 0, 1_000_000)?;
                    secs = if p.instant { ticks } else { ticks * 20 };
                } else if p.instant {
                    secs = 1;
                }
                let amp = match a.get(3) {
                    Some(s) => parse_int(s, 0, 255)?,
                    None => 0,
                };
                if ticks == 0 {
                    if !self.splayer.living.effects.iter().any(|e| e.id == id) {
                        return Err(fail(
                            "commands.effect.failure.notActive",
                            vec![tr(p.name), PLAYER_NAME.into()],
                        ));
                    }
                    self.splayer.living.remove_effect(id);
                    out.push(ChatMsg::tr(
                        "commands.effect.success.removed",
                        vec![tr(p.name), PLAYER_NAME.into()],
                    ));
                } else {
                    self.splayer
                        .living
                        .add_effect(crate::potion::Effect::new(id, secs, amp));
                    out.push(ChatMsg::tr(
                        "commands.effect.success",
                        vec![
                            tr(p.name),
                            id.to_string(),
                            amp.to_string(),
                            PLAYER_NAME.into(),
                            ticks.to_string(),
                        ],
                    ));
                }
            }
            "xp" => {
                if a.is_empty() {
                    return Err(usage("commands.xp.usage"));
                }
                let s = a[0];
                let levels = s.ends_with('l') || s.ends_with('L');
                let num = if levels { &s[..s.len() - 1] } else { s };
                let n = parse_int(num, i32::MIN, i32::MAX)?;
                if levels {
                    let p = &mut self.splayer;
                    p.xp_level += n;
                    if p.xp_level < 0 {
                        p.xp_level = 0;
                        p.xp = 0.0;
                        p.xp_total = 0;
                    }
                    let key = if n < 0 {
                        "commands.xp.success.negative.levels"
                    } else {
                        "commands.xp.success.levels"
                    };
                    out.push(ChatMsg::tr(
                        key,
                        vec![n.abs().to_string(), PLAYER_NAME.into()],
                    ));
                } else {
                    if n < 0 {
                        return Err(fail("commands.xp.failure.widthdrawXp", vec![]));
                    }
                    self.splayer.add_xp(n);
                    out.push(ChatMsg::tr(
                        "commands.xp.success",
                        vec![n.to_string(), PLAYER_NAME.into()],
                    ));
                }
            }
            // CommandGameRule
            "gamerule" => match a.len() {
                0 => out.push(ChatMsg::tr(&join_nice(&crate::gamerules::names()), vec![])),
                1 => {
                    if crate::gamerules::has(a[0]) {
                        let v = crate::gamerules::string(a[0]);
                        out.push(ChatMsg::tr(&format!("{} = {}", a[0], v), vec![]));
                    } else {
                        out.push(ChatMsg::tr("commands.gamerule.norule", vec![a[0].to_string()]));
                    }
                }
                2 => {
                    if crate::gamerules::has(a[0]) {
                        crate::gamerules::set(a[0], a[1]);
                        out.push(ChatMsg::tr("commands.gamerule.success", vec![]));
                    } else {
                        out.push(ChatMsg::tr("commands.gamerule.norule", vec![a[0].to_string()]));
                    }
                }
                _ => return Err(usage("commands.gamerule.usage")),
            },
            "seed" => {
                out.push(ChatMsg::tr(
                    "commands.seed.success",
                    vec![self.world.provider.seed.to_string()],
                ));
            }
            "difficulty" => {
                if a.is_empty() {
                    return Err(usage("commands.difficulty.usage"));
                }
                let d = match a[0].to_lowercase().as_str() {
                    "peaceful" | "p" => 0,
                    "easy" | "e" => 1,
                    "normal" | "n" => 2,
                    "hard" | "h" => 3,
                    s => parse_int(s, 0, 3)?,
                };
                self.difficulty = match d {
                    0 => Difficulty::Peaceful,
                    1 => Difficulty::Easy,
                    3 => Difficulty::Hard,
                    _ => Difficulty::Normal,
                };
                let key = [
                    "options.difficulty.peaceful",
                    "options.difficulty.easy",
                    "options.difficulty.normal",
                    "options.difficulty.hard",
                ][d as usize];
                out.push(ChatMsg::tr("commands.difficulty.success", vec![tr(key)]));
            }
            "clear" => {
                let id = match a.get(1) {
                    Some(s) => Some(item_by_text(s, out)?),
                    None => None,
                };
                let meta = match a.get(2) {
                    Some(s) => parse_int(s, -1, i32::MAX)?,
                    None => -1,
                };
                // InventoryPlayer.clearInventory
                let mut n = 0;
                let inv = &mut self.play.inv;
                for slot in inv.main.iter_mut().chain(inv.armor.iter_mut()) {
                    if let Some(s) = slot {
                        if id.is_none_or(|i| i == s.id) && (meta <= -1 || s.meta == meta) {
                            n += s.count;
                            *slot = None;
                        }
                    }
                }
                self.play.inv_dirty = true;
                if n == 0 {
                    return Err(fail("commands.clear.failure", vec![PLAYER_NAME.into()]));
                }
                out.push(ChatMsg::tr(
                    "commands.clear.success",
                    vec![PLAYER_NAME.into(), n.to_string()],
                ));
            }
            "setblock" => {
                if a.len() < 4 {
                    return Err(usage("commands.setblock.usage"));
                }
                let x = block_coord(bpos[0], a[0])?;
                let y = block_coord(bpos[1], a[1])?;
                let z = block_coord(bpos[2], a[2])?;
                let id = block_by_text(a[3], out)?;
                let meta = match a.get(4) {
                    Some(s) => parse_int(s, 0, 15)?,
                    None => 0,
                };
                if !(0..256).contains(&y) {
                    return Err(fail("commands.setblock.outOfWorld", vec![]));
                }
                // the data tag for a block with a tile entity
                let tile_id = tile_entity_id(id as u8);
                let mut tag = None;
                if a.len() >= 7 && tile_id.is_some() {
                    match crate::json_nbt::parse(&a[6..].join(" ")) {
                        Ok(t @ Nbt::Compound(_)) => tag = Some(t),
                        Ok(_) => return Err(fail("commands.setblock.tagError", vec!["Not a valid tag".into()])),
                        Err(e) => return Err(fail("commands.setblock.tagError", vec![e.0])),
                    }
                }
                let mode = a.get(5).copied().unwrap_or("replace");
                let cur = self.world.block(x, y, z);
                if mode == "keep" && cur != block::AIR {
                    return Err(fail("commands.setblock.noChange", vec![]));
                }
                if mode == "destroy" {
                    self.world.set_block(x, y, z, block::AIR, 0, 3);
                }
                if cur == id as u8 && self.world.peek_meta(x, y, z) as i32 == meta {
                    return Err(fail("commands.setblock.noChange", vec![]));
                }
                self.world.set_block(x, y, z, id as u8, meta, 3);
                // the new tile entity, then readFromNBT with the tag (and
                // x, y, z) for a spawner, command block or any other given one
                if let Some(tid) = tile_id {
                    if tag.is_some() || matches!(id as u8, block::MOB_SPAWNER | block::COMMAND_BLOCK) {
                        let mut v = match tag {
                            Some(Nbt::Compound(v)) => v,
                            _ => Vec::new(),
                        };
                        v.retain(|(k, _)| !matches!(k.as_str(), "id" | "x" | "y" | "z"));
                        v.push(("id".into(), Nbt::String(tid.into())));
                        v.push(("x".into(), Nbt::Int(x)));
                        v.push(("y".into(), Nbt::Int(y)));
                        v.push(("z".into(), Nbt::Int(z)));
                        self.play.tiles.remove(&[x, y, z]);
                        self.play.tile_from_nbt(&Nbt::Compound(v));
                    }
                }
                out.push(ChatMsg::tr("commands.setblock.success", vec![]));
            }
            "spawnpoint" => {
                let (x, y, z) = if a.len() >= 4 {
                    (
                        block_coord(bpos[0], a[1])?,
                        block_coord(bpos[1], a[2])?,
                        block_coord(bpos[2], a[3])?,
                    )
                } else {
                    (bpos[0], bpos[1], bpos[2])
                };
                self.spawn = [x as f64 + 0.5, y as f64, z as f64 + 0.5];
                out.push(ChatMsg::tr(
                    "commands.spawnpoint.success",
                    vec![
                        PLAYER_NAME.into(),
                        x.to_string(),
                        y.to_string(),
                        z.to_string(),
                    ],
                ));
            }
            "setworldspawn" => {
                let (x, y, z) = if a.len() == 3 {
                    (
                        block_coord(bpos[0], a[0])?,
                        block_coord(bpos[1], a[1])?,
                        block_coord(bpos[2], a[2])?,
                    )
                } else if a.is_empty() {
                    (bpos[0], bpos[1], bpos[2])
                } else {
                    return Err(usage("commands.setworldspawn.usage"));
                };
                self.spawn = [x as f64 + 0.5, y as f64, z as f64 + 0.5];
                out.push(ChatMsg::tr(
                    "commands.setworldspawn.success",
                    vec![x.to_string(), y.to_string(), z.to_string()],
                ));
            }
            "say" => {
                if a.is_empty() || a[0].is_empty() {
                    return Err(usage("commands.say.usage"));
                }
                let mut m = ChatMsg::tr(
                    "chat.type.announcement",
                    vec![self.sender_name(), a.join(" ")],
                );
                m.color = Some('d');
                self.broadcast(m, out);
            }
            "me" => {
                if a.is_empty() {
                    return Err(usage("commands.me.usage"));
                }
                let m = ChatMsg::tr("chat.type.emote", vec![self.sender_name(), a.join(" ")]);
                self.broadcast(m, out);
            }
            "summon" => self.summon(a, bpos, out)?,
            "achievement" => {
                if a.len() < 2 {
                    return Err(usage("commands.achievement.usage"));
                }
                let known = crate::stats::ACHIEVEMENTS.iter().find(|e| e.0 == a[1]).map(|e| e.0);
                if known.is_none() && a[1] != "*" {
                    return Err(fail("commands.achievement.unknownAchievement", vec![a[1].into()]));
                }
                if a.len() >= 3 && a[2] != PLAYER_NAME && a[2] != "@p" {
                    return Err(fail("commands.generic.player.notFound", vec![]));
                }
                if !a[0].eq_ignore_ascii_case("give") {
                    return Err(usage("commands.achievement.usage"));
                }
                match known {
                    None => {
                        for (id, _) in crate::stats::ACHIEVEMENTS {
                            self.achieve(id);
                        }
                        out.push(ChatMsg::tr("commands.achievement.give.success.all", vec![PLAYER_NAME.into()]));
                    }
                    Some(id) => {
                        // the missing parents first, root down
                        let mut chain = Vec::new();
                        let mut cur = id;
                        while let Some(p) = crate::stats::ACHIEVEMENTS.iter().find(|e| e.0 == cur).and_then(|e| e.1) {
                            if self.stats_file.has_achievement_unlocked(p) {
                                break;
                            }
                            chain.push(p);
                            cur = p;
                        }
                        for p in chain.into_iter().rev() {
                            self.achieve(p);
                        }
                        self.achieve(id);
                        out.push(ChatMsg::tr(
                            "commands.achievement.give.success.one",
                            vec![PLAYER_NAME.into(), format!("\u{5}{id}")],
                        ));
                    }
                }
            }
            "enchant" => {
                if a.len() < 2 {
                    return Err(usage("commands.enchant.usage"));
                }
                if a[0] != PLAYER_NAME && a[0] != "@p" {
                    return Err(fail("commands.generic.player.notFound", vec![]));
                }
                let id = parse_int(a[1], 0, 255)?;
                let Some(held) = self.play.inv.held() else {
                    return Err(fail("commands.enchant.noItem", vec![]));
                };
                if !crate::enchant::all_ids().contains(&id) {
                    return Err(fail("commands.enchant.notFound", vec![id.to_string()]));
                }
                if !crate::enchant::can_apply(id, &held) {
                    return Err(fail("commands.enchant.cantEnchant", vec![]));
                }
                let lvl = match a.get(2) {
                    Some(s) => parse_int(s, 1, crate::enchant::max_level_of(id))?,
                    None => 1,
                };
                let mut list = held.enchantments();
                for &(other, olvl) in &list {
                    if crate::enchant::all_ids().contains(&other)
                        && !crate::enchant::can_apply_together(other, id)
                    {
                        return Err(fail(
                            "commands.enchant.cantCombine",
                            vec![format!("\u{3}{id}:{lvl}"), format!("\u{3}{other}:{olvl}")],
                        ));
                    }
                }
                // ItemStack.addEnchantment: appended to the list
                list.push((id, lvl));
                let sel = self.play.inv.selected;
                self.play.inv.main[sel] = Some(held.with_enchantments(&list));
                self.play.inv_dirty = true;
                out.push(ChatMsg::tr("commands.enchant.success", vec![]));
            }
            "playsound" => {
                if a.len() < 2 {
                    return Err(usage("commands.playsound.usage"));
                }
                if a[1] != PLAYER_NAME && a[1] != "@p" {
                    return Err(fail("commands.generic.player.notFound", vec![]));
                }
                let base = [bpos[0] as f64, bpos[1] as f64, bpos[2] as f64];
                let mut p = base;
                let mut k = 2;
                if a.len() > k {
                    p[0] = coord(base[0], a[k], -30_000_000, 30_000_000)?;
                    k += 1;
                }
                if a.len() > k {
                    p[1] = coord(base[1], a[k], 0, 0)?;
                    k += 1;
                }
                if a.len() > k {
                    p[2] = coord(base[2], a[k], -30_000_000, 30_000_000)?;
                    k += 1;
                }
                let bounded = |s: &str, max: f64| -> Result<f64, Fail> {
                    let v = parse_double(s)?;
                    if v < 0.0 {
                        return Err(fail("commands.generic.double.tooSmall", vec![format!("{v:.2}"), "0.00".into()]));
                    }
                    if v > max {
                        return Err(fail("commands.generic.double.tooBig", vec![format!("{v:.2}"), format!("{max:.2}")]));
                    }
                    Ok(v)
                };
                let mut volume = 1.0;
                let mut pitch = 1.0;
                let mut min_volume = 0.0;
                if a.len() > k {
                    volume = bounded(a[k], f32::MAX as f64)?;
                    k += 1;
                }
                if a.len() > k {
                    pitch = bounded(a[k], 2.0)?;
                    k += 1;
                }
                if a.len() > k {
                    min_volume = bounded(a[k], 1.0)?;
                }
                let range = if volume > 1.0 { volume * 16.0 } else { 16.0 };
                let d = [p[0] - feet[0], p[1] - feet[1], p[2] - feet[2]];
                let dist = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
                let name = intern(a[0]);
                if dist > range {
                    if !(min_volume > 0.0) {
                        return Err(fail("commands.playsound.playerTooFar", vec![PLAYER_NAME.into()]));
                    }
                    // two blocks from the player, towards the sound
                    let mut q = feet;
                    if dist > 0.0 {
                        for i in 0..3 {
                            q[i] += d[i] / dist * 2.0;
                        }
                    }
                    self.vehicle_sounds.push((name, q, min_volume as f32, pitch as f32));
                } else {
                    self.vehicle_sounds.push((name, p, volume as f32, pitch as f32));
                }
                out.push(ChatMsg::tr("commands.playsound.success", vec![a[0].into(), PLAYER_NAME.into()]));
            }
            "testfor" => {
                if a.len() != 1 {
                    return Err(usage("commands.testfor.usage"));
                }
                // only a command block may ask
                return Err(fail("commands.testfor.failed", vec![]));
            }
            "testforblock" => {
                if a.len() < 4 {
                    return Err(usage("commands.testforblock.usage"));
                }
                let x = block_coord(bpos[0], a[0])?;
                let y = block_coord(bpos[1], a[1])?;
                let z = block_coord(bpos[2], a[2])?;
                let id = block_by_text(a[3], out)? as u8;
                let meta = match a.get(4) {
                    Some(s) => parse_int(s, -1, 15)?,
                    None => -1,
                };
                if !(0..256).contains(&y) || !self.world.loaded(x, z) {
                    return Err(fail("commands.testforblock.outOfWorld", vec![]));
                }
                // Block.hasTileEntity
                const TILE_BLOCKS: [u8; 24] = [
                    23, 25, 36, 52, 54, 61, 62, 63, 68, 84, 116, 117, 119, 130, 137, 138, 140, 144, 146, 149, 150,
                    151, 154, 158,
                ];
                let mut want = None;
                if a.len() >= 6 && TILE_BLOCKS.contains(&id) {
                    match crate::json_nbt::parse(&a[5..].join(" ")) {
                        Ok(t @ Nbt::Compound(_)) => want = Some(t),
                        Ok(_) => return Err(fail("commands.setblock.tagError", vec!["Not a valid tag".into()])),
                        Err(e) => return Err(fail("commands.setblock.tagError", vec![e.0])),
                    }
                }
                let cur = self.world.block(x, y, z);
                if cur != id {
                    let name = |b: u8| format!("\u{4}{b}:0");
                    return Err(fail(
                        "commands.testforblock.failed.tile",
                        vec![x.to_string(), y.to_string(), z.to_string(), name(cur), name(id)],
                    ));
                }
                if meta > -1 {
                    let m = self.world.peek_meta(x, y, z) as i32;
                    if m != meta {
                        return Err(fail(
                            "commands.testforblock.failed.data",
                            vec![x.to_string(), y.to_string(), z.to_string(), m.to_string(), meta.to_string()],
                        ));
                    }
                }
                if let Some(want) = want {
                    let have = self.play.tiles_nbt(x >> 4, z >> 4).into_iter().find(|t| {
                        t.int("x") == Some(x as i64) && t.int("y") == Some(y as i64) && t.int("z") == Some(z as i64)
                    });
                    let Some(have) = have else {
                        return Err(fail(
                            "commands.testforblock.failed.tileEntity",
                            vec![x.to_string(), y.to_string(), z.to_string()],
                        ));
                    };
                    if !matches_nbt(&want, Some(&have)) {
                        return Err(fail(
                            "commands.testforblock.failed.nbt",
                            vec![x.to_string(), y.to_string(), z.to_string()],
                        ));
                    }
                }
                out.push(ChatMsg::tr(
                    "commands.testforblock.success",
                    vec![x.to_string(), y.to_string(), z.to_string()],
                ));
            }
            "tell" | "msg" | "w" => {
                if a.len() < 2 {
                    return Err(usage("commands.message.usage"));
                }
                if a[0] != PLAYER_NAME && a[0] != "@p" {
                    return Err(fail("commands.generic.player.notFound", vec![]));
                }
                let Some((_, name)) = self.cmd_sender.clone() else {
                    // the only player is the sender
                    return Err(fail("commands.message.sameTarget", vec![]));
                };
                // CommandMessage: whispered to the player, echoed back
                let text = a[1..].join(" ");
                let mut m = ChatMsg::tr("commands.message.display.incoming", vec![name, text.clone()]);
                m.color = Some('7');
                m.italic = true;
                self.chat_out.push(m);
                let mut m = ChatMsg::tr(
                    "commands.message.display.outgoing",
                    vec![PLAYER_NAME.into(), text],
                );
                m.color = Some('7');
                m.italic = true;
                out.push(m);
            }
            // CommandSpreadPlayers
            "spreadplayers" => {
                if a.len() < 6 {
                    return Err(usage("commands.spreadplayers.usage"));
                }
                // clamp_coord with a NaN base: no ~
                let centre = |s: &str| {
                    if s.starts_with('~') {
                        return Err(fail("commands.generic.num.invalid", vec!["NaN".into()]));
                    }
                    coord(0.0, s, -30_000_000, 30_000_000)
                };
                let cx = centre(a[0])?;
                let cz = centre(a[1])?;
                let min_d = |s: &str, min: f64| -> Result<f64, Fail> {
                    let v = parse_double(s)?;
                    if v < min {
                        return Err(fail("commands.generic.double.tooSmall", vec![jdouble(v), jdouble(min)]));
                    }
                    Ok(v)
                };
                let spread = min_d(a[2], 0.0)?;
                let range = min_d(a[3], spread + 1.0)?;
                let teams = match a[4] {
                    "true" | "1" => true,
                    "false" | "0" => false,
                    s => return Err(fail("commands.generic.boolean.invalid", vec![s.into()])),
                };
                let mut players = 0;
                for n in &a[5..] {
                    if *n != PLAYER_NAME && !matches!(*n, "@p" | "@a" | "@r") {
                        return Err(fail("commands.generic.player.notFound", vec![]));
                    }
                    players += 1;
                }
                out.push(ChatMsg::tr(
                    &format!("commands.spreadplayers.spreading.{}", if teams { "teams" } else { "players" }),
                    vec![players.to_string(), jdouble(range), jdouble(cx), jdouble(cz), jdouble(spread)],
                ));
                // spread: a new Random; the players (or the one team of
                // team-less players) get positions in the square
                let count = if teams { 1 } else { players };
                let seed = (crate::util::math::math_random() * (1u64 << 48) as f64) as i64;
                let mut r = JavaRandom::new(seed);
                let (x0, z0, x1, z1) = (cx - range, cz - range, cx + range, cz + range);
                let rnd = |r: &mut JavaRandom, lo: f64, hi: f64| if lo >= hi { lo } else { r.next_double() * (hi - lo) + lo };
                let mut pos: Vec<[f64; 2]> = (0..count).map(|_| [rnd(&mut r, x0, x1), rnd(&mut r, z0, z1)]).collect();
                let dist = |p: [f64; 2], q: [f64; 2]| ((p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2)).sqrt();
                let mut again = true;
                let mut least = f32::MAX as f64;
                let mut i = 0;
                while i < 10000 && again {
                    again = false;
                    least = f32::MAX as f64;
                    for k in 0..pos.len() {
                        let mut n = 0;
                        let mut away = [0.0f64; 2];
                        for o in 0..pos.len() {
                            if o != k {
                                let d = dist(pos[k], pos[o]);
                                least = least.min(d);
                                if d < spread {
                                    n += 1;
                                    away[0] += pos[o][0] - pos[k][0];
                                    away[1] += pos[o][1] - pos[k][1];
                                }
                            }
                        }
                        if n > 0 {
                            away[0] /= n as f64;
                            away[1] /= n as f64;
                            let len = crate::util::math::sqrt_double(away[0] * away[0] + away[1] * away[1]) as f64;
                            if len > 0.0 {
                                pos[k][0] -= away[0] / len;
                                pos[k][1] -= away[1] / len;
                            } else {
                                pos[k] = [rnd(&mut r, x0, x1), rnd(&mut r, z0, z1)];
                            }
                            again = true;
                        }
                        // clamp to the square
                        let p = &mut pos[k];
                        let mut clamped = false;
                        if p[0] < x0 {
                            p[0] = x0;
                            clamped = true;
                        } else if p[0] > x1 {
                            p[0] = x1;
                            clamped = true;
                        }
                        if p[1] < z0 {
                            p[1] = z0;
                            clamped = true;
                        } else if p[1] > z1 {
                            p[1] = z1;
                            clamped = true;
                        }
                        again |= clamped;
                    }
                    // isSafe looks at y 256 only (air: always safe)
                    i += 1;
                }
                if i >= 10000 {
                    return Err(fail(
                        &format!("commands.spreadplayers.failure.{}", if teams { "teams" } else { "players" }),
                        vec![pos.len().to_string(), jdouble(cx), jdouble(cz), format!("{least:.2}")],
                    ));
                }
                // setPlayerPositions: each player on its position, the
                // last one standing (one player here)
                let p = pos[pos.len() - 1];
                let (bx, bz) = (p[0].floor() as i32, p[1].floor() as i32);
                let mut y = 257;
                for k in (1..=256).rev() {
                    if crate::block::material(self.world.block(bx, k, bz)) != crate::block::Material::Air {
                        y = k + 1;
                        break;
                    }
                }
                self.teleport_to = Some([bx as f64 + 0.5, y as f64, bz as f64 + 0.5]);
                self.splayer.e.fall_distance = 0.0;
                out.push(ChatMsg::tr(
                    &format!("commands.spreadplayers.success.{}", if teams { "teams" } else { "players" }),
                    vec![pos.len().to_string(), jdouble(cx), jdouble(cz)],
                ));
                if pos.len() > 1 {
                    let mut avg = 0.0;
                    for k in 0..pos.len() {
                        let mut m = f64::MAX;
                        for o in 0..pos.len() {
                            if o != k {
                                m = m.min(dist(pos[k], pos[o]));
                            }
                        }
                        avg += m;
                    }
                    out.push(ChatMsg::tr(
                        &format!("commands.spreadplayers.info.{}", if teams { "teams" } else { "players" }),
                        vec![format!("{:.2}", avg / players as f64), i.to_string()],
                    ));
                }
            }
            // CommandMessageRaw: a JSON chat component to a player
            "scoreboard" => self.scoreboard_command(a, out)?,
            "tellraw" => {
                if a.len() < 2 {
                    return Err(usage("commands.tellraw.usage"));
                }
                if a[0] != PLAYER_NAME && a[0] != "@p" {
                    return Err(fail("commands.generic.player.notFound", vec![]));
                }
                let raw = a[1..].join(" ");
                let lang = crate::lang::shared();
                let text = crate::chat_json::parse(&raw)
                    .and_then(|j| crate::chat_json::formatted(&j, &lang))
                    .map_err(|e| fail("commands.tellraw.jsonException", vec![e]))?;
                // the formatted text as it is (a pattern with no key)
                self.broadcast(ChatMsg::tr("%s", vec![text]), out);
            }
            _ => return Err(fail("commands.generic.notFound", vec![])),
        }
        Ok(())
    }

    /// `CommandSummon.processCommand`: an entity from its name and an
    /// optional data tag (`JsonToNBT`), with what it rides.
    fn summon(&mut self, a: &[&str], bpos: [i32; 3], out: &mut Vec<ChatMsg>) -> Result<(), Fail> {
        if a.is_empty() {
            return Err(usage("commands.summon.usage"));
        }
        let mut p = [bpos[0] as f64 + 0.5, bpos[1] as f64, bpos[2] as f64 + 0.5];
        if a.len() >= 4 {
            p[0] = coord(p[0], a[1], -30_000_000, 30_000_000)?;
            p[1] = coord(p[1], a[2], -30_000_000, 30_000_000)?;
            p[2] = coord(p[2], a[3], -30_000_000, 30_000_000)?;
        }
        // World.blockExists((int) x, (int) y, (int) z)
        let (bx, by, bz) = (p[0] as i32, p[1] as i32, p[2] as i32);
        if !(0..256).contains(&by) || !self.world.loaded(bx, bz) {
            out.push(ChatMsg::tr("commands.summon.outOfWorld", vec![]));
            return Ok(());
        }
        let mut tag = Nbt::Compound(Vec::new());
        let has_tag = a.len() >= 5;
        if has_tag {
            match crate::json_nbt::parse(&a[4..].join(" ")) {
                Ok(t @ Nbt::Compound(_)) => tag = t,
                Ok(_) => {
                    out.push(ChatMsg::tr("commands.summon.tagError", vec!["Not a valid tag".into()]));
                    return Ok(());
                }
                Err(e) => {
                    out.push(ChatMsg::tr("commands.summon.tagError", vec![e.0]));
                    return Ok(());
                }
            }
        }
        tag.set("id", Nbt::String(a[0].to_string()));
        if self.summon_chain(&tag, p, !has_tag).is_none() {
            out.push(ChatMsg::tr("commands.summon.failed", vec![]));
            return Ok(());
        }
        out.push(ChatMsg::tr("commands.summon.success", vec![]));
        Ok(())
    }

    /// `summon_one`, then each `Riding` tag: made at the same place and
    /// ridden by the one above.
    pub(super) fn summon_chain(&mut self, tag: &Nbt, p: [f64; 3], egg: bool) -> Option<Summoned> {
        let first = self.summon_one(tag, p, egg)?;
        let (mut rider, mut t) = (Some(first), tag.clone());
        while rider.is_some() {
            let Some(r) = t.get("Riding").cloned() else { break };
            let below = self.summon_one(&r, p, false);
            match (rider, below) {
                (Some(Summoned::Mob(up)), Some(Summoned::Mob(down))) => {
                    if let Some(m) = self.mobs.list.iter_mut().find(|m| m.id == up) {
                        m.mount = Some(down);
                    }
                }
                // mountEntity on a boat or minecart
                (Some(Summoned::Mob(up)), Some(Summoned::Vehicle(v))) => {
                    if let Some(m) = self.mobs.list.iter_mut().find(|m| m.id == up) {
                        m.riding = Some(v);
                    }
                    if let Some(b) = self.play.vehicles.iter_mut().find(|b| b.v.id() == v) {
                        b.v.set_ridden(true);
                    }
                }
                _ => {}
            }
            rider = below;
            t = r;
        }
        Some(first)
    }

    /// `CommandScoreboard.processCommand`
    fn scoreboard_command(&mut self, a: &[&str], out: &mut Vec<ChatMsg>) -> Result<(), Fail> {
        let eq = |x: &str, y: &str| x.eq_ignore_ascii_case(y);
        let sub = a.get(1).copied().unwrap_or("");
        match a.first().copied() {
            Some(s) if eq(s, "objectives") => {
                if a.len() == 1 {
                    return Err(usage("commands.scoreboard.objectives.usage"));
                }
                if eq(sub, "list") {
                    self.sb_list_objectives(out)
                } else if eq(sub, "add") {
                    if a.len() < 4 {
                        return Err(usage("commands.scoreboard.objectives.add.usage"));
                    }
                    self.sb_add_objective(a, out)
                } else if eq(sub, "remove") {
                    if a.len() != 3 {
                        return Err(usage("commands.scoreboard.objectives.remove.usage"));
                    }
                    self.sb_objective(a[2], false)?;
                    self.scoreboard.remove_objective(a[2]);
                    out.push(ChatMsg::tr("commands.scoreboard.objectives.remove.success", vec![a[2].into()]));
                    Ok(())
                } else if eq(sub, "setdisplay") {
                    if a.len() != 3 && a.len() != 4 {
                        return Err(usage("commands.scoreboard.objectives.setdisplay.usage"));
                    }
                    self.sb_set_display(a, out)
                } else {
                    Err(usage("commands.scoreboard.objectives.usage"))
                }
            }
            Some(s) if eq(s, "players") => {
                if a.len() == 1 {
                    return Err(usage("commands.scoreboard.players.usage"));
                }
                if eq(sub, "list") {
                    if a.len() > 3 {
                        return Err(usage("commands.scoreboard.players.list.usage"));
                    }
                    self.sb_list_players(a, out)
                } else if eq(sub, "add") || eq(sub, "remove") || eq(sub, "set") {
                    if a.len() != 5 {
                        return Err(usage(&format!("commands.scoreboard.players.{}.usage", sub.to_lowercase())));
                    }
                    self.sb_set_player(a, out)
                } else if eq(sub, "reset") {
                    if a.len() != 3 {
                        return Err(usage("commands.scoreboard.players.reset.usage"));
                    }
                    let p = player_name(a[2]);
                    self.scoreboard.reset(&p);
                    out.push(ChatMsg::tr("commands.scoreboard.players.reset.success", vec![p]));
                    Ok(())
                } else {
                    Err(usage("commands.scoreboard.players.usage"))
                }
            }
            Some(s) if eq(s, "teams") => {
                if a.len() == 1 {
                    return Err(usage("commands.scoreboard.teams.usage"));
                }
                if eq(sub, "list") {
                    if a.len() > 3 {
                        return Err(usage("commands.scoreboard.teams.list.usage"));
                    }
                    self.sb_list_teams(a, out)
                } else if eq(sub, "add") {
                    if a.len() < 3 {
                        return Err(usage("commands.scoreboard.teams.add.usage"));
                    }
                    self.sb_add_team(a, out)
                } else if eq(sub, "remove") {
                    if a.len() != 3 {
                        return Err(usage("commands.scoreboard.teams.remove.usage"));
                    }
                    let t = self.sb_team(a[2])?;
                    self.scoreboard.remove_team(&t);
                    out.push(ChatMsg::tr("commands.scoreboard.teams.remove.success", vec![t]));
                    Ok(())
                } else if eq(sub, "empty") {
                    if a.len() != 3 {
                        return Err(usage("commands.scoreboard.teams.empty.usage"));
                    }
                    let t = self.sb_team(a[2])?;
                    let members = self.scoreboard.team(&t).map(|x| x.members.len()).unwrap_or(0);
                    if members == 0 {
                        return Err(fail("commands.scoreboard.teams.empty.alreadyEmpty", vec![t]));
                    }
                    self.scoreboard.team_mut(&t).unwrap().members.clear();
                    out.push(ChatMsg::tr(
                        "commands.scoreboard.teams.empty.success",
                        vec![members.to_string(), t],
                    ));
                    Ok(())
                } else if eq(sub, "join") {
                    // the sender (a player) may leave out the names
                    if a.len() < 3 {
                        return Err(usage("commands.scoreboard.teams.join.usage"));
                    }
                    self.sb_join(a, out)
                } else if eq(sub, "leave") {
                    self.sb_leave(a, out)
                } else if eq(sub, "option") {
                    if a.len() != 4 && a.len() != 5 {
                        return Err(usage("commands.scoreboard.teams.option.usage"));
                    }
                    self.sb_team_option(a, out)
                } else {
                    Err(usage("commands.scoreboard.teams.usage"))
                }
            }
            _ => Err(usage("commands.scoreboard.usage")),
        }
    }

    /// `ICommandSender.func_145748_c_`: the command block's name, or the
    /// player's as its team shows it.
    fn sender_name(&self) -> String {
        match &self.cmd_sender {
            Some((_, n)) => n.clone(),
            None => self.display_name(),
        }
    }

    /// A message for every player (`sendChatMsg`): the sender sees it
    /// either way, and a command block is not a player.
    fn broadcast(&mut self, m: ChatMsg, out: &mut Vec<ChatMsg>) {
        if self.cmd_sender.is_some() {
            self.chat_out.push(m);
        } else {
            out.push(m);
        }
    }

    /// `BlockCommandBlock.updateTick` for the blocks whose tick came:
    /// `CommandBlockLogic.trigger` (`executeCommand` as the block, its
    /// success count kept for comparators), the last message as the
    /// block's output, the operators told when `commandBlockOutput` is on
    /// (`notifyOperators`), then `updateNeighborsAboutBlockChange`.
    pub(super) fn run_command_blocks(&mut self) {
        for p in std::mem::take(&mut self.command_blocks_due) {
            if self.world.peek_block(p[0], p[1], p[2]) != crate::block::COMMAND_BLOCK {
                continue;
            }
            let Some(crate::play::Tile::CommandBlock { command, name, track, .. }) =
                self.play.tiles.get(&p).cloned()
            else {
                continue;
            };
            let (ok, output) = self.run_logic(p, &name, &command, track);
            if let Some(crate::play::Tile::CommandBlock { success, last_output, .. }) =
                self.play.tiles.get_mut(&p)
            {
                *success = ok as i32;
                if output.is_some() {
                    *last_output = output;
                }
            }
            self.world.container_signal.insert(p, ok as i32);
            self.world.notify_neighbours(p[0], p[1], p[2], crate::block::COMMAND_BLOCK);
        }
        // EntityMinecartCommandBlock: at the cart's feet (posY + 0.5)
        for id in std::mem::take(&mut self.cart_commands_due) {
            let found = self.play.vehicles.iter().find_map(|t| match &t.v {
                crate::entity::vehicle::Vehicle::Cart(c) if c.id == id && !c.e.dead => Some((
                    [
                        c.e.pos[0].floor() as i32,
                        (c.e.pos[1] + 0.5).floor() as i32,
                        c.e.pos[2].floor() as i32,
                    ],
                    c.cmd_name.clone(),
                    c.command.clone(),
                    c.cmd_track,
                )),
                _ => None,
            });
            let Some((p, name, command, track)) = found else {
                continue;
            };
            let (ok, output) = self.run_logic(p, &name, &command, track);
            for t in &mut self.play.vehicles {
                if let crate::entity::vehicle::Vehicle::Cart(c) = &mut t.v {
                    if c.id == id {
                        c.cmd_success = ok as i32;
                        if output.is_some() {
                            c.cmd_output = output.clone();
                        }
                    }
                }
            }
        }
    }

    /// `CommandBlockLogic.trigger` as `name` at `p`: whether it worked and
    /// the new last output (when tracked and something was said).
    fn run_logic(&mut self, p: [i32; 3], name: &str, command: &str, track: bool) -> (bool, Option<String>) {
        let name = name.to_string();
        {
            let line = command.strip_prefix('/').unwrap_or(command).trim().to_string();
            let mut out = Vec::new();
            self.cmd_sender = Some((p, name.clone()));
            let ok = !line.is_empty()
                && match self.run_command(&line, &mut out) {
                    Ok(()) => true,
                    Err(Fail(m)) => {
                        out.push(m);
                        false
                    }
                };
            self.cmd_sender = None;
            if crate::gamerules::string("commandBlockOutput") == "true" {
                for m in out.iter().filter(|m| is_notice(m)) {
                    let mut nested = format!("\u{6}{}", m.key);
                    for a in &m.args {
                        nested.push('\u{1f}');
                        nested.push_str(a);
                    }
                    let mut admin = ChatMsg::tr("chat.type.admin", vec![name.clone(), nested]);
                    admin.color = Some('7');
                    admin.italic = true;
                    self.chat_out.push(admin);
                }
            }
            let lang = crate::lang::shared();
            let output = match out.last() {
                // "[HH:mm:ss] " and the message, as chat JSON
                Some(m) if track => Some(json_text(&format!("[{}] {}", clock(), m.text(&lang)))),
                _ => None,
            };
            (ok, output)
        }
    }

    /// `getObjective(name, writable)`
    fn sb_objective(&self, name: &str, writable: bool) -> Result<crate::scoreboard::Objective, Fail> {
        let Some(o) = self.scoreboard.objective(name) else {
            return Err(fail("commands.scoreboard.objectiveNotFound", vec![name.into()]));
        };
        if writable && o.read_only() {
            return Err(fail("commands.scoreboard.objectiveReadOnly", vec![name.into()]));
        }
        Ok(o.clone())
    }

    /// `getTeam`
    fn sb_team(&self, name: &str) -> Result<String, Fail> {
        match self.scoreboard.team(name) {
            Some(t) => Ok(t.name.clone()),
            None => Err(fail("commands.scoreboard.teamNotFound", vec![name.into()])),
        }
    }

    fn sb_list_objectives(&mut self, out: &mut Vec<ChatMsg>) -> Result<(), Fail> {
        let list: Vec<crate::scoreboard::Objective> =
            self.scoreboard.objectives_listed().into_iter().cloned().collect();
        if list.is_empty() {
            return Err(fail("commands.scoreboard.objectives.list.empty", vec![]));
        }
        let mut head = ChatMsg::tr("commands.scoreboard.objectives.list.count", vec![list.len().to_string()]);
        head.color = Some('2');
        out.push(head);
        for o in list {
            out.push(ChatMsg::tr(
                "commands.scoreboard.objectives.list.entry",
                vec![o.name, o.display, o.criteria],
            ));
        }
        Ok(())
    }

    fn sb_add_objective(&mut self, a: &[&str], out: &mut Vec<ChatMsg>) -> Result<(), Fail> {
        let (name, crit) = (a[2], a[3]);
        if !crate::scoreboard::is_criteria(crit) {
            return Err(usage_with("commands.scoreboard.objectives.add.wrongType", vec![crit.into()]));
        }
        if self.scoreboard.objective(name).is_some() {
            return Err(fail("commands.scoreboard.objectives.add.alreadyExists", vec![name.into()]));
        }
        if name.chars().count() > 16 {
            return Err(fail("commands.scoreboard.objectives.add.tooLong", vec![name.into(), "16".into()]));
        }
        if name.is_empty() {
            return Err(usage("commands.scoreboard.objectives.add.usage"));
        }
        let display = if a.len() > 4 { a[4..].join(" ") } else { String::new() };
        if display.encode_utf16().count() > 32 {
            return Err(fail("commands.scoreboard.objectives.add.displayTooLong", vec![display, "32".into()]));
        }
        self.scoreboard.add_objective(name, crit);
        if !display.is_empty() {
            self.scoreboard.objectives.last_mut().unwrap().display = display;
        }
        out.push(ChatMsg::tr("commands.scoreboard.objectives.add.success", vec![name.into()]));
        Ok(())
    }

    fn sb_set_display(&mut self, a: &[&str], out: &mut Vec<ChatMsg>) -> Result<(), Fail> {
        let slot = a[2];
        let o = if a.len() == 4 { Some(self.sb_objective(a[3], false)?) } else { None };
        let i = ["list", "sidebar", "belowName"].iter().position(|n| n.eq_ignore_ascii_case(slot));
        let Some(i) = i else {
            return Err(fail("commands.scoreboard.objectives.setdisplay.invalidSlot", vec![slot.into()]));
        };
        let names = ["list", "sidebar", "belowName"];
        self.scoreboard.slots[i] = o.as_ref().map(|o| o.name.clone());
        match o {
            Some(o) => out.push(ChatMsg::tr(
                "commands.scoreboard.objectives.setdisplay.successSet",
                vec![names[i].into(), o.name],
            )),
            None => out.push(ChatMsg::tr(
                "commands.scoreboard.objectives.setdisplay.successCleared",
                vec![names[i].into()],
            )),
        }
        Ok(())
    }

    fn sb_list_players(&mut self, a: &[&str], out: &mut Vec<ChatMsg>) -> Result<(), Fail> {
        if let Some(p) = a.get(2) {
            let p = player_name(p);
            let scores: Vec<(String, i32)> = self
                .scoreboard
                .scores
                .iter()
                .find(|e| e.0 == p)
                .map(|e| e.1.clone())
                .unwrap_or_default();
            if scores.is_empty() {
                return Err(fail("commands.scoreboard.players.list.player.empty", vec![p]));
            }
            let mut head = ChatMsg::tr(
                "commands.scoreboard.players.list.player.count",
                vec![scores.len().to_string(), p],
            );
            head.color = Some('2');
            out.push(head);
            for (o, s) in scores {
                let display = self.scoreboard.objective(&o).map(|x| x.display.clone()).unwrap_or_default();
                out.push(ChatMsg::tr(
                    "commands.scoreboard.players.list.player.entry",
                    vec![s.to_string(), display, o],
                ));
            }
        } else {
            let names = self.scoreboard.names();
            if names.is_empty() {
                return Err(fail("commands.scoreboard.players.list.empty", vec![]));
            }
            let mut head = ChatMsg::tr("commands.scoreboard.players.list.count", vec![names.len().to_string()]);
            head.color = Some('2');
            out.push(head);
            out.push(ChatMsg::tr("%s", vec![join_nice(&names)]));
        }
        Ok(())
    }

    fn sb_set_player(&mut self, a: &[&str], out: &mut Vec<ChatMsg>) -> Result<(), Fail> {
        let op = a[1].to_lowercase();
        let p = player_name(a[2]);
        let o = self.sb_objective(a[3], true)?;
        let n = if op == "set" {
            parse_int(a[4], i32::MIN, i32::MAX)?
        } else {
            parse_int(a[4], 1, i32::MAX)?
        };
        let s = self.scoreboard.score_mut(&p, &o.name);
        match op.as_str() {
            "set" => *s = n,
            "add" => *s = s.wrapping_add(n),
            _ => *s = s.wrapping_sub(n),
        }
        let v = *s;
        out.push(ChatMsg::tr(
            "commands.scoreboard.players.set.success",
            vec![o.name, p, v.to_string()],
        ));
        Ok(())
    }

    fn sb_list_teams(&mut self, a: &[&str], out: &mut Vec<ChatMsg>) -> Result<(), Fail> {
        if let Some(t) = a.get(2) {
            let t = self.sb_team(t)?;
            let members = self.scoreboard.team(&t).unwrap().members_listed();
            if members.is_empty() {
                return Err(fail("commands.scoreboard.teams.list.player.empty", vec![t]));
            }
            let mut head = ChatMsg::tr(
                "commands.scoreboard.teams.list.player.count",
                vec![members.len().to_string(), t],
            );
            head.color = Some('2');
            out.push(head);
            out.push(ChatMsg::tr("%s", vec![join_nice(&members)]));
        } else {
            let teams: Vec<crate::scoreboard::Team> =
                self.scoreboard.teams_listed().into_iter().cloned().collect();
            if teams.is_empty() {
                return Err(fail("commands.scoreboard.teams.list.empty", vec![]));
            }
            let mut head = ChatMsg::tr("commands.scoreboard.teams.list.count", vec![teams.len().to_string()]);
            head.color = Some('2');
            out.push(head);
            for t in teams {
                out.push(ChatMsg::tr(
                    "commands.scoreboard.teams.list.entry",
                    vec![t.name, t.display, t.members.len().to_string()],
                ));
            }
        }
        Ok(())
    }

    fn sb_add_team(&mut self, a: &[&str], out: &mut Vec<ChatMsg>) -> Result<(), Fail> {
        let name = a[2];
        if self.scoreboard.team(name).is_some() {
            return Err(fail("commands.scoreboard.teams.add.alreadyExists", vec![name.into()]));
        }
        if name.chars().count() > 16 {
            return Err(fail("commands.scoreboard.teams.add.tooLong", vec![name.into(), "16".into()]));
        }
        if name.is_empty() {
            return Err(usage("commands.scoreboard.teams.add.usage"));
        }
        let display = if a.len() > 3 { a[3..].join(" ") } else { String::new() };
        if display.encode_utf16().count() > 32 {
            return Err(fail("commands.scoreboard.teams.add.displayTooLong", vec![display, "32".into()]));
        }
        let t = self.scoreboard.create_team(name);
        if !display.is_empty() {
            t.display = display;
        }
        out.push(ChatMsg::tr("commands.scoreboard.teams.add.success", vec![name.into()]));
        Ok(())
    }

    /// `joinTeam`: the names that joined, then a failure for the rest.
    fn sb_join(&mut self, a: &[&str], out: &mut Vec<ChatMsg>) -> Result<(), Fail> {
        let team = a[2];
        let names: Vec<String> = if a.len() == 3 {
            vec![PLAYER_NAME.to_string()]
        } else {
            a[3..].iter().map(|s| player_name(s)).collect()
        };
        let (mut ok, mut bad): (Vec<String>, Vec<String>) = (Vec::new(), Vec::new());
        for n in names {
            if self.scoreboard.join(&n, team) {
                if !ok.contains(&n) {
                    ok.push(n);
                }
            } else if !bad.contains(&n) {
                bad.push(n);
            }
        }
        // HashSets of the names
        let (ok, bad) = (hash_set(ok), hash_set(bad));
        if !ok.is_empty() {
            out.push(ChatMsg::tr(
                "commands.scoreboard.teams.join.success",
                vec![ok.len().to_string(), team.into(), join_nice(&ok)],
            ));
        }
        if !bad.is_empty() {
            return Err(fail(
                "commands.scoreboard.teams.join.failure",
                vec![bad.len().to_string(), team.into(), join_nice(&bad)],
            ));
        }
        Ok(())
    }

    fn sb_leave(&mut self, a: &[&str], out: &mut Vec<ChatMsg>) -> Result<(), Fail> {
        let names: Vec<String> = if a.len() == 2 {
            vec![PLAYER_NAME.to_string()]
        } else {
            a[2..].iter().map(|s| player_name(s)).collect()
        };
        let (mut ok, mut bad): (Vec<String>, Vec<String>) = (Vec::new(), Vec::new());
        for n in names {
            if self.scoreboard.leave(&n) {
                if !ok.contains(&n) {
                    ok.push(n);
                }
            } else if !bad.contains(&n) {
                bad.push(n);
            }
        }
        let (ok, bad) = (hash_set(ok), hash_set(bad));
        if !ok.is_empty() {
            out.push(ChatMsg::tr(
                "commands.scoreboard.teams.leave.success",
                vec![ok.len().to_string(), join_nice(&ok)],
            ));
        }
        if !bad.is_empty() {
            return Err(fail(
                "commands.scoreboard.teams.leave.failure",
                vec![bad.len().to_string(), join_nice(&bad)],
            ));
        }
        Ok(())
    }

    fn sb_team_option(&mut self, a: &[&str], out: &mut Vec<ChatMsg>) -> Result<(), Fail> {
        let t = self.sb_team(a[2])?;
        let opt = a[3].to_lowercase();
        let colours = || {
            join_nice(&crate::scoreboard::COLORS.iter().map(|c| c.0.to_string()).collect::<Vec<_>>())
        };
        let bools = || join_nice(&["true".to_string(), "false".to_string()]);
        if opt != "color" && opt != "friendlyfire" && opt != "seefriendlyinvisibles" {
            return Err(usage("commands.scoreboard.teams.option.usage"));
        }
        let Some(v) = a.get(4) else {
            let values = if opt == "color" { colours() } else { bools() };
            return Err(usage_with("commands.scoreboard.teams.option.noValue", vec![opt, values]));
        };
        let team = self.scoreboard.team_mut(&t).unwrap();
        if opt == "color" {
            let Some(c) = crate::scoreboard::COLORS.iter().find(|c| c.0 == v.to_lowercase()) else {
                return Err(usage_with("commands.scoreboard.teams.option.noValue", vec![opt, colours()]));
            };
            team.prefix = format!("\u{a7}{}", c.1);
            team.suffix = "\u{a7}r".into();
        } else {
            if !v.eq_ignore_ascii_case("true") && !v.eq_ignore_ascii_case("false") {
                return Err(usage_with("commands.scoreboard.teams.option.noValue", vec![opt, bools()]));
            }
            let on = v.eq_ignore_ascii_case("true");
            if opt == "friendlyfire" {
                team.friendly_fire = on;
            } else {
                team.see_invisibles = on;
            }
        }
        out.push(ChatMsg::tr(
            "commands.scoreboard.teams.option.success",
            vec![opt, t, v.to_string()],
        ));
        Ok(())
    }

    /// `EntityList.createEntityFromNBT`, `setLocationAndAngles` at `p`,
    /// `onSpawnWithEgg` for a living entity without a tag, and
    /// `spawnEntityInWorld`.
    fn summon_one(&mut self, tag: &Nbt, p: [f64; 3], egg: bool) -> Option<Summoned> {
        let mut t = tag.clone();
        t.set(
            "Pos",
            Nbt::List(6, vec![Nbt::Double(p[0]), Nbt::Double(p[1]), Nbt::Double(p[2])]),
        );
        // a Minecart of Type 0, 1, 2 is one of the three carts
        if t.string("id") == Some("Minecart") {
            let id = match t.int("Type").unwrap_or(0) {
                0 => Some("MinecartRideable"),
                1 => Some("MinecartChest"),
                2 => Some("MinecartFurnace"),
                _ => None,
            };
            if let Some(id) = id {
                t.set("id", Nbt::String(id.into()));
            }
            if let Nbt::Compound(v) = &mut t {
                v.retain(|e| e.0 != "Type");
            }
        }
        let id = t.string("id")?.to_string();
        match id.as_str() {
            "Item" => {
                let mut r = std::mem::replace(&mut self.world.rand, JavaRandom::new(0));
                self.play.item_from_nbt(&t, &mut r);
                self.world.rand = r;
                Some(Summoned::Other)
            }
            "FallingSand" => {
                self.play.falling_from_nbt(&t);
                Some(Summoned::Other)
            }
            "PrimedTnt" => {
                self.mobs.tnt_from_nbt(&t, p);
                Some(Summoned::Other)
            }
            "EyeOfEnderSignal" => {
                self.summon_eye(&t);
                Some(Summoned::Other)
            }
            // spawned even when set dead while reading (gone next tick)
            _ if self.mobs.projectile_from_nbt(&t).is_some() => Some(Summoned::Other),
            _ if self.play.vehicle_from_nbt(&t) => Some(Summoned::Vehicle(self.play.vehicles.last()?.v.id())),
            _ => {
                let id = self.mobs.from_nbt(&t)?;
                if egg {
                    let cx = crate::entity::mob::SpawnCtx::of(&mut self.world, p);
                    let mut wr = std::mem::replace(&mut self.world.rand, JavaRandom::new(0));
                    if let Some(m) = self.mobs.list.iter_mut().find(|m| m.id == id) {
                        m.on_spawn(&mut wr, &cx);
                    }
                    self.mobs.finish_jockey(id, &mut wr, &cx);
                    self.world.rand = wr;
                }
                Some(Summoned::Mob(id))
            }
        }
    }
}

/// A `HashSet<String>`'s iteration order.
fn hash_set(v: Vec<String>) -> Vec<String> {
    let e: Vec<(String, ())> = v.iter().map(|n| (n.clone(), ())).collect();
    crate::world::gen::chunk_provider::hash_map_order(&e)
        .into_iter()
        .map(|i| v[i].clone())
        .collect()
}

/// The messages `notifyOperators` sends (a command's success), not the
/// ones it gives only its sender (failures, lists, help).
fn is_notice(m: &ChatMsg) -> bool {
    m.color.is_none()
        && m.key.starts_with("commands.")
        && !m.key.contains(".list.")
        && !m.key.starts_with("commands.help")
        && !m.key.starts_with("commands.message.")
}

/// `ChatComponentText` as `IChatComponent$Serializer` writes it.
pub fn json_text(t: &str) -> String {
    let mut s = String::from("{\"text\":\"");
    for c in t.chars() {
        match c {
            '"' => s.push_str("\\\""),
            '\\' => s.push_str("\\\\"),
            '\n' => s.push_str("\\n"),
            c if (c as u32) < 0x20 => s.push_str(&format!("\\u{:04x}", c as u32)),
            c => s.push(c),
        }
    }
    s.push_str("\"}");
    s
}

/// `new SimpleDateFormat("HH:mm:ss").format(new Date())`: the local time.
fn clock() -> String {
    #[cfg(windows)]
    {
        let mut t: windows_sys::Win32::Foundation::SYSTEMTIME = unsafe { std::mem::zeroed() };
        unsafe { windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut t) };
        format!("{:02}:{:02}:{:02}", t.wHour, t.wMinute, t.wSecond)
    }
    #[cfg(not(windows))]
    {
        let s = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        format!("{:02}:{:02}:{:02}", s / 3600 % 24, s / 60 % 60, s % 60)
    }
}

/// `TileEntity.addMapping`'s name for the tile entity a block makes.
fn tile_entity_id(id: u8) -> Option<&'static str> {
    Some(match id {
        52 => "MobSpawner",
        116 => "EnchantTable",
        137 => "Control",
        63 | 68 => "Sign",
        54 | 146 => "Chest",
        23 => "Trap",
        158 => "Dropper",
        61 | 62 => "Furnace",
        154 => "Hopper",
        138 => "Beacon",
        144 => "Skull",
        140 => "FlowerPot",
        84 => "RecordPlayer",
        117 => "Cauldron",
        149 | 150 => "Comparator",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(sim: &mut Sim, line: &str) -> Vec<ChatMsg> {
        let mut ev = Vec::new();
        sim.step(&[Command::Chat(line.into())], &mut ev);
        ev.into_iter()
            .filter_map(|e| match e {
                Event::Chat(v) => Some(v),
                _ => None,
            })
            .flatten()
            .collect()
    }

    /// CommandGameRule, and what the rules do: doDaylightCycle stops the
    /// clock (and the time packet says so), keepInventory keeps the items
    /// and the levels through death.
    /// MinecraftServer.getPossibleCompletions and the commands'
    /// addTabCompletionOptions
    /// CommandSpreadPlayers and CommandMessageRaw.
    #[test]
    fn spreadplayers_and_tellraw() {
        let cfg = SimConfig {
            seed: 99,
            view: 2,
            save_dir: None,
            start_time: 6000,
            freeze_time: true,
            mode: GameMode::Creative,
        };
        let (mut sim, _) = Sim::new(&cfg);
        let m = run(&mut sim, "/spreadplayers 40 -20 1 10 false Player");
        assert_eq!(m[0].key, "commands.spreadplayers.spreading.players");
        assert_eq!(m[0].args, vec!["1", "10.0", "40.5", "-19.5", "1.0"]);
        assert_eq!(m.last().unwrap().key, "commands.spreadplayers.success.players");
        let p = sim.play.player.0;
        assert!((p[0] - 40.5).abs() <= 10.5 && (p[2] + 19.5).abs() <= 10.5, "{p:?}");
        assert_eq!(run(&mut sim, "/spreadplayers ~ 0 1 10 false Player")[0].key, "commands.generic.num.invalid");
        assert_eq!(run(&mut sim, "/spreadplayers 0 0 5 3 false Player")[0].key, "commands.generic.double.tooSmall");
        let t = run(&mut sim, r#"/tellraw @p {"text":"hi","color":"gold"}"#);
        assert_eq!((t[0].key.as_str(), t[0].args[0].as_str()), ("%s", "\u{a7}6hi\u{a7}r"));
        assert_eq!(run(&mut sim, "/tellraw @p {oops")[0].key, "commands.tellraw.jsonException");
    }

    /// CommandDefaultGameMode: the world's game type changes, the player's
    /// own does not.
    #[test]
    fn defaultgamemode_sets_the_world_type() {
        let cfg = SimConfig {
            seed: 99,
            view: 2,
            save_dir: None,
            start_time: 6000,
            freeze_time: true,
            mode: GameMode::Survival,
        };
        let (mut sim, _) = Sim::new(&cfg);
        let m = run(&mut sim, "/defaultgamemode c");
        assert_eq!((m[0].key.as_str(), m[0].args.len()), ("commands.defaultgamemode.success", 1));
        assert_eq!(sim.default_mode, Some(1));
        assert_eq!(sim.play.mode, GameMode::Survival);
        assert_eq!(run(&mut sim, "/defaultgamemode 2")[0].key, "commands.defaultgamemode.success");
        assert_eq!(sim.default_mode, Some(2));
        assert_eq!(run(&mut sim, "/defaultgamemode 5")[0].key, "commands.generic.num.tooBig");
        assert_eq!(run(&mut sim, "/defaultgamemode")[0].key, "commands.generic.usage");
    }

    #[test]
    fn tab_completion() {
        assert_eq!(tab_complete("/ga"), vec!["/gamemode", "/gamerule"]);
        assert_eq!(tab_complete("/gamerule keep"), vec!["keepInventory"]);
        assert_eq!(tab_complete("/gamerule keepInventory t"), vec!["true"]);
        assert_eq!(tab_complete("/time set n"), vec!["night"]);
        assert_eq!(tab_complete("/weather "), vec!["clear", "rain", "thunder"]);
        assert_eq!(tab_complete("/give Player minecraft:diamond_s")[0], "minecraft:diamond_sword");
        assert_eq!(tab_complete("hello p"), vec!["Player"]);
        assert!(tab_complete("/seed x").is_empty());
    }

    #[test]
    fn game_rules() {
        let cfg = SimConfig {
            seed: 99,
            view: 2,
            save_dir: None,
            start_time: 6000,
            freeze_time: false,
            mode: GameMode::Survival,
        };
        let (mut sim, _) = Sim::new(&cfg);
        let m = run(&mut sim, "/gamerule");
        assert_eq!(
            m[0].key,
            "commandBlockOutput, doDaylightCycle, doFireTick, doMobLoot, doMobSpawning, doTileDrops, keepInventory, mobGriefing and naturalRegeneration"
        );
        assert_eq!(run(&mut sim, "/gamerule keepInventory")[0].key, "keepInventory = false");
        assert_eq!(run(&mut sim, "/gamerule nope 1")[0].key, "commands.gamerule.norule");
        assert_eq!(run(&mut sim, "/gamerule doDaylightCycle false")[0].key, "commands.gamerule.success");
        let t = sim.world_time;
        let mut ev = Vec::new();
        for _ in 0..40 {
            sim.step(&[], &mut ev);
        }
        assert_eq!(sim.world_time, t, "the clock stands");
        assert!(ev.iter().any(|e| matches!(e, Event::TimeUpdate(_, w, false) if *w == t)));
        run(&mut sim, "/gamerule keepInventory true");
        run(&mut sim, "/give Player stone 5");
        run(&mut sim, "/xp 5L");
        let level = sim.splayer.xp_level;
        assert!(level >= 5);
        run(&mut sim, "/kill");
        for _ in 0..25 {
            sim.step(&[], &mut Vec::new());
        }
        assert!(sim.play.inv.main.iter().flatten().any(|s| s.id == 1), "the stone stayed");
        sim.step(&[Command::Respawn], &mut Vec::new());
        assert_eq!(sim.splayer.xp_level, level, "and the levels");
        assert_eq!(sim.rules().0["keepInventory"], "true");
    }

    #[test]
    fn commands_answer_like_vanilla() {
        let cfg = SimConfig {
            seed: 99,
            view: 2,
            save_dir: None,
            start_time: 6000,
            freeze_time: true,
            mode: GameMode::Survival,
        };
        let (mut sim, _) = Sim::new(&cfg);
        let m = run(&mut sim, "/time set night");
        assert_eq!(
            m,
            vec![ChatMsg::tr("commands.time.set", vec!["13000".into()])]
        );
        assert_eq!(sim.world_time, 13000);
        let m = run(&mut sim, "/give Player stone 5");
        assert_eq!(m[0].key, "commands.give.success");
        assert_eq!(m[0].args[1], "5");
        let m = run(&mut sim, "/give Player nothing_here");
        assert_eq!(
            m,
            vec![ChatMsg::red(
                "commands.give.notFound",
                vec!["nothing_here".into()]
            )]
        );
        let m = run(&mut sim, "/gamemode 1");
        assert_eq!(m[0].key, "commands.gamemode.success.self");
        assert_eq!(sim.play.mode, GameMode::Creative);
        let m = run(&mut sim, "/frobnicate");
        assert_eq!(m, vec![ChatMsg::red("commands.generic.notFound", vec![])]);
        let m = run(&mut sim, "/weather");
        assert_eq!(m[0].key, "commands.generic.usage");
        let m = run(&mut sim, "hello   there ");
        assert_eq!(
            m,
            vec![ChatMsg::tr(
                "chat.type.text",
                vec!["Player".into(), "hello there".into()]
            )]
        );
        let m = run(&mut sim, "/xp 3L");
        assert_eq!(m[0].key, "commands.xp.success.levels");
        assert_eq!(sim.splayer.xp_level, 3);
    }

    /// CommandAchievement gives the missing parents first, and every new
    /// achievement is announced in the chat; a ghast's fireball punched
    /// back (EntityFireball.attackEntityFrom) kills it and earns "Return
    /// to Sender".
    #[test]
    fn achievements_are_announced_and_fireballs_go_back() {
        use crate::entity::mob::{nether::Fireball, Kind};
        let cfg = SimConfig {
            seed: 99,
            view: 2,
            save_dir: None,
            start_time: 6000,
            freeze_time: true,
            mode: GameMode::Survival,
        };
        let (mut sim, _) = Sim::new(&cfg);
        for _ in 0..20 {
            sim.step(&[], &mut Vec::new());
        }
        let m = run(&mut sim, "/achievement give achievement.diamonds");
        let earned: Vec<&str> = m
            .iter()
            .filter(|c| c.key == "chat.type.achievement")
            .map(|c| c.args[1].trim_start_matches('\u{5}'))
            .collect();
        assert_eq!(
            earned,
            vec![
                "achievement.openInventory",
                "achievement.mineWood",
                "achievement.buildWorkBench",
                "achievement.buildPickaxe",
                "achievement.buildFurnace",
                "achievement.acquireIron",
                "achievement.diamonds",
            ]
        );
        assert!(m.iter().any(|c| c.key == "commands.achievement.give.success.one"));
        assert_eq!(run(&mut sim, "/achievement give nope")[0].key, "commands.achievement.unknownAchievement");
        run(&mut sim, "/achievement give achievement.portal");
        // a ghast 20 blocks north, its fireball by the player, punched back
        let f = sim.play.player.0;
        let feet = [f[0], f[1] + 30.0, f[2]];
        let look = Command::Player(feet, [180.0, 0.0], false);
        sim.step(&[look.clone()], &mut Vec::new());
        // the ghast's own random, whatever the world's spawning drew before
        sim.mobs.rand = JavaRandom::new(1);
        let mut r = JavaRandom::new(1);
        let g = sim.mobs.spawn(Kind::Ghast, [feet[0], feet[1], feet[2] - 20.0], 0.0, &mut r);
        let mut ball = Fireball::new(g, [feet[0], feet[1] + 0.5, feet[2] - 2.0], [0.0, 0.0, 1.0], false);
        assert!(ball.deflect(180.0, 0.0));
        sim.mobs.fireballs.push(ball);
        let mut sent_back = false;
        for _ in 0..60 {
            let mut ev = Vec::new();
            sim.step(&[look.clone()], &mut ev);
            for e in ev {
                if let Event::Chat(v) = e {
                    sent_back |= v.iter().any(|c| c.key == "chat.type.achievement" && c.args[1].ends_with("ghast"));
                }
            }
            if sent_back {
                break;
            }
        }
        assert!(sent_back, "Return to Sender");
        assert!(sim.mobs.list.iter().find(|m| m.id == g).map_or(true, |m| m.health <= 0.0));
    }

    /// BlockCommandBlock: a rising redstone signal runs the command once as
    /// "@" at the block, the comparator output is the success count, the
    /// operators hear of it and the block keeps the last output.
    #[test]
    fn command_block_runs_on_redstone() {
        use crate::play::Tile;
        let cfg = SimConfig {
            seed: 99,
            view: 2,
            save_dir: None,
            start_time: 6000,
            freeze_time: true,
            mode: GameMode::Creative,
        };
        let (mut sim, _) = Sim::new(&cfg);
        for _ in 0..20 {
            sim.step(&[], &mut Vec::new());
        }
        let p = sim.play.player.0;
        let b = [p[0].floor() as i32 + 3, p[1].floor() as i32 + 1, p[2].floor() as i32];
        sim.world.set_block(b[0], b[1], b[2], crate::block::COMMAND_BLOCK, 0, 3);
        sim.play.tiles.insert(b, Tile::command_block());
        sim.step(
            &[Command::SetCommandBlock(
                crate::sim::CmdTarget::Block(b),
                "/scoreboard objectives add n dummy".into(),
            )],
            &mut Vec::new(),
        );
        let mut chat = Vec::new();
        let mut ev = Vec::new();
        sim.world.set_block(b[0], b[1] + 1, b[2], crate::block::REDSTONE_BLOCK, 0, 3);
        for _ in 0..4 {
            sim.step(&[], &mut ev);
        }
        for e in ev {
            if let Event::Chat(v) = e {
                chat.extend(v);
            }
        }
        assert!(sim.scoreboard.objective("n").is_some());
        assert!(chat.iter().any(|m| m.key == "chat.type.admin" && m.args[0] == "@"), "{chat:?}");
        let Some(Tile::CommandBlock { success, last_output, .. }) = sim.play.tiles.get(&b) else {
            panic!()
        };
        assert_eq!(*success, 1);
        let o = last_output.as_ref().unwrap();
        assert!(o.contains("Added new objective") || o.contains("objectives.add.success"), "{o}");
        assert_eq!(sim.world.meta(b[0], b[1], b[2]) & 1, 1);
        // still powered: no second run (the objective exists now, so a
        // second run would fail and leave 0)
        for _ in 0..4 {
            sim.step(&[], &mut Vec::new());
        }
        assert!(matches!(sim.play.tiles.get(&b), Some(Tile::CommandBlock { success: 1, .. })));
        // a survival player may not change it
        sim.play.mode = GameMode::Survival;
        sim.step(&[Command::SetCommandBlock(crate::sim::CmdTarget::Block(b), "/say no".into())], &mut Vec::new());
        assert!(matches!(sim.play.tiles.get(&b), Some(Tile::CommandBlock { command, .. }) if command.contains("objectives")));
    }

    /// /setblock with a data tag makes a spawner of that mob; its delay
    /// runs down only while the player is within 16, then (as nothing can
    /// stand in solid stone) it waits on.
    #[test]
    fn spawner_cart_counts_down_and_resets() {
        use crate::entity::vehicle::Vehicle;
        let cfg = SimConfig {
            seed: 99,
            view: 2,
            save_dir: None,
            start_time: 6000,
            freeze_time: true,
            mode: GameMode::Creative,
        };
        let (mut sim, _) = Sim::new(&cfg);
        for _ in 0..20 {
            sim.step(&[], &mut Vec::new());
        }
        let p = sim.play.player.0;
        let c = format!(
            "/summon MinecartSpawner {} {} {} {{EntityId:Zombie,Delay:6,MinSpawnDelay:50,MaxSpawnDelay:60,SpawnCount:4}}",
            p[0] + 2.0,
            p[1],
            p[2]
        );
        assert_eq!(run(&mut sim, &c)[0].key, "commands.summon.success");
        let cart = |sim: &Sim| {
            sim.play.vehicles.iter().find_map(|t| match &t.v {
                Vehicle::Cart(c) if c.kind == crate::entity::minecart::CartKind::Spawner => {
                    Some((c.id, c.spawn_mob.clone(), c.spawn_delay, c.spawn_cfg))
                }
                _ => None,
            })
        };
        let (id, mob, d0, cf) = cart(&sim).expect("no spawner cart");
        assert_eq!((mob.as_str(), cf[0], cf[1]), ("Zombie", 50, 60));
        assert!(d0 <= 6);
        let mut ev = Vec::new();
        for _ in 0..12 {
            sim.step(&[], &mut ev);
        }
        // the delay ran out: a spawn attempt, then a new delay and the
        // cart's entity status 1 when anything spawned or too many were near
        let d = cart(&sim).unwrap().2;
        assert!(d >= 30 || d == 0 || d < 6, "{d}");
        let reset = ev.iter().any(|e| matches!(e, Event::VehicleStatus(v) if v.contains(&(id, 1))));
        assert_eq!(reset, d > 6);
        // written and read back
        let t = sim.play.vehicles.iter().find(|t| t.v.id() == id).unwrap().to_nbt(0);
        assert_eq!(t.string("EntityId"), Some("Zombie"));
        assert_eq!(t.int("MinSpawnDelay"), Some(50));
    }

    #[test]
    fn spawner_uses_spawn_data_and_potentials() {
        use crate::play::Tile;
        let cfg = SimConfig {
            seed: 99,
            view: 2,
            save_dir: None,
            start_time: 6000,
            freeze_time: true,
            mode: GameMode::Creative,
        };
        let (mut sim, _) = Sim::new(&cfg);
        for _ in 0..20 {
            sim.step(&[], &mut Vec::new());
        }
        let p = sim.play.player.0;
        let b = [p[0].floor() as i32 + 3, p[1].floor() as i32, p[2].floor() as i32];
        let c = format!(
            "/setblock {} {} {} mob_spawner 0 replace {{EntityId:Pig,Delay:1,MinSpawnDelay:30,MaxSpawnDelay:31,SpawnCount:8,MaxNearbyEntities:20,RequiredPlayerRange:16,SpawnRange:2,SpawnData:{{CustomName:Bob}},SpawnPotentials:[{{Type:Cow,Weight:1,Properties:{{CustomName:Moo}}}}]}}",
            b[0], b[1], b[2]
        );
        assert_eq!(run(&mut sim, &c)[0].key, "commands.setblock.success");
        let mut ev = Vec::new();
        for _ in 0..4 {
            sim.step(&[], &mut ev);
        }
        // the pigs came out named, without onSpawnWithEgg
        let bobs = sim.mobs.list.iter().filter(|m| m.custom_name == "Bob").count();
        assert!(bobs > 0, "no named pig");
        assert!(sim.mobs.list.iter().filter(|m| m.custom_name == "Bob").all(|m| m.kind == crate::entity::mob::Kind::Pig));
        // resetTimer picked the only potential: a cow named Moo next
        let Some(Tile::Spawner { extra, mob, .. }) = sim.play.tiles.get(&b).cloned() else { panic!() };
        assert_eq!(extra.name(&mob), "Cow");
        assert!(sim.spawners_sent.iter().any(|s| s.0 == b && s.1 == "Cow"));
        let t = sim
            .play
            .tiles_nbt(b[0] >> 4, b[2] >> 4)
            .into_iter()
            .find(|t| t.int("x") == Some(b[0] as i64) && t.int("y") == Some(b[1] as i64) && t.int("z") == Some(b[2] as i64))
            .unwrap();
        assert_eq!(t.string("EntityId"), Some("Cow"));
        assert_eq!(t.get("SpawnData").and_then(|d| d.string("CustomName")), Some("Moo"));
        assert_eq!(t.list("SpawnPotentials").len(), 1);
    }

    /// A spawner of something that is not a mob: no getCanSpawnHere, put
    /// in the world only with SpawnData; up to maxNearbyEntities of it.
    #[test]
    fn spawner_makes_lit_tnt() {
        let cfg = SimConfig {
            seed: 99,
            view: 2,
            save_dir: None,
            start_time: 6000,
            freeze_time: true,
            mode: GameMode::Creative,
        };
        let (mut sim, _) = Sim::new(&cfg);
        for _ in 0..20 {
            sim.step(&[], &mut Vec::new());
        }
        crate::gamerules::set("mobGriefing", "false");
        let p = sim.play.player.0;
        let b = [p[0].floor() as i32 + 2, p[1].floor() as i32 + 2, p[2].floor() as i32];
        let c = format!(
            "/setblock {} {} {} mob_spawner 0 replace {{EntityId:PrimedTnt,SpawnData:{{Fuse:200}},Delay:0,MinSpawnDelay:1,MaxSpawnDelay:2,SpawnCount:3,MaxNearbyEntities:5,RequiredPlayerRange:16}}",
            b[0], b[1], b[2]
        );
        assert_eq!(run(&mut sim, &c)[0].key, "commands.setblock.success");
        let mut ev = Vec::new();
        for _ in 0..12 {
            sim.step(&[], &mut ev);
        }
        // three, then two more up to the five allowed nearby
        assert_eq!(sim.mobs.tnt.len(), 5);
        assert!(sim.mobs.tnt.iter().all(|t| t.fuse > 150));
        // no SpawnData: the event, but nothing in the world
        let far = [b[0], b[1], b[2] + 1];
        let c = format!("/setblock {} {} {} mob_spawner 0 replace {{EntityId:Item,Delay:0}}", far[0], far[1], far[2]);
        run(&mut sim, &c);
        let items = sim.play.items.len();
        for _ in 0..3 {
            sim.step(&[], &mut ev);
        }
        assert_eq!(sim.play.items.len(), items);
        assert!(matches!(sim.play.tiles.get(&far), Some(crate::play::Tile::Spawner { delay, .. }) if *delay > 0));
    }

    #[test]
    fn spawner_from_setblock_counts_down() {
        use crate::play::Tile;
        let cfg = SimConfig {
            seed: 99,
            view: 2,
            save_dir: None,
            start_time: 6000,
            freeze_time: true,
            mode: GameMode::Creative,
        };
        let (mut sim, _) = Sim::new(&cfg);
        for _ in 0..20 {
            sim.step(&[], &mut Vec::new());
        }
        let p = sim.play.player.0;
        let b = [p[0].floor() as i32 + 2, p[1].floor() as i32 + 2, p[2].floor() as i32];
        let c = format!("/setblock {} {} {} mob_spawner 0 replace {{EntityId:Skeleton,Delay:9,SpawnRange:2}}", b[0], b[1], b[2]);
        assert_eq!(run(&mut sim, &c)[0].key, "commands.setblock.success");
        let Some(Tile::Spawner { mob, delay, cfg, .. }) = sim.play.tiles.get(&b).cloned() else {
            panic!("no spawner tile")
        };
        assert_eq!((mob.as_str(), delay, cfg[5], cfg[2]), ("Skeleton", 8, 2, 4));
        let mut ev = Vec::new();
        for _ in 0..3 {
            sim.step(&[], &mut ev);
        }
        assert!(matches!(sim.play.tiles.get(&b), Some(Tile::Spawner { delay: 5, .. })));
        assert!(sim.spawners_sent.iter().any(|s| s.0 == b && s.1 == "Skeleton"));
        // far away: no countdown
        let far = [b[0] + 40, b[1], b[2]];
        let c = format!("/setblock {} {} {} mob_spawner 0 replace {{Delay:9}}", far[0], far[1], far[2]);
        run(&mut sim, &c);
        for _ in 0..3 {
            sim.step(&[], &mut Vec::new());
        }
        assert!(matches!(sim.play.tiles.get(&far), Some(Tile::Spawner { delay: 9, .. })), "{:?}", sim.play.tiles.get(&far));
        // written and read back
        let t = sim
            .play
            .tiles_nbt(b[0] >> 4, b[2] >> 4)
            .into_iter()
            .find(|t| t.string("id") == Some("MobSpawner") && t.int("x") == Some(b[0] as i64))
            .unwrap();
        let mut back = crate::play::Play::new(GameMode::Survival);
        back.tile_from_nbt(&t);
        assert_eq!(back.tiles.get(&b), sim.play.tiles.get(&b));
    }

    /// CommandScoreboard: objectives, scores, teams and the sidebar.
    #[test]
    fn scoreboard_command() {
        let cfg = SimConfig {
            seed: 99,
            view: 2,
            save_dir: None,
            start_time: 6000,
            freeze_time: true,
            mode: GameMode::Creative,
        };
        let (mut sim, _) = Sim::new(&cfg);
        let k = |sim: &mut Sim, c: &str| run(sim, c)[0].key.clone();
        assert_eq!(k(&mut sim, "/scoreboard"), "commands.generic.usage");
        assert_eq!(k(&mut sim, "/scoreboard objectives list"), "commands.scoreboard.objectives.list.empty");
        assert_eq!(k(&mut sim, "/scoreboard objectives add k dummy Kill Count"), "commands.scoreboard.objectives.add.success");
        assert_eq!(sim.scoreboard.objective("k").unwrap().display, "Kill Count");
        assert_eq!(k(&mut sim, "/scoreboard objectives add k dummy"), "commands.scoreboard.objectives.add.alreadyExists");
        let m = run(&mut sim, "/scoreboard objectives add h nonsense");
        assert_eq!(m[0].key, "commands.generic.usage");
        assert!(m[0].args[0].starts_with("\u{6}commands.scoreboard.objectives.add.wrongType\u{1f}nonsense"));
        assert_eq!(k(&mut sim, "/scoreboard objectives add h health"), "commands.scoreboard.objectives.add.success");
        assert_eq!(k(&mut sim, "/scoreboard objectives add seventeen_letters dummy"), "commands.scoreboard.objectives.add.tooLong");
        let m = run(&mut sim, "/scoreboard objectives list");
        assert_eq!(m[0].key, "commands.scoreboard.objectives.list.count");
        assert_eq!(m.len(), 3);
        assert_eq!(k(&mut sim, "/scoreboard players set Alex k 5"), "commands.scoreboard.players.set.success");
        assert_eq!(k(&mut sim, "/scoreboard players add @p k 3"), "commands.scoreboard.players.set.success");
        assert_eq!(k(&mut sim, "/scoreboard players remove Alex k 2"), "commands.scoreboard.players.set.success");
        assert_eq!(k(&mut sim, "/scoreboard players add Alex k 0"), "commands.generic.num.tooSmall");
        assert_eq!(k(&mut sim, "/scoreboard players set Alex h 2"), "commands.scoreboard.objectiveReadOnly");
        assert_eq!(k(&mut sim, "/scoreboard players set Alex q 2"), "commands.scoreboard.objectiveNotFound");
        assert_eq!(*sim.scoreboard.score_mut("Alex", "k"), 3);
        assert_eq!(*sim.scoreboard.score_mut(PLAYER_NAME, "k"), 3);
        let m = run(&mut sim, "/scoreboard players list Alex");
        assert_eq!(m[0].key, "commands.scoreboard.players.list.player.count");
        assert_eq!(k(&mut sim, "/scoreboard objectives setdisplay sidebar k"), "commands.scoreboard.objectives.setdisplay.successSet");
        assert_eq!(k(&mut sim, "/scoreboard objectives setdisplay feet k"), "commands.scoreboard.objectives.setdisplay.invalidSlot");
        let side = sim.scoreboard.sidebar().expect("a sidebar");
        assert_eq!(side.title, "Kill Count");
        assert_eq!(side.rows.len(), 2);
        assert_eq!(k(&mut sim, "/scoreboard players reset Alex"), "commands.scoreboard.players.reset.success");
        assert_eq!(sim.scoreboard.sidebar().unwrap().rows.len(), 1);
        // teams
        assert_eq!(k(&mut sim, "/scoreboard teams add red Red Team"), "commands.scoreboard.teams.add.success");
        assert_eq!(k(&mut sim, "/scoreboard teams join red Alex Steve"), "commands.scoreboard.teams.join.success");
        assert_eq!(k(&mut sim, "/scoreboard teams option red color red"), "commands.scoreboard.teams.option.success");
        assert_eq!(sim.scoreboard.team("red").unwrap().prefix, "\u{a7}c");
        let m = run(&mut sim, "/scoreboard teams option red color bold");
        assert!(m[0].args[0].starts_with("\u{6}commands.scoreboard.teams.option.noValue\u{1f}color\u{1f}"));
        assert_eq!(k(&mut sim, "/scoreboard teams option red friendlyfire false"), "commands.scoreboard.teams.option.success");
        assert!(!sim.scoreboard.team("red").unwrap().friendly_fire);
        assert_eq!(k(&mut sim, "/scoreboard teams leave Alex Nobody"), "commands.scoreboard.teams.leave.success");
        assert_eq!(k(&mut sim, "/scoreboard teams empty red"), "commands.scoreboard.teams.empty.success");
        assert_eq!(k(&mut sim, "/scoreboard teams empty red"), "commands.scoreboard.teams.empty.alreadyEmpty");
        assert_eq!(k(&mut sim, "/scoreboard teams remove red"), "commands.scoreboard.teams.remove.success");
        assert_eq!(k(&mut sim, "/scoreboard teams list"), "commands.scoreboard.teams.list.empty");
        assert_eq!(k(&mut sim, "/scoreboard objectives remove k"), "commands.scoreboard.objectives.remove.success");
        assert!(sim.scoreboard.sidebar().is_none());
        assert_eq!(tab_complete("/scoreboard ob"), vec!["objectives"]);
        assert!(tab_complete("/scoreboard objectives add x d").contains(&"dummy".to_string()));
        assert!(tab_complete("/scoreboard teams option r color gr").contains(&"green".to_string()));
    }

    /// CommandSummon (with a JsonToNBT data tag and a mount),
    /// CommandEnchant, CommandPlaySound, CommandTestFor,
    /// A mob summoned with a minecart under Riding sits in it, and the
    /// save keeps the cart inside the mob's tag (not on its own), so it
    /// comes back seated.
    #[test]
    fn mob_in_minecart_summoned_and_saved() {
        use crate::entity::vehicle::Vehicle;
        let cfg = SimConfig {
            seed: 99,
            view: 2,
            save_dir: None,
            start_time: 6000,
            freeze_time: true,
            mode: GameMode::Creative,
        };
        let (mut sim, _) = Sim::new(&cfg);
        for _ in 0..20 {
            sim.step(&[], &mut Vec::new());
        }
        let m = run(&mut sim, "/summon Villager ~2 ~ ~ {Riding:{id:MinecartRideable}}");
        assert_eq!(m[0].key, "commands.summon.success");
        let cart = sim
            .play
            .vehicles
            .iter()
            .find(|b| matches!(b.v, Vehicle::Cart(_)))
            .expect("a cart");
        let cid = cart.v.id();
        assert!(cart.v.ridden());
        let v = sim.mobs.list.iter().find(|m| m.kind == crate::entity::mob::Kind::Villager).unwrap();
        assert_eq!(v.riding, Some(cid));
        let p = v.pos;
        let (cx, cz) = ((p[0].floor() as i32) >> 4, (p[2].floor() as i32) >> 4);
        let (_, ents) = Sim::chunk_lists(&sim.play, &sim.mobs, cx, cz, 0);
        assert!(!ents.iter().any(|e| e.string("id") == Some("MinecartRideable")), "not saved alone");
        let vt = ents.iter().find(|e| e.string("id") == Some("Villager")).unwrap();
        assert_eq!(vt.get("Riding").and_then(|r| r.string("id")), Some("MinecartRideable"));
        // read back into a fresh world
        let (mut back, _) = Sim::new(&cfg);
        let play = &mut back.play;
        let top = back
            .mobs
            .from_nbt_with_mounts(vt, &mut |t| {
                play.vehicle_from_nbt(t).then(|| {
                    let v = &mut play.vehicles.last_mut().unwrap().v;
                    v.set_ridden(true);
                    v.id()
                })
            })
            .unwrap();
        let cart = back.play.vehicles.last().unwrap();
        assert!(cart.v.ridden());
        assert_eq!(back.mobs.list.iter().find(|m| m.id == top).unwrap().riding, Some(cart.v.id()));
    }

    /// CommandTestForBlock and CommandMessage.
    #[test]
    fn summon_enchant_and_friends() {
        use crate::entity::mob::Kind;
        let cfg = SimConfig {
            seed: 99,
            view: 2,
            save_dir: None,
            start_time: 6000,
            freeze_time: true,
            mode: GameMode::Creative,
        };
        let (mut sim, _) = Sim::new(&cfg);
        for _ in 0..20 {
            sim.step(&[], &mut Vec::new());
        }
        let before = sim.mobs.list.len();
        let m = run(&mut sim, "/summon Zombie ~ ~ ~2 {CustomName:\"Bob\",IsBaby:1b,Riding:{id:Chicken}}");
        assert_eq!(m[0].key, "commands.summon.success", "{m:?}");
        assert!(sim.mobs.list.len() >= before + 2);
        let z = sim.mobs.list.iter().find(|m| m.kind == Kind::Zombie && m.custom_name == "Bob").unwrap();
        assert!(z.is_child());
        let mount = z.mount.expect("rides the chicken");
        assert!(sim.mobs.list.iter().any(|m| m.id == mount && m.kind == Kind::Chicken));
        assert_eq!(run(&mut sim, "/summon Mob")[0].key, "commands.summon.failed");
        assert_eq!(run(&mut sim, "/summon Pig ~ ~ ~ {a:[1}")[0].key, "commands.summon.tagError");
        assert_eq!(run(&mut sim, "/summon MinecartRideable")[0].key, "commands.summon.success");
        assert_eq!(run(&mut sim, "/summon Item ~ ~ ~ {Item:{id:264,Count:3b}}")[0].key, "commands.summon.success");
        // projectiles: read like a saved chunk's, then written back
        let (na, nt, nf) = (sim.mobs.arrows.len(), sim.mobs.throwables.len(), sim.mobs.fireballs.len());
        for c in [
            "/summon Arrow ~ ~5 ~ {damage:7.5d,pickup:1b}",
            "/summon Snowball ~ ~5 ~",
            "/summon ThrownPotion ~ ~5 ~ {Potion:{id:373,Damage:16421s,Count:1b}}",
            "/summon Fireball ~ ~9 ~ {direction:[0.0d,0.1d,0.0d],ExplosionPower:3}",
            "/summon SmallFireball ~ ~5 ~",
        ] {
            assert_eq!(run(&mut sim, c)[0].key, "commands.summon.success", "{c}");
        }
        assert_eq!(sim.mobs.arrows.len(), na + 1);
        assert_eq!(sim.mobs.throwables.len(), nt + 2);
        // no "direction": set dead while reading
        assert_eq!(sim.mobs.fireballs.len(), nf + 1);
        let a = sim.mobs.arrows.last().unwrap();
        assert_eq!((a.damage, a.pickup), (7.5, 1));
        assert_eq!(sim.mobs.throwables.last().unwrap().kind, crate::entity::throwable::Kind::Potion(16421));
        let f = sim.mobs.fireballs.last().unwrap();
        assert_eq!(f.power, 3);
        let p = sim.play.player.0;
        let (cx, cz) = ((p[0].floor() as i32) >> 4, (p[2].floor() as i32) >> 4);
        let saved = sim.mobs.projectiles_nbt(cx, cz, 0);
        let mut again = crate::entity::mob::Mobs::default();
        for t in &saved {
            assert_eq!(again.projectile_from_nbt(t), Some(true), "{t:?}");
        }
        assert_eq!(again.fireballs.last().unwrap().power, 3);
        assert_eq!(again.arrows.last().unwrap().damage, 7.5);
        assert_eq!(run(&mut sim, "/summon EyeOfEnderSignal ~ ~2 ~")[0].key, "commands.summon.success");
        assert_eq!(run(&mut sim, "/summon LeashKnot ~ ~2 ~")[0].key, "commands.summon.success");
        // enchant the held item
        let sel = sim.play.inv.selected;
        sim.play.inv.main = [None; 36];
        assert_eq!(run(&mut sim, "/enchant Player 16")[0].key, "commands.enchant.noItem");
        run(&mut sim, "/give Player diamond_sword");
        assert!(sim.play.inv.main[sel].is_some_and(|s| s.id == 276));
        assert_eq!(run(&mut sim, "/enchant Player 16 5")[0].key, "commands.enchant.success");
        assert_eq!(run(&mut sim, "/enchant Player 17")[0].key, "commands.enchant.cantCombine");
        assert_eq!(run(&mut sim, "/enchant Player 48")[0].key, "commands.enchant.cantEnchant");
        assert_eq!(run(&mut sim, "/enchant Player 16 6")[0].key, "commands.generic.num.tooBig");
        assert_eq!(sim.play.inv.main[sel].unwrap().enchantments(), vec![(16, 5)]);
        // playsound and the rest
        let mut ev = Vec::new();
        sim.step(&[Command::Chat("/playsound random.levelup Player".into())], &mut ev);
        assert!(ev.iter().any(|e| matches!(e, Event::Sounds(v) if v.iter().any(|s| s.0 == "random.levelup"))));
        assert_eq!(run(&mut sim, "/playsound a.b Player ~100 ~ ~")[0].key, "commands.playsound.playerTooFar");
        assert_eq!(run(&mut sim, "/testfor Player")[0].key, "commands.testfor.failed");
        assert_eq!(run(&mut sim, "/tell Player hi")[0].key, "commands.message.sameTarget");
        let f = sim.play.player.0;
        let (x, y, z) = (f[0].floor() as i32, (f[1] + 0.5).floor() as i32 - 1, f[2].floor() as i32);
        let b = sim.world.block(x, y, z);
        let name = crate::item_data::BLOCK_NAMES.iter().find(|e| e.0 == b as u16).unwrap().1;
        assert_eq!(run(&mut sim, &format!("/testforblock ~ ~-1 ~ {name}"))[0].key, "commands.testforblock.success");
        assert_eq!(run(&mut sim, "/testforblock ~ ~-1 ~ bedrock")[0].key, "commands.testforblock.failed.tile");
    }
}

#[cfg(test)]
mod enchant_tests {
    use super::*;

    #[test]
    fn enchanting_table_enchants_and_costs_levels() {
        let cfg = SimConfig {
            seed: 99,
            view: 2,
            save_dir: None,
            start_time: 6000,
            freeze_time: true,
            mode: GameMode::Survival,
        };
        let (mut sim, start) = Sim::new(&cfg);
        let mut ev = Vec::new();
        for _ in 0..40 {
            sim.step(&[], &mut ev);
        }
        let p = [
            start.pos[0].floor() as i32,
            start.pos[1].floor() as i32 + 5,
            start.pos[2].floor() as i32 + 3,
        ];
        sim.world
            .set_block(p[0], p[1], p[2], block::ENCHANTING_TABLE, 0, 3);
        sim.splayer.xp_level = 30;
        sim.play.inv.main[0] = Some(Stack::new(276, 0, 1));
        // ContainerEnchantment.rand is new Random(): fix it for the test
        sim.play.enchant_rand = crate::java::JavaRandom::new(1);
        sim.step(
            &[
                Command::Use {
                    target: p,
                    face: [0, 1, 0],
                    sneaking: false,
                    hit: [0.5, 1.0, 0.5],
                },
                // hotbar 0 is slot 28 of ContainerEnchantment
                Command::WindowClick {
                    slot: 28,
                    button: 0,
                    mode: 1,
                },
            ],
            &mut ev,
        );
        assert_eq!(sim.play.enchant_slot[0].map(|s| s.id), Some(276));
        let lv = sim.play.enchant_levels;
        // the three slots are rolled apart: no order between them
        assert!(lv.iter().all(|&l| l >= 1), "{lv:?}");
        sim.step(&[Command::EnchantItem(2)], &mut ev);
        let s = sim.play.enchant_slot[0].unwrap();
        assert!(!s.enchantments().is_empty());
        assert_eq!(sim.splayer.xp_level, 30 - lv[2]);
        // closing throws the sword out
        sim.step(&[Command::CloseWindow], &mut ev);
        assert!(sim.play.enchant_slot[0].is_none());
    }

    #[test]
    fn anvil_repairs_renames_and_costs_levels() {
        let cfg = SimConfig {
            seed: 99,
            view: 2,
            save_dir: None,
            start_time: 6000,
            freeze_time: true,
            mode: GameMode::Survival,
        };
        let (mut sim, start) = Sim::new(&cfg);
        let mut ev = Vec::new();
        for _ in 0..40 {
            sim.step(&[], &mut ev);
        }
        let p = [
            start.pos[0].floor() as i32,
            start.pos[1].floor() as i32 + 5,
            start.pos[2].floor() as i32 + 3,
        ];
        // a support under it, or it falls
        sim.world
            .set_block(p[0], p[1] - 1, p[2], block::STONE, 0, 3);
        sim.world.set_block(p[0], p[1], p[2], block::ANVIL, 0, 3);
        sim.splayer.xp_level = 30;
        sim.play.inv.main[0] = Some(Stack::new(276, 1000, 1));
        sim.play.inv.main[1] = Some(Stack::new(264, 0, 5));
        sim.step(
            &[
                Command::Use {
                    target: p,
                    face: [0, 1, 0],
                    sneaking: false,
                    hit: [0.5, 1.0, 0.5],
                },
                // hotbar 0 and 1 are slots 30 and 31 of ContainerRepair
                Command::WindowClick {
                    slot: 30,
                    button: 0,
                    mode: 1,
                },
                Command::WindowClick {
                    slot: 31,
                    button: 0,
                    mode: 1,
                },
                Command::RenameItem("Edge".into()),
            ],
            &mut ev,
        );
        assert_eq!(sim.play.repair_slots[0].map(|s| s.id), Some(276));
        assert_eq!(sim.play.repair_slots[1].map(|s| s.count), Some(5));
        // 3 + 3 + 2 for three diamonds, 7 for the name
        let v = sim.play.view();
        assert_eq!(v.repair_cost, 15);
        // take the output
        sim.step(
            &[Command::WindowClick {
                slot: 2,
                button: 0,
                mode: 0,
            }],
            &mut ev,
        );
        let got = sim.play.inv.cursor.unwrap();
        assert_eq!((got.id, got.meta), (276, 0));
        assert_eq!(got.custom_name().as_deref(), Some("Edge"));
        assert_eq!(got.repair_cost(), 2);
        assert_eq!(sim.splayer.xp_level, 15);
        assert!(sim.play.repair_slots[0].is_none());
        assert_eq!(sim.play.repair_slots[1].map(|s| s.count), Some(2));
        // closing throws the diamonds out
        sim.step(&[Command::CloseWindow], &mut ev);
        assert!(sim.play.repair_slots[1].is_none());
    }
}
