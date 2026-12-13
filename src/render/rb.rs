//! A literal port of the parts of `RenderBlocks` that draw standard
//! blocks: `renderStandardBlock` with its smooth-lighting variants and the
//! six `renderFace*` methods, plus the piston renderers. Field and local
//! names follow the decompiled source so the two compare line by line.

#![allow(non_snake_case)]

use super::{light_bytes, Ctx, Vertex};
use crate::block::{self, Material};

/// `GameSettings.ambientOcclusion` (default 2, "Maximum"), as the chunk
/// builders see it; `set_ambient_occlusion` follows the options screen.
static AMBIENT_OCCLUSION: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(2);

/// `GameSettings.ambientOcclusion`: 0 off, 1 minimum, 2 maximum.
pub fn ambient_occlusion() -> i32 {
    AMBIENT_OCCLUSION.load(std::sync::atomic::Ordering::Relaxed)
}

/// Returns whether the value changed (the render chunks must be rebuilt,
/// as `RenderGlobal.loadRenderers` does).
pub fn set_ambient_occlusion(v: i32) -> bool {
    AMBIENT_OCCLUSION.swap(v, std::sync::atomic::Ordering::Relaxed) != v
}

/// `GameSettings.fancyGraphics` (default on), which is also
/// `RenderBlocks.fancyGrass` and the leaves' `setGraphicsLevel`.
static FANCY_GRAPHICS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

#[inline]
pub fn fancy() -> bool {
    FANCY_GRAPHICS.load(std::sync::atomic::Ordering::Relaxed)
}

/// Sets the flag; true when it changed (the meshes must be rebuilt, as
/// `RenderGlobal.loadRenderers` does).
pub fn set_fancy(v: bool) -> bool {
    FANCY_GRAPHICS.swap(v, std::sync::atomic::Ordering::Relaxed) != v
}

/// `EntityRenderer.anaglyphEnable`, as `RenderBlocks` sees it while a chunk's
/// mesh is built. `EntityRenderer` sets it from `GameSettings.anaglyph` at the
/// start of every frame (line 835), so chunks built after the switch use it.
static ANAGLYPH: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn set_anaglyph(on: bool) {
    ANAGLYPH.store(on, std::sync::atomic::Ordering::Relaxed);
}

pub fn anaglyph() -> bool {
    ANAGLYPH.load(std::sync::atomic::Ordering::Relaxed)
}

/// The colour conversion under `EntityRenderer.anaglyphEnable` (`RenderBlocks`
/// lines 508-515, and the same block in a dozen of its renderers): red becomes
/// the luma while green and blue keep the eye's own channel.
pub fn anaglyph_color(c: [f32; 3]) -> [f32; 3] {
    if !anaglyph() {
        return c;
    }
    let (r, g, b) = (c[0], c[1], c[2]);
    [
        (r * 30.0 + g * 59.0 + b * 11.0) / 100.0,
        (r * 30.0 + g * 70.0) / 100.0,
        (r * 30.0 + b * 70.0) / 100.0,
    ]
}

/// `IIcon` (a `TextureAtlasSprite`'s UV rectangle).
#[derive(Clone, Copy, Debug)]
pub struct Icon {
    pub r: [f32; 4],
    /// `getIconName().equals("grass_side")`
    pub grass_side: bool,
}

impl Icon {
    pub fn new(r: [f32; 4]) -> Icon {
        Icon {
            r,
            grass_side: false,
        }
    }
    /// `getInterpolatedU`
    pub fn u(&self, d: f64) -> f64 {
        let f = self.r[2] - self.r[0];
        (self.r[0] + f * d as f32 / 16.0) as f64
    }
    /// `getInterpolatedV`
    pub fn v(&self, d: f64) -> f64 {
        let f = self.r[3] - self.r[1];
        (self.r[1] + f * d as f32 / 16.0) as f64
    }
    pub fn min_u(&self) -> f64 {
        self.r[0] as f64
    }
    pub fn max_u(&self) -> f64 {
        self.r[2] as f64
    }
    pub fn min_v(&self) -> f64 {
        self.r[1] as f64
    }
    pub fn max_v(&self) -> f64 {
        self.r[3] as f64
    }
}

/// `RenderBlocks` state while drawing one block.
pub struct Rb<'a, 'b> {
    /// The world around the block; `None` for entity renderers.
    pub cx: Option<&'a Ctx<'b>>,
    /// Subtracted from vertex positions (region to chunk-local).
    pub origin: [f64; 3],
    /// `Tessellator` colour and brightness when there is no world.
    pub atlas_only: Option<&'a super::Atlas>,
    pub out: &'a mut Vec<Vertex>,
    /// The block being drawn (`var1`).
    pub id: u8,
    pub meta: i32,
    pub overrideBlockTexture: Option<Icon>,
    pub renderAllFaces: bool,
    pub renderFromInside: bool,
    pub flipTexture: bool,
    /// `BlockPistonExtension.sprite` (`func_150086_a`)
    pub head_sprite: Option<Icon>,
    pub field_152631_f: bool,
    pub renderMinX: f64,
    pub renderMaxX: f64,
    pub renderMinY: f64,
    pub renderMaxY: f64,
    pub renderMinZ: f64,
    pub renderMaxZ: f64,
    pub partialRenderBounds: bool,
    pub uvRotateEast: i32,
    pub uvRotateWest: i32,
    pub uvRotateSouth: i32,
    pub uvRotateNorth: i32,
    pub uvRotateTop: i32,
    pub uvRotateBottom: i32,
    pub enableAO: bool,
    aoLightValueScratchXYZNNN: f32,
    aoLightValueScratchXYNN: f32,
    aoLightValueScratchXYZNNP: f32,
    aoLightValueScratchYZNN: f32,
    aoLightValueScratchYZNP: f32,
    aoLightValueScratchXYZPNN: f32,
    aoLightValueScratchXYPN: f32,
    aoLightValueScratchXYZPNP: f32,
    aoLightValueScratchXYZNPN: f32,
    aoLightValueScratchXYNP: f32,
    aoLightValueScratchXYZNPP: f32,
    aoLightValueScratchYZPN: f32,
    aoLightValueScratchXYZPPN: f32,
    aoLightValueScratchXYPP: f32,
    aoLightValueScratchYZPP: f32,
    aoLightValueScratchXYZPPP: f32,
    aoLightValueScratchXZNN: f32,
    aoLightValueScratchXZPN: f32,
    aoLightValueScratchXZNP: f32,
    aoLightValueScratchXZPP: f32,
    aoBrightnessXYZNNN: i32,
    aoBrightnessXYNN: i32,
    aoBrightnessXYZNNP: i32,
    aoBrightnessYZNN: i32,
    aoBrightnessYZNP: i32,
    aoBrightnessXYZPNN: i32,
    aoBrightnessXYPN: i32,
    aoBrightnessXYZPNP: i32,
    aoBrightnessXYZNPN: i32,
    aoBrightnessXYNP: i32,
    aoBrightnessXYZNPP: i32,
    aoBrightnessYZPN: i32,
    aoBrightnessXYZPPN: i32,
    aoBrightnessXYPP: i32,
    aoBrightnessYZPP: i32,
    aoBrightnessXYZPPP: i32,
    aoBrightnessXZNN: i32,
    aoBrightnessXZPN: i32,
    aoBrightnessXZNP: i32,
    aoBrightnessXZPP: i32,
    brightnessTopLeft: i32,
    brightnessBottomLeft: i32,
    brightnessBottomRight: i32,
    brightnessTopRight: i32,
    colorRedTopLeft: f32,
    colorRedBottomLeft: f32,
    colorRedBottomRight: f32,
    colorRedTopRight: f32,
    colorGreenTopLeft: f32,
    colorGreenBottomLeft: f32,
    colorGreenBottomRight: f32,
    colorGreenTopRight: f32,
    colorBlueTopLeft: f32,
    colorBlueBottomLeft: f32,
    colorBlueBottomRight: f32,
    colorBlueTopRight: f32,
    /// `Tessellator` colour and brightness.
    tcolor: [u8; 4],
    pub bright: i32,
}

impl<'a, 'b> Rb<'a, 'b> {
    pub fn new(cx: &'a Ctx<'b>, out: &'a mut Vec<Vertex>, id: u8, meta: i32) -> Self {
        let mut r = Self::bare(cx.atlas, out, id, meta);
        r.cx = Some(cx);
        r.renderAllFaces = cx.all_faces;
        r.origin = [16.0, 0.0, 16.0];
        r
    }

    /// A `RenderBlocks` with no `blockAccess` (entity renderers).
    pub fn bare(atlas: &'a super::Atlas, out: &'a mut Vec<Vertex>, id: u8, meta: i32) -> Self {
        Rb {
            cx: None,
            origin: [0.0; 3],
            atlas_only: Some(atlas),
            out,
            id,
            meta,
            overrideBlockTexture: None,
            renderAllFaces: false,
            renderFromInside: false,
            flipTexture: false,
            head_sprite: None,
            field_152631_f: false,
            renderMinX: 0.0,
            renderMaxX: 1.0,
            renderMinY: 0.0,
            renderMaxY: 1.0,
            renderMinZ: 0.0,
            renderMaxZ: 1.0,
            partialRenderBounds: false,
            uvRotateEast: 0,
            uvRotateWest: 0,
            uvRotateSouth: 0,
            uvRotateNorth: 0,
            uvRotateTop: 0,
            uvRotateBottom: 0,
            enableAO: false,
            aoLightValueScratchXYZNNN: 0.0,
            aoLightValueScratchXYNN: 0.0,
            aoLightValueScratchXYZNNP: 0.0,
            aoLightValueScratchYZNN: 0.0,
            aoLightValueScratchYZNP: 0.0,
            aoLightValueScratchXYZPNN: 0.0,
            aoLightValueScratchXYPN: 0.0,
            aoLightValueScratchXYZPNP: 0.0,
            aoLightValueScratchXYZNPN: 0.0,
            aoLightValueScratchXYNP: 0.0,
            aoLightValueScratchXYZNPP: 0.0,
            aoLightValueScratchYZPN: 0.0,
            aoLightValueScratchXYZPPN: 0.0,
            aoLightValueScratchXYPP: 0.0,
            aoLightValueScratchYZPP: 0.0,
            aoLightValueScratchXYZPPP: 0.0,
            aoLightValueScratchXZNN: 0.0,
            aoLightValueScratchXZPN: 0.0,
            aoLightValueScratchXZNP: 0.0,
            aoLightValueScratchXZPP: 0.0,
            aoBrightnessXYZNNN: 0,
            aoBrightnessXYNN: 0,
            aoBrightnessXYZNNP: 0,
            aoBrightnessYZNN: 0,
            aoBrightnessYZNP: 0,
            aoBrightnessXYZPNN: 0,
            aoBrightnessXYPN: 0,
            aoBrightnessXYZPNP: 0,
            aoBrightnessXYZNPN: 0,
            aoBrightnessXYNP: 0,
            aoBrightnessXYZNPP: 0,
            aoBrightnessYZPN: 0,
            aoBrightnessXYZPPN: 0,
            aoBrightnessXYPP: 0,
            aoBrightnessYZPP: 0,
            aoBrightnessXYZPPP: 0,
            aoBrightnessXZNN: 0,
            aoBrightnessXZPN: 0,
            aoBrightnessXZNP: 0,
            aoBrightnessXZPP: 0,
            brightnessTopLeft: 0,
            brightnessBottomLeft: 0,
            brightnessBottomRight: 0,
            brightnessTopRight: 0,
            colorRedTopLeft: 0.0,
            colorRedBottomLeft: 0.0,
            colorRedBottomRight: 0.0,
            colorRedTopRight: 0.0,
            colorGreenTopLeft: 0.0,
            colorGreenBottomLeft: 0.0,
            colorGreenBottomRight: 0.0,
            colorGreenTopRight: 0.0,
            colorBlueTopLeft: 0.0,
            colorBlueBottomLeft: 0.0,
            colorBlueBottomRight: 0.0,
            colorBlueTopRight: 0.0,
            tcolor: [255; 4],
            bright: 0,
        }
    }

    /// `setRenderBounds`
    pub fn set_render_bounds(&mut self, x0: f64, y0: f64, z0: f64, x1: f64, y1: f64, z1: f64) {
        self.renderMinX = x0;
        self.renderMaxX = x1;
        self.renderMinY = y0;
        self.renderMaxY = y1;
        self.renderMinZ = z0;
        self.renderMaxZ = z1;
        self.partialRenderBounds = ambient_occlusion() >= 2
            && (x0 > 0.0 || x1 < 1.0 || y0 > 0.0 || y1 < 1.0 || z0 > 0.0 || z1 < 1.0);
    }

    /// `setRenderBoundsFromBlock` with `[minX, minY, minZ, maxX, maxY, maxZ]`.
    pub fn set_bounds(&mut self, b: [f32; 6]) {
        self.set_render_bounds(
            b[0] as f64,
            b[1] as f64,
            b[2] as f64,
            b[3] as f64,
            b[4] as f64,
            b[5] as f64,
        );
    }

    fn c(&self) -> &'a Ctx<'b> {
        self.cx.expect("RenderBlocks without a world")
    }

    fn atlas(&self) -> &'a super::Atlas {
        self.atlas_only.unwrap()
    }

    /// `Tessellator.setColorOpaque_F` + `setBrightness` for callers.
    pub fn set_color_brightness(&mut self, c: f32, bright: i32) {
        self.color(c, c, c);
        self.bright = bright;
    }

    /// `getBlockIconFromSideAndMetadata`
    pub fn side_icon(&self, side: i32) -> Icon {
        Icon::new(
            self.atlas()
                .tile(self.id, self.meta as u8, side as usize)
                .unwrap_or([0.0; 4]),
        )
    }

    fn block_at(&self, x: i32, y: i32, z: i32) -> u8 {
        self.c().r.block(x, y, z)
    }

    /// `Block.getMixedBrightnessForBlock` of the block being drawn.
    /// `getMixedBrightnessForBlock`
    pub fn mixed_brightness(&self, x: i32, y: i32, z: i32) -> i32 {
        self.mixed(x, y, z)
    }

    fn mixed(&self, x: i32, y: i32, z: i32) -> i32 {
        self.c().r.bright(x, y, z)
    }

    /// `Block.getAmbientOcclusionLightValue`
    fn ao_light(&self, x: i32, y: i32, z: i32) -> f32 {
        self.c().r.ao(x, y, z)
    }

    fn can_block_grass(&self, x: i32, y: i32, z: i32) -> bool {
        self.c().r.can_block_grass(x, y, z)
    }

    fn is_opaque(&self, x: i32, y: i32, z: i32) -> bool {
        block::opaque_cube(self.block_at(x, y, z))
    }

    fn meta_at(&self, x: i32, y: i32, z: i32) -> i32 {
        self.c().r.meta(x, y, z)
    }

    /// `Block.shouldSideBeRendered` with the overrides of the blocks drawn
    /// through `renderStandardBlock`. `(x, y, z)` is the neighbour.
    fn should_side(&self, x: i32, y: i32, z: i32, side: i32) -> bool {
        // BlockAnvil.shouldSideBeRendered
        if self.id == block::ANVIL {
            return true;
        }
        let n = self.block_at(x, y, z);
        match self.id {
            // BlockBreakable (glass, stained glass)
            block::GLASS | 95 => {
                const OX: [i32; 6] = [0, 0, 0, 0, -1, 1];
                const OY: [i32; 6] = [-1, 1, 0, 0, 0, 0];
                const OZ: [i32; 6] = [0, 0, -1, 1, 0, 0];
                let s = side as usize;
                if self.meta_at(x, y, z) != self.meta_at(x - OX[s], y - OY[s], z - OZ[s]) {
                    return true;
                }
                if n == self.id {
                    return false;
                }
                self.default_side(x, y, z, side)
            }
            // BlockIce passes the opposite side on to BlockBreakable.
            block::ICE => {
                if n == self.id {
                    false
                } else {
                    self.default_side(x, y, z, 1 - side)
                }
            }
            // BlockLeavesBase
            block::LEAVES | block::LEAVES2 => {
                if !fancy() && n == self.id {
                    false
                } else {
                    self.default_side(x, y, z, side)
                }
            }
            // BlockPortal.shouldSideBeRendered
            block::PORTAL => {
                let mut f = 0;
                if n == block::PORTAL {
                    f = self.meta_at(x, y, z) & 3;
                    if f == 0 {
                        return false;
                    }
                    if f == 2 && side != 5 && side != 4 {
                        return false;
                    }
                    if f == 1 && side != 3 && side != 2 {
                        return false;
                    }
                }
                let p = |dx: i32, dz: i32| self.block_at(x + dx, y, z + dz) == block::PORTAL;
                let xn = p(-1, 0) && !p(-2, 0);
                let xp = p(1, 0) && !p(2, 0);
                let zn = p(0, -1) && !p(0, -2);
                let zp = p(0, 1) && !p(0, 2);
                let ax = xn || xp || f == 1;
                let az = zn || zp || f == 2;
                (ax && side == 4) || (ax && side == 5) || (az && side == 2) || (az && side == 3)
            }
            block::SNOW_LAYER | block::CARPET if side == 1 => true,
            block::DRAGON_EGG => true,
            // BlockHopper.shouldSideBeRendered
            block::HOPPER => true,
            // BlockSlab.shouldSideBeRendered (half slabs; x, y, z is the neighbour)
            block::STONE_SLAB | block::WOODEN_SLAB => {
                let is_slab = |id: u8| id == block::STONE_SLAB || id == block::WOODEN_SLAB;
                if side != 1 && side != 0 && !self.default_side(x, y, z, side) {
                    return false;
                }
                const OX: [i32; 6] = [0, 0, 0, 0, -1, 1];
                const OY: [i32; 6] = [-1, 1, 0, 0, 0, 0];
                const OZ: [i32; 6] = [0, 0, -1, 1, 0, 0];
                let s = side as usize;
                let top = (self.meta_at(x - OX[s], y - OY[s], z - OZ[s]) & 8) != 0;
                if top {
                    if side == 0 {
                        true
                    } else if side == 1 && self.default_side(x, y, z, side) {
                        true
                    } else {
                        !is_slab(n) || (self.meta_at(x, y, z) & 8) == 0
                    }
                } else if side == 1 {
                    true
                } else if side == 0 && self.default_side(x, y, z, side) {
                    true
                } else {
                    !is_slab(n) || (self.meta_at(x, y, z) & 8) != 0
                }
            }
            // BlockRedstoneDiode.shouldSideBeRendered
            block::UNPOWERED_REPEATER
            | block::POWERED_REPEATER
            | block::UNPOWERED_COMPARATOR
            | block::POWERED_COMPARATOR => side != 0 && side != 1,
            // BlockFenceGate.shouldSideBeRendered
            block::FENCE_GATE => true,
            // BlockWall.shouldSideBeRendered: only the bottom is culled
            block::COBBLESTONE_WALL if side != 0 => true,
            _ => self.default_side(x, y, z, side),
        }
    }

    /// `Block.shouldSideBeRendered`
    fn default_side(&self, x: i32, y: i32, z: i32, side: i32) -> bool {
        match side {
            0 if self.renderMinY > 0.0 => true,
            1 if self.renderMaxY < 1.0 => true,
            2 if self.renderMinZ > 0.0 => true,
            3 if self.renderMaxZ < 1.0 => true,
            4 if self.renderMinX > 0.0 => true,
            5 if self.renderMaxX < 1.0 => true,
            _ => !self.is_opaque(x, y, z),
        }
    }

    /// `getBlockIcon(block, world, x, y, z, side)`
    fn icon(&self, x: i32, y: i32, z: i32, side: i32) -> Icon {
        if let Some(o) = self.overrideBlockTexture {
            return o;
        }
        let atlas = self.atlas();
        if (self.id == block::LEAVES || self.id == block::LEAVES2) && !fancy() {
            // BlockLeaves.getIcon with setGraphicsLevel(false): the opaque set
            if let Some(n) = block::texture_name(self.id, self.meta as u8, side as usize) {
                let r = atlas.named(&format!("{n}_opaque"));
                if r != [0.0; 4] {
                    return Icon::new(r);
                }
            }
        }
        if self.id == block::PISTON || self.id == block::STICKY_PISTON {
            // BlockPistonBase.getIcon (the block bounds are the render bounds)
            let o = self.meta & 7;
            let top = if self.id == block::STICKY_PISTON {
                "piston_top_sticky"
            } else {
                "piston_top_normal"
            };
            let name = if o > 5 {
                top
            } else if side == o {
                if self.meta & 8 == 0
                    && !(self.renderMinX > 0.0)
                    && !(self.renderMinY > 0.0)
                    && !(self.renderMinZ > 0.0)
                    && !(self.renderMaxX < 1.0)
                    && !(self.renderMaxY < 1.0)
                    && !(self.renderMaxZ < 1.0)
                {
                    top
                } else {
                    "piston_inner"
                }
            } else if side == (o ^ 1) {
                "piston_bottom"
            } else {
                "piston_side"
            };
            return Icon::new(atlas.named(name));
        }
        if self.id == block::PISTON_HEAD {
            // BlockPistonExtension.getIcon
            let o = self.meta & 7;
            if side == o {
                if let Some(s) = self.head_sprite {
                    return s;
                }
                return Icon::new(atlas.named(if self.meta & 8 != 0 {
                    "piston_top_sticky"
                } else {
                    "piston_top_normal"
                }));
            }
            return Icon::new(atlas.named(if o < 6 && side == (o ^ 1) {
                "piston_top_normal"
            } else {
                "piston_side"
            }));
        }
        if self.id == block::GRASS && side >= 2 {
            // BlockGrass.getIcon: snowed sides
            let m = block::material(self.block_at(x, y + 1, z));
            if m == Material::Snow || m == Material::CraftedSnow {
                return Icon::new(atlas.rects[atlas.grass_side_snowed as usize]);
            }
            let r = self
                .c()
                .rect(self.id, self.meta, side as usize)
                .unwrap_or([0.0; 4]);
            return Icon {
                r,
                grass_side: true,
            };
        }
        Icon::new(
            self.c()
                .rect(self.id, self.meta, side as usize)
                .unwrap_or([0.0; 4]),
        )
    }

    /// `getBlockIcon(block).getIconName().equals("grass_top")`
    fn is_grass_top(&self) -> bool {
        self.id == block::GRASS
    }

    /// `BlockGrass.getIconSideOverlay`
    fn grass_overlay(&self) -> Icon {
        Icon::new(self.atlas().rects[self.atlas().grass_overlay as usize])
    }

    /// `Tessellator.setColorOpaque_F`
    /// `Tessellator.setColorOpaque_F`
    pub fn set_color(&mut self, r: f32, g: f32, b: f32) {
        self.color(r, g, b);
    }

    fn color(&mut self, r: f32, g: f32, b: f32) {
        let c = |v: f32| ((v * 255.0) as i32).clamp(0, 255) as u8;
        self.tcolor = [c(r), c(g), c(b), 255];
    }

    /// `Tessellator.addVertexWithUV` in region coordinates.
    fn vertex(&mut self, x: f64, y: f64, z: f64, u: f64, v: f64) {
        self.out.push(Vertex {
            pos: [
                (x - self.origin[0]) as f32,
                (y - self.origin[1]) as f32,
                (z - self.origin[2]) as f32,
            ],
            uv: [u as f32, v as f32],
            color: self.tcolor,
            light: light_bytes(self.bright),
        });
    }

    /// `RenderBlocks.getAoBrightness`
    fn getAoBrightness(&self, mut a: i32, mut b: i32, mut c: i32, d: i32) -> i32 {
        if a == 0 {
            a = d;
        }
        if b == 0 {
            b = d;
        }
        if c == 0 {
            c = d;
        }
        (a + b + c + d) >> 2 & 16711935
    }

    /// `RenderBlocks.mixAoBrightness`
    #[allow(clippy::too_many_arguments)]
    fn mixAoBrightness(
        &self,
        a: i32,
        b: i32,
        c: i32,
        d: i32,
        e: f64,
        f: f64,
        g: f64,
        h: f64,
    ) -> i32 {
        let hi = ((a >> 16 & 255) as f64 * e
            + (b >> 16 & 255) as f64 * f
            + (c >> 16 & 255) as f64 * g
            + (d >> 16 & 255) as f64 * h) as i32
            & 255;
        let lo = ((a & 255) as f64 * e
            + (b & 255) as f64 * f
            + (c & 255) as f64 * g
            + (d & 255) as f64 * h) as i32
            & 255;
        hi << 16 | lo
    }

    /// `Block.colorMultiplier` for the blocks with a tint.
    fn color_multiplier(&self, x: i32, y: i32, z: i32) -> [f32; 3] {
        match self.id {
            block::GRASS => self.c().grass_tint(x, y, z),
            block::LEAVES if self.meta & 3 == 1 => super::rgb(6396257),
            block::LEAVES if self.meta & 3 == 2 => super::rgb(8431445),
            block::LEAVES | block::LEAVES2 | block::VINE => self.c().foliage_tint(x, y, z),
            _ => [1.0; 3],
        }
    }

    /// `RenderBlocks.renderStandardBlock`
    pub fn render_standard(&mut self, x: i32, y: i32, z: i32) -> bool {
        // `EntityRenderer.anaglyphEnable` converts the multiplier here (lines
        // 3747-3758); every other block's multiplier is white, so this is
        // where the conversion shows: grass, leaves and vines.
        let c = anaglyph_color(self.color_multiplier(x, y, z));
        if ambient_occlusion() == 0 || block::info(self.id).light_value != 0 {
            self.std_flat(x, y, z, c[0], c[1], c[2])
        } else if self.partialRenderBounds {
            self.std_ao_partial(x, y, z, c[0], c[1], c[2])
        } else {
            self.std_ao(x, y, z, c[0], c[1], c[2])
        }
    }

    /// `RenderBlocks.renderStandardBlockWithAmbientOcclusion`
    #[allow(
        unused_assignments,
        unused_mut,
        unused_variables,
        unused_parens,
        clippy::all
    )]
    pub fn std_ao(
        &mut self,
        mut var2: i32,
        mut var3: i32,
        mut var4: i32,
        var5: f32,
        var6: f32,
        var7: f32,
    ) -> bool {
        self.enableAO = true;
        let mut var8: bool = false;
        let mut var9: f32 = 0.0f32;
        let mut var10: f32 = 0.0f32;
        let mut var11: f32 = 0.0f32;
        let mut var12: f32 = 0.0f32;
        let mut var13: bool = true;
        let mut var14: i32 = self.mixed(var2, var3, var4);
        self.bright = 983055;
        if self.is_grass_top() {
            var13 = false;
        } else if self.overrideBlockTexture.is_some() {
            var13 = false;
        }
        if self.renderAllFaces || self.should_side(var2, var3 - 1, var4, 0) {
            if self.renderMinY <= 0.0f64 {
                var3 -= 1;
            }
            self.aoBrightnessXYNN = self.mixed(var2 - 1, var3, var4);
            self.aoBrightnessYZNN = self.mixed(var2, var3, var4 - 1);
            self.aoBrightnessYZNP = self.mixed(var2, var3, var4 + 1);
            self.aoBrightnessXYPN = self.mixed(var2 + 1, var3, var4);
            self.aoLightValueScratchXYNN = self.ao_light(var2 - 1, var3, var4);
            self.aoLightValueScratchYZNN = self.ao_light(var2, var3, var4 - 1);
            self.aoLightValueScratchYZNP = self.ao_light(var2, var3, var4 + 1);
            self.aoLightValueScratchXYPN = self.ao_light(var2 + 1, var3, var4);
            let mut var16: bool = self.can_block_grass(var2 + 1, var3 - 1, var4);
            let mut var17: bool = self.can_block_grass(var2 - 1, var3 - 1, var4);
            let mut var18: bool = self.can_block_grass(var2, var3 - 1, var4 + 1);
            let mut var19: bool = self.can_block_grass(var2, var3 - 1, var4 - 1);
            if !var19 && !var17 {
                self.aoLightValueScratchXYZNNN = self.aoLightValueScratchXYNN;
                self.aoBrightnessXYZNNN = self.aoBrightnessXYNN;
            } else {
                self.aoLightValueScratchXYZNNN = self.ao_light(var2 - 1, var3, var4 - 1);
                self.aoBrightnessXYZNNN = self.mixed(var2 - 1, var3, var4 - 1);
            }
            if !var18 && !var17 {
                self.aoLightValueScratchXYZNNP = self.aoLightValueScratchXYNN;
                self.aoBrightnessXYZNNP = self.aoBrightnessXYNN;
            } else {
                self.aoLightValueScratchXYZNNP = self.ao_light(var2 - 1, var3, var4 + 1);
                self.aoBrightnessXYZNNP = self.mixed(var2 - 1, var3, var4 + 1);
            }
            if !var19 && !var16 {
                self.aoLightValueScratchXYZPNN = self.aoLightValueScratchXYPN;
                self.aoBrightnessXYZPNN = self.aoBrightnessXYPN;
            } else {
                self.aoLightValueScratchXYZPNN = self.ao_light(var2 + 1, var3, var4 - 1);
                self.aoBrightnessXYZPNN = self.mixed(var2 + 1, var3, var4 - 1);
            }
            if !var18 && !var16 {
                self.aoLightValueScratchXYZPNP = self.aoLightValueScratchXYPN;
                self.aoBrightnessXYZPNP = self.aoBrightnessXYPN;
            } else {
                self.aoLightValueScratchXYZPNP = self.ao_light(var2 + 1, var3, var4 + 1);
                self.aoBrightnessXYZPNP = self.mixed(var2 + 1, var3, var4 + 1);
            }
            if self.renderMinY <= 0.0f64 {
                var3 += 1;
            }
            let mut var20: i32 = var14;
            if self.renderMinY <= 0.0f64 || !self.is_opaque(var2, var3 - 1, var4) {
                var20 = self.mixed(var2, var3 - 1, var4);
            }
            let mut var21: f32 = self.ao_light(var2, var3 - 1, var4);
            var9 = (self.aoLightValueScratchXYZNNP
                + self.aoLightValueScratchXYNN
                + self.aoLightValueScratchYZNP
                + var21)
                / 4.0f32;
            var12 = (self.aoLightValueScratchYZNP
                + var21
                + self.aoLightValueScratchXYZPNP
                + self.aoLightValueScratchXYPN)
                / 4.0f32;
            var11 = (var21
                + self.aoLightValueScratchYZNN
                + self.aoLightValueScratchXYPN
                + self.aoLightValueScratchXYZPNN)
                / 4.0f32;
            var10 = (self.aoLightValueScratchXYNN
                + self.aoLightValueScratchXYZNNN
                + var21
                + self.aoLightValueScratchYZNN)
                / 4.0f32;
            self.brightnessTopLeft = self.getAoBrightness(
                self.aoBrightnessXYZNNP,
                self.aoBrightnessXYNN,
                self.aoBrightnessYZNP,
                var20,
            );
            self.brightnessTopRight = self.getAoBrightness(
                self.aoBrightnessYZNP,
                self.aoBrightnessXYZPNP,
                self.aoBrightnessXYPN,
                var20,
            );
            self.brightnessBottomRight = self.getAoBrightness(
                self.aoBrightnessYZNN,
                self.aoBrightnessXYPN,
                self.aoBrightnessXYZPNN,
                var20,
            );
            self.brightnessBottomLeft = self.getAoBrightness(
                self.aoBrightnessXYNN,
                self.aoBrightnessXYZNNN,
                self.aoBrightnessYZNN,
                var20,
            );
            if var13 {
                self.colorRedTopRight = var5 * 0.5f32;
                self.colorRedBottomRight = self.colorRedTopRight;
                self.colorRedBottomLeft = self.colorRedBottomRight;
                self.colorRedTopLeft = self.colorRedBottomLeft;
                self.colorGreenTopRight = var6 * 0.5f32;
                self.colorGreenBottomRight = self.colorGreenTopRight;
                self.colorGreenBottomLeft = self.colorGreenBottomRight;
                self.colorGreenTopLeft = self.colorGreenBottomLeft;
                self.colorBlueTopRight = var7 * 0.5f32;
                self.colorBlueBottomRight = self.colorBlueTopRight;
                self.colorBlueBottomLeft = self.colorBlueBottomRight;
                self.colorBlueTopLeft = self.colorBlueBottomLeft;
            } else {
                self.colorRedTopRight = 0.5f32;
                self.colorRedBottomRight = self.colorRedTopRight;
                self.colorRedBottomLeft = self.colorRedBottomRight;
                self.colorRedTopLeft = self.colorRedBottomLeft;
                self.colorGreenTopRight = 0.5f32;
                self.colorGreenBottomRight = self.colorGreenTopRight;
                self.colorGreenBottomLeft = self.colorGreenBottomRight;
                self.colorGreenTopLeft = self.colorGreenBottomLeft;
                self.colorBlueTopRight = 0.5f32;
                self.colorBlueBottomRight = self.colorBlueTopRight;
                self.colorBlueBottomLeft = self.colorBlueBottomRight;
                self.colorBlueTopLeft = self.colorBlueBottomLeft;
            }
            self.colorRedTopLeft = self.colorRedTopLeft * (var9);
            self.colorGreenTopLeft = self.colorGreenTopLeft * (var9);
            self.colorBlueTopLeft = self.colorBlueTopLeft * (var9);
            self.colorRedBottomLeft = self.colorRedBottomLeft * (var10);
            self.colorGreenBottomLeft = self.colorGreenBottomLeft * (var10);
            self.colorBlueBottomLeft = self.colorBlueBottomLeft * (var10);
            self.colorRedBottomRight = self.colorRedBottomRight * (var11);
            self.colorGreenBottomRight = self.colorGreenBottomRight * (var11);
            self.colorBlueBottomRight = self.colorBlueBottomRight * (var11);
            self.colorRedTopRight = self.colorRedTopRight * (var12);
            self.colorGreenTopRight = self.colorGreenTopRight * (var12);
            self.colorBlueTopRight = self.colorBlueTopRight * (var12);
            self.face_y_neg(
                (var2 as f64),
                (var3 as f64),
                (var4 as f64),
                self.icon(var2, var3, var4, 0),
            );
            var8 = true;
        }
        if self.renderAllFaces || self.should_side(var2, var3 + 1, var4, 1) {
            if self.renderMaxY >= 1.0f64 {
                var3 += 1;
            }
            self.aoBrightnessXYNP = self.mixed(var2 - 1, var3, var4);
            self.aoBrightnessXYPP = self.mixed(var2 + 1, var3, var4);
            self.aoBrightnessYZPN = self.mixed(var2, var3, var4 - 1);
            self.aoBrightnessYZPP = self.mixed(var2, var3, var4 + 1);
            self.aoLightValueScratchXYNP = self.ao_light(var2 - 1, var3, var4);
            self.aoLightValueScratchXYPP = self.ao_light(var2 + 1, var3, var4);
            self.aoLightValueScratchYZPN = self.ao_light(var2, var3, var4 - 1);
            self.aoLightValueScratchYZPP = self.ao_light(var2, var3, var4 + 1);
            let mut var47: bool = self.can_block_grass(var2 + 1, var3 + 1, var4);
            let mut var52: bool = self.can_block_grass(var2 - 1, var3 + 1, var4);
            let mut var57: bool = self.can_block_grass(var2, var3 + 1, var4 + 1);
            let mut var62: bool = self.can_block_grass(var2, var3 + 1, var4 - 1);
            if !var62 && !var52 {
                self.aoLightValueScratchXYZNPN = self.aoLightValueScratchXYNP;
                self.aoBrightnessXYZNPN = self.aoBrightnessXYNP;
            } else {
                self.aoLightValueScratchXYZNPN = self.ao_light(var2 - 1, var3, var4 - 1);
                self.aoBrightnessXYZNPN = self.mixed(var2 - 1, var3, var4 - 1);
            }
            if !var62 && !var47 {
                self.aoLightValueScratchXYZPPN = self.aoLightValueScratchXYPP;
                self.aoBrightnessXYZPPN = self.aoBrightnessXYPP;
            } else {
                self.aoLightValueScratchXYZPPN = self.ao_light(var2 + 1, var3, var4 - 1);
                self.aoBrightnessXYZPPN = self.mixed(var2 + 1, var3, var4 - 1);
            }
            if !var57 && !var52 {
                self.aoLightValueScratchXYZNPP = self.aoLightValueScratchXYNP;
                self.aoBrightnessXYZNPP = self.aoBrightnessXYNP;
            } else {
                self.aoLightValueScratchXYZNPP = self.ao_light(var2 - 1, var3, var4 + 1);
                self.aoBrightnessXYZNPP = self.mixed(var2 - 1, var3, var4 + 1);
            }
            if !var57 && !var47 {
                self.aoLightValueScratchXYZPPP = self.aoLightValueScratchXYPP;
                self.aoBrightnessXYZPPP = self.aoBrightnessXYPP;
            } else {
                self.aoLightValueScratchXYZPPP = self.ao_light(var2 + 1, var3, var4 + 1);
                self.aoBrightnessXYZPPP = self.mixed(var2 + 1, var3, var4 + 1);
            }
            if self.renderMaxY >= 1.0f64 {
                var3 -= 1;
            }
            let mut var67: i32 = var14;
            if self.renderMaxY >= 1.0f64 || !self.is_opaque(var2, var3 + 1, var4) {
                var67 = self.mixed(var2, var3 + 1, var4);
            }
            let mut var72: f32 = self.ao_light(var2, var3 + 1, var4);
            var12 = (self.aoLightValueScratchXYZNPP
                + self.aoLightValueScratchXYNP
                + self.aoLightValueScratchYZPP
                + var72)
                / 4.0f32;
            var9 = (self.aoLightValueScratchYZPP
                + var72
                + self.aoLightValueScratchXYZPPP
                + self.aoLightValueScratchXYPP)
                / 4.0f32;
            var10 = (var72
                + self.aoLightValueScratchYZPN
                + self.aoLightValueScratchXYPP
                + self.aoLightValueScratchXYZPPN)
                / 4.0f32;
            var11 = (self.aoLightValueScratchXYNP
                + self.aoLightValueScratchXYZNPN
                + var72
                + self.aoLightValueScratchYZPN)
                / 4.0f32;
            self.brightnessTopRight = self.getAoBrightness(
                self.aoBrightnessXYZNPP,
                self.aoBrightnessXYNP,
                self.aoBrightnessYZPP,
                var67,
            );
            self.brightnessTopLeft = self.getAoBrightness(
                self.aoBrightnessYZPP,
                self.aoBrightnessXYZPPP,
                self.aoBrightnessXYPP,
                var67,
            );
            self.brightnessBottomLeft = self.getAoBrightness(
                self.aoBrightnessYZPN,
                self.aoBrightnessXYPP,
                self.aoBrightnessXYZPPN,
                var67,
            );
            self.brightnessBottomRight = self.getAoBrightness(
                self.aoBrightnessXYNP,
                self.aoBrightnessXYZNPN,
                self.aoBrightnessYZPN,
                var67,
            );
            self.colorRedTopRight = var5;
            self.colorRedBottomRight = self.colorRedTopRight;
            self.colorRedBottomLeft = self.colorRedBottomRight;
            self.colorRedTopLeft = self.colorRedBottomLeft;
            self.colorGreenTopRight = var6;
            self.colorGreenBottomRight = self.colorGreenTopRight;
            self.colorGreenBottomLeft = self.colorGreenBottomRight;
            self.colorGreenTopLeft = self.colorGreenBottomLeft;
            self.colorBlueTopRight = var7;
            self.colorBlueBottomRight = self.colorBlueTopRight;
            self.colorBlueBottomLeft = self.colorBlueBottomRight;
            self.colorBlueTopLeft = self.colorBlueBottomLeft;
            self.colorRedTopLeft = self.colorRedTopLeft * (var9);
            self.colorGreenTopLeft = self.colorGreenTopLeft * (var9);
            self.colorBlueTopLeft = self.colorBlueTopLeft * (var9);
            self.colorRedBottomLeft = self.colorRedBottomLeft * (var10);
            self.colorGreenBottomLeft = self.colorGreenBottomLeft * (var10);
            self.colorBlueBottomLeft = self.colorBlueBottomLeft * (var10);
            self.colorRedBottomRight = self.colorRedBottomRight * (var11);
            self.colorGreenBottomRight = self.colorGreenBottomRight * (var11);
            self.colorBlueBottomRight = self.colorBlueBottomRight * (var11);
            self.colorRedTopRight = self.colorRedTopRight * (var12);
            self.colorGreenTopRight = self.colorGreenTopRight * (var12);
            self.colorBlueTopRight = self.colorBlueTopRight * (var12);
            self.face_y_pos(
                (var2 as f64),
                (var3 as f64),
                (var4 as f64),
                self.icon(var2, var3, var4, 1),
            );
            var8 = true;
        }
        if self.renderAllFaces || self.should_side(var2, var3, var4 - 1, 2) {
            if self.renderMinZ <= 0.0f64 {
                var4 -= 1;
            }
            self.aoLightValueScratchXZNN = self.ao_light(var2 - 1, var3, var4);
            self.aoLightValueScratchYZNN = self.ao_light(var2, var3 - 1, var4);
            self.aoLightValueScratchYZPN = self.ao_light(var2, var3 + 1, var4);
            self.aoLightValueScratchXZPN = self.ao_light(var2 + 1, var3, var4);
            self.aoBrightnessXZNN = self.mixed(var2 - 1, var3, var4);
            self.aoBrightnessYZNN = self.mixed(var2, var3 - 1, var4);
            self.aoBrightnessYZPN = self.mixed(var2, var3 + 1, var4);
            self.aoBrightnessXZPN = self.mixed(var2 + 1, var3, var4);
            let mut var48: bool = self.can_block_grass(var2 + 1, var3, var4 - 1);
            let mut var53: bool = self.can_block_grass(var2 - 1, var3, var4 - 1);
            let mut var58: bool = self.can_block_grass(var2, var3 + 1, var4 - 1);
            let mut var63: bool = self.can_block_grass(var2, var3 - 1, var4 - 1);
            if !var53 && !var63 {
                self.aoLightValueScratchXYZNNN = self.aoLightValueScratchXZNN;
                self.aoBrightnessXYZNNN = self.aoBrightnessXZNN;
            } else {
                self.aoLightValueScratchXYZNNN = self.ao_light(var2 - 1, var3 - 1, var4);
                self.aoBrightnessXYZNNN = self.mixed(var2 - 1, var3 - 1, var4);
            }
            if !var53 && !var58 {
                self.aoLightValueScratchXYZNPN = self.aoLightValueScratchXZNN;
                self.aoBrightnessXYZNPN = self.aoBrightnessXZNN;
            } else {
                self.aoLightValueScratchXYZNPN = self.ao_light(var2 - 1, var3 + 1, var4);
                self.aoBrightnessXYZNPN = self.mixed(var2 - 1, var3 + 1, var4);
            }
            if !var48 && !var63 {
                self.aoLightValueScratchXYZPNN = self.aoLightValueScratchXZPN;
                self.aoBrightnessXYZPNN = self.aoBrightnessXZPN;
            } else {
                self.aoLightValueScratchXYZPNN = self.ao_light(var2 + 1, var3 - 1, var4);
                self.aoBrightnessXYZPNN = self.mixed(var2 + 1, var3 - 1, var4);
            }
            if !var48 && !var58 {
                self.aoLightValueScratchXYZPPN = self.aoLightValueScratchXZPN;
                self.aoBrightnessXYZPPN = self.aoBrightnessXZPN;
            } else {
                self.aoLightValueScratchXYZPPN = self.ao_light(var2 + 1, var3 + 1, var4);
                self.aoBrightnessXYZPPN = self.mixed(var2 + 1, var3 + 1, var4);
            }
            if self.renderMinZ <= 0.0f64 {
                var4 += 1;
            }
            let mut var68: i32 = var14;
            if self.renderMinZ <= 0.0f64 || !self.is_opaque(var2, var3, var4 - 1) {
                var68 = self.mixed(var2, var3, var4 - 1);
            }
            let mut var73: f32 = self.ao_light(var2, var3, var4 - 1);
            var9 = (self.aoLightValueScratchXZNN
                + self.aoLightValueScratchXYZNPN
                + var73
                + self.aoLightValueScratchYZPN)
                / 4.0f32;
            var10 = (var73
                + self.aoLightValueScratchYZPN
                + self.aoLightValueScratchXZPN
                + self.aoLightValueScratchXYZPPN)
                / 4.0f32;
            var11 = (self.aoLightValueScratchYZNN
                + var73
                + self.aoLightValueScratchXYZPNN
                + self.aoLightValueScratchXZPN)
                / 4.0f32;
            var12 = (self.aoLightValueScratchXYZNNN
                + self.aoLightValueScratchXZNN
                + self.aoLightValueScratchYZNN
                + var73)
                / 4.0f32;
            self.brightnessTopLeft = self.getAoBrightness(
                self.aoBrightnessXZNN,
                self.aoBrightnessXYZNPN,
                self.aoBrightnessYZPN,
                var68,
            );
            self.brightnessBottomLeft = self.getAoBrightness(
                self.aoBrightnessYZPN,
                self.aoBrightnessXZPN,
                self.aoBrightnessXYZPPN,
                var68,
            );
            self.brightnessBottomRight = self.getAoBrightness(
                self.aoBrightnessYZNN,
                self.aoBrightnessXYZPNN,
                self.aoBrightnessXZPN,
                var68,
            );
            self.brightnessTopRight = self.getAoBrightness(
                self.aoBrightnessXYZNNN,
                self.aoBrightnessXZNN,
                self.aoBrightnessYZNN,
                var68,
            );
            if var13 {
                self.colorRedTopRight = var5 * 0.8f32;
                self.colorRedBottomRight = self.colorRedTopRight;
                self.colorRedBottomLeft = self.colorRedBottomRight;
                self.colorRedTopLeft = self.colorRedBottomLeft;
                self.colorGreenTopRight = var6 * 0.8f32;
                self.colorGreenBottomRight = self.colorGreenTopRight;
                self.colorGreenBottomLeft = self.colorGreenBottomRight;
                self.colorGreenTopLeft = self.colorGreenBottomLeft;
                self.colorBlueTopRight = var7 * 0.8f32;
                self.colorBlueBottomRight = self.colorBlueTopRight;
                self.colorBlueBottomLeft = self.colorBlueBottomRight;
                self.colorBlueTopLeft = self.colorBlueBottomLeft;
            } else {
                self.colorRedTopRight = 0.8f32;
                self.colorRedBottomRight = self.colorRedTopRight;
                self.colorRedBottomLeft = self.colorRedBottomRight;
                self.colorRedTopLeft = self.colorRedBottomLeft;
                self.colorGreenTopRight = 0.8f32;
                self.colorGreenBottomRight = self.colorGreenTopRight;
                self.colorGreenBottomLeft = self.colorGreenBottomRight;
                self.colorGreenTopLeft = self.colorGreenBottomLeft;
                self.colorBlueTopRight = 0.8f32;
                self.colorBlueBottomRight = self.colorBlueTopRight;
                self.colorBlueBottomLeft = self.colorBlueBottomRight;
                self.colorBlueTopLeft = self.colorBlueBottomLeft;
            }
            self.colorRedTopLeft = self.colorRedTopLeft * (var9);
            self.colorGreenTopLeft = self.colorGreenTopLeft * (var9);
            self.colorBlueTopLeft = self.colorBlueTopLeft * (var9);
            self.colorRedBottomLeft = self.colorRedBottomLeft * (var10);
            self.colorGreenBottomLeft = self.colorGreenBottomLeft * (var10);
            self.colorBlueBottomLeft = self.colorBlueBottomLeft * (var10);
            self.colorRedBottomRight = self.colorRedBottomRight * (var11);
            self.colorGreenBottomRight = self.colorGreenBottomRight * (var11);
            self.colorBlueBottomRight = self.colorBlueBottomRight * (var11);
            self.colorRedTopRight = self.colorRedTopRight * (var12);
            self.colorGreenTopRight = self.colorGreenTopRight * (var12);
            self.colorBlueTopRight = self.colorBlueTopRight * (var12);
            let mut var22: Icon = self.icon(var2, var3, var4, 2);
            self.face_z_neg((var2 as f64), (var3 as f64), (var4 as f64), var22);
            if fancy() && var22.grass_side && !self.overrideBlockTexture.is_some() {
                self.colorRedTopLeft = self.colorRedTopLeft * (var5);
                self.colorRedBottomLeft = self.colorRedBottomLeft * (var5);
                self.colorRedBottomRight = self.colorRedBottomRight * (var5);
                self.colorRedTopRight = self.colorRedTopRight * (var5);
                self.colorGreenTopLeft = self.colorGreenTopLeft * (var6);
                self.colorGreenBottomLeft = self.colorGreenBottomLeft * (var6);
                self.colorGreenBottomRight = self.colorGreenBottomRight * (var6);
                self.colorGreenTopRight = self.colorGreenTopRight * (var6);
                self.colorBlueTopLeft = self.colorBlueTopLeft * (var7);
                self.colorBlueBottomLeft = self.colorBlueBottomLeft * (var7);
                self.colorBlueBottomRight = self.colorBlueBottomRight * (var7);
                self.colorBlueTopRight = self.colorBlueTopRight * (var7);
                self.face_z_neg(
                    (var2 as f64),
                    (var3 as f64),
                    (var4 as f64),
                    self.grass_overlay(),
                );
            }
            var8 = true;
        }
        if self.renderAllFaces || self.should_side(var2, var3, var4 + 1, 3) {
            if self.renderMaxZ >= 1.0f64 {
                var4 += 1;
            }
            self.aoLightValueScratchXZNP = self.ao_light(var2 - 1, var3, var4);
            self.aoLightValueScratchXZPP = self.ao_light(var2 + 1, var3, var4);
            self.aoLightValueScratchYZNP = self.ao_light(var2, var3 - 1, var4);
            self.aoLightValueScratchYZPP = self.ao_light(var2, var3 + 1, var4);
            self.aoBrightnessXZNP = self.mixed(var2 - 1, var3, var4);
            self.aoBrightnessXZPP = self.mixed(var2 + 1, var3, var4);
            self.aoBrightnessYZNP = self.mixed(var2, var3 - 1, var4);
            self.aoBrightnessYZPP = self.mixed(var2, var3 + 1, var4);
            let mut var49: bool = self.can_block_grass(var2 + 1, var3, var4 + 1);
            let mut var54: bool = self.can_block_grass(var2 - 1, var3, var4 + 1);
            let mut var59: bool = self.can_block_grass(var2, var3 + 1, var4 + 1);
            let mut var64: bool = self.can_block_grass(var2, var3 - 1, var4 + 1);
            if !var54 && !var64 {
                self.aoLightValueScratchXYZNNP = self.aoLightValueScratchXZNP;
                self.aoBrightnessXYZNNP = self.aoBrightnessXZNP;
            } else {
                self.aoLightValueScratchXYZNNP = self.ao_light(var2 - 1, var3 - 1, var4);
                self.aoBrightnessXYZNNP = self.mixed(var2 - 1, var3 - 1, var4);
            }
            if !var54 && !var59 {
                self.aoLightValueScratchXYZNPP = self.aoLightValueScratchXZNP;
                self.aoBrightnessXYZNPP = self.aoBrightnessXZNP;
            } else {
                self.aoLightValueScratchXYZNPP = self.ao_light(var2 - 1, var3 + 1, var4);
                self.aoBrightnessXYZNPP = self.mixed(var2 - 1, var3 + 1, var4);
            }
            if !var49 && !var64 {
                self.aoLightValueScratchXYZPNP = self.aoLightValueScratchXZPP;
                self.aoBrightnessXYZPNP = self.aoBrightnessXZPP;
            } else {
                self.aoLightValueScratchXYZPNP = self.ao_light(var2 + 1, var3 - 1, var4);
                self.aoBrightnessXYZPNP = self.mixed(var2 + 1, var3 - 1, var4);
            }
            if !var49 && !var59 {
                self.aoLightValueScratchXYZPPP = self.aoLightValueScratchXZPP;
                self.aoBrightnessXYZPPP = self.aoBrightnessXZPP;
            } else {
                self.aoLightValueScratchXYZPPP = self.ao_light(var2 + 1, var3 + 1, var4);
                self.aoBrightnessXYZPPP = self.mixed(var2 + 1, var3 + 1, var4);
            }
            if self.renderMaxZ >= 1.0f64 {
                var4 -= 1;
            }
            let mut var69: i32 = var14;
            if self.renderMaxZ >= 1.0f64 || !self.is_opaque(var2, var3, var4 + 1) {
                var69 = self.mixed(var2, var3, var4 + 1);
            }
            let mut var74: f32 = self.ao_light(var2, var3, var4 + 1);
            var9 = (self.aoLightValueScratchXZNP
                + self.aoLightValueScratchXYZNPP
                + var74
                + self.aoLightValueScratchYZPP)
                / 4.0f32;
            var12 = (var74
                + self.aoLightValueScratchYZPP
                + self.aoLightValueScratchXZPP
                + self.aoLightValueScratchXYZPPP)
                / 4.0f32;
            var11 = (self.aoLightValueScratchYZNP
                + var74
                + self.aoLightValueScratchXYZPNP
                + self.aoLightValueScratchXZPP)
                / 4.0f32;
            var10 = (self.aoLightValueScratchXYZNNP
                + self.aoLightValueScratchXZNP
                + self.aoLightValueScratchYZNP
                + var74)
                / 4.0f32;
            self.brightnessTopLeft = self.getAoBrightness(
                self.aoBrightnessXZNP,
                self.aoBrightnessXYZNPP,
                self.aoBrightnessYZPP,
                var69,
            );
            self.brightnessTopRight = self.getAoBrightness(
                self.aoBrightnessYZPP,
                self.aoBrightnessXZPP,
                self.aoBrightnessXYZPPP,
                var69,
            );
            self.brightnessBottomRight = self.getAoBrightness(
                self.aoBrightnessYZNP,
                self.aoBrightnessXYZPNP,
                self.aoBrightnessXZPP,
                var69,
            );
            self.brightnessBottomLeft = self.getAoBrightness(
                self.aoBrightnessXYZNNP,
                self.aoBrightnessXZNP,
                self.aoBrightnessYZNP,
                var69,
            );
            if var13 {
                self.colorRedTopRight = var5 * 0.8f32;
                self.colorRedBottomRight = self.colorRedTopRight;
                self.colorRedBottomLeft = self.colorRedBottomRight;
                self.colorRedTopLeft = self.colorRedBottomLeft;
                self.colorGreenTopRight = var6 * 0.8f32;
                self.colorGreenBottomRight = self.colorGreenTopRight;
                self.colorGreenBottomLeft = self.colorGreenBottomRight;
                self.colorGreenTopLeft = self.colorGreenBottomLeft;
                self.colorBlueTopRight = var7 * 0.8f32;
                self.colorBlueBottomRight = self.colorBlueTopRight;
                self.colorBlueBottomLeft = self.colorBlueBottomRight;
                self.colorBlueTopLeft = self.colorBlueBottomLeft;
            } else {
                self.colorRedTopRight = 0.8f32;
                self.colorRedBottomRight = self.colorRedTopRight;
                self.colorRedBottomLeft = self.colorRedBottomRight;
                self.colorRedTopLeft = self.colorRedBottomLeft;
                self.colorGreenTopRight = 0.8f32;
                self.colorGreenBottomRight = self.colorGreenTopRight;
                self.colorGreenBottomLeft = self.colorGreenBottomRight;
                self.colorGreenTopLeft = self.colorGreenBottomLeft;
                self.colorBlueTopRight = 0.8f32;
                self.colorBlueBottomRight = self.colorBlueTopRight;
                self.colorBlueBottomLeft = self.colorBlueBottomRight;
                self.colorBlueTopLeft = self.colorBlueBottomLeft;
            }
            self.colorRedTopLeft = self.colorRedTopLeft * (var9);
            self.colorGreenTopLeft = self.colorGreenTopLeft * (var9);
            self.colorBlueTopLeft = self.colorBlueTopLeft * (var9);
            self.colorRedBottomLeft = self.colorRedBottomLeft * (var10);
            self.colorGreenBottomLeft = self.colorGreenBottomLeft * (var10);
            self.colorBlueBottomLeft = self.colorBlueBottomLeft * (var10);
            self.colorRedBottomRight = self.colorRedBottomRight * (var11);
            self.colorGreenBottomRight = self.colorGreenBottomRight * (var11);
            self.colorBlueBottomRight = self.colorBlueBottomRight * (var11);
            self.colorRedTopRight = self.colorRedTopRight * (var12);
            self.colorGreenTopRight = self.colorGreenTopRight * (var12);
            self.colorBlueTopRight = self.colorBlueTopRight * (var12);
            let mut var77: Icon = self.icon(var2, var3, var4, 3);
            self.face_z_pos(
                (var2 as f64),
                (var3 as f64),
                (var4 as f64),
                self.icon(var2, var3, var4, 3),
            );
            if fancy() && var77.grass_side && !self.overrideBlockTexture.is_some() {
                self.colorRedTopLeft = self.colorRedTopLeft * (var5);
                self.colorRedBottomLeft = self.colorRedBottomLeft * (var5);
                self.colorRedBottomRight = self.colorRedBottomRight * (var5);
                self.colorRedTopRight = self.colorRedTopRight * (var5);
                self.colorGreenTopLeft = self.colorGreenTopLeft * (var6);
                self.colorGreenBottomLeft = self.colorGreenBottomLeft * (var6);
                self.colorGreenBottomRight = self.colorGreenBottomRight * (var6);
                self.colorGreenTopRight = self.colorGreenTopRight * (var6);
                self.colorBlueTopLeft = self.colorBlueTopLeft * (var7);
                self.colorBlueBottomLeft = self.colorBlueBottomLeft * (var7);
                self.colorBlueBottomRight = self.colorBlueBottomRight * (var7);
                self.colorBlueTopRight = self.colorBlueTopRight * (var7);
                self.face_z_pos(
                    (var2 as f64),
                    (var3 as f64),
                    (var4 as f64),
                    self.grass_overlay(),
                );
            }
            var8 = true;
        }
        if self.renderAllFaces || self.should_side(var2 - 1, var3, var4, 4) {
            if self.renderMinX <= 0.0f64 {
                var2 -= 1;
            }
            self.aoLightValueScratchXYNN = self.ao_light(var2, var3 - 1, var4);
            self.aoLightValueScratchXZNN = self.ao_light(var2, var3, var4 - 1);
            self.aoLightValueScratchXZNP = self.ao_light(var2, var3, var4 + 1);
            self.aoLightValueScratchXYNP = self.ao_light(var2, var3 + 1, var4);
            self.aoBrightnessXYNN = self.mixed(var2, var3 - 1, var4);
            self.aoBrightnessXZNN = self.mixed(var2, var3, var4 - 1);
            self.aoBrightnessXZNP = self.mixed(var2, var3, var4 + 1);
            self.aoBrightnessXYNP = self.mixed(var2, var3 + 1, var4);
            let mut var50: bool = self.can_block_grass(var2 - 1, var3 + 1, var4);
            let mut var55: bool = self.can_block_grass(var2 - 1, var3 - 1, var4);
            let mut var60: bool = self.can_block_grass(var2 - 1, var3, var4 - 1);
            let mut var65: bool = self.can_block_grass(var2 - 1, var3, var4 + 1);
            if !var60 && !var55 {
                self.aoLightValueScratchXYZNNN = self.aoLightValueScratchXZNN;
                self.aoBrightnessXYZNNN = self.aoBrightnessXZNN;
            } else {
                self.aoLightValueScratchXYZNNN = self.ao_light(var2, var3 - 1, var4 - 1);
                self.aoBrightnessXYZNNN = self.mixed(var2, var3 - 1, var4 - 1);
            }
            if !var65 && !var55 {
                self.aoLightValueScratchXYZNNP = self.aoLightValueScratchXZNP;
                self.aoBrightnessXYZNNP = self.aoBrightnessXZNP;
            } else {
                self.aoLightValueScratchXYZNNP = self.ao_light(var2, var3 - 1, var4 + 1);
                self.aoBrightnessXYZNNP = self.mixed(var2, var3 - 1, var4 + 1);
            }
            if !var60 && !var50 {
                self.aoLightValueScratchXYZNPN = self.aoLightValueScratchXZNN;
                self.aoBrightnessXYZNPN = self.aoBrightnessXZNN;
            } else {
                self.aoLightValueScratchXYZNPN = self.ao_light(var2, var3 + 1, var4 - 1);
                self.aoBrightnessXYZNPN = self.mixed(var2, var3 + 1, var4 - 1);
            }
            if !var65 && !var50 {
                self.aoLightValueScratchXYZNPP = self.aoLightValueScratchXZNP;
                self.aoBrightnessXYZNPP = self.aoBrightnessXZNP;
            } else {
                self.aoLightValueScratchXYZNPP = self.ao_light(var2, var3 + 1, var4 + 1);
                self.aoBrightnessXYZNPP = self.mixed(var2, var3 + 1, var4 + 1);
            }
            if self.renderMinX <= 0.0f64 {
                var2 += 1;
            }
            let mut var70: i32 = var14;
            if self.renderMinX <= 0.0f64 || !self.is_opaque(var2 - 1, var3, var4) {
                var70 = self.mixed(var2 - 1, var3, var4);
            }
            let mut var75: f32 = self.ao_light(var2 - 1, var3, var4);
            var12 = (self.aoLightValueScratchXYNN
                + self.aoLightValueScratchXYZNNP
                + var75
                + self.aoLightValueScratchXZNP)
                / 4.0f32;
            var9 = (var75
                + self.aoLightValueScratchXZNP
                + self.aoLightValueScratchXYNP
                + self.aoLightValueScratchXYZNPP)
                / 4.0f32;
            var10 = (self.aoLightValueScratchXZNN
                + var75
                + self.aoLightValueScratchXYZNPN
                + self.aoLightValueScratchXYNP)
                / 4.0f32;
            var11 = (self.aoLightValueScratchXYZNNN
                + self.aoLightValueScratchXYNN
                + self.aoLightValueScratchXZNN
                + var75)
                / 4.0f32;
            self.brightnessTopRight = self.getAoBrightness(
                self.aoBrightnessXYNN,
                self.aoBrightnessXYZNNP,
                self.aoBrightnessXZNP,
                var70,
            );
            self.brightnessTopLeft = self.getAoBrightness(
                self.aoBrightnessXZNP,
                self.aoBrightnessXYNP,
                self.aoBrightnessXYZNPP,
                var70,
            );
            self.brightnessBottomLeft = self.getAoBrightness(
                self.aoBrightnessXZNN,
                self.aoBrightnessXYZNPN,
                self.aoBrightnessXYNP,
                var70,
            );
            self.brightnessBottomRight = self.getAoBrightness(
                self.aoBrightnessXYZNNN,
                self.aoBrightnessXYNN,
                self.aoBrightnessXZNN,
                var70,
            );
            if var13 {
                self.colorRedTopRight = var5 * 0.6f32;
                self.colorRedBottomRight = self.colorRedTopRight;
                self.colorRedBottomLeft = self.colorRedBottomRight;
                self.colorRedTopLeft = self.colorRedBottomLeft;
                self.colorGreenTopRight = var6 * 0.6f32;
                self.colorGreenBottomRight = self.colorGreenTopRight;
                self.colorGreenBottomLeft = self.colorGreenBottomRight;
                self.colorGreenTopLeft = self.colorGreenBottomLeft;
                self.colorBlueTopRight = var7 * 0.6f32;
                self.colorBlueBottomRight = self.colorBlueTopRight;
                self.colorBlueBottomLeft = self.colorBlueBottomRight;
                self.colorBlueTopLeft = self.colorBlueBottomLeft;
            } else {
                self.colorRedTopRight = 0.6f32;
                self.colorRedBottomRight = self.colorRedTopRight;
                self.colorRedBottomLeft = self.colorRedBottomRight;
                self.colorRedTopLeft = self.colorRedBottomLeft;
                self.colorGreenTopRight = 0.6f32;
                self.colorGreenBottomRight = self.colorGreenTopRight;
                self.colorGreenBottomLeft = self.colorGreenBottomRight;
                self.colorGreenTopLeft = self.colorGreenBottomLeft;
                self.colorBlueTopRight = 0.6f32;
                self.colorBlueBottomRight = self.colorBlueTopRight;
                self.colorBlueBottomLeft = self.colorBlueBottomRight;
                self.colorBlueTopLeft = self.colorBlueBottomLeft;
            }
            self.colorRedTopLeft = self.colorRedTopLeft * (var9);
            self.colorGreenTopLeft = self.colorGreenTopLeft * (var9);
            self.colorBlueTopLeft = self.colorBlueTopLeft * (var9);
            self.colorRedBottomLeft = self.colorRedBottomLeft * (var10);
            self.colorGreenBottomLeft = self.colorGreenBottomLeft * (var10);
            self.colorBlueBottomLeft = self.colorBlueBottomLeft * (var10);
            self.colorRedBottomRight = self.colorRedBottomRight * (var11);
            self.colorGreenBottomRight = self.colorGreenBottomRight * (var11);
            self.colorBlueBottomRight = self.colorBlueBottomRight * (var11);
            self.colorRedTopRight = self.colorRedTopRight * (var12);
            self.colorGreenTopRight = self.colorGreenTopRight * (var12);
            self.colorBlueTopRight = self.colorBlueTopRight * (var12);
            let mut var78: Icon = self.icon(var2, var3, var4, 4);
            self.face_x_neg((var2 as f64), (var3 as f64), (var4 as f64), var78);
            if fancy() && var78.grass_side && !self.overrideBlockTexture.is_some() {
                self.colorRedTopLeft = self.colorRedTopLeft * (var5);
                self.colorRedBottomLeft = self.colorRedBottomLeft * (var5);
                self.colorRedBottomRight = self.colorRedBottomRight * (var5);
                self.colorRedTopRight = self.colorRedTopRight * (var5);
                self.colorGreenTopLeft = self.colorGreenTopLeft * (var6);
                self.colorGreenBottomLeft = self.colorGreenBottomLeft * (var6);
                self.colorGreenBottomRight = self.colorGreenBottomRight * (var6);
                self.colorGreenTopRight = self.colorGreenTopRight * (var6);
                self.colorBlueTopLeft = self.colorBlueTopLeft * (var7);
                self.colorBlueBottomLeft = self.colorBlueBottomLeft * (var7);
                self.colorBlueBottomRight = self.colorBlueBottomRight * (var7);
                self.colorBlueTopRight = self.colorBlueTopRight * (var7);
                self.face_x_neg(
                    (var2 as f64),
                    (var3 as f64),
                    (var4 as f64),
                    self.grass_overlay(),
                );
            }
            var8 = true;
        }
        if self.renderAllFaces || self.should_side(var2 + 1, var3, var4, 5) {
            if self.renderMaxX >= 1.0f64 {
                var2 += 1;
            }
            self.aoLightValueScratchXYPN = self.ao_light(var2, var3 - 1, var4);
            self.aoLightValueScratchXZPN = self.ao_light(var2, var3, var4 - 1);
            self.aoLightValueScratchXZPP = self.ao_light(var2, var3, var4 + 1);
            self.aoLightValueScratchXYPP = self.ao_light(var2, var3 + 1, var4);
            self.aoBrightnessXYPN = self.mixed(var2, var3 - 1, var4);
            self.aoBrightnessXZPN = self.mixed(var2, var3, var4 - 1);
            self.aoBrightnessXZPP = self.mixed(var2, var3, var4 + 1);
            self.aoBrightnessXYPP = self.mixed(var2, var3 + 1, var4);
            let mut var51: bool = self.can_block_grass(var2 + 1, var3 + 1, var4);
            let mut var56: bool = self.can_block_grass(var2 + 1, var3 - 1, var4);
            let mut var61: bool = self.can_block_grass(var2 + 1, var3, var4 + 1);
            let mut var66: bool = self.can_block_grass(var2 + 1, var3, var4 - 1);
            if !var56 && !var66 {
                self.aoLightValueScratchXYZPNN = self.aoLightValueScratchXZPN;
                self.aoBrightnessXYZPNN = self.aoBrightnessXZPN;
            } else {
                self.aoLightValueScratchXYZPNN = self.ao_light(var2, var3 - 1, var4 - 1);
                self.aoBrightnessXYZPNN = self.mixed(var2, var3 - 1, var4 - 1);
            }
            if !var56 && !var61 {
                self.aoLightValueScratchXYZPNP = self.aoLightValueScratchXZPP;
                self.aoBrightnessXYZPNP = self.aoBrightnessXZPP;
            } else {
                self.aoLightValueScratchXYZPNP = self.ao_light(var2, var3 - 1, var4 + 1);
                self.aoBrightnessXYZPNP = self.mixed(var2, var3 - 1, var4 + 1);
            }
            if !var51 && !var66 {
                self.aoLightValueScratchXYZPPN = self.aoLightValueScratchXZPN;
                self.aoBrightnessXYZPPN = self.aoBrightnessXZPN;
            } else {
                self.aoLightValueScratchXYZPPN = self.ao_light(var2, var3 + 1, var4 - 1);
                self.aoBrightnessXYZPPN = self.mixed(var2, var3 + 1, var4 - 1);
            }
            if !var51 && !var61 {
                self.aoLightValueScratchXYZPPP = self.aoLightValueScratchXZPP;
                self.aoBrightnessXYZPPP = self.aoBrightnessXZPP;
            } else {
                self.aoLightValueScratchXYZPPP = self.ao_light(var2, var3 + 1, var4 + 1);
                self.aoBrightnessXYZPPP = self.mixed(var2, var3 + 1, var4 + 1);
            }
            if self.renderMaxX >= 1.0f64 {
                var2 -= 1;
            }
            let mut var71: i32 = var14;
            if self.renderMaxX >= 1.0f64 || !self.is_opaque(var2 + 1, var3, var4) {
                var71 = self.mixed(var2 + 1, var3, var4);
            }
            let mut var76: f32 = self.ao_light(var2 + 1, var3, var4);
            var9 = (self.aoLightValueScratchXYPN
                + self.aoLightValueScratchXYZPNP
                + var76
                + self.aoLightValueScratchXZPP)
                / 4.0f32;
            var10 = (self.aoLightValueScratchXYZPNN
                + self.aoLightValueScratchXYPN
                + self.aoLightValueScratchXZPN
                + var76)
                / 4.0f32;
            var11 = (self.aoLightValueScratchXZPN
                + var76
                + self.aoLightValueScratchXYZPPN
                + self.aoLightValueScratchXYPP)
                / 4.0f32;
            var12 = (var76
                + self.aoLightValueScratchXZPP
                + self.aoLightValueScratchXYPP
                + self.aoLightValueScratchXYZPPP)
                / 4.0f32;
            self.brightnessTopLeft = self.getAoBrightness(
                self.aoBrightnessXYPN,
                self.aoBrightnessXYZPNP,
                self.aoBrightnessXZPP,
                var71,
            );
            self.brightnessTopRight = self.getAoBrightness(
                self.aoBrightnessXZPP,
                self.aoBrightnessXYPP,
                self.aoBrightnessXYZPPP,
                var71,
            );
            self.brightnessBottomRight = self.getAoBrightness(
                self.aoBrightnessXZPN,
                self.aoBrightnessXYZPPN,
                self.aoBrightnessXYPP,
                var71,
            );
            self.brightnessBottomLeft = self.getAoBrightness(
                self.aoBrightnessXYZPNN,
                self.aoBrightnessXYPN,
                self.aoBrightnessXZPN,
                var71,
            );
            if var13 {
                self.colorRedTopRight = var5 * 0.6f32;
                self.colorRedBottomRight = self.colorRedTopRight;
                self.colorRedBottomLeft = self.colorRedBottomRight;
                self.colorRedTopLeft = self.colorRedBottomLeft;
                self.colorGreenTopRight = var6 * 0.6f32;
                self.colorGreenBottomRight = self.colorGreenTopRight;
                self.colorGreenBottomLeft = self.colorGreenBottomRight;
                self.colorGreenTopLeft = self.colorGreenBottomLeft;
                self.colorBlueTopRight = var7 * 0.6f32;
                self.colorBlueBottomRight = self.colorBlueTopRight;
                self.colorBlueBottomLeft = self.colorBlueBottomRight;
                self.colorBlueTopLeft = self.colorBlueBottomLeft;
            } else {
                self.colorRedTopRight = 0.6f32;
                self.colorRedBottomRight = self.colorRedTopRight;
                self.colorRedBottomLeft = self.colorRedBottomRight;
                self.colorRedTopLeft = self.colorRedBottomLeft;
                self.colorGreenTopRight = 0.6f32;
                self.colorGreenBottomRight = self.colorGreenTopRight;
                self.colorGreenBottomLeft = self.colorGreenBottomRight;
                self.colorGreenTopLeft = self.colorGreenBottomLeft;
                self.colorBlueTopRight = 0.6f32;
                self.colorBlueBottomRight = self.colorBlueTopRight;
                self.colorBlueBottomLeft = self.colorBlueBottomRight;
                self.colorBlueTopLeft = self.colorBlueBottomLeft;
            }
            self.colorRedTopLeft = self.colorRedTopLeft * (var9);
            self.colorGreenTopLeft = self.colorGreenTopLeft * (var9);
            self.colorBlueTopLeft = self.colorBlueTopLeft * (var9);
            self.colorRedBottomLeft = self.colorRedBottomLeft * (var10);
            self.colorGreenBottomLeft = self.colorGreenBottomLeft * (var10);
            self.colorBlueBottomLeft = self.colorBlueBottomLeft * (var10);
            self.colorRedBottomRight = self.colorRedBottomRight * (var11);
            self.colorGreenBottomRight = self.colorGreenBottomRight * (var11);
            self.colorBlueBottomRight = self.colorBlueBottomRight * (var11);
            self.colorRedTopRight = self.colorRedTopRight * (var12);
            self.colorGreenTopRight = self.colorGreenTopRight * (var12);
            self.colorBlueTopRight = self.colorBlueTopRight * (var12);
            let mut var79: Icon = self.icon(var2, var3, var4, 5);
            self.face_x_pos((var2 as f64), (var3 as f64), (var4 as f64), var79);
            if fancy() && var79.grass_side && !self.overrideBlockTexture.is_some() {
                self.colorRedTopLeft = self.colorRedTopLeft * (var5);
                self.colorRedBottomLeft = self.colorRedBottomLeft * (var5);
                self.colorRedBottomRight = self.colorRedBottomRight * (var5);
                self.colorRedTopRight = self.colorRedTopRight * (var5);
                self.colorGreenTopLeft = self.colorGreenTopLeft * (var6);
                self.colorGreenBottomLeft = self.colorGreenBottomLeft * (var6);
                self.colorGreenBottomRight = self.colorGreenBottomRight * (var6);
                self.colorGreenTopRight = self.colorGreenTopRight * (var6);
                self.colorBlueTopLeft = self.colorBlueTopLeft * (var7);
                self.colorBlueBottomLeft = self.colorBlueBottomLeft * (var7);
                self.colorBlueBottomRight = self.colorBlueBottomRight * (var7);
                self.colorBlueTopRight = self.colorBlueTopRight * (var7);
                self.face_x_pos(
                    (var2 as f64),
                    (var3 as f64),
                    (var4 as f64),
                    self.grass_overlay(),
                );
            }
            var8 = true;
        }
        self.enableAO = false;
        return var8;
    }

    /// `RenderBlocks.renderStandardBlockWithAmbientOcclusionPartial`
    #[allow(
        unused_assignments,
        unused_mut,
        unused_variables,
        unused_parens,
        clippy::all
    )]
    pub fn std_ao_partial(
        &mut self,
        mut var2: i32,
        mut var3: i32,
        mut var4: i32,
        var5: f32,
        var6: f32,
        var7: f32,
    ) -> bool {
        self.enableAO = true;
        let mut var8: bool = false;
        let mut var9: f32 = 0.0f32;
        let mut var10: f32 = 0.0f32;
        let mut var11: f32 = 0.0f32;
        let mut var12: f32 = 0.0f32;
        let mut var13: bool = true;
        let mut var14: i32 = self.mixed(var2, var3, var4);
        self.bright = 983055;
        if self.is_grass_top() {
            var13 = false;
        } else if self.overrideBlockTexture.is_some() {
            var13 = false;
        }
        if self.renderAllFaces || self.should_side(var2, var3 - 1, var4, 0) {
            if self.renderMinY <= 0.0f64 {
                var3 -= 1;
            }
            self.aoBrightnessXYNN = self.mixed(var2 - 1, var3, var4);
            self.aoBrightnessYZNN = self.mixed(var2, var3, var4 - 1);
            self.aoBrightnessYZNP = self.mixed(var2, var3, var4 + 1);
            self.aoBrightnessXYPN = self.mixed(var2 + 1, var3, var4);
            self.aoLightValueScratchXYNN = self.ao_light(var2 - 1, var3, var4);
            self.aoLightValueScratchYZNN = self.ao_light(var2, var3, var4 - 1);
            self.aoLightValueScratchYZNP = self.ao_light(var2, var3, var4 + 1);
            self.aoLightValueScratchXYPN = self.ao_light(var2 + 1, var3, var4);
            let mut var16: bool = self.can_block_grass(var2 + 1, var3 - 1, var4);
            let mut var17: bool = self.can_block_grass(var2 - 1, var3 - 1, var4);
            let mut var18: bool = self.can_block_grass(var2, var3 - 1, var4 + 1);
            let mut var19: bool = self.can_block_grass(var2, var3 - 1, var4 - 1);
            if !var19 && !var17 {
                self.aoLightValueScratchXYZNNN = self.aoLightValueScratchXYNN;
                self.aoBrightnessXYZNNN = self.aoBrightnessXYNN;
            } else {
                self.aoLightValueScratchXYZNNN = self.ao_light(var2 - 1, var3, var4 - 1);
                self.aoBrightnessXYZNNN = self.mixed(var2 - 1, var3, var4 - 1);
            }
            if !var18 && !var17 {
                self.aoLightValueScratchXYZNNP = self.aoLightValueScratchXYNN;
                self.aoBrightnessXYZNNP = self.aoBrightnessXYNN;
            } else {
                self.aoLightValueScratchXYZNNP = self.ao_light(var2 - 1, var3, var4 + 1);
                self.aoBrightnessXYZNNP = self.mixed(var2 - 1, var3, var4 + 1);
            }
            if !var19 && !var16 {
                self.aoLightValueScratchXYZPNN = self.aoLightValueScratchXYPN;
                self.aoBrightnessXYZPNN = self.aoBrightnessXYPN;
            } else {
                self.aoLightValueScratchXYZPNN = self.ao_light(var2 + 1, var3, var4 - 1);
                self.aoBrightnessXYZPNN = self.mixed(var2 + 1, var3, var4 - 1);
            }
            if !var18 && !var16 {
                self.aoLightValueScratchXYZPNP = self.aoLightValueScratchXYPN;
                self.aoBrightnessXYZPNP = self.aoBrightnessXYPN;
            } else {
                self.aoLightValueScratchXYZPNP = self.ao_light(var2 + 1, var3, var4 + 1);
                self.aoBrightnessXYZPNP = self.mixed(var2 + 1, var3, var4 + 1);
            }
            if self.renderMinY <= 0.0f64 {
                var3 += 1;
            }
            let mut var20: i32 = var14;
            if self.renderMinY <= 0.0f64 || !self.is_opaque(var2, var3 - 1, var4) {
                var20 = self.mixed(var2, var3 - 1, var4);
            }
            let mut var21: f32 = self.ao_light(var2, var3 - 1, var4);
            var9 = (self.aoLightValueScratchXYZNNP
                + self.aoLightValueScratchXYNN
                + self.aoLightValueScratchYZNP
                + var21)
                / 4.0f32;
            var12 = (self.aoLightValueScratchYZNP
                + var21
                + self.aoLightValueScratchXYZPNP
                + self.aoLightValueScratchXYPN)
                / 4.0f32;
            var11 = (var21
                + self.aoLightValueScratchYZNN
                + self.aoLightValueScratchXYPN
                + self.aoLightValueScratchXYZPNN)
                / 4.0f32;
            var10 = (self.aoLightValueScratchXYNN
                + self.aoLightValueScratchXYZNNN
                + var21
                + self.aoLightValueScratchYZNN)
                / 4.0f32;
            self.brightnessTopLeft = self.getAoBrightness(
                self.aoBrightnessXYZNNP,
                self.aoBrightnessXYNN,
                self.aoBrightnessYZNP,
                var20,
            );
            self.brightnessTopRight = self.getAoBrightness(
                self.aoBrightnessYZNP,
                self.aoBrightnessXYZPNP,
                self.aoBrightnessXYPN,
                var20,
            );
            self.brightnessBottomRight = self.getAoBrightness(
                self.aoBrightnessYZNN,
                self.aoBrightnessXYPN,
                self.aoBrightnessXYZPNN,
                var20,
            );
            self.brightnessBottomLeft = self.getAoBrightness(
                self.aoBrightnessXYNN,
                self.aoBrightnessXYZNNN,
                self.aoBrightnessYZNN,
                var20,
            );
            if var13 {
                self.colorRedTopRight = var5 * 0.5f32;
                self.colorRedBottomRight = self.colorRedTopRight;
                self.colorRedBottomLeft = self.colorRedBottomRight;
                self.colorRedTopLeft = self.colorRedBottomLeft;
                self.colorGreenTopRight = var6 * 0.5f32;
                self.colorGreenBottomRight = self.colorGreenTopRight;
                self.colorGreenBottomLeft = self.colorGreenBottomRight;
                self.colorGreenTopLeft = self.colorGreenBottomLeft;
                self.colorBlueTopRight = var7 * 0.5f32;
                self.colorBlueBottomRight = self.colorBlueTopRight;
                self.colorBlueBottomLeft = self.colorBlueBottomRight;
                self.colorBlueTopLeft = self.colorBlueBottomLeft;
            } else {
                self.colorRedTopRight = 0.5f32;
                self.colorRedBottomRight = self.colorRedTopRight;
                self.colorRedBottomLeft = self.colorRedBottomRight;
                self.colorRedTopLeft = self.colorRedBottomLeft;
                self.colorGreenTopRight = 0.5f32;
                self.colorGreenBottomRight = self.colorGreenTopRight;
                self.colorGreenBottomLeft = self.colorGreenBottomRight;
                self.colorGreenTopLeft = self.colorGreenBottomLeft;
                self.colorBlueTopRight = 0.5f32;
                self.colorBlueBottomRight = self.colorBlueTopRight;
                self.colorBlueBottomLeft = self.colorBlueBottomRight;
                self.colorBlueTopLeft = self.colorBlueBottomLeft;
            }
            self.colorRedTopLeft = self.colorRedTopLeft * (var9);
            self.colorGreenTopLeft = self.colorGreenTopLeft * (var9);
            self.colorBlueTopLeft = self.colorBlueTopLeft * (var9);
            self.colorRedBottomLeft = self.colorRedBottomLeft * (var10);
            self.colorGreenBottomLeft = self.colorGreenBottomLeft * (var10);
            self.colorBlueBottomLeft = self.colorBlueBottomLeft * (var10);
            self.colorRedBottomRight = self.colorRedBottomRight * (var11);
            self.colorGreenBottomRight = self.colorGreenBottomRight * (var11);
            self.colorBlueBottomRight = self.colorBlueBottomRight * (var11);
            self.colorRedTopRight = self.colorRedTopRight * (var12);
            self.colorGreenTopRight = self.colorGreenTopRight * (var12);
            self.colorBlueTopRight = self.colorBlueTopRight * (var12);
            self.face_y_neg(
                (var2 as f64),
                (var3 as f64),
                (var4 as f64),
                self.icon(var2, var3, var4, 0),
            );
            var8 = true;
        }
        if self.renderAllFaces || self.should_side(var2, var3 + 1, var4, 1) {
            if self.renderMaxY >= 1.0f64 {
                var3 += 1;
            }
            self.aoBrightnessXYNP = self.mixed(var2 - 1, var3, var4);
            self.aoBrightnessXYPP = self.mixed(var2 + 1, var3, var4);
            self.aoBrightnessYZPN = self.mixed(var2, var3, var4 - 1);
            self.aoBrightnessYZPP = self.mixed(var2, var3, var4 + 1);
            self.aoLightValueScratchXYNP = self.ao_light(var2 - 1, var3, var4);
            self.aoLightValueScratchXYPP = self.ao_light(var2 + 1, var3, var4);
            self.aoLightValueScratchYZPN = self.ao_light(var2, var3, var4 - 1);
            self.aoLightValueScratchYZPP = self.ao_light(var2, var3, var4 + 1);
            let mut var54: bool = self.can_block_grass(var2 + 1, var3 + 1, var4);
            let mut var59: bool = self.can_block_grass(var2 - 1, var3 + 1, var4);
            let mut var64: bool = self.can_block_grass(var2, var3 + 1, var4 + 1);
            let mut var69: bool = self.can_block_grass(var2, var3 + 1, var4 - 1);
            if !var69 && !var59 {
                self.aoLightValueScratchXYZNPN = self.aoLightValueScratchXYNP;
                self.aoBrightnessXYZNPN = self.aoBrightnessXYNP;
            } else {
                self.aoLightValueScratchXYZNPN = self.ao_light(var2 - 1, var3, var4 - 1);
                self.aoBrightnessXYZNPN = self.mixed(var2 - 1, var3, var4 - 1);
            }
            if !var69 && !var54 {
                self.aoLightValueScratchXYZPPN = self.aoLightValueScratchXYPP;
                self.aoBrightnessXYZPPN = self.aoBrightnessXYPP;
            } else {
                self.aoLightValueScratchXYZPPN = self.ao_light(var2 + 1, var3, var4 - 1);
                self.aoBrightnessXYZPPN = self.mixed(var2 + 1, var3, var4 - 1);
            }
            if !var64 && !var59 {
                self.aoLightValueScratchXYZNPP = self.aoLightValueScratchXYNP;
                self.aoBrightnessXYZNPP = self.aoBrightnessXYNP;
            } else {
                self.aoLightValueScratchXYZNPP = self.ao_light(var2 - 1, var3, var4 + 1);
                self.aoBrightnessXYZNPP = self.mixed(var2 - 1, var3, var4 + 1);
            }
            if !var64 && !var54 {
                self.aoLightValueScratchXYZPPP = self.aoLightValueScratchXYPP;
                self.aoBrightnessXYZPPP = self.aoBrightnessXYPP;
            } else {
                self.aoLightValueScratchXYZPPP = self.ao_light(var2 + 1, var3, var4 + 1);
                self.aoBrightnessXYZPPP = self.mixed(var2 + 1, var3, var4 + 1);
            }
            if self.renderMaxY >= 1.0f64 {
                var3 -= 1;
            }
            let mut var74: i32 = var14;
            if self.renderMaxY >= 1.0f64 || !self.is_opaque(var2, var3 + 1, var4) {
                var74 = self.mixed(var2, var3 + 1, var4);
            }
            let mut var79: f32 = self.ao_light(var2, var3 + 1, var4);
            var12 = (self.aoLightValueScratchXYZNPP
                + self.aoLightValueScratchXYNP
                + self.aoLightValueScratchYZPP
                + var79)
                / 4.0f32;
            var9 = (self.aoLightValueScratchYZPP
                + var79
                + self.aoLightValueScratchXYZPPP
                + self.aoLightValueScratchXYPP)
                / 4.0f32;
            var10 = (var79
                + self.aoLightValueScratchYZPN
                + self.aoLightValueScratchXYPP
                + self.aoLightValueScratchXYZPPN)
                / 4.0f32;
            var11 = (self.aoLightValueScratchXYNP
                + self.aoLightValueScratchXYZNPN
                + var79
                + self.aoLightValueScratchYZPN)
                / 4.0f32;
            self.brightnessTopRight = self.getAoBrightness(
                self.aoBrightnessXYZNPP,
                self.aoBrightnessXYNP,
                self.aoBrightnessYZPP,
                var74,
            );
            self.brightnessTopLeft = self.getAoBrightness(
                self.aoBrightnessYZPP,
                self.aoBrightnessXYZPPP,
                self.aoBrightnessXYPP,
                var74,
            );
            self.brightnessBottomLeft = self.getAoBrightness(
                self.aoBrightnessYZPN,
                self.aoBrightnessXYPP,
                self.aoBrightnessXYZPPN,
                var74,
            );
            self.brightnessBottomRight = self.getAoBrightness(
                self.aoBrightnessXYNP,
                self.aoBrightnessXYZNPN,
                self.aoBrightnessYZPN,
                var74,
            );
            self.colorRedTopRight = var5;
            self.colorRedBottomRight = self.colorRedTopRight;
            self.colorRedBottomLeft = self.colorRedBottomRight;
            self.colorRedTopLeft = self.colorRedBottomLeft;
            self.colorGreenTopRight = var6;
            self.colorGreenBottomRight = self.colorGreenTopRight;
            self.colorGreenBottomLeft = self.colorGreenBottomRight;
            self.colorGreenTopLeft = self.colorGreenBottomLeft;
            self.colorBlueTopRight = var7;
            self.colorBlueBottomRight = self.colorBlueTopRight;
            self.colorBlueBottomLeft = self.colorBlueBottomRight;
            self.colorBlueTopLeft = self.colorBlueBottomLeft;
            self.colorRedTopLeft = self.colorRedTopLeft * (var9);
            self.colorGreenTopLeft = self.colorGreenTopLeft * (var9);
            self.colorBlueTopLeft = self.colorBlueTopLeft * (var9);
            self.colorRedBottomLeft = self.colorRedBottomLeft * (var10);
            self.colorGreenBottomLeft = self.colorGreenBottomLeft * (var10);
            self.colorBlueBottomLeft = self.colorBlueBottomLeft * (var10);
            self.colorRedBottomRight = self.colorRedBottomRight * (var11);
            self.colorGreenBottomRight = self.colorGreenBottomRight * (var11);
            self.colorBlueBottomRight = self.colorBlueBottomRight * (var11);
            self.colorRedTopRight = self.colorRedTopRight * (var12);
            self.colorGreenTopRight = self.colorGreenTopRight * (var12);
            self.colorBlueTopRight = self.colorBlueTopRight * (var12);
            self.face_y_pos(
                (var2 as f64),
                (var3 as f64),
                (var4 as f64),
                self.icon(var2, var3, var4, 1),
            );
            var8 = true;
        }
        if self.renderAllFaces || self.should_side(var2, var3, var4 - 1, 2) {
            if self.renderMinZ <= 0.0f64 {
                var4 -= 1;
            }
            self.aoLightValueScratchXZNN = self.ao_light(var2 - 1, var3, var4);
            self.aoLightValueScratchYZNN = self.ao_light(var2, var3 - 1, var4);
            self.aoLightValueScratchYZPN = self.ao_light(var2, var3 + 1, var4);
            self.aoLightValueScratchXZPN = self.ao_light(var2 + 1, var3, var4);
            self.aoBrightnessXZNN = self.mixed(var2 - 1, var3, var4);
            self.aoBrightnessYZNN = self.mixed(var2, var3 - 1, var4);
            self.aoBrightnessYZPN = self.mixed(var2, var3 + 1, var4);
            self.aoBrightnessXZPN = self.mixed(var2 + 1, var3, var4);
            let mut var55: bool = self.can_block_grass(var2 + 1, var3, var4 - 1);
            let mut var60: bool = self.can_block_grass(var2 - 1, var3, var4 - 1);
            let mut var65: bool = self.can_block_grass(var2, var3 + 1, var4 - 1);
            let mut var70: bool = self.can_block_grass(var2, var3 - 1, var4 - 1);
            if !var60 && !var70 {
                self.aoLightValueScratchXYZNNN = self.aoLightValueScratchXZNN;
                self.aoBrightnessXYZNNN = self.aoBrightnessXZNN;
            } else {
                self.aoLightValueScratchXYZNNN = self.ao_light(var2 - 1, var3 - 1, var4);
                self.aoBrightnessXYZNNN = self.mixed(var2 - 1, var3 - 1, var4);
            }
            if !var60 && !var65 {
                self.aoLightValueScratchXYZNPN = self.aoLightValueScratchXZNN;
                self.aoBrightnessXYZNPN = self.aoBrightnessXZNN;
            } else {
                self.aoLightValueScratchXYZNPN = self.ao_light(var2 - 1, var3 + 1, var4);
                self.aoBrightnessXYZNPN = self.mixed(var2 - 1, var3 + 1, var4);
            }
            if !var55 && !var70 {
                self.aoLightValueScratchXYZPNN = self.aoLightValueScratchXZPN;
                self.aoBrightnessXYZPNN = self.aoBrightnessXZPN;
            } else {
                self.aoLightValueScratchXYZPNN = self.ao_light(var2 + 1, var3 - 1, var4);
                self.aoBrightnessXYZPNN = self.mixed(var2 + 1, var3 - 1, var4);
            }
            if !var55 && !var65 {
                self.aoLightValueScratchXYZPPN = self.aoLightValueScratchXZPN;
                self.aoBrightnessXYZPPN = self.aoBrightnessXZPN;
            } else {
                self.aoLightValueScratchXYZPPN = self.ao_light(var2 + 1, var3 + 1, var4);
                self.aoBrightnessXYZPPN = self.mixed(var2 + 1, var3 + 1, var4);
            }
            if self.renderMinZ <= 0.0f64 {
                var4 += 1;
            }
            let mut var75: i32 = var14;
            if self.renderMinZ <= 0.0f64 || !self.is_opaque(var2, var3, var4 - 1) {
                var75 = self.mixed(var2, var3, var4 - 1);
            }
            let mut var80: f32 = self.ao_light(var2, var3, var4 - 1);
            let mut var22: f32 = (self.aoLightValueScratchXZNN
                + self.aoLightValueScratchXYZNPN
                + var80
                + self.aoLightValueScratchYZPN)
                / 4.0f32;
            let mut var23: f32 = (var80
                + self.aoLightValueScratchYZPN
                + self.aoLightValueScratchXZPN
                + self.aoLightValueScratchXYZPPN)
                / 4.0f32;
            let mut var24: f32 = (self.aoLightValueScratchYZNN
                + var80
                + self.aoLightValueScratchXYZPNN
                + self.aoLightValueScratchXZPN)
                / 4.0f32;
            let mut var25: f32 = (self.aoLightValueScratchXYZNNN
                + self.aoLightValueScratchXZNN
                + self.aoLightValueScratchYZNN
                + var80)
                / 4.0f32;
            var9 = (((var22 as f64) * self.renderMaxY * (1.0f64 - self.renderMinX)
                + (var23 as f64) * self.renderMaxY * self.renderMinX
                + (var24 as f64) * (1.0f64 - self.renderMaxY) * self.renderMinX
                + (var25 as f64) * (1.0f64 - self.renderMaxY) * (1.0f64 - self.renderMinX))
                as f32);
            var10 = (((var22 as f64) * self.renderMaxY * (1.0f64 - self.renderMaxX)
                + (var23 as f64) * self.renderMaxY * self.renderMaxX
                + (var24 as f64) * (1.0f64 - self.renderMaxY) * self.renderMaxX
                + (var25 as f64) * (1.0f64 - self.renderMaxY) * (1.0f64 - self.renderMaxX))
                as f32);
            var11 = (((var22 as f64) * self.renderMinY * (1.0f64 - self.renderMaxX)
                + (var23 as f64) * self.renderMinY * self.renderMaxX
                + (var24 as f64) * (1.0f64 - self.renderMinY) * self.renderMaxX
                + (var25 as f64) * (1.0f64 - self.renderMinY) * (1.0f64 - self.renderMaxX))
                as f32);
            var12 = (((var22 as f64) * self.renderMinY * (1.0f64 - self.renderMinX)
                + (var23 as f64) * self.renderMinY * self.renderMinX
                + (var24 as f64) * (1.0f64 - self.renderMinY) * self.renderMinX
                + (var25 as f64) * (1.0f64 - self.renderMinY) * (1.0f64 - self.renderMinX))
                as f32);
            let mut var26: i32 = self.getAoBrightness(
                self.aoBrightnessXZNN,
                self.aoBrightnessXYZNPN,
                self.aoBrightnessYZPN,
                var75,
            );
            let mut var27: i32 = self.getAoBrightness(
                self.aoBrightnessYZPN,
                self.aoBrightnessXZPN,
                self.aoBrightnessXYZPPN,
                var75,
            );
            let mut var28: i32 = self.getAoBrightness(
                self.aoBrightnessYZNN,
                self.aoBrightnessXYZPNN,
                self.aoBrightnessXZPN,
                var75,
            );
            let mut var29: i32 = self.getAoBrightness(
                self.aoBrightnessXYZNNN,
                self.aoBrightnessXZNN,
                self.aoBrightnessYZNN,
                var75,
            );
            self.brightnessTopLeft = self.mixAoBrightness(
                var26,
                var27,
                var28,
                var29,
                self.renderMaxY * (1.0f64 - self.renderMinX),
                self.renderMaxY * self.renderMinX,
                (1.0f64 - self.renderMaxY) * self.renderMinX,
                (1.0f64 - self.renderMaxY) * (1.0f64 - self.renderMinX),
            );
            self.brightnessBottomLeft = self.mixAoBrightness(
                var26,
                var27,
                var28,
                var29,
                self.renderMaxY * (1.0f64 - self.renderMaxX),
                self.renderMaxY * self.renderMaxX,
                (1.0f64 - self.renderMaxY) * self.renderMaxX,
                (1.0f64 - self.renderMaxY) * (1.0f64 - self.renderMaxX),
            );
            self.brightnessBottomRight = self.mixAoBrightness(
                var26,
                var27,
                var28,
                var29,
                self.renderMinY * (1.0f64 - self.renderMaxX),
                self.renderMinY * self.renderMaxX,
                (1.0f64 - self.renderMinY) * self.renderMaxX,
                (1.0f64 - self.renderMinY) * (1.0f64 - self.renderMaxX),
            );
            self.brightnessTopRight = self.mixAoBrightness(
                var26,
                var27,
                var28,
                var29,
                self.renderMinY * (1.0f64 - self.renderMinX),
                self.renderMinY * self.renderMinX,
                (1.0f64 - self.renderMinY) * self.renderMinX,
                (1.0f64 - self.renderMinY) * (1.0f64 - self.renderMinX),
            );
            if var13 {
                self.colorRedTopRight = var5 * 0.8f32;
                self.colorRedBottomRight = self.colorRedTopRight;
                self.colorRedBottomLeft = self.colorRedBottomRight;
                self.colorRedTopLeft = self.colorRedBottomLeft;
                self.colorGreenTopRight = var6 * 0.8f32;
                self.colorGreenBottomRight = self.colorGreenTopRight;
                self.colorGreenBottomLeft = self.colorGreenBottomRight;
                self.colorGreenTopLeft = self.colorGreenBottomLeft;
                self.colorBlueTopRight = var7 * 0.8f32;
                self.colorBlueBottomRight = self.colorBlueTopRight;
                self.colorBlueBottomLeft = self.colorBlueBottomRight;
                self.colorBlueTopLeft = self.colorBlueBottomLeft;
            } else {
                self.colorRedTopRight = 0.8f32;
                self.colorRedBottomRight = self.colorRedTopRight;
                self.colorRedBottomLeft = self.colorRedBottomRight;
                self.colorRedTopLeft = self.colorRedBottomLeft;
                self.colorGreenTopRight = 0.8f32;
                self.colorGreenBottomRight = self.colorGreenTopRight;
                self.colorGreenBottomLeft = self.colorGreenBottomRight;
                self.colorGreenTopLeft = self.colorGreenBottomLeft;
                self.colorBlueTopRight = 0.8f32;
                self.colorBlueBottomRight = self.colorBlueTopRight;
                self.colorBlueBottomLeft = self.colorBlueBottomRight;
                self.colorBlueTopLeft = self.colorBlueBottomLeft;
            }
            self.colorRedTopLeft = self.colorRedTopLeft * (var9);
            self.colorGreenTopLeft = self.colorGreenTopLeft * (var9);
            self.colorBlueTopLeft = self.colorBlueTopLeft * (var9);
            self.colorRedBottomLeft = self.colorRedBottomLeft * (var10);
            self.colorGreenBottomLeft = self.colorGreenBottomLeft * (var10);
            self.colorBlueBottomLeft = self.colorBlueBottomLeft * (var10);
            self.colorRedBottomRight = self.colorRedBottomRight * (var11);
            self.colorGreenBottomRight = self.colorGreenBottomRight * (var11);
            self.colorBlueBottomRight = self.colorBlueBottomRight * (var11);
            self.colorRedTopRight = self.colorRedTopRight * (var12);
            self.colorGreenTopRight = self.colorGreenTopRight * (var12);
            self.colorBlueTopRight = self.colorBlueTopRight * (var12);
            let mut var84: Icon = self.icon(var2, var3, var4, 2);
            self.face_z_neg((var2 as f64), (var3 as f64), (var4 as f64), var84);
            if fancy() && var84.grass_side && !self.overrideBlockTexture.is_some() {
                self.colorRedTopLeft = self.colorRedTopLeft * (var5);
                self.colorRedBottomLeft = self.colorRedBottomLeft * (var5);
                self.colorRedBottomRight = self.colorRedBottomRight * (var5);
                self.colorRedTopRight = self.colorRedTopRight * (var5);
                self.colorGreenTopLeft = self.colorGreenTopLeft * (var6);
                self.colorGreenBottomLeft = self.colorGreenBottomLeft * (var6);
                self.colorGreenBottomRight = self.colorGreenBottomRight * (var6);
                self.colorGreenTopRight = self.colorGreenTopRight * (var6);
                self.colorBlueTopLeft = self.colorBlueTopLeft * (var7);
                self.colorBlueBottomLeft = self.colorBlueBottomLeft * (var7);
                self.colorBlueBottomRight = self.colorBlueBottomRight * (var7);
                self.colorBlueTopRight = self.colorBlueTopRight * (var7);
                self.face_z_neg(
                    (var2 as f64),
                    (var3 as f64),
                    (var4 as f64),
                    self.grass_overlay(),
                );
            }
            var8 = true;
        }
        if self.renderAllFaces || self.should_side(var2, var3, var4 + 1, 3) {
            if self.renderMaxZ >= 1.0f64 {
                var4 += 1;
            }
            self.aoLightValueScratchXZNP = self.ao_light(var2 - 1, var3, var4);
            self.aoLightValueScratchXZPP = self.ao_light(var2 + 1, var3, var4);
            self.aoLightValueScratchYZNP = self.ao_light(var2, var3 - 1, var4);
            self.aoLightValueScratchYZPP = self.ao_light(var2, var3 + 1, var4);
            self.aoBrightnessXZNP = self.mixed(var2 - 1, var3, var4);
            self.aoBrightnessXZPP = self.mixed(var2 + 1, var3, var4);
            self.aoBrightnessYZNP = self.mixed(var2, var3 - 1, var4);
            self.aoBrightnessYZPP = self.mixed(var2, var3 + 1, var4);
            let mut var56: bool = self.can_block_grass(var2 + 1, var3, var4 + 1);
            let mut var61: bool = self.can_block_grass(var2 - 1, var3, var4 + 1);
            let mut var66: bool = self.can_block_grass(var2, var3 + 1, var4 + 1);
            let mut var71: bool = self.can_block_grass(var2, var3 - 1, var4 + 1);
            if !var61 && !var71 {
                self.aoLightValueScratchXYZNNP = self.aoLightValueScratchXZNP;
                self.aoBrightnessXYZNNP = self.aoBrightnessXZNP;
            } else {
                self.aoLightValueScratchXYZNNP = self.ao_light(var2 - 1, var3 - 1, var4);
                self.aoBrightnessXYZNNP = self.mixed(var2 - 1, var3 - 1, var4);
            }
            if !var61 && !var66 {
                self.aoLightValueScratchXYZNPP = self.aoLightValueScratchXZNP;
                self.aoBrightnessXYZNPP = self.aoBrightnessXZNP;
            } else {
                self.aoLightValueScratchXYZNPP = self.ao_light(var2 - 1, var3 + 1, var4);
                self.aoBrightnessXYZNPP = self.mixed(var2 - 1, var3 + 1, var4);
            }
            if !var56 && !var71 {
                self.aoLightValueScratchXYZPNP = self.aoLightValueScratchXZPP;
                self.aoBrightnessXYZPNP = self.aoBrightnessXZPP;
            } else {
                self.aoLightValueScratchXYZPNP = self.ao_light(var2 + 1, var3 - 1, var4);
                self.aoBrightnessXYZPNP = self.mixed(var2 + 1, var3 - 1, var4);
            }
            if !var56 && !var66 {
                self.aoLightValueScratchXYZPPP = self.aoLightValueScratchXZPP;
                self.aoBrightnessXYZPPP = self.aoBrightnessXZPP;
            } else {
                self.aoLightValueScratchXYZPPP = self.ao_light(var2 + 1, var3 + 1, var4);
                self.aoBrightnessXYZPPP = self.mixed(var2 + 1, var3 + 1, var4);
            }
            if self.renderMaxZ >= 1.0f64 {
                var4 -= 1;
            }
            let mut var76: i32 = var14;
            if self.renderMaxZ >= 1.0f64 || !self.is_opaque(var2, var3, var4 + 1) {
                var76 = self.mixed(var2, var3, var4 + 1);
            }
            let mut var81: f32 = self.ao_light(var2, var3, var4 + 1);
            let mut var85: f32 = (self.aoLightValueScratchXZNP
                + self.aoLightValueScratchXYZNPP
                + var81
                + self.aoLightValueScratchYZPP)
                / 4.0f32;
            let mut var91: f32 = (var81
                + self.aoLightValueScratchYZPP
                + self.aoLightValueScratchXZPP
                + self.aoLightValueScratchXYZPPP)
                / 4.0f32;
            let mut var94: f32 = (self.aoLightValueScratchYZNP
                + var81
                + self.aoLightValueScratchXYZPNP
                + self.aoLightValueScratchXZPP)
                / 4.0f32;
            let mut var97: f32 = (self.aoLightValueScratchXYZNNP
                + self.aoLightValueScratchXZNP
                + self.aoLightValueScratchYZNP
                + var81)
                / 4.0f32;
            var9 = (((var85 as f64) * self.renderMaxY * (1.0f64 - self.renderMinX)
                + (var91 as f64) * self.renderMaxY * self.renderMinX
                + (var94 as f64) * (1.0f64 - self.renderMaxY) * self.renderMinX
                + (var97 as f64) * (1.0f64 - self.renderMaxY) * (1.0f64 - self.renderMinX))
                as f32);
            var10 = (((var85 as f64) * self.renderMinY * (1.0f64 - self.renderMinX)
                + (var91 as f64) * self.renderMinY * self.renderMinX
                + (var94 as f64) * (1.0f64 - self.renderMinY) * self.renderMinX
                + (var97 as f64) * (1.0f64 - self.renderMinY) * (1.0f64 - self.renderMinX))
                as f32);
            var11 = (((var85 as f64) * self.renderMinY * (1.0f64 - self.renderMaxX)
                + (var91 as f64) * self.renderMinY * self.renderMaxX
                + (var94 as f64) * (1.0f64 - self.renderMinY) * self.renderMaxX
                + (var97 as f64) * (1.0f64 - self.renderMinY) * (1.0f64 - self.renderMaxX))
                as f32);
            var12 = (((var85 as f64) * self.renderMaxY * (1.0f64 - self.renderMaxX)
                + (var91 as f64) * self.renderMaxY * self.renderMaxX
                + (var94 as f64) * (1.0f64 - self.renderMaxY) * self.renderMaxX
                + (var97 as f64) * (1.0f64 - self.renderMaxY) * (1.0f64 - self.renderMaxX))
                as f32);
            let mut var100: i32 = self.getAoBrightness(
                self.aoBrightnessXZNP,
                self.aoBrightnessXYZNPP,
                self.aoBrightnessYZPP,
                var76,
            );
            let mut var103: i32 = self.getAoBrightness(
                self.aoBrightnessYZPP,
                self.aoBrightnessXZPP,
                self.aoBrightnessXYZPPP,
                var76,
            );
            let mut var106: i32 = self.getAoBrightness(
                self.aoBrightnessYZNP,
                self.aoBrightnessXYZPNP,
                self.aoBrightnessXZPP,
                var76,
            );
            let mut var109: i32 = self.getAoBrightness(
                self.aoBrightnessXYZNNP,
                self.aoBrightnessXZNP,
                self.aoBrightnessYZNP,
                var76,
            );
            self.brightnessTopLeft = self.mixAoBrightness(
                var100,
                var109,
                var106,
                var103,
                self.renderMaxY * (1.0f64 - self.renderMinX),
                (1.0f64 - self.renderMaxY) * (1.0f64 - self.renderMinX),
                (1.0f64 - self.renderMaxY) * self.renderMinX,
                self.renderMaxY * self.renderMinX,
            );
            self.brightnessBottomLeft = self.mixAoBrightness(
                var100,
                var109,
                var106,
                var103,
                self.renderMinY * (1.0f64 - self.renderMinX),
                (1.0f64 - self.renderMinY) * (1.0f64 - self.renderMinX),
                (1.0f64 - self.renderMinY) * self.renderMinX,
                self.renderMinY * self.renderMinX,
            );
            self.brightnessBottomRight = self.mixAoBrightness(
                var100,
                var109,
                var106,
                var103,
                self.renderMinY * (1.0f64 - self.renderMaxX),
                (1.0f64 - self.renderMinY) * (1.0f64 - self.renderMaxX),
                (1.0f64 - self.renderMinY) * self.renderMaxX,
                self.renderMinY * self.renderMaxX,
            );
            self.brightnessTopRight = self.mixAoBrightness(
                var100,
                var109,
                var106,
                var103,
                self.renderMaxY * (1.0f64 - self.renderMaxX),
                (1.0f64 - self.renderMaxY) * (1.0f64 - self.renderMaxX),
                (1.0f64 - self.renderMaxY) * self.renderMaxX,
                self.renderMaxY * self.renderMaxX,
            );
            if var13 {
                self.colorRedTopRight = var5 * 0.8f32;
                self.colorRedBottomRight = self.colorRedTopRight;
                self.colorRedBottomLeft = self.colorRedBottomRight;
                self.colorRedTopLeft = self.colorRedBottomLeft;
                self.colorGreenTopRight = var6 * 0.8f32;
                self.colorGreenBottomRight = self.colorGreenTopRight;
                self.colorGreenBottomLeft = self.colorGreenBottomRight;
                self.colorGreenTopLeft = self.colorGreenBottomLeft;
                self.colorBlueTopRight = var7 * 0.8f32;
                self.colorBlueBottomRight = self.colorBlueTopRight;
                self.colorBlueBottomLeft = self.colorBlueBottomRight;
                self.colorBlueTopLeft = self.colorBlueBottomLeft;
            } else {
                self.colorRedTopRight = 0.8f32;
                self.colorRedBottomRight = self.colorRedTopRight;
                self.colorRedBottomLeft = self.colorRedBottomRight;
                self.colorRedTopLeft = self.colorRedBottomLeft;
                self.colorGreenTopRight = 0.8f32;
                self.colorGreenBottomRight = self.colorGreenTopRight;
                self.colorGreenBottomLeft = self.colorGreenBottomRight;
                self.colorGreenTopLeft = self.colorGreenBottomLeft;
                self.colorBlueTopRight = 0.8f32;
                self.colorBlueBottomRight = self.colorBlueTopRight;
                self.colorBlueBottomLeft = self.colorBlueBottomRight;
                self.colorBlueTopLeft = self.colorBlueBottomLeft;
            }
            self.colorRedTopLeft = self.colorRedTopLeft * (var9);
            self.colorGreenTopLeft = self.colorGreenTopLeft * (var9);
            self.colorBlueTopLeft = self.colorBlueTopLeft * (var9);
            self.colorRedBottomLeft = self.colorRedBottomLeft * (var10);
            self.colorGreenBottomLeft = self.colorGreenBottomLeft * (var10);
            self.colorBlueBottomLeft = self.colorBlueBottomLeft * (var10);
            self.colorRedBottomRight = self.colorRedBottomRight * (var11);
            self.colorGreenBottomRight = self.colorGreenBottomRight * (var11);
            self.colorBlueBottomRight = self.colorBlueBottomRight * (var11);
            self.colorRedTopRight = self.colorRedTopRight * (var12);
            self.colorGreenTopRight = self.colorGreenTopRight * (var12);
            self.colorBlueTopRight = self.colorBlueTopRight * (var12);
            let mut var86: Icon = self.icon(var2, var3, var4, 3);
            self.face_z_pos((var2 as f64), (var3 as f64), (var4 as f64), var86);
            if fancy() && var86.grass_side && !self.overrideBlockTexture.is_some() {
                self.colorRedTopLeft = self.colorRedTopLeft * (var5);
                self.colorRedBottomLeft = self.colorRedBottomLeft * (var5);
                self.colorRedBottomRight = self.colorRedBottomRight * (var5);
                self.colorRedTopRight = self.colorRedTopRight * (var5);
                self.colorGreenTopLeft = self.colorGreenTopLeft * (var6);
                self.colorGreenBottomLeft = self.colorGreenBottomLeft * (var6);
                self.colorGreenBottomRight = self.colorGreenBottomRight * (var6);
                self.colorGreenTopRight = self.colorGreenTopRight * (var6);
                self.colorBlueTopLeft = self.colorBlueTopLeft * (var7);
                self.colorBlueBottomLeft = self.colorBlueBottomLeft * (var7);
                self.colorBlueBottomRight = self.colorBlueBottomRight * (var7);
                self.colorBlueTopRight = self.colorBlueTopRight * (var7);
                self.face_z_pos(
                    (var2 as f64),
                    (var3 as f64),
                    (var4 as f64),
                    self.grass_overlay(),
                );
            }
            var8 = true;
        }
        if self.renderAllFaces || self.should_side(var2 - 1, var3, var4, 4) {
            if self.renderMinX <= 0.0f64 {
                var2 -= 1;
            }
            self.aoLightValueScratchXYNN = self.ao_light(var2, var3 - 1, var4);
            self.aoLightValueScratchXZNN = self.ao_light(var2, var3, var4 - 1);
            self.aoLightValueScratchXZNP = self.ao_light(var2, var3, var4 + 1);
            self.aoLightValueScratchXYNP = self.ao_light(var2, var3 + 1, var4);
            self.aoBrightnessXYNN = self.mixed(var2, var3 - 1, var4);
            self.aoBrightnessXZNN = self.mixed(var2, var3, var4 - 1);
            self.aoBrightnessXZNP = self.mixed(var2, var3, var4 + 1);
            self.aoBrightnessXYNP = self.mixed(var2, var3 + 1, var4);
            let mut var57: bool = self.can_block_grass(var2 - 1, var3 + 1, var4);
            let mut var62: bool = self.can_block_grass(var2 - 1, var3 - 1, var4);
            let mut var67: bool = self.can_block_grass(var2 - 1, var3, var4 - 1);
            let mut var72: bool = self.can_block_grass(var2 - 1, var3, var4 + 1);
            if !var67 && !var62 {
                self.aoLightValueScratchXYZNNN = self.aoLightValueScratchXZNN;
                self.aoBrightnessXYZNNN = self.aoBrightnessXZNN;
            } else {
                self.aoLightValueScratchXYZNNN = self.ao_light(var2, var3 - 1, var4 - 1);
                self.aoBrightnessXYZNNN = self.mixed(var2, var3 - 1, var4 - 1);
            }
            if !var72 && !var62 {
                self.aoLightValueScratchXYZNNP = self.aoLightValueScratchXZNP;
                self.aoBrightnessXYZNNP = self.aoBrightnessXZNP;
            } else {
                self.aoLightValueScratchXYZNNP = self.ao_light(var2, var3 - 1, var4 + 1);
                self.aoBrightnessXYZNNP = self.mixed(var2, var3 - 1, var4 + 1);
            }
            if !var67 && !var57 {
                self.aoLightValueScratchXYZNPN = self.aoLightValueScratchXZNN;
                self.aoBrightnessXYZNPN = self.aoBrightnessXZNN;
            } else {
                self.aoLightValueScratchXYZNPN = self.ao_light(var2, var3 + 1, var4 - 1);
                self.aoBrightnessXYZNPN = self.mixed(var2, var3 + 1, var4 - 1);
            }
            if !var72 && !var57 {
                self.aoLightValueScratchXYZNPP = self.aoLightValueScratchXZNP;
                self.aoBrightnessXYZNPP = self.aoBrightnessXZNP;
            } else {
                self.aoLightValueScratchXYZNPP = self.ao_light(var2, var3 + 1, var4 + 1);
                self.aoBrightnessXYZNPP = self.mixed(var2, var3 + 1, var4 + 1);
            }
            if self.renderMinX <= 0.0f64 {
                var2 += 1;
            }
            let mut var77: i32 = var14;
            if self.renderMinX <= 0.0f64 || !self.is_opaque(var2 - 1, var3, var4) {
                var77 = self.mixed(var2 - 1, var3, var4);
            }
            let mut var82: f32 = self.ao_light(var2 - 1, var3, var4);
            let mut var87: f32 = (self.aoLightValueScratchXYNN
                + self.aoLightValueScratchXYZNNP
                + var82
                + self.aoLightValueScratchXZNP)
                / 4.0f32;
            let mut var92: f32 = (var82
                + self.aoLightValueScratchXZNP
                + self.aoLightValueScratchXYNP
                + self.aoLightValueScratchXYZNPP)
                / 4.0f32;
            let mut var95: f32 = (self.aoLightValueScratchXZNN
                + var82
                + self.aoLightValueScratchXYZNPN
                + self.aoLightValueScratchXYNP)
                / 4.0f32;
            let mut var98: f32 = (self.aoLightValueScratchXYZNNN
                + self.aoLightValueScratchXYNN
                + self.aoLightValueScratchXZNN
                + var82)
                / 4.0f32;
            var9 = (((var92 as f64) * self.renderMaxY * self.renderMaxZ
                + (var95 as f64) * self.renderMaxY * (1.0f64 - self.renderMaxZ)
                + (var98 as f64) * (1.0f64 - self.renderMaxY) * (1.0f64 - self.renderMaxZ)
                + (var87 as f64) * (1.0f64 - self.renderMaxY) * self.renderMaxZ)
                as f32);
            var10 = (((var92 as f64) * self.renderMaxY * self.renderMinZ
                + (var95 as f64) * self.renderMaxY * (1.0f64 - self.renderMinZ)
                + (var98 as f64) * (1.0f64 - self.renderMaxY) * (1.0f64 - self.renderMinZ)
                + (var87 as f64) * (1.0f64 - self.renderMaxY) * self.renderMinZ)
                as f32);
            var11 = (((var92 as f64) * self.renderMinY * self.renderMinZ
                + (var95 as f64) * self.renderMinY * (1.0f64 - self.renderMinZ)
                + (var98 as f64) * (1.0f64 - self.renderMinY) * (1.0f64 - self.renderMinZ)
                + (var87 as f64) * (1.0f64 - self.renderMinY) * self.renderMinZ)
                as f32);
            var12 = (((var92 as f64) * self.renderMinY * self.renderMaxZ
                + (var95 as f64) * self.renderMinY * (1.0f64 - self.renderMaxZ)
                + (var98 as f64) * (1.0f64 - self.renderMinY) * (1.0f64 - self.renderMaxZ)
                + (var87 as f64) * (1.0f64 - self.renderMinY) * self.renderMaxZ)
                as f32);
            let mut var101: i32 = self.getAoBrightness(
                self.aoBrightnessXYNN,
                self.aoBrightnessXYZNNP,
                self.aoBrightnessXZNP,
                var77,
            );
            let mut var104: i32 = self.getAoBrightness(
                self.aoBrightnessXZNP,
                self.aoBrightnessXYNP,
                self.aoBrightnessXYZNPP,
                var77,
            );
            let mut var107: i32 = self.getAoBrightness(
                self.aoBrightnessXZNN,
                self.aoBrightnessXYZNPN,
                self.aoBrightnessXYNP,
                var77,
            );
            let mut var110: i32 = self.getAoBrightness(
                self.aoBrightnessXYZNNN,
                self.aoBrightnessXYNN,
                self.aoBrightnessXZNN,
                var77,
            );
            self.brightnessTopLeft = self.mixAoBrightness(
                var104,
                var107,
                var110,
                var101,
                self.renderMaxY * self.renderMaxZ,
                self.renderMaxY * (1.0f64 - self.renderMaxZ),
                (1.0f64 - self.renderMaxY) * (1.0f64 - self.renderMaxZ),
                (1.0f64 - self.renderMaxY) * self.renderMaxZ,
            );
            self.brightnessBottomLeft = self.mixAoBrightness(
                var104,
                var107,
                var110,
                var101,
                self.renderMaxY * self.renderMinZ,
                self.renderMaxY * (1.0f64 - self.renderMinZ),
                (1.0f64 - self.renderMaxY) * (1.0f64 - self.renderMinZ),
                (1.0f64 - self.renderMaxY) * self.renderMinZ,
            );
            self.brightnessBottomRight = self.mixAoBrightness(
                var104,
                var107,
                var110,
                var101,
                self.renderMinY * self.renderMinZ,
                self.renderMinY * (1.0f64 - self.renderMinZ),
                (1.0f64 - self.renderMinY) * (1.0f64 - self.renderMinZ),
                (1.0f64 - self.renderMinY) * self.renderMinZ,
            );
            self.brightnessTopRight = self.mixAoBrightness(
                var104,
                var107,
                var110,
                var101,
                self.renderMinY * self.renderMaxZ,
                self.renderMinY * (1.0f64 - self.renderMaxZ),
                (1.0f64 - self.renderMinY) * (1.0f64 - self.renderMaxZ),
                (1.0f64 - self.renderMinY) * self.renderMaxZ,
            );
            if var13 {
                self.colorRedTopRight = var5 * 0.6f32;
                self.colorRedBottomRight = self.colorRedTopRight;
                self.colorRedBottomLeft = self.colorRedBottomRight;
                self.colorRedTopLeft = self.colorRedBottomLeft;
                self.colorGreenTopRight = var6 * 0.6f32;
                self.colorGreenBottomRight = self.colorGreenTopRight;
                self.colorGreenBottomLeft = self.colorGreenBottomRight;
                self.colorGreenTopLeft = self.colorGreenBottomLeft;
                self.colorBlueTopRight = var7 * 0.6f32;
                self.colorBlueBottomRight = self.colorBlueTopRight;
                self.colorBlueBottomLeft = self.colorBlueBottomRight;
                self.colorBlueTopLeft = self.colorBlueBottomLeft;
            } else {
                self.colorRedTopRight = 0.6f32;
                self.colorRedBottomRight = self.colorRedTopRight;
                self.colorRedBottomLeft = self.colorRedBottomRight;
                self.colorRedTopLeft = self.colorRedBottomLeft;
                self.colorGreenTopRight = 0.6f32;
                self.colorGreenBottomRight = self.colorGreenTopRight;
                self.colorGreenBottomLeft = self.colorGreenBottomRight;
                self.colorGreenTopLeft = self.colorGreenBottomLeft;
                self.colorBlueTopRight = 0.6f32;
                self.colorBlueBottomRight = self.colorBlueTopRight;
                self.colorBlueBottomLeft = self.colorBlueBottomRight;
                self.colorBlueTopLeft = self.colorBlueBottomLeft;
            }
            self.colorRedTopLeft = self.colorRedTopLeft * (var9);
            self.colorGreenTopLeft = self.colorGreenTopLeft * (var9);
            self.colorBlueTopLeft = self.colorBlueTopLeft * (var9);
            self.colorRedBottomLeft = self.colorRedBottomLeft * (var10);
            self.colorGreenBottomLeft = self.colorGreenBottomLeft * (var10);
            self.colorBlueBottomLeft = self.colorBlueBottomLeft * (var10);
            self.colorRedBottomRight = self.colorRedBottomRight * (var11);
            self.colorGreenBottomRight = self.colorGreenBottomRight * (var11);
            self.colorBlueBottomRight = self.colorBlueBottomRight * (var11);
            self.colorRedTopRight = self.colorRedTopRight * (var12);
            self.colorGreenTopRight = self.colorGreenTopRight * (var12);
            self.colorBlueTopRight = self.colorBlueTopRight * (var12);
            let mut var88: Icon = self.icon(var2, var3, var4, 4);
            self.face_x_neg((var2 as f64), (var3 as f64), (var4 as f64), var88);
            if fancy() && var88.grass_side && !self.overrideBlockTexture.is_some() {
                self.colorRedTopLeft = self.colorRedTopLeft * (var5);
                self.colorRedBottomLeft = self.colorRedBottomLeft * (var5);
                self.colorRedBottomRight = self.colorRedBottomRight * (var5);
                self.colorRedTopRight = self.colorRedTopRight * (var5);
                self.colorGreenTopLeft = self.colorGreenTopLeft * (var6);
                self.colorGreenBottomLeft = self.colorGreenBottomLeft * (var6);
                self.colorGreenBottomRight = self.colorGreenBottomRight * (var6);
                self.colorGreenTopRight = self.colorGreenTopRight * (var6);
                self.colorBlueTopLeft = self.colorBlueTopLeft * (var7);
                self.colorBlueBottomLeft = self.colorBlueBottomLeft * (var7);
                self.colorBlueBottomRight = self.colorBlueBottomRight * (var7);
                self.colorBlueTopRight = self.colorBlueTopRight * (var7);
                self.face_x_neg(
                    (var2 as f64),
                    (var3 as f64),
                    (var4 as f64),
                    self.grass_overlay(),
                );
            }
            var8 = true;
        }
        if self.renderAllFaces || self.should_side(var2 + 1, var3, var4, 5) {
            if self.renderMaxX >= 1.0f64 {
                var2 += 1;
            }
            self.aoLightValueScratchXYPN = self.ao_light(var2, var3 - 1, var4);
            self.aoLightValueScratchXZPN = self.ao_light(var2, var3, var4 - 1);
            self.aoLightValueScratchXZPP = self.ao_light(var2, var3, var4 + 1);
            self.aoLightValueScratchXYPP = self.ao_light(var2, var3 + 1, var4);
            self.aoBrightnessXYPN = self.mixed(var2, var3 - 1, var4);
            self.aoBrightnessXZPN = self.mixed(var2, var3, var4 - 1);
            self.aoBrightnessXZPP = self.mixed(var2, var3, var4 + 1);
            self.aoBrightnessXYPP = self.mixed(var2, var3 + 1, var4);
            let mut var58: bool = self.can_block_grass(var2 + 1, var3 + 1, var4);
            let mut var63: bool = self.can_block_grass(var2 + 1, var3 - 1, var4);
            let mut var68: bool = self.can_block_grass(var2 + 1, var3, var4 + 1);
            let mut var73: bool = self.can_block_grass(var2 + 1, var3, var4 - 1);
            if !var63 && !var73 {
                self.aoLightValueScratchXYZPNN = self.aoLightValueScratchXZPN;
                self.aoBrightnessXYZPNN = self.aoBrightnessXZPN;
            } else {
                self.aoLightValueScratchXYZPNN = self.ao_light(var2, var3 - 1, var4 - 1);
                self.aoBrightnessXYZPNN = self.mixed(var2, var3 - 1, var4 - 1);
            }
            if !var63 && !var68 {
                self.aoLightValueScratchXYZPNP = self.aoLightValueScratchXZPP;
                self.aoBrightnessXYZPNP = self.aoBrightnessXZPP;
            } else {
                self.aoLightValueScratchXYZPNP = self.ao_light(var2, var3 - 1, var4 + 1);
                self.aoBrightnessXYZPNP = self.mixed(var2, var3 - 1, var4 + 1);
            }
            if !var58 && !var73 {
                self.aoLightValueScratchXYZPPN = self.aoLightValueScratchXZPN;
                self.aoBrightnessXYZPPN = self.aoBrightnessXZPN;
            } else {
                self.aoLightValueScratchXYZPPN = self.ao_light(var2, var3 + 1, var4 - 1);
                self.aoBrightnessXYZPPN = self.mixed(var2, var3 + 1, var4 - 1);
            }
            if !var58 && !var68 {
                self.aoLightValueScratchXYZPPP = self.aoLightValueScratchXZPP;
                self.aoBrightnessXYZPPP = self.aoBrightnessXZPP;
            } else {
                self.aoLightValueScratchXYZPPP = self.ao_light(var2, var3 + 1, var4 + 1);
                self.aoBrightnessXYZPPP = self.mixed(var2, var3 + 1, var4 + 1);
            }
            if self.renderMaxX >= 1.0f64 {
                var2 -= 1;
            }
            let mut var78: i32 = var14;
            if self.renderMaxX >= 1.0f64 || !self.is_opaque(var2 + 1, var3, var4) {
                var78 = self.mixed(var2 + 1, var3, var4);
            }
            let mut var83: f32 = self.ao_light(var2 + 1, var3, var4);
            let mut var89: f32 = (self.aoLightValueScratchXYPN
                + self.aoLightValueScratchXYZPNP
                + var83
                + self.aoLightValueScratchXZPP)
                / 4.0f32;
            let mut var93: f32 = (self.aoLightValueScratchXYZPNN
                + self.aoLightValueScratchXYPN
                + self.aoLightValueScratchXZPN
                + var83)
                / 4.0f32;
            let mut var96: f32 = (self.aoLightValueScratchXZPN
                + var83
                + self.aoLightValueScratchXYZPPN
                + self.aoLightValueScratchXYPP)
                / 4.0f32;
            let mut var99: f32 = (var83
                + self.aoLightValueScratchXZPP
                + self.aoLightValueScratchXYPP
                + self.aoLightValueScratchXYZPPP)
                / 4.0f32;
            var9 = (((var89 as f64) * (1.0f64 - self.renderMinY) * self.renderMaxZ
                + (var93 as f64) * (1.0f64 - self.renderMinY) * (1.0f64 - self.renderMaxZ)
                + (var96 as f64) * self.renderMinY * (1.0f64 - self.renderMaxZ)
                + (var99 as f64) * self.renderMinY * self.renderMaxZ) as f32);
            var10 = (((var89 as f64) * (1.0f64 - self.renderMinY) * self.renderMinZ
                + (var93 as f64) * (1.0f64 - self.renderMinY) * (1.0f64 - self.renderMinZ)
                + (var96 as f64) * self.renderMinY * (1.0f64 - self.renderMinZ)
                + (var99 as f64) * self.renderMinY * self.renderMinZ) as f32);
            var11 = (((var89 as f64) * (1.0f64 - self.renderMaxY) * self.renderMinZ
                + (var93 as f64) * (1.0f64 - self.renderMaxY) * (1.0f64 - self.renderMinZ)
                + (var96 as f64) * self.renderMaxY * (1.0f64 - self.renderMinZ)
                + (var99 as f64) * self.renderMaxY * self.renderMinZ) as f32);
            var12 = (((var89 as f64) * (1.0f64 - self.renderMaxY) * self.renderMaxZ
                + (var93 as f64) * (1.0f64 - self.renderMaxY) * (1.0f64 - self.renderMaxZ)
                + (var96 as f64) * self.renderMaxY * (1.0f64 - self.renderMaxZ)
                + (var99 as f64) * self.renderMaxY * self.renderMaxZ) as f32);
            let mut var102: i32 = self.getAoBrightness(
                self.aoBrightnessXYPN,
                self.aoBrightnessXYZPNP,
                self.aoBrightnessXZPP,
                var78,
            );
            let mut var105: i32 = self.getAoBrightness(
                self.aoBrightnessXZPP,
                self.aoBrightnessXYPP,
                self.aoBrightnessXYZPPP,
                var78,
            );
            let mut var108: i32 = self.getAoBrightness(
                self.aoBrightnessXZPN,
                self.aoBrightnessXYZPPN,
                self.aoBrightnessXYPP,
                var78,
            );
            let mut var111: i32 = self.getAoBrightness(
                self.aoBrightnessXYZPNN,
                self.aoBrightnessXYPN,
                self.aoBrightnessXZPN,
                var78,
            );
            self.brightnessTopLeft = self.mixAoBrightness(
                var102,
                var111,
                var108,
                var105,
                (1.0f64 - self.renderMinY) * self.renderMaxZ,
                (1.0f64 - self.renderMinY) * (1.0f64 - self.renderMaxZ),
                self.renderMinY * (1.0f64 - self.renderMaxZ),
                self.renderMinY * self.renderMaxZ,
            );
            self.brightnessBottomLeft = self.mixAoBrightness(
                var102,
                var111,
                var108,
                var105,
                (1.0f64 - self.renderMinY) * self.renderMinZ,
                (1.0f64 - self.renderMinY) * (1.0f64 - self.renderMinZ),
                self.renderMinY * (1.0f64 - self.renderMinZ),
                self.renderMinY * self.renderMinZ,
            );
            self.brightnessBottomRight = self.mixAoBrightness(
                var102,
                var111,
                var108,
                var105,
                (1.0f64 - self.renderMaxY) * self.renderMinZ,
                (1.0f64 - self.renderMaxY) * (1.0f64 - self.renderMinZ),
                self.renderMaxY * (1.0f64 - self.renderMinZ),
                self.renderMaxY * self.renderMinZ,
            );
            self.brightnessTopRight = self.mixAoBrightness(
                var102,
                var111,
                var108,
                var105,
                (1.0f64 - self.renderMaxY) * self.renderMaxZ,
                (1.0f64 - self.renderMaxY) * (1.0f64 - self.renderMaxZ),
                self.renderMaxY * (1.0f64 - self.renderMaxZ),
                self.renderMaxY * self.renderMaxZ,
            );
            if var13 {
                self.colorRedTopRight = var5 * 0.6f32;
                self.colorRedBottomRight = self.colorRedTopRight;
                self.colorRedBottomLeft = self.colorRedBottomRight;
                self.colorRedTopLeft = self.colorRedBottomLeft;
                self.colorGreenTopRight = var6 * 0.6f32;
                self.colorGreenBottomRight = self.colorGreenTopRight;
                self.colorGreenBottomLeft = self.colorGreenBottomRight;
                self.colorGreenTopLeft = self.colorGreenBottomLeft;
                self.colorBlueTopRight = var7 * 0.6f32;
                self.colorBlueBottomRight = self.colorBlueTopRight;
                self.colorBlueBottomLeft = self.colorBlueBottomRight;
                self.colorBlueTopLeft = self.colorBlueBottomLeft;
            } else {
                self.colorRedTopRight = 0.6f32;
                self.colorRedBottomRight = self.colorRedTopRight;
                self.colorRedBottomLeft = self.colorRedBottomRight;
                self.colorRedTopLeft = self.colorRedBottomLeft;
                self.colorGreenTopRight = 0.6f32;
                self.colorGreenBottomRight = self.colorGreenTopRight;
                self.colorGreenBottomLeft = self.colorGreenBottomRight;
                self.colorGreenTopLeft = self.colorGreenBottomLeft;
                self.colorBlueTopRight = 0.6f32;
                self.colorBlueBottomRight = self.colorBlueTopRight;
                self.colorBlueBottomLeft = self.colorBlueBottomRight;
                self.colorBlueTopLeft = self.colorBlueBottomLeft;
            }
            self.colorRedTopLeft = self.colorRedTopLeft * (var9);
            self.colorGreenTopLeft = self.colorGreenTopLeft * (var9);
            self.colorBlueTopLeft = self.colorBlueTopLeft * (var9);
            self.colorRedBottomLeft = self.colorRedBottomLeft * (var10);
            self.colorGreenBottomLeft = self.colorGreenBottomLeft * (var10);
            self.colorBlueBottomLeft = self.colorBlueBottomLeft * (var10);
            self.colorRedBottomRight = self.colorRedBottomRight * (var11);
            self.colorGreenBottomRight = self.colorGreenBottomRight * (var11);
            self.colorBlueBottomRight = self.colorBlueBottomRight * (var11);
            self.colorRedTopRight = self.colorRedTopRight * (var12);
            self.colorGreenTopRight = self.colorGreenTopRight * (var12);
            self.colorBlueTopRight = self.colorBlueTopRight * (var12);
            let mut var90: Icon = self.icon(var2, var3, var4, 5);
            self.face_x_pos((var2 as f64), (var3 as f64), (var4 as f64), var90);
            if fancy() && var90.grass_side && !self.overrideBlockTexture.is_some() {
                self.colorRedTopLeft = self.colorRedTopLeft * (var5);
                self.colorRedBottomLeft = self.colorRedBottomLeft * (var5);
                self.colorRedBottomRight = self.colorRedBottomRight * (var5);
                self.colorRedTopRight = self.colorRedTopRight * (var5);
                self.colorGreenTopLeft = self.colorGreenTopLeft * (var6);
                self.colorGreenBottomLeft = self.colorGreenBottomLeft * (var6);
                self.colorGreenBottomRight = self.colorGreenBottomRight * (var6);
                self.colorGreenTopRight = self.colorGreenTopRight * (var6);
                self.colorBlueTopLeft = self.colorBlueTopLeft * (var7);
                self.colorBlueBottomLeft = self.colorBlueBottomLeft * (var7);
                self.colorBlueBottomRight = self.colorBlueBottomRight * (var7);
                self.colorBlueTopRight = self.colorBlueTopRight * (var7);
                self.face_x_pos(
                    (var2 as f64),
                    (var3 as f64),
                    (var4 as f64),
                    self.grass_overlay(),
                );
            }
            var8 = true;
        }
        self.enableAO = false;
        return var8;
    }

    /// `RenderBlocks.renderStandardBlockWithColorMultiplier`
    #[allow(
        unused_assignments,
        unused_mut,
        unused_variables,
        unused_parens,
        clippy::all
    )]
    pub fn std_flat(
        &mut self,
        mut var2: i32,
        mut var3: i32,
        mut var4: i32,
        var5: f32,
        var6: f32,
        var7: f32,
    ) -> bool {
        self.enableAO = false;
        let mut var9: bool = false;
        let mut var10: f32 = 0.5f32;
        let mut var11: f32 = 1.0f32;
        let mut var12: f32 = 0.8f32;
        let mut var13: f32 = 0.6f32;
        let mut var14: f32 = var11 * var5;
        let mut var15: f32 = var11 * var6;
        let mut var16: f32 = var11 * var7;
        let mut var17: f32 = var10;
        let mut var18: f32 = var12;
        let mut var19: f32 = var13;
        let mut var20: f32 = var10;
        let mut var21: f32 = var12;
        let mut var22: f32 = var13;
        let mut var23: f32 = var10;
        let mut var24: f32 = var12;
        let mut var25: f32 = var13;
        if self.id != block::GRASS {
            var17 = var17 * (var5);
            var18 = var18 * (var5);
            var19 = var19 * (var5);
            var20 = var20 * (var6);
            var21 = var21 * (var6);
            var22 = var22 * (var6);
            var23 = var23 * (var7);
            var24 = var24 * (var7);
            var25 = var25 * (var7);
        }
        let mut var26: i32 = self.mixed(var2, var3, var4);
        if self.renderAllFaces || self.should_side(var2, var3 - 1, var4, 0) {
            self.bright = if self.renderMinY > 0.0f64 {
                var26
            } else {
                self.mixed(var2, var3 - 1, var4)
            };
            self.color(var17, var20, var23);
            self.face_y_neg(
                (var2 as f64),
                (var3 as f64),
                (var4 as f64),
                self.icon(var2, var3, var4, 0),
            );
            var9 = true;
        }
        if self.renderAllFaces || self.should_side(var2, var3 + 1, var4, 1) {
            self.bright = if self.renderMaxY < 1.0f64 {
                var26
            } else {
                self.mixed(var2, var3 + 1, var4)
            };
            self.color(var14, var15, var16);
            self.face_y_pos(
                (var2 as f64),
                (var3 as f64),
                (var4 as f64),
                self.icon(var2, var3, var4, 1),
            );
            var9 = true;
        }
        if self.renderAllFaces || self.should_side(var2, var3, var4 - 1, 2) {
            self.bright = if self.renderMinZ > 0.0f64 {
                var26
            } else {
                self.mixed(var2, var3, var4 - 1)
            };
            self.color(var18, var21, var24);
            let mut var27: Icon = self.icon(var2, var3, var4, 2);
            self.face_z_neg((var2 as f64), (var3 as f64), (var4 as f64), var27);
            if fancy() && var27.grass_side && !self.overrideBlockTexture.is_some() {
                self.color(var18 * var5, var21 * var6, var24 * var7);
                self.face_z_neg(
                    (var2 as f64),
                    (var3 as f64),
                    (var4 as f64),
                    self.grass_overlay(),
                );
            }
            var9 = true;
        }
        if self.renderAllFaces || self.should_side(var2, var3, var4 + 1, 3) {
            self.bright = if self.renderMaxZ < 1.0f64 {
                var26
            } else {
                self.mixed(var2, var3, var4 + 1)
            };
            self.color(var18, var21, var24);
            let mut var28: Icon = self.icon(var2, var3, var4, 3);
            self.face_z_pos((var2 as f64), (var3 as f64), (var4 as f64), var28);
            if fancy() && var28.grass_side && !self.overrideBlockTexture.is_some() {
                self.color(var18 * var5, var21 * var6, var24 * var7);
                self.face_z_pos(
                    (var2 as f64),
                    (var3 as f64),
                    (var4 as f64),
                    self.grass_overlay(),
                );
            }
            var9 = true;
        }
        if self.renderAllFaces || self.should_side(var2 - 1, var3, var4, 4) {
            self.bright = if self.renderMinX > 0.0f64 {
                var26
            } else {
                self.mixed(var2 - 1, var3, var4)
            };
            self.color(var19, var22, var25);
            let mut var29: Icon = self.icon(var2, var3, var4, 4);
            self.face_x_neg((var2 as f64), (var3 as f64), (var4 as f64), var29);
            if fancy() && var29.grass_side && !self.overrideBlockTexture.is_some() {
                self.color(var19 * var5, var22 * var6, var25 * var7);
                self.face_x_neg(
                    (var2 as f64),
                    (var3 as f64),
                    (var4 as f64),
                    self.grass_overlay(),
                );
            }
            var9 = true;
        }
        if self.renderAllFaces || self.should_side(var2 + 1, var3, var4, 5) {
            self.bright = if self.renderMaxX < 1.0f64 {
                var26
            } else {
                self.mixed(var2 + 1, var3, var4)
            };
            self.color(var19, var22, var25);
            let mut var30: Icon = self.icon(var2, var3, var4, 5);
            self.face_x_pos((var2 as f64), (var3 as f64), (var4 as f64), var30);
            if fancy() && var30.grass_side && !self.overrideBlockTexture.is_some() {
                self.color(var19 * var5, var22 * var6, var25 * var7);
                self.face_x_pos(
                    (var2 as f64),
                    (var3 as f64),
                    (var4 as f64),
                    self.grass_overlay(),
                );
            }
            var9 = true;
        }
        return var9;
    }

    /// `RenderBlocks.renderFaceYNeg`
    #[allow(
        unused_assignments,
        unused_mut,
        unused_variables,
        unused_parens,
        clippy::all
    )]
    pub fn face_y_neg(&mut self, var2: f64, var4: f64, var6: f64, mut var8: Icon) {
        if self.overrideBlockTexture.is_some() {
            var8 = self.overrideBlockTexture.unwrap();
        }
        let mut var10: f64 = var8.u(self.renderMinX * 16.0f64);
        let mut var12: f64 = var8.u(self.renderMaxX * 16.0f64);
        let mut var14: f64 = var8.v(self.renderMinZ * 16.0f64);
        let mut var16: f64 = var8.v(self.renderMaxZ * 16.0f64);
        if self.renderMinX < 0.0f64 || self.renderMaxX > 1.0f64 {
            var10 = var8.min_u();
            var12 = var8.max_u();
        }
        if self.renderMinZ < 0.0f64 || self.renderMaxZ > 1.0f64 {
            var14 = var8.min_v();
            var16 = var8.max_v();
        }
        let mut var18: f64 = var12;
        let mut var20: f64 = var10;
        let mut var22: f64 = var14;
        let mut var24: f64 = var16;
        if self.uvRotateBottom == 2 {
            var10 = var8.u(self.renderMinZ * 16.0f64);
            var14 = var8.v(16.0f64 - self.renderMaxX * 16.0f64);
            var12 = var8.u(self.renderMaxZ * 16.0f64);
            var16 = var8.v(16.0f64 - self.renderMinX * 16.0f64);
            var22 = var14;
            var24 = var16;
            var18 = var10;
            var20 = var12;
            var14 = var16;
            var16 = var22;
        } else if self.uvRotateBottom == 1 {
            var10 = var8.u(16.0f64 - self.renderMaxZ * 16.0f64);
            var14 = var8.v(self.renderMinX * 16.0f64);
            var12 = var8.u(16.0f64 - self.renderMinZ * 16.0f64);
            var16 = var8.v(self.renderMaxX * 16.0f64);
            var18 = var12;
            var20 = var10;
            var10 = var18;
            var12 = var20;
            var22 = var16;
            var24 = var14;
        } else if self.uvRotateBottom == 3 {
            var10 = var8.u(16.0f64 - self.renderMinX * 16.0f64);
            var12 = var8.u(16.0f64 - self.renderMaxX * 16.0f64);
            var14 = var8.v(16.0f64 - self.renderMinZ * 16.0f64);
            var16 = var8.v(16.0f64 - self.renderMaxZ * 16.0f64);
            var18 = var12;
            var20 = var10;
            var22 = var14;
            var24 = var16;
        }
        let mut var26: f64 = var2 + self.renderMinX;
        let mut var28: f64 = var2 + self.renderMaxX;
        let mut var30: f64 = var4 + self.renderMinY;
        let mut var32: f64 = var6 + self.renderMinZ;
        let mut var34: f64 = var6 + self.renderMaxZ;
        if self.renderFromInside {
            var26 = var2 + self.renderMaxX;
            var28 = var2 + self.renderMinX;
        }
        if self.enableAO {
            self.color(
                self.colorRedTopLeft,
                self.colorGreenTopLeft,
                self.colorBlueTopLeft,
            );
            self.bright = self.brightnessTopLeft;
            self.vertex(var26, var30, var34, var20, var24);
            self.color(
                self.colorRedBottomLeft,
                self.colorGreenBottomLeft,
                self.colorBlueBottomLeft,
            );
            self.bright = self.brightnessBottomLeft;
            self.vertex(var26, var30, var32, var10, var14);
            self.color(
                self.colorRedBottomRight,
                self.colorGreenBottomRight,
                self.colorBlueBottomRight,
            );
            self.bright = self.brightnessBottomRight;
            self.vertex(var28, var30, var32, var18, var22);
            self.color(
                self.colorRedTopRight,
                self.colorGreenTopRight,
                self.colorBlueTopRight,
            );
            self.bright = self.brightnessTopRight;
            self.vertex(var28, var30, var34, var12, var16);
        } else {
            self.vertex(var26, var30, var34, var20, var24);
            self.vertex(var26, var30, var32, var10, var14);
            self.vertex(var28, var30, var32, var18, var22);
            self.vertex(var28, var30, var34, var12, var16);
        }
    }

    /// `RenderBlocks.renderFaceYPos`
    #[allow(
        unused_assignments,
        unused_mut,
        unused_variables,
        unused_parens,
        clippy::all
    )]
    pub fn face_y_pos(&mut self, var2: f64, var4: f64, var6: f64, mut var8: Icon) {
        if self.overrideBlockTexture.is_some() {
            var8 = self.overrideBlockTexture.unwrap();
        }
        let mut var10: f64 = var8.u(self.renderMinX * 16.0f64);
        let mut var12: f64 = var8.u(self.renderMaxX * 16.0f64);
        let mut var14: f64 = var8.v(self.renderMinZ * 16.0f64);
        let mut var16: f64 = var8.v(self.renderMaxZ * 16.0f64);
        if self.renderMinX < 0.0f64 || self.renderMaxX > 1.0f64 {
            var10 = var8.min_u();
            var12 = var8.max_u();
        }
        if self.renderMinZ < 0.0f64 || self.renderMaxZ > 1.0f64 {
            var14 = var8.min_v();
            var16 = var8.max_v();
        }
        let mut var18: f64 = var12;
        let mut var20: f64 = var10;
        let mut var22: f64 = var14;
        let mut var24: f64 = var16;
        if self.uvRotateTop == 1 {
            var10 = var8.u(self.renderMinZ * 16.0f64);
            var14 = var8.v(16.0f64 - self.renderMaxX * 16.0f64);
            var12 = var8.u(self.renderMaxZ * 16.0f64);
            var16 = var8.v(16.0f64 - self.renderMinX * 16.0f64);
            var22 = var14;
            var24 = var16;
            var18 = var10;
            var20 = var12;
            var14 = var16;
            var16 = var22;
        } else if self.uvRotateTop == 2 {
            var10 = var8.u(16.0f64 - self.renderMaxZ * 16.0f64);
            var14 = var8.v(self.renderMinX * 16.0f64);
            var12 = var8.u(16.0f64 - self.renderMinZ * 16.0f64);
            var16 = var8.v(self.renderMaxX * 16.0f64);
            var18 = var12;
            var20 = var10;
            var10 = var18;
            var12 = var20;
            var22 = var16;
            var24 = var14;
        } else if self.uvRotateTop == 3 {
            var10 = var8.u(16.0f64 - self.renderMinX * 16.0f64);
            var12 = var8.u(16.0f64 - self.renderMaxX * 16.0f64);
            var14 = var8.v(16.0f64 - self.renderMinZ * 16.0f64);
            var16 = var8.v(16.0f64 - self.renderMaxZ * 16.0f64);
            var18 = var12;
            var20 = var10;
            var22 = var14;
            var24 = var16;
        }
        let mut var26: f64 = var2 + self.renderMinX;
        let mut var28: f64 = var2 + self.renderMaxX;
        let mut var30: f64 = var4 + self.renderMaxY;
        let mut var32: f64 = var6 + self.renderMinZ;
        let mut var34: f64 = var6 + self.renderMaxZ;
        if self.renderFromInside {
            var26 = var2 + self.renderMaxX;
            var28 = var2 + self.renderMinX;
        }
        if self.enableAO {
            self.color(
                self.colorRedTopLeft,
                self.colorGreenTopLeft,
                self.colorBlueTopLeft,
            );
            self.bright = self.brightnessTopLeft;
            self.vertex(var28, var30, var34, var12, var16);
            self.color(
                self.colorRedBottomLeft,
                self.colorGreenBottomLeft,
                self.colorBlueBottomLeft,
            );
            self.bright = self.brightnessBottomLeft;
            self.vertex(var28, var30, var32, var18, var22);
            self.color(
                self.colorRedBottomRight,
                self.colorGreenBottomRight,
                self.colorBlueBottomRight,
            );
            self.bright = self.brightnessBottomRight;
            self.vertex(var26, var30, var32, var10, var14);
            self.color(
                self.colorRedTopRight,
                self.colorGreenTopRight,
                self.colorBlueTopRight,
            );
            self.bright = self.brightnessTopRight;
            self.vertex(var26, var30, var34, var20, var24);
        } else {
            self.vertex(var28, var30, var34, var12, var16);
            self.vertex(var28, var30, var32, var18, var22);
            self.vertex(var26, var30, var32, var10, var14);
            self.vertex(var26, var30, var34, var20, var24);
        }
    }

    /// `RenderBlocks.renderFaceZNeg`
    #[allow(
        unused_assignments,
        unused_mut,
        unused_variables,
        unused_parens,
        clippy::all
    )]
    pub fn face_z_neg(&mut self, var2: f64, var4: f64, var6: f64, mut var8: Icon) {
        if self.overrideBlockTexture.is_some() {
            var8 = self.overrideBlockTexture.unwrap();
        }
        let mut var10: f64 = var8.u(self.renderMinX * 16.0f64);
        let mut var12: f64 = var8.u(self.renderMaxX * 16.0f64);
        if self.field_152631_f {
            var12 = var8.u((1.0f64 - self.renderMinX) * 16.0f64);
            var10 = var8.u((1.0f64 - self.renderMaxX) * 16.0f64);
        }
        let mut var14: f64 = var8.v(16.0f64 - self.renderMaxY * 16.0f64);
        let mut var16: f64 = var8.v(16.0f64 - self.renderMinY * 16.0f64);
        if self.flipTexture {
            let mut var18: f64 = var10;
            var10 = var12;
            var12 = var18;
        }
        if self.renderMinX < 0.0f64 || self.renderMaxX > 1.0f64 {
            var10 = var8.min_u();
            var12 = var8.max_u();
        }
        if self.renderMinY < 0.0f64 || self.renderMaxY > 1.0f64 {
            var14 = var8.min_v();
            var16 = var8.max_v();
        }
        let mut var40: f64 = var12;
        let mut var20: f64 = var10;
        let mut var22: f64 = var14;
        let mut var24: f64 = var16;
        if self.uvRotateEast == 2 {
            var10 = var8.u(self.renderMinY * 16.0f64);
            var12 = var8.u(self.renderMaxY * 16.0f64);
            var14 = var8.v(16.0f64 - self.renderMinX * 16.0f64);
            var16 = var8.v(16.0f64 - self.renderMaxX * 16.0f64);
            var22 = var14;
            var24 = var16;
            var40 = var10;
            var20 = var12;
            var14 = var16;
            var16 = var22;
        } else if self.uvRotateEast == 1 {
            var10 = var8.u(16.0f64 - self.renderMaxY * 16.0f64);
            var12 = var8.u(16.0f64 - self.renderMinY * 16.0f64);
            var14 = var8.v(self.renderMaxX * 16.0f64);
            var16 = var8.v(self.renderMinX * 16.0f64);
            var40 = var12;
            var20 = var10;
            var10 = var40;
            var12 = var20;
            var22 = var16;
            var24 = var14;
        } else if self.uvRotateEast == 3 {
            var10 = var8.u(16.0f64 - self.renderMinX * 16.0f64);
            var12 = var8.u(16.0f64 - self.renderMaxX * 16.0f64);
            var14 = var8.v(self.renderMaxY * 16.0f64);
            var16 = var8.v(self.renderMinY * 16.0f64);
            var40 = var12;
            var20 = var10;
            var22 = var14;
            var24 = var16;
        }
        let mut var26: f64 = var2 + self.renderMinX;
        let mut var28: f64 = var2 + self.renderMaxX;
        let mut var30: f64 = var4 + self.renderMinY;
        let mut var32: f64 = var4 + self.renderMaxY;
        let mut var34: f64 = var6 + self.renderMinZ;
        if self.renderFromInside {
            var26 = var2 + self.renderMaxX;
            var28 = var2 + self.renderMinX;
        }
        if self.enableAO {
            self.color(
                self.colorRedTopLeft,
                self.colorGreenTopLeft,
                self.colorBlueTopLeft,
            );
            self.bright = self.brightnessTopLeft;
            self.vertex(var26, var32, var34, var40, var22);
            self.color(
                self.colorRedBottomLeft,
                self.colorGreenBottomLeft,
                self.colorBlueBottomLeft,
            );
            self.bright = self.brightnessBottomLeft;
            self.vertex(var28, var32, var34, var10, var14);
            self.color(
                self.colorRedBottomRight,
                self.colorGreenBottomRight,
                self.colorBlueBottomRight,
            );
            self.bright = self.brightnessBottomRight;
            self.vertex(var28, var30, var34, var20, var24);
            self.color(
                self.colorRedTopRight,
                self.colorGreenTopRight,
                self.colorBlueTopRight,
            );
            self.bright = self.brightnessTopRight;
            self.vertex(var26, var30, var34, var12, var16);
        } else {
            self.vertex(var26, var32, var34, var40, var22);
            self.vertex(var28, var32, var34, var10, var14);
            self.vertex(var28, var30, var34, var20, var24);
            self.vertex(var26, var30, var34, var12, var16);
        }
    }

    /// `RenderBlocks.renderFaceZPos`
    #[allow(
        unused_assignments,
        unused_mut,
        unused_variables,
        unused_parens,
        clippy::all
    )]
    pub fn face_z_pos(&mut self, var2: f64, var4: f64, var6: f64, mut var8: Icon) {
        if self.overrideBlockTexture.is_some() {
            var8 = self.overrideBlockTexture.unwrap();
        }
        let mut var10: f64 = var8.u(self.renderMinX * 16.0f64);
        let mut var12: f64 = var8.u(self.renderMaxX * 16.0f64);
        let mut var14: f64 = var8.v(16.0f64 - self.renderMaxY * 16.0f64);
        let mut var16: f64 = var8.v(16.0f64 - self.renderMinY * 16.0f64);
        if self.flipTexture {
            let mut var18: f64 = var10;
            var10 = var12;
            var12 = var18;
        }
        if self.renderMinX < 0.0f64 || self.renderMaxX > 1.0f64 {
            var10 = var8.min_u();
            var12 = var8.max_u();
        }
        if self.renderMinY < 0.0f64 || self.renderMaxY > 1.0f64 {
            var14 = var8.min_v();
            var16 = var8.max_v();
        }
        let mut var40: f64 = var12;
        let mut var20: f64 = var10;
        let mut var22: f64 = var14;
        let mut var24: f64 = var16;
        if self.uvRotateWest == 1 {
            var10 = var8.u(self.renderMinY * 16.0f64);
            var16 = var8.v(16.0f64 - self.renderMinX * 16.0f64);
            var12 = var8.u(self.renderMaxY * 16.0f64);
            var14 = var8.v(16.0f64 - self.renderMaxX * 16.0f64);
            var22 = var14;
            var24 = var16;
            var40 = var10;
            var20 = var12;
            var14 = var16;
            var16 = var22;
        } else if self.uvRotateWest == 2 {
            var10 = var8.u(16.0f64 - self.renderMaxY * 16.0f64);
            var14 = var8.v(self.renderMinX * 16.0f64);
            var12 = var8.u(16.0f64 - self.renderMinY * 16.0f64);
            var16 = var8.v(self.renderMaxX * 16.0f64);
            var40 = var12;
            var20 = var10;
            var10 = var40;
            var12 = var20;
            var22 = var16;
            var24 = var14;
        } else if self.uvRotateWest == 3 {
            var10 = var8.u(16.0f64 - self.renderMinX * 16.0f64);
            var12 = var8.u(16.0f64 - self.renderMaxX * 16.0f64);
            var14 = var8.v(self.renderMaxY * 16.0f64);
            var16 = var8.v(self.renderMinY * 16.0f64);
            var40 = var12;
            var20 = var10;
            var22 = var14;
            var24 = var16;
        }
        let mut var26: f64 = var2 + self.renderMinX;
        let mut var28: f64 = var2 + self.renderMaxX;
        let mut var30: f64 = var4 + self.renderMinY;
        let mut var32: f64 = var4 + self.renderMaxY;
        let mut var34: f64 = var6 + self.renderMaxZ;
        if self.renderFromInside {
            var26 = var2 + self.renderMaxX;
            var28 = var2 + self.renderMinX;
        }
        if self.enableAO {
            self.color(
                self.colorRedTopLeft,
                self.colorGreenTopLeft,
                self.colorBlueTopLeft,
            );
            self.bright = self.brightnessTopLeft;
            self.vertex(var26, var32, var34, var10, var14);
            self.color(
                self.colorRedBottomLeft,
                self.colorGreenBottomLeft,
                self.colorBlueBottomLeft,
            );
            self.bright = self.brightnessBottomLeft;
            self.vertex(var26, var30, var34, var20, var24);
            self.color(
                self.colorRedBottomRight,
                self.colorGreenBottomRight,
                self.colorBlueBottomRight,
            );
            self.bright = self.brightnessBottomRight;
            self.vertex(var28, var30, var34, var12, var16);
            self.color(
                self.colorRedTopRight,
                self.colorGreenTopRight,
                self.colorBlueTopRight,
            );
            self.bright = self.brightnessTopRight;
            self.vertex(var28, var32, var34, var40, var22);
        } else {
            self.vertex(var26, var32, var34, var10, var14);
            self.vertex(var26, var30, var34, var20, var24);
            self.vertex(var28, var30, var34, var12, var16);
            self.vertex(var28, var32, var34, var40, var22);
        }
    }

    /// `RenderBlocks.renderFaceXNeg`
    #[allow(
        unused_assignments,
        unused_mut,
        unused_variables,
        unused_parens,
        clippy::all
    )]
    pub fn face_x_neg(&mut self, var2: f64, var4: f64, var6: f64, mut var8: Icon) {
        if self.overrideBlockTexture.is_some() {
            var8 = self.overrideBlockTexture.unwrap();
        }
        let mut var10: f64 = var8.u(self.renderMinZ * 16.0f64);
        let mut var12: f64 = var8.u(self.renderMaxZ * 16.0f64);
        let mut var14: f64 = var8.v(16.0f64 - self.renderMaxY * 16.0f64);
        let mut var16: f64 = var8.v(16.0f64 - self.renderMinY * 16.0f64);
        if self.flipTexture {
            let mut var18: f64 = var10;
            var10 = var12;
            var12 = var18;
        }
        if self.renderMinZ < 0.0f64 || self.renderMaxZ > 1.0f64 {
            var10 = var8.min_u();
            var12 = var8.max_u();
        }
        if self.renderMinY < 0.0f64 || self.renderMaxY > 1.0f64 {
            var14 = var8.min_v();
            var16 = var8.max_v();
        }
        let mut var40: f64 = var12;
        let mut var20: f64 = var10;
        let mut var22: f64 = var14;
        let mut var24: f64 = var16;
        if self.uvRotateNorth == 1 {
            var10 = var8.u(self.renderMinY * 16.0f64);
            var14 = var8.v(16.0f64 - self.renderMaxZ * 16.0f64);
            var12 = var8.u(self.renderMaxY * 16.0f64);
            var16 = var8.v(16.0f64 - self.renderMinZ * 16.0f64);
            var22 = var14;
            var24 = var16;
            var40 = var10;
            var20 = var12;
            var14 = var16;
            var16 = var22;
        } else if self.uvRotateNorth == 2 {
            var10 = var8.u(16.0f64 - self.renderMaxY * 16.0f64);
            var14 = var8.v(self.renderMinZ * 16.0f64);
            var12 = var8.u(16.0f64 - self.renderMinY * 16.0f64);
            var16 = var8.v(self.renderMaxZ * 16.0f64);
            var40 = var12;
            var20 = var10;
            var10 = var40;
            var12 = var20;
            var22 = var16;
            var24 = var14;
        } else if self.uvRotateNorth == 3 {
            var10 = var8.u(16.0f64 - self.renderMinZ * 16.0f64);
            var12 = var8.u(16.0f64 - self.renderMaxZ * 16.0f64);
            var14 = var8.v(self.renderMaxY * 16.0f64);
            var16 = var8.v(self.renderMinY * 16.0f64);
            var40 = var12;
            var20 = var10;
            var22 = var14;
            var24 = var16;
        }
        let mut var26: f64 = var2 + self.renderMinX;
        let mut var28: f64 = var4 + self.renderMinY;
        let mut var30: f64 = var4 + self.renderMaxY;
        let mut var32: f64 = var6 + self.renderMinZ;
        let mut var34: f64 = var6 + self.renderMaxZ;
        if self.renderFromInside {
            var32 = var6 + self.renderMaxZ;
            var34 = var6 + self.renderMinZ;
        }
        if self.enableAO {
            self.color(
                self.colorRedTopLeft,
                self.colorGreenTopLeft,
                self.colorBlueTopLeft,
            );
            self.bright = self.brightnessTopLeft;
            self.vertex(var26, var30, var34, var40, var22);
            self.color(
                self.colorRedBottomLeft,
                self.colorGreenBottomLeft,
                self.colorBlueBottomLeft,
            );
            self.bright = self.brightnessBottomLeft;
            self.vertex(var26, var30, var32, var10, var14);
            self.color(
                self.colorRedBottomRight,
                self.colorGreenBottomRight,
                self.colorBlueBottomRight,
            );
            self.bright = self.brightnessBottomRight;
            self.vertex(var26, var28, var32, var20, var24);
            self.color(
                self.colorRedTopRight,
                self.colorGreenTopRight,
                self.colorBlueTopRight,
            );
            self.bright = self.brightnessTopRight;
            self.vertex(var26, var28, var34, var12, var16);
        } else {
            self.vertex(var26, var30, var34, var40, var22);
            self.vertex(var26, var30, var32, var10, var14);
            self.vertex(var26, var28, var32, var20, var24);
            self.vertex(var26, var28, var34, var12, var16);
        }
    }

    /// `RenderBlocks.renderFaceXPos`
    #[allow(
        unused_assignments,
        unused_mut,
        unused_variables,
        unused_parens,
        clippy::all
    )]
    pub fn face_x_pos(&mut self, var2: f64, var4: f64, var6: f64, mut var8: Icon) {
        if self.overrideBlockTexture.is_some() {
            var8 = self.overrideBlockTexture.unwrap();
        }
        let mut var10: f64 = var8.u(self.renderMinZ * 16.0f64);
        let mut var12: f64 = var8.u(self.renderMaxZ * 16.0f64);
        if self.field_152631_f {
            var12 = var8.u((1.0f64 - self.renderMinZ) * 16.0f64);
            var10 = var8.u((1.0f64 - self.renderMaxZ) * 16.0f64);
        }
        let mut var14: f64 = var8.v(16.0f64 - self.renderMaxY * 16.0f64);
        let mut var16: f64 = var8.v(16.0f64 - self.renderMinY * 16.0f64);
        if self.flipTexture {
            let mut var18: f64 = var10;
            var10 = var12;
            var12 = var18;
        }
        if self.renderMinZ < 0.0f64 || self.renderMaxZ > 1.0f64 {
            var10 = var8.min_u();
            var12 = var8.max_u();
        }
        if self.renderMinY < 0.0f64 || self.renderMaxY > 1.0f64 {
            var14 = var8.min_v();
            var16 = var8.max_v();
        }
        let mut var40: f64 = var12;
        let mut var20: f64 = var10;
        let mut var22: f64 = var14;
        let mut var24: f64 = var16;
        if self.uvRotateSouth == 2 {
            var10 = var8.u(self.renderMinY * 16.0f64);
            var14 = var8.v(16.0f64 - self.renderMinZ * 16.0f64);
            var12 = var8.u(self.renderMaxY * 16.0f64);
            var16 = var8.v(16.0f64 - self.renderMaxZ * 16.0f64);
            var22 = var14;
            var24 = var16;
            var40 = var10;
            var20 = var12;
            var14 = var16;
            var16 = var22;
        } else if self.uvRotateSouth == 1 {
            var10 = var8.u(16.0f64 - self.renderMaxY * 16.0f64);
            var14 = var8.v(self.renderMaxZ * 16.0f64);
            var12 = var8.u(16.0f64 - self.renderMinY * 16.0f64);
            var16 = var8.v(self.renderMinZ * 16.0f64);
            var40 = var12;
            var20 = var10;
            var10 = var40;
            var12 = var20;
            var22 = var16;
            var24 = var14;
        } else if self.uvRotateSouth == 3 {
            var10 = var8.u(16.0f64 - self.renderMinZ * 16.0f64);
            var12 = var8.u(16.0f64 - self.renderMaxZ * 16.0f64);
            var14 = var8.v(self.renderMaxY * 16.0f64);
            var16 = var8.v(self.renderMinY * 16.0f64);
            var40 = var12;
            var20 = var10;
            var22 = var14;
            var24 = var16;
        }
        let mut var26: f64 = var2 + self.renderMaxX;
        let mut var28: f64 = var4 + self.renderMinY;
        let mut var30: f64 = var4 + self.renderMaxY;
        let mut var32: f64 = var6 + self.renderMinZ;
        let mut var34: f64 = var6 + self.renderMaxZ;
        if self.renderFromInside {
            var32 = var6 + self.renderMaxZ;
            var34 = var6 + self.renderMinZ;
        }
        if self.enableAO {
            self.color(
                self.colorRedTopLeft,
                self.colorGreenTopLeft,
                self.colorBlueTopLeft,
            );
            self.bright = self.brightnessTopLeft;
            self.vertex(var26, var28, var34, var20, var24);
            self.color(
                self.colorRedBottomLeft,
                self.colorGreenBottomLeft,
                self.colorBlueBottomLeft,
            );
            self.bright = self.brightnessBottomLeft;
            self.vertex(var26, var28, var32, var12, var16);
            self.color(
                self.colorRedBottomRight,
                self.colorGreenBottomRight,
                self.colorBlueBottomRight,
            );
            self.bright = self.brightnessBottomRight;
            self.vertex(var26, var30, var32, var40, var22);
            self.color(
                self.colorRedTopRight,
                self.colorGreenTopRight,
                self.colorBlueTopRight,
            );
            self.bright = self.brightnessTopRight;
            self.vertex(var26, var30, var34, var10, var14);
        } else {
            self.vertex(var26, var28, var34, var20, var24);
            self.vertex(var26, var28, var32, var12, var16);
            self.vertex(var26, var30, var32, var40, var22);
            self.vertex(var26, var30, var34, var10, var14);
        }
    }

    fn reset_uv(&mut self) {
        self.uvRotateEast = 0;
        self.uvRotateWest = 0;
        self.uvRotateSouth = 0;
        self.uvRotateNorth = 0;
        self.uvRotateTop = 0;
        self.uvRotateBottom = 0;
    }

    /// `RenderBlocks.renderBlockLog` (render type 31: logs, hay)
    pub fn render_block_log(&mut self, x: i32, y: i32, z: i32) -> bool {
        let m = self.meta & 12;
        if m == 4 {
            self.uvRotateEast = 1;
            self.uvRotateWest = 1;
            self.uvRotateTop = 1;
            self.uvRotateBottom = 1;
        } else if m == 8 {
            self.uvRotateSouth = 1;
            self.uvRotateNorth = 1;
        }
        let r = self.render_standard(x, y, z);
        self.reset_uv();
        r
    }

    /// `RenderBlocks.renderBlockQuartz` (render type 39)
    pub fn render_block_quartz(&mut self, x: i32, y: i32, z: i32) -> bool {
        if self.meta == 3 {
            self.uvRotateEast = 1;
            self.uvRotateWest = 1;
            self.uvRotateTop = 1;
            self.uvRotateBottom = 1;
        } else if self.meta == 4 {
            self.uvRotateSouth = 1;
            self.uvRotateNorth = 1;
        }
        let r = self.render_standard(x, y, z);
        self.reset_uv();
        r
    }

    /// `RenderBlocks.renderPistonBase`; `all` is the extended look the
    /// moving-block renderer asks for.
    pub fn render_piston_base(&mut self, x: i32, y: i32, z: i32, all: bool) -> bool {
        let m = self.meta;
        let extended = all || m & 8 != 0;
        let o = m & 7;
        if extended {
            match o {
                0 => {
                    self.uvRotateEast = 3;
                    self.uvRotateWest = 3;
                    self.uvRotateSouth = 3;
                    self.uvRotateNorth = 3;
                    self.set_render_bounds(0.0, 0.25, 0.0, 1.0, 1.0, 1.0);
                }
                1 => self.set_render_bounds(0.0, 0.0, 0.0, 1.0, 0.75, 1.0),
                2 => {
                    self.uvRotateSouth = 1;
                    self.uvRotateNorth = 2;
                    self.set_render_bounds(0.0, 0.0, 0.25, 1.0, 1.0, 1.0);
                }
                3 => {
                    self.uvRotateSouth = 2;
                    self.uvRotateNorth = 1;
                    self.uvRotateTop = 3;
                    self.uvRotateBottom = 3;
                    self.set_render_bounds(0.0, 0.0, 0.0, 1.0, 1.0, 0.75);
                }
                4 => {
                    self.uvRotateEast = 1;
                    self.uvRotateWest = 2;
                    self.uvRotateTop = 2;
                    self.uvRotateBottom = 1;
                    self.set_render_bounds(0.25, 0.0, 0.0, 1.0, 1.0, 1.0);
                }
                5 => {
                    self.uvRotateEast = 2;
                    self.uvRotateWest = 1;
                    self.uvRotateTop = 1;
                    self.uvRotateBottom = 2;
                    self.set_render_bounds(0.0, 0.0, 0.0, 0.75, 1.0, 1.0);
                }
                _ => {}
            }
            // setShapeForRendering: the block bounds follow (as f32).
            let f = |v: f64| v as f32 as f64;
            let (a, b, c, d, e, g) = (
                f(self.renderMinX),
                f(self.renderMinY),
                f(self.renderMinZ),
                f(self.renderMaxX),
                f(self.renderMaxY),
                f(self.renderMaxZ),
            );
            self.set_render_bounds(a, b, c, d, e, g);
            self.render_standard(x, y, z);
            self.reset_uv();
            self.set_render_bounds(0.0, 0.0, 0.0, 1.0, 1.0, 1.0);
        } else {
            match o {
                0 => {
                    self.uvRotateEast = 3;
                    self.uvRotateWest = 3;
                    self.uvRotateSouth = 3;
                    self.uvRotateNorth = 3;
                }
                2 => {
                    self.uvRotateSouth = 1;
                    self.uvRotateNorth = 2;
                }
                3 => {
                    self.uvRotateSouth = 2;
                    self.uvRotateNorth = 1;
                    self.uvRotateTop = 3;
                    self.uvRotateBottom = 3;
                }
                4 => {
                    self.uvRotateEast = 1;
                    self.uvRotateWest = 2;
                    self.uvRotateTop = 2;
                    self.uvRotateBottom = 1;
                }
                5 => {
                    self.uvRotateEast = 2;
                    self.uvRotateWest = 1;
                    self.uvRotateTop = 1;
                    self.uvRotateBottom = 2;
                }
                _ => {}
            }
            self.render_standard(x, y, z);
            self.reset_uv();
        }
        true
    }

    fn rod_icon(&self) -> Icon {
        self.overrideBlockTexture
            .unwrap_or_else(|| Icon::new(self.atlas().named("piston_side")))
    }

    /// `RenderBlocks.renderPistonRodUD`
    #[allow(clippy::too_many_arguments)]
    fn rod_ud(&mut self, a: f64, b: f64, c: f64, d: f64, e: f64, f: f64, shade: f32, len: f64) {
        let i = self.rod_icon();
        let (u0, v0, u1, v1) = (i.min_u(), i.min_v(), i.u(len), i.v(4.0));
        self.color(shade, shade, shade);
        self.vertex(a, d, e, u1, v0);
        self.vertex(a, c, e, u0, v0);
        self.vertex(b, c, f, u0, v1);
        self.vertex(b, d, f, u1, v1);
    }

    /// `RenderBlocks.renderPistonRodSN`
    #[allow(clippy::too_many_arguments)]
    fn rod_sn(&mut self, a: f64, b: f64, c: f64, d: f64, e: f64, f: f64, shade: f32, len: f64) {
        let i = self.rod_icon();
        let (u0, v0, u1, v1) = (i.min_u(), i.min_v(), i.u(len), i.v(4.0));
        self.color(shade, shade, shade);
        self.vertex(a, c, f, u1, v0);
        self.vertex(a, c, e, u0, v0);
        self.vertex(b, d, e, u0, v1);
        self.vertex(b, d, f, u1, v1);
    }

    /// `RenderBlocks.renderPistonRodEW`
    #[allow(clippy::too_many_arguments)]
    fn rod_ew(&mut self, a: f64, b: f64, c: f64, d: f64, e: f64, f: f64, shade: f32, len: f64) {
        let i = self.rod_icon();
        let (u0, v0, u1, v1) = (i.min_u(), i.min_v(), i.u(len), i.v(4.0));
        self.color(shade, shade, shade);
        self.vertex(b, c, e, u1, v0);
        self.vertex(a, c, e, u0, v0);
        self.vertex(a, d, f, u0, v1);
        self.vertex(b, d, f, u1, v1);
    }

    /// `RenderBlocks.renderPistonExtension`; `long` gives the full-length arm.
    pub fn render_piston_extension(&mut self, x: i32, y: i32, z: i32, long: bool) -> bool {
        let o = self.meta & 7;
        let l = if long { 1.0f32 } else { 0.5f32 };
        let len = if long { 16.0 } else { 8.0 };
        // Java adds the float offsets to world coordinates.
        let (ox, oz) = (self.c().r.ox, self.c().r.oz);
        let (xf, yf, zf) = ((x + ox) as f32, y as f32, (z + oz) as f32);
        let p = |v: f32| v as f64;
        let px = |v: f32| v as f64 - ox as f64;
        let pz = |v: f32| v as f64 - oz as f64;
        match o {
            0 => {
                self.uvRotateEast = 3;
                self.uvRotateWest = 3;
                self.uvRotateSouth = 3;
                self.uvRotateNorth = 3;
                self.set_render_bounds(0.0, 0.0, 0.0, 1.0, 0.25, 1.0);
                self.render_standard(x, y, z);
                let (y0, y1) = (p(yf + 0.25), p(yf + 0.25 + l));
                self.rod_ud(
                    px(xf + 0.375),
                    px(xf + 0.625),
                    y0,
                    y1,
                    pz(zf + 0.625),
                    pz(zf + 0.625),
                    0.8,
                    len,
                );
                self.rod_ud(
                    px(xf + 0.625),
                    px(xf + 0.375),
                    y0,
                    y1,
                    pz(zf + 0.375),
                    pz(zf + 0.375),
                    0.8,
                    len,
                );
                self.rod_ud(
                    px(xf + 0.375),
                    px(xf + 0.375),
                    y0,
                    y1,
                    pz(zf + 0.375),
                    pz(zf + 0.625),
                    0.6,
                    len,
                );
                self.rod_ud(
                    px(xf + 0.625),
                    px(xf + 0.625),
                    y0,
                    y1,
                    pz(zf + 0.625),
                    pz(zf + 0.375),
                    0.6,
                    len,
                );
            }
            1 => {
                self.set_render_bounds(0.0, 0.75, 0.0, 1.0, 1.0, 1.0);
                self.render_standard(x, y, z);
                let (y0, y1) = (p(yf - 0.25 + 1.0 - l), p(yf - 0.25 + 1.0));
                self.rod_ud(
                    px(xf + 0.375),
                    px(xf + 0.625),
                    y0,
                    y1,
                    pz(zf + 0.625),
                    pz(zf + 0.625),
                    0.8,
                    len,
                );
                self.rod_ud(
                    px(xf + 0.625),
                    px(xf + 0.375),
                    y0,
                    y1,
                    pz(zf + 0.375),
                    pz(zf + 0.375),
                    0.8,
                    len,
                );
                self.rod_ud(
                    px(xf + 0.375),
                    px(xf + 0.375),
                    y0,
                    y1,
                    pz(zf + 0.375),
                    pz(zf + 0.625),
                    0.6,
                    len,
                );
                self.rod_ud(
                    px(xf + 0.625),
                    px(xf + 0.625),
                    y0,
                    y1,
                    pz(zf + 0.625),
                    pz(zf + 0.375),
                    0.6,
                    len,
                );
            }
            2 => {
                self.uvRotateSouth = 1;
                self.uvRotateNorth = 2;
                self.set_render_bounds(0.0, 0.0, 0.0, 1.0, 1.0, 0.25);
                self.render_standard(x, y, z);
                let (z0, z1) = (pz(zf + 0.25), pz(zf + 0.25 + l));
                self.rod_sn(
                    px(xf + 0.375),
                    px(xf + 0.375),
                    p(yf + 0.625),
                    p(yf + 0.375),
                    z0,
                    z1,
                    0.6,
                    len,
                );
                self.rod_sn(
                    px(xf + 0.625),
                    px(xf + 0.625),
                    p(yf + 0.375),
                    p(yf + 0.625),
                    z0,
                    z1,
                    0.6,
                    len,
                );
                self.rod_sn(
                    px(xf + 0.375),
                    px(xf + 0.625),
                    p(yf + 0.375),
                    p(yf + 0.375),
                    z0,
                    z1,
                    0.5,
                    len,
                );
                self.rod_sn(
                    px(xf + 0.625),
                    px(xf + 0.375),
                    p(yf + 0.625),
                    p(yf + 0.625),
                    z0,
                    z1,
                    1.0,
                    len,
                );
            }
            3 => {
                self.uvRotateSouth = 2;
                self.uvRotateNorth = 1;
                self.uvRotateTop = 3;
                self.uvRotateBottom = 3;
                self.set_render_bounds(0.0, 0.0, 0.75, 1.0, 1.0, 1.0);
                self.render_standard(x, y, z);
                let (z0, z1) = (pz(zf - 0.25 + 1.0 - l), pz(zf - 0.25 + 1.0));
                self.rod_sn(
                    px(xf + 0.375),
                    px(xf + 0.375),
                    p(yf + 0.625),
                    p(yf + 0.375),
                    z0,
                    z1,
                    0.6,
                    len,
                );
                self.rod_sn(
                    px(xf + 0.625),
                    px(xf + 0.625),
                    p(yf + 0.375),
                    p(yf + 0.625),
                    z0,
                    z1,
                    0.6,
                    len,
                );
                self.rod_sn(
                    px(xf + 0.375),
                    px(xf + 0.625),
                    p(yf + 0.375),
                    p(yf + 0.375),
                    z0,
                    z1,
                    0.5,
                    len,
                );
                self.rod_sn(
                    px(xf + 0.625),
                    px(xf + 0.375),
                    p(yf + 0.625),
                    p(yf + 0.625),
                    z0,
                    z1,
                    1.0,
                    len,
                );
            }
            4 => {
                self.uvRotateEast = 1;
                self.uvRotateWest = 2;
                self.uvRotateTop = 2;
                self.uvRotateBottom = 1;
                self.set_render_bounds(0.0, 0.0, 0.0, 0.25, 1.0, 1.0);
                self.render_standard(x, y, z);
                let (x0, x1) = (px(xf + 0.25), px(xf + 0.25 + l));
                self.rod_ew(
                    x0,
                    x1,
                    p(yf + 0.375),
                    p(yf + 0.375),
                    pz(zf + 0.625),
                    pz(zf + 0.375),
                    0.5,
                    len,
                );
                self.rod_ew(
                    x0,
                    x1,
                    p(yf + 0.625),
                    p(yf + 0.625),
                    pz(zf + 0.375),
                    pz(zf + 0.625),
                    1.0,
                    len,
                );
                self.rod_ew(
                    x0,
                    x1,
                    p(yf + 0.375),
                    p(yf + 0.625),
                    pz(zf + 0.375),
                    pz(zf + 0.375),
                    0.6,
                    len,
                );
                self.rod_ew(
                    x0,
                    x1,
                    p(yf + 0.625),
                    p(yf + 0.375),
                    pz(zf + 0.625),
                    pz(zf + 0.625),
                    0.6,
                    len,
                );
            }
            5 => {
                self.uvRotateEast = 2;
                self.uvRotateWest = 1;
                self.uvRotateTop = 1;
                self.uvRotateBottom = 2;
                self.set_render_bounds(0.75, 0.0, 0.0, 1.0, 1.0, 1.0);
                self.render_standard(x, y, z);
                let (x0, x1) = (px(xf - 0.25 + 1.0 - l), px(xf - 0.25 + 1.0));
                self.rod_ew(
                    x0,
                    x1,
                    p(yf + 0.375),
                    p(yf + 0.375),
                    pz(zf + 0.625),
                    pz(zf + 0.375),
                    0.5,
                    len,
                );
                self.rod_ew(
                    x0,
                    x1,
                    p(yf + 0.625),
                    p(yf + 0.625),
                    pz(zf + 0.375),
                    pz(zf + 0.625),
                    1.0,
                    len,
                );
                self.rod_ew(
                    x0,
                    x1,
                    p(yf + 0.375),
                    p(yf + 0.625),
                    pz(zf + 0.375),
                    pz(zf + 0.375),
                    0.6,
                    len,
                );
                self.rod_ew(
                    x0,
                    x1,
                    p(yf + 0.625),
                    p(yf + 0.375),
                    pz(zf + 0.625),
                    pz(zf + 0.625),
                    0.6,
                    len,
                );
            }
            _ => {}
        }
        self.reset_uv();
        self.set_render_bounds(0.0, 0.0, 0.0, 1.0, 1.0, 1.0);
        true
    }

    /// `RenderBlocks.renderBlockSandFalling`: the block centred on the
    /// origin, flat shaded, lit with one brightness.
    pub fn render_sand_falling(&mut self, bright: i32) {
        self.set_render_bounds(0.0, 0.0, 0.0, 1.0, 1.0, 1.0);
        self.bright = bright;
        self.color(0.5, 0.5, 0.5);
        let i = self.side_icon(0);
        self.face_y_neg(-0.5, -0.5, -0.5, i);
        self.color(1.0, 1.0, 1.0);
        let i = self.side_icon(1);
        self.face_y_pos(-0.5, -0.5, -0.5, i);
        self.color(0.8, 0.8, 0.8);
        let i = self.side_icon(2);
        self.face_z_neg(-0.5, -0.5, -0.5, i);
        self.color(0.8, 0.8, 0.8);
        let i = self.side_icon(3);
        self.face_z_pos(-0.5, -0.5, -0.5, i);
        self.color(0.6, 0.6, 0.6);
        let i = self.side_icon(4);
        self.face_x_neg(-0.5, -0.5, -0.5, i);
        self.color(0.6, 0.6, 0.6);
        let i = self.side_icon(5);
        self.face_x_pos(-0.5, -0.5, -0.5, i);
    }

    /// `RenderBlocks.renderBlockAnvilOrient`: the four boxes of an anvil.
    /// `item` is the inventory form (orientation 0, faces drawn at the
    /// origin without a world, `renderBlockAsItem` type 35).
    pub fn render_anvil(&mut self, x: i32, y: i32, z: i32, item: bool) -> bool {
        let o = if item { 0 } else { self.meta & 3 };
        let mut swap = false;
        match o {
            0 => {
                self.uvRotateSouth = 2;
                self.uvRotateNorth = 1;
                self.uvRotateTop = 3;
                self.uvRotateBottom = 3;
            }
            1 => {
                self.uvRotateEast = 1;
                self.uvRotateWest = 2;
                self.uvRotateTop = 2;
                self.uvRotateBottom = 1;
                swap = true;
            }
            2 => {
                self.uvRotateSouth = 1;
                self.uvRotateNorth = 2;
            }
            _ => {
                self.uvRotateEast = 2;
                self.uvRotateWest = 1;
                self.uvRotateTop = 1;
                self.uvRotateBottom = 2;
                swap = true;
            }
        }
        let base = Icon::new(self.atlas().named("anvil_base"));
        let mut h = 0.0f32;
        // renderBlockAnvilRotate: part, width, height, depth
        for (part, w, ht, d) in [
            (0, 0.75f32, 0.25f32, 0.75f32),
            (1, 0.5, 0.0625, 0.625),
            (2, 0.25, 0.3125, 0.5),
            (3, 0.625, 0.375, 1.0),
        ] {
            let (mut a, mut b) = (w, d);
            if swap {
                std::mem::swap(&mut a, &mut b);
            }
            a /= 2.0;
            b /= 2.0;
            // anvilRenderSide: only the top part shows the damaged top
            self.overrideBlockTexture = if part == 3 { None } else { Some(base) };
            self.set_render_bounds(
                (0.5 - a) as f64,
                h as f64,
                (0.5 - b) as f64,
                (0.5 + a) as f64,
                (h + ht) as f64,
                (0.5 + b) as f64,
            );
            if item {
                let i = self.side_icon(0);
                self.face_y_neg(0.0, 0.0, 0.0, i);
                let i = self.side_icon(1);
                self.face_y_pos(0.0, 0.0, 0.0, i);
                let i = self.side_icon(2);
                self.face_z_neg(0.0, 0.0, 0.0, i);
                let i = self.side_icon(3);
                self.face_z_pos(0.0, 0.0, 0.0, i);
                let i = self.side_icon(4);
                self.face_x_neg(0.0, 0.0, 0.0, i);
                let i = self.side_icon(5);
                self.face_x_pos(0.0, 0.0, 0.0, i);
            } else {
                self.render_standard(x, y, z);
            }
            h += ht;
        }
        self.overrideBlockTexture = None;
        self.set_render_bounds(0.0, 0.0, 0.0, 1.0, 1.0, 1.0);
        self.uvRotateEast = 0;
        self.uvRotateWest = 0;
        self.uvRotateSouth = 0;
        self.uvRotateNorth = 0;
        self.uvRotateTop = 0;
        self.uvRotateBottom = 0;
        true
    }

    /// `RenderBlocks.renderBlockBrewingStand`
    /// `renderBlockLever`
    pub fn render_block_lever(&mut self, x: i32, y: i32, z: i32) -> bool {
        use crate::util::math::{cos, sin};
        let var5 = self.meta;
        let var6 = var5 & 7;
        let var7 = (var5 & 8) > 0;
        let var9 = self.overrideBlockTexture.is_some();
        if !var9 {
            self.overrideBlockTexture = Some(Icon::new(self.atlas().named("cobblestone")));
        }
        let var10 = 0.25f32;
        let var11 = 0.1875f32;
        let var12 = 0.1875f32;
        let d = |v: f32| v as f64;
        match var6 {
            5 => self.set_render_bounds(
                d(0.5 - var11),
                0.0,
                d(0.5 - var10),
                d(0.5 + var11),
                d(var12),
                d(0.5 + var10),
            ),
            6 => self.set_render_bounds(
                d(0.5 - var10),
                0.0,
                d(0.5 - var11),
                d(0.5 + var10),
                d(var12),
                d(0.5 + var11),
            ),
            4 => self.set_render_bounds(
                d(0.5 - var11),
                d(0.5 - var10),
                d(1.0 - var12),
                d(0.5 + var11),
                d(0.5 + var10),
                1.0,
            ),
            3 => self.set_render_bounds(
                d(0.5 - var11),
                d(0.5 - var10),
                0.0,
                d(0.5 + var11),
                d(0.5 + var10),
                d(var12),
            ),
            2 => self.set_render_bounds(
                d(1.0 - var12),
                d(0.5 - var10),
                d(0.5 - var11),
                1.0,
                d(0.5 + var10),
                d(0.5 + var11),
            ),
            1 => self.set_render_bounds(
                0.0,
                d(0.5 - var10),
                d(0.5 - var11),
                d(var12),
                d(0.5 + var10),
                d(0.5 + var11),
            ),
            0 => self.set_render_bounds(
                d(0.5 - var10),
                d(1.0 - var12),
                d(0.5 - var11),
                d(0.5 + var10),
                1.0,
                d(0.5 + var11),
            ),
            _ => self.set_render_bounds(
                d(0.5 - var11),
                d(1.0 - var12),
                d(0.5 - var10),
                d(0.5 + var11),
                1.0,
                d(0.5 + var10),
            ),
        }
        self.render_standard(x, y, z);
        if !var9 {
            self.overrideBlockTexture = None;
        }
        self.bright = self.mixed(x, y, z);
        self.color(1.0, 1.0, 1.0);
        let var13 = match self.overrideBlockTexture {
            Some(i) => i,
            None => Icon::new(self.atlas().named("lever")),
        };
        let mut var14 = var13.min_u();
        let mut var16 = var13.min_v();
        let mut var18 = var13.max_u();
        let mut var20 = var13.max_v();
        let var23 = d(0.0625f32);
        let var24 = d(0.0625f32);
        let var25 = d(0.625f32);
        let mut var22: [[f64; 3]; 8] = [
            [-var23, 0.0, -var24],
            [var23, 0.0, -var24],
            [var23, 0.0, var24],
            [-var23, 0.0, var24],
            [-var23, var25, -var24],
            [var23, var25, -var24],
            [var23, var25, var24],
            [-var23, var25, var24],
        ];
        // Vec3.rotateAroundX / Y / Z
        let rot_x = |v: &mut [f64; 3], a: f32| {
            let (c, s) = (cos(a) as f64, sin(a) as f64);
            let (y, z) = (v[1] * c + v[2] * s, v[2] * c - v[1] * s);
            v[1] = y;
            v[2] = z;
        };
        let rot_y = |v: &mut [f64; 3], a: f32| {
            let (c, s) = (cos(a) as f64, sin(a) as f64);
            let (x, z) = (v[0] * c + v[2] * s, v[2] * c - v[0] * s);
            v[0] = x;
            v[2] = z;
        };
        let rot_z = |v: &mut [f64; 3], a: f32| {
            let (c, s) = (cos(a) as f64, sin(a) as f64);
            let (x, y) = (v[0] * c + v[1] * s, v[1] * c - v[0] * s);
            v[0] = x;
            v[1] = y;
        };
        let pi = std::f32::consts::PI;
        let (xf, yf, zf) = (x as f64, y as f64, z as f64);
        for v in &mut var22 {
            if var7 {
                v[2] -= 0.0625;
                rot_x(v, pi * 2.0 / 9.0);
            } else {
                v[2] += 0.0625;
                rot_x(v, -pi * 2.0 / 9.0);
            }
            if var6 == 0 || var6 == 7 {
                rot_z(v, pi);
            }
            if var6 == 6 || var6 == 0 {
                rot_y(v, (std::f64::consts::PI / 2.0) as f32);
            }
            if var6 > 0 && var6 < 5 {
                v[1] -= 0.375;
                rot_x(v, (std::f64::consts::PI / 2.0) as f32);
                if var6 == 4 {
                    rot_y(v, 0.0);
                }
                if var6 == 3 {
                    rot_y(v, pi);
                }
                if var6 == 2 {
                    rot_y(v, (std::f64::consts::PI / 2.0) as f32);
                }
                if var6 == 1 {
                    rot_y(v, (-std::f64::consts::PI / 2.0) as f32);
                }
                v[0] += xf + 0.5;
                v[1] += d(y as f32 + 0.5);
                v[2] += zf + 0.5;
            } else if var6 != 0 && var6 != 7 {
                v[0] += xf + 0.5;
                v[1] += d(y as f32 + 0.125);
                v[2] += zf + 0.5;
            } else {
                v[0] += xf + 0.5;
                v[1] += d(y as f32 + 0.875);
                v[2] += zf + 0.5;
            }
        }
        let _ = yf;
        for var30 in 0..6 {
            if var30 == 0 {
                var14 = var13.u(7.0);
                var16 = var13.v(6.0);
                var18 = var13.u(9.0);
                var20 = var13.v(8.0);
            } else if var30 == 2 {
                var14 = var13.u(7.0);
                var16 = var13.v(6.0);
                var18 = var13.u(9.0);
                var20 = var13.max_v();
            }
            let q: [usize; 4] = match var30 {
                0 => [0, 1, 2, 3],
                1 => [7, 6, 5, 4],
                2 => [1, 0, 4, 5],
                3 => [2, 1, 5, 6],
                4 => [3, 2, 6, 7],
                _ => [0, 3, 7, 4],
            };
            let (a, b, c, e) = (var22[q[0]], var22[q[1]], var22[q[2]], var22[q[3]]);
            self.vertex(a[0], a[1], a[2], var14, var20);
            self.vertex(b[0], b[1], b[2], var18, var20);
            self.vertex(c[0], c[1], c[2], var18, var16);
            self.vertex(e[0], e[1], e[2], var14, var16);
        }
        true
    }

    /// `renderBlockCocoa`: the pod for its growth stage hanging from the
    /// log on its side, and its stalk.
    pub fn render_block_cocoa(&mut self, x: i32, y: i32, z: i32) -> bool {
        self.bright = self.mixed(x, y, z);
        self.color(1.0, 1.0, 1.0);
        let m = self.meta;
        let dir = m & 3;
        let stage = (m & 12) >> 2;
        let name = match stage {
            0 => "cocoa_stage_0",
            1 => "cocoa_stage_1",
            _ => "cocoa_stage_2",
        };
        let icon = Icon::new(self.atlas().named(name));
        let w = 4 + stage * 2;
        let h = 5 + stage * 2;
        let (wf, hf) = (w as f64, h as f64);
        let mut u0 = icon.u(15.0 - wf);
        let mut u1 = icon.u(15.0);
        let mut v0 = icon.v(4.0);
        let mut v1 = icon.v(4.0 + hf);
        let (ox, oz) = match dir {
            0 => (8.0 - (w / 2) as f64, 15.0 - wf),
            1 => (1.0, 8.0 - (w / 2) as f64),
            2 => (8.0 - (w / 2) as f64, 1.0),
            _ => (15.0 - wf, 8.0 - (w / 2) as f64),
        };
        let (xf, yf, zf) = (x as f64, y as f64, z as f64);
        let x0 = xf + ox / 16.0;
        let x1 = xf + (ox + wf) / 16.0;
        let y0 = yf + (12.0 - hf) / 16.0;
        let y1 = yf + 0.75;
        let z0 = zf + oz / 16.0;
        let z1 = zf + (oz + wf) / 16.0;
        self.vertex(x0, y0, z0, u0, v1);
        self.vertex(x0, y0, z1, u1, v1);
        self.vertex(x0, y1, z1, u1, v0);
        self.vertex(x0, y1, z0, u0, v0);
        self.vertex(x1, y0, z1, u0, v1);
        self.vertex(x1, y0, z0, u1, v1);
        self.vertex(x1, y1, z0, u1, v0);
        self.vertex(x1, y1, z1, u0, v0);
        self.vertex(x1, y0, z0, u0, v1);
        self.vertex(x0, y0, z0, u1, v1);
        self.vertex(x0, y1, z0, u1, v0);
        self.vertex(x1, y1, z0, u0, v0);
        self.vertex(x0, y0, z1, u0, v1);
        self.vertex(x1, y0, z1, u1, v1);
        self.vertex(x1, y1, z1, u1, v0);
        self.vertex(x0, y1, z1, u0, v0);
        // the top and bottom
        let mut top = w;
        if stage >= 2 {
            top -= 1;
        }
        u0 = icon.min_u();
        u1 = icon.u(top as f64);
        v0 = icon.v(0.0);
        v1 = icon.v(top as f64);
        self.vertex(x0, y1, z1, u0, v1);
        self.vertex(x1, y1, z1, u1, v1);
        self.vertex(x1, y1, z0, u1, v0);
        self.vertex(x0, y1, z0, u0, v0);
        self.vertex(x0, y0, z0, u0, v0);
        self.vertex(x1, y0, z0, u1, v0);
        self.vertex(x1, y0, z1, u1, v1);
        self.vertex(x0, y0, z1, u0, v1);
        // the stalk
        u0 = icon.u(12.0);
        u1 = icon.max_u();
        v0 = icon.v(0.0);
        v1 = icon.v(4.0);
        let (sx, sz) = match dir {
            0 => {
                std::mem::swap(&mut u0, &mut u1);
                (8.0, 12.0)
            }
            1 => (0.0, 8.0),
            2 => (8.0, 0.0),
            _ => {
                std::mem::swap(&mut u0, &mut u1);
                (12.0, 8.0)
            }
        };
        let x0 = xf + sx / 16.0;
        let x1 = xf + (sx + 4.0) / 16.0;
        let y0 = yf + 0.75;
        let y1 = yf + 1.0;
        let z0 = zf + sz / 16.0;
        let z1 = zf + (sz + 4.0) / 16.0;
        if dir == 2 || dir == 0 {
            self.vertex(x0, y0, z0, u1, v1);
            self.vertex(x0, y0, z1, u0, v1);
            self.vertex(x0, y1, z1, u0, v0);
            self.vertex(x0, y1, z0, u1, v0);
            self.vertex(x0, y0, z1, u0, v1);
            self.vertex(x0, y0, z0, u1, v1);
            self.vertex(x0, y1, z0, u1, v0);
            self.vertex(x0, y1, z1, u0, v0);
        } else {
            self.vertex(x1, y0, z0, u0, v1);
            self.vertex(x0, y0, z0, u1, v1);
            self.vertex(x0, y1, z0, u1, v0);
            self.vertex(x1, y1, z0, u0, v0);
            self.vertex(x0, y0, z0, u1, v1);
            self.vertex(x1, y0, z0, u0, v1);
            self.vertex(x1, y1, z0, u0, v0);
            self.vertex(x0, y1, z0, u1, v0);
        }
        true
    }

    /// `renderBlockBeacon`: a glass cube around an obsidian base and the
    /// beacon itself.
    pub fn render_block_beacon(&mut self, x: i32, y: i32, z: i32) -> bool {
        let f = 0.1875f64;
        self.overrideBlockTexture = Some(Icon::new(self.atlas().named("glass")));
        self.set_render_bounds(0.0, 0.0, 0.0, 1.0, 1.0, 1.0);
        self.render_standard(x, y, z);
        let all = self.renderAllFaces;
        self.renderAllFaces = true;
        self.overrideBlockTexture = Some(Icon::new(self.atlas().named("obsidian")));
        self.set_render_bounds(0.125, 0.00625f32 as f64, 0.125, 0.875, f, 0.875);
        self.render_standard(x, y, z);
        self.overrideBlockTexture = Some(Icon::new(self.atlas().named("beacon")));
        self.set_render_bounds(0.1875, f, 0.1875, 0.8125, 0.875, 0.8125);
        self.render_standard(x, y, z);
        self.renderAllFaces = all;
        self.overrideBlockTexture = None;
        true
    }

    pub fn render_brewing_stand(&mut self, x: i32, y: i32, z: i32) -> bool {
        self.set_render_bounds(0.4375, 0.0, 0.4375, 0.5625, 0.875, 0.5625);
        self.render_standard(x, y, z);
        self.overrideBlockTexture = Some(Icon::new(self.atlas().named("brewing_stand_base")));
        let all = self.renderAllFaces;
        self.renderAllFaces = true;
        self.set_render_bounds(0.5625, 0.0, 0.3125, 0.9375, 0.125, 0.6875);
        self.render_standard(x, y, z);
        self.set_render_bounds(0.125, 0.0, 0.0625, 0.5, 0.125, 0.4375);
        self.render_standard(x, y, z);
        self.set_render_bounds(0.125, 0.0, 0.5625, 0.5, 0.125, 0.9375);
        self.render_standard(x, y, z);
        self.renderAllFaces = all;
        self.overrideBlockTexture = None;
        self.bright = self.mixed(x, y, z);
        self.color(1.0, 1.0, 1.0);
        let icon = Icon::new(self.atlas().named("brewing_stand"));
        let (v0, v1) = (icon.min_v(), icon.max_v());
        let m = self.meta;
        let (xf, yf, zf) = (x as f64, y as f64, z as f64);
        for i in 0..3 {
            let a = i as f64 * std::f64::consts::PI * 2.0 / 3.0 + std::f64::consts::PI / 2.0;
            let u0 = icon.u(8.0);
            let mut u1 = icon.max_u();
            if m & 1 << i != 0 {
                u1 = icon.min_u();
            }
            let (x0, z0) = (xf + 0.5, zf + 0.5);
            let x1 = xf + 0.5 + a.sin() * 8.0 / 16.0;
            let z1 = zf + 0.5 + a.cos() * 8.0 / 16.0;
            self.vertex(x0, yf + 1.0, z0, u0, v0);
            self.vertex(x0, yf, z0, u0, v1);
            self.vertex(x1, yf, z1, u1, v1);
            self.vertex(x1, yf + 1.0, z1, u1, v0);
            self.vertex(x1, yf + 1.0, z1, u1, v0);
            self.vertex(x1, yf, z1, u1, v1);
            self.vertex(x0, yf, z0, u0, v1);
            self.vertex(x0, yf + 1.0, z0, u0, v0);
        }
        self.set_render_bounds(0.0, 0.0, 0.0, 1.0, 0.125, 1.0);
        true
    }

    /// `renderStandardBlock` over a list of `setRenderBounds` boxes.
    fn std_boxes(&mut self, x: i32, y: i32, z: i32, boxes: &[[f32; 6]]) {
        for b in boxes {
            self.set_render_bounds(
                b[0] as f64,
                b[1] as f64,
                b[2] as f64,
                b[3] as f64,
                b[4] as f64,
                b[5] as f64,
            );
            self.render_standard(x, y, z);
        }
    }

    /// `renderBlockFenceGate` (render type 21)
    pub fn render_block_fence_gate(&mut self, x: i32, y: i32, z: i32) -> bool {
        let meta = self.meta;
        let open = meta & 4 != 0;
        let dir = meta & 3;
        let (mut v9, mut v10, mut v11, mut v12, mut v13, mut v14) =
            (0.375f32, 0.5625f32, 0.75f32, 0.9375f32, 0.3125f32, 1.0f32);
        let wall = |dx: i32, dz: i32| self.block_at(x + dx, y, z + dz) == block::COBBLESTONE_WALL;
        if (dir == 2 || dir == 0) && wall(-1, 0) && wall(1, 0)
            || (dir == 3 || dir == 1) && wall(0, -1) && wall(0, 1)
        {
            v9 -= 0.1875;
            v10 -= 0.1875;
            v11 -= 0.1875;
            v12 -= 0.1875;
            v13 -= 0.1875;
            v14 -= 0.1875;
        }
        let all = self.renderAllFaces;
        self.renderAllFaces = true;
        if dir != 3 && dir != 1 {
            self.std_boxes(
                x,
                y,
                z,
                &[
                    [0.0, v13, 0.4375, 0.125, v14, 0.5625],
                    [0.875, v13, 0.4375, 1.0, v14, 0.5625],
                ],
            );
        } else {
            self.uvRotateTop = 1;
            self.std_boxes(
                x,
                y,
                z,
                &[
                    [0.4375, v13, 0.0, 0.5625, v14, 0.125],
                    [0.4375, v13, 0.875, 0.5625, v14, 1.0],
                ],
            );
            self.uvRotateTop = 0;
        }
        if open {
            if dir == 2 || dir == 0 {
                self.uvRotateTop = 1;
            }
            match dir {
                3 => self.std_boxes(
                    x,
                    y,
                    z,
                    &[
                        [0.8125, v9, 0.0, 0.9375, v12, 0.125],
                        [0.8125, v9, 0.875, 0.9375, v12, 1.0],
                        [0.5625, v9, 0.0, 0.8125, v10, 0.125],
                        [0.5625, v9, 0.875, 0.8125, v10, 1.0],
                        [0.5625, v11, 0.0, 0.8125, v12, 0.125],
                        [0.5625, v11, 0.875, 0.8125, v12, 1.0],
                    ],
                ),
                1 => self.std_boxes(
                    x,
                    y,
                    z,
                    &[
                        [0.0625, v9, 0.0, 0.1875, v12, 0.125],
                        [0.0625, v9, 0.875, 0.1875, v12, 1.0],
                        [0.1875, v9, 0.0, 0.4375, v10, 0.125],
                        [0.1875, v9, 0.875, 0.4375, v10, 1.0],
                        [0.1875, v11, 0.0, 0.4375, v12, 0.125],
                        [0.1875, v11, 0.875, 0.4375, v12, 1.0],
                    ],
                ),
                0 => self.std_boxes(
                    x,
                    y,
                    z,
                    &[
                        [0.0, v9, 0.8125, 0.125, v12, 0.9375],
                        [0.875, v9, 0.8125, 1.0, v12, 0.9375],
                        [0.0, v9, 0.5625, 0.125, v10, 0.8125],
                        [0.875, v9, 0.5625, 1.0, v10, 0.8125],
                        [0.0, v11, 0.5625, 0.125, v12, 0.8125],
                        [0.875, v11, 0.5625, 1.0, v12, 0.8125],
                    ],
                ),
                _ => self.std_boxes(
                    x,
                    y,
                    z,
                    &[
                        [0.0, v9, 0.0625, 0.125, v12, 0.1875],
                        [0.875, v9, 0.0625, 1.0, v12, 0.1875],
                        [0.0, v9, 0.1875, 0.125, v10, 0.4375],
                        [0.875, v9, 0.1875, 1.0, v10, 0.4375],
                        [0.0, v11, 0.1875, 0.125, v12, 0.4375],
                        [0.875, v11, 0.1875, 1.0, v12, 0.4375],
                    ],
                ),
            }
        } else if dir != 3 && dir != 1 {
            self.std_boxes(
                x,
                y,
                z,
                &[
                    [0.375, v9, 0.4375, 0.5, v12, 0.5625],
                    [0.5, v9, 0.4375, 0.625, v12, 0.5625],
                    [0.625, v9, 0.4375, 0.875, v10, 0.5625],
                    [0.625, v11, 0.4375, 0.875, v12, 0.5625],
                    [0.125, v9, 0.4375, 0.375, v10, 0.5625],
                    [0.125, v11, 0.4375, 0.375, v12, 0.5625],
                ],
            );
        } else {
            self.uvRotateTop = 1;
            self.std_boxes(
                x,
                y,
                z,
                &[
                    [0.4375, v9, 0.375, 0.5625, v12, 0.5],
                    [0.4375, v9, 0.5, 0.5625, v12, 0.625],
                    [0.4375, v9, 0.625, 0.5625, v10, 0.875],
                    [0.4375, v11, 0.625, 0.5625, v12, 0.875],
                    [0.4375, v9, 0.125, 0.5625, v10, 0.375],
                    [0.4375, v11, 0.125, 0.5625, v12, 0.375],
                ],
            );
        }
        self.renderAllFaces = all;
        self.uvRotateTop = 0;
        self.set_render_bounds(0.0, 0.0, 0.0, 1.0, 1.0, 1.0);
        true
    }

    /// `BlockWall.canConnectWallTo`
    fn wall_connects(&self, x: i32, y: i32, z: i32) -> bool {
        let id = self.block_at(x, y, z);
        crate::shapes::wall_connects(id)
    }

    /// `renderBlockWall` (render type 32)
    pub fn render_block_wall(&mut self, x: i32, y: i32, z: i32) -> bool {
        let w = self.wall_connects(x - 1, y, z);
        let e = self.wall_connects(x + 1, y, z);
        let n = self.wall_connects(x, y, z - 1);
        let s = self.wall_connects(x, y, z + 1);
        let ns = n && s && !w && !e;
        let ew = !n && !s && w && e;
        let air_above = block::material(self.block_at(x, y + 1, z)) == block::Material::Air;
        if (ns || ew) && air_above {
            if ns {
                self.std_boxes(x, y, z, &[[0.3125, 0.0, 0.0, 0.6875, 0.8125, 1.0]]);
            } else {
                self.std_boxes(x, y, z, &[[0.0, 0.0, 0.3125, 1.0, 0.8125, 0.6875]]);
            }
        } else {
            self.std_boxes(x, y, z, &[[0.25, 0.0, 0.25, 0.75, 1.0, 0.75]]);
            if w {
                self.std_boxes(x, y, z, &[[0.0, 0.0, 0.3125, 0.25, 0.8125, 0.6875]]);
            }
            if e {
                self.std_boxes(x, y, z, &[[0.75, 0.0, 0.3125, 1.0, 0.8125, 0.6875]]);
            }
            if n {
                self.std_boxes(x, y, z, &[[0.3125, 0.0, 0.0, 0.6875, 0.8125, 0.25]]);
            }
            if s {
                self.std_boxes(x, y, z, &[[0.3125, 0.0, 0.75, 0.6875, 0.8125, 1.0]]);
            }
        }
        true
    }

    /// `renderBlockBed` (render type 14); the render bounds are the bed's
    /// (`setRenderBoundsFromBlock`: 0.5625 high).
    pub fn render_block_bed(&mut self, x: i32, y: i32, z: i32) -> bool {
        self.set_render_bounds(0.0, 0.0, 0.0, 1.0, 0.5625, 1.0);
        let meta = self.meta;
        let dir = meta & 3;
        let head = meta & 8 != 0;
        let (bottom_c, top_c, ns_c, ew_c) = (0.5f32, 1.0f32, 0.8f32, 0.6f32);
        let own = self.mixed(x, y, z);
        let (xf, yf, zf) = (x as f64, y as f64, z as f64);
        // the underside, 3/16 up
        self.bright = own;
        self.color(bottom_c, bottom_c, bottom_c);
        let i = self.icon(x, y, z, 0);
        let (u0, u1, v0, v1) = (i.min_u(), i.max_u(), i.min_v(), i.max_v());
        let (x0, x1) = (xf + self.renderMinX, xf + self.renderMaxX);
        let yb = yf + self.renderMinY + 0.1875;
        let (z0, z1) = (zf + self.renderMinZ, zf + self.renderMaxZ);
        self.vertex(x0, yb, z1, u0, v1);
        self.vertex(x0, yb, z0, u0, v0);
        self.vertex(x1, yb, z0, u1, v0);
        self.vertex(x1, yb, z1, u1, v1);
        // the top, turned to the bed's direction
        self.bright = self.mixed(x, y + 1, z);
        self.color(top_c, top_c, top_c);
        let i = self.icon(x, y, z, 1);
        let (iu0, iu1, iv0, iv1) = (i.min_u(), i.max_u(), i.min_v(), i.max_v());
        let (mut a, mut b, mut c, mut d) = (iu0, iu1, iv0, iv0);
        let (mut e, mut f, mut g, mut h) = (iu0, iu1, iv1, iv1);
        match dir {
            0 => {
                b = iu0;
                c = iv1;
                e = iu1;
                h = iv0;
            }
            2 => {
                a = iu1;
                d = iv1;
                f = iu0;
                g = iv0;
            }
            3 => {
                a = iu1;
                d = iv1;
                f = iu0;
                g = iv0;
                b = iu0;
                c = iv1;
                e = iu1;
                h = iv0;
            }
            _ => {}
        }
        let yt = yf + self.renderMaxY;
        self.vertex(x1, yt, z1, e, g);
        self.vertex(x1, yt, z0, a, c);
        self.vertex(x0, yt, z0, b, d);
        self.vertex(x0, yt, z1, f, h);
        // Direction.directionToFacing, rotateOpposite
        const TO_FACING: [i32; 4] = [3, 4, 2, 5];
        const ROT_OPP: [usize; 4] = [2, 3, 0, 1];
        let skip = if head {
            TO_FACING[ROT_OPP[dir as usize]]
        } else {
            TO_FACING[dir as usize]
        };
        let flip_side = match dir {
            0 => 5,
            1 => 3,
            3 => 2,
            _ => 4,
        };
        if skip != 2 && (self.renderAllFaces || self.should_side(x, y, z - 1, 2)) {
            self.bright = if self.renderMinZ > 0.0 {
                own
            } else {
                self.mixed(x, y, z - 1)
            };
            self.color(ns_c, ns_c, ns_c);
            self.flipTexture = flip_side == 2;
            let i = self.icon(x, y, z, 2);
            self.face_z_neg(xf, yf, zf, i);
        }
        if skip != 3 && (self.renderAllFaces || self.should_side(x, y, z + 1, 3)) {
            self.bright = if self.renderMaxZ < 1.0 {
                own
            } else {
                self.mixed(x, y, z + 1)
            };
            self.color(ns_c, ns_c, ns_c);
            self.flipTexture = flip_side == 3;
            let i = self.icon(x, y, z, 3);
            self.face_z_pos(xf, yf, zf, i);
        }
        if skip != 4 && (self.renderAllFaces || self.should_side(x - 1, y, z, 4)) {
            // the game tests renderMinZ here, not renderMinX
            self.bright = if self.renderMinZ > 0.0 {
                own
            } else {
                self.mixed(x - 1, y, z)
            };
            self.color(ew_c, ew_c, ew_c);
            self.flipTexture = flip_side == 4;
            let i = self.icon(x, y, z, 4);
            self.face_x_neg(xf, yf, zf, i);
        }
        if skip != 5 && (self.renderAllFaces || self.should_side(x + 1, y, z, 5)) {
            self.bright = if self.renderMaxZ < 1.0 {
                own
            } else {
                self.mixed(x + 1, y, z)
            };
            self.color(ew_c, ew_c, ew_c);
            self.flipTexture = flip_side == 5;
            let i = self.icon(x, y, z, 5);
            self.face_x_pos(xf, yf, zf, i);
        }
        self.flipTexture = false;
        true
    }
}

/// Render types 2 (torch), 8 (ladder), 9 (rail), 6 (crops) and 15
/// (repeater), ported line by line from `RenderBlocks`.
#[allow(clippy::too_many_arguments)]
impl<'a, 'b> Rb<'a, 'b> {
    /// `renderBlockTorch`
    pub fn render_block_torch(&mut self, x: i32, y: i32, z: i32) -> bool {
        let var5 = self.meta;
        let b = self.mixed(x, y, z);
        self.set_color_brightness(1.0, b);
        let var7 = 0.4f32 as f64;
        let var9 = 0.5 - var7;
        let var11 = 0.2f32 as f64;
        let (x, y, z) = (x as f64, y as f64, z as f64);
        match var5 {
            1 => self.render_torch_at_angle(x - var9, y + var11, z, -var7, 0.0, 0),
            2 => self.render_torch_at_angle(x + var9, y + var11, z, var7, 0.0, 0),
            3 => self.render_torch_at_angle(x, y + var11, z - var9, 0.0, -var7, 0),
            4 => self.render_torch_at_angle(x, y + var11, z + var9, 0.0, var7, 0),
            _ => self.render_torch_at_angle(x, y, z, 0.0, 0.0, 0),
        }
        true
    }

    /// `renderTorchAtAngle`
    pub fn render_torch_at_angle(
        &mut self,
        mut var2: f64,
        var4: f64,
        mut var6: f64,
        var8: f64,
        var10: f64,
        var12: i32,
    ) {
        let var14 = match self.overrideBlockTexture {
            Some(o) => o,
            None => Icon::new(
                self.atlas()
                    .tile(self.id, var12 as u8, 0)
                    .unwrap_or([0.0; 4]),
            ),
        };
        let var15 = var14.min_u();
        let var17 = var14.min_v();
        let var19 = var14.max_u();
        let var21 = var14.max_v();
        let var23 = var14.u(7.0);
        let var25 = var14.v(6.0);
        let var27 = var14.u(9.0);
        let var29 = var14.v(8.0);
        let var31 = var14.u(7.0);
        let var33 = var14.v(13.0);
        let var35 = var14.u(9.0);
        let var37 = var14.v(15.0);
        var2 += 0.5;
        var6 += 0.5;
        let var39 = var2 - 0.5;
        let var41 = var2 + 0.5;
        let var43 = var6 - 0.5;
        let var45 = var6 + 0.5;
        let var47 = 0.0625;
        let var49 = 0.625;
        let tx = var2 + var8 * (1.0 - var49);
        let tz = var6 + var10 * (1.0 - var49);
        self.vertex(tx - var47, var4 + var49, tz - var47, var23, var25);
        self.vertex(tx - var47, var4 + var49, tz + var47, var23, var29);
        self.vertex(tx + var47, var4 + var49, tz + var47, var27, var29);
        self.vertex(tx + var47, var4 + var49, tz - var47, var27, var25);
        self.vertex(
            var2 + var47 + var8,
            var4,
            var6 - var47 + var10,
            var35,
            var33,
        );
        self.vertex(
            var2 + var47 + var8,
            var4,
            var6 + var47 + var10,
            var35,
            var37,
        );
        self.vertex(
            var2 - var47 + var8,
            var4,
            var6 + var47 + var10,
            var31,
            var37,
        );
        self.vertex(
            var2 - var47 + var8,
            var4,
            var6 - var47 + var10,
            var31,
            var33,
        );
        self.vertex(var2 - var47, var4 + 1.0, var43, var15, var17);
        self.vertex(var2 - var47 + var8, var4 + 0.0, var43 + var10, var15, var21);
        self.vertex(var2 - var47 + var8, var4 + 0.0, var45 + var10, var19, var21);
        self.vertex(var2 - var47, var4 + 1.0, var45, var19, var17);
        self.vertex(var2 + var47, var4 + 1.0, var45, var15, var17);
        self.vertex(var2 + var8 + var47, var4 + 0.0, var45 + var10, var15, var21);
        self.vertex(var2 + var8 + var47, var4 + 0.0, var43 + var10, var19, var21);
        self.vertex(var2 + var47, var4 + 1.0, var43, var19, var17);
        self.vertex(var39, var4 + 1.0, var6 + var47, var15, var17);
        self.vertex(var39 + var8, var4 + 0.0, var6 + var47 + var10, var15, var21);
        self.vertex(var41 + var8, var4 + 0.0, var6 + var47 + var10, var19, var21);
        self.vertex(var41, var4 + 1.0, var6 + var47, var19, var17);
        self.vertex(var41, var4 + 1.0, var6 - var47, var15, var17);
        self.vertex(var41 + var8, var4 + 0.0, var6 - var47 + var10, var15, var21);
        self.vertex(var39 + var8, var4 + 0.0, var6 - var47 + var10, var19, var21);
        self.vertex(var39, var4 + 1.0, var6 - var47, var19, var17);
    }

    /// `BlockRedstoneRepeater.isLocked`: a powered repeater beside this one
    /// pointing into it (`getInputSignalFromSides`; only repeaters can
    /// power a repeater's side, and they give 15 or nothing).
    fn repeater_locked(&self, x: i32, y: i32, z: i32, meta: i32) -> bool {
        // BlockRedstoneDiode.isProvidingWeakPower
        let side_power = |nx: i32, ny: i32, nz: i32, side: i32| -> bool {
            if self.block_at(nx, ny, nz) != block::POWERED_REPEATER {
                return false;
            }
            let d = self.meta_at(nx, ny, nz) & 3;
            (d == 0 && side == 3)
                || (d == 1 && side == 4)
                || (d == 2 && side == 2)
                || (d == 3 && side == 5)
        };
        match meta & 3 {
            0 | 2 => side_power(x - 1, y, z, 4) || side_power(x + 1, y, z, 5),
            _ => side_power(x, y, z + 1, 3) || side_power(x, y, z - 1, 2),
        }
    }

    /// `renderBlockRepeater`
    pub fn render_block_repeater(&mut self, x: i32, y: i32, z: i32) -> bool {
        const REPEATER_TORCH_OFFSET: [f64; 4] = [-0.0625, 0.0625, 0.1875, 0.3125];
        // setRenderBoundsFromBlock: BlockRedstoneDiode's bounds
        self.set_render_bounds(0.0, 0.0, 0.0, 1.0, 0.125f32 as f64, 1.0);
        let var5 = self.meta;
        let var6 = var5 & 3;
        let var7 = ((var5 & 12) >> 2) as usize;
        let b = self.mixed(x, y, z);
        self.set_color_brightness(1.0, b);
        let var9 = -0.1875;
        let var11 = self.repeater_locked(x, y, z, var5);
        let mut var12 = 0.0;
        let mut var14 = 0.0;
        let mut var16 = 0.0;
        let mut var18 = 0.0;
        match var6 {
            0 => {
                var18 = -0.3125;
                var14 = REPEATER_TORCH_OFFSET[var7];
            }
            1 => {
                var16 = 0.3125;
                var12 = -REPEATER_TORCH_OFFSET[var7];
            }
            2 => {
                var18 = 0.3125;
                var14 = -REPEATER_TORCH_OFFSET[var7];
            }
            _ => {
                var16 = -0.3125;
                var12 = REPEATER_TORCH_OFFSET[var7];
            }
        }
        let (fx, fy, fz) = (x as f64, y as f64, z as f64);
        if !var11 {
            self.render_torch_at_angle(fx + var12, fy + var9, fz + var14, 0.0, 0.0, 0);
        } else {
            let var20 = Icon::new(self.atlas().tile(block::BEDROCK, 0, 0).unwrap_or([0.0; 4]));
            self.overrideBlockTexture = Some(var20);
            let (mut var21, mut var22, mut var23, mut var24) = (2.0f32, 14.0f32, 7.0f32, 9.0f32);
            if var6 == 1 || var6 == 3 {
                var21 = 7.0;
                var22 = 9.0;
                var23 = 2.0;
                var24 = 14.0;
            }
            self.set_render_bounds(
                (var21 / 16.0 + var12 as f32) as f64,
                0.125,
                (var23 / 16.0 + var14 as f32) as f64,
                (var22 / 16.0 + var12 as f32) as f64,
                0.25,
                (var24 / 16.0 + var14 as f32) as f64,
            );
            let var25 = var20.u(var21 as f64);
            let var27 = var20.v(var23 as f64);
            let var29 = var20.u(var22 as f64);
            let var31 = var20.v(var24 as f64);
            let top = fy + 0.25f32 as f64;
            let (a, c) = ((var21 / 16.0) as f64, (var22 / 16.0) as f64);
            let (e, g) = ((var23 / 16.0) as f64, (var24 / 16.0) as f64);
            self.vertex(fx + a + var12, top, fz + e + var14, var25, var27);
            self.vertex(fx + a + var12, top, fz + g + var14, var25, var31);
            self.vertex(fx + c + var12, top, fz + g + var14, var29, var31);
            self.vertex(fx + c + var12, top, fz + e + var14, var29, var27);
            self.render_standard(x, y, z);
            self.set_render_bounds(0.0, 0.0, 0.0, 1.0, 0.125, 1.0);
            self.overrideBlockTexture = None;
        }
        let b = self.mixed(x, y, z);
        self.set_color_brightness(1.0, b);
        self.render_torch_at_angle(fx + var16, fy + var9, fz + var18, 0.0, 0.0, 0);
        self.render_block_redstone_diode_metadata(x, y, z, var6);
        true
    }

    /// `renderBlockRedstoneDiodeMetadata`
    fn render_block_redstone_diode_metadata(&mut self, x: i32, y: i32, z: i32, var5: i32) {
        self.render_standard(x, y, z);
        let b = self.mixed(x, y, z);
        self.set_color_brightness(1.0, b);
        let var8 = self.side_icon(1);
        let var9 = var8.min_u();
        let var11 = var8.max_u();
        let var13 = var8.min_v();
        let var15 = var8.max_v();
        let (x, y, z) = (x as f64, y as f64, z as f64);
        let var17 = 0.125;
        let mut var19 = x + 1.0;
        let mut var21 = x + 1.0;
        let mut var23 = x + 0.0;
        let mut var25 = x + 0.0;
        let mut var27 = z + 0.0;
        let mut var29 = z + 1.0;
        let mut var31 = z + 1.0;
        let mut var33 = z + 0.0;
        let var35 = y + var17;
        if var5 == 2 {
            var19 = x;
            var21 = x;
            var23 = x + 1.0;
            var25 = x + 1.0;
            var27 = z + 1.0;
            var33 = z + 1.0;
            var29 = z;
            var31 = z;
        } else if var5 == 3 {
            var19 = x;
            var25 = x;
            var21 = x + 1.0;
            var23 = x + 1.0;
            var27 = z;
            var29 = z;
            var31 = z + 1.0;
            var33 = z + 1.0;
        } else if var5 == 1 {
            var19 = x + 1.0;
            var25 = x + 1.0;
            var21 = x;
            var23 = x;
            var27 = z + 1.0;
            var29 = z + 1.0;
            var31 = z;
            var33 = z;
        }
        self.vertex(var25, var35, var33, var9, var13);
        self.vertex(var23, var35, var31, var9, var15);
        self.vertex(var21, var35, var29, var11, var15);
        self.vertex(var19, var35, var27, var11, var13);
    }

    /// `renderBlockMinecartTrack`
    pub fn render_block_minecart_track(&mut self, x: i32, y: i32, z: i32) -> bool {
        let mut var6 = self.meta;
        let var7 = self
            .overrideBlockTexture
            .unwrap_or_else(|| self.side_icon(0));
        // BlockRailBase.isPowered: every rail but the plain one
        if self.id != block::RAIL {
            var6 &= 7;
        }
        let b = self.mixed(x, y, z);
        self.set_color_brightness(1.0, b);
        let var8 = var7.min_u();
        let var10 = var7.min_v();
        let var12 = var7.max_u();
        let var14 = var7.max_v();
        let (x, y, z) = (x as f64, y as f64, z as f64);
        let var16 = 0.0625;
        let mut var18 = x + 1.0;
        let mut var20 = x + 1.0;
        let mut var22 = x + 0.0;
        let mut var24 = x + 0.0;
        let mut var26 = z + 0.0;
        let mut var28 = z + 1.0;
        let mut var30 = z + 1.0;
        let mut var32 = z + 0.0;
        let mut var34 = y + var16;
        let mut var36 = y + var16;
        let mut var38 = y + var16;
        let mut var40 = y + var16;
        if var6 == 1 || var6 == 2 || var6 == 3 || var6 == 7 {
            var18 = x + 1.0;
            var24 = x + 1.0;
            var20 = x;
            var22 = x;
            var26 = z + 1.0;
            var28 = z + 1.0;
            var30 = z;
            var32 = z;
        } else if var6 == 8 {
            var18 = x;
            var20 = x;
            var22 = x + 1.0;
            var24 = x + 1.0;
            var26 = z + 1.0;
            var32 = z + 1.0;
            var28 = z;
            var30 = z;
        } else if var6 == 9 {
            var18 = x;
            var24 = x;
            var20 = x + 1.0;
            var22 = x + 1.0;
            var26 = z;
            var28 = z;
            var30 = z + 1.0;
            var32 = z + 1.0;
        }
        if var6 == 2 || var6 == 4 {
            var34 += 1.0;
            var40 += 1.0;
        } else if var6 == 3 || var6 == 5 {
            var36 += 1.0;
            var38 += 1.0;
        }
        self.vertex(var18, var34, var26, var12, var10);
        self.vertex(var20, var36, var28, var12, var14);
        self.vertex(var22, var38, var30, var8, var14);
        self.vertex(var24, var40, var32, var8, var10);
        self.vertex(var24, var40, var32, var8, var10);
        self.vertex(var22, var38, var30, var8, var14);
        self.vertex(var20, var36, var28, var12, var14);
        self.vertex(var18, var34, var26, var12, var10);
        true
    }

    /// `renderBlockLadder`
    pub fn render_block_ladder(&mut self, x: i32, y: i32, z: i32) -> bool {
        // getBlockIconFromSide(block, 0) = getIcon(0, 0)
        let var6 = self
            .overrideBlockTexture
            .unwrap_or_else(|| Icon::new(self.atlas().tile(self.id, 0, 0).unwrap_or([0.0; 4])));
        let b = self.mixed(x, y, z);
        self.set_color_brightness(1.0, b);
        let var7 = var6.min_u();
        let var9 = var6.min_v();
        let var11 = var6.max_u();
        let var13 = var6.max_v();
        let var15 = self.meta;
        let (x, y, z) = (x as f64, y as f64, z as f64);
        let var16 = 0.0;
        let var18 = 0.05f32 as f64;
        if var15 == 5 {
            self.vertex(x + var18, y + 1.0 + var16, z + 1.0 + var16, var7, var9);
            self.vertex(x + var18, y + 0.0 - var16, z + 1.0 + var16, var7, var13);
            self.vertex(x + var18, y + 0.0 - var16, z + 0.0 - var16, var11, var13);
            self.vertex(x + var18, y + 1.0 + var16, z + 0.0 - var16, var11, var9);
        }
        if var15 == 4 {
            self.vertex(
                x + 1.0 - var18,
                y + 0.0 - var16,
                z + 1.0 + var16,
                var11,
                var13,
            );
            self.vertex(
                x + 1.0 - var18,
                y + 1.0 + var16,
                z + 1.0 + var16,
                var11,
                var9,
            );
            self.vertex(
                x + 1.0 - var18,
                y + 1.0 + var16,
                z + 0.0 - var16,
                var7,
                var9,
            );
            self.vertex(
                x + 1.0 - var18,
                y + 0.0 - var16,
                z + 0.0 - var16,
                var7,
                var13,
            );
        }
        if var15 == 3 {
            self.vertex(x + 1.0 + var16, y + 0.0 - var16, z + var18, var11, var13);
            self.vertex(x + 1.0 + var16, y + 1.0 + var16, z + var18, var11, var9);
            self.vertex(x + 0.0 - var16, y + 1.0 + var16, z + var18, var7, var9);
            self.vertex(x + 0.0 - var16, y + 0.0 - var16, z + var18, var7, var13);
        }
        if var15 == 2 {
            self.vertex(
                x + 1.0 + var16,
                y + 1.0 + var16,
                z + 1.0 - var18,
                var7,
                var9,
            );
            self.vertex(
                x + 1.0 + var16,
                y + 0.0 - var16,
                z + 1.0 - var18,
                var7,
                var13,
            );
            self.vertex(
                x + 0.0 - var16,
                y + 0.0 - var16,
                z + 1.0 - var18,
                var11,
                var13,
            );
            self.vertex(
                x + 0.0 - var16,
                y + 1.0 + var16,
                z + 1.0 - var18,
                var11,
                var9,
            );
        }
        true
    }

    /// `renderBlockCrops`
    pub fn render_block_crops(&mut self, x: i32, y: i32, z: i32) -> bool {
        let b = self.mixed(x, y, z);
        self.set_color_brightness(1.0, b);
        let m = self.meta;
        self.render_block_crops_impl(m, x as f64, y as f64 - 0.0625f32 as f64, z as f64);
        true
    }

    /// `renderBlockCropsImpl`
    pub fn render_block_crops_impl(&mut self, var2: i32, var3: f64, var5: f64, var7: f64) {
        let var10 = self.overrideBlockTexture.unwrap_or_else(|| {
            Icon::new(
                self.atlas()
                    .tile(self.id, var2 as u8, 0)
                    .unwrap_or([0.0; 4]),
            )
        });
        let var11 = var10.min_u();
        let var13 = var10.min_v();
        let var15 = var10.max_u();
        let var17 = var10.max_v();
        let mut var19 = var3 + 0.5 - 0.25;
        let mut var21 = var3 + 0.5 + 0.25;
        let mut var23 = var7 + 0.5 - 0.5;
        let mut var25 = var7 + 0.5 + 0.5;
        self.vertex(var19, var5 + 1.0, var23, var11, var13);
        self.vertex(var19, var5 + 0.0, var23, var11, var17);
        self.vertex(var19, var5 + 0.0, var25, var15, var17);
        self.vertex(var19, var5 + 1.0, var25, var15, var13);
        self.vertex(var19, var5 + 1.0, var25, var11, var13);
        self.vertex(var19, var5 + 0.0, var25, var11, var17);
        self.vertex(var19, var5 + 0.0, var23, var15, var17);
        self.vertex(var19, var5 + 1.0, var23, var15, var13);
        self.vertex(var21, var5 + 1.0, var25, var11, var13);
        self.vertex(var21, var5 + 0.0, var25, var11, var17);
        self.vertex(var21, var5 + 0.0, var23, var15, var17);
        self.vertex(var21, var5 + 1.0, var23, var15, var13);
        self.vertex(var21, var5 + 1.0, var23, var11, var13);
        self.vertex(var21, var5 + 0.0, var23, var11, var17);
        self.vertex(var21, var5 + 0.0, var25, var15, var17);
        self.vertex(var21, var5 + 1.0, var25, var15, var13);
        var19 = var3 + 0.5 - 0.5;
        var21 = var3 + 0.5 + 0.5;
        var23 = var7 + 0.5 - 0.25;
        var25 = var7 + 0.5 + 0.25;
        self.vertex(var19, var5 + 1.0, var23, var11, var13);
        self.vertex(var19, var5 + 0.0, var23, var11, var17);
        self.vertex(var21, var5 + 0.0, var23, var15, var17);
        self.vertex(var21, var5 + 1.0, var23, var15, var13);
        self.vertex(var21, var5 + 1.0, var23, var11, var13);
        self.vertex(var21, var5 + 0.0, var23, var11, var17);
        self.vertex(var19, var5 + 0.0, var23, var15, var17);
        self.vertex(var19, var5 + 1.0, var23, var15, var13);
        self.vertex(var21, var5 + 1.0, var25, var11, var13);
        self.vertex(var21, var5 + 0.0, var25, var11, var17);
        self.vertex(var19, var5 + 0.0, var25, var15, var17);
        self.vertex(var19, var5 + 1.0, var25, var15, var13);
        self.vertex(var19, var5 + 1.0, var25, var11, var13);
        self.vertex(var19, var5 + 0.0, var25, var11, var17);
        self.vertex(var21, var5 + 0.0, var25, var15, var17);
        self.vertex(var21, var5 + 1.0, var25, var15, var13);
    }
}

impl<'a, 'b> Rb<'a, 'b> {
    /// `renderBlockCactus` / `renderBlockCactusImpl` (no anaglyph)
    pub fn render_block_cactus(&mut self, x: i32, y: i32, z: i32) -> bool {
        // RenderBlocks.renderBlockCactus applies `anaglyphEnable` too; the
        // cactus' multiplier is white, so this is the identity.
        let c = anaglyph_color(self.color_multiplier(x, y, z));
        let (var5, var6, var7) = (c[0], c[1], c[2]);
        let (var10, var11, var12, var13) = (0.5f32, 1.0f32, 0.8f32, 0.6f32);
        let var26 = 0.0625f32 as f64;
        let var27 = self.mixed(x, y, z);
        let (fx, fy, fz) = (x as f64, y as f64, z as f64);
        if self.renderAllFaces || self.should_side(x, y - 1, z, 0) {
            self.bright = if self.renderMinY > 0.0 {
                var27
            } else {
                self.mixed(x, y - 1, z)
            };
            self.color(var10 * var5, var10 * var6, var10 * var7);
            let i = self.icon(x, y, z, 0);
            self.face_y_neg(fx, fy, fz, i);
        }
        if self.renderAllFaces || self.should_side(x, y + 1, z, 1) {
            self.bright = if self.renderMaxY < 1.0 {
                var27
            } else {
                self.mixed(x, y + 1, z)
            };
            self.color(var11 * var5, var11 * var6, var11 * var7);
            let i = self.icon(x, y, z, 1);
            self.face_y_pos(fx, fy, fz, i);
        }
        self.bright = var27;
        self.color(var12 * var5, var12 * var6, var12 * var7);
        // Tessellator.addTranslation moves every vertex; vertex() subtracts origin.
        self.origin[2] -= var26;
        let i = self.icon(x, y, z, 2);
        self.face_z_neg(fx, fy, fz, i);
        self.origin[2] += var26;
        self.origin[2] += var26;
        let i = self.icon(x, y, z, 3);
        self.face_z_pos(fx, fy, fz, i);
        self.origin[2] -= var26;
        self.color(var13 * var5, var13 * var6, var13 * var7);
        self.origin[0] -= var26;
        let i = self.icon(x, y, z, 4);
        self.face_x_neg(fx, fy, fz, i);
        self.origin[0] += var26;
        self.origin[0] += var26;
        let i = self.icon(x, y, z, 5);
        self.face_x_pos(fx, fy, fz, i);
        self.origin[0] -= var26;
        true
    }
}

impl<'a, 'b> Rb<'a, 'b> {
    /// `World.doesBlockHaveSolidTopSurface` on the render cache.
    fn solid_top(&self, x: i32, y: i32, z: i32) -> bool {
        let id = self.block_at(x, y, z);
        if block::info(id).normal_cube() {
            return true;
        }
        let m = self.meta_at(x, y, z);
        match id {
            block::STONE_SLAB | block::WOODEN_SLAB => m & 8 == 8,
            block::SNOW_LAYER => m & 7 == 7,
            block::HOPPER => true,
            id if block::is_stairs(id) => m & 4 == 4,
            _ => false,
        }
    }

    /// `renderBlockTripWireSource`: the plank on the wall (a standard block
    /// with the planks texture), the stick and the ring as rotated boxes of
    /// the hook's texture, and, attached, the start of the wire.
    pub fn render_block_tripwire_source(&mut self, x: i32, y: i32, z: i32) -> bool {
        let meta = self.meta_at(x, y, z);
        let dir = meta & 3;
        let attached = meta & 4 == 4;
        let powered = meta & 8 == 8;
        let floating = !self.solid_top(x, y - 1, z);
        let had_override = self.overrideBlockTexture.is_some();
        if !had_override {
            self.overrideBlockTexture =
                Some(Icon::new(self.atlas().tile(block::PLANKS, 0, 0).unwrap_or([0.0; 4])));
        }
        let (a, b, c) = (0.25f32, 0.125f32, 0.125f32);
        let (y0, y1) = ((0.3f32 - a) as f64, (0.3f32 + a) as f64);
        let (b, c) = (b as f64, c as f64);
        match dir {
            2 => self.set_render_bounds(0.5 - b, y0, 1.0 - c, 0.5 + b, y1, 1.0),
            0 => self.set_render_bounds(0.5 - b, y0, 0.0, 0.5 + b, y1, c),
            1 => self.set_render_bounds(1.0 - c, y0, 0.5 - b, 1.0, y1, 0.5 + b),
            _ => self.set_render_bounds(0.0, y0, 0.5 - b, c, y1, 0.5 + b),
        }
        self.render_standard(x, y, z);
        if !had_override {
            self.overrideBlockTexture = None;
        }
        self.bright = self.mixed(x, y, z);
        self.color(1.0, 1.0, 1.0);
        let icon = match self.overrideBlockTexture {
            Some(i) => i,
            None => self.side_icon(0),
        };
        // Vec3.rotateAroundX / rotateAroundY with MathHelper's tables
        let rot_x = |v: &mut [f64; 3], ang: f32| {
            let (c, s) = (crate::util::math::cos(ang) as f64, crate::util::math::sin(ang) as f64);
            let (y, z) = (v[1] * c + v[2] * s, v[2] * c - v[1] * s);
            v[1] = y;
            v[2] = z;
        };
        let rot_y = |v: &mut [f64; 3], ang: f32| {
            let (c, s) = (crate::util::math::cos(ang) as f64, crate::util::math::sin(ang) as f64);
            let (x, z) = (v[0] * c + v[2] * s, v[2] * c - v[0] * s);
            v[0] = x;
            v[2] = z;
        };
        let turn = |v: &mut [f64; 3]| match dir {
            2 => rot_y(v, 0.0),
            0 => rot_y(v, std::f32::consts::PI),
            1 => rot_y(v, std::f32::consts::PI / 2.0),
            _ => rot_y(v, -std::f32::consts::PI / 2.0),
        };
        let corners = |hx: f64, hy: f64, hz: f64| -> [[f64; 3]; 8] {
            [
                [-hx, 0.0, -hz],
                [hx, 0.0, -hz],
                [hx, 0.0, hz],
                [-hx, 0.0, hz],
                [-hx, hy, -hz],
                [hx, hy, -hz],
                [hx, hy, hz],
                [-hx, hy, hz],
            ]
        };
        let place = |v: &mut [f64; 3]| {
            v[0] += x as f64 + 0.5;
            v[1] += y as f64 + 0.3125f32 as f64;
            v[2] += z as f64 + 0.5;
        };
        // the stick
        let mut st = corners(0.046875f32 as f64, 0.3125f32 as f64, 0.046875f32 as f64);
        for v in st.iter_mut() {
            v[2] += 0.0625;
            if powered {
                rot_x(v, std::f32::consts::PI / 6.0);
                v[1] -= 0.4375;
            } else if attached {
                rot_x(v, 0.08726647);
                v[1] -= 0.4375;
            } else {
                rot_x(v, -std::f32::consts::PI * 2.0 / 9.0);
                v[1] -= 0.375;
            }
            rot_x(v, std::f32::consts::PI / 2.0);
            turn(v);
            place(v);
        }
        self.hook_box(&st, &icon, (7.0, 9.0, 9.0, 16.0));
        // the ring
        let mut rg = corners(0.09375f32 as f64, 0.03125f32 as f64, 0.09375f32 as f64);
        for v in rg.iter_mut() {
            v[2] += 0.21875;
            if powered {
                v[1] -= 0.09375;
                v[2] -= 0.1625;
                rot_x(v, 0.0);
            } else if attached {
                v[1] += 0.015625;
                v[2] -= 0.171875;
                rot_x(v, 0.17453294);
            } else {
                rot_x(v, 0.87266463);
            }
            turn(v);
            place(v);
        }
        self.hook_box(&rg, &icon, (5.0, 11.0, 3.0, 9.0));
        if attached {
            let ring_y = rg[0][1];
            let w = 0.03125f32;
            let a0 = (0.5f32 - w / 2.0) as f64;
            let a1 = a0 + w as f64;
            let (u0, v0, u1, v1) = (icon.min_u(), icon.v(2.0), icon.max_u(), icon.v(4.0));
            let h = ((if floating { 3.5f32 } else { 1.5f32 }) / 16.0) as f64;
            self.color(0.75, 0.75, 0.75);
            let (fx, fy, fz) = (x as f64, y as f64, z as f64);
            match dir {
                2 => {
                    self.vertex(fx + a0, fy + h, fz + 0.25, u0, v0);
                    self.vertex(fx + a1, fy + h, fz + 0.25, u0, v1);
                    self.vertex(fx + a1, fy + h, fz, u1, v1);
                    self.vertex(fx + a0, fy + h, fz, u1, v0);
                    self.vertex(fx + a0, ring_y, fz + 0.5, u0, v0);
                    self.vertex(fx + a1, ring_y, fz + 0.5, u0, v1);
                    self.vertex(fx + a1, fy + h, fz + 0.25, u1, v1);
                    self.vertex(fx + a0, fy + h, fz + 0.25, u1, v0);
                }
                0 => {
                    self.vertex(fx + a0, fy + h, fz + 0.75, u0, v0);
                    self.vertex(fx + a1, fy + h, fz + 0.75, u0, v1);
                    self.vertex(fx + a1, ring_y, fz + 0.5, u1, v1);
                    self.vertex(fx + a0, ring_y, fz + 0.5, u1, v0);
                    self.vertex(fx + a0, fy + h, fz + 1.0, u0, v0);
                    self.vertex(fx + a1, fy + h, fz + 1.0, u0, v1);
                    self.vertex(fx + a1, fy + h, fz + 0.75, u1, v1);
                    self.vertex(fx + a0, fy + h, fz + 0.75, u1, v0);
                }
                1 => {
                    self.vertex(fx, fy + h, fz + a1, u0, v1);
                    self.vertex(fx + 0.25, fy + h, fz + a1, u1, v1);
                    self.vertex(fx + 0.25, fy + h, fz + a0, u1, v0);
                    self.vertex(fx, fy + h, fz + a0, u0, v0);
                    self.vertex(fx + 0.25, fy + h, fz + a1, u0, v1);
                    self.vertex(fx + 0.5, ring_y, fz + a1, u1, v1);
                    self.vertex(fx + 0.5, ring_y, fz + a0, u1, v0);
                    self.vertex(fx + 0.25, fy + h, fz + a0, u0, v0);
                }
                _ => {
                    self.vertex(fx + 0.5, ring_y, fz + a1, u0, v1);
                    self.vertex(fx + 0.75, fy + h, fz + a1, u1, v1);
                    self.vertex(fx + 0.75, fy + h, fz + a0, u1, v0);
                    self.vertex(fx + 0.5, ring_y, fz + a0, u0, v0);
                    self.vertex(fx + 0.75, fy + h, fz + a1, u0, v1);
                    self.vertex(fx + 1.0, fy + h, fz + a1, u1, v1);
                    self.vertex(fx + 1.0, fy + h, fz + a0, u1, v0);
                    self.vertex(fx + 0.75, fy + h, fz + a0, u0, v0);
                }
            }
        }
        self.set_render_bounds(0.0, 0.0, 0.0, 1.0, 1.0, 1.0);
        true
    }

    /// The six faces of a rotated box of `renderBlockTripWireSource`: the
    /// first two with V from `v0` to `v0 + 2`, the sides to `v1`.
    fn hook_box(&mut self, c: &[[f64; 3]; 8], icon: &Icon, (u_lo, u_hi, v0, v1): (f64, f64, f64, f64)) {
        let faces = [[0, 1, 2, 3], [7, 6, 5, 4], [1, 0, 4, 5], [2, 1, 5, 6], [3, 2, 6, 7], [0, 3, 7, 4]];
        let (mut a, mut b, mut cc, mut d) = (0.0, 0.0, 0.0, 0.0);
        for (k, f) in faces.iter().enumerate() {
            if k == 0 {
                a = icon.u(u_lo);
                b = icon.v(v0);
                cc = icon.u(u_hi);
                d = icon.v(v0 + 2.0);
            } else if k == 2 {
                a = icon.u(u_lo);
                b = icon.v(v0);
                cc = icon.u(u_hi);
                d = icon.v(v1);
            }
            let p = |i: usize| c[f[i]];
            let (p0, p1, p2, p3) = (p(0), p(1), p(2), p(3));
            self.vertex(p0[0], p0[1], p0[2], a, d);
            self.vertex(p1[0], p1[1], p1[2], cc, d);
            self.vertex(p2[0], p2[1], p2[2], cc, b);
            self.vertex(p3[0], p3[1], p3[2], a, b);
        }
    }

    /// `renderBlockStairs`: the base, then the step boxes of
    /// `isInnerStair` / `setStepShapeForCollisions` with `field_152631_f`
    /// (`shapes::stairs` returns them in that order).
    pub fn render_block_stairs(&mut self, x: i32, y: i32, z: i32, list: &[[f32; 6]]) -> bool {
        self.set_bounds(list[0]);
        self.render_standard(x, y, z);
        self.field_152631_f = true;
        for b in &list[1..] {
            self.set_bounds(*b);
            self.render_standard(x, y, z);
        }
        self.field_152631_f = false;
        true
    }

    /// `renderBlockFence`; `links` is `canConnectFenceTo` for x-1, x+1, z-1, z+1.
    pub fn render_block_fence(&mut self, x: i32, y: i32, z: i32, links: [bool; 4]) -> bool {
        let mut var6 = 0.375f32;
        let mut var7 = 0.625f32;
        let d = |v: f32| v as f64;
        self.set_render_bounds(d(var6), 0.0, d(var6), d(var7), 1.0, d(var7));
        self.render_standard(x, y, z);
        let [var10, var11, var12, var13] = links;
        let mut var8 = var10 || var11;
        let var9 = var12 || var13;
        if !var8 && !var9 {
            var8 = true;
        }
        var6 = 0.4375;
        var7 = 0.5625;
        let mut var14 = 0.75f32;
        let mut var15 = 0.9375f32;
        let var16 = if var10 { 0.0 } else { var6 };
        let var17 = if var11 { 1.0 } else { var7 };
        let var18 = if var12 { 0.0 } else { var6 };
        let var19 = if var13 { 1.0 } else { var7 };
        self.field_152631_f = true;
        for pass in 0..2 {
            if pass == 1 {
                var14 = 0.375;
                var15 = 0.5625;
            }
            if var8 {
                self.set_render_bounds(d(var16), d(var14), d(var6), d(var17), d(var15), d(var7));
                self.render_standard(x, y, z);
            }
            if var9 {
                self.set_render_bounds(d(var6), d(var14), d(var18), d(var7), d(var15), d(var19));
                self.render_standard(x, y, z);
            }
        }
        self.field_152631_f = false;
        true
    }
}

/// `RenderBlocks.renderBlockPane` (render type 18, iron bars) and
/// `renderBlockStainedGlassPane` (41, glass and stained glass panes),
/// converted statement by statement from the Java.
#[allow(unused_mut, unused_variables, unused_parens, clippy::all)]
impl<'a, 'b> Rb<'a, 'b> {
    /// `World.isAirBlock`
    fn is_air(&self, x: i32, y: i32, z: i32) -> bool {
        block::material(self.block_at(x, y, z)) == Material::Air
    }

    /// `BlockPane.getTopSprite` / `BlockStainedGlassPane.getTopSprite`
    fn pane_top(&self) -> Icon {
        let name = block::pane_top_texture(self.id, self.meta as u8);
        Icon::new(self.atlas().named(name))
    }

    /// `renderBlockPane`; `links` is `canPaneConnectToBlock` for z-1, z+1,
    /// x-1, x+1.
    pub fn render_block_pane(&mut self, x: i32, y: i32, z: i32, links: [bool; 4]) -> bool {
        let (var2, var3, var4) = (x, y, z);
        let var5 = 256;
        let b = self.mixed(x, y, z);
        self.bright = b;
        let c = anaglyph_color(self.color_multiplier(x, y, z));
        self.color(c[0], c[1], c[2]);
        let (var63, var64) = match self.overrideBlockTexture {
            Some(o) => (o, o),
            None => (self.side_icon(0), self.pane_top()),
        };
        let var66 = var63.min_u();
        let var15 = var63.u(8.0);
        let var17 = var63.max_u();
        let var19 = var63.min_v();
        let var21 = var63.max_v();
        let var23 = var64.u(7.0);
        let var25 = var64.u(9.0);
        let var27 = var64.min_v();
        let var29 = var64.v(8.0);
        let var31 = var64.max_v();
        let var33 = var2 as f64;
        let var35 = var2 as f64 + 0.5;
        let var37 = (var2 + 1) as f64;
        let var39 = var4 as f64;
        let var41 = var4 as f64 + 0.5;
        let var43 = (var4 + 1) as f64;
        let var45 = var2 as f64 + 0.5 - 0.0625;
        let var47 = var2 as f64 + 0.5 + 0.0625;
        let var49 = var4 as f64 + 0.5 - 0.0625;
        let var51 = var4 as f64 + 0.5 + 0.0625;
        let [var53, var54, var55, var56] = links;
        let var57 = self.should_side(var2, var3 + 1, var4, 1);
        let var58 = self.should_side(var2, var3 - 1, var4, 0);
        let var59 = 0.01;
        let var61 = 0.005;
        if (!var55 || !var56) && (var55 || var56 || var53 || var54) {
            if var55 && !var56 {
                self.vertex(var33, (var3 as f64) + 1.0, var41, var66, var19);
                self.vertex(var33, (var3 as f64) + 0.0, var41, var66, var21);
                self.vertex(var35, (var3 as f64) + 0.0, var41, var15, var21);
                self.vertex(var35, (var3 as f64) + 1.0, var41, var15, var19);
                self.vertex(var35, (var3 as f64) + 1.0, var41, var66, var19);
                self.vertex(var35, (var3 as f64) + 0.0, var41, var66, var21);
                self.vertex(var33, (var3 as f64) + 0.0, var41, var15, var21);
                self.vertex(var33, (var3 as f64) + 1.0, var41, var15, var19);
                if !var54 && !var53 {
                    self.vertex(var35, (var3 as f64) + 1.0, var51, var23, var27);
                    self.vertex(var35, (var3 as f64) + 0.0, var51, var23, var31);
                    self.vertex(var35, (var3 as f64) + 0.0, var49, var25, var31);
                    self.vertex(var35, (var3 as f64) + 1.0, var49, var25, var27);
                    self.vertex(var35, (var3 as f64) + 1.0, var49, var23, var27);
                    self.vertex(var35, (var3 as f64) + 0.0, var49, var23, var31);
                    self.vertex(var35, (var3 as f64) + 0.0, var51, var25, var31);
                    self.vertex(var35, (var3 as f64) + 1.0, var51, var25, var27);
                }
                if var57 || var3 < var5 - 1 && self.is_air(var2 - 1, var3 + 1, var4) {
                    self.vertex(var33, (var3 as f64) + 1.0 + 0.01, var51, var25, var29);
                    self.vertex(var35, (var3 as f64) + 1.0 + 0.01, var51, var25, var31);
                    self.vertex(var35, (var3 as f64) + 1.0 + 0.01, var49, var23, var31);
                    self.vertex(var33, (var3 as f64) + 1.0 + 0.01, var49, var23, var29);
                    self.vertex(var35, (var3 as f64) + 1.0 + 0.01, var51, var25, var29);
                    self.vertex(var33, (var3 as f64) + 1.0 + 0.01, var51, var25, var31);
                    self.vertex(var33, (var3 as f64) + 1.0 + 0.01, var49, var23, var31);
                    self.vertex(var35, (var3 as f64) + 1.0 + 0.01, var49, var23, var29);
                }
                if var58 || var3 > 1 && self.is_air(var2 - 1, var3 - 1, var4) {
                    self.vertex(var33, (var3 as f64) - 0.01, var51, var25, var29);
                    self.vertex(var35, (var3 as f64) - 0.01, var51, var25, var31);
                    self.vertex(var35, (var3 as f64) - 0.01, var49, var23, var31);
                    self.vertex(var33, (var3 as f64) - 0.01, var49, var23, var29);
                    self.vertex(var35, (var3 as f64) - 0.01, var51, var25, var29);
                    self.vertex(var33, (var3 as f64) - 0.01, var51, var25, var31);
                    self.vertex(var33, (var3 as f64) - 0.01, var49, var23, var31);
                    self.vertex(var35, (var3 as f64) - 0.01, var49, var23, var29);
                }
            } else if !var55 && var56 {
                self.vertex(var35, (var3 as f64) + 1.0, var41, var15, var19);
                self.vertex(var35, (var3 as f64) + 0.0, var41, var15, var21);
                self.vertex(var37, (var3 as f64) + 0.0, var41, var17, var21);
                self.vertex(var37, (var3 as f64) + 1.0, var41, var17, var19);
                self.vertex(var37, (var3 as f64) + 1.0, var41, var15, var19);
                self.vertex(var37, (var3 as f64) + 0.0, var41, var15, var21);
                self.vertex(var35, (var3 as f64) + 0.0, var41, var17, var21);
                self.vertex(var35, (var3 as f64) + 1.0, var41, var17, var19);
                if !var54 && !var53 {
                    self.vertex(var35, (var3 as f64) + 1.0, var49, var23, var27);
                    self.vertex(var35, (var3 as f64) + 0.0, var49, var23, var31);
                    self.vertex(var35, (var3 as f64) + 0.0, var51, var25, var31);
                    self.vertex(var35, (var3 as f64) + 1.0, var51, var25, var27);
                    self.vertex(var35, (var3 as f64) + 1.0, var51, var23, var27);
                    self.vertex(var35, (var3 as f64) + 0.0, var51, var23, var31);
                    self.vertex(var35, (var3 as f64) + 0.0, var49, var25, var31);
                    self.vertex(var35, (var3 as f64) + 1.0, var49, var25, var27);
                }
                if var57 || var3 < var5 - 1 && self.is_air(var2 + 1, var3 + 1, var4) {
                    self.vertex(var35, (var3 as f64) + 1.0 + 0.01, var51, var25, var27);
                    self.vertex(var37, (var3 as f64) + 1.0 + 0.01, var51, var25, var29);
                    self.vertex(var37, (var3 as f64) + 1.0 + 0.01, var49, var23, var29);
                    self.vertex(var35, (var3 as f64) + 1.0 + 0.01, var49, var23, var27);
                    self.vertex(var37, (var3 as f64) + 1.0 + 0.01, var51, var25, var27);
                    self.vertex(var35, (var3 as f64) + 1.0 + 0.01, var51, var25, var29);
                    self.vertex(var35, (var3 as f64) + 1.0 + 0.01, var49, var23, var29);
                    self.vertex(var37, (var3 as f64) + 1.0 + 0.01, var49, var23, var27);
                }
                if var58 || var3 > 1 && self.is_air(var2 + 1, var3 - 1, var4) {
                    self.vertex(var35, (var3 as f64) - 0.01, var51, var25, var27);
                    self.vertex(var37, (var3 as f64) - 0.01, var51, var25, var29);
                    self.vertex(var37, (var3 as f64) - 0.01, var49, var23, var29);
                    self.vertex(var35, (var3 as f64) - 0.01, var49, var23, var27);
                    self.vertex(var37, (var3 as f64) - 0.01, var51, var25, var27);
                    self.vertex(var35, (var3 as f64) - 0.01, var51, var25, var29);
                    self.vertex(var35, (var3 as f64) - 0.01, var49, var23, var29);
                    self.vertex(var37, (var3 as f64) - 0.01, var49, var23, var27);
                }
            }
        } else {
            self.vertex(var33, (var3 as f64) + 1.0, var41, var66, var19);
            self.vertex(var33, (var3 as f64) + 0.0, var41, var66, var21);
            self.vertex(var37, (var3 as f64) + 0.0, var41, var17, var21);
            self.vertex(var37, (var3 as f64) + 1.0, var41, var17, var19);
            self.vertex(var37, (var3 as f64) + 1.0, var41, var66, var19);
            self.vertex(var37, (var3 as f64) + 0.0, var41, var66, var21);
            self.vertex(var33, (var3 as f64) + 0.0, var41, var17, var21);
            self.vertex(var33, (var3 as f64) + 1.0, var41, var17, var19);
            if var57 {
                self.vertex(var33, (var3 as f64) + 1.0 + 0.01, var51, var25, var31);
                self.vertex(var37, (var3 as f64) + 1.0 + 0.01, var51, var25, var27);
                self.vertex(var37, (var3 as f64) + 1.0 + 0.01, var49, var23, var27);
                self.vertex(var33, (var3 as f64) + 1.0 + 0.01, var49, var23, var31);
                self.vertex(var37, (var3 as f64) + 1.0 + 0.01, var51, var25, var31);
                self.vertex(var33, (var3 as f64) + 1.0 + 0.01, var51, var25, var27);
                self.vertex(var33, (var3 as f64) + 1.0 + 0.01, var49, var23, var27);
                self.vertex(var37, (var3 as f64) + 1.0 + 0.01, var49, var23, var31);
            } else {
                if var3 < var5 - 1 && self.is_air(var2 - 1, var3 + 1, var4) {
                    self.vertex(var33, (var3 as f64) + 1.0 + 0.01, var51, var25, var29);
                    self.vertex(var35, (var3 as f64) + 1.0 + 0.01, var51, var25, var31);
                    self.vertex(var35, (var3 as f64) + 1.0 + 0.01, var49, var23, var31);
                    self.vertex(var33, (var3 as f64) + 1.0 + 0.01, var49, var23, var29);
                    self.vertex(var35, (var3 as f64) + 1.0 + 0.01, var51, var25, var29);
                    self.vertex(var33, (var3 as f64) + 1.0 + 0.01, var51, var25, var31);
                    self.vertex(var33, (var3 as f64) + 1.0 + 0.01, var49, var23, var31);
                    self.vertex(var35, (var3 as f64) + 1.0 + 0.01, var49, var23, var29);
                }
                if var3 < var5 - 1 && self.is_air(var2 + 1, var3 + 1, var4) {
                    self.vertex(var35, (var3 as f64) + 1.0 + 0.01, var51, var25, var27);
                    self.vertex(var37, (var3 as f64) + 1.0 + 0.01, var51, var25, var29);
                    self.vertex(var37, (var3 as f64) + 1.0 + 0.01, var49, var23, var29);
                    self.vertex(var35, (var3 as f64) + 1.0 + 0.01, var49, var23, var27);
                    self.vertex(var37, (var3 as f64) + 1.0 + 0.01, var51, var25, var27);
                    self.vertex(var35, (var3 as f64) + 1.0 + 0.01, var51, var25, var29);
                    self.vertex(var35, (var3 as f64) + 1.0 + 0.01, var49, var23, var29);
                    self.vertex(var37, (var3 as f64) + 1.0 + 0.01, var49, var23, var27);
                }
            }
            if var58 {
                self.vertex(var33, (var3 as f64) - 0.01, var51, var25, var31);
                self.vertex(var37, (var3 as f64) - 0.01, var51, var25, var27);
                self.vertex(var37, (var3 as f64) - 0.01, var49, var23, var27);
                self.vertex(var33, (var3 as f64) - 0.01, var49, var23, var31);
                self.vertex(var37, (var3 as f64) - 0.01, var51, var25, var31);
                self.vertex(var33, (var3 as f64) - 0.01, var51, var25, var27);
                self.vertex(var33, (var3 as f64) - 0.01, var49, var23, var27);
                self.vertex(var37, (var3 as f64) - 0.01, var49, var23, var31);
            } else {
                if var3 > 1 && self.is_air(var2 - 1, var3 - 1, var4) {
                    self.vertex(var33, (var3 as f64) - 0.01, var51, var25, var29);
                    self.vertex(var35, (var3 as f64) - 0.01, var51, var25, var31);
                    self.vertex(var35, (var3 as f64) - 0.01, var49, var23, var31);
                    self.vertex(var33, (var3 as f64) - 0.01, var49, var23, var29);
                    self.vertex(var35, (var3 as f64) - 0.01, var51, var25, var29);
                    self.vertex(var33, (var3 as f64) - 0.01, var51, var25, var31);
                    self.vertex(var33, (var3 as f64) - 0.01, var49, var23, var31);
                    self.vertex(var35, (var3 as f64) - 0.01, var49, var23, var29);
                }
                if var3 > 1 && self.is_air(var2 + 1, var3 - 1, var4) {
                    self.vertex(var35, (var3 as f64) - 0.01, var51, var25, var27);
                    self.vertex(var37, (var3 as f64) - 0.01, var51, var25, var29);
                    self.vertex(var37, (var3 as f64) - 0.01, var49, var23, var29);
                    self.vertex(var35, (var3 as f64) - 0.01, var49, var23, var27);
                    self.vertex(var37, (var3 as f64) - 0.01, var51, var25, var27);
                    self.vertex(var35, (var3 as f64) - 0.01, var51, var25, var29);
                    self.vertex(var35, (var3 as f64) - 0.01, var49, var23, var29);
                    self.vertex(var37, (var3 as f64) - 0.01, var49, var23, var27);
                }
            }
        }
        if (!var53 || !var54) && (var55 || var56 || var53 || var54) {
            if var53 && !var54 {
                self.vertex(var35, (var3 as f64) + 1.0, var39, var66, var19);
                self.vertex(var35, (var3 as f64) + 0.0, var39, var66, var21);
                self.vertex(var35, (var3 as f64) + 0.0, var41, var15, var21);
                self.vertex(var35, (var3 as f64) + 1.0, var41, var15, var19);
                self.vertex(var35, (var3 as f64) + 1.0, var41, var66, var19);
                self.vertex(var35, (var3 as f64) + 0.0, var41, var66, var21);
                self.vertex(var35, (var3 as f64) + 0.0, var39, var15, var21);
                self.vertex(var35, (var3 as f64) + 1.0, var39, var15, var19);
                if !var56 && !var55 {
                    self.vertex(var45, (var3 as f64) + 1.0, var41, var23, var27);
                    self.vertex(var45, (var3 as f64) + 0.0, var41, var23, var31);
                    self.vertex(var47, (var3 as f64) + 0.0, var41, var25, var31);
                    self.vertex(var47, (var3 as f64) + 1.0, var41, var25, var27);
                    self.vertex(var47, (var3 as f64) + 1.0, var41, var23, var27);
                    self.vertex(var47, (var3 as f64) + 0.0, var41, var23, var31);
                    self.vertex(var45, (var3 as f64) + 0.0, var41, var25, var31);
                    self.vertex(var45, (var3 as f64) + 1.0, var41, var25, var27);
                }
                if var57 || var3 < var5 - 1 && self.is_air(var2, var3 + 1, var4 - 1) {
                    self.vertex(var45, (var3 as f64) + 1.0 + 0.005, var39, var25, var27);
                    self.vertex(var45, (var3 as f64) + 1.0 + 0.005, var41, var25, var29);
                    self.vertex(var47, (var3 as f64) + 1.0 + 0.005, var41, var23, var29);
                    self.vertex(var47, (var3 as f64) + 1.0 + 0.005, var39, var23, var27);
                    self.vertex(var45, (var3 as f64) + 1.0 + 0.005, var41, var25, var27);
                    self.vertex(var45, (var3 as f64) + 1.0 + 0.005, var39, var25, var29);
                    self.vertex(var47, (var3 as f64) + 1.0 + 0.005, var39, var23, var29);
                    self.vertex(var47, (var3 as f64) + 1.0 + 0.005, var41, var23, var27);
                }
                if var58 || var3 > 1 && self.is_air(var2, var3 - 1, var4 - 1) {
                    self.vertex(var45, (var3 as f64) - 0.005, var39, var25, var27);
                    self.vertex(var45, (var3 as f64) - 0.005, var41, var25, var29);
                    self.vertex(var47, (var3 as f64) - 0.005, var41, var23, var29);
                    self.vertex(var47, (var3 as f64) - 0.005, var39, var23, var27);
                    self.vertex(var45, (var3 as f64) - 0.005, var41, var25, var27);
                    self.vertex(var45, (var3 as f64) - 0.005, var39, var25, var29);
                    self.vertex(var47, (var3 as f64) - 0.005, var39, var23, var29);
                    self.vertex(var47, (var3 as f64) - 0.005, var41, var23, var27);
                }
            } else if !var53 && var54 {
                self.vertex(var35, (var3 as f64) + 1.0, var41, var15, var19);
                self.vertex(var35, (var3 as f64) + 0.0, var41, var15, var21);
                self.vertex(var35, (var3 as f64) + 0.0, var43, var17, var21);
                self.vertex(var35, (var3 as f64) + 1.0, var43, var17, var19);
                self.vertex(var35, (var3 as f64) + 1.0, var43, var15, var19);
                self.vertex(var35, (var3 as f64) + 0.0, var43, var15, var21);
                self.vertex(var35, (var3 as f64) + 0.0, var41, var17, var21);
                self.vertex(var35, (var3 as f64) + 1.0, var41, var17, var19);
                if !var56 && !var55 {
                    self.vertex(var47, (var3 as f64) + 1.0, var41, var23, var27);
                    self.vertex(var47, (var3 as f64) + 0.0, var41, var23, var31);
                    self.vertex(var45, (var3 as f64) + 0.0, var41, var25, var31);
                    self.vertex(var45, (var3 as f64) + 1.0, var41, var25, var27);
                    self.vertex(var45, (var3 as f64) + 1.0, var41, var23, var27);
                    self.vertex(var45, (var3 as f64) + 0.0, var41, var23, var31);
                    self.vertex(var47, (var3 as f64) + 0.0, var41, var25, var31);
                    self.vertex(var47, (var3 as f64) + 1.0, var41, var25, var27);
                }
                if var57 || var3 < var5 - 1 && self.is_air(var2, var3 + 1, var4 + 1) {
                    self.vertex(var45, (var3 as f64) + 1.0 + 0.005, var41, var23, var29);
                    self.vertex(var45, (var3 as f64) + 1.0 + 0.005, var43, var23, var31);
                    self.vertex(var47, (var3 as f64) + 1.0 + 0.005, var43, var25, var31);
                    self.vertex(var47, (var3 as f64) + 1.0 + 0.005, var41, var25, var29);
                    self.vertex(var45, (var3 as f64) + 1.0 + 0.005, var43, var23, var29);
                    self.vertex(var45, (var3 as f64) + 1.0 + 0.005, var41, var23, var31);
                    self.vertex(var47, (var3 as f64) + 1.0 + 0.005, var41, var25, var31);
                    self.vertex(var47, (var3 as f64) + 1.0 + 0.005, var43, var25, var29);
                }
                if var58 || var3 > 1 && self.is_air(var2, var3 - 1, var4 + 1) {
                    self.vertex(var45, (var3 as f64) - 0.005, var41, var23, var29);
                    self.vertex(var45, (var3 as f64) - 0.005, var43, var23, var31);
                    self.vertex(var47, (var3 as f64) - 0.005, var43, var25, var31);
                    self.vertex(var47, (var3 as f64) - 0.005, var41, var25, var29);
                    self.vertex(var45, (var3 as f64) - 0.005, var43, var23, var29);
                    self.vertex(var45, (var3 as f64) - 0.005, var41, var23, var31);
                    self.vertex(var47, (var3 as f64) - 0.005, var41, var25, var31);
                    self.vertex(var47, (var3 as f64) - 0.005, var43, var25, var29);
                }
            }
        } else {
            self.vertex(var35, (var3 as f64) + 1.0, var43, var66, var19);
            self.vertex(var35, (var3 as f64) + 0.0, var43, var66, var21);
            self.vertex(var35, (var3 as f64) + 0.0, var39, var17, var21);
            self.vertex(var35, (var3 as f64) + 1.0, var39, var17, var19);
            self.vertex(var35, (var3 as f64) + 1.0, var39, var66, var19);
            self.vertex(var35, (var3 as f64) + 0.0, var39, var66, var21);
            self.vertex(var35, (var3 as f64) + 0.0, var43, var17, var21);
            self.vertex(var35, (var3 as f64) + 1.0, var43, var17, var19);
            if var57 {
                self.vertex(var47, (var3 as f64) + 1.0 + 0.005, var43, var25, var31);
                self.vertex(var47, (var3 as f64) + 1.0 + 0.005, var39, var25, var27);
                self.vertex(var45, (var3 as f64) + 1.0 + 0.005, var39, var23, var27);
                self.vertex(var45, (var3 as f64) + 1.0 + 0.005, var43, var23, var31);
                self.vertex(var47, (var3 as f64) + 1.0 + 0.005, var39, var25, var31);
                self.vertex(var47, (var3 as f64) + 1.0 + 0.005, var43, var25, var27);
                self.vertex(var45, (var3 as f64) + 1.0 + 0.005, var43, var23, var27);
                self.vertex(var45, (var3 as f64) + 1.0 + 0.005, var39, var23, var31);
            } else {
                if var3 < var5 - 1 && self.is_air(var2, var3 + 1, var4 - 1) {
                    self.vertex(var45, (var3 as f64) + 1.0 + 0.005, var39, var25, var27);
                    self.vertex(var45, (var3 as f64) + 1.0 + 0.005, var41, var25, var29);
                    self.vertex(var47, (var3 as f64) + 1.0 + 0.005, var41, var23, var29);
                    self.vertex(var47, (var3 as f64) + 1.0 + 0.005, var39, var23, var27);
                    self.vertex(var45, (var3 as f64) + 1.0 + 0.005, var41, var25, var27);
                    self.vertex(var45, (var3 as f64) + 1.0 + 0.005, var39, var25, var29);
                    self.vertex(var47, (var3 as f64) + 1.0 + 0.005, var39, var23, var29);
                    self.vertex(var47, (var3 as f64) + 1.0 + 0.005, var41, var23, var27);
                }
                if var3 < var5 - 1 && self.is_air(var2, var3 + 1, var4 + 1) {
                    self.vertex(var45, (var3 as f64) + 1.0 + 0.005, var41, var23, var29);
                    self.vertex(var45, (var3 as f64) + 1.0 + 0.005, var43, var23, var31);
                    self.vertex(var47, (var3 as f64) + 1.0 + 0.005, var43, var25, var31);
                    self.vertex(var47, (var3 as f64) + 1.0 + 0.005, var41, var25, var29);
                    self.vertex(var45, (var3 as f64) + 1.0 + 0.005, var43, var23, var29);
                    self.vertex(var45, (var3 as f64) + 1.0 + 0.005, var41, var23, var31);
                    self.vertex(var47, (var3 as f64) + 1.0 + 0.005, var41, var25, var31);
                    self.vertex(var47, (var3 as f64) + 1.0 + 0.005, var43, var25, var29);
                }
            }
            if var58 {
                self.vertex(var47, (var3 as f64) - 0.005, var43, var25, var31);
                self.vertex(var47, (var3 as f64) - 0.005, var39, var25, var27);
                self.vertex(var45, (var3 as f64) - 0.005, var39, var23, var27);
                self.vertex(var45, (var3 as f64) - 0.005, var43, var23, var31);
                self.vertex(var47, (var3 as f64) - 0.005, var39, var25, var31);
                self.vertex(var47, (var3 as f64) - 0.005, var43, var25, var27);
                self.vertex(var45, (var3 as f64) - 0.005, var43, var23, var27);
                self.vertex(var45, (var3 as f64) - 0.005, var39, var23, var31);
            } else {
                if var3 > 1 && self.is_air(var2, var3 - 1, var4 - 1) {
                    self.vertex(var45, (var3 as f64) - 0.005, var39, var25, var27);
                    self.vertex(var45, (var3 as f64) - 0.005, var41, var25, var29);
                    self.vertex(var47, (var3 as f64) - 0.005, var41, var23, var29);
                    self.vertex(var47, (var3 as f64) - 0.005, var39, var23, var27);
                    self.vertex(var45, (var3 as f64) - 0.005, var41, var25, var27);
                    self.vertex(var45, (var3 as f64) - 0.005, var39, var25, var29);
                    self.vertex(var47, (var3 as f64) - 0.005, var39, var23, var29);
                    self.vertex(var47, (var3 as f64) - 0.005, var41, var23, var27);
                }
                if var3 > 1 && self.is_air(var2, var3 - 1, var4 + 1) {
                    self.vertex(var45, (var3 as f64) - 0.005, var41, var23, var29);
                    self.vertex(var45, (var3 as f64) - 0.005, var43, var23, var31);
                    self.vertex(var47, (var3 as f64) - 0.005, var43, var25, var31);
                    self.vertex(var47, (var3 as f64) - 0.005, var41, var25, var29);
                    self.vertex(var45, (var3 as f64) - 0.005, var43, var23, var29);
                    self.vertex(var45, (var3 as f64) - 0.005, var41, var23, var31);
                    self.vertex(var47, (var3 as f64) - 0.005, var41, var25, var31);
                    self.vertex(var47, (var3 as f64) - 0.005, var43, var25, var29);
                }
            }
        }
        true
    }

    /// `renderBlockStainedGlassPane`; `links` as for `render_block_pane`.
    pub fn render_block_stained_glass_pane(
        &mut self,
        x: i32,
        y: i32,
        z: i32,
        links: [bool; 4],
    ) -> bool {
        let (var2, var3, var4) = (x, y, z);
        let var5 = 256;
        let b = self.mixed(x, y, z);
        self.bright = b;
        let c = anaglyph_color(self.color_multiplier(x, y, z));
        self.color(c[0], c[1], c[2]);
        let (var65, var66) = match self.overrideBlockTexture {
            Some(o) => (o, o),
            None => (self.side_icon(0), self.pane_top()),
        };
        let var68 = var65.min_u();
        let var16 = var65.u(7.0);
        let var18 = var65.u(9.0);
        let var20 = var65.max_u();
        let var22 = var65.min_v();
        let var24 = var65.max_v();
        let var26 = var66.u(7.0);
        let var28 = var66.u(9.0);
        let var30 = var66.min_v();
        let var32 = var66.max_v();
        let var34 = var66.v(7.0);
        let var36 = var66.v(9.0);
        let var38 = var2 as f64;
        let var40 = (var2 + 1) as f64;
        let var42 = var4 as f64;
        let var44 = (var4 + 1) as f64;
        let var46 = var2 as f64 + 0.5 - 0.0625;
        let var48 = var2 as f64 + 0.5 + 0.0625;
        let var50 = var4 as f64 + 0.5 - 0.0625;
        let var52 = var4 as f64 + 0.5 + 0.0625;
        let [var54, var55, var56, var57] = links;
        let var58 = 0.001;
        let var60 = 0.999;
        let var62 = 0.001;
        let var64 = !var54 && !var55 && !var56 && !var57;
        if !var56 && !var64 {
            if !var54 && !var55 {
                self.vertex(var46, (var3 as f64) + 0.999, var50, var16, var22);
                self.vertex(var46, (var3 as f64) + 0.001, var50, var16, var24);
                self.vertex(var46, (var3 as f64) + 0.001, var52, var18, var24);
                self.vertex(var46, (var3 as f64) + 0.999, var52, var18, var22);
            }
        } else if var56 && var57 {
            if !var54 {
                self.vertex(var40, (var3 as f64) + 0.999, var50, var20, var22);
                self.vertex(var40, (var3 as f64) + 0.001, var50, var20, var24);
                self.vertex(var38, (var3 as f64) + 0.001, var50, var68, var24);
                self.vertex(var38, (var3 as f64) + 0.999, var50, var68, var22);
            } else {
                self.vertex(var46, (var3 as f64) + 0.999, var50, var16, var22);
                self.vertex(var46, (var3 as f64) + 0.001, var50, var16, var24);
                self.vertex(var38, (var3 as f64) + 0.001, var50, var68, var24);
                self.vertex(var38, (var3 as f64) + 0.999, var50, var68, var22);
                self.vertex(var40, (var3 as f64) + 0.999, var50, var20, var22);
                self.vertex(var40, (var3 as f64) + 0.001, var50, var20, var24);
                self.vertex(var48, (var3 as f64) + 0.001, var50, var18, var24);
                self.vertex(var48, (var3 as f64) + 0.999, var50, var18, var22);
            }
            if !var55 {
                self.vertex(var38, (var3 as f64) + 0.999, var52, var68, var22);
                self.vertex(var38, (var3 as f64) + 0.001, var52, var68, var24);
                self.vertex(var40, (var3 as f64) + 0.001, var52, var20, var24);
                self.vertex(var40, (var3 as f64) + 0.999, var52, var20, var22);
            } else {
                self.vertex(var38, (var3 as f64) + 0.999, var52, var68, var22);
                self.vertex(var38, (var3 as f64) + 0.001, var52, var68, var24);
                self.vertex(var46, (var3 as f64) + 0.001, var52, var16, var24);
                self.vertex(var46, (var3 as f64) + 0.999, var52, var16, var22);
                self.vertex(var48, (var3 as f64) + 0.999, var52, var18, var22);
                self.vertex(var48, (var3 as f64) + 0.001, var52, var18, var24);
                self.vertex(var40, (var3 as f64) + 0.001, var52, var20, var24);
                self.vertex(var40, (var3 as f64) + 0.999, var52, var20, var22);
            }
            self.vertex(var38, (var3 as f64) + 0.999, var52, var28, var30);
            self.vertex(var40, (var3 as f64) + 0.999, var52, var28, var32);
            self.vertex(var40, (var3 as f64) + 0.999, var50, var26, var32);
            self.vertex(var38, (var3 as f64) + 0.999, var50, var26, var30);
            self.vertex(var40, (var3 as f64) + 0.001, var52, var26, var32);
            self.vertex(var38, (var3 as f64) + 0.001, var52, var26, var30);
            self.vertex(var38, (var3 as f64) + 0.001, var50, var28, var30);
            self.vertex(var40, (var3 as f64) + 0.001, var50, var28, var32);
        } else {
            if !var54 && !var64 {
                self.vertex(var48, (var3 as f64) + 0.999, var50, var18, var22);
                self.vertex(var48, (var3 as f64) + 0.001, var50, var18, var24);
                self.vertex(var38, (var3 as f64) + 0.001, var50, var68, var24);
                self.vertex(var38, (var3 as f64) + 0.999, var50, var68, var22);
            } else {
                self.vertex(var46, (var3 as f64) + 0.999, var50, var16, var22);
                self.vertex(var46, (var3 as f64) + 0.001, var50, var16, var24);
                self.vertex(var38, (var3 as f64) + 0.001, var50, var68, var24);
                self.vertex(var38, (var3 as f64) + 0.999, var50, var68, var22);
            }
            if !var55 && !var64 {
                self.vertex(var38, (var3 as f64) + 0.999, var52, var68, var22);
                self.vertex(var38, (var3 as f64) + 0.001, var52, var68, var24);
                self.vertex(var48, (var3 as f64) + 0.001, var52, var18, var24);
                self.vertex(var48, (var3 as f64) + 0.999, var52, var18, var22);
            } else {
                self.vertex(var38, (var3 as f64) + 0.999, var52, var68, var22);
                self.vertex(var38, (var3 as f64) + 0.001, var52, var68, var24);
                self.vertex(var46, (var3 as f64) + 0.001, var52, var16, var24);
                self.vertex(var46, (var3 as f64) + 0.999, var52, var16, var22);
            }
            self.vertex(var38, (var3 as f64) + 0.999, var52, var28, var30);
            self.vertex(var46, (var3 as f64) + 0.999, var52, var28, var34);
            self.vertex(var46, (var3 as f64) + 0.999, var50, var26, var34);
            self.vertex(var38, (var3 as f64) + 0.999, var50, var26, var30);
            self.vertex(var46, (var3 as f64) + 0.001, var52, var26, var34);
            self.vertex(var38, (var3 as f64) + 0.001, var52, var26, var30);
            self.vertex(var38, (var3 as f64) + 0.001, var50, var28, var30);
            self.vertex(var46, (var3 as f64) + 0.001, var50, var28, var34);
        }
        if (var57 || var64) && !var56 {
            if !var55 && !var64 {
                self.vertex(var46, (var3 as f64) + 0.999, var52, var16, var22);
                self.vertex(var46, (var3 as f64) + 0.001, var52, var16, var24);
                self.vertex(var40, (var3 as f64) + 0.001, var52, var20, var24);
                self.vertex(var40, (var3 as f64) + 0.999, var52, var20, var22);
            } else {
                self.vertex(var48, (var3 as f64) + 0.999, var52, var18, var22);
                self.vertex(var48, (var3 as f64) + 0.001, var52, var18, var24);
                self.vertex(var40, (var3 as f64) + 0.001, var52, var20, var24);
                self.vertex(var40, (var3 as f64) + 0.999, var52, var20, var22);
            }
            if !var54 && !var64 {
                self.vertex(var40, (var3 as f64) + 0.999, var50, var20, var22);
                self.vertex(var40, (var3 as f64) + 0.001, var50, var20, var24);
                self.vertex(var46, (var3 as f64) + 0.001, var50, var16, var24);
                self.vertex(var46, (var3 as f64) + 0.999, var50, var16, var22);
            } else {
                self.vertex(var40, (var3 as f64) + 0.999, var50, var20, var22);
                self.vertex(var40, (var3 as f64) + 0.001, var50, var20, var24);
                self.vertex(var48, (var3 as f64) + 0.001, var50, var18, var24);
                self.vertex(var48, (var3 as f64) + 0.999, var50, var18, var22);
            }
            self.vertex(var48, (var3 as f64) + 0.999, var52, var28, var36);
            self.vertex(var40, (var3 as f64) + 0.999, var52, var28, var30);
            self.vertex(var40, (var3 as f64) + 0.999, var50, var26, var30);
            self.vertex(var48, (var3 as f64) + 0.999, var50, var26, var36);
            self.vertex(var40, (var3 as f64) + 0.001, var52, var26, var32);
            self.vertex(var48, (var3 as f64) + 0.001, var52, var26, var36);
            self.vertex(var48, (var3 as f64) + 0.001, var50, var28, var36);
            self.vertex(var40, (var3 as f64) + 0.001, var50, var28, var32);
        } else if !var57 && !var54 && !var55 {
            self.vertex(var48, (var3 as f64) + 0.999, var52, var16, var22);
            self.vertex(var48, (var3 as f64) + 0.001, var52, var16, var24);
            self.vertex(var48, (var3 as f64) + 0.001, var50, var18, var24);
            self.vertex(var48, (var3 as f64) + 0.999, var50, var18, var22);
        }
        if !var54 && !var64 {
            if !var57 && !var56 {
                self.vertex(var48, (var3 as f64) + 0.999, var50, var18, var22);
                self.vertex(var48, (var3 as f64) + 0.001, var50, var18, var24);
                self.vertex(var46, (var3 as f64) + 0.001, var50, var16, var24);
                self.vertex(var46, (var3 as f64) + 0.999, var50, var16, var22);
            }
        } else if var54 && var55 {
            if !var56 {
                self.vertex(var46, (var3 as f64) + 0.999, var42, var68, var22);
                self.vertex(var46, (var3 as f64) + 0.001, var42, var68, var24);
                self.vertex(var46, (var3 as f64) + 0.001, var44, var20, var24);
                self.vertex(var46, (var3 as f64) + 0.999, var44, var20, var22);
            } else {
                self.vertex(var46, (var3 as f64) + 0.999, var42, var68, var22);
                self.vertex(var46, (var3 as f64) + 0.001, var42, var68, var24);
                self.vertex(var46, (var3 as f64) + 0.001, var50, var16, var24);
                self.vertex(var46, (var3 as f64) + 0.999, var50, var16, var22);
                self.vertex(var46, (var3 as f64) + 0.999, var52, var18, var22);
                self.vertex(var46, (var3 as f64) + 0.001, var52, var18, var24);
                self.vertex(var46, (var3 as f64) + 0.001, var44, var20, var24);
                self.vertex(var46, (var3 as f64) + 0.999, var44, var20, var22);
            }
            if !var57 {
                self.vertex(var48, (var3 as f64) + 0.999, var44, var20, var22);
                self.vertex(var48, (var3 as f64) + 0.001, var44, var20, var24);
                self.vertex(var48, (var3 as f64) + 0.001, var42, var68, var24);
                self.vertex(var48, (var3 as f64) + 0.999, var42, var68, var22);
            } else {
                self.vertex(var48, (var3 as f64) + 0.999, var50, var16, var22);
                self.vertex(var48, (var3 as f64) + 0.001, var50, var16, var24);
                self.vertex(var48, (var3 as f64) + 0.001, var42, var68, var24);
                self.vertex(var48, (var3 as f64) + 0.999, var42, var68, var22);
                self.vertex(var48, (var3 as f64) + 0.999, var44, var20, var22);
                self.vertex(var48, (var3 as f64) + 0.001, var44, var20, var24);
                self.vertex(var48, (var3 as f64) + 0.001, var52, var18, var24);
                self.vertex(var48, (var3 as f64) + 0.999, var52, var18, var22);
            }
            self.vertex(var48, (var3 as f64) + 0.999, var42, var28, var30);
            self.vertex(var46, (var3 as f64) + 0.999, var42, var26, var30);
            self.vertex(var46, (var3 as f64) + 0.999, var44, var26, var32);
            self.vertex(var48, (var3 as f64) + 0.999, var44, var28, var32);
            self.vertex(var46, (var3 as f64) + 0.001, var42, var26, var30);
            self.vertex(var48, (var3 as f64) + 0.001, var42, var28, var30);
            self.vertex(var48, (var3 as f64) + 0.001, var44, var28, var32);
            self.vertex(var46, (var3 as f64) + 0.001, var44, var26, var32);
        } else {
            if !var56 && !var64 {
                self.vertex(var46, (var3 as f64) + 0.999, var42, var68, var22);
                self.vertex(var46, (var3 as f64) + 0.001, var42, var68, var24);
                self.vertex(var46, (var3 as f64) + 0.001, var52, var18, var24);
                self.vertex(var46, (var3 as f64) + 0.999, var52, var18, var22);
            } else {
                self.vertex(var46, (var3 as f64) + 0.999, var42, var68, var22);
                self.vertex(var46, (var3 as f64) + 0.001, var42, var68, var24);
                self.vertex(var46, (var3 as f64) + 0.001, var50, var16, var24);
                self.vertex(var46, (var3 as f64) + 0.999, var50, var16, var22);
            }
            if !var57 && !var64 {
                self.vertex(var48, (var3 as f64) + 0.999, var52, var18, var22);
                self.vertex(var48, (var3 as f64) + 0.001, var52, var18, var24);
                self.vertex(var48, (var3 as f64) + 0.001, var42, var68, var24);
                self.vertex(var48, (var3 as f64) + 0.999, var42, var68, var22);
            } else {
                self.vertex(var48, (var3 as f64) + 0.999, var50, var16, var22);
                self.vertex(var48, (var3 as f64) + 0.001, var50, var16, var24);
                self.vertex(var48, (var3 as f64) + 0.001, var42, var68, var24);
                self.vertex(var48, (var3 as f64) + 0.999, var42, var68, var22);
            }
            self.vertex(var48, (var3 as f64) + 0.999, var42, var28, var30);
            self.vertex(var46, (var3 as f64) + 0.999, var42, var26, var30);
            self.vertex(var46, (var3 as f64) + 0.999, var50, var26, var34);
            self.vertex(var48, (var3 as f64) + 0.999, var50, var28, var34);
            self.vertex(var46, (var3 as f64) + 0.001, var42, var26, var30);
            self.vertex(var48, (var3 as f64) + 0.001, var42, var28, var30);
            self.vertex(var48, (var3 as f64) + 0.001, var50, var28, var34);
            self.vertex(var46, (var3 as f64) + 0.001, var50, var26, var34);
        }
        if (var55 || var64) && !var54 {
            if !var56 && !var64 {
                self.vertex(var46, (var3 as f64) + 0.999, var50, var16, var22);
                self.vertex(var46, (var3 as f64) + 0.001, var50, var16, var24);
                self.vertex(var46, (var3 as f64) + 0.001, var44, var20, var24);
                self.vertex(var46, (var3 as f64) + 0.999, var44, var20, var22);
            } else {
                self.vertex(var46, (var3 as f64) + 0.999, var52, var18, var22);
                self.vertex(var46, (var3 as f64) + 0.001, var52, var18, var24);
                self.vertex(var46, (var3 as f64) + 0.001, var44, var20, var24);
                self.vertex(var46, (var3 as f64) + 0.999, var44, var20, var22);
            }
            if !var57 && !var64 {
                self.vertex(var48, (var3 as f64) + 0.999, var44, var20, var22);
                self.vertex(var48, (var3 as f64) + 0.001, var44, var20, var24);
                self.vertex(var48, (var3 as f64) + 0.001, var50, var16, var24);
                self.vertex(var48, (var3 as f64) + 0.999, var50, var16, var22);
            } else {
                self.vertex(var48, (var3 as f64) + 0.999, var44, var20, var22);
                self.vertex(var48, (var3 as f64) + 0.001, var44, var20, var24);
                self.vertex(var48, (var3 as f64) + 0.001, var52, var18, var24);
                self.vertex(var48, (var3 as f64) + 0.999, var52, var18, var22);
            }
            self.vertex(var48, (var3 as f64) + 0.999, var52, var28, var36);
            self.vertex(var46, (var3 as f64) + 0.999, var52, var26, var36);
            self.vertex(var46, (var3 as f64) + 0.999, var44, var26, var32);
            self.vertex(var48, (var3 as f64) + 0.999, var44, var28, var32);
            self.vertex(var46, (var3 as f64) + 0.001, var52, var26, var36);
            self.vertex(var48, (var3 as f64) + 0.001, var52, var28, var36);
            self.vertex(var48, (var3 as f64) + 0.001, var44, var28, var32);
            self.vertex(var46, (var3 as f64) + 0.001, var44, var26, var32);
        } else if !var55 && !var57 && !var56 {
            self.vertex(var46, (var3 as f64) + 0.999, var52, var16, var22);
            self.vertex(var46, (var3 as f64) + 0.001, var52, var16, var24);
            self.vertex(var48, (var3 as f64) + 0.001, var52, var18, var24);
            self.vertex(var48, (var3 as f64) + 0.999, var52, var18, var22);
        }
        self.vertex(var48, (var3 as f64) + 0.999, var50, var28, var34);
        self.vertex(var46, (var3 as f64) + 0.999, var50, var26, var34);
        self.vertex(var46, (var3 as f64) + 0.999, var52, var26, var36);
        self.vertex(var48, (var3 as f64) + 0.999, var52, var28, var36);
        self.vertex(var46, (var3 as f64) + 0.001, var50, var26, var34);
        self.vertex(var48, (var3 as f64) + 0.001, var50, var28, var34);
        self.vertex(var48, (var3 as f64) + 0.001, var52, var28, var36);
        self.vertex(var46, (var3 as f64) + 0.001, var52, var26, var36);
        if var64 {
            self.vertex(var38, (var3 as f64) + 0.999, var50, var16, var22);
            self.vertex(var38, (var3 as f64) + 0.001, var50, var16, var24);
            self.vertex(var38, (var3 as f64) + 0.001, var52, var18, var24);
            self.vertex(var38, (var3 as f64) + 0.999, var52, var18, var22);
            self.vertex(var40, (var3 as f64) + 0.999, var52, var16, var22);
            self.vertex(var40, (var3 as f64) + 0.001, var52, var16, var24);
            self.vertex(var40, (var3 as f64) + 0.001, var50, var18, var24);
            self.vertex(var40, (var3 as f64) + 0.999, var50, var18, var22);
            self.vertex(var48, (var3 as f64) + 0.999, var42, var18, var22);
            self.vertex(var48, (var3 as f64) + 0.001, var42, var18, var24);
            self.vertex(var46, (var3 as f64) + 0.001, var42, var16, var24);
            self.vertex(var46, (var3 as f64) + 0.999, var42, var16, var22);
            self.vertex(var46, (var3 as f64) + 0.999, var44, var16, var22);
            self.vertex(var46, (var3 as f64) + 0.001, var44, var16, var24);
            self.vertex(var48, (var3 as f64) + 0.001, var44, var18, var24);
            self.vertex(var48, (var3 as f64) + 0.999, var44, var18, var22);
        }
        true
    }
}

impl<'a, 'b> Rb<'a, 'b> {
    /// `renderBlockHopper` + `renderBlockHopperMetadata(.., false)`
    pub fn render_block_hopper(&mut self, x: i32, y: i32, z: i32) -> bool {
        let b = self.mixed(x, y, z);
        self.bright = b;
        let c = anaglyph_color(self.color_multiplier(x, y, z));
        self.color(c[0], c[1], c[2]);
        let var8 = self.meta & 7;
        let var9 = 0.625;
        self.set_render_bounds(0.0, var9, 0.0, 1.0, 1.0, 1.0);
        self.render_standard(x, y, z);
        let b = self.mixed(x, y, z);
        self.bright = b;
        let c = anaglyph_color(self.color_multiplier(x, y, z));
        self.color(c[0], c[1], c[2]);
        let var24 = Icon::new(self.atlas().named("hopper_outside"));
        let var25 = Icon::new(self.atlas().named("hopper_inside"));
        let var26 = 0.125f32 as f64;
        let (fx, fy, fz) = (x as f64, y as f64, z as f64);
        self.face_x_pos(fx - 1.0 + var26, fy, fz, var24);
        self.face_x_neg(fx + 1.0 - var26, fy, fz, var24);
        self.face_z_pos(fx, fy, fz - 1.0 + var26, var24);
        self.face_z_neg(fx, fy, fz + 1.0 - var26, var24);
        self.face_y_pos(fx, fy - 1.0 + var9, fz, var25);
        self.overrideBlockTexture = Some(var24);
        let var27 = 0.25;
        let var28 = 0.25;
        let var18 = var9;
        self.set_render_bounds(var27, var28, var27, 1.0 - var27, var18 - 0.002, 1.0 - var27);
        self.render_standard(x, y, z);
        let var20 = 0.375;
        let var22 = 0.25;
        self.overrideBlockTexture = Some(var24);
        if var8 == 0 {
            self.set_render_bounds(var20, 0.0, var20, 1.0 - var20, 0.25, 1.0 - var20);
            self.render_standard(x, y, z);
        }
        if var8 == 2 {
            self.set_render_bounds(var20, var28, 0.0, 1.0 - var20, var28 + var22, var27);
            self.render_standard(x, y, z);
        }
        if var8 == 3 {
            self.set_render_bounds(var20, var28, 1.0 - var27, 1.0 - var20, var28 + var22, 1.0);
            self.render_standard(x, y, z);
        }
        if var8 == 4 {
            self.set_render_bounds(0.0, var28, var20, var27, var28 + var22, 1.0 - var20);
            self.render_standard(x, y, z);
        }
        if var8 == 5 {
            self.set_render_bounds(1.0 - var27, var28, var20, 1.0, var28 + var22, 1.0 - var20);
            self.render_standard(x, y, z);
        }
        self.overrideBlockTexture = None;
        true
    }
}

impl<'a, 'b> Rb<'a, 'b> {
    /// `renderBlockRedstoneComparator`
    pub fn render_block_redstone_comparator(&mut self, x: i32, y: i32, z: i32) -> bool {
        // setRenderBoundsFromBlock: BlockRedstoneDiode's bounds
        self.set_render_bounds(0.0, 0.0, 0.0, 1.0, 0.125f32 as f64, 1.0);
        let b = self.mixed(x, y, z);
        self.set_color_brightness(1.0, b);
        let var6 = self.meta;
        let var7 = var6 & 3;
        let mut var8 = 0.0;
        let mut var10 = -0.1875;
        let mut var12 = 0.0;
        let mut var14 = 0.0;
        let mut var16 = 0.0;
        // isInCompareMode: the front torch is lit
        let var18 = if var6 & 4 == 4 {
            Icon::new(self.atlas().named("redstone_torch_on"))
        } else {
            var10 -= 0.1875;
            Icon::new(self.atlas().named("redstone_torch_off"))
        };
        match var7 {
            0 => {
                var12 = -0.3125;
                var16 = 1.0;
            }
            1 => {
                var8 = 0.3125;
                var14 = -1.0;
            }
            2 => {
                var12 = 0.3125;
                var16 = -1.0;
            }
            _ => {
                var8 = -0.3125;
                var14 = 1.0;
            }
        }
        let (fx, fy, fz) = (x as f64, y as f64, z as f64);
        let ty = fy - 0.1875f32 as f64;
        self.render_torch_at_angle(
            fx + 0.25 * var14 + 0.1875 * var16,
            ty,
            fz + 0.25 * var16 + 0.1875 * var14,
            0.0,
            0.0,
            var6,
        );
        self.render_torch_at_angle(
            fx + 0.25 * var14 + -0.1875 * var16,
            ty,
            fz + 0.25 * var16 + -0.1875 * var14,
            0.0,
            0.0,
            var6,
        );
        self.overrideBlockTexture = Some(var18);
        self.render_torch_at_angle(fx + var8, fy + var10, fz + var12, 0.0, 0.0, var6);
        self.overrideBlockTexture = None;
        self.render_block_redstone_diode_metadata(x, y, z, var7);
        true
    }
}
