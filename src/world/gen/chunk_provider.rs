//! Port of `ChunkProviderGenerate` (terrain shape, surface, caves and ravines)
//! and the parts of `WorldChunkManager` it needs.

use super::caves::{self, Carver};
use super::layer::GenLayer;
use super::noise::{NoiseGeneratorOctaves, NoiseGeneratorPerlin};
use crate::block;
use crate::java::JavaRandom;
use crate::util::math;
use crate::world::biome::{self, Biome, Terrain, TerrainState};
use std::sync::Arc;

/// Raw output of `provideChunk`. Block index is `(x * 16 + z) * 256 + y`.
pub struct ChunkData {
    pub cx: i32,
    pub cz: i32,
    pub blocks: Box<[u8; 65536]>,
    pub meta: Box<[u8; 65536]>,
    /// Biome ids, index `z * 16 + x`.
    pub biomes: [u8; 256],
    /// Sky light (0..15), same indexing as `blocks`.
    pub sky: Box<[u8; 65536]>,
    /// Block light (0..15).
    pub blk: Box<[u8; 65536]>,
}

impl Clone for ChunkData {
    fn clone(&self) -> Self {
        ChunkData {
            cx: self.cx,
            cz: self.cz,
            blocks: self.blocks.clone(),
            meta: self.meta.clone(),
            biomes: self.biomes,
            sky: self.sky.clone(),
            blk: self.blk.clone(),
        }
    }
}

pub struct ChunkProvider {
    pub seed: i64,
    min_limit: NoiseGeneratorOctaves,
    max_limit: NoiseGeneratorOctaves,
    main: NoiseGeneratorOctaves,
    surface: NoiseGeneratorPerlin,
    depth: NoiseGeneratorOctaves,
    parabolic: [f32; 25],
    pub gen_biomes: Arc<GenLayer>,
    pub biome_index: Arc<GenLayer>,
    pub terrain: TerrainState,
    /// `WorldProvider.dimensionId`: 0 overworld, -1 Nether, 1 End.
    pub dim: i32,
    pub hell: Option<Box<super::hell::HellGen>>,
    pub end: Option<Box<super::end::EndGen>>,
    /// `ChunkProviderFlat`'s `FlatGeneratorInfo` (WorldType.FLAT).
    pub flat: Option<Box<FlatInfo>>,
    /// `WorldType.AMPLIFIED`: raised land heights and variation.
    pub amplified: bool,
}

/// Whether the overworld is `WorldType.FLAT`, for the client's sky and fog
/// (`World.getHorizon`, `WorldProvider.getVoidFogYFactor`).
/// Holds `generatorName` and `generatorOptions` of the loaded world.
static GENERATOR: std::sync::Mutex<Option<(String, String)>> = std::sync::Mutex::new(None);

pub fn set_generator(name: &str, options: &str) {
    if let Ok(mut f) = GENERATOR.lock() {
        *f = Some((name.to_string(), options.to_string()));
    }
}

pub fn flat_world() -> bool {
    GENERATOR
        .lock()
        .is_ok_and(|f| f.as_ref().is_some_and(|g| g.0.eq_ignore_ascii_case("flat")))
}

/// The overworld generator of the loaded world (`WorldType.getChunkGenerator`).
pub fn overworld(seed: i64) -> ChunkProvider {
    let g = GENERATOR.lock().ok().and_then(|f| f.clone());
    match g {
        Some((n, o)) if n.eq_ignore_ascii_case("flat") => ChunkProvider::new_flat(seed, &o),
        Some((n, _)) => ChunkProvider::new_typed(seed, &n),
        None => ChunkProvider::new(seed),
    }
}

/// `FlatGeneratorInfo`: the layers bottom up, the biome and the features
/// with their options.
#[derive(Clone, Debug, PartialEq)]
pub struct FlatInfo {
    /// `FlatLayerInfo`s bottom up: count, block id, metadata.
    pub groups: Vec<(i32, u8, u8)>,
    pub biome: i32,
    /// `worldFeatures` in insertion order (a `HashMap` in the game).
    pub features: Vec<(String, Vec<(String, String)>)>,
}

/// `String.hashCode`
fn java_hash(s: &str) -> i32 {
    let mut h: i32 = 0;
    for u in s.encode_utf16() {
        h = h.wrapping_mul(31).wrapping_add(u as i32);
    }
    h
}

/// The iteration order of a Java 8 `HashMap<String, _>` filled in this
/// order: by bucket of the final table, insertion order within one.
pub fn hash_map_order<T>(entries: &[(String, T)]) -> Vec<usize> {
    let mut cap = 16usize;
    while entries.len() > cap * 3 / 4 {
        cap *= 2;
    }
    let mut idx: Vec<usize> = (0..entries.len()).collect();
    let bucket = |k: &str| {
        let h = java_hash(k) as u32;
        ((h ^ (h >> 16)) as usize) & (cap - 1)
    };
    idx.sort_by_key(|&i| (bucket(&entries[i].0), i));
    idx
}

impl FlatInfo {
    /// `getDefaultFlatGenerator`: bedrock, two dirt, grass, plains, village.
    pub fn default_info() -> FlatInfo {
        FlatInfo {
            groups: vec![(1, 7, 0), (2, 3, 0), (1, 2, 0)],
            biome: 1,
            features: vec![("village".into(), Vec::new())],
        }
    }

    /// Block id and metadata of each y from 0 up.
    pub fn layers(&self) -> Vec<(u8, u8)> {
        let mut out = Vec::new();
        for &(n, id, m) in &self.groups {
            for _ in 0..n {
                out.push((id, m));
            }
        }
        out.truncate(256);
        out
    }

    pub fn has(&self, k: &str) -> bool {
        self.features.iter().any(|f| f.0 == k)
    }

    pub fn option(&self, k: &str, o: &str) -> Option<&str> {
        let f = self.features.iter().find(|f| f.0 == k)?;
        f.1.iter().find(|p| p.0 == o).map(|p| p.1.as_str())
    }

    fn put(&mut self, k: &str, opts: Vec<(String, String)>) {
        match self.features.iter_mut().find(|f| f.0 == k) {
            Some(f) => f.1 = opts,
            None => self.features.push((k.to_string(), opts)),
        }
    }

    /// `FlatGeneratorInfo.toString`
    pub fn to_preset(&self) -> String {
        let mut s = String::from("2;");
        for (i, &(n, id, m)) in self.groups.iter().enumerate() {
            if i > 0 {
                s.push(',');
            }
            // FlatLayerInfo.toString
            if n > 1 {
                s.push_str(&format!("{n}x"));
            }
            s.push_str(&id.to_string());
            if m > 0 {
                s.push_str(&format!(":{m}"));
            }
        }
        s.push(';');
        s.push_str(&self.biome.to_string());
        if self.features.is_empty() {
            s.push(';');
            return s;
        }
        s.push(';');
        for (n, i) in hash_map_order(&self.features).into_iter().enumerate() {
            if n > 0 {
                s.push(',');
            }
            let (k, opts) = &self.features[i];
            s.push_str(&k.to_lowercase());
            if !opts.is_empty() {
                s.push('(');
                for (n, j) in hash_map_order(opts).into_iter().enumerate() {
                    if n > 0 {
                        s.push(' ');
                    }
                    s.push_str(&format!("{}={}", opts[j].0, opts[j].1));
                }
                s.push(')');
            }
        }
        s
    }

    /// `createFlatGeneratorFromString`
    pub fn parse(s: &str) -> FlatInfo {
        let parts: Vec<&str> = s.split(';').collect();
        let version = if parts.len() == 1 {
            0
        } else {
            parts[0].trim().parse::<i32>().unwrap_or(0)
        };
        if !(0..=2).contains(&version) {
            return Self::default_info();
        }
        let mut k = if parts.len() == 1 { 0 } else { 1 };
        let Some(groups) = parts.get(k).and_then(|l| Self::parse_groups(l)) else {
            return Self::default_info();
        };
        k += 1;
        if groups.is_empty() {
            return Self::default_info();
        }
        let mut info = FlatInfo {
            groups,
            biome: 1,
            features: Vec::new(),
        };
        if version > 0 && parts.len() > k {
            info.biome = parts[k].trim().parse().unwrap_or(1);
            k += 1;
        }
        if version > 0 && parts.len() > k {
            for f in parts[k].to_lowercase().split(',') {
                let mut it = f.splitn(2, '(');
                let name = it.next().unwrap_or("");
                if name.is_empty() {
                    continue;
                }
                let mut opts: Vec<(String, String)> = Vec::new();
                if let Some(rest) = it.next() {
                    if rest.ends_with(')') && rest.len() > 1 {
                        for o in rest[..rest.len() - 1].split(' ') {
                            let mut kv = o.splitn(2, '=');
                            if let (Some(a), Some(b)) = (kv.next(), kv.next()) {
                                opts.retain(|x| x.0 != a);
                                opts.push((a.to_string(), b.to_string()));
                            }
                        }
                    }
                }
                info.put(name, opts);
            }
        } else {
            info.put("village", Vec::new());
        }
        info
    }

    /// `getLayers` with `parseLayer`
    fn parse_groups(s: &str) -> Option<Vec<(i32, u8, u8)>> {
        if s.is_empty() {
            return None;
        }
        let mut out = Vec::new();
        let mut y = 0;
        // String.split drops trailing empty strings
        let mut pieces: Vec<&str> = s.split(',').collect();
        while pieces.len() > 1 && pieces.last() == Some(&"") {
            pieces.pop();
        }
        for l in pieces {
            let mut count = 1;
            let mut it = l.splitn(2, 'x');
            let first = it.next()?;
            let block = match it.next() {
                Some(b) => {
                    count = first.parse::<i32>().ok()?;
                    if y + count >= 256 {
                        count = 256 - y;
                    }
                    count = count.max(0);
                    b
                }
                None => first,
            };
            let mut bm = block.splitn(2, ':');
            let mut id = bm.next()?.parse::<i32>().ok()?;
            let mut meta = match bm.next() {
                Some(m) => m.parse::<i32>().ok()?,
                None => 0,
            };
            // Block.getBlockById: unknown ids are air
            if !(0..=175).contains(&id) {
                id = 0;
                meta = 0;
            }
            if !(0..=15).contains(&meta) {
                meta = 0;
            }
            out.push((count, id as u8, meta as u8));
            y += count;
        }
        Some(out)
    }
}

pub fn boxed() -> Box<[u8; 65536]> {
    vec![0u8; 65536].into_boxed_slice().try_into().unwrap()
}

/// Key of the Java object whose mutable `topBlock` field a biome id reads/writes.
fn top_keys(b: &Biome) -> (Option<usize>, usize) {
    // Generic `BiomeGenMutated` wrappers delegate `genTerrainBlocks` to the base
    // biome object, so the write lands on the base and their own field is static.
    let generic_mutated = b.color_zy_quirk && b.terrain != Terrain::SavannaMutated;
    if generic_mutated {
        (None, (b.id as usize).wrapping_sub(128) & 255)
    } else {
        (Some(b.id as usize), b.id as usize)
    }
}

impl ChunkProvider {
    pub fn new(seed: i64) -> Self {
        let mut rand = JavaRandom::new(seed);
        let min_limit = NoiseGeneratorOctaves::new(&mut rand, 16);
        let max_limit = NoiseGeneratorOctaves::new(&mut rand, 16);
        let main = NoiseGeneratorOctaves::new(&mut rand, 8);
        let surface = NoiseGeneratorPerlin::new(&mut rand, 4);
        let _noise5 = NoiseGeneratorOctaves::new(&mut rand, 10);
        let depth = NoiseGeneratorOctaves::new(&mut rand, 16);
        let _mob_spawner = NoiseGeneratorOctaves::new(&mut rand, 8);
        let mut parabolic = [0f32; 25];
        for i in -2i32..=2 {
            for j in -2i32..=2 {
                parabolic[(i + 2 + (j + 2) * 5) as usize] =
                    10.0f32 / math::sqrt_float((i * i + j * j) as f32 + 0.2f32);
            }
        }
        let (gen_biomes, biome_index) = GenLayer::build(seed);
        ChunkProvider {
            seed,
            min_limit,
            max_limit,
            main,
            surface,
            depth,
            parabolic,
            gen_biomes,
            biome_index,
            terrain: TerrainState::new(seed),
            dim: 0,
            hell: None,
            end: None,
            flat: None,
            amplified: false,
        }
    }

    /// `ChunkProviderGenerate` of a `WorldType` by its name: "largeBiomes"
    /// (biome size 6) or "amplified"; anything else is the default.
    pub fn new_typed(seed: i64, ty: &str) -> Self {
        let mut p = Self::new(seed);
        if ty.eq_ignore_ascii_case("largeBiomes") {
            let (g, b) = GenLayer::build_sized(seed, 6);
            p.gen_biomes = g;
            p.biome_index = b;
        } else if ty.eq_ignore_ascii_case("amplified") {
            p.amplified = true;
        }
        p
    }

    /// `ChunkProviderFlat` with `WorldChunkManagerHell` of its biome.
    pub fn new_flat(seed: i64, options: &str) -> Self {
        let mut p = Self::new(seed);
        let info = FlatInfo::parse(options);
        p.gen_biomes = GenLayer::fixed(info.biome);
        p.biome_index = p.gen_biomes.clone();
        p.flat = Some(Box::new(info));
        p
    }

    /// The generator of another dimension (`WorldProviderHell` / `WorldProviderEnd`).
    pub fn new_dim(seed: i64, dim: i32) -> Self {
        let mut p = Self::new(seed);
        p.dim = dim;
        match dim {
            -1 => p.hell = Some(Box::new(super::hell::HellGen::new(seed))),
            1 => p.end = Some(Box::new(super::end::EndGen::new(seed))),
            _ => {}
        }
        p
    }

    /// `WorldChunkManager.getBiomeGenAt(x, z)` id.
    pub fn biome_at(&self, x: i32, z: i32) -> i32 {
        match self.dim {
            -1 => return 8,
            1 => return 9,
            _ => {}
        }
        self.biome_index.get_ints(x, z, 1, 1)[0]
    }

    fn height_field(&self, cx: i32, cz: i32, biomes: &[&'static Biome]) -> Vec<f64> {
        let (x, z) = (cx * 4, cz * 4);
        let mut depth = vec![0f64; 25];
        let mut main = vec![0f64; 825];
        let mut lower = vec![0f64; 825];
        let mut upper = vec![0f64; 825];
        self.depth
            .generate_2d(&mut depth, x, z, 5, 5, 200.0, 200.0, 0.5);
        self.main.generate(
            &mut main,
            x,
            0,
            z,
            5,
            33,
            5,
            8.555150000000001,
            4.277575000000001,
            8.555150000000001,
        );
        self.min_limit
            .generate(&mut lower, x, 0, z, 5, 33, 5, 684.412, 684.412, 684.412);
        self.max_limit
            .generate(&mut upper, x, 0, z, 5, 33, 5, 684.412, 684.412, 684.412);
        let mut hm = vec![0f64; 825];
        let mut idx3 = 0usize;
        let mut idx2 = 0usize;
        for i in 0..5usize {
            for j in 0..5usize {
                let mut var18 = 0.0f32;
                let mut var19 = 0.0f32;
                let mut var20 = 0.0f32;
                let centre = biomes[i + 2 + (j + 2) * 10];
                for di in -2i32..=2 {
                    for dj in -2i32..=2 {
                        let b = biomes[(i as i32 + di + 2 + (j as i32 + dj + 2) * 10) as usize];
                        let mut root = b.root_height;
                        let mut variation = b.height_variation;
                        if self.amplified && root > 0.0 {
                            root = 1.0 + root * 2.0;
                            variation = 1.0 + variation * 4.0;
                        }
                        let mut w =
                            self.parabolic[(di + 2 + (dj + 2) * 5) as usize] / (root + 2.0f32);
                        if b.root_height > centre.root_height {
                            w /= 2.0f32;
                        }
                        var18 += variation * w;
                        var19 += root * w;
                        var20 += w;
                    }
                }
                var18 /= var20;
                var19 /= var20;
                var18 = var18 * 0.9f32 + 0.1f32;
                var19 = (var19 * 4.0f32 - 1.0f32) / 8.0f32;
                let mut d = depth[idx2] / 8000.0;
                if d < 0.0 {
                    d = -d * 0.3;
                }
                d = d * 3.0 - 2.0;
                if d < 0.0 {
                    d /= 2.0;
                    if d < -1.0 {
                        d = -1.0;
                    }
                    d /= 1.4;
                    d /= 2.0;
                } else {
                    if d > 1.0 {
                        d = 1.0;
                    }
                    d /= 8.0;
                }
                idx2 += 1;
                let mut base = var19 as f64;
                let var = var18 as f64;
                base += d * 0.2;
                base = base * 8.5 / 8.0;
                let h = 8.5 + base * 4.0;
                for y in 0..33 {
                    let mut off = (y as f64 - h) * 12.0 * 128.0 / 256.0 / var;
                    if off < 0.0 {
                        off *= 4.0;
                    }
                    let lo = lower[idx3] / 512.0;
                    let hi = upper[idx3] / 512.0;
                    let t = (main[idx3] / 10.0 + 1.0) / 2.0;
                    let mut v = math::denormalize_clamp(lo, hi, t) - off;
                    if y > 29 {
                        let t = ((y - 29) as f32 / 3.0f32) as f64;
                        v = v * (1.0 - t) + -10.0 * t;
                    }
                    hm[idx3] = v;
                    idx3 += 1;
                }
            }
        }
        hm
    }

    /// `provideChunk(cx, cz)` (terrain, surface, caves, ravines; no structures).
    pub fn provide_chunk(&self, cx: i32, cz: i32) -> ChunkData {
        if let Some(h) = &self.hell {
            return h.provide(cx, cz);
        }
        if let Some(e) = &self.end {
            return e.provide(cx, cz);
        }
        if let Some(f) = &self.flat {
            let mut blocks = boxed();
            let mut meta = boxed();
            for (y, &(id, m)) in f.layers().iter().enumerate() {
                for c in 0..256 {
                    blocks[c * 256 + y] = id;
                    meta[c * 256 + y] = if id == 0 { 0 } else { m };
                }
            }
            return ChunkData {
                cx,
                cz,
                blocks,
                meta,
                biomes: [biome::get_or_ocean(f.biome).id; 256],
                sky: boxed(),
                blk: boxed(),
            };
        }
        let mut rand = JavaRandom::new(0);
        rand.set_seed(
            (cx as i64)
                .wrapping_mul(341873128712)
                .wrapping_add((cz as i64).wrapping_mul(132897987541)),
        );
        let mut blocks = boxed();
        let mut meta = boxed();

        // func_147424_a
        let gen_ids = self.gen_biomes.get_ints(cx * 4 - 2, cz * 4 - 2, 10, 10);
        let gen_biomes: Vec<&'static Biome> =
            gen_ids.iter().map(|&i| biome::get_or_ocean(i)).collect();
        let hm = self.height_field(cx, cz, &gen_biomes);
        for xi in 0..4usize {
            for zi in 0..4usize {
                let mut i1 = (xi * 5 + zi) * 33;
                let mut i2 = (xi * 5 + zi + 1) * 33;
                let mut i3 = ((xi + 1) * 5 + zi) * 33;
                let mut i4 = ((xi + 1) * 5 + zi + 1) * 33;
                for yi in 0..32usize {
                    let mut d1 = hm[i1 + yi];
                    let mut d2 = hm[i2 + yi];
                    let mut d3 = hm[i3 + yi];
                    let mut d4 = hm[i4 + yi];
                    let s1 = (hm[i1 + yi + 1] - d1) * 0.125;
                    let s2 = (hm[i2 + yi + 1] - d2) * 0.125;
                    let s3 = (hm[i3 + yi + 1] - d3) * 0.125;
                    let s4 = (hm[i4 + yi + 1] - d4) * 0.125;
                    for yy in 0..8usize {
                        let mut a = d1;
                        let mut b = d2;
                        let da = (d3 - d1) * 0.25;
                        let db = (d4 - d2) * 0.25;
                        let y = yi * 8 + yy;
                        for xx in 0..4usize {
                            let base = ((xx + xi * 4) << 12) | ((zi * 4) << 8) | y;
                            let dv = (b - a) * 0.25;
                            let mut v = a - dv;
                            for zz in 0..4usize {
                                v += dv;
                                let idx = base + zz * 256;
                                blocks[idx] = if v > 0.0 {
                                    block::STONE
                                } else if y < 63 {
                                    block::WATER
                                } else {
                                    block::AIR
                                };
                            }
                            a += da;
                            b += db;
                        }
                        d1 += s1;
                        d2 += s2;
                        d3 += s3;
                        d4 += s4;
                    }
                }
                let _ = (&mut i1, &mut i2, &mut i3, &mut i4);
            }
        }

        // replaceBlocksForBiome
        let ids = self.biome_index.get_ints(cx * 16, cz * 16, 16, 16);
        let mut stone_noise = vec![0f64; 256];
        self.surface.get_region(
            &mut stone_noise,
            (cx * 16) as f64,
            (cz * 16) as f64,
            16,
            16,
            0.0625,
            0.0625,
            1.0,
        );
        let mut tops = [0u8; 256];
        for (i, t) in tops.iter_mut().enumerate() {
            *t = biome::get(i as i32).map_or(block::GRASS, |b| b.top_block);
        }
        for a in 0..16i32 {
            for b in 0..16i32 {
                let bi = biome::get_or_ocean(ids[(b + a * 16) as usize]);
                let top = bi.gen_terrain_blocks(
                    &self.terrain,
                    &mut rand,
                    &mut blocks[..],
                    &mut meta[..],
                    cx * 16 + a,
                    cz * 16 + b,
                    stone_noise[(b + a * 16) as usize],
                );
                tops[top_keys(bi).1] = top;
            }
        }

        // Caves / ravines read `getBiomeGenForCoords(x, z).topBlock`.
        let mut col_tops = [0u8; 256];
        for x in 0..16usize {
            for z in 0..16usize {
                let bi = biome::get_or_ocean(ids[x + z * 16]);
                col_tops[x * 16 + z] = match top_keys(bi) {
                    (None, _) => bi.top_block,
                    (Some(k), _) => tops[k],
                };
            }
        }
        {
            let mut c = Carver {
                blocks: &mut blocks[..],
                tops: &col_tops,
                cx,
                cz,
            };
            caves::generate_caves(self.seed, &mut c);
            caves::generate_ravines(self.seed, &mut c);
        }

        // `new Chunk(world, blocks, meta, x, z)` only stores metadata of non-air
        // blocks, so metadata left behind under carved-out cells disappears.
        for i in 0..65536 {
            if blocks[i] == block::AIR {
                meta[i] = 0;
            }
        }

        let mut biomes = [0u8; 256];
        for i in 0..256 {
            // The chunk stores `biomeID` of the object, which for the aliased
            // slot 161 (Redwood Taiga Hills M) is 160.
            biomes[i] = biome::get_or_ocean(ids[i]).id;
        }
        ChunkData {
            cx,
            cz,
            blocks,
            meta,
            biomes,
            sky: boxed(),
            blk: boxed(),
        }
    }

    /// `WorldChunkManager.findBiomePosition` + the search loop of
    /// `WorldServer.createSpawnPosition`. `top_is_grass(x, z)` stands in for
    /// `WorldProvider.canCoordinateBeSpawn`.
    pub fn find_spawn(&self, top_is_grass: &mut dyn FnMut(i32, i32) -> bool) -> (i32, i32) {
        const SPAWN: [i32; 7] = [4, 1, 5, 19, 18, 21, 22];
        let mut rand = JavaRandom::new(self.seed);
        if let Some(f) = &self.flat {
            // WorldChunkManagerHell.findBiomePosition(0, 0, 256, ..)
            let (mut x, mut z) = if SPAWN.contains(&(biome::get_or_ocean(f.biome).id as i32)) {
                let x = -256 + rand.next_int_n(513);
                (x, -256 + rand.next_int_n(513))
            } else {
                (0, 0)
            };
            let mut tries = 0;
            while !top_is_grass(x, z) {
                x += rand.next_int_n(64) - rand.next_int_n(64);
                z += rand.next_int_n(64) - rand.next_int_n(64);
                tries += 1;
                if tries == 1000 {
                    break;
                }
            }
            return (x, z);
        }
        let l = (0 - 256) >> 2;
        let i1 = (0 - 256) >> 2;
        let j1 = (0 + 256) >> 2;
        let k1 = (0 + 256) >> 2;
        let w = j1 - l + 1;
        let h = k1 - i1 + 1;
        let ints = self.gen_biomes.get_ints(l, i1, w, h);
        let mut pos: Option<(i32, i32)> = None;
        let mut count = 0;
        for k in 0..(w * h) {
            let x = (l + k % w) << 2;
            let z = (i1 + k / w) << 2;
            let id = biome::get_or_ocean(ints[k as usize]).id as i32;
            if SPAWN.contains(&id) && (pos.is_none() || rand.next_int_n(count + 1) == 0) {
                pos = Some((x, z));
                count += 1;
            }
        }
        let (mut x, mut z) = pos.unwrap_or((0, 0));
        let mut tries = 0;
        while !top_is_grass(x, z) {
            x += rand.next_int_n(64) - rand.next_int_n(64);
            z += rand.next_int_n(64) - rand.next_int_n(64);
            tries += 1;
            if tries == 1000 {
                break;
            }
        }
        (x, z)
    }
}

#[cfg(test)]
mod flat_tests {
    use super::*;

    /// `FlatGeneratorInfo.createFlatGeneratorFromString` on the presets of
    /// `GuiFlatPresets` and on broken strings.
    #[test]
    fn flat_strings_parse_like_the_game() {
        let d = FlatInfo::parse("");
        assert_eq!(d, FlatInfo::default_info());
        let c = FlatInfo::parse("2;7,2x3,2;1;village");
        assert_eq!(c.layers(), vec![(7, 0), (3, 0), (3, 0), (2, 0)]);
        assert_eq!(c.to_preset(), "2;7,2x3,2;1;village");
        assert_eq!(c.biome, 1);
        assert!(c.has("village"));
        let t = FlatInfo::parse(
            "2;7,230x1,5x3,2;3;stronghold,biome_1,decoration,dungeon,mineshaft",
        );
        assert_eq!(t.layers().len(), 237);
        assert_eq!(t.to_preset(), "2;7,230x1,5x3,2;3;biome_1,stronghold,decoration,mineshaft,dungeon");
        assert_eq!(t.biome, 3);
        assert!(t.has("dungeon") && !t.has("village"));
        let v = FlatInfo::parse("2;7,2x3,2;1;village(size=3 distance=5)");
        assert_eq!(v.option("village", "size"), Some("3"));
        assert_eq!(v.option("village", "distance"), Some("5"));
        // version 0 (no biome or features): plains and a village
        let o = FlatInfo::parse("0;7,3x1:2");
        assert_eq!(o.layers(), vec![(7, 0), (1, 2), (1, 2), (1, 2)]);
        assert!(o.has("village"));
        // unknown block ids become air, bad metadata 0
        assert_eq!(FlatInfo::parse("2;7,999,1:20;1;").layers(), vec![(7, 0), (0, 0), (1, 0)]);
        assert_eq!(FlatInfo::parse("2;7,2x3,2,;1;").groups.len(), 3);
        // over 256 layers are cut, a bad layer gives the default
        assert_eq!(FlatInfo::parse("2;300x1;1;").layers().len(), 256);
        assert_eq!(FlatInfo::parse("2;7;1;").to_preset(), "2;7;1;");
        assert_eq!(FlatInfo::parse("2;7;1;village(size=3 distance=5)").to_preset(), "2;7;1;village(size=3 distance=5)");
        assert_eq!(FlatInfo::parse("2;ax1;1;"), FlatInfo::default_info());
        assert_eq!(FlatInfo::parse("5;7;1;"), FlatInfo::default_info());
    }

    #[test]
    fn a_flat_chunk_is_its_layers() {
        let p = ChunkProvider::new_flat(1, "");
        let c = p.provide_chunk(3, -2);
        for col in [0usize, 77, 255] {
            assert_eq!(&c.blocks[col * 256..col * 256 + 5], &[7, 3, 3, 2, 0]);
        }
        assert!(c.biomes.iter().all(|&b| b == 1));
        assert_eq!(p.biome_at(1000, -5000), 1);
    }
}
