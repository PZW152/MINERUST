//! The server side of boats and minecarts: `ItemBoat.onItemRightClick`,
//! `ItemMinecart.onItemUse`, the entity ticks in `World.updateEntities`
//! order (the vehicle, then its rider's `updateRidden`), `interactFirst`,
//! `mountEntity` / `dismountEntity`, hits, `applyEntityCollision`, and what
//! `EntityTrackerEntry` tells the client.

use super::*;
use crate::entity::boat::{Boat, Out, Rider};
use crate::entity::minecart::{self, CartKind, CartOut, Minecart};
use crate::entity::player::Aabb;
use crate::entity::tracker::Packet;
use crate::entity::vehicle::{Tracked, Vehicle, VEHICLE_ID};
use crate::util::math;

/// `EntityPlayer.getYOffset()` on the server, where `yOffset` is 0.
const PLAYER_Y_OFFSET_MP: f64 = -0.5f32 as f64;

impl Sim {
    /// The player's box from the reported feet (`EntityPlayerMP`).
    pub(super) fn player_box(feet: [f64; 3]) -> Aabb {
        Aabb {
            min: [feet[0] - 0.3f32 as f64, feet[1], feet[2] - 0.3f32 as f64],
            max: [
                feet[0] + 0.3f32 as f64,
                feet[1] + 1.8f32 as f64,
                feet[2] + 0.3f32 as f64,
            ],
        }
    }

    /// `ItemBoat.onItemRightClick`. Returns whether the boat item was used.
    pub(super) fn place_boat(&mut self) -> bool {
        let (feet, yaw) = self.play.player;
        let pitch = self.play.pitch;
        // prevPos + (pos - prevPos) * 1.0, posY + 1.62 - yOffset
        let start = [feet[0], feet[1] + 1.62, feet[2]];
        let r = std::f32::consts::PI;
        let f14 = math::cos(-yaw * (r / 180.0) - r);
        let f15 = math::sin(-yaw * (r / 180.0) - r);
        let f16 = -math::cos(-pitch * (r / 180.0));
        let f17 = math::sin(-pitch * (r / 180.0));
        let look = [(f15 * f16) as f64, f17 as f64, (f14 * f16) as f64];
        let reach = 5.0;
        let end = [
            start[0] + look[0] * reach,
            start[1] + look[1] * reach,
            start[2] + look[2] * reach,
        ];
        let Some(hit) =
            crate::entity::raytrace::ray_trace_blocks(&self.world, start, end, true, false, false)
        else {
            return false;
        };
        // EntityLivingBase.getLook(1.0F) is the same vector
        let area = crate::entity::base::Ent::expand(
            &Self::player_box(feet).add_coord(look[0] * reach, look[1] * reach, look[2] * reach),
            1.0,
            1.0,
            1.0,
        );
        let inside = |b: &Aabb, border: f64| {
            let g = crate::entity::base::Ent::expand(b, border, border, border);
            (0..3).all(|i| start[i] > g.min[i] && start[i] < g.max[i])
        };
        let mut blocked = false;
        for (b, border) in self.collidable_boxes() {
            if b.intersects(&area) && inside(&b, border) {
                blocked = true;
            }
        }
        if blocked {
            return false;
        }
        let (bx, mut by, bz) = (hit.x, hit.y, hit.z);
        if self.world.block(bx, by, bz) == block::SNOW_LAYER {
            by -= 1;
        }
        let id = self.alloc_vehicle_id();
        let seed = self.mobs.rand.next_long();
        let mut boat = Boat::at(
            id,
            (bx as f32 + 0.5) as f64,
            (by as f32 + 1.0) as f64,
            (bz as f32 + 0.5) as f64,
            seed,
        );
        boat.e.yaw = ((math::floor_double((yaw * 4.0 / 360.0) as f64 + 0.5) & 3) - 1) as f32 * 90.0;
        let probe = crate::entity::base::Ent::expand(&boat.e.bb, -0.1, -0.1, -0.1);
        let mut hits = crate::entity::player::colliding_boxes(&self.world, &probe);
        // getCollisionBox: every other entity's box
        hits.extend(
            self.entity_boxes_in(&self.play, None, false)
                .into_iter()
                .filter(|b| b.intersects(&probe)),
        );
        if !hits.is_empty() {
            return true;
        }
        self.world.solid_entities.push((id, boat.bounding_box()));
        self.play.vehicles.push(Tracked::new(Vehicle::Boat(boat)));
        if self.play.mode != GameMode::Creative {
            self.play.inv.consume_held();
            self.play.inv_dirty = true;
        }
        true
    }

    /// `ItemMinecart.onItemUse` on a rail. Returns whether it was used.
    pub(super) fn place_cart(&mut self, target: [i32; 3]) -> bool {
        let Some(held) = self.play.inv.held() else {
            return false;
        };
        let Some(kind) = CartKind::from_item(held.id) else {
            return false;
        };
        let [x, y, z] = target;
        if !minecart::is_rail(self.world.block(x, y, z)) {
            return false;
        }
        let id = self.alloc_vehicle_id();
        let seed = self.mobs.rand.next_long();
        let c = Minecart::at(
            id,
            kind,
            (x as f32 + 0.5) as f64,
            (y as f32 + 0.5) as f64,
            (z as f32 + 0.5) as f64,
            seed,
        );
        self.play.vehicles.push(Tracked::new(Vehicle::Cart(c)));
        // ItemInWorldManager: a creative player's stack is put back
        if self.play.mode != GameMode::Creative {
            self.play.inv.consume_held();
            self.play.inv_dirty = true;
        }
        true
    }

    pub(super) fn alloc_vehicle_id(&mut self) -> u32 {
        let id = VEHICLE_ID | self.play.next_item;
        self.play.next_item += 1;
        id
    }

    /// Entities with `canBeCollidedWith` and their `getCollisionBorderSize`.
    fn collidable_boxes(&self) -> Vec<(Aabb, f64)> {
        let mut v = Vec::new();
        for m in &self.mobs.list {
            if !m.dead {
                v.push((m.bb, 0.1f32 as f64));
            }
        }
        for b in &self.play.vehicles {
            if !b.v.dead() {
                v.push((b.v.e().bb, 0.1f32 as f64));
            }
        }
        for f in &self.play.falling {
            v.push((f.e.bb, 0.1f32 as f64));
        }
        for t in &self.mobs.tnt {
            let p = t.pos;
            v.push((
                Aabb {
                    min: [p[0] - 0.49, p[1] - 0.49, p[2] - 0.49],
                    max: [p[0] + 0.49, p[1] + 0.49, p[2] + 0.49],
                },
                0.1f32 as f64,
            ));
        }
        v
    }

    /// The boxes `getCollisionBox` gives a moving vehicle: every other
    /// entity's (boats), or the `canBePushed` ones' (minecarts).
    fn entity_boxes_in(&self, play: &Play, except: Option<u32>, pushable_only: bool) -> Vec<Aabb> {
        let mut v = Vec::new();
        if !self.respawn_pending && !self.splayer.dead {
            v.push(Self::player_box(play.player.0));
        }
        for m in &self.mobs.list {
            if !m.dead {
                v.push(m.bb);
            }
        }
        if !pushable_only {
            for a in &self.mobs.arrows {
                v.push(a.e.bb);
            }
            for t in &self.mobs.throwables {
                v.push(t.e.bb);
            }
            for t in &self.mobs.tnt {
                let p = t.pos;
                v.push(Aabb {
                    min: [p[0] - 0.49, p[1] - 0.49, p[2] - 0.49],
                    max: [p[0] + 0.49, p[1] + 0.49, p[2] + 0.49],
                });
            }
            for it in &play.items {
                v.push(it.bb());
            }
            for f in &play.falling {
                v.push(f.e.bb);
            }
        }
        for b in &play.vehicles {
            if Some(b.v.id()) != except && !b.v.dead() {
                v.push(b.v.e().bb);
            }
        }
        v
    }

    /// `Entity.entityDropItem(stack, 0.0F)`: an `EntityItem` at the entity
    /// with `delayBeforeCanPickup` 10.
    fn entity_drop(play: &mut Play, pos: [f64; 3], st: crate::item::Stack) {
        let id = play.next_item;
        play.next_item += 1;
        let mut r = std::mem::replace(&mut play.prand, JavaRandom::new(0));
        let mut it = crate::entity::item::ItemEntity::new(id, st, pos);
        play.prand = r;
        it.pickup_delay = 10;
        play.items.push(it);
    }

    /// `EntityPlayerMP.mountEntity(vehicle)`: `S1BPacketEntityAttach` and
    /// `setPlayerLocation`.
    pub(super) fn mount(&mut self, id: u32) {
        if let Some(old) = self.riding.take() {
            if let Some(b) = self.play.vehicles.iter_mut().find(|b| b.v.id() == old) {
                b.v.set_ridden(false);
            }
        }
        let Some(b) = self.play.vehicles.iter_mut().find(|b| b.v.id() == id) else {
            return;
        };
        b.v.set_ridden(true);
        self.riding = Some(id);
        self.ride = Default::default();
        self.vehicle_events.push(Event::Mount(Some(id)));
        let feet = self.play.player.0;
        self.teleport_to = Some(feet);
    }

    /// `EntityPlayer.mountEntity(null)` on the server:
    /// `EntityLivingBase.dismountEntity`, then the attach packet and
    /// `setPlayerLocation`.
    pub(super) fn dismount(&mut self) {
        let Some(id) = self.riding.take() else {
            return;
        };
        let Some(i) = self.play.vehicles.iter().position(|b| b.v.id() == id) else {
            return;
        };
        self.play.vehicles[i].v.set_ridden(false);
        let v = self.play.vehicles[i].v.e();
        let feet = self.play.player.0;
        let mut to = [v.pos[0], v.bb.min[1] + v.height as f64, v.pos[2]];
        let pb = Self::player_box(feet);
        'search: for dx in -1..=1 {
            for dz in -1..1 {
                if dx == 0 && dz == 0 {
                    continue;
                }
                let x = (feet[0] + dx as f64) as i32;
                let z = (feet[2] + dz as f64) as i32;
                let y = feet[1] as i32;
                let b = pb.offset_copy(dx as f64, 1.0, dz as f64);
                if crate::entity::player::blocks_colliding(&self.world, &b).is_empty() {
                    if self.world.solid_top_surface(x, y, z) {
                        to = [feet[0] + dx as f64, feet[1] + 1.0, feet[2] + dz as f64];
                        break 'search;
                    }
                    if self.world.solid_top_surface(x, y - 1, z)
                        || block::material(self.world.block(x, y - 1, z)) == block::Material::Water
                    {
                        to = [feet[0] + dx as f64, feet[1] + 1.0, feet[2] + dz as f64];
                    }
                }
            }
        }
        self.place_player(to);
        self.vehicle_events.push(Event::Mount(None));
        self.teleport_to = Some(to);
    }

    /// The server moves the player (`setPosition`): feet.
    fn place_player(&mut self, feet: [f64; 3]) {
        self.play.player.0 = feet;
        self.splayer.place(feet);
        if let Some(p) = &mut self.player {
            p.0 = feet;
        }
    }

    /// `C0CPacketInput` (`setEntityActionState`).
    pub(super) fn ride_input(&mut self, strafe: f32, forward: f32, jump: bool, sneak: bool) {
        if self.riding.is_some() {
            if (-1.0..=1.0).contains(&strafe) {
                self.ride.strafe = strafe;
            }
            if (-1.0..=1.0).contains(&forward) {
                self.ride.forward = forward;
            }
            self.ride.jump = jump;
            self.ride.sneak = sneak;
            self.splayer.sneaking = sneak;
        }
    }

    /// `interactFirst`
    pub(super) fn interact_vehicle(&mut self, id: u32) {
        let Some(i) = self
            .play
            .vehicles
            .iter()
            .position(|b| b.v.id() == id && !b.v.dead())
        else {
            return;
        };
        let feet = self.play.player.0;
        let creative = self.play.mode == GameMode::Creative;
        let held = self.play.inv.held();
        match &mut self.play.vehicles[i].v {
            Vehicle::Orb(_) | Vehicle::Rocket(_) => {}
            Vehicle::Hang(h) if h.knot => {
                let tile = h.tile;
                self.knot_interact(i, tile, held, creative);
            }
            Vehicle::Hang(h) => {
                // EntityItemFrame.interactFirst
                if h.interact(held) && !creative {
                    self.play.inv.consume_held();
                    self.play.inv_dirty = true;
                }
            }
            Vehicle::Boat(_) => self.mount(id),
            Vehicle::Cart(c) => match c.kind {
                CartKind::Empty => {
                    // EntityMinecartEmpty.interactFirst: not while a mob rides it
                    if !self.mobs.list.iter().any(|m| m.riding == Some(id)) {
                        self.mount(id);
                    }
                }
                CartKind::Furnace => {
                    let coal = held.map_or(false, |s| s.id == 263);
                    if c.furnace_interact(coal, feet) && !creative {
                        self.play.inv.consume_held();
                        self.play.inv_dirty = true;
                    }
                }
                CartKind::Chest => {
                    // displayGUIChest
                    self.play.open = Open::Cart(id);
                    self.play.inv_dirty = true;
                }
                // EntityMinecartCommandBlock.interactFirst:
                // openEditCommandBlock on the client
                CartKind::Command => self.open_command_cart = Some(id),
                _ => {}
            },
        }
    }

    /// `EntityPlayer.attackTargetEntityWithCurrentItem` on a vehicle.
    pub(super) fn attack_vehicle(&mut self, id: u32, damage: f32, knockback: i32) {
        if damage <= 0.0 {
            return;
        }
        let mut play = std::mem::replace(&mut self.play, Play::new(GameMode::Survival));
        self.attack_vehicle_in(&mut play, id, damage, knockback);
        self.play = play;
    }

    /// `attackEntityFrom` on a boat or minecart; false for an orb or none.
    pub(super) fn attack_vehicle_in(
        &mut self,
        play: &mut Play,
        id: u32,
        damage: f32,
        knockback: i32,
    ) -> bool {
        let creative = play.mode == GameMode::Creative;
        self.attack_vehicle_by(play, id, damage, knockback, Some(creative))
    }

    /// `attackEntityFrom` with the player behind the damage
    /// (`Some(creative)`), or a mob or nothing (`None`).
    pub(super) fn attack_vehicle_by(
        &mut self,
        play: &mut Play,
        id: u32,
        damage: f32,
        knockback: i32,
        player: Option<bool>,
    ) -> bool {
        let creative = player == Some(true);
        let yaw = play.player.1;
        let Some(i) = play.vehicles.iter().position(|b| b.v.id() == id) else {
            return false;
        };
        let mut outs = Vec::new();
        let mut broke = None;
        match &mut play.vehicles[i].v {
            Vehicle::Boat(b) => broke = b.attack(damage, creative),
            Vehicle::Cart(c) => c.attack(damage, creative, false, false, &mut outs),
            // canAttackWithItem: false
            Vehicle::Orb(_) | Vehicle::Rocket(_) => return false,
            // EntityHanging.hitByEntity: attackEntityFrom(player, 0)
            Vehicle::Hang(_) => {
                self.break_hanging(play, i, player.is_some(), creative);
                return true;
            }
        }
        if knockback > 0 {
            let r = std::f32::consts::PI;
            let k = knockback as f32 * 0.5;
            let b = &mut play.vehicles[i];
            let e = b.v.e_mut();
            e.motion[0] += (-math::sin(yaw * r / 180.0) * k) as f64;
            e.motion[1] += 0.1;
            e.motion[2] += (math::cos(yaw * r / 180.0) * k) as f64;
            b.airborne = true;
        }
        if let Some(drop) = broke {
            if self.riding == Some(id) {
                // riddenByEntity.mountEntity(this): the attach packet and
                // setPlayerLocation again
                self.vehicle_events.push(Event::Mount(Some(id)));
                self.teleport_to = Some(play.player.0);
            }
            if drop {
                let p = play.vehicles[i].v.e().pos;
                Self::entity_drop(play, p, crate::item::Stack::new(333, 0, 1));
            }
        }
        self.cart_outs(play, i, outs);
        true
    }

    /// `EntityHanging.attackEntityFrom`: an item frame drops its item
    /// first; otherwise it dies and `onBroken` drops (none for a creative
    /// player's hit).
    pub(super) fn break_hanging(
        &mut self,
        play: &mut Play,
        i: usize,
        by_player: bool,
        creative: bool,
    ) {
        let Vehicle::Hang(h) = &mut play.vehicles[i].v else {
            return;
        };
        let pos = h.e.pos;
        let drops = match h.attack() {
            None => return,
            // dropItemOrSelf(entity, false), then setDisplayedItem(null)
            Some(false) => {
                let d = h.broken_drops(by_player && creative, false);
                h.item = None;
                h.rotation = 0;
                d
            }
            Some(true) => h.broken_drops(by_player && creative, true),
        };
        for s in drops {
            Self::entity_drop(play, pos, s);
        }
    }

    /// `ItemHangingEntity.onItemUse` on side `side` of `target`: true when
    /// the item is used.
    pub(super) fn place_hanging(&mut self, item: u16, target: [i32; 3], side: i32) -> bool {
        use crate::entity::hanging::{Hanging, FACING_TO_DIRECTION, PAINTING};
        if !(2..=5).contains(&side) {
            return false;
        }
        let d = FACING_TO_DIRECTION[side as usize];
        let id = self.alloc_vehicle_id();
        let seed = self.mobs.rand.next_long();
        let others: Vec<Aabb> = self
            .play
            .vehicles
            .iter()
            .filter(|o| !o.v.dead() && matches!(o.v, Vehicle::Hang(_)))
            .map(|o| o.v.e().bb)
            .collect();
        let h = if item == PAINTING {
            Hanging::painting(id, target, d, &self.world, &others, seed)
        } else {
            Hanging::frame(id, target, d, seed)
        };
        if !h.on_valid_surface(&self.world, &others) {
            return false;
        }
        self.play.vehicles.push(Tracked::new(Vehicle::Hang(h)));
        true
    }

    /// `new EntityXPOrb(world, x, y, z, value)` for each split of `xp`.
    pub(super) fn spawn_orbs(&mut self, play: &mut Play, pos: [f64; 3], xp: i32) {
        for v in crate::entity::xp_orb::splits(xp) {
            let id = VEHICLE_ID | play.next_item;
            play.next_item += 1;
            let seed = self.mobs.rand.next_long();
            let mut r = std::mem::replace(&mut play.prand, JavaRandom::new(0));
            let o = crate::entity::xp_orb::XpOrb::new(id, pos[0], pos[1], pos[2], v, &mut r, seed);
            play.prand = r;
            play.vehicles.push(Tracked::new(Vehicle::Orb(o)));
        }
    }

    /// `cart_outs` for the rest of the sim.
    pub(super) fn vehicle_outs(&mut self, play: &mut Play, i: usize, outs: Vec<CartOut>) {
        self.cart_outs(play, i, outs);
    }

    /// The results of a minecart's tick or hit.
    fn cart_outs(&mut self, play: &mut Play, i: usize, outs: Vec<CartOut>) {
        let id = play.vehicles[i].v.id();
        let pos = play.vehicles[i].v.e().pos;
        for o in outs {
            match o {
                CartOut::Drop(st) => Self::entity_drop(play, pos, st),
                CartOut::Scatter(p, m, st) => {
                    let nid = play.next_item;
                    play.next_item += 1;
                    let mut r = std::mem::replace(&mut play.prand, JavaRandom::new(0));
                    let mut it = crate::entity::item::ItemEntity::new(nid, st, p);
                    play.prand = r;
                    it.e.motion = m;
                    play.items.push(it);
                }
                CartOut::Explode(p, size, ignited) => self.mobs.queue_explosion(p, size, ignited),
                CartOut::Sound(n, v, pi) => self.vehicle_sounds.push((n, pos, v, pi)),
                CartOut::Command => self.cart_commands_due.push(id),
                CartOut::Ignited => self
                    .vehicle_events
                    .push(Event::VehicleStatus(vec![(id, 10)])),
                CartOut::Remount => {
                    if self.riding == Some(id) {
                        self.vehicle_events.push(Event::Mount(Some(id)));
                        self.teleport_to = Some(play.player.0);
                    }
                }
            }
        }
    }

    /// `World.updateEntities` for the vehicles, and each rider's
    /// `updateRidden` right after its vehicle (`updateEntityWithOptionalForce`).
    pub(super) fn tick_vehicles(&mut self, play: &mut Play, events: &mut Vec<Event>) {
        use crate::entity::base::Fx;
        let mut sounds = std::mem::take(&mut self.vehicle_sounds);
        // the boats' boxes as the world sees them
        self.world.solid_entities = play
            .vehicles
            .iter()
            .filter_map(|b| b.v.bounding_box().map(|bb| (b.v.id(), bb)))
            .collect();
        // EntityLivingBase.collideWithNearbyEntities of the player and the
        // mobs: vehicle.applyEntityCollision(them).
        {
            let feet = play.player.0;
            let pb = Self::player_box(feet);
            let near = crate::entity::base::Ent::expand(&pb, 0.2f32 as f64, 0.0, 0.2f32 as f64);
            for b in play.vehicles.iter_mut() {
                // canBePushed: not orbs or hanging entities
                if b.v.dead()
                    || matches!(b.v, Vehicle::Orb(_) | Vehicle::Hang(_) | Vehicle::Rocket(_))
                {
                    continue;
                }
                let own = self.riding == Some(b.v.id());
                let id = b.v.id();
                if !own && !self.splayer.dead && b.v.e().bb.intersects(&near) {
                    let push = match &b.v {
                        Vehicle::Boat(boat) => boat.collision_push(feet).map(|p| p.0),
                        Vehicle::Cart(c) => c
                            .push_entity(feet, false, self.riding.is_some())
                            .1
                            .map(|p| p.0),
                        Vehicle::Orb(_) | Vehicle::Hang(_) | Vehicle::Rocket(_) => None,
                    };
                    if let Some(a) = push {
                        for k in 0..3 {
                            b.v.e_mut().motion[k] += a[k];
                        }
                        b.airborne = true;
                    }
                }
                for m in self.mobs.list.iter_mut() {
                    if m.dead || m.riding == Some(id) {
                        continue;
                    }
                    let mn =
                        crate::entity::base::Ent::expand(&m.bb, 0.2f32 as f64, 0.0, 0.2f32 as f64);
                    if !b.v.e().bb.intersects(&mn) {
                        continue;
                    }
                    let (seat, push) = match &b.v {
                        Vehicle::Boat(boat) => (false, boat.collision_push(m.pos)),
                        Vehicle::Cart(c) => {
                            let golem = m.kind == crate::entity::mob::Kind::IronGolem;
                            c.push_entity(m.pos, !golem, m.riding.is_some())
                        }
                        Vehicle::Orb(_) | Vehicle::Hang(_) | Vehicle::Rocket(_) => (false, None),
                    };
                    if seat {
                        // var1.mountEntity(this)
                        m.riding = Some(id);
                        b.v.set_ridden(true);
                    }
                    if let Some((a, o)) = push {
                        for k in 0..3 {
                            b.v.e_mut().motion[k] += a[k];
                            m.motion[k] += o[k];
                        }
                        b.airborne = true;
                    }
                }
            }
        }
        let n = play.vehicles.len();
        for i in 0..n {
            if play.vehicles[i].v.dead() {
                continue;
            }
            let id = play.vehicles[i].v.id();
            let player_rides = self.riding == Some(id) && !self.splayer.dead;
            let mob_rider = self
                .mobs
                .list
                .iter()
                .position(|m| m.riding == Some(id) && !m.dead);
            let rider = if player_rides {
                Some(Rider {
                    yaw: play.player.1,
                    strafe: self.ride.strafe,
                    forward: self.ride.forward,
                })
            } else {
                mob_rider.map(|k| {
                    let m = &self.mobs.list[k];
                    let (strafe, forward) = m.move_input();
                    Rider {
                        yaw: m.yaw,
                        strafe,
                        forward,
                    }
                })
            };
            let boat = matches!(play.vehicles[i].v, Vehicle::Boat(_));
            let orb = matches!(
                play.vehicles[i].v,
                Vehicle::Orb(_) | Vehicle::Hang(_) | Vehicle::Rocket(_)
            );
            let others = if orb {
                Vec::new()
            } else {
                self.entity_boxes_in(play, Some(id), !boat)
            };
            let mut fx = Vec::new();
            {
                // updateEntityWithOptionalForce
                let e = play.vehicles[i].v.e_mut();
                e.last_tick = e.pos;
                e.prev_yaw = e.yaw;
                e.prev_pitch = e.pitch;
                e.ticks_existed += 1;
            }
            let mut fell = None;
            match &mut play.vehicles[i].v {
                Vehicle::Orb(o) => {
                    // getClosestPlayerToEntity: posY is the feet, getEyeHeight 0.12
                    let feet = play.player.0;
                    let target = (!self.splayer.dead && !self.respawn_pending)
                        .then(|| [feet[0], feet[1] + 0.12f32 as f64, feet[2]]);
                    o.tick(&self.world, target, &mut fx);
                    // EntityPlayer.onLivingUpdate: onCollideWithPlayer
                    if !o.e.dead
                        && target.is_some()
                        && o.touches(&Self::player_box(feet))
                        && o.pickup_delay == 0
                        && self.splayer.xp_cooldown == 0
                    {
                        self.splayer.xp_cooldown = 2;
                        let pitch = o.pickup_pitch();
                        sounds.push(("random.orb", feet, 0.1, pitch));
                        // onItemPickup: S0DPacketCollectItem
                        self.vehicle_events.push(Event::CollectOrb(o.id));
                        self.splayer.add_xp(o.value);
                        o.e.dead = true;
                    }
                }
                Vehicle::Boat(b) => {
                    let outs = b.tick(&mut self.world, false, rider, &others, &mut fx);
                    let pos = b.e.pos;
                    for o in outs {
                        match o {
                            Out::Wreck => {
                                for _ in 0..3 {
                                    Self::entity_drop(
                                        play,
                                        pos,
                                        crate::item::Stack::new(block::PLANKS as u16, 0, 1),
                                    );
                                }
                                for _ in 0..2 {
                                    Self::entity_drop(
                                        play,
                                        pos,
                                        crate::item::Stack::new(280, 0, 1),
                                    );
                                }
                            }
                            Out::Broken => {
                                if player_rides {
                                    self.vehicle_events.push(Event::Mount(Some(id)));
                                    self.teleport_to = Some(play.player.0);
                                }
                                Self::entity_drop(play, pos, crate::item::Stack::new(333, 0, 1));
                            }
                            Out::Fall(d) => fell = Some(d),
                        }
                    }
                }
                Vehicle::Rocket(r) => {
                    let mut sparks = Vec::new();
                    if r.tick(&self.world, false, &mut fx, &mut sparks) {
                        // setEntityState(17): the client's makeFireworks
                        self.vehicle_events
                            .push(Event::Firework(r.e.pos, r.e.motion, r.item));
                    }
                }
                Vehicle::Hang(_) => {
                    let others: Vec<Aabb> = play
                        .vehicles
                        .iter()
                        .filter(|o| {
                            o.v.id() != id && !o.v.dead() && matches!(o.v, Vehicle::Hang(_))
                        })
                        .map(|o| o.v.e().bb)
                        .collect();
                    if let Vehicle::Hang(h) = &mut play.vehicles[i].v {
                        // onBroken(null)
                        if h.tick(&self.world, &others) {
                            let pos = h.e.pos;
                            let drops = h.broken_drops(false, true);
                            for s in drops {
                                Self::entity_drop(play, pos, s);
                            }
                        }
                    }
                }
                Vehicle::Cart(c) => {
                    let mut outs = Vec::new();
                    let fall0 = c.e.fall_distance;
                    c.tick(&mut self.world, false, rider, &others, &mut fx, &mut outs);
                    let _ = fall0;
                    self.cart_outs(play, i, outs);
                    play.hopper_cart_tick(&mut self.world, i);
                }
            }
            if let (Some(d), true) = (fell, rider.is_some()) {
                if player_rides {
                    self.splayer.fall_from(&self.world, d);
                }
            }
            if let Some(bb) = play.vehicles[i].v.bounding_box() {
                if let Some(e) = self.world.solid_entities.iter_mut().find(|e| e.0 == id) {
                    e.1 = bb;
                }
            }
            for f in fx {
                // WorldServer.spawnParticle reaches no client
                if let Fx::Sound(a, p, v, pi) = f {
                    sounds.push((a, p, v, pi));
                }
            }
            // other vehicles near: var.applyEntityCollision(this)
            if !play.vehicles[i].v.dead() {
                let near = crate::entity::base::Ent::expand(
                    &play.vehicles[i].v.e().bb,
                    0.2f32 as f64,
                    0.0,
                    0.2f32 as f64,
                );
                for j in 0..n {
                    if j == i
                        || play.vehicles[j].v.dead()
                        || !play.vehicles[j].v.e().bb.intersects(&near)
                    {
                        continue;
                    }
                    let (a, b) = if i < j {
                        let (l, r) = play.vehicles.split_at_mut(j);
                        (&mut l[i], &mut r[0])
                    } else {
                        let (l, r) = play.vehicles.split_at_mut(i);
                        (&mut r[0], &mut l[j])
                    };
                    match (&mut a.v, &mut b.v) {
                        (Vehicle::Boat(me), Vehicle::Boat(other)) => {
                            if let Some((o, m)) = other.collision_push(me.e.pos) {
                                for k in 0..3 {
                                    other.e.motion[k] += o[k];
                                    me.e.motion[k] += m[k];
                                }
                                a.airborne = true;
                                b.airborne = true;
                            }
                        }
                        (Vehicle::Cart(me), Vehicle::Cart(other)) => {
                            minecart::carts_collide(other, me);
                        }
                        _ => {}
                    }
                }
            }
            if self.splayer.dead && self.riding == Some(id) {
                // riddenByEntity.isDead
                self.riding = None;
                play.vehicles[i].v.set_ridden(false);
            }
            // updateEntity(riddenByEntity)
            if let Some(k) = mob_rider {
                if play.vehicles[i].v.dead() {
                    self.mobs.list[k].riding = None;
                } else {
                    // Entity.updateRidden: motion 0, then the seat
                    let p = play.vehicles[i].v.rider_position(0.0);
                    let m = &mut self.mobs.list[k];
                    m.motion = [0.0; 3];
                    m.set_position(p[0], p[1], p[2]);
                }
            }
            if self.riding == Some(id) {
                if play.vehicles[i].v.dead() {
                    // Entity.updateRidden: ridingEntity.isDead
                    self.riding = None;
                } else if self.ride.sneak {
                    // EntityPlayer.updateRidden
                    std::mem::swap(play, &mut self.play);
                    self.dismount();
                    std::mem::swap(play, &mut self.play);
                    self.ride.sneak = false;
                    self.splayer.sneaking = false;
                } else {
                    let feet = play.vehicles[i].v.rider_position(PLAYER_Y_OFFSET_MP);
                    play.player.0 = feet;
                    self.splayer.place(feet);
                    if let Some(p) = &mut self.player {
                        p.0 = feet;
                    }
                }
            }
        }
        // Container.canInteractWith: a minecart chest more than 8 away
        if let Open::Cart(id) = play.open {
            let feet = play.player.0;
            let ok = play.vehicles.iter().any(|b| {
                let e = b.v.e();
                b.v.id() == id
                    && !e.dead
                    && (e.pos[0] - feet[0]).powi(2)
                        + (e.pos[1] - feet[1]).powi(2)
                        + (e.pos[2] - feet[2]).powi(2)
                        <= 64.0
            });
            if !ok {
                play.close(&mut self.world);
            }
        }
        // removed entities
        let mut packets = Vec::new();
        let mut keep = Vec::new();
        for b in std::mem::take(&mut play.vehicles) {
            if b.v.dead() {
                if b.t.watching {
                    packets.push((b.v.id(), Packet::Destroy));
                }
                self.world.solid_entities.retain(|e| e.0 != b.v.id());
                if self.riding == Some(b.v.id()) {
                    self.riding = None;
                }
                for m in self.mobs.list.iter_mut() {
                    if m.riding == Some(b.v.id()) {
                        m.riding = None;
                    }
                }
                continue;
            }
            keep.push(b);
        }
        play.vehicles = keep;
        // EntityTracker.updateTrackedEntities
        let feet = play.player.0;
        let player_moved = match self.track_check {
            None => true,
            Some(c) => {
                (feet[0] - c[0]).powi(2) + (feet[1] - c[1]).powi(2) + (feet[2] - c[2]).powi(2)
                    > 16.0
            }
        };
        if player_moved {
            self.track_check = Some(feet);
        }
        let mut metas = Vec::new();
        for b in play.vehicles.iter_mut() {
            let (cx, cz) = (
                math::floor_double(b.v.e().pos[0]) >> 4,
                math::floor_double(b.v.e().pos[2]) >> 4,
            );
            let in_view = (cx - self.centre.0).abs() <= self.view
                && (cz - self.centre.1).abs() <= self.view
                && self.world.chunk_exists(cx, cz);
            let changed = b.meta_changed();
            let mut out = Vec::new();
            let mut air = b.airborne;
            let mut vc = *b.v.velocity_changed();
            let e = b.v.e().clone();
            b.t.update(
                &e,
                &mut air,
                changed,
                &mut vc,
                feet,
                player_moved,
                in_view,
                &mut out,
            );
            b.airborne = air;
            *b.v.velocity_changed() = vc;
            for p in out {
                let spawn = matches!(p, Packet::Spawn { .. });
                packets.push((b.v.id(), p));
                if spawn {
                    metas.push((b.v.id(), b.v.meta()));
                }
            }
            if changed && b.t.watching {
                metas.push((b.v.id(), b.v.meta()));
            }
        }
        if !packets.is_empty() {
            events.push(Event::Vehicles(packets));
        }
        // S1BPacketEntityAttach and S19 from this tick, after the spawns
        events.extend(std::mem::take(&mut self.vehicle_events));
        if !metas.is_empty() {
            events.push(Event::VehicleMeta(metas));
        }
        let destroyed = std::mem::take(&mut self.world.destroyed);
        if !destroyed.is_empty() {
            events.push(Event::Destroyed(destroyed));
        }
        let aux = std::mem::take(&mut self.world.aux);
        if !aux.is_empty() {
            events.push(Event::AuxSounds(aux));
        }
        // WorldManager.destroyBlockPartially: to the players within 32
        // blocks
        let feet = play.player.0;
        let anims: Vec<_> = std::mem::take(&mut self.world.break_anims)
            .into_iter()
            .filter(|(_, p, _)| {
                let d = [
                    p[0] as f64 - feet[0],
                    p[1] as f64 - feet[1],
                    p[2] as f64 - feet[2],
                ];
                d[0] * d[0] + d[1] * d[1] + d[2] * d[2] < 1024.0
            })
            .collect();
        if !anims.is_empty() {
            events.push(Event::BreakAnims(anims));
        }
        if !sounds.is_empty() {
            events.push(Event::Sounds(sounds));
        }
    }
}

impl Sim {
    /// `EntityLiving.interactFirst`: the player's own lead comes off (and
    /// drops unless in creative); a held lead ties a mob that allows it
    /// (a tamed one only to its owner, here always the player).
    pub(super) fn leash_interact(&mut self, id: u32) -> bool {
        use crate::entity::mob::Leash;
        let creative = self.play.mode == GameMode::Creative;
        let held = self.play.inv.held();
        let Some(i) = self.mobs.list.iter().position(|m| m.id == id && m.health > 0.0) else {
            return false;
        };
        let m = &mut self.mobs.list[i];
        if m.leash == Some(Leash::Player) {
            m.leash = None;
            let p = m.pos;
            if !creative {
                Self::entity_drop(&mut self.play, p, crate::item::Stack::new(crate::entity::hanging::LEAD, 0, 1));
            }
            return true;
        }
        if held.is_some_and(|s| s.id == crate::entity::hanging::LEAD) && m.allow_leashing() {
            m.leash = Some(Leash::Player);
            if !creative {
                self.play.inv.consume_held();
                self.play.inv_dirty = true;
            }
            return true;
        }
        false
    }

    /// `EntityLeashKnot.getKnotForBlock`
    fn knot_at(&self, b: [i32; 3]) -> Option<usize> {
        self.play.vehicles.iter().position(
            |v| matches!(&v.v, Vehicle::Hang(h) if h.knot && !h.e.dead && h.tile == b),
        )
    }

    /// `EntityLeashKnot.attatch`
    fn make_knot(&mut self, b: [i32; 3]) {
        if self.knot_at(b).is_none() {
            let id = self.alloc_vehicle_id();
            let seed = self.mobs.rand.next_long();
            let h = crate::entity::hanging::Hanging::knot(id, b, seed);
            self.play.vehicles.push(Tracked::new(Vehicle::Hang(h)));
        }
    }

    /// Mobs within 7 blocks of `c` led by the player.
    fn led_near(&self, c: [f64; 3]) -> Vec<usize> {
        use crate::entity::mob::Leash;
        let r = 7.0;
        self.mobs
            .list
            .iter()
            .enumerate()
            .filter(|(_, m)| {
                m.leash == Some(Leash::Player)
                    && m.bb.max[0] > c[0] - r
                    && m.bb.min[0] < c[0] + r
                    && m.bb.max[1] > c[1] - r
                    && m.bb.min[1] < c[1] + r
                    && m.bb.max[2] > c[2] - r
                    && m.bb.min[2] < c[2] + r
            })
            .map(|(i, _)| i)
            .collect()
    }

    /// `ItemLead.attachLead`: the player's mobs near the fence move to its
    /// knot (made when there is none).
    pub(super) fn attach_lead(&mut self, b: [i32; 3]) -> bool {
        let led = self.led_near([b[0] as f64, b[1] as f64, b[2] as f64]);
        if led.is_empty() {
            return false;
        }
        self.make_knot(b);
        for i in led {
            self.mobs.list[i].leash = Some(crate::entity::mob::Leash::Knot(b));
        }
        true
    }

    /// `EntityLeashKnot.interactFirst`: with a lead, the player's mobs are
    /// tied here; otherwise the knot comes off (in creative its mobs are
    /// let go without dropping their leads).
    fn knot_interact(&mut self, i: usize, b: [i32; 3], held: Option<crate::item::Stack>, creative: bool) {
        use crate::entity::mob::Leash;
        let pos = self.play.vehicles[i].v.e().pos;
        let mut tied = false;
        if held.is_some_and(|s| s.id == crate::entity::hanging::LEAD) {
            for k in self.led_near(pos) {
                self.mobs.list[k].leash = Some(Leash::Knot(b));
                tied = true;
            }
        }
        if !tied {
            self.play.vehicles[i].v.e_mut().dead = true;
            if creative {
                for m in self.mobs.list.iter_mut() {
                    if m.leash == Some(Leash::Knot(b)) {
                        m.leash = None;
                    }
                }
            }
        }
    }

    /// `EntityLiving.updateLeashedState` (`recreateLeash` for a loaded mob)
    /// and `EntityCreature`'s pull, after the mobs have moved.
    pub(super) fn tick_leashes(&mut self) {
        use crate::entity::mob::Leash;
        let feet = self.play.player.0;
        for i in 0..self.mobs.list.len() {
            if self.mobs.list[i].health <= 0.0 {
                continue;
            }
            if let Some(t) = self.mobs.list[i].leash_tag.take() {
                match t {
                    Leash::Player => self.mobs.list[i].leash = Some(Leash::Player),
                    Leash::Knot(b) => {
                        self.make_knot(b);
                        self.mobs.list[i].leash = Some(Leash::Knot(b));
                    }
                }
            }
            let Some(l) = self.mobs.list[i].leash else {
                self.mobs.list[i].unleashed_tick();
                continue;
            };
            let holder = match l {
                Leash::Player => Some(feet),
                Leash::Knot(b) => self.knot_at(b).map(|k| self.play.vehicles[k].v.e().pos),
            };
            let broke = match holder {
                Some(h) => self.mobs.list[i].leash_tick(&mut self.world, h),
                None => true,
            };
            if broke {
                // clearLeashed(true, true): the lead drops
                let m = &mut self.mobs.list[i];
                m.leash = None;
                let p = m.pos;
                Self::entity_drop(&mut self.play, p, crate::item::Stack::new(crate::entity::hanging::LEAD, 0, 1));
            }
        }
    }
}

impl Sim {
    /// `EntityLightningBolt`'s fire: the struck block and four around it
    /// (the constructor), or the block alone (each restrike).
    fn bolt_fire(&mut self, p: [f64; 3], around: bool, r: &mut JavaRandom) {
        use crate::entity::living::Difficulty;
        if !crate::gamerules::bool("doFireTick") {
            return;
        }
        let (x, y, z) = (
            math::floor_double(p[0]),
            math::floor_double(p[1]),
            math::floor_double(p[2]),
        );
        let place = |w: &mut ServerWorld, x: i32, y: i32, z: i32| {
            if w.is_air(x, y, z) && w.can_place_fire(x, y, z) {
                w.set_block(x, y, z, crate::block::FIRE, 0, 3);
            }
        };
        if around {
            if !matches!(self.difficulty, Difficulty::Normal | Difficulty::Hard) {
                return;
            }
            place(&mut self.world, x, y, z);
            for _ in 0..4 {
                let (a, b, c) = (
                    x + r.next_int_n(3) - 1,
                    y + r.next_int_n(3) - 1,
                    z + r.next_int_n(3) - 1,
                );
                place(&mut self.world, a, b, c);
            }
        } else {
            place(&mut self.world, x, y, z);
        }
    }

    /// New bolts from the world's thunder, then `EntityLightningBolt.onUpdate`
    /// for each: the thunder, restrikes and what it hits.
    pub(super) fn tick_lightning(&mut self, events: &mut Vec<Event>) {
        for b in std::mem::take(&mut self.world.bolts) {
            let p = [b[0] as f64, b[1] as f64, b[2] as f64];
            let mut r = JavaRandom::new(self.world.rand.next_long());
            let _vertex = r.next_long();
            let living = r.next_int_n(3) + 1;
            self.bolt_fire(p, true, &mut r);
            self.bolts.push((p, 2, living, r));
            events.push(Event::Lightning(p));
        }
        let mut bolts = std::mem::take(&mut self.bolts);
        for (p, state, living, r) in bolts.iter_mut() {
            if *state == 2 {
                let a = 0.8 + r.next_float() * 0.2;
                let b = 0.5 + r.next_float() * 0.2;
                self.pending_out.push(crate::entity::mob::Outcome {
                    sounds: vec![("ambient.weather.thunder", *p, 10000.0, a), ("random.explode", *p, 2.0, b)],
                    ..Default::default()
                });
            }
            *state -= 1;
            if *state < 0 {
                if *living == 0 {
                    *state = i32::MIN;
                    continue;
                } else if *state < -r.next_int_n(10) {
                    *living -= 1;
                    *state = 1;
                    let _vertex = r.next_long();
                    let pp = *p;
                    self.bolt_fire(pp, false, r);
                }
            }
            if *state >= 0 {
                self.struck(*p);
            }
        }
        bolts.retain(|b| b.1 != i32::MIN);
        self.bolts = bolts;
    }

    /// `onStruckByLightning` for what is within 3 blocks (6 more upwards).
    fn struck(&mut self, p: [f64; 3]) {
        use crate::entity::mob::Kind;
        let inside = |q: [f64; 3]| {
            q[0] > p[0] - 3.0 && q[0] < p[0] + 3.0 && q[1] > p[1] - 3.0 && q[1] < p[1] + 9.0 && q[2] > p[2] - 3.0 && q[2] < p[2] + 3.0
        };
        let mut convert = Vec::new();
        for m in self.mobs.list.iter_mut() {
            if m.dead || m.health <= 0.0 || !inside(m.pos) {
                continue;
            }
            match m.kind {
                // EntityPig / EntityVillager: a zombie pigman or a witch
                Kind::Pig | Kind::Villager => {
                    convert.push((m.pos, m.yaw, if m.kind == Kind::Pig { Kind::PigZombie } else { Kind::Witch }));
                    m.dead = true;
                    m.health = 0.0;
                    continue;
                }
                Kind::Creeper => m.powered = true,
                _ => {}
            }
            // Entity.onStruckByLightning: dealFireDamage(5), then fire
            if !m.kind.fireproof() {
                m.damage(5.0, None);
            }
            m.fire += 1;
            if m.fire == 0 {
                m.set_fire(8);
            }
        }
        for (pos, yaw, kind) in convert {
            let mut r = JavaRandom::new(self.world.rand.next_long());
            let id = self.mobs.spawn(kind, pos, yaw, &mut r);
            if let Some(m) = self.mobs.list.iter_mut().find(|m| m.id == id) {
                m.yaw = yaw;
                if kind == Kind::PigZombie {
                    // EntityPig: a golden sword in hand
                    m.equipment[0] = Some(crate::item::Stack::new(283, 0, 1));
                }
            }
        }
        // dropped items and experience orbs: dealFireDamage(5) takes their
        // 5 health (EntityItem / EntityXPOrb.attackEntityFrom)
        for it in self.play.items.iter_mut() {
            if !it.e.dead && inside(it.e.pos) {
                it.attack(None, false, 5.0);
                it.e.fire += 1;
                if it.e.fire == 0 {
                    it.e.set_fire(8);
                }
            }
        }
        for t in self.play.vehicles.iter_mut() {
            if let crate::entity::vehicle::Vehicle::Orb(o) = &mut t.v {
                if !o.e.dead && inside(o.e.pos) {
                    o.attack(5.0);
                }
            }
        }
        let (feet, _) = self.play.player;
        if inside(feet) && !self.splayer.dead {
            let src = crate::entity::living::Source::named(crate::entity::living::SourceKind::InFire);
            let d = self.difficulty;
            self.splayer.attack(&self.world, src, 5.0, d);
            self.splayer.e.fire += 1;
            if self.splayer.e.fire == 0 {
                self.splayer.e.set_fire(8);
            }
        }
    }
}
