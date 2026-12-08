//! Geometry for things that are not part of the chunk meshes: dropped items
//! (`RenderItem.doRender`), the block-breaking overlay
//! (`RenderGlobal.drawBlockDamageTexture`) and the first-person hand
//! (`ItemRenderer.renderItemInFirstPerson`).

use super::atlas::Atlas;
use super::mesher::Vertex;
use super::{mul, rot_x, rot_y, rot_z, transform, translate, Mat4};
use crate::block::{self, Shape};
use crate::item::Stack;
use crate::java::JavaRandom;

/// `Render.renderEntityOnFire`: layers of `fire_layer_0` / `fire_layer_1`
/// facing the camera, `width * 1.4` across, stacked 0.45 apart (in the
/// scaled space) up the entity's height, each narrower and nearer.
/// `rel` is the render position, `y_off` is `posY - boundingBox.minY`,
/// `view_yaw` is `RenderManager.playerViewY`.
#[allow(clippy::too_many_arguments)]
pub fn on_fire(
    out: &mut Vec<Vertex>,
    atlas: &Atlas,
    rel: [f32; 3],
    width: f32,
    height: f32,
    y_off: f32,
    view_yaw: f32,
    light: [u8; 4],
) {
    let t0 = atlas.named("fire_layer_0");
    let t1 = atlas.named("fire_layer_1");
    let s = width * 1.4;
    let mut m = translate(rel[0], rel[1], rel[2]);
    m = mul(&m, &scale(s, s, s));
    let mut half = 0.5f32;
    let mut h = height / s;
    let mut v16 = y_off;
    m = mul(&m, &rot_y(-view_yaw));
    m = mul(&m, &translate(0.0, 0.0, -0.3 + (h as i32) as f32 * 0.02));
    let mut z = 0.0f32;
    let mut i = 0;
    let c = [255u8; 4];
    while h > 0.0 {
        let t = if i % 2 == 0 { t0 } else { t1 };
        let (mut u0, v0, mut u1, v1) = (t[0], t[1], t[2], t[3]);
        if i / 2 % 2 == 0 {
            std::mem::swap(&mut u0, &mut u1);
        }
        let p = [
            ([half, -v16, z], [u1, v1]),
            ([-half, -v16, z], [u0, v1]),
            ([-half, 1.4 - v16, z], [u0, v0]),
            ([half, 1.4 - v16, z], [u1, v0]),
        ];
        let vs: Vec<Vertex> = p
            .iter()
            .map(|(q, uv)| {
                let r = transform(&m, [q[0], q[1], q[2], 1.0]);
                Vertex {
                    pos: [r[0], r[1], r[2]],
                    uv: *uv,
                    color: c,
                    light,
                }
            })
            .collect();
        out.extend_from_slice(&vs);
        out.extend_from_slice(&[vs[3], vs[2], vs[1], vs[0]]);
        h -= 0.45;
        v16 -= 0.45;
        half *= 0.9;
        z += 0.03;
        i += 1;
    }
}

pub fn scale(x: f32, y: f32, z: f32) -> Mat4 {
    let mut m = super::IDENTITY;
    m[0] = x;
    m[5] = y;
    m[10] = z;
    m
}

#[inline]
fn light_bytes(sky: i32, blk: i32) -> [u8; 4] {
    [(blk << 4) as u8, (sky << 4) as u8, 0, 0]
}

/// Corners and tile UVs of a unit cube's faces, in `RenderBlocks` order.
const FACES: [(usize, [[f32; 3]; 4], [[f32; 2]; 4], f32); 6] = [
    (
        0,
        [
            [0.0, 0.0, 1.0],
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [1.0, 0.0, 1.0],
        ],
        [[0.0, 1.0], [0.0, 0.0], [1.0, 0.0], [1.0, 1.0]],
        0.5,
    ),
    (
        1,
        [
            [1.0, 1.0, 1.0],
            [1.0, 1.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.0, 1.0, 1.0],
        ],
        [[1.0, 1.0], [1.0, 0.0], [0.0, 0.0], [0.0, 1.0]],
        1.0,
    ),
    (
        2,
        [
            [0.0, 1.0, 0.0],
            [1.0, 1.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, 0.0, 0.0],
        ],
        [[1.0, 0.0], [0.0, 0.0], [0.0, 1.0], [1.0, 1.0]],
        0.8,
    ),
    (
        3,
        [
            [0.0, 1.0, 1.0],
            [0.0, 0.0, 1.0],
            [1.0, 0.0, 1.0],
            [1.0, 1.0, 1.0],
        ],
        [[0.0, 0.0], [0.0, 1.0], [1.0, 1.0], [1.0, 0.0]],
        0.8,
    ),
    (
        4,
        [
            [0.0, 1.0, 1.0],
            [0.0, 1.0, 0.0],
            [0.0, 0.0, 0.0],
            [0.0, 0.0, 1.0],
        ],
        [[1.0, 0.0], [0.0, 0.0], [0.0, 1.0], [1.0, 1.0]],
        0.6,
    ),
    (
        5,
        [
            [1.0, 0.0, 1.0],
            [1.0, 0.0, 0.0],
            [1.0, 1.0, 0.0],
            [1.0, 1.0, 1.0],
        ],
        [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]],
        0.6,
    ),
];

fn tint_for(id: u8, meta: i32, face: usize) -> [f32; 3] {
    let c = match id {
        block::GRASS if face == 1 => 0x7CBD6B,
        block::LEAVES if meta & 3 == 1 => 6396257,
        block::LEAVES if meta & 3 == 2 => 8431445,
        block::LEAVES | block::LEAVES2 | block::VINE | block::WATERLILY => 0x48B518,
        block::TALLGRASS if meta != 0 => 0x7CBD6B,
        _ => 0xFFFFFF,
    };
    [
        (c >> 16 & 255) as f32 / 255.0,
        (c >> 8 & 255) as f32 / 255.0,
        (c & 255) as f32 / 255.0,
    ]
}

/// A unit cube (`0..1`) of block `id`, transformed by `m`.
fn block_cube(
    out: &mut Vec<Vertex>,
    atlas: &Atlas,
    id: u8,
    meta: i32,
    m: &Mat4,
    light: [u8; 4],
    height: f32,
) {
    block_cube_tinted(out, atlas, id, meta, m, light, height, 1.0);
}

#[allow(clippy::too_many_arguments)]
fn block_cube_tinted(
    out: &mut Vec<Vertex>,
    atlas: &Atlas,
    id: u8,
    meta: i32,
    m: &Mat4,
    light: [u8; 4],
    height: f32,
    brightness: f32,
) {
    for (face, corners, uvs, shade) in FACES {
        let shade = item_shade(m, SIDE_NORMALS[face], shade) * brightness;
        let Some(t) = atlas.tile(id, meta as u8, face) else {
            continue;
        };
        let tint = tint_for(id, meta, face);
        let c = [
            (tint[0] * shade * 255.0) as u8,
            (tint[1] * shade * 255.0) as u8,
            (tint[2] * shade * 255.0) as u8,
            255,
        ];
        for k in 0..4 {
            let p = corners[k];
            let o = transform(m, [p[0], p[1] * height, p[2], 1.0]);
            let mut uv = uvs[k];
            if face >= 2 && height < 1.0 {
                uv[1] = 1.0 - (1.0 - uv[1]) * height;
            }
            out.push(Vertex {
                pos: [o[0], o[1], o[2]],
                uv: [t[0] + (t[2] - t[0]) * uv[0], t[1] + (t[3] - t[1]) * uv[1]],
                color: c,
                light,
            });
        }
    }
}

thread_local! {
    /// Glint layers made while building a vertex list, and the clock
    /// (`Minecraft.getSystemTime`) they scroll by.
    static GLINT: std::cell::RefCell<Vec<Vertex>> = const { std::cell::RefCell::new(Vec::new()) };
    static GLINT_MS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

thread_local! {
    /// `RenderHelper.enableStandardItemLighting`'s two light directions,
    /// in the space the item is drawn in, while one is lit by them (the
    /// first-person item); `None` keeps the fixed face shades.
    static ITEM_LIGHTS: std::cell::Cell<Option<[[f32; 3]; 2]>> = const { std::cell::Cell::new(None) };
}

/// The normal of each side (0 down .. 5 east).
const SIDE_NORMALS: [[f32; 3]; 6] = [
    [0.0, -1.0, 0.0],
    [0.0, 1.0, 0.0],
    [0.0, 0.0, -1.0],
    [0.0, 0.0, 1.0],
    [-1.0, 0.0, 0.0],
    [1.0, 0.0, 0.0],
];

/// The brightness of a face with normal `n` under `m`: the standard item
/// lighting (0.4 ambient, 0.6 diffuse from each light) when it is on, else
/// the fixed shade. Unclamped: GL clamps each channel of the lit colour,
/// so a tinted face (the grass top) can take more than 1.
fn item_shade(m: &Mat4, n: [f32; 3], fixed: f32) -> f32 {
    match ITEM_LIGHTS.with(|c| c.get()) {
        None => fixed,
        Some(l) => {
            let t = transform(m, [n[0], n[1], n[2], 0.0]);
            let len = (t[0] * t[0] + t[1] * t[1] + t[2] * t[2]).sqrt().max(1e-6);
            let t = [t[0] / len, t[1] / len, t[2] / len];
            let d = |v: [f32; 3]| (t[0] * v[0] + t[1] * v[1] + t[2] * v[2]).max(0.0);
            (0.4 + 0.6 * (d(l[0]) + d(l[1])))
        }
    }
}

thread_local! {
    /// Quads drawn added to the scene (`glBlendFunc(GL_ONE, GL_ONE)`),
    /// made while building the entities.
    static ADDITIVE: std::cell::RefCell<Vec<Vertex>> = const { std::cell::RefCell::new(Vec::new()) };
}

pub fn push_additive(v: &[Vertex]) {
    ADDITIVE.with(|a| a.borrow_mut().extend_from_slice(v));
}

/// The quads `v` (UVs inside atlas tile `rect`) with the texture matrix
/// translated by `off` under GL_REPEAT, as `RenderCreeper` and
/// `RenderWither` scroll their armour: `ext` is the texture's share of its
/// square atlas cell (64x32 is `[1, 0.5]`). Each quad is cut where its
/// shifted coordinates cross a whole texture, and each piece takes its own
/// wrap, so the sampling stays inside the tile.
pub fn scroll_wrapped(v: &[Vertex], rect: [f32; 4], ext: [f32; 2], off: [f32; 2]) -> Vec<Vertex> {
    let (rw, rh) = (rect[2] - rect[0], rect[3] - rect[1]);
    let st = |p: &Vertex| {
        [
            (p.uv[0] - rect[0]) / rw / ext[0] + off[0],
            (p.uv[1] - rect[1]) / rh / ext[1] + off[1],
        ]
    };
    let mut out = Vec::with_capacity(v.len());
    for q in v.chunks_exact(4) {
        let c = [st(&q[0]), st(&q[1]), st(&q[2]), st(&q[3])];
        // the parameters (a along corner 0 to 1, b along 0 to 3) where a
        // coordinate crosses a whole number
        let cuts = |e: usize| {
            let mut k = vec![0.0f32, 1.0];
            for d in 0..2 {
                let (x0, x1) = (c[0][d], c[e][d]);
                if (x1 - x0).abs() > 1e-6 {
                    let (lo, hi) = (x0.min(x1), x0.max(x1));
                    let mut n = lo.floor() + 1.0;
                    while n < hi {
                        k.push((n - x0) / (x1 - x0));
                        n += 1.0;
                    }
                }
            }
            k.sort_by(f32::total_cmp);
            k.dedup_by(|x, y| (*x - *y).abs() < 1e-6);
            k
        };
        let (ka, kb) = (cuts(1), cuts(3));
        let bil = |a: f32, b: f32, f: &dyn Fn(usize) -> f32| {
            (1.0 - a) * (1.0 - b) * f(0) + a * (1.0 - b) * f(1) + a * b * f(2) + (1.0 - a) * b * f(3)
        };
        for i in 0..ka.len() - 1 {
            for j in 0..kb.len() - 1 {
                let (am, bm) = ((ka[i] + ka[i + 1]) * 0.5, (kb[j] + kb[j + 1]) * 0.5);
                let wrap = [
                    bil(am, bm, &|n| c[n][0]).floor(),
                    bil(am, bm, &|n| c[n][1]).floor(),
                ];
                for (a, b) in [(ka[i], kb[j]), (ka[i + 1], kb[j]), (ka[i + 1], kb[j + 1]), (ka[i], kb[j + 1])] {
                    let s = (bil(a, b, &|n| c[n][0]) - wrap[0]).clamp(0.0, 1.0);
                    let t = (bil(a, b, &|n| c[n][1]) - wrap[1]).clamp(0.0, 1.0);
                    out.push(Vertex {
                        pos: [
                            bil(a, b, &|n| q[n].pos[0]),
                            bil(a, b, &|n| q[n].pos[1]),
                            bil(a, b, &|n| q[n].pos[2]),
                        ],
                        uv: [rect[0] + s * ext[0] * rw, rect[1] + t * ext[1] * rh],
                        color: q[0].color,
                        light: q[0].light,
                    });
                }
            }
        }
    }
    out
}

pub fn take_additive() -> Vec<Vertex> {
    ADDITIVE.with(|a| std::mem::take(&mut *a.borrow_mut()))
}

/// Sets the clock the glint scrolls by.
pub fn set_glint_time(ms: u64) {
    GLINT_MS.with(|c| c.set(ms));
}

/// The glint layers made since the last call.
pub fn take_glint() -> Vec<Vertex> {
    GLINT.with(|g| std::mem::take(&mut *g.borrow_mut()))
}

/// The two glint passes of `ItemRenderer.renderItem` / `RenderItem` over
/// the sprite quads `v` (atlas UVs in `t`): the colour (0.38, 0.19, 0.61),
/// `renderItemIn2D(0, 0, 1, 1)` UVs under the texture matrix
/// scale(0.125) translate(time) rotate(-50, then 10).
fn push_glint(v: &[Vertex], t: [f32; 4]) {
    let ms = GLINT_MS.with(|c| c.get());
    let layers = [
        ((ms % 3000) as f32 / 3000.0 * 8.0, -50.0f32),
        (-((ms % 4873) as f32 / 4873.0 * 8.0), 10.0f32),
    ];
    let k = 0.76f32;
    let c = [
        (0.5 * k * 255.0) as u8,
        (0.25 * k * 255.0) as u8,
        (0.8 * k * 255.0) as u8,
        255,
    ];
    GLINT.with(|g| {
        let mut g = g.borrow_mut();
        for (shift, deg) in layers {
            let (s, co) = deg.to_radians().sin_cos();
            for p in v {
                let lu = 1.0 - (p.uv[0] - t[0]) / (t[2] - t[0]);
                let lv = (p.uv[1] - t[1]) / (t[3] - t[1]);
                let x = lu * co - lv * s + shift;
                let y = lu * s + lv * co;
                g.push(Vertex {
                    pos: p.pos,
                    uv: [x * 0.125, y * 0.125],
                    color: c,
                    light: p.light,
                });
            }
        }
    });
}

/// The glint layers of `RendererLivingEntity`'s armour pass 15 over the
/// armour quads `v` (UVs in atlas tile `t`, a 64x32 texture): two passes
/// of `enchanted_item_glint` in its own repeating coordinates, the texture
/// matrix scaled by a third, turned 30 and -30 degrees and moved by
/// `age * (0.001 + pass * 0.003) * 20`, in `0.5, 0.25, 0.8` times 0.76.
pub fn armor_glint_vertices(v: &[Vertex], t: [f32; 4], age: f32) -> Vec<Vertex> {
    let k = 0.76f32;
    let c = [
        (0.5 * k * 255.0) as u8,
        (0.25 * k * 255.0) as u8,
        (0.8 * k * 255.0) as u8,
        255,
    ];
    let mut g = Vec::with_capacity(v.len() * 2);
    for pass in 0..2 {
        let shift = age * (0.001 + pass as f32 * 0.003) * 20.0;
        let (s, co) = (30.0f32 - pass as f32 * 60.0).to_radians().sin_cos();
        let third = 0.333_333_34f32;
        for p in v {
            let lu = (p.uv[0] - t[0]) / (t[2] - t[0]);
            // the texture is the top half of its square cell
            let lv = (p.uv[1] - t[1]) / (t[3] - t[1]) * 2.0 + shift;
            g.push(Vertex {
                pos: p.pos,
                uv: [(lu * co - lv * s) * third, (lu * s + lv * co) * third],
                color: c,
                light: p.light,
            });
        }
    }
    g
}

/// `armor_glint_vertices` drawn with the world's glint (`GL_EQUAL` depth).
pub fn push_armor_glint(v: &[Vertex], t: [f32; 4], age: f32) {
    let g = armor_glint_vertices(v, t, age);
    GLINT.with(|gl| gl.borrow_mut().extend_from_slice(&g));
}

/// The light of an item's 2D sprite: a third byte of 255 has the shader
/// sample mip level 0, as `TextureMap(1, "textures/items")` keeps no mipmaps
/// (only the blocks atlas takes `mipmapLevels`). Seen nearly side-on, the
/// extruded edges would otherwise take a coarse level whose averaged alpha
/// lets a transparent row show beside an opaque one.
fn sprite_light(l: [u8; 4], s: &Stack) -> [u8; 4] {
    if s.block().is_some() {
        l
    } else {
        [l[0], l[1], 255, l[3]]
    }
}

/// `ItemRenderer.renderItemIn2D` with the glint over it when `glint`.
fn extruded_glint(
    out: &mut Vec<Vertex>,
    t: [f32; 4],
    m: &Mat4,
    light: [u8; 4],
    tint: [f32; 3],
    thickness: f32,
    glint: bool,
) {
    let start = out.len();
    extruded(out, t, m, light, tint, thickness);
    if glint {
        push_glint(&out[start..], t);
    }
}

/// `ItemRenderer.renderItemIn2D`: a sprite extruded to `thickness`.
fn extruded(
    out: &mut Vec<Vertex>,
    t: [f32; 4],
    m: &Mat4,
    light: [u8; 4],
    tint: [f32; 3],
    thickness: f32,
) {
    let c = |s: f32| {
        [
            (tint[0] * s * 255.0) as u8,
            (tint[1] * s * 255.0) as u8,
            (tint[2] * s * 255.0) as u8,
            255,
        ]
    };
    let mut quad = |p: [[f32; 3]; 4], uv: [[f32; 2]; 4], (n, fixed): ([f32; 3], f32)| {
        let s = item_shade(m, n, fixed);
        for k in 0..4 {
            let o = transform(m, [p[k][0], p[k][1], p[k][2], 1.0]);
            out.push(Vertex {
                pos: [o[0], o[1], o[2]],
                uv: uv[k],
                color: c(s),
                light,
            });
        }
    };
    let (u0, v0, u1, v1) = (t[0], t[1], t[2], t[3]);
    // Front and back faces of the sprite.
    quad(
        [
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [1.0, 1.0, 0.0],
            [0.0, 1.0, 0.0],
        ],
        [[u1, v1], [u0, v1], [u0, v0], [u1, v0]],
        ([0.0, 0.0, 1.0], 1.0),
    );
    quad(
        [
            [0.0, 1.0, -thickness],
            [1.0, 1.0, -thickness],
            [1.0, 0.0, -thickness],
            [0.0, 0.0, -thickness],
        ],
        [[u1, v0], [u0, v0], [u0, v1], [u1, v1]],
        ([0.0, 0.0, -1.0], 0.8),
    );
    // One strip per texel column and row for the edges.
    let n = 16;
    for i in 0..n {
        let f = i as f32 / n as f32;
        let u = u1 + (u0 - u1) * f - (u1 - u0) / 32.0;
        quad(
            [
                [f, 0.0, -thickness],
                [f, 0.0, 0.0],
                [f, 1.0, 0.0],
                [f, 1.0, -thickness],
            ],
            [[u, v1], [u, v1], [u, v0], [u, v0]],
            ([-1.0, 0.0, 0.0], 0.6),
        );
        let f2 = (i + 1) as f32 / n as f32;
        quad(
            [
                [f2, 1.0, -thickness],
                [f2, 1.0, 0.0],
                [f2, 0.0, 0.0],
                [f2, 0.0, -thickness],
            ],
            [[u, v0], [u, v0], [u, v1], [u, v1]],
            ([1.0, 0.0, 0.0], 0.6),
        );
        let v = v1 + (v0 - v1) * f - (v1 - v0) / 32.0;
        quad(
            [
                [0.0, f2, 0.0],
                [1.0, f2, 0.0],
                [1.0, f2, -thickness],
                [0.0, f2, -thickness],
            ],
            [[u1, v], [u0, v], [u0, v], [u1, v]],
            ([0.0, 1.0, 0.0], 0.9),
        );
        quad(
            [
                [1.0, f, 0.0],
                [0.0, f, 0.0],
                [0.0, f, -thickness],
                [1.0, f, -thickness],
            ],
            [[u0, v], [u1, v], [u1, v], [u0, v]],
            ([0.0, -1.0, 0.0], 0.9),
        );
    }
}

/// `RenderBlocks.renderItemIn3d` of the block's render type.
fn is_3d(id: u8) -> bool {
    super::item_block::render_type(id).is_some()
}

/// `renderBlockAsItem` under `m` (chests excepted: `false`), each side
/// shaded as the standard item lighting roughly leaves it.
fn item_block(
    out: &mut Vec<Vertex>,
    atlas: &Atlas,
    id: u8,
    meta: i32,
    m: &Mat4,
    light: [u8; 4],
) -> bool {
    // TileEntityRendererChestHelper: the chest model
    if matches!(id, block::CHEST | block::TRAPPED_CHEST | block::ENDER_CHEST) {
        let name = if id == block::ENDER_CHEST {
            "chest/ender"
        } else {
            super::chest::texture(id == block::TRAPPED_CHEST, false, crate::gui::christmas())
        };
        if let Some(t) = atlas.mob_tex(name) {
            super::chest::item_model(out, t, m, light);
            return true;
        }
    }
    let Some((faces, pre)) = super::item_block::faces(atlas, id, meta) else {
        return false;
    };
    let mm = mul(m, &pre);
    for f in faces {
        let shade = item_shade(&mm, SIDE_NORMALS[f.side], [0.5f32, 1.0, 0.8, 0.8, 0.6, 0.6][f.side]);
        for mut v in f.v {
            let o = transform(&mm, [v.pos[0], v.pos[1], v.pos[2], 1.0]);
            v.pos = [o[0], o[1], o[2]];
            for c in 0..3 {
                v.color[c] = (v.color[c] as f32 * shade) as u8;
            }
            v.light = light;
            out.push(v);
        }
    }
    true
}

fn sprite_rect(atlas: &Atlas, s: &Stack) -> Option<[f32; 4]> {
    if let Some(b) = s.block() {
        if b == block::HOPPER {
            // BlockHopper.getItemIconName
            return Some(atlas.named("hopper"));
        }
        let face = block::item_icon_face(b);
        return atlas.tile(b, s.meta as u8, face);
    }
    let meta = if crate::item::tool(s.id).is_some() {
        0
    } else {
        s.meta
    };
    atlas
        .items
        .get(&(s.id, meta))
        .map(|&t| atlas.rects[t as usize])
}

/// One dropped item, relative to the camera. `light` is `(sky, block)` at
/// the item, already combined with the sky darkening by the shader.
#[allow(clippy::too_many_arguments)]
/// `RenderFireball`: the fire charge sprite facing the camera.
pub fn billboard(
    out: &mut Vec<Vertex>,
    rect: [f32; 4],
    c: [f32; 3],
    size: f32,
    yaw: f32,
    pitch: f32,
) {
    let mut m = translate(c[0], c[1], c[2]);
    m = mul(&m, &rot_y(180.0 - yaw));
    m = mul(&m, &rot_x(-pitch));
    m = mul(&m, &scale(size, size, size));
    let p = |x: f32, y: f32| transform(&m, [x, y, 0.0, 1.0]);
    let (u0, v0, u1, v1) = (rect[0], rect[1], rect[2], rect[3]);
    let l = [240u8, 240, 0, 0];
    let c4 = [255u8; 4];
    let q = [
        (p(-0.5, -0.25), [u0, v1]),
        (p(0.5, -0.25), [u1, v1]),
        (p(0.5, 0.75), [u1, v0]),
        (p(-0.5, 0.75), [u0, v0]),
    ];
    let vs: Vec<Vertex> = q
        .iter()
        .map(|(o, uv)| Vertex {
            pos: [o[0], o[1], o[2]],
            uv: *uv,
            color: c4,
            light: l,
        })
        .collect();
    out.extend_from_slice(&vs);
    out.extend_from_slice(&[vs[3], vs[2], vs[1], vs[0]]);
}

/// `RenderFish`: cell (1, 2) of `particles.png`, half a block wide,
/// centred on the hook and facing the camera.
pub fn fish_bobber(
    out: &mut Vec<Vertex>,
    rect: [f32; 4],
    c: [f32; 3],
    yaw: f32,
    pitch: f32,
    light: (i32, i32),
) {
    let mut m = translate(c[0], c[1], c[2]);
    m = mul(&m, &scale(0.5, 0.5, 0.5));
    m = mul(&m, &rot_y(180.0 - yaw));
    m = mul(&m, &rot_x(-pitch));
    let p = |x: f32, y: f32| transform(&m, [x, y, 0.0, 1.0]);
    let (u0, v0, u1, v1) = (rect[0], rect[1], rect[2], rect[3]);
    let l = light_bytes(light.0, light.1);
    let q = [
        (p(-0.5, -0.5), [u0, v1]),
        (p(0.5, -0.5), [u1, v1]),
        (p(0.5, 0.5), [u1, v0]),
        (p(-0.5, 0.5), [u0, v0]),
    ];
    for (o, uv) in q {
        out.push(Vertex {
            pos: [o[0], o[1], o[2]],
            uv,
            color: [255; 4],
            light: l,
        });
    }
}

/// `RenderSnowball.func_77026_a`: an item icon facing the camera, lit by
/// the entity's brightness and tinted.
#[allow(clippy::too_many_arguments)]
pub fn billboard_lit(
    out: &mut Vec<Vertex>,
    rect: [f32; 4],
    c: [f32; 3],
    size: f32,
    yaw: f32,
    pitch: f32,
    light: (i32, i32),
    tint: [f32; 3],
) {
    let start = out.len();
    billboard(out, rect, c, size, yaw, pitch);
    let l = light_bytes(light.0, light.1);
    let col = [
        (tint[0] * 255.0) as u8,
        (tint[1] * 255.0) as u8,
        (tint[2] * 255.0) as u8,
        255,
    ];
    for v in &mut out[start..] {
        v.light = l;
        v.color = col;
    }
}

/// A unit block (`RenderBlocks.renderBlockAsItem`) transformed by `m`.
pub fn block_model(
    out: &mut Vec<Vertex>,
    atlas: &Atlas,
    id: u8,
    meta: u8,
    m: &Mat4,
    light: [u8; 4],
) {
    if block::info(id).shape == Shape::Cross {
        crossed_as_item(out, atlas, id, meta, m, light);
        return;
    }
    block_cube(out, atlas, id, meta as i32, m, light, 1.0);
}

/// `renderBlockAsItem` of a render type 1 block (flowers, saplings):
/// `drawCrossedSquares` at (-0.5, -0.5, -0.5), one normal (0, -1, 0) for
/// all of it under the world's `enableStandardItemLighting`; entities draw
/// with culling off, so both sides show.
fn crossed_as_item(out: &mut Vec<Vertex>, atlas: &Atlas, id: u8, meta: u8, m: &Mat4, light: [u8; 4]) {
    let Some(t) = atlas.tile(id, meta, 0) else { return };
    const L0: [f32; 3] = [0.16169041, 0.80845207, -0.56591643];
    const L1: [f32; 3] = [-0.16169041, 0.80845207, 0.56591643];
    let n = transform(m, [0.0, -1.0, 0.0, 0.0]);
    let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-6);
    let n = [n[0] / len, n[1] / len, n[2] / len];
    let d = |l: [f32; 3]| (n[0] * l[0] + n[1] * l[1] + n[2] * l[2]).max(0.0);
    let shade = (0.4 + 0.6 * (d(L0) + d(L1))).min(1.0);
    let c = (shade * 255.0) as u8;
    let (a, b) = (0.5 - 0.45, 0.5 + 0.45);
    let (x0, x1, z0, z1, y0, y1) = (a - 0.5, b - 0.5, a - 0.5, b - 0.5, -0.5f32, 0.5f32);
    let (u0, v0, u1, v1) = (t[0], t[1], t[2], t[3]);
    let quads: [[([f32; 3], [f32; 2]); 4]; 4] = [
        [([x0, y1, z0], [u0, v0]), ([x0, y0, z0], [u0, v1]), ([x1, y0, z1], [u1, v1]), ([x1, y1, z1], [u1, v0])],
        [([x1, y1, z1], [u0, v0]), ([x1, y0, z1], [u0, v1]), ([x0, y0, z0], [u1, v1]), ([x0, y1, z0], [u1, v0])],
        [([x0, y1, z1], [u0, v0]), ([x0, y0, z1], [u0, v1]), ([x1, y0, z0], [u1, v1]), ([x1, y1, z0], [u1, v0])],
        [([x1, y1, z0], [u0, v0]), ([x1, y0, z0], [u0, v1]), ([x0, y0, z1], [u1, v1]), ([x0, y1, z1], [u1, v0])],
    ];
    for q in quads {
        let vs: Vec<Vertex> = q
            .iter()
            .map(|(p, uv)| {
                let o = transform(m, [p[0], p[1], p[2], 1.0]);
                Vertex {
                    pos: [o[0], o[1], o[2]],
                    uv: *uv,
                    color: [c, c, c, 255],
                    light,
                }
            })
            .collect();
        out.extend_from_slice(&vs);
        out.extend_from_slice(&[vs[3], vs[2], vs[1], vs[0]]);
    }
}

/// `RenderBlocks.renderBlockAsItem(block, meta, brightness)`: a unit block
/// with its colour scaled by `brightness`.
pub fn block_model_lit(
    out: &mut Vec<Vertex>,
    atlas: &Atlas,
    id: u8,
    meta: u8,
    m: &Mat4,
    light: [u8; 4],
    brightness: f32,
) {
    block_cube_tinted(out, atlas, id, meta as i32, m, light, 1.0, brightness);
}

/// `RenderTNTPrimed.doRender`: the block swells in its last ten ticks and
/// flashes white every five.
pub fn primed_tnt(
    out: &mut Vec<Vertex>,
    atlas: &Atlas,
    centre: [f32; 3],
    fuse: i32,
    partial: f32,
    light: (i32, i32),
) {
    let l = light_bytes(light.0, light.1);
    primed_tnt_in(out, atlas, &translate(centre[0], centre[1], centre[2]), fuse, partial, l);
}

/// `RenderTNTPrimed.doRender` under the given transform (the centre at its
/// origin): also the little one in a spawner's cage.
pub fn primed_tnt_in(out: &mut Vec<Vertex>, atlas: &Atlas, base: &Mat4, fuse: i32, partial: f32, l: [u8; 4]) {
    let left = fuse as f32 - partial + 1.0;
    let mut m = *base;
    if left < 10.0 {
        let mut f = (1.0 - left / 10.0).clamp(0.0, 1.0);
        f *= f;
        f *= f;
        let s = 1.0 + f * 0.3;
        m = mul(&m, &scale(s, s, s));
    }
    m = mul(&m, &translate(-0.5, -0.5, -0.5));
    let start = out.len();
    block_cube(out, atlas, block::TNT, 0, &m, l, 1.0);
    if fuse / 5 % 2 == 0 {
        // RenderTNTPrimed: the block again without texture or lighting,
        // blended (SRC_ALPHA, DST_ALPHA). renderBlockAsItem sets the colour
        // itself with alpha 1 (useInventoryTint), so the 0.8 alpha computed
        // for it never applies and white is added to what is there: every
        // other five ticks the block is plain white.
        let w = atlas.named("white");
        let uv = [(w[0] + w[2]) * 0.5, (w[1] + w[3]) * 0.5];
        for v in &mut out[start..] {
            v.color = [255; 4];
            v.uv = uv;
            v.light = [240, 240, 0, 0];
        }
    }
}

/// `RenderFallingBlock.doRender` under the given transform: the block
/// centred on its origin.
pub fn falling_block_in(out: &mut Vec<Vertex>, atlas: &Atlas, base: &Mat4, id: u8, meta: u8, l: [u8; 4]) {
    let m = mul(base, &translate(-0.5, -0.5, -0.5));
    block_cube(out, atlas, id, meta as i32, &m, l, 1.0);
}

pub fn item_entity(
    out: &mut Vec<Vertex>,
    atlas: &Atlas,
    s: &Stack,
    pos: [f32; 3],
    age: f32,
    hover: f32,
    view_yaw: f32,
    light: (i32, i32),
) {
    let l = light_bytes(light.0, light.1);
    let bob = ((age / 10.0 + hover).sin() * 0.1 + 0.1) as f32;
    let spin = ((age / 20.0 + hover) * (180.0 / std::f32::consts::PI)) as f32;
    // RenderItem.doRender
    let copies = if s.count > 40 {
        5
    } else if s.count > 20 {
        4
    } else if s.count > 5 {
        3
    } else if s.count > 1 {
        2
    } else {
        1
    };
    let mut r = JavaRandom::new(187);
    let base = mul(&translate(pos[0], pos[1] + bob, pos[2]), &rot_y(spin));
    match s.block().filter(|&b| is_3d(b)) {
        Some(b) => {
            let h = if block::info(b).shape == Shape::Slab {
                0.5
            } else {
                1.0
            };
            for i in 0..copies {
                let mut m = base;
                if i > 0 {
                    let dx = (r.next_float() * 2.0 - 1.0) * 0.2 / 0.25;
                    let dy = (r.next_float() * 2.0 - 1.0) * 0.2 / 0.25;
                    let dz = (r.next_float() * 2.0 - 1.0) * 0.2 / 0.25;
                    m = mul(&m, &scale(0.25, 0.25, 0.25));
                    m = mul(&m, &translate(dx, dy, dz));
                } else {
                    m = mul(&m, &scale(0.25, 0.25, 0.25));
                }
                if !item_block(out, atlas, b, s.meta, &m, l) {
                    m = mul(&m, &translate(-0.5, -0.5, -0.5));
                    block_cube(out, atlas, b, s.meta, &m, l, h);
                }
            }
        }
        None => {
            let passes: Vec<([f32; 4], [f32; 3])> = if s.block().is_some() {
                match sprite_rect(atlas, s) {
                    Some(t) => vec![(t, s.block().map_or([1.0; 3], |b| tint_for(b, s.meta, 0)))],
                    None => return,
                }
            } else {
                atlas.stack_passes(&s)
            };
            // renderDroppedItem, each render pass with the random reseeded
            let fancy = crate::render::mesher::rb::fancy();
            let outer = mul(
                &translate(pos[0], pos[1] + bob, pos[2]),
                &scale(0.5, 0.5, 0.5),
            );
            for (pass, (t, tint)) in passes.into_iter().enumerate() {
                let mut r = JavaRandom::new(187);
                if fancy {
                    // a stack of extruded sprites spinning with the item
                    let layers = if s.count < 2 {
                        1
                    } else if s.count < 16 {
                        2
                    } else if s.count < 32 {
                        3
                    } else {
                        4
                    };
                    let step = 0.0625f32 + 0.021875;
                    let mut m = mul(&outer, &rot_y(spin));
                    m = mul(&m, &translate(-0.5, -0.25, -(step * layers as f32 / 2.0)));
                    for _ in 0..layers {
                        m = mul(&m, &translate(0.0, 0.0, step));
                        extruded_glint(out, t, &m, sprite_light(l, &s), tint, 0.0625, pass == 0 && s.has_effect());
                    }
                } else {
                    // fast graphics: flat sprites turned to the camera
                    for i in 0..copies {
                        let mut m = outer;
                        if i > 0 {
                            let dx = (r.next_float() * 2.0 - 1.0) * 0.3;
                            let dy = (r.next_float() * 2.0 - 1.0) * 0.3;
                            let dz = (r.next_float() * 2.0 - 1.0) * 0.3;
                            m = mul(&m, &translate(dx, dy, dz));
                        }
                        m = mul(&m, &rot_y(180.0 - view_yaw));
                        let c = [
                            (tint[0] * 255.0) as u8,
                            (tint[1] * 255.0) as u8,
                            (tint[2] * 255.0) as u8,
                            255,
                        ];
                        let (u0, v0, u1, v1) = (t[0], t[1], t[2], t[3]);
                        for (p, uv) in [
                            ([-0.5f32, -0.25, 0.0], [u0, v1]),
                            ([0.5, -0.25, 0.0], [u1, v1]),
                            ([0.5, 0.75, 0.0], [u1, v0]),
                            ([-0.5, 0.75, 0.0], [u0, v0]),
                        ] {
                            let o = transform(&m, [p[0], p[1], p[2], 1.0]);
                            out.push(Vertex {
                                pos: [o[0], o[1], o[2]],
                                uv,
                                color: c,
                                light: l,
                            });
                        }
                    }
                }
            }
        }
    }
}

/// `drawBlockDamageTexture`: the crack texture on every face of the block,
/// pushed out a little so it wins the depth test.
pub fn crack(out: &mut Vec<Vertex>, atlas: &Atlas, stage: usize, rel: [f32; 3], bounds: [f32; 6]) {
    let t = atlas.rects[atlas.destroy[stage.min(9)] as usize];
    let e = 0.002f32;
    let b = [
        bounds[0] - e,
        bounds[1] - e,
        bounds[2] - e,
        bounds[3] + e,
        bounds[4] + e,
        bounds[5] + e,
    ];
    for (_, corners, uvs, _) in FACES {
        for k in 0..4 {
            let p = corners[k];
            let q = [
                if p[0] > 0.5 { b[3] } else { b[0] },
                if p[1] > 0.5 { b[4] } else { b[1] },
                if p[2] > 0.5 { b[5] } else { b[2] },
            ];
            out.push(Vertex {
                pos: [rel[0] + q[0], rel[1] + q[1], rel[2] + q[2]],
                uv: [
                    t[0] + (t[2] - t[0]) * uvs[k][0],
                    t[1] + (t[3] - t[1]) * uvs[k][1],
                ],
                color: [255; 4],
                light: [240, 240, 0, 0],
            });
        }
    }
}

/// `ModelBox` for a 64x32 skin placed at `skin` in the atlas.
fn model_box(
    out: &mut Vec<Vertex>,
    m: &Mat4,
    skin: [f32; 4],
    tex: (f32, f32),
    o: [f32; 3],
    d: [f32; 3],
    light: [u8; 4],
    lights: Option<[[f32; 3]; 2]>,
) {
    let (u, v) = tex;
    // RenderHelper.enableStandardItemLighting: 0.4 ambient plus 0.6 from each
    // of two directional lights, by the face normal in the same space
    let lit = |n: [f32; 3], fixed: f32| match lights {
        None => fixed,
        Some(l) => {
            let t = transform(m, [n[0], n[1], n[2], 0.0]);
            let len = (t[0] * t[0] + t[1] * t[1] + t[2] * t[2]).sqrt().max(1e-6);
            let n = [t[0] / len, t[1] / len, t[2] / len];
            let d0 = (n[0] * l[0][0] + n[1] * l[0][1] + n[2] * l[0][2]).max(0.0);
            let d1 = (n[0] * l[1][0] + n[1] * l[1][1] + n[2] * l[1][2]).max(0.0);
            (0.4 + 0.6 * (d0 + d1)).min(1.0)
        }
    };
    let (w, h, dd) = (d[0], d[1], d[2]);
    let px = |x: f32, y: f32| {
        [
            skin[0] + (skin[2] - skin[0]) * x / 64.0,
            skin[1] + (skin[3] - skin[1]) * y / 64.0,
        ]
    };
    let (x0, y0, z0) = (o[0], o[1], o[2]);
    let (x1, y1, z1) = (x0 + w, y0 + h, z0 + dd);
    let s = 1.0 / 16.0;
    let mut quad = |p: [[f32; 3]; 4], uv: [[f32; 2]; 2], shade: f32| {
        let c = (shade * 255.0) as u8;
        let uvs = [
            [uv[1][0], uv[0][1]],
            [uv[0][0], uv[0][1]],
            [uv[0][0], uv[1][1]],
            [uv[1][0], uv[1][1]],
        ];
        for k in 0..4 {
            let q = transform(m, [p[k][0] * s, p[k][1] * s, p[k][2] * s, 1.0]);
            out.push(Vertex {
                pos: [q[0], q[1], q[2]],
                uv: uvs[k],
                color: [c, c, c, 255],
                light,
            });
        }
    };
    // Order as ModelBox.quadList: +X, -X, -Y, +Y, -Z, +Z.
    quad(
        [[x1, y0, z1], [x1, y0, z0], [x1, y1, z0], [x1, y1, z1]],
        [px(u + dd + w, v + dd), px(u + dd + w + dd, v + dd + h)],
        lit([1.0, 0.0, 0.0], 0.6),
    );
    quad(
        [[x0, y0, z0], [x0, y0, z1], [x0, y1, z1], [x0, y1, z0]],
        [px(u, v + dd), px(u + dd, v + dd + h)],
        lit([-1.0, 0.0, 0.0], 0.6),
    );
    quad(
        [[x1, y0, z1], [x0, y0, z1], [x0, y0, z0], [x1, y0, z0]],
        [px(u + dd, v), px(u + dd + w, v + dd)],
        lit([0.0, -1.0, 0.0], 1.0),
    );
    quad(
        [[x1, y1, z0], [x0, y1, z0], [x0, y1, z1], [x1, y1, z1]],
        [px(u + dd + w, v + dd), px(u + dd + w + w, v)],
        lit([0.0, 1.0, 0.0], 0.5),
    );
    quad(
        [[x1, y0, z0], [x0, y0, z0], [x0, y1, z0], [x1, y1, z0]],
        [px(u + dd, v + dd), px(u + dd + w, v + dd + h)],
        lit([0.0, 0.0, -1.0], 0.8),
    );
    quad(
        [[x0, y0, z1], [x1, y0, z1], [x1, y1, z1], [x0, y1, z1]],
        [
            px(u + dd + w + dd, v + dd),
            px(u + dd + w + dd + w, v + dd + h),
        ],
        lit([0.0, 0.0, 1.0], 0.8),
    );
}

/// A map to draw: its texture's rect, `map_background`, `map_icons` and
/// the markers.
pub struct MapDraw<'a> {
    pub tex: [f32; 4],
    pub background: [f32; 4],
    pub icons: [f32; 4],
    pub marks: &'a [crate::map::Mark],
}

/// A flat quad from (x0, y0) to (x1, y1) at depth z under `m`, seen from
/// both sides; `uv` (u0, v0, u1, v1) over `t`, v0 at y0.
fn flat(out: &mut Vec<Vertex>, m: &Mat4, r: [f32; 4], z: f32, t: [f32; 4], uv: [f32; 4], l: [u8; 4]) {
    let (x0, y0, x1, y1) = (r[0], r[1], r[2], r[3]);
    let u = |a: f32| t[0] + (t[2] - t[0]) * a;
    let v = |a: f32| t[1] + (t[3] - t[1]) * a;
    let pts = [
        ([x0, y1], [u(uv[0]), v(uv[3])]),
        ([x1, y1], [u(uv[2]), v(uv[3])]),
        ([x1, y0], [u(uv[2]), v(uv[1])]),
        ([x0, y0], [u(uv[0]), v(uv[1])]),
    ];
    for order in [[0usize, 1, 2, 3], [3, 2, 1, 0]] {
        for k in order {
            let (p, tc) = pts[k];
            let o = transform(m, [p[0], p[1], z, 1.0]);
            out.push(Vertex {
                pos: [o[0], o[1], o[2]],
                uv: tc,
                color: [255; 4],
                light: l,
            });
        }
    }
}

/// `MapItemRenderer.Instance.render`: the map's texture over 128 x 128
/// units, then the markers (only frames' in a frame).
pub fn map_quads(out: &mut Vec<Vertex>, m: &Mat4, d: &MapDraw, in_frame: bool, l: [u8; 4]) {
    flat(out, m, [0.0, 0.0, 128.0, 128.0], -0.01, d.tex, [0.0, 0.0, 1.0, 1.0], l);
    let mut n = 0;
    for mk in d.marks {
        if in_frame && mk.icon != 1 {
            continue;
        }
        let mut mm = mul(
            m,
            &translate(mk.x as f32 / 2.0 + 64.0, mk.z as f32 / 2.0 + 64.0, -0.02),
        );
        mm = mul(&mm, &rot_z(mk.rot as f32 * 360.0 / 16.0));
        mm = mul(&mm, &scale(4.0, 4.0, 3.0));
        mm = mul(&mm, &translate(-0.125, 0.125, 0.0));
        let i = mk.icon as f32;
        let (u0, v0) = ((i % 4.0) / 4.0, (i / 4.0).floor() / 4.0);
        // the corner (-1, 1) takes (u0, v0)
        flat(
            out,
            &mm,
            [-1.0, 1.0, 1.0, -1.0],
            n as f32 * 0.001,
            d.icons,
            [u0, v0, u0 + 0.25, v0 + 0.25],
            l,
        );
        n += 1;
    }
}

/// `RenderPlayer.renderFirstPersonArm` under `m`.
fn first_person_arm(out: &mut Vec<Vertex>, atlas: &Atlas, m: &Mat4, l: [u8; 4], lights: [[f32; 3]; 2]) {
    let mut m = mul(m, &translate(-5.0 / 16.0, 2.0 / 16.0, 0.0));
    m = mul(&m, &rot_z(0.1f32.to_degrees()));
    model_box(
        out,
        &m,
        atlas.rects[atlas.skin as usize],
        (40.0, 16.0),
        [-3.0, -2.0, -2.0],
        [4.0, 12.0, 4.0],
        l,
        Some(lights),
    );
}

/// `ItemRenderer.renderItemInFirstPerson`, in view space (camera at the
/// origin looking down -Z). `equip` is the interpolated equip progress and
/// `swing` the swing progress (0..1). `view` is the player's pitch and yaw,
/// under which `RenderHelper.enableStandardItemLighting` places the lights;
/// `arm_lag` is `rotationPitch - renderArmPitch` and `rotationYaw -
/// renderArmYaw` (`EntityPlayerSP`), a tenth of which turns the hand.
pub fn hand(
    out: &mut Vec<Vertex>,
    atlas: &Atlas,
    held: Option<Stack>,
    equip: f32,
    swing: f32,
    light: (i32, i32),
    using: Option<(crate::item_use::Action, f32, i32)>,
    view: (f32, f32),
    arm_lag: (f32, f32),
    map: Option<&MapDraw>,
) {
    let lag = mul(&rot_x(arm_lag.0 * 0.1), &rot_y(arm_lag.1 * 0.1));
    let lights = {
        let lm = mul(&rot_x(view.0), &rot_y(view.1));
        let dir = |l: [f32; 3]| {
            let t = transform(&lm, [l[0], l[1], l[2], 0.0]);
            let len = (t[0] * t[0] + t[1] * t[1] + t[2] * t[2]).sqrt();
            [t[0] / len, t[1] / len, t[2] / len]
        };
        // RenderHelper.LIGHT0_POS / LIGHT1_POS
        [dir([0.2, 1.0, -0.7]), dir([-0.2, 1.0, 0.7])]
    };
    use crate::item_use::Action;
    let l = light_bytes(light.0, light.1);
    let pi = std::f32::consts::PI;
    let f13 = 0.8f32;
    let f5 = swing;
    // the filled map: held in both hands, lower the further one looks up
    if held.is_some_and(|s| s.id == 358) {
        let f38 = (f5 * pi).sin();
        let f46 = (f5.sqrt() * pi).sin();
        let mut m = translate(-f46 * 0.4, (f5.sqrt() * pi * 2.0).sin() * 0.2, -f38 * 0.2);
        let mut p = (1.0 - view.0 / 45.0 + 0.1).clamp(0.0, 1.0);
        p = -(p * pi).cos() * 0.5 + 0.5;
        m = mul(
            &m,
            &translate(0.0, -(1.0 - equip) * 1.2 - p * 0.5 + 0.04, -0.9 * f13),
        );
        m = mul(&m, &rot_y(90.0));
        m = mul(&m, &rot_z(p * -85.0));
        let m = mul(&lag, &m);
        for i in 0..2 {
            let k = (i * 2 - 1) as f32;
            let mut a = mul(&m, &translate(0.0, -0.6, 1.1 * k));
            a = mul(&a, &rot_x(-45.0 * k));
            a = mul(&a, &rot_z(-90.0));
            a = mul(&a, &rot_z(59.0));
            a = mul(&a, &rot_y(-65.0 * k));
            first_person_arm(out, atlas, &a, l, lights);
        }
        let g = (f5 * f5 * pi).sin();
        let h = (f5.sqrt() * pi).sin();
        let mut m = mul(&m, &rot_y(-g * 20.0));
        m = mul(&m, &rot_z(-h * 20.0));
        m = mul(&m, &rot_x(-h * 80.0));
        m = mul(&m, &scale(0.38, 0.38, 0.38));
        m = mul(&m, &rot_y(90.0));
        m = mul(&m, &rot_z(180.0));
        m = mul(&m, &translate(-1.0, -1.0, 0.0));
        m = mul(&m, &scale(0.015625, 0.015625, 0.015625));
        if let Some(d) = map {
            flat(out, &m, [-7.0, -7.0, 135.0, 135.0], 0.0, d.background, [0.0, 0.0, 1.0, 1.0], l);
            map_quads(out, &m, d, false, l);
        }
        return;
    }
    match held {
        Some(s) => {
            let mut m;
            if let Some((act, count, max)) = using {
                m = crate::render::IDENTITY;
                if act == Action::Eat || act == Action::Drink {
                    // the item comes up to the mouth and bobs
                    let f34 = count;
                    let f42 = 1.0 - f34 / max as f32;
                    let mut f16 = 1.0 - f42;
                    f16 = f16 * f16 * f16;
                    f16 = f16 * f16 * f16;
                    f16 = f16 * f16 * f16;
                    let f17 = 1.0 - f16;
                    let bob = (f34 / 4.0 * pi).cos().abs()
                        * 0.1
                        * if f42 as f64 > 0.2 { 1.0 } else { 0.0 };
                    m = mul(&m, &translate(0.0, bob, 0.0));
                    m = mul(&m, &translate(f17 * 0.6, -f17 * 0.5, 0.0));
                    m = mul(&m, &rot_y(f17 * 90.0));
                    m = mul(&m, &rot_x(f17 * 10.0));
                    m = mul(&m, &rot_z(f17 * 30.0));
                }
            } else {
                let f6 = (f5 * pi).sin();
                let f7 = (f5.sqrt() * pi).sin();
                m = translate(-f7 * 0.4, (f5.sqrt() * pi * 2.0).sin() * 0.2, -f6 * 0.2);
            }
            m = mul(
                &m,
                &translate(0.7 * f13, -0.65 * f13 - (1.0 - equip) * 0.6, -0.9 * f13),
            );
            m = mul(&m, &rot_y(45.0));
            let f6 = (f5 * f5 * pi).sin();
            let f7 = (f5.sqrt() * pi).sin();
            m = mul(&m, &rot_y(-f6 * 20.0));
            m = mul(&m, &rot_z(-f7 * 20.0));
            m = mul(&m, &rot_x(-f7 * 80.0));
            m = mul(&m, &scale(0.4, 0.4, 0.4));
            if let Some((act, count, max)) = using {
                if act == Action::Block {
                    m = mul(&m, &translate(-0.5, 0.2, 0.0));
                    m = mul(&m, &rot_y(30.0));
                    m = mul(&m, &rot_x(-80.0));
                    m = mul(&m, &rot_y(60.0));
                } else if act == Action::Bow {
                    m = mul(&m, &rot_z(-18.0));
                    m = mul(&m, &rot_y(-12.0));
                    m = mul(&m, &rot_x(-8.0));
                    m = mul(&m, &translate(-0.9, 0.2, 0.0));
                    let f18 = max as f32 - count;
                    let mut f19 = f18 / 20.0;
                    f19 = (f19 * f19 + f19 * 2.0) / 3.0;
                    if f19 > 1.0 {
                        f19 = 1.0;
                    }
                    if f19 > 0.1 {
                        m = mul(
                            &m,
                            &translate(0.0, ((f18 - 0.1) * 1.3).sin() * 0.01 * (f19 - 0.1), 0.0),
                        );
                    }
                    m = mul(&m, &translate(0.0, 0.0, f19 * 0.1));
                    m = mul(&m, &rot_z(-335.0));
                    m = mul(&m, &rot_y(-50.0));
                    m = mul(&m, &translate(0.0, 0.5, 0.0));
                    m = mul(&m, &scale(1.0, 1.0, 1.0 + f19 * 0.2));
                    m = mul(&m, &translate(0.0, -0.5, 0.0));
                    m = mul(&m, &rot_y(50.0));
                    m = mul(&m, &rot_z(335.0));
                }
            }
            // ItemBow.getItemIconForUseDuration
            let mut s = s;
            if let Some((Action::Bow, count, max)) = using {
                // getMaxItemUseDuration - getItemInUseCount (count here is
                // itemInUseCount - partial + 1)
                let j = max - (count - 1.0).ceil() as i32;
                let frame = if j >= 18 {
                    2
                } else if j > 13 {
                    1
                } else if j > 0 {
                    0
                } else {
                    -1
                };
                if frame >= 0 {
                    s.meta = 1000 + frame;
                }
            }
            let m = mul(&lag, &m);
            // ItemRenderer.renderItemInFirstPerson lights the item
            ITEM_LIGHTS.with(|c| c.set(Some(lights)));
            render_item(out, atlas, s, &m, l);
            ITEM_LIGHTS.with(|c| c.set(None));
        }
        None => {
            let f6 = (f5 * pi).sin();
            let f7 = (f5.sqrt() * pi).sin();
            let mut m = translate(-f7 * 0.3, (f5.sqrt() * pi * 2.0).sin() * 0.4, -f6 * 0.4);
            m = mul(
                &m,
                &translate(0.8 * f13, -0.75 * f13 - (1.0 - equip) * 0.6, -0.9 * f13),
            );
            m = mul(&m, &rot_y(45.0));
            let f6 = (f5 * f5 * pi).sin();
            let f7 = (f5.sqrt() * pi).sin();
            m = mul(&m, &rot_y(f7 * 70.0));
            m = mul(&m, &rot_z(-f6 * 20.0));
            m = mul(&m, &translate(-1.0, 3.6, 3.5));
            m = mul(&m, &rot_z(120.0));
            m = mul(&m, &rot_x(200.0));
            m = mul(&m, &rot_y(-135.0));
            m = mul(&m, &translate(5.6, 0.0, 0.0));
            // ModelBiped.bipedRightArm: rotation point (-5, 2, 0), box (-3, -2, -2, 4, 12, 4).
            m = mul(&m, &translate(-5.0 / 16.0, 2.0 / 16.0, 0.0));
            // RenderPlayer.renderFirstPersonArm: setRotationAngles with every
            // argument 0 still leaves the idle sway of ModelBiped, rotateAngleZ
            // += cos(0) * 0.05 + 0.05 (ModelRenderer.render turns Z first)
            m = mul(&m, &rot_z(0.1f32.to_degrees()));
            let m = mul(&lag, &m);
            model_box(
                out,
                &m,
                atlas.rects[atlas.skin as usize],
                (40.0, 16.0),
                [-3.0, -2.0, -2.0],
                [4.0, 12.0, 4.0],
                l,
                Some(lights),
            );
        }
    }
}

/// `ItemRenderer.renderItem`: a block in 3D, anything else as the sprite
/// extruded by `renderItemIn2D`, under `m`.
pub fn render_item(out: &mut Vec<Vertex>, atlas: &Atlas, s: Stack, m: &Mat4, l: [u8; 4]) {
    match s.block().filter(|&b| is_3d(b)) {
        Some(b) => {
            let h = if block::info(b).shape == Shape::Slab {
                0.5
            } else {
                1.0
            };
            if !item_block(out, atlas, b, s.meta, m, l) {
                let mm = mul(&m, &translate(-0.5, -0.5, -0.5));
                block_cube(out, atlas, b, s.meta, &mm, l, h);
            }
        }
        None => {
            let passes: Vec<([f32; 4], [f32; 3])> = if s.block().is_some() || s.id == 261 {
                match sprite_rect(atlas, &s) {
                    Some(t) => {
                        vec![(t, s.block().map_or([1.0; 3], |b| tint_for(b, s.meta, 0)))]
                    }
                    None => return,
                }
            } else {
                atlas.stack_passes(&s)
            };
            for (pass, (t, tint)) in passes.into_iter().enumerate() {
                let mut mm = mul(&m, &translate(0.0, -0.3, 0.0));
                mm = mul(&mm, &scale(1.5, 1.5, 1.5));
                mm = mul(&mm, &rot_y(50.0));
                mm = mul(&mm, &rot_z(335.0));
                mm = mul(&mm, &translate(-0.9375, -0.0625, 0.0));
                extruded_glint(out, t, &mm, sprite_light(l, &s), tint, 0.0625, pass == 0 && s.has_effect());
            }
        }
    }
}

/// `RendererLivingEntity.renderLivingLabel` at `at` (camera-relative, the
/// entity's height + 0.5 already added): a black backing at alpha 0.25 and
/// the name at alpha 0x20 without the depth test into `faint`, then the
/// name in white with it into `solid`. Both windings, at full brightness.
pub fn living_label(
    faint: &mut Vec<Vertex>,
    solid: &mut Vec<Vertex>,
    atlas: &Atlas,
    name: &str,
    at: [f32; 3],
    view_yaw: f32,
    view_pitch: f32,
) {
    use super::{mul, rot_x, rot_y, translate};
    let s = 0.016_666_668f32 * 1.6;
    let mut m = mul(&translate(at[0], at[1], at[2]), &rot_y(-view_yaw));
    m = mul(&m, &rot_x(view_pitch));
    let mut sc = super::IDENTITY;
    sc[0] = -s;
    sc[5] = -s;
    sc[10] = s;
    m = mul(&m, &sc);
    let y = if name == "deadmau5" { -10.0 } else { 0.0 };
    let half = (super::sign::width(atlas, name) / 2.0).floor();
    let light = [240, 240, 0, 0];
    let w = atlas.named("white");
    let (u, v) = ((w[0] + w[2]) / 2.0, (w[1] + w[3]) / 2.0);
    let corners = [
        [-half - 1.0, -1.0 + y],
        [-half - 1.0, 8.0 + y],
        [half + 1.0, 8.0 + y],
        [half + 1.0, -1.0 + y],
    ];
    let q: Vec<Vertex> = corners
        .iter()
        .map(|c| {
            let o = super::transform(&m, [c[0], c[1], 0.0, 1.0]);
            Vertex {
                pos: [o[0], o[1], o[2]],
                uv: [u, v],
                color: [0, 0, 0, 64],
                light,
            }
        })
        .collect();
    let both = |out: &mut Vec<Vertex>, q: &[Vertex]| {
        for k in q.chunks(4) {
            out.extend_from_slice(k);
            out.extend_from_slice(&[k[3], k[2], k[1], k[0]]);
        }
    };
    both(faint, &q);
    let x = -half;
    let mut t = Vec::new();
    // 553648127 = 0x20FFFFFF
    super::sign::text(&mut t, atlas, name, x, y, &m, [255, 255, 255, 32], light);
    both(faint, &t);
    t.clear();
    super::sign::text(&mut t, atlas, name, x, y, &m, [255, 255, 255, 255], light);
    both(solid, &t);
}

/// `RenderItemFrame.renderItem`: the frame's item through
/// `RenderItem.doRender` with `renderInFrame` (a new `EntityItem`: age 0,
/// no hover, partial 0, one item). `m` already holds the frame's turn;
/// `icon` replaces the item's sprite (the compass at the frame's bearing).
pub fn framed_item(
    out: &mut Vec<Vertex>,
    atlas: &Atlas,
    s: Stack,
    m: &Mat4,
    view_yaw: f32,
    l: [u8; 4],
    icon: Option<[f32; 4]>,
) {
    let s = Stack { count: 1, ..s };
    // sin(0) * 0.1 + 0.1
    let base = mul(m, &translate(0.0, 0.1, 0.0));
    match s.block().filter(|&b| is_3d(b)) {
        Some(b) => {
            let h = if block::info(b).shape == Shape::Slab {
                0.5
            } else {
                1.0
            };
            let mut mm = mul(&base, &scale(1.25, 1.25, 1.25));
            mm = mul(&mm, &translate(0.0, 0.05, 0.0));
            mm = mul(&mm, &rot_y(-90.0));
            mm = mul(&mm, &scale(0.25, 0.25, 0.25));
            if !item_block(out, atlas, b, s.meta, &mm, l) {
                mm = mul(&mm, &translate(-0.5, -0.5, -0.5));
                block_cube(out, atlas, b, s.meta, &mm, l, h);
            }
        }
        None => {
            let passes: Vec<([f32; 4], [f32; 3])> = if s.block().is_some() {
                match sprite_rect(atlas, &s) {
                    Some(t) => vec![(t, s.block().map_or([1.0; 3], |b| tint_for(b, s.meta, 0)))],
                    None => return,
                }
            } else {
                let mut v = atlas.stack_passes(&s);
                if let (Some(i), Some(first)) = (icon, v.first_mut()) {
                    first.0 = i;
                }
                v
            };
            let k = 0.5128205f32;
            let outer = mul(&mul(&base, &scale(k, k, k)), &translate(0.0, -0.05, 0.0));
            for (pass, (t, tint)) in passes.into_iter().enumerate() {
                if crate::render::mesher::rb::fancy() {
                    let step = 0.0625f32 + 0.021875;
                    let mut mm = mul(&outer, &rot_y(180.0));
                    mm = mul(&mm, &translate(-0.5, -0.25, -(step / 2.0)));
                    mm = mul(&mm, &translate(0.0, 0.0, step));
                    extruded_glint(out, t, &mm, sprite_light(l, &s), tint, 0.0625, pass == 0 && s.has_effect());
                } else {
                    // fast graphics: the flat sprite still turns to the camera
                    let mm = mul(&outer, &rot_y(180.0 - view_yaw));
                    let c = [
                        (tint[0] * 255.0) as u8,
                        (tint[1] * 255.0) as u8,
                        (tint[2] * 255.0) as u8,
                        255,
                    ];
                    let (u0, v0, u1, v1) = (t[0], t[1], t[2], t[3]);
                    for (p, uv) in [
                        ([-0.5f32, -0.25, 0.0], [u0, v1]),
                        ([0.5, -0.25, 0.0], [u1, v1]),
                        ([0.5, 0.75, 0.0], [u1, v0]),
                        ([-0.5, 0.75, 0.0], [u0, v0]),
                    ] {
                        let o = transform(&mm, [p[0], p[1], p[2], 1.0]);
                        out.push(Vertex {
                            pos: [o[0], o[1], o[2]],
                            uv,
                            color: c,
                            light: l,
                        });
                    }
                }
            }
        }
    }
}

/// `RenderLiving.renderLeash`: two strips of 24 segments sagging from the
/// mob (`start`, its render y lowered by `(1.6 - height) / 2` in `base_y`)
/// to the holder, alternating light and dark brown. Positions are relative
/// to the camera; `white` is a plain white tile.
pub fn leash_rope(
    out: &mut Vec<Vertex>,
    white: [f32; 4],
    start: [f32; 3],
    base_y: f32,
    to: [f32; 3],
    light: [u8; 4],
) {
    let d = [to[0] - start[0], to[1] - start[1], to[2] - start[2]];
    let uv = [(white[0] + white[2]) * 0.5, (white[1] + white[3]) * 0.5];
    let colour = |i: i32| -> [u8; 4] {
        if i % 2 == 0 {
            [(0.5f32 * 255.0) as u8, (0.4f32 * 255.0) as u8, (0.3f32 * 255.0) as u8, 255]
        } else {
            [(0.35f32 * 255.0) as u8, (0.28f32 * 255.0) as u8, (0.21f32 * 255.0) as u8, 255]
        }
    };
    let point = |i: i32| -> [f32; 3] {
        let t = i as f32 / 24.0;
        [
            start[0] + d[0] * t,
            base_y + d[1] * (t * t + t) * 0.5 + ((24.0 - i as f32) / 18.0 + 0.125),
            start[2] + d[2] * t,
        ]
    };
    let k = 0.025f32;
    for strip in 0..2 {
        let pair = |i: i32| -> ([f32; 3], [f32; 3]) {
            let p = point(i);
            if strip == 0 {
                (p, [p[0] + k, p[1] + k, p[2]])
            } else {
                ([p[0], p[1] + k, p[2]], [p[0] + k, p[1], p[2] + k])
            }
        };
        for i in 0..24 {
            let (a0, b0) = pair(i);
            let (a1, b1) = pair(i + 1);
            let (c0, c1) = (colour(i), colour(i + 1));
            let quad = [(a0, c0), (b0, c0), (b1, c1), (a1, c1)];
            // GL_CULL_FACE is off: both sides
            for order in [[0usize, 1, 2, 3], [3, 2, 1, 0]] {
                for q in order {
                    let (p, c) = quad[q];
                    out.push(Vertex {
                        pos: p,
                        uv,
                        color: c,
                        light,
                    });
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scrolled_quads_wrap_inside_their_tile() {
        // a face covering the whole 64x32 texture, in the top half of a tile
        let rect = [0.25f32, 0.5, 0.5, 0.75];
        let corner = |x: f32, y: f32| Vertex {
            pos: [x, y, 0.0],
            uv: [rect[0] + x * 0.25, rect[1] + y * 0.125],
            color: [255; 4],
            light: [0; 4],
        };
        let q = [corner(0.0, 0.0), corner(1.0, 0.0), corner(1.0, 1.0), corner(0.0, 1.0)];
        // shifted a quarter across and down: cut once each way
        let v = scroll_wrapped(&q, rect, [1.0, 0.5], [0.25, 0.25]);
        assert_eq!(v.len(), 16);
        let mut area = 0.0;
        for p in v.chunks_exact(4) {
            area += (p[2].pos[0] - p[0].pos[0]) * (p[2].pos[1] - p[0].pos[1]);
            for c in p {
                assert!(c.uv[0] >= rect[0] - 1e-6 && c.uv[0] <= rect[2] + 1e-6);
                assert!(c.uv[1] >= rect[1] - 1e-6 && c.uv[1] <= rect[1] + 0.125 + 1e-6);
                // the texture coordinate is the position plus the shift, wrapped
                let s = (c.uv[0] - rect[0]) / 0.25;
                let want = (c.pos[0] + 0.25) - ((p[0].pos[0] + p[2].pos[0]) * 0.5 + 0.25).floor();
                assert!((s - want).abs() < 1e-5, "{s} {want}");
            }
        }
        assert!((area - 1.0).abs() < 1e-5);
        // no shift across a whole texture: one piece
        assert_eq!(scroll_wrapped(&q, rect, [1.0, 0.5], [3.0, 1.0]).len(), 4);
    }
}
