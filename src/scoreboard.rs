//! `Scoreboard`, `ScoreObjective`, `Score`, `ScorePlayerTeam` and
//! `ScoreboardSaveData` (data/scoreboard.dat). The game keeps them in
//! `HashMap`s and `HashSet`s: whatever lists them goes through
//! `hash_map_order` (Java 8's iteration order) to come out the same way.

use crate::world::anvil::{compound, list, Nbt};
use crate::world::gen::chunk_provider::hash_map_order;

/// `IScoreObjectiveCriteria.INSTANCES`: the fixed ones; every `StatBase`
/// adds its own id (`ObjectiveStat`).
pub const FIXED_CRITERIA: [&str; 5] = ["dummy", "deathCount", "playerKillCount", "totalKillCount", "health"];

/// Whether `name` is a criteria `objectives add` takes.
pub fn is_criteria(name: &str) -> bool {
    if FIXED_CRITERIA.contains(&name) || crate::stats::is_achievement(name) {
        return true;
    }
    if crate::gui_stats::is_general(name) {
        return true;
    }
    // StatList's per item / block / entity statistics
    for p in ["stat.craftItem.", "stat.mineBlock.", "stat.useItem.", "stat.breakItem."] {
        if let Some(id) = name.strip_prefix(p) {
            return id
                .parse::<u16>()
                .ok()
                .is_some_and(|i| crate::item_table::get(i).is_some());
        }
    }
    for p in ["stat.killEntity.", "stat.entityKilledBy."] {
        if let Some(e) = name.strip_prefix(p) {
            // EntityList.entityEggs
            return EGGS.contains(&e);
        }
    }
    false
}

/// `EntityList.entityEggs`: the mobs with a spawn egg.
const EGGS: [&str; 24] = [
    "Creeper", "Skeleton", "Spider", "Zombie", "Slime", "Ghast", "PigZombie", "Enderman",
    "CaveSpider", "Silverfish", "Blaze", "LavaSlime", "Bat", "Witch", "Pig", "Sheep", "Cow",
    "Chicken", "Squid", "Wolf", "MushroomCow", "Ozelot", "EntityHorse", "Villager",
];

#[derive(Clone, Debug, PartialEq)]
pub struct Objective {
    pub name: String,
    pub criteria: String,
    pub display: String,
}

impl Objective {
    /// `IScoreObjectiveCriteria.isReadOnly`: only health.
    pub fn read_only(&self) -> bool {
        self.criteria == "health"
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Team {
    pub name: String,
    pub display: String,
    pub prefix: String,
    pub suffix: String,
    pub friendly_fire: bool,
    pub see_invisibles: bool,
    /// `membershipSet` in insertion order.
    pub members: Vec<String>,
}

impl Team {
    /// `ScorePlayerTeam.formatString`
    pub fn format(&self, s: &str) -> String {
        format!("{}{}{}", self.prefix, s, self.suffix)
    }

    /// `membershipSet` as the game lists it.
    pub fn members_listed(&self) -> Vec<String> {
        order(&self.members)
    }
}

/// The names in `HashSet` / `HashMap` key order.
fn order(names: &[String]) -> Vec<String> {
    let e: Vec<(String, ())> = names.iter().map(|n| (n.clone(), ())).collect();
    hash_map_order(&e).into_iter().map(|i| names[i].clone()).collect()
}

/// What the client draws for the sidebar: the title and each row's
/// formatted name and score, lowest first.
#[derive(Clone, Debug, PartialEq)]
pub struct Sidebar {
    pub title: String,
    pub rows: Vec<(String, i32)>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Scoreboard {
    /// `scoreObjectives` in insertion order.
    pub objectives: Vec<Objective>,
    /// `entitiesScoreObjectives`: each name's scores by objective.
    pub scores: Vec<(String, Vec<(String, i32)>)>,
    /// `objectiveDisplaySlots`: list, sidebar, belowName.
    pub slots: [Option<String>; 3],
    pub teams: Vec<Team>,
}

impl Scoreboard {
    pub fn objective(&self, name: &str) -> Option<&Objective> {
        self.objectives.iter().find(|o| o.name == name)
    }

    pub fn add_objective(&mut self, name: &str, criteria: &str) {
        self.objectives.push(Objective {
            name: name.to_string(),
            criteria: criteria.to_string(),
            display: name.to_string(),
        });
    }

    /// `removeObjective`: off the display slots and every score.
    pub fn remove_objective(&mut self, name: &str) {
        self.objectives.retain(|o| o.name != name);
        for s in self.slots.iter_mut() {
            if s.as_deref() == Some(name) {
                *s = None;
            }
        }
        for (_, v) in self.scores.iter_mut() {
            v.retain(|e| e.0 != name);
        }
    }

    /// `getValueFromObjective`: the score, made at 0 if missing.
    pub fn score_mut(&mut self, player: &str, objective: &str) -> &mut i32 {
        let i = match self.scores.iter().position(|e| e.0 == player) {
            Some(i) => i,
            None => {
                self.scores.push((player.to_string(), Vec::new()));
                self.scores.len() - 1
            }
        };
        let v = &mut self.scores[i].1;
        let j = match v.iter().position(|e| e.0 == objective) {
            Some(j) => j,
            None => {
                v.push((objective.to_string(), 0));
                v.len() - 1
            }
        };
        &mut v[j].1
    }

    /// `getSortedScores`: by points, ties in the map's order.
    pub fn sorted_scores(&self, objective: &str) -> Vec<(String, i32)> {
        let mut out: Vec<(String, i32)> = Vec::new();
        for i in hash_map_order(&self.scores) {
            let (name, v) = &self.scores[i];
            if let Some(s) = v.iter().find(|e| e.0 == objective) {
                out.push((name.clone(), s.1));
            }
        }
        out.sort_by_key(|e| e.1);
        out
    }

    /// `getObjectiveNames`: everyone with scores, in map order.
    pub fn names(&self) -> Vec<String> {
        hash_map_order(&self.scores).into_iter().map(|i| self.scores[i].0.clone()).collect()
    }

    /// `getScoreObjectives` in map order.
    pub fn objectives_listed(&self) -> Vec<&Objective> {
        let e: Vec<(String, ())> = self.objectives.iter().map(|o| (o.name.clone(), ())).collect();
        hash_map_order(&e).into_iter().map(|i| &self.objectives[i]).collect()
    }

    /// `getTeams` in map order.
    pub fn teams_listed(&self) -> Vec<&Team> {
        let e: Vec<(String, ())> = self.teams.iter().map(|t| (t.name.clone(), ())).collect();
        hash_map_order(&e).into_iter().map(|i| &self.teams[i]).collect()
    }

    /// `removeScores`
    pub fn reset(&mut self, player: &str) {
        self.scores.retain(|e| e.0 != player);
    }

    /// Adds one to each of `player`'s objectives of `criteria`
    /// (`incrementScore` for the objectives of a criteria).
    pub fn bump(&mut self, player: &str, criteria: &str) {
        let names: Vec<String> = self
            .objectives
            .iter()
            .filter(|o| o.criteria == criteria)
            .map(|o| o.name.clone())
            .collect();
        for n in names {
            let s = self.score_mut(player, &n);
            *s = s.wrapping_add(1);
        }
    }

    /// `ScoreHealthCriteria.setScore` for one player.
    pub fn set_health(&mut self, player: &str, health: f32) {
        let names: Vec<String> = self
            .objectives
            .iter()
            .filter(|o| o.criteria == "health")
            .map(|o| o.name.clone())
            .collect();
        for n in names {
            *self.score_mut(player, &n) = health.ceil() as i32;
        }
    }

    pub fn team(&self, name: &str) -> Option<&Team> {
        self.teams.iter().find(|t| t.name == name)
    }

    pub fn team_mut(&mut self, name: &str) -> Option<&mut Team> {
        self.teams.iter_mut().find(|t| t.name == name)
    }

    pub fn create_team(&mut self, name: &str) -> &mut Team {
        self.teams.push(Team {
            name: name.to_string(),
            display: name.to_string(),
            prefix: String::new(),
            suffix: String::new(),
            friendly_fire: true,
            see_invisibles: true,
            members: Vec::new(),
        });
        self.teams.last_mut().unwrap()
    }

    pub fn remove_team(&mut self, name: &str) {
        self.teams.retain(|t| t.name != name);
    }

    /// `getPlayersTeam`
    pub fn players_team(&self, player: &str) -> Option<&Team> {
        self.teams.iter().find(|t| t.members.iter().any(|m| m == player))
    }

    /// `addPlayerToTeam`: false when there is no such team.
    pub fn join(&mut self, player: &str, team: &str) -> bool {
        if self.team(team).is_none() {
            return false;
        }
        self.leave(player);
        self.team_mut(team).unwrap().members.push(player.to_string());
        true
    }

    /// `removePlayerFromTeams`: false when on no team.
    pub fn leave(&mut self, player: &str) -> bool {
        let mut left = false;
        for t in self.teams.iter_mut() {
            let n = t.members.len();
            t.members.retain(|m| m != player);
            left |= t.members.len() != n;
        }
        left
    }

    /// `ScorePlayerTeam.formatPlayerName`
    pub fn formatted(&self, player: &str) -> String {
        match self.players_team(player) {
            Some(t) => t.format(player),
            None => player.to_string(),
        }
    }

    /// The player list's row for `player` while the "list" slot has an
    /// objective: the team-formatted name and the score (0 when unset,
    /// as `getValueFromObjective` makes it).
    pub fn list_row(&self, player: &str) -> Option<(String, i32)> {
        let o = self.objective(self.slots[0].as_deref()?)?;
        let score = self
            .scores
            .iter()
            .find(|e| e.0 == player)
            .and_then(|e| e.1.iter().find(|s| s.0 == o.name))
            .map_or(0, |s| s.1);
        Some((self.formatted(player), score))
    }

    /// `GuiIngame.renderScoreboard`'s data: none past 15 rows.
    pub fn sidebar(&self) -> Option<Sidebar> {
        let o = self.objective(self.slots[1].as_deref()?)?;
        let rows = self.sorted_scores(&o.name);
        if rows.len() > 15 {
            return None;
        }
        Some(Sidebar {
            title: o.display.clone(),
            rows: rows.into_iter().map(|(n, s)| (self.formatted(&n), s)).collect(),
        })
    }

    /// `ScoreboardSaveData.writeToNBT` under "data".
    pub fn to_nbt(&self) -> Nbt {
        let objectives = self
            .objectives_listed()
            .into_iter()
            .map(|o| {
                compound(vec![
                    ("Name", Nbt::String(o.name.clone())),
                    ("CriteriaName", Nbt::String(o.criteria.clone())),
                    ("DisplayName", Nbt::String(o.display.clone())),
                ])
            })
            .collect();
        let mut scores = Vec::new();
        for i in hash_map_order(&self.scores) {
            let (name, v) = &self.scores[i];
            for (o, s) in v {
                scores.push(compound(vec![
                    ("Name", Nbt::String(name.clone())),
                    ("Objective", Nbt::String(o.clone())),
                    ("Score", Nbt::Int(*s)),
                ]));
            }
        }
        let teams = self
            .teams_listed()
            .into_iter()
            .map(|t| {
                compound(vec![
                    ("Name", Nbt::String(t.name.clone())),
                    ("DisplayName", Nbt::String(t.display.clone())),
                    ("Prefix", Nbt::String(t.prefix.clone())),
                    ("Suffix", Nbt::String(t.suffix.clone())),
                    ("AllowFriendlyFire", Nbt::Byte(t.friendly_fire as i8)),
                    ("SeeFriendlyInvisibles", Nbt::Byte(t.see_invisibles as i8)),
                    (
                        "Players",
                        Nbt::List(8, t.members_listed().into_iter().map(Nbt::String).collect()),
                    ),
                ])
            })
            .collect();
        let mut v = vec![
            ("Objectives", Nbt::List(10, objectives)),
            ("PlayerScores", Nbt::List(10, scores)),
            ("Teams", Nbt::List(10, teams)),
        ];
        let slots: Vec<(String, Nbt)> = (0..3)
            .filter_map(|i| self.slots[i].as_ref().map(|n| (format!("slot_{i}"), Nbt::String(n.clone()))))
            .collect();
        if !slots.is_empty() {
            v.push(("DisplaySlots", Nbt::Compound(slots)));
        }
        let _ = list;
        compound(v)
    }

    /// `ScoreboardSaveData.readFromNBT`
    pub fn from_nbt(t: &Nbt) -> Scoreboard {
        let mut sb = Scoreboard::default();
        for o in t.list("Objectives") {
            let name = o.string("Name").unwrap_or("").to_string();
            let crit = o.string("CriteriaName").unwrap_or("dummy").to_string();
            if sb.objective(&name).is_some() {
                continue;
            }
            sb.add_objective(&name, &crit);
            if let Some(d) = o.string("DisplayName") {
                sb.objectives.last_mut().unwrap().display = d.to_string();
            }
        }
        for s in t.list("PlayerScores") {
            let (Some(n), Some(o)) = (s.string("Name"), s.string("Objective")) else {
                continue;
            };
            if sb.objective(o).is_none() {
                continue;
            }
            let (n, o) = (n.to_string(), o.to_string());
            *sb.score_mut(&n, &o) = s.int("Score").unwrap_or(0) as i32;
        }
        if let Some(d) = t.get("DisplaySlots") {
            for i in 0..3 {
                if let Some(n) = d.string(&format!("slot_{i}")) {
                    sb.slots[i] = sb.objective(n).map(|o| o.name.clone());
                }
            }
        }
        for e in t.list("Teams") {
            let name = e.string("Name").unwrap_or("").to_string();
            if sb.team(&name).is_some() {
                continue;
            }
            let tm = sb.create_team(&name);
            tm.display = e.string("DisplayName").unwrap_or(&name).to_string();
            tm.prefix = e.string("Prefix").unwrap_or("").to_string();
            tm.suffix = e.string("Suffix").unwrap_or("").to_string();
            if let Some(v) = e.int("AllowFriendlyFire") {
                tm.friendly_fire = v != 0;
            }
            if let Some(v) = e.int("SeeFriendlyInvisibles") {
                tm.see_invisibles = v != 0;
            }
            let players: Vec<String> = e
                .list("Players")
                .iter()
                .filter_map(|p| match p {
                    Nbt::String(s) => Some(s.clone()),
                    _ => None,
                })
                .collect();
            for p in players {
                sb.join(&p, &name);
            }
        }
        sb
    }

    pub fn load(world_dir: &std::path::Path) -> Scoreboard {
        crate::map::read_gz(&world_dir.join("data").join("scoreboard.dat"))
            .and_then(|n| n.get("data").map(Scoreboard::from_nbt))
            .unwrap_or_default()
    }

    pub fn save(&self, world_dir: &std::path::Path) -> std::io::Result<()> {
        let d = world_dir.join("data");
        std::fs::create_dir_all(&d)?;
        crate::map::write_gz(&d.join("scoreboard.dat"), &compound(vec![("data", self.to_nbt())]))
    }
}

/// `EnumChatFormatting.getValidValues(true, false)`: the colours and reset.
pub const COLORS: [(&str, char); 17] = [
    ("black", '0'),
    ("dark_blue", '1'),
    ("dark_green", '2'),
    ("dark_aqua", '3'),
    ("dark_red", '4'),
    ("dark_purple", '5'),
    ("gold", '6'),
    ("gray", '7'),
    ("dark_gray", '8'),
    ("blue", '9'),
    ("green", 'a'),
    ("aqua", 'b'),
    ("red", 'c'),
    ("light_purple", 'd'),
    ("yellow", 'e'),
    ("white", 'f'),
    ("reset", 'r'),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sorted_saved_and_loaded() {
        let mut sb = Scoreboard::default();
        sb.add_objective("kills", "totalKillCount");
        sb.add_objective("hp", "health");
        *sb.score_mut("Player", "kills") = 3;
        *sb.score_mut("Bob", "kills") = 1;
        *sb.score_mut("Ann", "kills") = 3;
        sb.slots[1] = Some("kills".into());
        sb.create_team("red").prefix = "\u{a7}c".into();
        sb.team_mut("red").unwrap().suffix = "\u{a7}r".into();
        assert!(sb.join("Bob", "red"));
        let side = sb.sidebar().unwrap();
        assert_eq!(side.rows[0], ("\u{a7}cBob\u{a7}r".to_string(), 1));
        assert_eq!(side.rows.len(), 3);
        sb.bump("Player", "totalKillCount");
        assert_eq!(*sb.score_mut("Player", "kills"), 4);
        let back = Scoreboard::from_nbt(&sb.to_nbt());
        assert_eq!(back.sidebar(), sb.sidebar());
        assert_eq!(back.players_team("Bob").map(|t| t.name.as_str()), Some("red"));
        sb.remove_objective("kills");
        assert!(sb.sidebar().is_none());
    }
}
