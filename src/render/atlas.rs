//! Block texture atlas built at runtime from the game jar (`TextureMap` equivalent).

use crate::block;
use std::collections::HashMap;
use std::io::Read;

pub const ATLAS_SIZE: u32 = 2048;
/// Atlas width in 16px cells.
const GRID: usize = (ATLAS_SIZE / 16) as usize;
pub const MIP_LEVELS: u32 = 5;
/// Maps that can be shown at once (in the hand and in item frames).
pub const MAP_SLOTS: usize = 8;
pub const UI_SIZE: u32 = 2048;

/// Where the Unicode glyph cache starts in the GUI sheet: a 64 by 64 grid
/// of 16-pixel cells.
pub const GLYPH_X: u32 = 1024;
pub const GLYPH_Y: u32 = 1024;

/// GUI textures beyond the original sheet: path under `textures/` and the
/// pixel position in the sheet.
pub const GUI_TEXTURES: [(&str, u32, u32); 27] = [
    ("gui/title/minecraft.png", 1024, 0),
    ("gui/title/background/panorama_0.png", 1280, 0),
    ("gui/title/background/panorama_1.png", 1536, 0),
    ("gui/title/background/panorama_2.png", 1792, 0),
    ("gui/title/background/panorama_3.png", 1024, 256),
    ("gui/title/background/panorama_4.png", 1280, 256),
    ("gui/title/background/panorama_5.png", 1536, 256),
    ("gui/container/creative_inventory/tabs.png", 1792, 256),
    ("gui/container/creative_inventory/tab_items.png", 1024, 512),
    (
        "gui/container/creative_inventory/tab_inventory.png",
        1280,
        512,
    ),
    (
        "gui/container/creative_inventory/tab_item_search.png",
        1536,
        512,
    ),
    ("gui/container/dispenser.png", 1792, 512),
    ("gui/container/enchanting_table.png", 1024, 768),
    ("gui/container/anvil.png", 1280, 768),
    ("gui/container/beacon.png", 1536, 768),
    ("gui/container/hopper.png", 1792, 768),
    ("gui/container/horse.png", 0, 1024),
    ("gui/container/villager.png", 256, 1024),
    ("gui/book.png", 512, 1024),
    ("gui/achievement/achievement_background.png", 768, 1024),
    ("gui/container/stats_icons.png", 0, 1280),
    ("gui/resource_packs.png", 256, 1280),
    ("gui/demo_background.png", 512, 1280),
    ("gui/stream_indicator.png", 768, 1280),
    ("gui/container/generic_54.png", 0, 1536),
    ("gui/presets/isles.png", 256, 1536),
    ("font/ascii_sga.png", 512, 1536),
];

/// The sheet position of a GUI texture by its path under `textures/`.
pub fn gui_pos(path: &str) -> (f32, f32) {
    GUI_TEXTURES
        .iter()
        .find(|t| t.0 == path)
        .map_or((0.0, 0.0), |t| (t.1 as f32, t.2 as f32))
}

/// `FontRenderer`'s Unicode pages, cached glyph by glyph in the sheet.
pub struct GlyphCache {
    /// `glyph_sizes.bin`
    pub sizes: Vec<u8>,
    /// char to its cell in the cache grid
    slots: HashMap<u32, u16>,
    pages: HashMap<u32, Option<Image>>,
    /// The cache region's pixels (1024 by 1024 RGBA).
    pub pixels: Vec<u8>,
    /// Cells changed since the renderer last uploaded the region.
    pub dirty: bool,
    jar: Option<std::path::PathBuf>,
    /// `unicodeFlag`
    pub unicode: bool,
}

impl GlyphCache {
    pub fn set_jar(&mut self, p: std::path::PathBuf) {
        self.jar = Some(p);
    }

    /// The sheet pixel position of `c`'s 16x16 cell, loading its page.
    pub fn cell(&mut self, c: u32) -> Option<(f32, f32)> {
        if let Some(&s) = self.slots.get(&c) {
            return Some(slot_pos(s));
        }
        let n = self.slots.len();
        if n >= 64 * 64 {
            return None;
        }
        let page = c / 256;
        if !self.pages.contains_key(&page) {
            let img = self.jar.as_ref().and_then(|j| {
                let f = std::fs::File::open(j).ok()?;
                let mut z = zip::ZipArchive::new(f).ok()?;
                read_png(
                    &mut z,
                    &format!("assets/minecraft/textures/font/unicode_page_{page:02x}.png"),
                )
                .ok()
            });
            self.pages.insert(page, img);
        }
        let img = self.pages.get(&page)?.as_ref()?;
        let slot = n as u16;
        let (sx, sy) = ((c % 16) * img.w / 16, ((c & 255) / 16) * img.h / 16);
        let cell = img.w / 16;
        let (dx, dy) = ((slot as u32 % 64) * 16, (slot as u32 / 64) * 16);
        for y in 0..cell.min(16) {
            for x in 0..cell.min(16) {
                let s = (((sy + y) * img.w + sx + x) * 4) as usize;
                let d = (((dy + y) * 1024 + dx + x) * 4) as usize;
                // The glyph pages are textures too (`copyToBuffer`).
                let mut p = [
                    img.rgba[s],
                    img.rgba[s + 1],
                    img.rgba[s + 2],
                    img.rgba[s + 3],
                ];
                anaglyph_tex(&mut p);
                self.pixels[d..d + 4].copy_from_slice(&p);
            }
        }
        self.slots.insert(c, slot);
        self.dirty = true;
        Some(slot_pos(slot))
    }
}

fn slot_pos(s: u16) -> (f32, f32) {
    (
        (GLYPH_X + (s as u32 % 64) * 16) as f32,
        (GLYPH_Y + (s as u32 / 64) * 16) as f32,
    )
}

pub struct Atlas {
    /// RGBA8 pixels per mip level.
    pub mips: Vec<Vec<u8>>,
    /// `[u0, v0, u1, v1]` per tile.
    pub rects: Vec<[f32; 4]>,
    /// Block texture name -> tile (`TextureMap.registerIcon`).
    pub names: HashMap<&'static str, u16>,
    /// Tile for `(id, meta, face)`: index `(id * 16 + meta) * 6 + face`; `u16::MAX` if none.
    pub face_tile: Vec<u16>,
    pub grass_overlay: u16,
    pub grass_side_snowed: u16,
    pub sunflower_front: u16,
    pub sunflower_back: u16,
    pub water_flow: u16,
    pub lava_flow: u16,
    pub sun: u16,
    /// `textures/environment/end_sky.png` and `textures/entity/end_portal.png`
    /// (`RenderEndPortal`).
    pub end_sky: u16,
    pub end_portal: u16,
    /// `ItemPotion` icons: the liquid overlay and the splash bottle.
    pub potion_overlay: u16,
    pub potion_splash: u16,
    pub moon: [u16; 8],
    /// `colormap/grass.png` as 256x256 RGB.
    pub grass_map: Vec<u32>,
    /// `colormap/foliage.png`
    pub foliage_map: Vec<u32>,
    /// GUI sheet, 512x512 RGBA: `gui/widgets.png` at (0, 0), `gui/icons.png`
    /// at (256, 0), `font/ascii.png` at (0, 256).
    pub ui: Vec<u8>,
    /// `FontRenderer.charWidth` for the ASCII sheet.
    pub char_width: [u8; 256],
    /// `standardGalacticFontRenderer`'s widths (`font/ascii_sga.png`).
    pub sga_width: [u8; 256],
    /// The Unicode font (`glyphWidth` and the glyph cells).
    pub glyphs: std::sync::Mutex<GlyphCache>,
    /// Animated tiles (`.png.mcmeta`).
    pub anims: Vec<Anim>,
    /// `TextureCompass` and `TextureClock`: the item tiles whose frame is
    /// chosen from the world, not played in order.
    pub compass: Dial,
    pub clock: Dial,
    /// `destroy_stage_0` .. `destroy_stage_9`.
    pub destroy: [u16; 10],
    /// Item sprites by `(id, meta)`.
    pub items: HashMap<(u16, i32), u16>,
    /// Entity textures (path under `textures/entity/`): tile and cell size.
    pub mobs: HashMap<&'static str, (u16, u32)>,
    /// `entity/steve.png` (64x32) in the top half of a 64x64 tile.
    pub skin: u16,
    /// Blank 128 x 128 tiles the maps' `DynamicTexture`s are drawn into:
    /// rect and top-left pixel.
    pub map_slots: Vec<([f32; 4], (u32, u32))>,
    /// `environment/clouds.png` as a 256x256 opacity mask.
    pub clouds: Vec<bool>,
}

/// One animated sprite (`TextureAtlasSprite` with animation metadata).
pub struct Anim {
    /// Top-left pixel of the tile in the atlas.
    pub x: u32,
    pub y: u32,
    pub size: u32,
    /// Ticks each frame is shown.
    pub frametime: u32,
    /// Frame indices in playback order.
    pub order: Vec<usize>,
    /// Mip chain of every frame.
    pub frames: Vec<Vec<Vec<u8>>>,
}

/// A sprite whose frame follows an angle (`TextureCompass`, `TextureClock`).
pub struct Dial {
    pub x: u32,
    pub y: u32,
    /// Mip chain of every frame (`framesTextureData`).
    pub frames: Vec<Vec<Vec<u8>>>,
    /// Every frame as a tile of its own, for a dial drawn at an angle of
    /// its own (`RenderItemFrame`'s compass).
    pub tiles: Vec<[f32; 4]>,
}

/// Mip chain for one tile, as it is stored in the atlas.
pub fn mip_chain(mut px: Vec<u8>, size: u32) -> Vec<Vec<u8>> {
    // generateMipmapData walks `data.length` (the number of levels),
    // not the pixels: only the first few decide transparency
    let transparent = px.chunks(4).take(MIP_LEVELS as usize).any(|p| p[3] == 0);
    let mut out = Vec::new();
    let mut s = size;
    for level in 0..MIP_LEVELS {
        // Generated from the raw pixels, then converted as `uploadTextureMipmap`
        // converts each level it uploads.
        let mut lev = px.clone();
        anaglyph_tex(&mut lev);
        out.push(lev);
        if s > 1 && level + 1 < MIP_LEVELS {
            px = downsample(&px, s, transparent);
            s /= 2;
        }
    }
    out
}

/// Reads `frametime` and `frames` from an `.mcmeta` animation section.
fn parse_mcmeta(text: &str) -> (u32, Option<Vec<usize>>) {
    let number_after = |key: &str| -> Option<u32> {
        let i = text.find(key)? + key.len();
        let rest =
            text[i..].trim_start_matches(|c: char| c == ':' || c == '"' || c.is_whitespace());
        let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
        digits.parse().ok()
    };
    let frametime = number_after("\"frametime\"").unwrap_or(1).max(1);
    let frames = text.find("\"frames\"").and_then(|i| {
        let open = text[i..].find('[')? + i + 1;
        let close = text[open..].find(']')? + open;
        let list: Vec<usize> = text[open..close]
            .split(',')
            .filter_map(|s| s.trim().parse().ok())
            .collect();
        if list.is_empty() {
            None
        } else {
            Some(list)
        }
    });
    (frametime, frames)
}

pub struct Image {
    pub w: u32,
    pub h: u32,
    pub rgba: Vec<u8>,
}

pub type Jar = zip::ZipArchive<std::fs::File>;

/// `TextureUtil.copyToBuffer`: with `GameSettings.anaglyph` on, every texture
/// upload converts its pixels first (`TextureUtil.updateAnaglyph`, lines
/// 262-301). Vanilla only does it while uploading, so the flag is read when
/// the atlas is built (at startup) and toggling the option later leaves the
/// already-uploaded textures alone, as in the game.
static ANAGLYPH: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn set_anaglyph(on: bool) {
    ANAGLYPH.store(on, std::sync::atomic::Ordering::Relaxed);
}

pub fn anaglyph() -> bool {
    ANAGLYPH.load(std::sync::atomic::Ordering::Relaxed)
}

/// `TextureUtil.updateAnaglyph`, one level of a texture at a time: called
/// where the level is handed to the GPU (the atlas mips, the animated frames,
/// the GUI sheet), as `TextureUtil.copyToBuffer` does it per upload.
pub fn anaglyph_tex(px: &mut [u8]) {
    if !anaglyph() {
        return;
    }
    for p in px.chunks_mut(4) {
        let (r, g, b) = (p[0] as u32, p[1] as u32, p[2] as u32);
        p[0] = ((r * 30 + g * 59 + b * 11) / 100) as u8;
        p[1] = ((r * 30 + g * 70) / 100) as u8;
        p[2] = ((r * 30 + b * 70) / 100) as u8;
    }
}

pub fn read_png(jar: &mut Jar, path: &str) -> Result<Image, String> {
    let mut data = Vec::new();
    jar.by_name(path)
        .map_err(|e| format!("{path}: {e}"))?
        .read_to_end(&mut data)
        .map_err(|e| format!("{path}: {e}"))?;
    let mut dec = png::Decoder::new(std::io::Cursor::new(data));
    dec.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = dec.read_info().map_err(|e| format!("{path}: {e}"))?;
    let mut buf = vec![0u8; reader.output_buffer_size()];
    let info = reader
        .next_frame(&mut buf)
        .map_err(|e| format!("{path}: {e}"))?;
    let n = (info.width * info.height) as usize;
    let mut rgba = Vec::with_capacity(n * 4);
    match info.color_type {
        png::ColorType::Rgba => rgba.extend_from_slice(&buf[..n * 4]),
        png::ColorType::Rgb => {
            for p in buf[..n * 3].chunks(3) {
                rgba.extend_from_slice(&[p[0], p[1], p[2], 255]);
            }
        }
        png::ColorType::Grayscale => {
            for &g in &buf[..n] {
                rgba.extend_from_slice(&[g, g, g, 255]);
            }
        }
        png::ColorType::GrayscaleAlpha => {
            for p in buf[..n * 2].chunks(2) {
                rgba.extend_from_slice(&[p[0], p[0], p[0], p[1]]);
            }
        }
        png::ColorType::Indexed => return Err(format!("{path}: unexpected indexed output")),
    }
    Ok(Image {
        w: info.width,
        h: info.height,
        rgba,
    })
}

fn crop(img: &Image, x: u32, y: u32, s: u32) -> Vec<u8> {
    let mut out = Vec::with_capacity((s * s * 4) as usize);
    for r in 0..s {
        let o = (((y + r) * img.w + x) * 4) as usize;
        out.extend_from_slice(&img.rgba[o..o + (s * 4) as usize]);
    }
    out
}

/// One mip reduction step, following `TextureUtil.generateMipmapData`.
fn downsample(src: &[u8], s: u32, transparent: bool) -> Vec<u8> {
    let d = s / 2;
    let mut out = vec![0u8; (d * d * 4) as usize];
    for y in 0..d {
        for x in 0..d {
            let px = |dx: u32, dy: u32| {
                let o = (((y * 2 + dy) * s + x * 2 + dx) * 4) as usize;
                [src[o], src[o + 1], src[o + 2], src[o + 3]]
            };
            let p = [px(0, 0), px(1, 0), px(0, 1), px(1, 1)];
            let o = ((y * d + x) * 4) as usize;
            let g = |v: u8| (v as f32 / 255.0).powf(2.2);
            let ug = |v: f32| (v.powf(1.0 / 2.2) * 255.0) as u8;
            if !transparent {
                for c in 0..4 {
                    let s: f32 = p.iter().map(|q| g(q[c])).sum();
                    out[o + c] = ug(s / 4.0);
                }
            } else {
                let mut acc = [0f32; 4];
                let mut cnt = 0f32;
                for q in &p {
                    if q[3] != 0 {
                        for c in 0..4 {
                            acc[c] += g(q[c]);
                        }
                        cnt += 1.0;
                    }
                }
                let mut a = ug(acc[3] / 4.0);
                if a < 96 {
                    a = 0;
                }
                // blendColors: the opaque ones summed, then over all four
                let _ = cnt;
                for c in 0..3 {
                    out[o + c] = ug(acc[c] / 4.0);
                }
                out[o + 3] = a;
            }
        }
    }
    out
}

struct Builder {
    mips: Vec<Vec<u8>>,
    rects: Vec<[f32; 4]>,
    used: Vec<bool>,
    /// Top-left pixel of each tile.
    origins: Vec<(u32, u32)>,
}

impl Builder {
    /// Places a square tile of `cells` x `cells` 16px cells.
    fn add(&mut self, mut px: Vec<u8>, size: u32) -> u16 {
        let cells = (size / 16) as usize;
        let mut pos = None;
        'search: for cy in (0..GRID).step_by(cells) {
            for cx in (0..GRID).step_by(cells) {
                let free =
                    (0..cells).all(|a| (0..cells).all(|b| !self.used[(cy + a) * GRID + cx + b]));
                if free {
                    pos = Some((cx, cy));
                    break 'search;
                }
            }
        }
        let (cx, cy) = pos.expect("texture atlas full");
        for a in 0..cells {
            for b in 0..cells {
                self.used[(cy + a) * GRID + cx + b] = true;
            }
        }
        // generateMipmapData walks `data.length` (the number of levels),
        // not the pixels: only the first few decide transparency
        let transparent = px.chunks(4).take(MIP_LEVELS as usize).any(|p| p[3] == 0);
        let mut s = size;
        for level in 0..MIP_LEVELS {
            let aw = ATLAS_SIZE >> level;
            let ox = (cx as u32 * 16) >> level;
            let oy = (cy as u32 * 16) >> level;
            for r in 0..s {
                let d = (((oy + r) * aw + ox) * 4) as usize;
                let sidx = (r * s * 4) as usize;
                // `uploadTextureMipmap` converts each level as it uploads it,
                // after `generateMipmapData` made it from the raw pixels.
                let mut lev = px[sidx..sidx + (s * 4) as usize].to_vec();
                anaglyph_tex(&mut lev);
                self.mips[level as usize][d..d + (s * 4) as usize].copy_from_slice(&lev);
            }
            if s > 1 && level + 1 < MIP_LEVELS {
                px = downsample(&px, s, transparent);
                s /= 2;
            }
        }
        let a = ATLAS_SIZE as f32;
        let (x0, y0) = (cx as f32 * 16.0, cy as f32 * 16.0);
        self.rects.push([
            x0 / a,
            y0 / a,
            (x0 + size as f32) / a,
            (y0 + size as f32) / a,
        ]);
        self.origins.push((cx as u32 * 16, cy as u32 * 16));
        (self.rects.len() - 1) as u16
    }
}

fn color_map(jar: &mut Jar, path: &str) -> Result<Vec<u32>, String> {
    let img = read_png(jar, path)?;
    Ok(img
        .rgba
        .chunks(4)
        .map(|p| (p[0] as u32) << 16 | (p[1] as u32) << 8 | p[2] as u32)
        .collect())
}

impl Atlas {
    pub fn load(jar: &mut Jar) -> Result<Atlas, String> {
        let mut b = Builder {
            mips: (0..MIP_LEVELS)
                .map(|l| vec![0u8; ((ATLAS_SIZE >> l) * (ATLAS_SIZE >> l) * 4) as usize])
                .collect(),
            rects: Vec::new(),
            used: vec![false; GRID * GRID],
            origins: Vec::new(),
        };
        let block_tex = |jar: &mut Jar, name: &str, size: u32| -> Result<Vec<u8>, String> {
            let img = read_png(jar, &format!("assets/minecraft/textures/blocks/{name}.png"))?;
            if img.w < size || img.h < size {
                return Err(format!("{name}: unexpected size {}x{}", img.w, img.h));
            }
            // Animated strips: frame 0.
            Ok(crop(&img, 0, 0, size))
        };
        // 32px tiles first so they align to 2x2 cells.
        let water_flow = {
            let p = block_tex(jar, "water_flow", 32)?;
            b.add(p, 32)
        };
        let lava_flow = {
            let p = block_tex(jar, "lava_flow", 32)?;
            b.add(p, 32)
        };
        let sun = {
            let img = read_png(jar, "assets/minecraft/textures/environment/sun.png")?;
            b.add(crop(&img, 0, 0, 32), 32)
        };
        let whole = |b: &mut Builder, jar: &mut Jar, path: &str| -> Result<u16, String> {
            let img = read_png(jar, path)?;
            let size = img.w.min(img.h);
            Ok(b.add(crop(&img, 0, 0, size), size))
        };
        let end_portal = whole(
            &mut b,
            jar,
            "assets/minecraft/textures/entity/end_portal.png",
        )?;
        let end_sky = whole(
            &mut b,
            jar,
            "assets/minecraft/textures/environment/end_sky.png",
        )?;
        let mut moon = [0u16; 8];
        {
            let img = read_png(jar, "assets/minecraft/textures/environment/moon_phases.png")?;
            for (i, m) in moon.iter_mut().enumerate() {
                *m = b.add(crop(&img, (i as u32 % 4) * 32, (i as u32 / 4) * 32, 32), 32);
            }
        }
        let mut names: HashMap<&'static str, u16> = HashMap::new();
        let mut face_tile = vec![u16::MAX; 256 * 16 * 6];
        for id in 0..=255u8 {
            for meta in 0..16u8 {
                for face in 0..6usize {
                    if let Some(name) = block::texture_name(id, meta, face) {
                        let t = match names.get(name) {
                            Some(&t) => t,
                            None => {
                                let p = block_tex(jar, name, 16)?;
                                let t = b.add(p, 16);
                                names.insert(name, t);
                                t
                            }
                        };
                        face_tile[(id as usize * 16 + meta as usize) * 6 + face] = t;
                    }
                }
            }
        }
        // RenderItem.RES_ITEM_GLINT
        let t = whole(
            &mut b,
            jar,
            "assets/minecraft/textures/misc/enchanted_item_glint.png",
        )?;
        names.insert("item_glint", t);
        let grass_overlay = {
            let p = block_tex(jar, "grass_side_overlay", 16)?;
            b.add(p, 16)
        };
        let mut extra = |jar: &mut Jar, name: &str| -> Result<u16, String> {
            let p = block_tex(jar, name, 16)?;
            Ok(b.add(p, 16))
        };
        let grass_side_snowed = extra(jar, "grass_side_snowed")?;
        // BlockLeaves' second icon set, used with fast graphics
        for n in [
            "leaves_oak_opaque",
            "leaves_spruce_opaque",
            "leaves_birch_opaque",
            "leaves_jungle_opaque",
            "leaves_acacia_opaque",
            "leaves_big_oak_opaque",
        ] {
            let t = extra(jar, n)?;
            names.insert(n, t);
        }
        // BlockPane.getTopSprite / BlockStainedGlassPane.getTopSprite
        for meta in 0..16u8 {
            for id in [
                block::GLASS_PANE,
                block::STAINED_GLASS_PANE,
                block::IRON_BARS,
            ] {
                let n = block::pane_top_texture(id, meta);
                if !names.contains_key(n) {
                    let t = extra(jar, n)?;
                    names.insert(n, t);
                }
            }
        }
        // BlockHopper.hopperInsideIcon
        let t = extra(jar, "hopper_inside")?;
        names.insert("hopper_inside", t);
        // RenderItemFrame.backgroundSprite
        let t = extra(jar, "itemframe_background")?;
        names.insert("itemframe_background", t);
        // BlockBrewingStand.iconBrewingStandBase
        let t = extra(jar, "brewing_stand_base")?;
        names.insert("brewing_stand_base", t);
        // BlockStem.getStemIcon
        for n in ["pumpkin_stem_connected", "melon_stem_connected"] {
            let t = extra(jar, n)?;
            names.insert(n, t);
        }
        let sunflower_front = extra(jar, "double_plant_sunflower_front")?;
        let sunflower_back = extra(jar, "double_plant_sunflower_back")?;
        let mut destroy = [0u16; 10];
        for (i, d) in destroy.iter_mut().enumerate() {
            let p = block_tex(jar, &format!("destroy_stage_{i}"), 16)?;
            *d = b.add(p, 16);
        }
        let mut items = HashMap::new();
        for (id, meta) in crate::item::all_items() {
            if let Some(name) = crate::item::item_texture(id, meta) {
                let img = read_png(jar, &format!("assets/minecraft/textures/items/{name}.png"))?;
                items.insert((id, meta), b.add(crop(&img, 0, 0, 16), 16));
            }
        }
        // TextureMap.registerIcons: compass and clock are their own sprite
        // classes, every 16-pixel frame of the strip kept
        let mut dial = |name: &str, id: u16| -> Result<Dial, String> {
            let img = read_png(jar, &format!("assets/minecraft/textures/items/{name}.png"))?;
            let count = (img.h / img.w.max(1)).max(1);
            let size = img.w.min(16);
            let frames = (0..count)
                .map(|i| mip_chain(crop(&img, 0, i * img.w, size), size))
                .collect();
            let tiles = (0..count)
                .map(|i| {
                    let t = b.add(crop(&img, 0, i * img.w, size), size);
                    b.rects[t as usize]
                })
                .collect();
            let (x, y) = b.origins[items[&(id, 0)] as usize];
            Ok(Dial { x, y, frames, tiles })
        };
        let compass = dial("compass", 345)?;
        let clock = dial("clock", 347)?;
        // a white tile: what drawing with GL_TEXTURE_2D disabled samples
        names.insert("white", b.add(vec![255u8; 16 * 16 * 4], 16));
        // the default font for text drawn in the world (signs)
        {
            let img = read_png(jar, "assets/minecraft/textures/font/ascii.png")?;
            let t = b.add(crop(&img, 0, 0, 128), 128);
            names.insert("font_ascii", t);
        }
        // ItemArmor.getBackgroundIcon: the empty armour slot outlines
        for name in [
            "empty_armor_slot_helmet",
            "empty_armor_slot_chestplate",
            "empty_armor_slot_leggings",
            "empty_armor_slot_boots",
            // the second render passes of ItemArmor (leather) and ItemMonsterPlacer
            "leather_helmet_overlay",
            "leather_chestplate_overlay",
            "leather_leggings_overlay",
            "leather_boots_overlay",
            "spawn_egg_overlay",
            // BlockHopper.getItemIconName
            "hopper",
        ] {
            let img = read_png(jar, &format!("assets/minecraft/textures/items/{name}.png"))?;
            let t = b.add(crop(&img, 0, 0, 16), 16);
            names.insert(name, t);
        }
        let potion_overlay = {
            let img = read_png(jar, "assets/minecraft/textures/items/potion_overlay.png")?;
            b.add(crop(&img, 0, 0, 16), 16)
        };
        let potion_splash = {
            let img = read_png(
                jar,
                "assets/minecraft/textures/items/potion_bottle_splash.png",
            )?;
            b.add(crop(&img, 0, 0, 16), 16)
        };
        let skin = {
            let img = read_png(jar, "assets/minecraft/textures/entity/steve.png")?;
            let mut px = vec![0u8; 64 * 64 * 4];
            for y in 0..img.h.min(64) {
                let s = (y * img.w * 4) as usize;
                let n = (img.w.min(64) * 4) as usize;
                px[(y * 64 * 4) as usize..(y * 64 * 4) as usize + n]
                    .copy_from_slice(&img.rgba[s..s + n]);
            }
            b.add(px, 64)
        };
        let mut mobs = HashMap::new();
        for name in crate::render::model::TEXTURES
            .into_iter()
            .chain(crate::render::model2::TEXTURES)
            .chain(crate::render::model2::TEXTURES2)
            .chain(crate::render::model3::TEXTURES)
            .chain(crate::render::vehicles::TEXTURES)
            .chain(crate::render::chest::TEXTURES)
            .chain(crate::render::sign::TEXTURES)
            .chain(crate::render::hanging::TEXTURES)
            .chain([crate::render::model::BOOK_TEXTURE])
            .chain(crate::render::model::ARMOR_TEXTURES)
            .chain(["../misc/pumpkinblur", "../misc/vignette", "../misc/shadow"])
            .chain(["../map/map_background", "../map/map_icons"])
        {
            let path = match name.strip_prefix("../") {
                Some(rest) => format!("assets/minecraft/textures/{rest}.png"),
                None => format!("assets/minecraft/textures/entity/{name}.png"),
            };
            let img = read_png(jar, &path)?;
            let cell = img.w.max(img.h).next_power_of_two();
            let mut px = vec![0u8; (cell * cell * 4) as usize];
            for y in 0..img.h {
                let s = (y * img.w * 4) as usize;
                let n = (img.w * 4) as usize;
                let d = (y * cell * 4) as usize;
                px[d..d + n].copy_from_slice(&img.rgba[s..s + n]);
            }
            mobs.insert(name, (b.add(px, cell), cell));
        }
        // Animated sprites: every frame of the strip, in metadata order.
        let mut anims = Vec::new();
        for (name, tile, size) in [
            ("water_still", names["water_still"], 16u32),
            ("lava_still", names["lava_still"], 16),
            ("water_flow", water_flow, 32),
            ("lava_flow", lava_flow, 32),
            ("portal", names["portal"], 16),
            ("fire_layer_0", names["fire_layer_0"], 16),
            ("fire_layer_1", names["fire_layer_1"], 16),
        ] {
            let img = read_png(jar, &format!("assets/minecraft/textures/blocks/{name}.png"))?;
            let count = (img.h / size).max(1) as usize;
            let mut meta = String::new();
            if let Ok(mut f) = jar.by_name(&format!(
                "assets/minecraft/textures/blocks/{name}.png.mcmeta"
            )) {
                let _ = f.read_to_string(&mut meta);
            }
            let (frametime, order) = parse_mcmeta(&meta);
            let order: Vec<usize> = order
                .unwrap_or_else(|| (0..count).collect())
                .into_iter()
                .filter(|&i| i < count)
                .collect();
            let frames = (0..count)
                .map(|i| mip_chain(crop(&img, 0, i as u32 * size, size), size))
                .collect();
            let (x, y) = b.origins[tile as usize];
            anims.push(Anim {
                x,
                y,
                size,
                frametime,
                order,
                frames,
            });
        }
        let clouds = {
            let img = read_png(jar, "assets/minecraft/textures/environment/clouds.png")?;
            if img.w != 256 || img.h != 256 {
                return Err(format!("clouds.png: unexpected size {}x{}", img.w, img.h));
            }
            img.rgba.chunks(4).map(|p| p[3] > 25).collect()
        };
        // GUI sheet and font metrics (FontRenderer.readFontTexture).
        let mut ui = vec![0u8; UI_SIZE as usize * UI_SIZE as usize * 4];
        let mut blit = |img: &Image, ox: u32, oy: u32| {
            for y in 0..img.h.min(UI_SIZE - oy) {
                let s = (y * img.w * 4) as usize;
                let d = (((oy + y) * UI_SIZE + ox) * 4) as usize;
                let n = (img.w.min(UI_SIZE - ox) * 4) as usize;
                // The GUI sheet is uploaded once, so `copyToBuffer` converts
                // it here, level by level in vanilla's case.
                let mut row = img.rgba[s..s + n].to_vec();
                anaglyph_tex(&mut row);
                ui[d..d + n].copy_from_slice(&row);
            }
        };
        blit(
            &read_png(jar, "assets/minecraft/textures/gui/widgets.png")?,
            0,
            0,
        );
        blit(
            &read_png(jar, "assets/minecraft/textures/gui/icons.png")?,
            256,
            0,
        );
        let font = read_png(jar, "assets/minecraft/textures/font/ascii.png")?;
        blit(&font, 0, 256);
        for (path, x, y) in [
            ("gui/container/inventory.png", 256, 256),
            ("gui/container/crafting_table.png", 512, 0),
            ("gui/container/furnace.png", 512, 256),
            ("gui/container/generic_54.png", 768, 0),
            ("gui/options_background.png", 768, 256),
            ("entity/steve.png", 768, 512),
            ("gui/container/brewing_stand.png", 256, 512),
        ] {
            blit(
                &read_png(jar, &format!("assets/minecraft/textures/{path}"))?,
                x,
                y,
            );
        }
        for (path, x, y) in GUI_TEXTURES {
            if let Ok(img) = read_png(jar, &format!("assets/minecraft/textures/{path}")) {
                blit(&img, x, y);
            }
        }
        let mut sizes = vec![0u8; 65536];
        if let Ok(mut f) = jar.by_name("assets/minecraft/font/glyph_sizes.bin") {
            use std::io::Read;
            let _ = f.read_exact(&mut sizes);
        }
        let glyphs = std::sync::Mutex::new(GlyphCache {
            sizes,
            slots: HashMap::new(),
            pages: HashMap::new(),
            pixels: vec![0u8; 1024 * 1024 * 4],
            dirty: false,
            jar: None,
            unicode: false,
        });
        let char_width = font_widths(&font);
        let sga_width = read_png(jar, "assets/minecraft/textures/font/ascii_sga.png")
            .map_or([0u8; 256], |i| font_widths(&i));
        let map_slots = (0..MAP_SLOTS)
            .map(|_| {
                let t = b.add(vec![0u8; 128 * 128 * 4], 128);
                (b.rects[t as usize], b.origins[t as usize])
            })
            .collect();
        Ok(Atlas {
            skin,
            map_slots,
            destroy,
            items,
            mobs,
            ui,
            char_width,
            sga_width,
            glyphs,
            anims,
            compass,
            clock,
            clouds,
            mips: b.mips,
            rects: b.rects,
            face_tile,
            names,
            grass_overlay,
            grass_side_snowed,
            sunflower_front,
            sunflower_back,
            water_flow,
            lava_flow,
            sun,
            end_sky,
            end_portal,
            potion_overlay,
            potion_splash,
            moon,
            grass_map: color_map(jar, "assets/minecraft/textures/colormap/grass.png")?,
            foliage_map: color_map(jar, "assets/minecraft/textures/colormap/foliage.png")?,
        })
    }

    /// `steve.png` in the block atlas.
    pub fn skin_tex(&self) -> crate::render::model::Tex {
        crate::render::model::Tex {
            rect: self.rects[self.skin as usize],
            size: 64.0,
        }
    }

    pub fn mob_tex(&self, name: &str) -> Option<crate::render::model::Tex> {
        let &(t, cell) = self.mobs.get(name)?;
        Some(crate::render::model::Tex {
            rect: self.rects[t as usize],
            size: cell as f32,
        })
    }

    /// `Item.requiresMultipleRenderPasses` items: each pass's icon
    /// (`getIconFromDamageForRenderPass`) with its colour
    /// (`getColorFromItemStack`). Single-pass items give one entry.
    /// `getColorFromItemStack` per pass for a whole stack: dyed leather
    /// takes its `display.color`.
    pub fn stack_passes(&self, s: &crate::item::Stack) -> Vec<([f32; 4], [f32; 3])> {
        let mut v = self.item_passes(s.id, s.meta);
        if (298..=301).contains(&s.id) {
            if let (Some(c), Some(first)) = (s.dye_color(), v.first_mut()) {
                first.1 = [
                    (c >> 16 & 255) as f32 / 255.0,
                    (c >> 8 & 255) as f32 / 255.0,
                    (c & 255) as f32 / 255.0,
                ];
            }
        }
        v
    }

    pub fn item_passes(&self, id: u16, meta: i32) -> Vec<([f32; 4], [f32; 3])> {
        let rgb = |c: i32| {
            [
                (c >> 16 & 255) as f32 / 255.0,
                (c >> 8 & 255) as f32 / 255.0,
                (c & 255) as f32 / 255.0,
            ]
        };
        if id == 373 {
            // ItemPotion: pass 0 the liquid in its colour, pass 1 the bottle
            let bottle = if crate::item_use::is_splash(meta) {
                self.rects[self.potion_splash as usize]
            } else {
                self.items
                    .get(&(373, 0))
                    .map_or([0.0; 4], |&t| self.rects[t as usize])
            };
            return vec![
                (
                    self.rects[self.potion_overlay as usize],
                    rgb(crate::potion::liquid_color(meta)),
                ),
                (bottle, [1.0; 3]),
            ];
        }
        let base = |id: u16| {
            self.items
                .get(&(id, 0))
                .map_or([0.0; 4], |&t| self.rects[t as usize])
        };
        if (298..=301).contains(&id) {
            // ItemArmor.getColorFromItemStack: leather's colour, then the overlay
            let o = ["helmet", "chestplate", "leggings", "boots"][(id - 298) as usize];
            return vec![
                (base(id), rgb(10511680)),
                (self.named(&format!("leather_{o}_overlay")), [1.0; 3]),
            ];
        }
        if id == 383 {
            // ItemMonsterPlacer.getColorFromItemStack
            let e = crate::item_data::EGGS.iter().find(|e| e.0 == meta);
            let (a, b) = e.map_or((16777215, 16777215), |e| (e.2, e.3));
            return vec![
                (base(383), rgb(a)),
                (self.named("spawn_egg_overlay"), rgb(b)),
            ];
        }
        let m = if crate::item::tool(id).is_some() {
            0
        } else {
            meta
        };
        match self
            .items
            .get(&(id, m))
            .or_else(|| self.items.get(&(id, 0)))
        {
            Some(&t) => vec![(self.rects[t as usize], [1.0; 3])],
            None => Vec::new(),
        }
    }

    /// A block texture by name.
    pub fn named(&self, name: &str) -> [f32; 4] {
        self.names
            .get(name)
            .map_or([0.0; 4], |&t| self.rects[t as usize])
    }

    #[inline]
    pub fn tile(&self, id: u8, meta: u8, face: usize) -> Option<[f32; 4]> {
        let t = self.face_tile[(id as usize * 16 + (meta & 15) as usize) * 6 + face];
        if t == u16::MAX {
            None
        } else {
            Some(self.rects[t as usize])
        }
    }
}

/// `FontRenderer.readFontTexture`: each glyph's width from its last
/// non-transparent column.
fn font_widths(font: &Image) -> [u8; 256] {
    let mut out = [0u8; 256];
    let cell = font.w / 16;
    for (k, w) in out.iter_mut().enumerate() {
        let (cx, cy) = (k as u32 % 16, k as u32 / 16);
        let mut used = cell as i32 - 1;
        while used >= 0 {
            let x = cx * cell + used as u32;
            let empty = (0..cell)
                .all(|y| font.rgba[(((cy * cell + y) * font.w + x) * 4 + 3) as usize] == 0);
            if !empty {
                break;
            }
            used -= 1;
        }
        used += 1;
        // readFontTexture: (int)(0.5 + ++var12 * (8.0F / cell)) + 1
        *w = ((0.5 + (used as f32 * (8.0f32 / cell as f32)) as f64) as i32 + 1) as u8;
    }
    out
}
