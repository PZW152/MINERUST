//! Boats and minecarts as one kind of tracked entity: what the server keeps
//! (`EntityTrackerEntry`, the data watcher last sent) and how they are saved.

use super::base::Ent;
use super::boat::Boat;
use super::hanging::Hanging;
use super::minecart::{CartKind, CartMeta, Minecart};
use super::player::Aabb;
use super::rocket::Rocket;
use super::tracker::Tracker;
use super::xp_orb::XpOrb;

/// Ids of vehicles, apart from mobs' (`Mobs::next_id`).
pub const VEHICLE_ID: u32 = 0x4000_0000;

#[derive(Clone, Debug)]
pub enum Vehicle {
    Boat(Boat),
    Cart(Minecart),
    /// `EntityXPOrb`, tracked the same way
    Orb(XpOrb),
    /// `EntityPainting` and `EntityItemFrame`
    Hang(Hanging),
    /// `EntityFireworkRocket`
    Rocket(Rocket),
}

/// The data watcher of either.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum VMeta {
    Boat {
        hit: i32,
        forward: i32,
        damage: f32,
        burning: bool,
    },
    Cart(CartMeta),
    /// `EntityItemFrame`: the item (2) and its rotation (3)
    Frame {
        item: Option<crate::item::Stack>,
        rotation: i32,
    },
    /// `EntityFireworkRocket`: the firework item (8)
    Rocket(Option<crate::item::Stack>),
    /// No data watcher entries of its own
    None,
}

impl Vehicle {
    pub fn id(&self) -> u32 {
        match self {
            Vehicle::Boat(b) => b.id,
            Vehicle::Cart(c) => c.id,
            Vehicle::Orb(o) => o.id,
            Vehicle::Hang(h) => h.id,
            Vehicle::Rocket(r) => r.id,
        }
    }
    pub fn e(&self) -> &Ent {
        match self {
            Vehicle::Boat(b) => &b.e,
            Vehicle::Cart(c) => &c.e,
            Vehicle::Orb(o) => &o.e,
            Vehicle::Hang(h) => &h.e,
            Vehicle::Rocket(r) => &r.e,
        }
    }
    pub fn e_mut(&mut self) -> &mut Ent {
        match self {
            Vehicle::Boat(b) => &mut b.e,
            Vehicle::Cart(c) => &mut c.e,
            Vehicle::Orb(o) => &mut o.e,
            Vehicle::Hang(h) => &mut h.e,
            Vehicle::Rocket(r) => &mut r.e,
        }
    }
    pub fn dead(&self) -> bool {
        self.e().dead
    }
    /// A new entity id (the copy `travelToDimension` makes in the other world).
    pub fn set_id(&mut self, id: u32) {
        match self {
            Vehicle::Boat(b) => b.id = id,
            Vehicle::Cart(c) => c.id = id,
            Vehicle::Orb(o) => o.id = id,
            Vehicle::Hang(h) => h.id = id,
            Vehicle::Rocket(r) => r.id = id,
        }
    }
    pub fn ridden(&self) -> bool {
        match self {
            Vehicle::Boat(b) => b.ridden,
            Vehicle::Cart(c) => c.ridden,
            Vehicle::Orb(_) | Vehicle::Hang(_) | Vehicle::Rocket(_) => false,
        }
    }
    pub fn set_ridden(&mut self, v: bool) {
        match self {
            Vehicle::Boat(b) => b.ridden = v,
            Vehicle::Cart(c) => c.ridden = v,
            Vehicle::Orb(_) | Vehicle::Hang(_) | Vehicle::Rocket(_) => {}
        }
    }
    pub fn velocity_changed(&mut self) -> &mut bool {
        match self {
            Vehicle::Boat(b) => &mut b.velocity_changed,
            Vehicle::Cart(c) => &mut c.velocity_changed,
            Vehicle::Orb(o) => &mut o.velocity_changed,
            Vehicle::Hang(h) => &mut h.velocity_changed,
            Vehicle::Rocket(r) => &mut r.velocity_changed,
        }
    }
    /// `updateRiderPosition`
    pub fn rider_position(&self, rider_y_offset: f64) -> [f64; 3] {
        match self {
            Vehicle::Boat(b) => b.rider_position(rider_y_offset),
            Vehicle::Cart(c) => c.rider_position(rider_y_offset),
            Vehicle::Orb(o) => o.e.pos,
            Vehicle::Hang(h) => h.e.pos,
            Vehicle::Rocket(r) => r.e.pos,
        }
    }
    /// `getBoundingBox`: solid to other entities (boats only).
    pub fn bounding_box(&self) -> Option<Aabb> {
        match self {
            Vehicle::Boat(b) => Some(b.bounding_box()),
            _ => None,
        }
    }
    pub fn meta(&self) -> VMeta {
        match self {
            Vehicle::Boat(b) => VMeta::Boat {
                hit: b.time_since_hit,
                forward: b.forward,
                damage: b.damage,
                burning: b.e.fire > 0 || b.burning,
            },
            Vehicle::Cart(c) => VMeta::Cart(c.meta()),
            Vehicle::Orb(_) => VMeta::None,
            Vehicle::Rocket(r) => VMeta::Rocket(r.item),
            Vehicle::Hang(h) => match h.art {
                Some(_) => VMeta::None,
                None => VMeta::Frame {
                    item: h.item,
                    rotation: h.rotation,
                },
            },
        }
    }
    pub fn set_meta(&mut self, m: VMeta) {
        match (self, m) {
            (
                Vehicle::Boat(b),
                VMeta::Boat {
                    hit,
                    forward,
                    damage,
                    burning,
                },
            ) => {
                b.time_since_hit = hit;
                b.forward = forward;
                b.damage = damage;
                b.burning = burning;
            }
            (Vehicle::Cart(c), VMeta::Cart(m)) => c.set_meta(m),
            (Vehicle::Rocket(r), VMeta::Rocket(item)) => r.item = item,
            (Vehicle::Hang(h), VMeta::Frame { item, rotation }) => {
                h.item = item;
                h.rotation = rotation;
            }
            _ => {}
        }
    }
    pub fn set_position_and_rotation2(&mut self, p: [f64; 3], yaw: f32, pitch: f32, inc: i32) {
        match self {
            Vehicle::Boat(b) => b.set_position_and_rotation2(p, yaw, pitch, inc),
            Vehicle::Cart(c) => c.set_position_and_rotation2(p, yaw, pitch, inc),
            // the client calls XpOrb::set_position_and_rotation2 with its world
            Vehicle::Orb(o) => o.e.set_position(p[0], p[1], p[2]),
            // never moves (tracked with no position updates)
            Vehicle::Hang(_) => {}
            Vehicle::Rocket(r) => r.e.set_position(p[0], p[1], p[2]),
        }
    }
    pub fn set_velocity(&mut self, v: [f64; 3]) {
        match self {
            Vehicle::Boat(b) => b.set_velocity(v),
            Vehicle::Cart(c) => c.set_velocity(v),
            Vehicle::Orb(o) => o.e.motion = v,
            Vehicle::Hang(_) => {}
            Vehicle::Rocket(r) => r.set_velocity(v),
        }
    }
    /// `S0EPacketSpawnObject`'s type and data.
    pub fn spawn_type(&self) -> (i32, i32) {
        match self {
            Vehicle::Boat(_) => (1, 0),
            Vehicle::Cart(c) => (10, c.kind.type_id()),
            // S11PacketSpawnExperienceOrb
            Vehicle::Orb(o) => (2, o.value),
            Vehicle::Hang(h) => h.spawn_data(),
            Vehicle::Rocket(_) => (76, 0),
        }
    }
    /// `NetHandlerPlayClient.handleSpawnObject`: the client's entity.
    pub fn from_spawn(object: i32, data: i32, id: u32, p: [f64; 3], seed: i64) -> Option<Vehicle> {
        match object {
            1 => Some(Vehicle::Boat(Boat::at(id, p[0], p[1], p[2], seed))),
            2 => {
                // handleSpawnExperienceOrb: rotation 0 after the constructor
                let mut r = crate::java::JavaRandom::new(seed ^ 0x5DEECE66D);
                let mut o = XpOrb::new(id, p[0], p[1], p[2], data, &mut r, seed);
                o.e.yaw = 0.0;
                o.e.pitch = 0.0;
                Some(Vehicle::Orb(o))
            }
            10 => Some(Vehicle::Cart(Minecart::at(
                id,
                CartKind::from_type(data),
                p[0],
                p[1],
                p[2],
                seed,
            ))),
            71 | 1000 => Some(Vehicle::Hang(Hanging::from_spawn(
                object, data, id, p, seed,
            ))),
            76 => Some(Vehicle::Rocket(Rocket::at(id, p, seed))),
            77 => Some(Vehicle::Hang(Hanging::knot(
                id,
                [p[0].floor() as i32, p[1].floor() as i32, p[2].floor() as i32],
                seed,
            ))),
            _ => None,
        }
    }
}

/// A vehicle with its `EntityTrackerEntry`.
#[derive(Clone, Debug)]
pub struct Tracked {
    pub v: Vehicle,
    pub t: Tracker,
    /// `isAirBorne` (set by `addVelocity`)
    pub airborne: bool,
    /// The data watcher values last sent.
    sent: VMeta,
}

impl Tracked {
    /// `EntityTracker.addEntityToTracker(entity, 80, 3, true)`
    pub fn new(v: Vehicle) -> Tracked {
        let (object, data) = v.spawn_type();
        let t = match v {
            // EntityTracker: orbs 160 blocks, every 20 ticks
            Vehicle::Orb(_) => Tracker::new(v.e(), 160, 20, true, object, data),
            // EntityTracker: hanging entities 160 blocks, no position updates
            Vehicle::Hang(_) => Tracker::new(v.e(), 160, i32::MAX, false, object, data),
            Vehicle::Rocket(_) => Tracker::new(v.e(), 64, 10, true, object, data),
            _ => Tracker::new(v.e(), 80, 3, true, object, data),
        };
        let sent = v.meta();
        Tracked {
            v,
            t,
            airborne: false,
            sent,
        }
    }

    /// `DataWatcher.hasChanges`
    pub fn meta_changed(&mut self) -> bool {
        let m = self.v.meta();
        if m != self.sent {
            self.sent = m;
            true
        } else {
            false
        }
    }

    /// `Entity.writeToNBT`
    /// `writeToNBTOptional`: a leash knot is never saved (the mob's
    /// `Leash` makes it again).
    pub fn saved(&self) -> bool {
        !matches!(&self.v, Vehicle::Hang(h) if h.knot)
    }

    pub fn to_nbt(&self, dim: i32) -> crate::world::anvil::Nbt {
        use crate::world::anvil::{compound, item_nbt, Nbt};
        match &self.v {
            Vehicle::Boat(b) => {
                let mut v = vec![("id", Nbt::String("Boat".into()))];
                v.extend(b.e.nbt_fields(dim, b.id));
                compound(v)
            }
            Vehicle::Rocket(r) => {
                let mut v = vec![("id", Nbt::String("FireworksRocketEntity".into()))];
                v.extend(r.e.nbt_fields(dim, r.id));
                r.nbt(&mut v);
                compound(v)
            }
            Vehicle::Hang(h) => {
                let name = if h.art.is_some() {
                    "Painting"
                } else {
                    "ItemFrame"
                };
                let mut v = vec![("id", Nbt::String(name.into()))];
                v.extend(h.e.nbt_fields(dim, h.id));
                h.nbt(&mut v);
                compound(v)
            }
            Vehicle::Orb(o) => {
                let mut v = vec![("id", Nbt::String("XPOrb".into()))];
                v.extend(o.e.nbt_fields(dim, o.id));
                v.push(("Health", Nbt::Short(o.health as u8 as i16)));
                v.push(("Age", Nbt::Short(o.age as i16)));
                v.push(("Value", Nbt::Short(o.value as i16)));
                compound(v)
            }
            Vehicle::Cart(c) => {
                let mut v = vec![("id", Nbt::String(c.kind.entity_id().into()))];
                v.extend(c.e.nbt_fields(dim, c.id));
                // EntityMinecart.writeEntityToNBT
                if let Some((b, d, o)) = c.display {
                    v.push(("CustomDisplayTile", Nbt::Byte(1)));
                    v.push(("DisplayTile", Nbt::Int(b as i32)));
                    v.push(("DisplayData", Nbt::Int(d)));
                    v.push(("DisplayOffset", Nbt::Int(o)));
                }
                if let Some(n) = &c.name {
                    if !n.is_empty() {
                        v.push(("CustomName", Nbt::String(n.clone())));
                    }
                }
                match c.kind {
                    CartKind::Furnace => {
                        v.push(("PushX", Nbt::Double(c.push[0])));
                        v.push(("PushZ", Nbt::Double(c.push[1])));
                        v.push(("Fuel", Nbt::Short(c.fuel as i16)));
                    }
                    CartKind::Tnt => v.push(("TNTFuse", Nbt::Int(c.fuse))),
                    CartKind::Spawner => {
                        v.extend(crate::play::spawner_nbt(&c.spawn_mob, c.spawn_delay, &c.spawn_cfg, &c.spawn_extra))
                    }
                    // CommandBlockLogic.writeDataToNBT
                    CartKind::Command => {
                        v.push(("Command", Nbt::String(c.command.clone())));
                        v.push(("SuccessCount", Nbt::Int(c.cmd_success)));
                        v.push(("CustomName", Nbt::String(c.cmd_name.clone())));
                        if let Some(o) = &c.cmd_output {
                            v.push(("LastOutput", Nbt::String(o.clone())));
                        }
                        v.push(("TrackOutput", Nbt::Byte(c.cmd_track as i8)));
                    }
                    CartKind::Chest | CartKind::Hopper => {
                        let items = c
                            .slots
                            .iter()
                            .enumerate()
                            .filter_map(|(i, s)| s.map(|s| item_nbt(Some(i as i8), &s)))
                            .collect();
                        v.push(("Items", Nbt::List(10, items)));
                        if c.kind == CartKind::Hopper {
                            v.push(("TransferCooldown", Nbt::Int(c.transfer)));
                        }
                    }
                    _ => {}
                }
                compound(v)
            }
        }
    }

    /// `EntityList.createEntityFromNBT` for the vehicles.
    pub fn from_nbt(t: &crate::world::anvil::Nbt, id: u32, seed: i64) -> Option<Tracked> {
        let name = t.string("id")?;
        // shouldSetPosAfterLoading: false, the tile places it
        // EntityLeashKnot.readEntityFromNBT reads nothing: no fence at
        // 0, 0, 0, so onValidSurface drops it within 100 ticks
        if name == "LeashKnot" {
            let mut h = Hanging::knot(id, [0; 3], seed);
            h.e.read_nbt(t);
            return Some(Tracked::new(Vehicle::Hang(h)));
        }
        if name == "Painting" || name == "ItemFrame" {
            let h = Hanging::from_nbt(t, name == "Painting", id, seed);
            return Some(Tracked::new(Vehicle::Hang(h)));
        }
        let mut v = if name == "FireworksRocketEntity" {
            Vehicle::Rocket(Rocket::from_nbt(t, id, seed))
        } else if name == "Boat" {
            Vehicle::Boat(Boat::new(id, seed))
        } else if name == "XPOrb" {
            // new EntityXPOrb(world): 0.25 by 0.25 until loaded
            let mut r = crate::java::JavaRandom::new(seed);
            let mut o = XpOrb::new(id, 0.0, 0.0, 0.0, 0, &mut r, seed);
            o.e.width = 0.25;
            o.e.height = 0.25;
            o.e.y_offset = o.e.height / 2.0;
            o.health = (t.int("Health").unwrap_or(5) & 255) as i32;
            o.age = t.int("Age").unwrap_or(0) as i16 as i32;
            o.value = t.int("Value").unwrap_or(0) as i16 as i32;
            Vehicle::Orb(o)
        } else {
            Vehicle::Cart(Minecart::new(id, CartKind::from_entity_id(name)?, seed))
        };
        v.e_mut().read_nbt(t);
        if let Vehicle::Cart(c) = &mut v {
            if t.int("CustomDisplayTile").unwrap_or(0) != 0 {
                c.display = Some((
                    t.int("DisplayTile").unwrap_or(0) as u8,
                    t.int("DisplayData").unwrap_or(0) as i32,
                    t.int("DisplayOffset").unwrap_or(6) as i32,
                ));
            }
            if let Some(n) = t.string("CustomName") {
                if !n.is_empty() {
                    c.name = Some(n.to_string());
                }
            }
            match c.kind {
                CartKind::Furnace => {
                    c.push = [
                        t.float("PushX").unwrap_or(0.0),
                        t.float("PushZ").unwrap_or(0.0),
                    ];
                    c.fuel = t.int("Fuel").unwrap_or(0) as i32;
                }
                CartKind::Tnt => {
                    if let Some(fz) = t.int("TNTFuse") {
                        c.fuse = fz as i32;
                    }
                }
                CartKind::Spawner => {
                    (c.spawn_mob, c.spawn_delay, c.spawn_cfg, c.spawn_extra) = crate::play::spawner_from_nbt(t);
                }
                CartKind::Command => {
                    c.command = t.string("Command").unwrap_or_default().to_string();
                    c.cmd_success = t.int("SuccessCount").unwrap_or(0) as i32;
                    if let Some(n) = t.string("CustomName") {
                        c.cmd_name = n.to_string();
                    }
                    c.cmd_output = t.string("LastOutput").map(|s| s.to_string());
                    c.cmd_track = t.int("TrackOutput").map_or(true, |b| b != 0);
                }
                CartKind::Chest | CartKind::Hopper => {
                    for it in t.list("Items") {
                        let slot = (it.int("Slot").unwrap_or(0) & 255) as usize;
                        if slot < c.slots.len() {
                            c.slots[slot] = crate::world::anvil::item_from_nbt(it);
                        }
                    }
                    if c.kind == CartKind::Hopper {
                        c.transfer = t.int("TransferCooldown").unwrap_or(0) as i32;
                    }
                }
                _ => {}
            }
        }
        Some(Tracked::new(v))
    }
}
