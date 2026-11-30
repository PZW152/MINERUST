//! The village tasks of `EntityVillager` and `EntityIronGolem`:
//! `EntityAIMoveIndoors`, `EntityAIRestrictOpenDoor`, `EntityAIOpenDoor`,
//! `EntityAIVillagerMate`, `EntityAIFollowGolem`, `EntityAIPlay`,
//! `EntityAIMoveThroughVillage` and `EntityAIDefendVillage`, with the
//! `updateAITick` that finds the mob's village.

use super::*;
use crate::village::{block_pos, Door};

/// One village task with its fields.
#[derive(Clone, Debug)]
pub enum Vil {
    /// `EntityAIMoveIndoors`: `doorInfo`, `insidePosX/Z`.
    MoveIndoors { door: Option<Door>, inside: [i32; 2] },
    /// `EntityAIRestrictOpenDoor`: `frontDoor`.
    RestrictOpenDoor { door: Option<Door> },
    /// `EntityAIOpenDoor`: the `EntityAIDoorInteract` fields,
    /// `closeDoor` and `closeDoorTemporisation`.
    OpenDoor {
        pos: [i32; 3],
        stopped: bool,
        start: [f32; 2],
        close: bool,
        temp: i32,
    },
    /// `EntityAIVillagerMate`
    VillagerMate {
        mate: Option<u32>,
        timeout: i32,
        village: Option<u32>,
    },
    /// `EntityAIFollowGolem`
    FollowGolem {
        golem: Option<u32>,
        take_tick: i32,
        took: bool,
    },
    /// `EntityAIPlay`
    Play {
        target: Option<u32>,
        speed: f64,
        time: i32,
    },
    /// `EntityAIMoveThroughVillage`
    MoveThroughVillage {
        speed: f64,
        path: Option<Vec<Pt>>,
        door: Option<Door>,
        nocturnal: bool,
        list: Vec<[i32; 3]>,
    },
    /// `EntityAIDefendVillage`: an `EntityAITarget` with `nearbyOnly`.
    DefendVillage {
        found: Option<Target>,
        st: TargetState,
        search_status: i32,
        search_delay: i32,
    },
}

/// Something one mob's task does to another, applied after the mobs moved.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Poke {
    /// `getNavigator().clearPathEntity()`
    ClearPath,
    /// `EntityIronGolem.setHoldingRose(false)`
    DropRose,
}

/// `BlockDoor.func_150014_a` from either half: opens or closes the door.
fn update_open_state(w: &mut ServerWorld, p: [i32; 3], open: bool) {
    let [x, y, z] = p;
    let get = |a: i32, b: i32, c: i32| (w.peek_block(a, b, c), w.peek_meta(a, b, c));
    let full = crate::shapes::door_full_meta(&get, x, y, z, w.peek_meta(x, y, z)) as i32;
    if (full & 4 != 0) != open {
        let m = ((full & 7) ^ 4) as u8;
        let ly = if full & 8 == 0 { y } else { y - 1 };
        w.set_meta(x, ly, z, m as i32, 2);
        w.door_sound(x, y, z);
    }
}

/// `EntityCreature.isWithinHomeDistanceCurrentPosition`
fn home_here(m: &Mob) -> bool {
    let p = block_pos(m.pos);
    m.within_home(p[0], p[1], p[2])
}

/// `RandomPositionGenerator.findRandomTargetBlockTowards`
fn towards(m: &mut Mob, cx: &mut Cx, xz: i32, y: i32, to: [f64; 3]) -> Option<[f64; 3]> {
    let mirror = [2.0 * m.pos[0] - to[0], 2.0 * m.pos[1] - to[1], 2.0 * m.pos[2] - to[2]];
    m.random_target(cx.w, xz, y, Some(mirror))
}

fn other<'a>(cx: &'a Cx, id: u32) -> Option<&'a Other> {
    cx.others.iter().find(|o| o.id == id)
}

impl Vil {
    pub(super) fn mutex(&self) -> i32 {
        match self {
            Vil::MoveIndoors { .. } | Vil::Play { .. } | Vil::MoveThroughVillage { .. } => 1,
            Vil::DefendVillage { .. } => 1,
            Vil::VillagerMate { .. } | Vil::FollowGolem { .. } => 3,
            Vil::RestrictOpenDoor { .. } | Vil::OpenDoor { .. } => 0,
        }
    }

    pub(super) fn should_execute(&mut self, m: &mut Mob, cx: &mut Cx) -> bool {
        let p = block_pos(m.pos);
        match self {
            Vil::MoveIndoors { door, inside } => {
                let lightning = {
                    let b = cx.w.biome(p[0], p[2]);
                    !b.enable_snow && b.enable_rain
                };
                // Vanilla goes in whenever the biome cannot have lightning,
                // so in deserts, savannas and snowy biomes villagers run
                // to a door and back all day. Fixed: by night, or while it
                // rains here.
                let go_in = if crate::compat::fixed() {
                    !cx.day || cx.w.raining && lightning
                } else {
                    !cx.day || cx.w.raining || !lightning
                };
                if !(go_in && cx.w.dim == 0) {
                    return false;
                }
                if m.rand.next_int_n(50) != 0 {
                    return false;
                }
                if inside[0] != -1 {
                    let d = (m.pos[0] - inside[0] as f64).powi(2) + (m.pos[2] - inside[1] as f64).powi(2);
                    if d < 4.0 {
                        return false;
                    }
                }
                let v = cx.w.villages.find_nearest(p[0], p[1], p[2], 14);
                let Some(v) = v.and_then(|id| cx.w.villages.get(id)) else { return false };
                *door = v.nearest_door_unrestricted(p[0], p[1], p[2]).cloned();
                door.is_some()
            }
            Vil::RestrictOpenDoor { door } => {
                if cx.day {
                    return false;
                }
                let v = cx.w.villages.find_nearest(p[0], p[1], p[2], 16);
                let Some(v) = v.and_then(|id| cx.w.villages.get(id)) else { return false };
                *door = v.nearest_door(p[0], p[1], p[2]).cloned();
                door
                    .as_ref()
                    .is_some_and(|d| (d.inside_dist2(p[0], p[1], p[2]) as f64) < 2.25)
            }
            Vil::OpenDoor { pos, .. } => match door_interact(m, cx) {
                Some(d) => {
                    *pos = d;
                    true
                }
                None => false,
            },
            Vil::VillagerMate { mate, village, .. } => {
                if m.growing_age != 0 {
                    return false;
                }
                if m.rand.next_int_n(500) != 0 {
                    return false;
                }
                *village = cx.w.villages.find_nearest(p[0], p[1], p[2], 0);
                if village.is_none() {
                    return false;
                }
                if !enough_doors(*village, cx) {
                    return false;
                }
                // World.findNearestEntityWithinAABB(EntityVillager.class, ...)
                let bb = expand(&m.bb, 8.0, 3.0, 8.0);
                let mut best: Option<(f64, u32, i32)> = None;
                for o in mobs_within(m, cx, Cls::Kind(Kind::Villager), bb) {
                    let d = m.dist2(o.pos);
                    if best.map_or(true, |b| d <= b.0) {
                        best = Some((d, o.id, o.growing_age));
                    }
                }
                let Some((_, id, age)) = best else { return false };
                *mate = Some(id);
                age == 0
            }
            Vil::FollowGolem { golem, .. } => {
                if m.growing_age >= 0 || !cx.day {
                    return false;
                }
                let bb = expand(&m.bb, 6.0, 2.0, 6.0);
                let found = mobs_within(m, cx, Cls::Kind(Kind::IronGolem), bb)
                    .find(|o| o.hold_rose > 0)
                    .map(|o| o.id);
                if found.is_some() {
                    *golem = found;
                }
                golem.is_some()
            }
            Vil::Play { target, .. } => {
                if m.growing_age >= 0 {
                    return false;
                }
                if m.rand.next_int_n(400) != 0 {
                    return false;
                }
                let bb = expand(&m.bb, 6.0, 3.0, 6.0);
                let mut best = f64::MAX;
                for o in mobs_within(m, cx, Cls::Kind(Kind::Villager), bb) {
                    if !o.playing && o.growing_age < 0 {
                        let d = m.dist2(o.pos);
                        if !(d > best) {
                            best = d;
                            *target = Some(o.id);
                        }
                    }
                }
                if target.is_none() && m.random_target(cx.w, 16, 3, None).is_none() {
                    return false;
                }
                true
            }
            Vil::MoveThroughVillage {
                path,
                door,
                nocturnal,
                list,
                ..
            } => {
                // resizeDoorList
                if list.len() > 15 {
                    list.remove(0);
                }
                if *nocturnal && cx.day {
                    return false;
                }
                let v = cx.w.villages.find_nearest(p[0], p[1], p[2], 0);
                let Some(v) = v.and_then(|id| cx.w.villages.get(id)) else { return false };
                // findNearestDoor, skipping the doors already visited
                let mut best: Option<&Door> = None;
                let mut bd = i32::MAX;
                for d in &v.doors {
                    let k = d.dist2(p[0], p[1], p[2]);
                    if k < bd && !list.contains(&[d.x, d.y, d.z]) {
                        best = Some(d);
                        bd = k;
                    }
                }
                *door = best.cloned();
                let Some(d) = door.clone() else { return false };
                let keep = m.nav_break;
                m.nav_break = false;
                *path = m.path_to_xyz(cx.w, d.x as f64, d.y as f64, d.z as f64);
                m.nav_break = keep;
                if path.is_some() {
                    return true;
                }
                let Some(t) = towards(m, cx, 10, 7, [d.x as f64, d.y as f64, d.z as f64]) else {
                    return false;
                };
                m.nav_break = false;
                *path = m.path_to_xyz(cx.w, t[0], t[1], t[2]);
                m.nav_break = keep;
                path.is_some()
            }
            Vil::DefendVillage {
                found,
                search_status,
                search_delay,
                ..
            } => {
                let Some(v) = m.village.and_then(|id| cx.w.villages.get(id)) else {
                    return false;
                };
                let here = m.pos;
                let dist = |t: Target| cx.view(t).map(|w| {
                    let d = [w.pos[0] - here[0], w.pos[1] - here[1], w.pos[2] - here[2]];
                    d[0] * d[0] + d[1] * d[1] + d[2] * d[2]
                });
                let aggressor = v.nearest_aggressor(&dist);
                // getNearestTargetPlayer: a player of too low a reputation
                let bad_player = v.reputation_too_low(crate::sim::commands::PLAYER_NAME);
                *found = aggressor;
                if !defend_suitable(m, *found, search_status, search_delay, cx) {
                    if m.rand.next_int_n(20) == 0 {
                        *found = bad_player.then_some(Target::Player);
                        defend_suitable(m, *found, search_status, search_delay, cx)
                    } else {
                        false
                    }
                } else {
                    true
                }
            }
        }
    }

    pub(super) fn continue_executing(&mut self, m: &mut Mob, cx: &mut Cx) -> bool {
        let p = block_pos(m.pos);
        match self {
            Vil::MoveIndoors { .. } => !m.no_path(),
            Vil::RestrictOpenDoor { door } => {
                if cx.day {
                    return false;
                }
                let d = door.as_ref().unwrap();
                cx.w.villages.door_attached(d.uid) && d.is_inside(p[0], p[2])
            }
            Vil::OpenDoor {
                stopped, close, temp, ..
            } => *close && *temp > 0 && !*stopped,
            Vil::VillagerMate { timeout, village, .. } => {
                *timeout >= 0 && enough_doors(*village, cx) && m.growing_age == 0
            }
            Vil::FollowGolem { golem, .. } => golem
                .and_then(|id| other(cx, id))
                .is_some_and(|o| o.hold_rose > 0),
            Vil::Play { time, .. } => *time > 0,
            Vil::MoveThroughVillage { door, .. } => {
                if m.no_path() {
                    return false;
                }
                let d = door.as_ref().unwrap();
                let f = m.width() + 4.0;
                dist_sq_int(m, [d.x, d.y, d.z]) > (f * f) as f64
            }
            Vil::DefendVillage { st, .. } => target_continue(m, false, st, cx),
        }
    }

    pub(super) fn start_executing(&mut self, m: &mut Mob, cx: &mut Cx) {
        match self {
            Vil::MoveIndoors { door, inside } => {
                inside[0] = -1;
                let d = door.as_ref().unwrap();
                let (ix, iy, iz) = (d.inside_x(), d.y, d.inside_z());
                if dist_sq_int(m, [ix, d.y, iz]) > 256.0 {
                    let to = [ix as f64 + 0.5, iy as f64, iz as f64 + 0.5];
                    if let Some(t) = towards(m, cx, 14, 3, to) {
                        m.try_move_to_xyz(cx.w, t[0], t[1], t[2], 1.0);
                    }
                } else {
                    m.try_move_to_xyz(cx.w, ix as f64 + 0.5, iy as f64, iz as f64 + 0.5, 1.0);
                }
            }
            Vil::RestrictOpenDoor { .. } => {
                m.nav_break = false;
                m.nav_enter = false;
            }
            Vil::OpenDoor {
                pos,
                stopped,
                start,
                temp,
                ..
            } => {
                // EntityAIDoorInteract.startExecuting
                *stopped = false;
                *start = [
                    ((pos[0] as f32 + 0.5) as f64 - m.pos[0]) as f32,
                    ((pos[2] as f32 + 0.5) as f64 - m.pos[2]) as f32,
                ];
                *temp = 20;
                update_open_state(cx.w, *pos, true);
            }
            Vil::VillagerMate { timeout, .. } => {
                *timeout = 300;
                m.mating = true;
            }
            Vil::FollowGolem { golem, take_tick, took } => {
                *take_tick = m.rand.next_int_n(320);
                *took = false;
                if let Some(g) = *golem {
                    cx.out.pokes.push((g, Poke::ClearPath));
                }
            }
            Vil::Play { target, time, .. } => {
                if target.is_some() {
                    m.playing = true;
                }
                *time = 1000;
            }
            Vil::MoveThroughVillage { speed, path, .. } => {
                let p = path.clone();
                m.set_path(cx.w, p, *speed);
            }
            Vil::DefendVillage {
                found,
                st,
                search_status,
                search_delay,
            } => {
                m.attack_target = *found;
                // EntityAITarget.startExecuting
                *search_status = 0;
                *search_delay = 0;
                *st = TargetState::default();
            }
        }
    }

    pub(super) fn reset_task(&mut self, m: &mut Mob) {
        match self {
            Vil::MoveIndoors { door, inside } => {
                if let Some(d) = door.take() {
                    *inside = [d.inside_x(), d.inside_z()];
                }
            }
            Vil::RestrictOpenDoor { door } => {
                m.nav_break = true;
                m.nav_enter = true;
                *door = None;
            }
            Vil::OpenDoor { .. } => {}
            Vil::VillagerMate { mate, village, .. } => {
                *village = None;
                *mate = None;
                m.mating = false;
            }
            Vil::FollowGolem { golem, .. } => {
                *golem = None;
                m.clear_path();
            }
            Vil::Play { target, .. } => {
                m.playing = false;
                *target = None;
            }
            Vil::MoveThroughVillage { door, list, .. } => {
                if let Some(d) = door.as_ref() {
                    if m.no_path() || dist_sq_int(m, [d.x, d.y, d.z]) < 16.0 {
                        list.push([d.x, d.y, d.z]);
                    }
                }
            }
            Vil::DefendVillage { .. } => m.attack_target = None,
        }
    }

    /// `EntityAIOpenDoor.resetTask` needs the world.
    pub(super) fn reset_with_world(&mut self, cx: &mut Cx) {
        if let Vil::OpenDoor { pos, close: true, .. } = self {
            update_open_state(cx.w, *pos, false);
        }
    }

    pub(super) fn update_task(&mut self, m: &mut Mob, cx: &mut Cx) {
        match self {
            Vil::RestrictOpenDoor { door } => {
                if let Some(d) = door.as_ref() {
                    if let Some(real) = cx.w.villages.door_mut(d.uid) {
                        real.restriction += 1;
                    }
                }
            }
            Vil::OpenDoor {
                pos,
                stopped,
                start,
                temp,
                ..
            } => {
                *temp -= 1;
                // EntityAIDoorInteract.updateTask
                let a = ((pos[0] as f32 + 0.5) as f64 - m.pos[0]) as f32;
                let b = ((pos[2] as f32 + 0.5) as f64 - m.pos[2]) as f32;
                if start[0] * a + start[1] * b < 0.0 {
                    *stopped = true;
                }
            }
            Vil::VillagerMate { mate, timeout, .. } => {
                *timeout -= 1;
                let Some(o) = mate.and_then(|id| other(cx, id)).copied() else { return };
                let v = cx.view(Target::Mob(o.id)).unwrap();
                m.look_at_entity(&v, 10.0, 30.0);
                if m.dist2(o.pos) > 2.25 {
                    m.try_move_to_entity(cx.w, &v, 0.25);
                } else if *timeout == 0 && o.mating {
                    // giveBirth: createChild draws the profession now
                    m.growing_age = 6000;
                    let variant = cx.w.rand.next_int_n(5);
                    cx.out.births.push(Birth {
                        kind: Kind::Villager,
                        pos: m.pos,
                        parents: [m.id, o.id],
                        variant,
                        tamed: false,
                    });
                }
                if m.rand.next_int_n(35) == 0 {
                    cx.out.states.push((m.id, 12));
                }
            }
            Vil::FollowGolem {
                golem,
                take_tick,
                took,
            } => {
                let Some(g) = golem.and_then(|id| other(cx, id)).copied() else { return };
                let v = cx.view(Target::Mob(g.id)).unwrap();
                m.look_at_entity(&v, 30.0, 30.0);
                if g.hold_rose == *take_tick {
                    m.try_move_to_entity(cx.w, &v, 0.5);
                    *took = true;
                }
                if *took && m.dist2(g.pos) < 4.0 {
                    cx.out.pokes.push((g.id, Poke::DropRose));
                    m.clear_path();
                }
            }
            Vil::Play { target, speed, time } => {
                *time -= 1;
                if let Some(t) = *target {
                    if let Some(v) = cx.view(Target::Mob(t)) {
                        if m.dist2_to(&v) > 4.0 {
                            m.try_move_to_entity(cx.w, &v, *speed);
                        }
                    }
                } else if m.no_path() {
                    let Some(p) = m.random_target(cx.w, 16, 3, None) else { return };
                    m.try_move_to_xyz(cx.w, p[0], p[1], p[2], *speed);
                }
            }
            _ => {}
        }
    }
}

/// `EntityAIVillagerMate.checkSufficientDoorsPresentForNewVillager`
fn enough_doors(village: Option<u32>, cx: &Cx) -> bool {
    let Some(v) = village.and_then(|id| cx.w.villages.get(id)) else { return false };
    if !v.is_mating_season() {
        return false;
    }
    let n = (v.doors.len() as f64 * 0.35) as i32;
    v.num_villagers < n
}

/// `EntityAITarget.isSuitableTarget(target, false)` for the golem's
/// `EntityAIDefendVillage` (`nearbyOnly`), with
/// `EntityIronGolem.canAttackClass`.
fn defend_suitable(
    m: &mut Mob,
    t: Option<Target>,
    status: &mut i32,
    delay: &mut i32,
    cx: &mut Cx,
) -> bool {
    let Some(t) = t else { return false };
    match t {
        Target::Player if m.player_made => return false,
        Target::Mob(id) => {
            if other(cx, id).is_some_and(|o| matches!(o.kind, Kind::Creeper | Kind::Ghast)) {
                return false;
            }
        }
        _ => {}
    }
    if !is_suitable_target(m, Some(t), false, cx) {
        return false;
    }
    *delay -= 1;
    if *delay <= 0 {
        *status = 0;
    }
    if *status == 0 {
        let v = cx.view(t).unwrap();
        *status = if can_easily_reach(m, &v, delay, cx) { 1 } else { 2 };
    }
    *status != 2
}

/// The village part of `updateAITick` for villagers and iron golems: every
/// 70 to 119 ticks the nearest village becomes the mob's home.
pub(super) fn village_tick(m: &mut Mob, cx: &mut Cx) {
    m.village_timer -= 1;
    if m.village_timer > 0 {
        return;
    }
    let p = block_pos(m.pos);
    if m.kind == Kind::Villager {
        cx.w.villages.add_villager_position(p[0], p[1], p[2]);
    }
    m.village_timer = 70 + m.rand.next_int_n(50);
    m.village = cx.w.villages.find_nearest(p[0], p[1], p[2], 32);
    match m.village.and_then(|id| cx.w.villages.get_mut(id)) {
        None => {
            // detachHome
            m.home_dist = -1.0;
        }
        Some(v) => {
            m.home = Some(v.center);
            m.home_dist = (v.radius() as f32 * 0.6) as i32 as f32;
            if m.kind == Kind::Villager && m.looking_for_home {
                m.looking_for_home = false;
                v.set_default_reputation(5);
            }
        }
    }
}

/// The villager tasks of the constructor, at their priorities.
pub(super) fn villager_tasks(t: &mut Tasks) {
    t.add(
        2,
        Ai::Vil(Vil::MoveIndoors {
            door: None,
            inside: [-1, -1],
        }),
    );
    t.add(3, Ai::Vil(Vil::RestrictOpenDoor { door: None }));
    t.add(
        4,
        Ai::Vil(Vil::OpenDoor {
            pos: [0; 3],
            stopped: false,
            start: [0.0; 2],
            close: true,
            temp: 0,
        }),
    );
    t.add(
        5,
        Ai::MoveTowardsRestriction {
            speed: 0.6,
            pos: [0.0; 3],
        },
    );
    t.add(
        6,
        Ai::Vil(Vil::VillagerMate {
            mate: None,
            timeout: 0,
            village: None,
        }),
    );
    t.add(
        7,
        Ai::Vil(Vil::FollowGolem {
            golem: None,
            take_tick: 0,
            took: false,
        }),
    );
    t.add(
        8,
        Ai::Vil(Vil::Play {
            target: None,
            speed: 0.32,
            time: 0,
        }),
    );
}

pub(super) fn move_through_village(speed: f64, nocturnal: bool) -> Ai {
    Ai::Vil(Vil::MoveThroughVillage {
        speed,
        path: None,
        door: None,
        nocturnal,
        list: Vec::new(),
    })
}

pub(super) fn defend_village() -> Ai {
    Ai::Vil(Vil::DefendVillage {
        found: None,
        st: TargetState::default(),
        search_status: 0,
        search_delay: 0,
    })
}
