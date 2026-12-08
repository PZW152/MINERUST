//! `EntityGhast`, `EntityPigZombie`, `EntityBlaze`, `EntityMagmaCube`, the
//! wither skeleton, and the fireballs (`EntityLargeFireball`,
//! `EntitySmallFireball`).

use super::*;

/// `EntityFireball`: a large one explodes, a small one sets fires.
#[derive(Clone, Debug)]
pub struct Fireball {
    pub pos: [f64; 3],
    pub prev_pos: [f64; 3],
    motion: [f64; 3],
    acc: [f64; 3],
    pub small: bool,
    shooter: u32,
    ticks: i32,
    /// `EntityWitherSkull`: 1 black, 2 blue (`isInvulnerable`).
    pub wither: u8,
    /// The entity id the client knows it by (`FIREBALL_ID` and a counter;
    /// 0 until the server hands one out).
    pub id: u32,
    /// `shootingEntity` is the player (it sent the ball back).
    pub by_player: bool,
    /// `EntityLargeFireball.field_92057_e` (ExplosionPower)
    pub power: i32,
}

/// Marks a fireball's id among the entity ids.
pub const FIREBALL_ID: u32 = 0x2000_0000;

impl Fireball {
    /// `shootingEntity`
    pub fn shooter_id(&self) -> u32 {
        self.shooter
    }

    pub fn ticks_alive(&self) -> i32 {
        self.ticks
    }

    /// `new EntityFireball(world, x, y, z, ax, ay, az)`: no shooter, no
    /// spread (dispensers).
    pub fn at(pos: [f64; 3], a: [f64; 3], small: bool) -> Fireball {
        let l = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt().max(1e-9);
        Fireball {
            pos,
            prev_pos: pos,
            motion: [0.0; 3],
            acc: [a[0] / l * 0.1, a[1] / l * 0.1, a[2] / l * 0.1],
            small,
            shooter: u32::MAX,
            ticks: 0,
            wither: 0,
            id: 0,
            by_player: false,
            power: 1,
        }
    }

    /// `EntityList` name
    pub fn entity_name(&self) -> &'static str {
        if self.wither > 0 {
            "WitherSkull"
        } else if self.small {
            "SmallFireball"
        } else {
            "Fireball"
        }
    }

    /// `EntityFireball.readFromNBT`: `None` without a "direction" (the
    /// game sets it dead). The acceleration is not saved: a loaded ball
    /// keeps its motion and slows down.
    pub fn from_nbt(t: &crate::world::anvil::Nbt) -> Option<Fireball> {
        use crate::world::anvil::Nbt;
        let name = t.string("id")?;
        let (small, wither) = match name {
            "Fireball" => (false, 0),
            "SmallFireball" => (true, 0),
            "WitherSkull" => (false, 1),
            _ => return None,
        };
        let d = |l: &[Nbt], i: usize| match l.get(i) {
            Some(Nbt::Double(v)) => *v,
            _ => 0.0,
        };
        let pos = t.list("Pos");
        let p = [d(pos, 0), d(pos, 1), d(pos, 2)];
        let dir = match t.get("direction") {
            Some(Nbt::List(_, l)) => [d(l, 0), d(l, 1), d(l, 2)],
            _ => return None,
        };
        let mut f = Fireball::at(p, [0.0; 3], small);
        f.acc = [0.0; 3];
        f.motion = dir;
        f.wither = wither;
        if let Some(n) = t.int("ExplosionPower") {
            if !small && wither == 0 {
                f.power = n as i32;
            }
        }
        Some(f)
    }

    /// `EntityFireball.writeEntityToNBT` (and `ExplosionPower`)
    pub fn to_nbt(&self, dim: i32) -> crate::world::anvil::Nbt {
        use crate::world::anvil::{compound, list, Nbt};
        let mut e = crate::entity::base::Ent::new(1.0, 1.0, 0);
        e.pos = self.pos;
        e.motion = self.motion;
        let mut v = vec![("id", Nbt::String(self.entity_name().into()))];
        v.extend(e.nbt_fields(dim, self.id));
        v.push(("xTile", Nbt::Short(-1)));
        v.push(("yTile", Nbt::Short(-1)));
        v.push(("zTile", Nbt::Short(-1)));
        v.push(("inTile", Nbt::Byte(0)));
        v.push(("inGround", Nbt::Byte(0)));
        v.push((
            "direction",
            list(vec![
                Nbt::Double(self.motion[0]),
                Nbt::Double(self.motion[1]),
                Nbt::Double(self.motion[2]),
            ]),
        ));
        if !self.small && self.wither == 0 {
            v.push(("ExplosionPower", Nbt::Int(self.power)));
        }
        compound(v)
    }

    /// `EntityFireball.attackEntityFrom` by the player: it flies along the
    /// player's look (`getLookVec`) and the player becomes its shooter.
    /// Small fireballs and wither skulls are not hit (`canBeCollidedWith`).
    pub fn deflect(&mut self, yaw: f32, pitch: f32) -> bool {
        self.knock(yaw, pitch, Some(None))
    }

    /// `canBeCollidedWith`: only the ghast's kind, once the client knows it
    pub fn collidable(&self) -> bool {
        !self.small && self.wither == 0 && self.id != 0
    }

    /// The 1 x 1 box (`setSize(1.0F, 1.0F)`, no y offset)
    pub fn bb(&self) -> Aabb {
        Aabb {
            min: [self.pos[0] - 0.5, self.pos[1], self.pos[2] - 0.5],
            max: [self.pos[0] + 0.5, self.pos[1] + 1.0, self.pos[2] + 0.5],
        }
    }

    /// `rotationYaw` / `rotationPitch` as `onUpdate` sets them from the
    /// motion, for a ball that is the source of the damage itself
    pub fn rotation(&self) -> (f32, f32) {
        let m = self.motion;
        let h = (m[0] * m[0] + m[2] * m[2]).sqrt();
        let yaw = (m[2].atan2(m[0]) * 180.0 / std::f64::consts::PI) as f32 + 90.0;
        let pitch = (h.atan2(m[1]) * 180.0 / std::f64::consts::PI) as f32 - 90.0;
        (yaw, pitch)
    }

    /// `EntityFireball.attackEntityFrom` with a source entity looking along
    /// `yaw` / `pitch`: the ball flies that way; a living source
    /// (`Some(None)` the player, `Some(Some(id))` a mob) becomes its shooter.
    pub fn knock(&mut self, yaw: f32, pitch: f32, shooter: Option<Option<u32>>) -> bool {
        if self.small || self.wither != 0 {
            return false;
        }
        let r = 0.017453292f32;
        let f1 = math::cos(-yaw * r - std::f32::consts::PI);
        let f2 = math::sin(-yaw * r - std::f32::consts::PI);
        let f3 = -math::cos(-pitch * r);
        let f4 = math::sin(-pitch * r);
        let look = [(f2 * f3) as f64, f4 as f64, (f1 * f3) as f64];
        self.motion = look;
        self.acc = [look[0] * 0.1, look[1] * 0.1, look[2] * 0.1];
        match shooter {
            Some(None) => {
                self.shooter = u32::MAX;
                self.by_player = true;
            }
            Some(Some(id)) => {
                self.shooter = id;
                self.by_player = false;
            }
            None => {}
        }
        true
    }

    /// `new EntityFireball(world, shooter, ax, ay, az)` placed at `pos`. The
    /// spread comes from the fireball's own random (`Entity.rand`, a
    /// `new Random()`), not the shooter's.
    pub fn new(shooter: u32, pos: [f64; 3], dir: [f64; 3], small: bool) -> Fireball {
        let seed = (crate::util::math::math_random() * (1u64 << 48) as f64) as i64;
        let r = &mut JavaRandom::new(seed);
        let mut a = dir;
        for v in &mut a {
            *v += r.next_gaussian() * 0.4;
        }
        let l = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt().max(1e-9);
        Fireball {
            pos,
            prev_pos: pos,
            motion: [0.0; 3],
            acc: [a[0] / l * 0.1, a[1] / l * 0.1, a[2] / l * 0.1],
            small,
            shooter,
            ticks: 0,
            wither: 0,
            id: 0,
            by_player: false,
            power: 1,
        }
    }
}

/// What a fireball ran into this tick.
pub enum Impact {
    Block([i32; 3], [i32; 3]),
    Player,
    Mob(u32),
    /// A boat, minecart, painting or item frame
    Other(u32),
}

/// `EntityFireball.onUpdate`; returns the impact if there was one.
pub fn tick_fireball(
    f: &mut Fireball,
    w: &ServerWorld,
    player: &PlayerInfo,
    mobs: &[Mob],
    others: &[(u32, Aabb)],
) -> Option<(Impact, [f64; 3])> {
    f.prev_pos = f.pos;
    f.ticks += 1;
    let from = f.pos;
    let to = [
        f.pos[0] + f.motion[0],
        f.pos[1] + f.motion[1],
        f.pos[2] + f.motion[2],
    ];
    // World.rayTraceBlocks(here, here + motion): the line ends at a block hit
    let block_hit = crate::entity::raytrace::ray_trace_blocks(w, from, to, false, false, false);
    let end = block_hit.map_or(to, |h| h.vec);
    let grow = |b: &Aabb| Aabb {
        min: [b.min[0] - 0.3, b.min[1] - 0.3, b.min[2] - 0.3],
        max: [b.max[0] + 0.3, b.max[1] + 0.3, b.max[2] + 0.3],
    };
    let dist = |v: [f64; 3]| ((v[0] - from[0]).powi(2) + (v[1] - from[1]).powi(2) + (v[2] - from[2]).powi(2)).sqrt();
    // the nearest entity whose box, grown by 0.3, the line crosses
    // (calculateIntercept); the shooter only after 25 ticks in the air
    let mut best: Option<(Impact, f64)> = None;
    if player.attackable && !(f.by_player && f.ticks < 25) {
        if let Some(v) = crate::entity::raytrace::calculate_intercept(&grow(&player.bb()), from, end) {
            best = Some((Impact::Player, dist(v)));
        }
    }
    for m in mobs {
        if m.health <= 0.0 || (m.id == f.shooter && f.ticks < 25) {
            continue;
        }
        if let Some(v) = crate::entity::raytrace::calculate_intercept(&grow(&m.bb), from, end) {
            let d = dist(v);
            if best.as_ref().map_or(true, |b| d < b.1 || b.1 == 0.0) {
                best = Some((Impact::Mob(m.id), d));
            }
        }
    }
    for (id, bb) in others {
        if let Some(v) = crate::entity::raytrace::calculate_intercept(&grow(bb), from, end) {
            let d = dist(v);
            if best.as_ref().map_or(true, |b| d < b.1 || b.1 == 0.0) {
                best = Some((Impact::Other(*id), d));
            }
        }
    }
    const SIDE: [[i32; 3]; 6] = [[0, -1, 0], [0, 1, 0], [0, 0, -1], [0, 0, 1], [-1, 0, 0], [1, 0, 0]];
    let impact = match best {
        Some((i, _)) => Some(i),
        None => block_hit.map(|h| Impact::Block([h.x, h.y, h.z], SIDE[(h.side as usize).min(5)])),
    };
    let at = f.pos;
    f.pos = to;
    // getMotionFactor: a blue wither skull is slower
    let factor = if f.wither == 2 { 0.73f32 } else { 0.95f32 } as f64;
    for k in 0..3 {
        f.motion[k] += f.acc[k];
        f.motion[k] *= factor;
    }
    // onImpact runs before the move: the blast is where the ball was
    impact.map(|i| (i, at))
}

/// `EntityGhast.updateEntityActionState`
pub fn ghast(
    m: &mut Mob,
    w: &mut ServerWorld,
    player: &PlayerInfo,
    balls: &mut Vec<Fireball>,
    out: &mut Outcome,
) {
    m.prev_fuse = m.fuse;
    let d = [
        m.waypoint[0] - m.pos[0],
        m.waypoint[1] - m.pos[1],
        m.waypoint[2] - m.pos[2],
    ];
    let mut dist = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
    if !(1.0..=3600.0).contains(&dist) {
        m.waypoint = [
            m.pos[0] + ((m.rand.next_float() * 2.0 - 1.0) * 16.0) as f64,
            m.pos[1] + ((m.rand.next_float() * 2.0 - 1.0) * 16.0) as f64,
            m.pos[2] + ((m.rand.next_float() * 2.0 - 1.0) * 16.0) as f64,
        ];
    }
    let c = m.jump_delay;
    m.jump_delay -= 1;
    if c <= 0 {
        m.jump_delay += m.rand.next_int_n(5) + 2;
        dist = dist.sqrt();
        // isCourseTraversable steps toward the (maybe new) waypoint by the
        // old course length; the push uses the old course
        let w2 = [
            m.waypoint[0] - m.pos[0],
            m.waypoint[1] - m.pos[1],
            m.waypoint[2] - m.pos[2],
        ];
        let mut ok = true;
        let step = [w2[0] / dist, w2[1] / dist, w2[2] / dist];
        let mut bb = m.bb;
        let mut i = 1.0;
        while i < dist {
            bb.offset(step[0], step[1], step[2]);
            if !colliding_boxes(w, &bb).is_empty() {
                ok = false;
                break;
            }
            i += 1.0;
        }
        if ok {
            for k in 0..3 {
                m.motion[k] += d[k] / dist * 0.1;
            }
        } else {
            m.waypoint = m.pos;
        }
    }
    // the target: dropped once dead; looked for again (100 blocks) when
    // there is none or every 20 ticks, kept meanwhile even if the player
    // turns invulnerable
    if m.ghast_target && !player.alive {
        m.ghast_target = false;
    }
    let c = m.aggro_cooldown;
    m.aggro_cooldown -= 1;
    if !m.ghast_target || c <= 0 {
        m.ghast_target = super::ai::vulnerable_player_within(m, player, 100.0);
        if m.ghast_target {
            m.aggro_cooldown = 20;
        }
    }
    let near = m.ghast_target && m.dist2(player.feet) < 64.0 * 64.0;
    if near {
        let dx = player.feet[0] - m.pos[0];
        let dy = player.feet[1] + 0.9 - (m.pos[1] + 2.0);
        let dz = player.feet[2] - m.pos[2];
        m.yaw = -(dx.atan2(dz) as f32) * 180.0 / std::f32::consts::PI;
        m.body_yaw = m.yaw;
        if m.can_see(w, player.eye()) {
            if m.fuse == 10 {
                out.sounds.push((
                    "mob.ghast.charge",
                    m.pos,
                    10.0,
                    super::ai::aux_pitch(),
                ));
            }
            m.fuse += 1;
            if m.fuse == 20 {
                out.sounds.push((
                    "mob.ghast.fireball",
                    m.pos,
                    10.0,
                    super::ai::aux_pitch(),
                ));
                let yaw = m.yaw.to_radians();
                let look = [-(yaw.sin()) as f64, 0.0, yaw.cos() as f64];
                let at = [
                    m.pos[0] + look[0] * 4.0,
                    m.pos[1] + 2.0 + 0.5,
                    m.pos[2] + look[2] * 4.0,
                ];
                balls.push(Fireball::new(m.id, at, [dx, dy, dz], false));
                m.fuse = -40;
            }
        } else if m.fuse > 0 {
            m.fuse -= 1;
        }
    } else {
        m.yaw = -(m.motion[0].atan2(m.motion[2]) as f32) * 180.0 / std::f32::consts::PI;
        m.body_yaw = m.yaw;
        if m.fuse > 0 {
            m.fuse -= 1;
        }
    }
    m.head_yaw = m.yaw;
    m.angry = m.fuse > 10;
    // EntityFlying.moveEntityWithHeading
    let mm = m.motion;
    m.move_entity(w, mm[0], mm[1], mm[2], false);
    for v in &mut m.motion {
        *v *= 0.91;
    }
}

/// `EntityBlaze.onLivingUpdate` up to `super.onLivingUpdate`; its
/// `attackEntity` runs in `ai::old_update`.
pub fn blaze(m: &mut Mob, w: &mut ServerWorld, player: &PlayerInfo, out: &mut Outcome) {
    if m.wet(w) {
        // attackEntityFrom(DamageSource.drown, 1)
        m.hurt_src(1.0, false, false, true);
    }
    m.teleport_delay -= 1;
    if m.teleport_delay <= 0 {
        m.teleport_delay = 100;
        m.sq[0] = 0.5 + m.rand.next_gaussian() as f32 * 3.0;
    }
    if m.target_player && player.feet[1] + 1.62 > m.pos[1] + 1.53 + m.sq[0] as f64 {
        m.motion[1] += (0.3 - m.motion[1]) * 0.3;
    }
    if m.rand.next_int_n(24) == 0 {
        let v = 1.0 + m.rand.next_float();
        let p = m.rand.next_float() * 0.7 + 0.3;
        out.sounds.push((
            "fire.fire",
            [m.pos[0] + 0.5, m.pos[1] + 0.5, m.pos[2] + 0.5],
            v,
            p,
        ));
    }
    if !m.on_ground && m.motion[1] < 0.0 {
        m.motion[1] *= 0.6;
    }
}
