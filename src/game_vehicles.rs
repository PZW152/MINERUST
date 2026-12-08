//! The client side of boats and minecarts: `NetHandlerPlayClient` (spawn,
//! move, velocity, metadata, status, attach, destroy), the client's
//! `onUpdate`, the local player's `updateRidden`, `RenderBoat` and
//! `RenderMinecart`.

use super::*;
use crate::entity::base::{Ent, Fx};
use crate::entity::boat::{BoatWorld, Rider};
use crate::entity::player::Aabb;
use crate::entity::tracker::{byte_angle, Packet, ServerPos};
use crate::entity::vehicle::{VMeta, Vehicle};
use crate::render::mesher::Vertex;

/// `EntityPlayer.getYOffset()` on the client: `yOffset - 0.5F`.
const PLAYER_Y_OFFSET: f64 = (1.62f32 - 0.5f32) as f64;

/// A vehicle in the client's world.
pub(super) struct ClientVehicle {
    pub v: Vehicle,
    /// `serverPosX/Y/Z`
    pub sp: ServerPos,
}

impl ClientWorld {
    /// A block change the client makes itself (the server's chunk update
    /// follows).
    pub(super) fn set_local(&mut self, x: i32, y: i32, z: i32, id: u8, meta: u8) {
        if !(0..256).contains(&y) {
            return;
        }
        if let Some(c) = self.chunks.get_mut(&(x >> 4, z >> 4)) {
            let d = std::sync::Arc::make_mut(&mut c.mc.data);
            let i = Self::index(x, y, z);
            d.blocks[i] = id;
            d.meta[i] = meta;
        }
    }
}

impl BoatWorld for ClientWorld {
    fn set_air(&mut self, x: i32, y: i32, z: i32) {
        self.set_local(x, y, z, block::AIR, 0);
    }
    fn break_block(&mut self, x: i32, y: i32, z: i32) {
        // World.func_147480_a on the client: the effect, no drops
        let b = self.peek_block(x, y, z);
        if block::material(b) == Material::Air {
            return;
        }
        let m = self.peek_meta(x, y, z) as i32;
        self.destroyed.push(([x, y, z], b, m));
        self.set_local(x, y, z, block::AIR, 0);
    }
    fn collided(&mut self, e: &mut Ent, _x: i32, _y: i32, _z: i32, id: u8) -> Option<f32> {
        // the client half of Block.onEntityCollidedWithBlock
        match id {
            block::WEB => {
                e.in_web = true;
                e.fall_distance = 0.0;
                None
            }
            block::SOUL_SAND => {
                e.motion[0] *= 0.4;
                e.motion[2] *= 0.4;
                None
            }
            block::CACTUS => Some(1.0),
            block::PORTAL => {
                if e.riding.is_none() && e.ridden_by.is_none() {
                    e.set_in_portal();
                }
                None
            }
            _ => None,
        }
    }
}

impl Game {
    /// `handleSpawnObject` (types 1 and 10), `handleEntityMovement`,
    /// `handleEntityTeleport`, `handleEntityVelocity`, `handleDestroyEntities`.
    pub(super) fn vehicle_packets(&mut self, list: Vec<(u32, Packet)>) {
        for (id, p) in list {
            match p {
                Packet::Spawn {
                    object,
                    data,
                    pos,
                    yaw,
                    pitch,
                    velocity,
                } => {
                    self.boats.retain(|b| b.v.id() != id);
                    let seed = self.rng.next_long();
                    let at = [
                        pos[0] as f64 / 32.0,
                        pos[1] as f64 / 32.0,
                        pos[2] as f64 / 32.0,
                    ];
                    let Some(mut v) = Vehicle::from_spawn(object, data, id, at, seed) else {
                        continue;
                    };
                    {
                        let e = v.e_mut();
                        e.pitch = byte_angle(pitch);
                        e.yaw = byte_angle(yaw);
                        e.last_tick = e.pos;
                        e.prev_yaw = e.yaw;
                    }
                    if let Some(s) = velocity {
                        v.set_velocity([
                            s[0] as f64 / 8000.0,
                            s[1] as f64 / 8000.0,
                            s[2] as f64 / 8000.0,
                        ]);
                    }
                    self.boats.push(ClientVehicle {
                        v,
                        sp: ServerPos { pos },
                    });
                }
                Packet::Velocity(s) => {
                    if let Some(c) = self.boats.iter_mut().find(|c| c.v.id() == id) {
                        c.v.set_velocity([
                            s[0] as f64 / 8000.0,
                            s[1] as f64 / 8000.0,
                            s[2] as f64 / 8000.0,
                        ]);
                    }
                }
                Packet::Destroy => {
                    self.boats.retain(|b| b.v.id() != id);
                    self.world.solid_entities.retain(|e| e.0 != id);
                    if self.riding == Some(id) {
                        // Entity.updateRidden: ridingEntity.isDead
                        self.riding = None;
                        self.player.riding = false;
                    }
                }
                _ => {
                    if let Some(c) = self.boats.iter_mut().find(|c| c.v.id() == id) {
                        let (yaw, pitch) = (c.v.e().yaw, c.v.e().pitch);
                        if let Some((at, y, pi)) = c.sp.apply(&p, yaw, pitch) {
                            match &mut c.v {
                                Vehicle::Orb(o) => {
                                    o.set_position_and_rotation2(&self.world, at, y, pi)
                                }
                                v => v.set_position_and_rotation2(at, y, pi, 3),
                            }
                        }
                    }
                }
            }
        }
    }

    /// `handleEntityMetadata` for vehicles.
    pub(super) fn vehicle_meta(&mut self, list: Vec<(u32, VMeta)>) {
        for (id, m) in list {
            if let Some(c) = self.boats.iter_mut().find(|c| c.v.id() == id) {
                c.v.set_meta(m);
            }
        }
    }

    /// `handleEntityStatus` for vehicles: 10 ignites a TNT minecart.
    pub(super) fn vehicle_status(&mut self, list: Vec<(u32, i32)>) {
        for (id, s) in list {
            if let Some(ClientVehicle {
                v: Vehicle::Cart(c),
                ..
            }) = self.boats.iter_mut().find(|c| c.v.id() == id)
            {
                if s == 10 {
                    // EntityMinecartTNT.ignite on the client
                    c.fuse = 80;
                }
                if s == 1 && c.kind == crate::entity::minecart::CartKind::Spawner {
                    // MobSpawnerBaseLogic.setDelayToMin: the client's own
                    // logic keeps the default minSpawnDelay
                    c.spawn_delay = 200;
                }
            }
        }
    }

    /// `handleEntityAttach` for the player.
    pub(super) fn mounted(&mut self, v: Option<u32>) {
        match v {
            Some(id) => {
                let first = self.riding.is_none();
                // a mob (a saddled pig)
                if self.mobs.iter().any(|m| m.id == id) && self.boats.iter().all(|c| c.v.id() != id)
                {
                    self.riding = Some(id);
                    self.player.riding = true;
                    if first {
                        let key = self.lang.format("mount.onboard", &["LSHIFT".to_string()]);
                        self.record = Some((key, 60, false));
                    }
                    return;
                }
                if let Some(c) = self.boats.iter_mut().find(|c| c.v.id() == id) {
                    if let Vehicle::Boat(b) = &mut c.v {
                        b.empty = false;
                    }
                    self.riding = Some(id);
                    self.player.riding = true;
                    if first {
                        // GuiIngame.setRecordPlaying(I18n.format("mount.onboard", ...), false)
                        let key = self.lang.format("mount.onboard", &["LSHIFT".to_string()]);
                        self.record = Some((key, 60, false));
                    }
                }
            }
            None => {
                // EntityPlayer.mountEntity(null) on the client: a boat stays
                // isBoatEmpty = false
                self.riding = None;
                self.player.riding = false;
            }
        }
    }

    /// The boxes of the client's other entities near (for the boats'
    /// `getCollisionBox`).
    fn client_entity_boxes(&self, except: u32) -> Vec<Aabb> {
        let mut v = vec![self.player.bb];
        for m in &self.mobs {
            v.push(Aabb {
                min: [m.bb[0], m.bb[1], m.bb[2]],
                max: [m.bb[3], m.bb[4], m.bb[5]],
            });
        }
        for it in &self.items {
            let p = it.pos;
            v.push(Aabb {
                min: [p[0] - 0.125, p[1] - 0.125, p[2] - 0.125],
                max: [p[0] + 0.125, p[1] + 0.125, p[2] + 0.125],
            });
        }
        for c in &self.boats {
            if c.v.id() != except {
                v.push(c.v.e().bb);
            }
        }
        v
    }

    /// `World.updateEntities` for the client's vehicles.
    pub(super) fn tick_boats(&mut self) {
        let n = self.boats.len();
        for i in 0..n {
            let id = self.boats[i].v.id();
            let boat = matches!(self.boats[i].v, Vehicle::Boat(_));
            let others = if boat {
                self.client_entity_boxes(id)
            } else {
                Vec::new()
            };
            let rider = (self.riding == Some(id)).then(|| Rider {
                yaw: self.player.yaw,
                strafe: self.player.move_strafe,
                forward: self.player.move_forward,
            });
            let mut fx = Vec::new();
            {
                let mut world = std::mem::take(&mut self.world);
                let v = &mut self.boats[i].v;
                // updateEntityWithOptionalForce
                let e = v.e_mut();
                e.last_tick = e.pos;
                e.prev_yaw = e.yaw;
                e.prev_pitch = e.pitch;
                e.ticks_existed += 1;
                match v {
                    Vehicle::Boat(b) => {
                        let _ = b.tick(&mut world, true, rider, &others, &mut fx);
                    }
                    Vehicle::Cart(c) => {
                        let mut out = Vec::new();
                        c.tick(&mut world, true, rider, &others, &mut fx, &mut out);
                        if c.kind == crate::entity::minecart::CartKind::Spawner && !c.e.dead {
                            // MobSpawnerBaseLogic.updateSpawner on the client
                            let q = c.e.pos;
                            let b = [q[0].floor(), q[1].floor(), q[2].floor()];
                            let eye = [self.player.pos[0], self.player.pos[1] + 1.62, self.player.pos[2]];
                            let d = [eye[0] - (b[0] + 0.5), eye[1] - (b[1] + 0.5), eye[2] - (b[2] + 0.5)];
                            if d[0] * d[0] + d[1] * d[1] + d[2] * d[2] < 256.0 {
                                let p = [
                                    b[0] + self.rng.next_float() as f64,
                                    b[1] + self.rng.next_float() as f64,
                                    b[2] + self.rng.next_float() as f64,
                                ];
                                self.particles.smoke(p, [0.0; 3], false);
                                self.particles.flame(p, [0.0; 3]);
                                if c.spawn_delay > 0 {
                                    c.spawn_delay -= 1;
                                }
                                c.spawn_prev_rot = c.spawn_rot;
                                c.spawn_rot =
                                    (c.spawn_rot + (1000.0f32 / (c.spawn_delay as f32 + 200.0)) as f64) % 360.0;
                            }
                        }
                    }
                    // EntityHanging.onUpdate: the surface check is server-only
                    Vehicle::Hang(_) => {}
                    // EntityFireworkRocket.onUpdate on the client: the sparks
                    Vehicle::Rocket(r) => {
                        let mut sparks = Vec::new();
                        r.tick(&world, true, &mut fx, &mut sparks);
                        for (p, m) in sparks {
                            self.particles.spawned(|ps| ps.firework_spark(p, m));
                        }
                    }
                    Vehicle::Orb(o) => {
                        // the client player's posY is its eyes; getEyeHeight 0.12
                        let p = self.player.pos;
                        let target =
                            (!self.stats.dead).then(|| [p[0], p[1] + 0.12f32 as f64, p[2]]);
                        o.tick(&world, target, &mut fx);
                    }
                }
                self.world = world;
            }
            if let Some(bb) = self.boats[i].v.bounding_box() {
                match self.world.solid_entities.iter_mut().find(|e| e.0 == id) {
                    Some(e) => e.1 = bb,
                    None => self.world.solid_entities.push((id, bb)),
                }
            }
            for f in fx {
                match f {
                    Fx::Sound(name, p, v, pi) => self.sound(name, Some(p), v, pi),
                    Fx::Particle(name, p, m) => self.named_particle(name, p, m),
                    _ => {}
                }
            }
        }
        let destroyed = std::mem::take(&mut self.world.destroyed);
        self.destroyed_fx(destroyed);
    }

    /// `updateRiderPosition` of the local player's vehicle, after the
    /// player's own update (`Entity.updateRidden`).
    pub(super) fn update_rider(&mut self) {
        let Some(id) = self.riding else {
            return;
        };
        let r = if let Some(c) = self.boats.iter().find(|c| c.v.id() == id) {
            c.v.rider_position(PLAYER_Y_OFFSET)
        } else if let Some(m) = self.mobs.iter().find(|m| m.id == id) {
            // Entity.getMountedYOffset: height * 0.75
            let h = m.bb[4] - m.bb[1];
            [m.pos[0], m.pos[1] + h * 0.75 + PLAYER_Y_OFFSET, m.pos[2]]
        } else {
            return;
        };
        self.player.set_eye_position(r[0], r[1], r[2]);
        // EntityPlayer.updateRidden
        self.player.prev_camera_yaw = self.player.camera_yaw;
        self.player.camera_yaw = 0.0;
    }

    /// `RenderGlobal.playAuxSFX(2001)`: the block's break sound and particles.
    pub(super) fn destroyed_fx(&mut self, list: Vec<([i32; 3], u8, i32)>) {
        for (p, id, meta) in list {
            self.block_sound(id, p, "dig");
            let (dt, dti) = self.debris_of(id, meta as u8, p);
            self.particles.destroy(p, dt, dti);
        }
    }

    /// `RenderBoat` and `RenderMinecart` for every vehicle.
    pub(super) fn draw_boats(
        &self,
        out: &mut Vec<Vertex>,
        translucent: &mut Vec<Vertex>,
        eye: [f64; 3],
        partial: f32,
    ) {
        let boat_tex = self.atlas.mob_tex("boat");
        let cart_tex = self.atlas.mob_tex("minecart");
        let sub = super::client_skylight_subtracted();
        for c in &self.boats {
            let e = c.v.e();
            let tp = partial as f64;
            let p = [
                e.last_tick[0] + (e.pos[0] - e.last_tick[0]) * tp,
                e.last_tick[1] + (e.pos[1] - e.last_tick[1]) * tp,
                e.last_tick[2] + (e.pos[2] - e.last_tick[2]) * tp,
            ];
            let yaw = e.prev_yaw + (e.yaw - e.prev_yaw) * partial;
            let rel = [
                (p[0] - eye[0]) as f32,
                (p[1] - eye[1]) as f32,
                (p[2] - eye[2]) as f32,
            ];
            // Entity.getBrightnessForRender / getBrightness
            let ly =
                math::floor_double(p[1] - e.y_offset as f64 + (e.bb.max[1] - e.bb.min[1]) * 0.66);
            let (lx, lz) = (math::floor_double(p[0]), math::floor_double(p[2]));
            let sky = self.world.light(true, lx, ly, lz);
            let blk = self.world.light(false, lx, ly, lz);
            let light = [(blk << 4) as u8, (sky << 4) as u8, 0, 0];
            match &c.v {
                // drawn with the translucent entities
                Vehicle::Orb(_) => {}
                // RenderSnowball(Items.fireworks)
                Vehicle::Rocket(_) => {
                    let p = e.last_tick;
                    let (lx, ly, lz) = (
                        math::floor_double(p[0]),
                        math::floor_double(p[1]),
                        math::floor_double(p[2]),
                    );
                    let l = (
                        self.world.light(true, lx, ly, lz),
                        self.world.light(false, lx, ly, lz),
                    );
                    for (rect, col) in self.atlas.item_passes(401, 0) {
                        crate::render::entities::billboard_lit(
                            out,
                            rect,
                            rel,
                            0.5,
                            self.player.yaw,
                            self.player.pitch,
                            l,
                            col,
                        );
                    }
                }
                Vehicle::Hang(h) => self.draw_hanging(out, h, rel, yaw, light),
                Vehicle::Boat(b) => {
                    if let Some(t) = boat_tex {
                        crate::render::vehicles::boat(
                            out,
                            t,
                            rel,
                            yaw,
                            b.time_since_hit,
                            b.damage,
                            b.forward,
                            partial,
                            light,
                        );
                    }
                    if b.burning || b.e.fire > 0 {
                        self.vehicle_fire(out, &b.e, rel, light);
                    }
                }
                Vehicle::Cart(m) => {
                    if m.burning || m.e.fire > 0 {
                        self.vehicle_fire(out, &m.e, rel, light);
                    }
                    let Some(t) = cart_tex else { continue };
                    let brightness = self.light_table[((sky - sub).max(blk)).clamp(0, 15) as usize];
                    let pitch = e.prev_pitch + (e.pitch - e.prev_pitch) * partial;
                    let atlas = &self.atlas;
                    let block_mat = crate::render::vehicles::minecart(
                        out,
                        t,
                        &self.world,
                        m,
                        p,
                        rel,
                        yaw,
                        pitch,
                        partial,
                        light,
                        &|o, id, meta, mat, l| {
                            crate::render::entities::block_model_lit(
                                o, atlas, id, meta, mat, l, brightness,
                            )
                        },
                    );
                    // RenderMinecartMobSpawner: the client's logic never
                    // learns the mob, so the cage shows its default pig
                    if let Some(bm) = block_mat.filter(|_| {
                        m.kind == crate::entity::minecart::CartKind::Spawner
                            && m.display_tile().0 == crate::block::MOB_SPAWNER
                    }) {
                        use crate::render::{mul, rot_x, rot_y, translate};
                        let pig = crate::sim::mob_view(&crate::entity::mob::Mob::new(
                            0,
                            crate::entity::mob::Kind::Pig,
                            [0.0; 3],
                            0.0,
                            0,
                        ));
                        let rot = m.spawn_prev_rot + (m.spawn_rot - m.spawn_prev_rot) * partial as f64;
                        let mut mat = mul(&bm, &translate(0.0, 0.4, 0.0));
                        mat = mul(&mat, &rot_y(rot as f32 * 10.0));
                        mat = mul(&mat, &rot_x(-30.0));
                        mat = mul(&mat, &translate(0.0, -0.4, 0.0));
                        mat = mul(&mat, &crate::render::entities::scale(0.4375, 0.4375, 0.4375));
                        crate::render::model::mob_in(
                            out,
                            translucent,
                            &|n| atlas.mob_tex(n),
                            &|o, id, meta, mt, l| crate::render::entities::block_model(o, atlas, id, meta, mt, l),
                            &|o, st, mt, l| crate::render::entities::render_item(o, atlas, st, mt, l),
                            &pig,
                            rel,
                            &mat,
                            partial,
                            light,
                        );
                    }
                }
            }
        }
    }

    /// `Render.doRenderShadowAndFire` for a burning boat or minecart.
    fn vehicle_fire(
        &self,
        out: &mut Vec<Vertex>,
        e: &crate::entity::base::Ent,
        rel: [f32; 3],
        light: [u8; 4],
    ) {
        crate::render::entities::on_fire(
            out,
            &self.atlas,
            rel,
            e.width,
            e.height,
            (e.pos[1] - e.bb.min[1]) as f32,
            self.view_yaw(),
            light,
        );
    }

    /// `RenderPainting` and `RenderItemFrame` (the frame, then its item).
    fn draw_hanging(
        &self,
        out: &mut Vec<Vertex>,
        h: &crate::entity::hanging::Hanging,
        rel: [f32; 3],
        yaw: f32,
        light: [u8; 4],
    ) {
        use crate::entity::hanging::{art, OFFSET_X, OFFSET_Z};
        let p = h.e.pos;
        match h.art {
            Some(a) => {
                let Some(t) = self
                    .atlas
                    .mob_tex("../painting/paintings_kristoffer_zetterstrand")
                else {
                    return;
                };
                // RenderPainting.setLightmap for each 16 x 16 piece
                let lm = |cx: f32, cy: f32| {
                    let (cx, cy) = (cx as f64 / 16.0, cy as f64 / 16.0);
                    let mut x = math::floor_double(p[0]);
                    let y = math::floor_double(p[1] + cy);
                    let mut z = math::floor_double(p[2]);
                    match h.dir {
                        2 => x = math::floor_double(p[0] + cx),
                        1 => z = math::floor_double(p[2] - cx),
                        0 => x = math::floor_double(p[0] - cx),
                        _ => z = math::floor_double(p[2] + cx),
                    }
                    let sky = self.world.light(true, x, y, z);
                    let blk = self.world.light(false, x, y, z);
                    [(blk << 4) as u8, (sky << 4) as u8, 0, 0]
                };
                crate::render::hanging::painting(out, t, rel, yaw, art(a), &lm);
            }
            None if h.knot => {
                if let Some(t) = self.atlas.mob_tex("lead_knot") {
                    crate::render::hanging::knot(out, t, rel, light);
                }
            }
            None => {
                let d = (h.dir & 3) as usize;
                // the centre of the block in front of the wall
                let c = [
                    rel[0] + (h.tile[0] + OFFSET_X[d]) as f32 + 0.5 - p[0] as f32,
                    rel[1] + h.tile[1] as f32 + 0.5 - p[1] as f32,
                    rel[2] + (h.tile[2] + OFFSET_Z[d]) as f32 + 0.5 - p[2] as f32,
                ];
                let planks = self.atlas.named("planks_birch");
                let bg = self.atlas.named("itemframe_background");
                let map = h.item.filter(|s| s.id == 358);
                crate::render::hanging::frame(out, planks, bg, c, yaw, light, map.is_some());
                if let Some(s) = h.item {
                    use crate::render::{mul, rot_y, rot_z, translate};
                    let mut m = translate(c[0], c[1], c[2]);
                    m = mul(
                        &m,
                        &translate(
                            -0.453125 * OFFSET_X[d] as f32,
                            -0.18,
                            -0.453125 * OFFSET_Z[d] as f32,
                        ),
                    );
                    m = mul(&m, &rot_y(180.0 + yaw));
                    m = mul(&m, &rot_z((-90 * h.rotation) as f32));
                    match h.rotation {
                        1 => m = mul(&m, &translate(-0.16, -0.16, 0.0)),
                        2 => m = mul(&m, &translate(0.0, -0.32, 0.0)),
                        3 => m = mul(&m, &translate(0.16, -0.16, 0.0)),
                        _ => {}
                    }
                    if s.id == 358 {
                        // RenderItemFrame.renderItem: the map flat on the frame
                        if let Some(d) = self.map_draw(s.meta) {
                            use crate::render::entities::scale;
                            m = mul(&m, &rot_y(180.0));
                            m = mul(&m, &rot_z(180.0));
                            m = mul(&m, &scale(0.0078125, 0.0078125, 0.0078125));
                            m = mul(
                                &m,
                                &match h.rotation {
                                    1 => translate(-66.5, -84.5, -1.5),
                                    2 => translate(-64.0, -82.0, -1.5),
                                    3 => translate(-61.5, -84.5, -1.5),
                                    _ => translate(-64.0, -87.0, -1.5),
                                },
                            );
                            m = mul(&m, &translate(0.0, 0.0, -1.0));
                            crate::render::entities::map_quads(out, &m, &d, true, light);
                        }
                    } else {
                        // a compass shows the frame's own bearing on the spawn
                        // point: TextureCompass.updateCompass(world, posX, posZ,
                        // wrapAngleTo180(180 + hangingDirection * 90), false, true)
                        let icon = (s.id == 345)
                            .then(|| {
                                use std::f64::consts::PI;
                                let tiles = &self.atlas.compass.tiles;
                                let n = tiles.len() as i32;
                                if n == 0 {
                                    return None;
                                }
                                let target = if self.dim == 0 {
                                    let sp = self.spawn_point;
                                    let dx = sp[0] as f64 - p[0];
                                    let dz = sp[2] as f64 - p[2];
                                    let yaw = math::wrap_angle_180(180.0 + h.dir as f32 * 90.0) as f64 % 360.0;
                                    -((yaw - 90.0) * PI / 180.0 - dz.atan2(dx))
                                } else {
                                    // Math.random() each time it is drawn
                                    let t = std::time::SystemTime::now()
                                        .duration_since(std::time::UNIX_EPOCH)
                                        .map_or(0, |d| d.subsec_nanos());
                                    let mut r = crate::java::JavaRandom::new(t as i64 ^ h.id as i64);
                                    r.next_double() * PI as f32 as f64 * 2.0
                                };
                                let mut f = ((target / (PI * 2.0) + 1.0) * n as f64) as i32 % n;
                                while f < 0 {
                                    f = (f + n) % n;
                                }
                                Some(tiles[f as usize])
                            })
                            .flatten();
                        crate::render::entities::framed_item(
                            out,
                            &self.atlas,
                            s,
                            &m,
                            self.player.yaw,
                            light,
                            icon,
                        );
                    }
                }
            }
        }
    }

    /// `S27PacketExplosion`: the client's `Explosion.doExplosionB(true)`.
    pub(super) fn explosion_b(&mut self, e: crate::world::explosion::View) {
        let c = e.pos;
        let r = &mut self.particle_rand;
        let pitch = (1.0 + (r.next_float() - r.next_float()) * 0.2) * 0.7;
        self.sound("random.explode", Some(c), 4.0, pitch);
        if e.size >= 2.0 && e.smoking {
            self.particles.huge_explosion(c);
        } else {
            self.particles.large_explode(c, 1.0);
        }
        if e.smoking {
            for [x, y, z] in e.blocks {
                let r = &mut self.particle_rand;
                let px = x as f64 + r.next_float() as f64;
                let py = y as f64 + r.next_float() as f64;
                let pz = z as f64 + r.next_float() as f64;
                let mut d = [px - c[0], py - c[1], pz - c[2]];
                let l = math::sqrt_double(d[0] * d[0] + d[1] * d[1] + d[2] * d[2]) as f64;
                for v in &mut d {
                    *v /= l;
                }
                let mut k = 0.5 / (l / e.size as f64 + 0.1);
                k *= (r.next_float() * r.next_float() + 0.3) as f64;
                for v in &mut d {
                    *v *= k;
                }
                self.particles.spawned(|ps| {
                    ps.explode([(px + c[0]) / 2.0, (py + c[1]) / 2.0, (pz + c[2]) / 2.0], d);
                    ps.smoke([px, py, pz], d, false);
                });
                // setBlock(air) on the client
                if self.world.peek_block(x, y, z) != block::AIR {
                    self.world.set_local(x, y, z, block::AIR, 0);
                }
            }
        }
    }

    /// `handleCollectItem` for an orb: `random.orb` at it and the
    /// `EntityPickupFX` flying it to the player.
    pub(super) fn collect_orb(&mut self, id: u32) {
        let Some(i) = self.boats.iter().position(|c| c.v.id() == id) else {
            return;
        };
        let c = self.boats.remove(i);
        if let Vehicle::Orb(o) = c.v {
            let r = &mut self.particle_rand;
            let pitch = ((r.next_float() - r.next_float()) * 0.7 + 1.0) * 2.0;
            self.sound("random.orb", Some(o.e.pos), 0.2, pitch);
            self.orb_pickups.push((o, 0));
        }
    }

    /// `RenderXPOrb` for the orbs and the ones being picked up.
    pub(super) fn draw_orbs(&self, out: &mut Vec<Vertex>, eye: [f64; 3], partial: f32) {
        let Some(t) = self.atlas.mob_tex("experience_orb") else {
            return;
        };
        let tp = partial as f64;
        let mut draw = |o: &crate::entity::xp_orb::XpOrb, p: [f64; 3]| {
            let e = &o.e;
            let ly =
                math::floor_double(p[1] - e.y_offset as f64 + (e.bb.max[1] - e.bb.min[1]) * 0.66);
            let (lx, lz) = (math::floor_double(p[0]), math::floor_double(p[2]));
            let sky = self.world.light(true, lx, ly, lz);
            let blk = self.world.light(false, lx, ly, lz);
            // getBrightnessForRender: + 0.5 * 15 * 16 block light, at most 240
            let b = ((blk << 4) + 120).min(240);
            let light = [b as u8, (sky << 4) as u8, 0, 0];
            let rel = [
                (p[0] - eye[0]) as f32,
                (p[1] - eye[1]) as f32,
                (p[2] - eye[2]) as f32,
            ];
            crate::render::vehicles::xp_orb(
                out,
                t,
                rel,
                o.value,
                o.color,
                partial,
                self.player.yaw,
                self.player.pitch,
                light,
            );
        };
        for c in &self.boats {
            if let Vehicle::Orb(o) = &c.v {
                let e = &o.e;
                let p = [
                    e.last_tick[0] + (e.pos[0] - e.last_tick[0]) * tp,
                    e.last_tick[1] + (e.pos[1] - e.last_tick[1]) * tp,
                    e.last_tick[2] + (e.pos[2] - e.last_tick[2]) * tp,
                ];
                draw(o, p);
            }
        }
        // EntityPickupFX.renderParticle
        for (o, age) in &self.orb_pickups {
            let mut f = (*age as f32 + partial) / 3.0;
            f *= f;
            let d = o.e.pos;
            let pp = self.player.prev_pos;
            let pn = self.player.pos;
            let pl = [
                pp[0] + (pn[0] - pp[0]) * tp,
                pp[1] + (pn[1] - pp[1]) * tp - 0.5,
                pp[2] + (pn[2] - pp[2]) * tp,
            ];
            let p = [
                d[0] + (pl[0] - d[0]) * f as f64,
                d[1] + (pl[1] - d[1]) * f as f64,
                d[2] + (pl[2] - d[2]) * f as f64,
            ];
            draw(o, p);
        }
    }
}
