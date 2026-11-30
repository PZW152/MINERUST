//! `net.minecraft.village`: `VillageCollection`, `Village` and
//! `VillageDoorInfo`. Villages are found from the wooden doors around the
//! villagers; they give villagers and iron golems a home, count the
//! population for breeding and golems, remember who attacked them, and keep
//! the player's reputation. Saved as `data/villages.dat`.

use crate::block;
use crate::entity::player::Aabb;
use crate::entity::mob::ai::Target;
use crate::util::math;
use crate::world::anvil::{compound, list, Nbt};
use crate::world::server::ServerWorld;
use std::collections::BTreeMap;

/// `VillageDoorInfo`. `uid` stands for the object itself (the tasks hold
/// on to a door that may leave its village: `isDetachedFromVillageFlag`).
#[derive(Clone, Debug)]
pub struct Door {
    pub x: i32,
    pub y: i32,
    pub z: i32,
    pub idx: i32,
    pub idz: i32,
    pub last_activity: i32,
    pub restriction: i32,
    pub uid: u32,
}

impl Door {
    /// `getDistanceSquared`
    pub fn dist2(&self, x: i32, y: i32, z: i32) -> i32 {
        let (a, b, c) = (x - self.x, y - self.y, z - self.z);
        a * a + b * b + c * c
    }

    /// `getInsideDistanceSquare`
    pub fn inside_dist2(&self, x: i32, y: i32, z: i32) -> i32 {
        let (a, b, c) = (x - self.x - self.idx, y - self.y, z - self.z - self.idz);
        a * a + b * b + c * c
    }

    pub fn inside_x(&self) -> i32 {
        self.x + self.idx
    }

    pub fn inside_z(&self) -> i32 {
        self.z + self.idz
    }

    /// `isInside`
    pub fn is_inside(&self, x: i32, z: i32) -> bool {
        (x - self.x) * self.idx + (z - self.z) * self.idz >= 0
    }
}

/// `ChunkCoordinates.getDistanceSquared` (a float of the int differences)
fn coord_dist2(c: [i32; 3], x: i32, y: i32, z: i32) -> f32 {
    let a = (c[0] - x) as f32;
    let b = (c[1] - y) as f32;
    let d = (c[2] - z) as f32;
    a * a + b * b + d * d
}

/// What a village needs from the mobs this tick.
pub struct Ents<'a> {
    /// Boxes of the living villagers and iron golems.
    pub villagers: &'a [Aabb],
    pub golems: &'a [Aabb],
    /// `isEntityAlive` of an aggressor.
    pub alive: &'a dyn Fn(Target) -> bool,
}

/// `Village`
#[derive(Clone, Debug, Default)]
pub struct Village {
    /// Stands for the object (`villageObj` references).
    pub id: u32,
    pub doors: Vec<Door>,
    center_helper: [i32; 3],
    pub center: [i32; 3],
    pub radius: i32,
    last_add_door: i32,
    tick_counter: i32,
    pub num_villagers: i32,
    no_breed_ticks: i32,
    /// `playerReputation` (a `TreeMap` by name)
    pub reputation: BTreeMap<String, i32>,
    /// `villageAgressors`: who and when.
    aggressors: Vec<(Target, i32)>,
    num_golems: i32,
}

impl Village {
    /// `tick`: returns where an iron golem spawns, if one does.
    fn tick(&mut self, counter: i32, w: &mut ServerWorld, e: &Ents) -> Option<[f64; 3]> {
        self.tick_counter = counter;
        self.remove_dead_and_out_of_range_doors(w);
        self.remove_dead_and_old_aggressors(e);
        if counter % 20 == 0 {
            self.update_num_villagers(e);
        }
        if counter % 30 == 0 {
            self.update_num_golems(e);
        }
        let want = self.num_villagers / 10;
        if self.num_golems < want && self.doors.len() > 20 && w.rand.next_int_n(7000) == 0 {
            let c = self.center;
            if let Some(p) = self.golem_spawn_location(w, c[0], c[1], c[2], 2, 4, 2) {
                self.num_golems += 1;
                return Some(p);
            }
        }
        None
    }

    /// `tryGetIronGolemSpawningLocation`
    #[allow(clippy::too_many_arguments)]
    fn golem_spawn_location(
        &self,
        w: &mut ServerWorld,
        x: i32,
        y: i32,
        z: i32,
        sx: i32,
        sy: i32,
        sz: i32,
    ) -> Option<[f64; 3]> {
        for _ in 0..10 {
            let a = x + w.rand.next_int_n(16) - 8;
            let b = y + w.rand.next_int_n(6) - 3;
            let c = z + w.rand.next_int_n(16) - 8;
            if self.is_in_range(a, b, c) && Self::valid_golem_spot(w, a, b, c, sx, sy, sz) {
                return Some([a as f64, b as f64, c as f64]);
            }
        }
        None
    }

    /// `isValidIronGolemSpawningLocation`
    #[allow(clippy::too_many_arguments)]
    fn valid_golem_spot(w: &mut ServerWorld, x: i32, y: i32, z: i32, sx: i32, sy: i32, sz: i32) -> bool {
        if !w.solid_top_surface(x, y - 1, z) {
            return false;
        }
        let (x0, z0) = (x - sx / 2, z - sz / 2);
        for a in x0..x0 + sx {
            for b in y..y + sy {
                for c in z0..z0 + sz {
                    if block::info(w.block(a, b, c)).normal_cube() {
                        return false;
                    }
                }
            }
        }
        true
    }

    /// The box `updateNumVillagers` and `updateNumIronGolems` count in.
    fn count_box(&self) -> Aabb {
        let (c, r) = (self.center, self.radius as f64);
        Aabb {
            min: [c[0] as f64 - r, c[1] as f64 - 4.0, c[2] as f64 - r],
            max: [c[0] as f64 + r, c[1] as f64 + 4.0, c[2] as f64 + r],
        }
    }

    fn update_num_golems(&mut self, e: &Ents) {
        let b = self.count_box();
        self.num_golems = e.golems.iter().filter(|g| g.intersects(&b)).count() as i32;
    }

    fn update_num_villagers(&mut self, e: &Ents) {
        let b = self.count_box();
        self.num_villagers = e.villagers.iter().filter(|g| g.intersects(&b)).count() as i32;
        if self.num_villagers == 0 {
            self.reputation.clear();
        }
    }

    /// `getVillageRadius`
    pub fn radius(&self) -> i32 {
        self.radius
    }

    /// `isInRange`
    pub fn is_in_range(&self, x: i32, y: i32, z: i32) -> bool {
        coord_dist2(self.center, x, y, z) < (self.radius * self.radius) as f32
    }

    /// `findNearestDoor`
    pub fn nearest_door(&self, x: i32, y: i32, z: i32) -> Option<&Door> {
        let mut best: Option<&Door> = None;
        let mut d = i32::MAX;
        for door in &self.doors {
            let k = door.dist2(x, y, z);
            if k < d {
                best = Some(door);
                d = k;
            }
        }
        best
    }

    /// `findNearestDoorUnrestricted`: the least restricted door within 16
    /// blocks (farther ones count a thousand times their distance).
    pub fn nearest_door_unrestricted(&self, x: i32, y: i32, z: i32) -> Option<&Door> {
        let mut best: Option<&Door> = None;
        let mut d = i32::MAX;
        // Fixed: by day no door has a restriction (RestrictOpenDoor only
        // counts at night), so every villager within 16 blocks took the
        // first door of the list and the whole village crowded through it
        // when it rained. Among doors as restricted, the nearest wins.
        let fixed = crate::compat::fixed();
        let mut near = i32::MAX;
        for door in &self.doors {
            let dist = door.dist2(x, y, z);
            let mut k = dist;
            if k > 256 {
                k = k.wrapping_mul(1000);
            } else {
                k = door.restriction;
            }
            if k < d || fixed && k == d && dist < near {
                best = Some(door);
                d = k;
                near = dist;
            }
        }
        best
    }

    /// `getVillageDoorAt`
    fn door_at(&mut self, x: i32, y: i32, z: i32) -> Option<&mut Door> {
        if coord_dist2(self.center, x, y, z) > (self.radius * self.radius) as f32 {
            return None;
        }
        self.doors
            .iter_mut()
            .find(|d| d.x == x && d.z == z && (d.y - y).abs() <= 1)
    }

    /// `addVillageDoorInfo`
    fn add_door(&mut self, d: Door) {
        self.center_helper[0] += d.x;
        self.center_helper[1] += d.y;
        self.center_helper[2] += d.z;
        self.last_add_door = d.last_activity;
        self.doors.push(d);
        self.update_radius_and_center();
    }

    /// `addOrRenewAgressor`
    pub fn add_aggressor(&mut self, t: Target) {
        if let Some(a) = self.aggressors.iter_mut().find(|a| a.0 == t) {
            a.1 = self.tick_counter;
            return;
        }
        self.aggressors.push((t, self.tick_counter));
    }

    /// `findNearestVillageAggressor`: by distance from `from` (the last of
    /// equally near ones).
    pub fn nearest_aggressor(&self, dist2: &dyn Fn(Target) -> Option<f64>) -> Option<Target> {
        let mut best = f64::MAX;
        let mut found = None;
        for a in &self.aggressors {
            let Some(d) = dist2(a.0) else { continue };
            if !(d > best) {
                found = Some(a.0);
                best = d;
            }
        }
        found
    }

    /// `isPlayerReputationTooLow` for the one player.
    pub fn reputation_too_low(&self, name: &str) -> bool {
        self.reputation_of(name) <= -15
    }

    fn remove_dead_and_old_aggressors(&mut self, e: &Ents) {
        let tick = self.tick_counter;
        self.aggressors
            .retain(|a| (e.alive)(a.0) && (tick - a.1).abs() <= 300);
    }

    fn remove_dead_and_out_of_range_doors(&mut self, w: &mut ServerWorld) {
        let mut changed = false;
        let reset = w.rand.next_int_n(50) == 0;
        let tick = self.tick_counter;
        let mut k = 0;
        while k < self.doors.len() {
            let d = &mut self.doors[k];
            if reset {
                d.restriction = 0;
            }
            if w.block(d.x, d.y, d.z) != block::WOODEN_DOOR || (tick - d.last_activity).abs() > 1200 {
                self.center_helper[0] -= d.x;
                self.center_helper[1] -= d.y;
                self.center_helper[2] -= d.z;
                changed = true;
                self.doors.remove(k);
            } else {
                k += 1;
            }
        }
        if changed {
            self.update_radius_and_center();
        }
    }

    fn update_radius_and_center(&mut self) {
        let n = self.doors.len() as i32;
        if n == 0 {
            self.center = [0; 3];
            self.radius = 0;
        } else {
            let h = self.center_helper;
            self.center = [h[0] / n, h[1] / n, h[2] / n];
            let c = self.center;
            let far = self
                .doors
                .iter()
                .map(|d| d.dist2(c[0], c[1], c[2]))
                .fold(0, i32::max);
            self.radius = 32.max((far as f64).sqrt() as i32 + 1);
        }
    }

    /// `getReputationForPlayer`
    pub fn reputation_of(&self, name: &str) -> i32 {
        self.reputation.get(name).copied().unwrap_or(0)
    }

    /// `setReputationForPlayer`: adds, kept within -30..10.
    pub fn add_reputation(&mut self, name: &str, v: i32) -> i32 {
        let r = (self.reputation_of(name) + v).clamp(-30, 10);
        self.reputation.insert(name.to_string(), r);
        r
    }

    /// `endMatingSeason`
    pub fn end_mating_season(&mut self) {
        self.no_breed_ticks = self.tick_counter;
    }

    /// `isMatingSeason`
    pub fn is_mating_season(&self) -> bool {
        self.no_breed_ticks == 0 || self.tick_counter - self.no_breed_ticks >= 3600
    }

    /// `setDefaultPlayerReputation`
    pub fn set_default_reputation(&mut self, v: i32) {
        let names: Vec<String> = self.reputation.keys().cloned().collect();
        for n in names {
            self.add_reputation(&n, v);
        }
    }

    fn read(t: &Nbt, uid: &mut u32) -> Village {
        let i = |k: &str| t.int(k).unwrap_or(0) as i32;
        let mut v = Village {
            num_villagers: i("PopSize"),
            radius: i("Radius"),
            num_golems: i("Golems"),
            last_add_door: i("Stable"),
            tick_counter: i("Tick"),
            no_breed_ticks: i("MTick"),
            center: [i("CX"), i("CY"), i("CZ")],
            center_helper: [i("ACX"), i("ACY"), i("ACZ")],
            ..Default::default()
        };
        for d in t.list("Doors") {
            let i = |k: &str| d.int(k).unwrap_or(0) as i32;
            *uid += 1;
            v.doors.push(Door {
                x: i("X"),
                y: i("Y"),
                z: i("Z"),
                idx: i("IDX"),
                idz: i("IDZ"),
                last_activity: i("TS"),
                restriction: 0,
                uid: *uid,
            });
        }
        for p in t.list("Players") {
            v.reputation
                .insert(p.string("Name").unwrap_or("").to_string(), p.int("S").unwrap_or(0) as i32);
        }
        v
    }

    fn write(&self) -> Nbt {
        let doors = self
            .doors
            .iter()
            .map(|d| {
                compound(vec![
                    ("X", Nbt::Int(d.x)),
                    ("Y", Nbt::Int(d.y)),
                    ("Z", Nbt::Int(d.z)),
                    ("IDX", Nbt::Int(d.idx)),
                    ("IDZ", Nbt::Int(d.idz)),
                    ("TS", Nbt::Int(d.last_activity)),
                ])
            })
            .collect();
        let players = self
            .reputation
            .iter()
            .map(|(n, s)| compound(vec![("Name", Nbt::String(n.clone())), ("S", Nbt::Int(*s))]))
            .collect();
        compound(vec![
            ("PopSize", Nbt::Int(self.num_villagers)),
            ("Radius", Nbt::Int(self.radius)),
            ("Golems", Nbt::Int(self.num_golems)),
            ("Stable", Nbt::Int(self.last_add_door)),
            ("Tick", Nbt::Int(self.tick_counter)),
            ("MTick", Nbt::Int(self.no_breed_ticks)),
            ("CX", Nbt::Int(self.center[0])),
            ("CY", Nbt::Int(self.center[1])),
            ("CZ", Nbt::Int(self.center[2])),
            ("ACX", Nbt::Int(self.center_helper[0])),
            ("ACY", Nbt::Int(self.center_helper[1])),
            ("ACZ", Nbt::Int(self.center_helper[2])),
            ("Doors", list(doors)),
            ("Players", list(players)),
        ])
    }
}

/// `VillageCollection`
#[derive(Clone, Debug, Default)]
pub struct Collection {
    positions: Vec<[i32; 3]>,
    new_doors: Vec<Door>,
    pub villages: Vec<Village>,
    tick_counter: i32,
    next_village: u32,
    next_door: u32,
}

impl Collection {
    /// `addVillagerPosition`
    pub fn add_villager_position(&mut self, x: i32, y: i32, z: i32) {
        if self.positions.len() <= 64 && !self.positions.contains(&[x, y, z]) {
            self.positions.push([x, y, z]);
        }
    }

    /// `tick`: returns where iron golems spawn.
    pub fn tick(&mut self, w: &mut ServerWorld, e: &Ents) -> Vec<[f64; 3]> {
        self.tick_counter += 1;
        let mut golems = Vec::new();
        for v in self.villages.iter_mut() {
            if let Some(p) = v.tick(self.tick_counter, w, e) {
                golems.push(p);
            }
        }
        // removeAnnihilatedVillages
        self.villages.retain(|v| !v.doors.is_empty());
        // dropOldestVillagerPosition
        if !self.positions.is_empty() {
            let p = self.positions.remove(0);
            self.add_doors_around(w, p);
        }
        self.add_new_doors();
        golems
    }

    pub fn get(&self, id: u32) -> Option<&Village> {
        self.villages.iter().find(|v| v.id == id)
    }

    pub fn get_mut(&mut self, id: u32) -> Option<&mut Village> {
        self.villages.iter_mut().find(|v| v.id == id)
    }

    /// `findNearestVillage`
    pub fn find_nearest(&self, x: i32, y: i32, z: i32, r: i32) -> Option<u32> {
        let mut best = None;
        let mut d = f32::MAX;
        for v in &self.villages {
            let k = coord_dist2(v.center, x, y, z);
            if !(k >= d) {
                let m = (r + v.radius) as f32;
                if !(k > m * m) {
                    best = Some(v.id);
                    d = k;
                }
            }
        }
        best
    }

    /// Whether a door a task holds is still in a village (not
    /// `isDetachedFromVillageFlag`).
    pub fn door_attached(&self, uid: u32) -> bool {
        self.villages.iter().any(|v| v.doors.iter().any(|d| d.uid == uid))
    }

    pub fn door_mut(&mut self, uid: u32) -> Option<&mut Door> {
        self.villages
            .iter_mut()
            .flat_map(|v| v.doors.iter_mut())
            .find(|d| d.uid == uid)
    }

    fn add_new_doors(&mut self) {
        for d in std::mem::take(&mut self.new_doors) {
            let mut placed = false;
            for v in self.villages.iter_mut() {
                let k = coord_dist2(v.center, d.x, d.y, d.z) as i32;
                let m = 32 + v.radius;
                if k <= m * m {
                    v.add_door(d.clone());
                    placed = true;
                    break;
                }
            }
            if !placed {
                self.next_village += 1;
                let mut v = Village {
                    id: self.next_village,
                    ..Default::default()
                };
                v.add_door(d);
                self.villages.push(v);
            }
        }
    }

    /// `addUnassignedWoodenDoorsAroundToNewDoorsList`
    fn add_doors_around(&mut self, w: &mut ServerWorld, p: [i32; 3]) {
        for x in p[0] - 16..p[0] + 16 {
            for y in p[1] - 4..p[1] + 4 {
                for z in p[2] - 16..p[2] + 16 {
                    if w.block(x, y, z) != block::WOODEN_DOOR {
                        continue;
                    }
                    let tick = self.tick_counter;
                    match self.door_at(x, y, z) {
                        Some(d) => d.last_activity = tick,
                        None => self.add_door_if_appropriate(w, x, y, z),
                    }
                }
            }
        }
    }

    /// `getVillageDoorAt`: the new doors first, then the villages'.
    fn door_at(&mut self, x: i32, y: i32, z: i32) -> Option<&mut Door> {
        if let Some(i) = self
            .new_doors
            .iter()
            .position(|d| d.x == x && d.z == z && (d.y - y).abs() <= 1)
        {
            return Some(&mut self.new_doors[i]);
        }
        for v in self.villages.iter_mut() {
            if let Some(d) = v.door_at(x, y, z) {
                return Some(d);
            }
        }
        None
    }

    /// `addDoorToNewListIfAppropriate`: the inside is the side with less
    /// sky over the five blocks in line with the door.
    fn add_door_if_appropriate(&mut self, w: &mut ServerWorld, x: i32, y: i32, z: i32) {
        let get = |a: i32, b: i32, c: i32| (w.peek_block(a, b, c), w.peek_meta(a, b, c));
        let facing = crate::shapes::door_full_meta(&get, x, y, z, w.peek_meta(x, y, z)) & 3;
        let (along_x, mut n) = (facing == 0 || facing == 2, 0);
        for k in -5..0 {
            let sky = if along_x { w.can_see_sky(x + k, y, z) } else { w.can_see_sky(x, y, z + k) };
            if sky {
                n -= 1;
            }
        }
        for k in 1..=5 {
            let sky = if along_x { w.can_see_sky(x + k, y, z) } else { w.can_see_sky(x, y, z + k) };
            if sky {
                n += 1;
            }
        }
        if n != 0 {
            let dir = if n > 0 { -2 } else { 2 };
            let (idx, idz) = if along_x { (dir, 0) } else { (0, dir) };
            self.next_door += 1;
            self.new_doors.push(Door {
                x,
                y,
                z,
                idx,
                idz,
                last_activity: self.tick_counter,
                restriction: 0,
                uid: self.next_door,
            });
        }
    }

    /// `readFromNBT` of the file's `data` compound.
    pub fn from_nbt(t: &Nbt) -> Collection {
        let mut c = Collection {
            tick_counter: t.int("Tick").unwrap_or(0) as i32,
            ..Default::default()
        };
        for v in t.list("Villages") {
            let mut v = Village::read(v, &mut c.next_door);
            c.next_village += 1;
            v.id = c.next_village;
            c.villages.push(v);
        }
        c
    }

    /// `writeToNBT`
    pub fn to_nbt(&self) -> Nbt {
        compound(vec![
            ("Tick", Nbt::Int(self.tick_counter)),
            ("Villages", list(self.villages.iter().map(|v| v.write()).collect())),
        ])
    }

    /// `MapStorage.loadData(VillageCollection.class, "villages")`
    pub fn load(world_dir: &std::path::Path) -> Collection {
        crate::map::read_gz(&world_dir.join("data").join("villages.dat"))
            .and_then(|n| n.get("data").map(Collection::from_nbt))
            .unwrap_or_default()
    }

    pub fn save(&self, world_dir: &std::path::Path) -> std::io::Result<()> {
        let d = world_dir.join("data");
        std::fs::create_dir_all(&d)?;
        crate::map::write_gz(&d.join("villages.dat"), &compound(vec![("data", self.to_nbt())]))
    }
}

/// `VillageSiege`: around midnight, one night in ten, twenty zombies come
/// to a village of at least ten doors and twenty villagers the player is
/// in.
#[derive(Clone, Debug)]
pub struct Siege {
    state: i32,
    set_up: bool,
    count: i32,
    next_spawn: i32,
    village: Option<u32>,
    spawn: [i32; 3],
}

impl Default for Siege {
    fn default() -> Self {
        Siege {
            state: -1,
            set_up: false,
            count: 0,
            next_spawn: 0,
            village: None,
            spawn: [0; 3],
        }
    }
}

/// A zombie the siege sends: where, its yaw, and the home it gets
/// (`setHomeArea(center, radius)`).
pub struct SiegeZombie {
    pub pos: [f64; 3],
    pub home: [i32; 3],
    pub radius: i32,
}

impl Siege {
    /// `tick`. `celestial` is `getCelestialAngle(0)`; the zombie comes back
    /// for the caller to create (`onSpawnWithEgg`, yaw from the world
    /// random, `spawnEntityInWorld`).
    pub fn tick(
        &mut self,
        w: &mut ServerWorld,
        villages: &Collection,
        player: [f64; 3],
        day: bool,
        celestial: f32,
    ) -> Option<SiegeZombie> {
        if day {
            self.state = 0;
            return None;
        }
        if self.state == 2 {
            return None;
        }
        if self.state == 0 {
            if celestial < 0.5 || celestial > 0.501 {
                return None;
            }
            self.state = if w.rand.next_int_n(10) == 0 { 1 } else { 2 };
            self.set_up = false;
            if self.state == 2 {
                return None;
            }
        }
        if !self.set_up {
            if !self.try_setup(w, villages, player) {
                return None;
            }
            self.set_up = true;
        }
        if self.next_spawn > 0 {
            self.next_spawn -= 1;
            None
        } else {
            self.next_spawn = 2;
            if self.count > 0 {
                self.count -= 1;
                self.spawn_zombie(w, villages)
            } else {
                self.state = 2;
                None
            }
        }
    }

    /// `trySetupSiege` for the one player.
    fn try_setup(&mut self, w: &mut ServerWorld, villages: &Collection, player: [f64; 3]) -> bool {
        let (px, py, pz) = (player[0] as i32, player[1] as i32, player[2] as i32);
        self.village = villages.find_nearest(px, py, pz, 1);
        let Some(v) = self.village.and_then(|id| villages.get(id)) else { return false };
        if !(v.doors.len() >= 10 && v.tick_counter - v.last_add_door >= 20 && v.num_villagers >= 20) {
            return false;
        }
        let c = v.center;
        let r = v.radius as f32;
        let mut taken = false;
        for _ in 0..10 {
            let a = w.rand.next_float() * std::f32::consts::PI * 2.0;
            // (int)(MathHelper.cos(f) * radius * 0.9): a float product, then a double
            self.spawn[0] = c[0] + ((math::cos(a) * r) as f64 * 0.9) as i32;
            self.spawn[1] = c[1];
            let b = w.rand.next_float() * std::f32::consts::PI * 2.0;
            self.spawn[2] = c[2] + ((math::sin(b) * r) as f64 * 0.9) as i32;
            taken = villages
                .villages
                .iter()
                .any(|o| o.id != v.id && o.is_in_range(self.spawn[0], self.spawn[1], self.spawn[2]));
            if !taken {
                break;
            }
        }
        if taken {
            return false;
        }
        let s = self.spawn;
        if find_spawn_pos(w, v, s).is_some() {
            self.next_spawn = 0;
            self.count = 20;
            return true;
        }
        false
    }

    fn spawn_zombie(&mut self, w: &mut ServerWorld, villages: &Collection) -> Option<SiegeZombie> {
        let v = self.village.and_then(|id| villages.get(id))?;
        let p = find_spawn_pos(w, v, self.spawn)?;
        Some(SiegeZombie {
            pos: p,
            home: v.center,
            radius: v.radius,
        })
    }
}

/// `VillageSiege.findSpawnPos`: ten tries 8 blocks around for a place in
/// the village a monster may spawn. The original makes the vector and
/// drops it, so it always fails and sieges never come; the position is
/// returned unless `--vanilla-parity`.
fn find_spawn_pos(w: &mut ServerWorld, v: &Village, s: [i32; 3]) -> Option<[f64; 3]> {
    for _ in 0..10 {
        let x = s[0] + w.rand.next_int_n(16) - 8;
        let y = s[1] + w.rand.next_int_n(6) - 3;
        let z = s[2] + w.rand.next_int_n(16) - 8;
        if v.is_in_range(x, y, z)
            && crate::entity::mob::can_spawn_at(w, x, y, z)
            && crate::compat::fixed()
        {
            return Some([x as f64, y as f64, z as f64]);
        }
    }
    None
}

/// `MathHelper.floor_double` of a position.
pub fn block_pos(p: [f64; 3]) -> [i32; 3] {
    [
        math::floor_double(p[0]),
        math::floor_double(p[1]),
        math::floor_double(p[2]),
    ]
}

#[cfg(test)]
mod tests {

    /// findNearestDoorUnrestricted: doors that no villager restricts
    /// (all of them by day) go to the nearest, not the first listed.
    #[test]
    fn unrestricted_door_is_the_nearest_one() {
        let door = |x: i32, uid: u32| Door { x, y: 64, z: 0, idx: 0, idz: 2, last_activity: 0, restriction: 0, uid };
        let v = Village { doors: vec![door(0, 1), door(10, 2), door(14, 3)], ..Default::default() };
        assert_eq!(v.nearest_door_unrestricted(13, 64, 0).map(|d| d.uid), Some(3));
        let mut v = v;
        v.doors[2].restriction = 1;
        assert_eq!(v.nearest_door_unrestricted(13, 64, 0).map(|d| d.uid), Some(2), "a less restricted door first");
    }

    use super::*;

    #[test]
    fn nbt_round_trip() {
        let mut c = Collection::default();
        let mut v = Village {
            id: 1,
            ..Default::default()
        };
        v.add_door(Door {
            x: 10,
            y: 64,
            z: -3,
            idx: 2,
            idz: 0,
            last_activity: 7,
            restriction: 0,
            uid: 1,
        });
        v.add_reputation("Player", -4);
        c.villages.push(v);
        c.tick_counter = 99;
        let back = Collection::from_nbt(&c.to_nbt());
        assert_eq!(back.tick_counter, 99);
        let v = &back.villages[0];
        assert_eq!(v.center, [10, 64, -3]);
        assert_eq!(v.radius, 32);
        assert_eq!(v.doors[0].idx, 2);
        assert_eq!(v.reputation_of("Player"), -4);
    }
}
