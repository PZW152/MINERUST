//! Vulkan backend (ash). Shaders are written in WGSL and compiled to SPIR-V at
//! startup with naga, so the build needs no external shader compiler.

use super::atlas::{Atlas, ATLAS_SIZE, MIP_LEVELS};
use super::mesher::{ChunkMesh, SectionMesh, Vertex};
use super::Mat4;
use ash::vk;
use std::collections::HashMap;
use std::ffi::CStr;

const SHADER: &str = r#"
struct Globals {
    view_proj: mat4x4<f32>,
    sky_rot: mat4x4<f32>,
    hand_proj: mat4x4<f32>,
    cam_right: vec4<f32>,
    cam_up: vec4<f32>,
    cam_fwd: vec4<f32>,
    fog_color: vec4<f32>,
    sky_color: vec4<f32>,
    fog_params: vec4<f32>,
    sun_dir: vec4<f32>,
    sky_params: vec4<f32>,
    sun_rect: vec4<f32>,
    moon_rect: vec4<f32>,
    void_color: vec4<f32>,
    lightmap: array<vec4<f32>, 256>,
    portal_layers: array<vec4<f32>, 16>,
    portal_cam: vec4<f32>,
    portal_obj: vec4<f32>,
    end_sky_rect: vec4<f32>,
    end_portal_rect: vec4<f32>,
}
struct Push {
    offset: vec4<f32>,
    color: vec4<f32>,
}
@group(0) @binding(0) var<uniform> g: Globals;
@group(0) @binding(1) var tex: texture_2d<f32>;
@group(0) @binding(2) var samp: sampler;
@group(0) @binding(3) var ui_tex: texture_2d<f32>;
@group(0) @binding(4) var samp_linear: sampler;
var<push_constant> pc: Push;

struct TerrainOut {
    @builtin(position) @invariant pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) light: vec2<f32>,
    @location(3) rel: vec3<f32>,
    // 1 for item sprites: the items atlas has no mipmaps
    @location(4) nomip: f32,
}

@vertex
fn vs_terrain(@location(0) pos: vec3<f32>, @location(1) uv: vec2<f32>, @location(2) color: vec4<f32>, @location(3) light: vec4<f32>) -> TerrainOut {
    var o: TerrainOut;
    let rel = pos + pc.offset.xyz;
    if (pc.offset.w > 0.5) {
        o.pos = g.hand_proj * vec4<f32>(rel, 1.0);
    } else {
        o.pos = g.view_proj * vec4<f32>(rel, 1.0);
    }
    o.uv = uv;
    o.color = color;
    o.light = light.xy * (255.0 / 16.0);
    o.rel = rel;
    o.nomip = light.z;
    return o;
}

fn fog_factor(d: f32) -> f32 {
    if (g.fog_params.w > 0.5) {
        return clamp(exp(-g.fog_params.z * d), 0.0, 1.0);
    }
    return clamp((g.fog_params.y - d) / (g.fog_params.y - g.fog_params.x), 0.0, 1.0);
}

@fragment
fn fs_terrain(i: TerrainOut) -> @location(0) vec4<f32> {
    var t = textureSample(tex, samp, i.uv);
    if (i.nomip > 0.5) {
        t = textureSampleLevel(tex, samp, i.uv, 0.0);
    }
    // U from 2 up: the Unicode glyph cache in the GUI sheet (text in the
    // world: signs and name tags)
    if (i.uv.x >= 1.5) {
        t = textureSampleLevel(ui_tex, samp, i.uv - vec2<f32>(2.0, 0.0), 0.0);
    }
    // glAlphaFunc(GL_GREATER, 0.1), or 0.5 for the terrain's first pass
    // (EntityRenderer.renderWorld), pushed in color.x
    if (t.a * i.color.a <= max(0.1, pc.color.x)) {
        discard;
    }
    let lb = clamp(i.light.x, 0.0, 15.0);
    let ls = clamp(i.light.y, 0.0, 15.0);
    let b0 = u32(floor(lb));
    let s0 = u32(floor(ls));
    let b1 = min(b0 + 1u, 15u);
    let s1 = min(s0 + 1u, 15u);
    let fb = lb - floor(lb);
    let fs = ls - floor(ls);
    let lm = mix(mix(g.lightmap[s0 * 16u + b0], g.lightmap[s0 * 16u + b1], fb),
                 mix(g.lightmap[s1 * 16u + b0], g.lightmap[s1 * 16u + b1], fb), fs);
    let c = t.rgb * i.color.rgb * lm.rgb;
    let f = fog_factor(length(i.rel));
    return vec4<f32>(mix(g.fog_color.rgb, c, f), t.a * i.color.a);
}

struct SkyOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) ndc: vec2<f32>,
}

@vertex
fn vs_sky(@builtin(vertex_index) vi: u32) -> SkyOut {
    var o: SkyOut;
    let p = vec2<f32>(f32((vi << 1u) & 2u), f32(vi & 2u)) * 2.0 - 1.0;
    o.pos = vec4<f32>(p, 0.0, 1.0);
    o.ndc = p;
    return o;
}

@fragment
fn fs_sky(i: SkyOut) -> @location(0) vec4<f32> {
    let dir = normalize(g.cam_fwd.xyz + g.cam_right.xyz * i.ndc.x - g.cam_up.xyz * i.ndc.y);
    let fog_end = g.sky_params.x;
    var c = g.fog_color.rgb;
    if (g.fog_params.w > 0.5) {
        return vec4<f32>(c, 1.0);
    }
    if (dir.y > 0.0) {
        let t = 16.0 / dir.y;
        let f = clamp((fog_end - t) / fog_end, 0.0, 1.0);
        c = mix(g.fog_color.rgb, g.sky_color.rgb, f);
        let sd = g.sun_dir.xyz;
        let az = vec3<f32>(-sd.y, sd.x, 0.0);
        let k = dot(dir, sd);
        if (k > 0.001) {
            let p = dir * (100.0 / k);
            let lx = p.z;
            let lz = dot(p, az);
            if (abs(lx) < 30.0 && abs(lz) < 30.0) {
                let uv = vec2<f32>(lx / 60.0 + 0.5, lz / 60.0 + 0.5);
                let s = textureSampleLevel(tex, samp, g.sun_rect.xy + uv * (g.sun_rect.zw - g.sun_rect.xy), 0.0);
                c = c + s.rgb * s.a * g.sky_params.y;
            }
        }
        if (k < -0.001) {
            let p = dir * (100.0 / -k);
            let lx = p.z;
            let lz = dot(p, az);
            if (abs(lx) < 20.0 && abs(lz) < 20.0) {
                let uv = vec2<f32>(0.5 - lx / 40.0, lz / 40.0 + 0.5);
                let s = textureSampleLevel(tex, samp, g.moon_rect.xy + uv * (g.moon_rect.zw - g.moon_rect.xy), 0.0);
                c = c + s.rgb * s.a * g.sky_params.y;
            }
        }
    } else if (g.sun_dir.w > 0.0 && dir.y < 0.0) {
        let t = g.sun_dir.w / -dir.y;
        let f = clamp((fog_end - t) / fog_end, 0.0, 1.0);
        c = mix(g.fog_color.rgb, g.void_color.rgb, f);
    }
    return vec4<f32>(c, 1.0);
}

struct UiOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) sel: f32,
}

// GUI geometry: positions in scaled GUI pixels, `pc.offset.xy` maps them to NDC.
// `light.x` selects the texture: 0 block atlas, 1 GUI sheet, 2 untextured.
@vertex
fn vs_ui(@location(0) pos: vec3<f32>, @location(1) uv: vec2<f32>, @location(2) color: vec4<f32>, @location(3) light: vec4<f32>) -> UiOut {
    var o: UiOut;
    o.pos = vec4<f32>(pos.x * pc.offset.x - 1.0, pos.y * pc.offset.y - 1.0, 0.0, 1.0);
    o.uv = uv;
    o.color = color;
    o.sel = light.x * 255.0;
    return o;
}

@fragment
fn fs_ui(i: UiOut) -> @location(0) vec4<f32> {
    let a = textureSampleLevel(tex, samp, i.uv, 0.0);
    let b = textureSampleLevel(ui_tex, samp, i.uv, 0.0);
    let l = textureSampleLevel(ui_tex, samp_linear, i.uv, 0.0);
    var t = a;
    if (i.sel > 0.5) {
        t = b;
    }
    if (i.sel > 1.5) {
        t = vec4<f32>(1.0, 1.0, 1.0, 1.0);
    }
    if (i.sel > 2.5) {
        t = l;
    }
    if (i.sel > 3.5) {
        // the item glint, wrapped inside its atlas tile (pc.color)
        t = rect_sample(pc.color, i.uv);
    }
    var c = t * i.color;
    if (i.sel > 4.5) {
        // the armour glint's glBlendFunc(GL_SRC_COLOR, GL_ONE) through the
        // GUI glint's (GL_ONE, GL_ONE)
        c = vec4<f32>(c.rgb * c.rgb, c.a);
    }
    if (c.a < 0.004) {
        discard;
    }
    return c;
}

struct ColorOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) color: vec4<f32>,
    @location(1) rel: vec3<f32>,
}

@vertex
fn vs_color(@location(0) pos: vec3<f32>, @location(2) color: vec4<f32>) -> ColorOut {
    var o: ColorOut;
    var p = pos + pc.offset.xyz;
    if (pc.offset.w > 1.5) {
        p = (g.sky_rot * vec4<f32>(pos, 1.0)).xyz;
    }
    o.pos = g.view_proj * vec4<f32>(p, 1.0);
    o.color = color * pc.color;
    o.rel = p;
    return o;
}

@fragment
fn fs_crack(i: TerrainOut) -> @location(0) vec4<f32> {
    let t = textureSample(tex, samp, i.uv);
    if (t.a <= 0.1) {
        discard;
    }
    return vec4<f32>(t.rgb, 0.5);
}

@fragment
fn fs_color(i: ColorOut) -> @location(0) vec4<f32> {
    return i.color;
}

@fragment
fn fs_color_fog(i: ColorOut) -> @location(0) vec4<f32> {
    let f = fog_factor(length(i.rel));
    return vec4<f32>(mix(g.fog_color.rgb, i.color.rgb, f), i.color.a);
}

struct PortalOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) rel: vec3<f32>,
}

@vertex
fn vs_portal(@location(0) pos: vec3<f32>) -> PortalOut {
    var o: PortalOut;
    o.pos = g.view_proj * vec4<f32>(pos, 1.0);
    o.rel = pos;
    return o;
}

// ItemRenderer.renderItem's glint in the world: glBlendFunc(GL_SRC_COLOR,
// GL_ONE) with GL_EQUAL depth, the texture repeating inside its tile
// (pc.color), fading out in the fog.
@fragment
fn fs_glint(i: TerrainOut) -> @location(0) vec4<f32> {
    let t = rect_sample(pc.color, i.uv);
    let f = fog_factor(length(i.rel));
    return vec4<f32>(t.rgb * i.color.rgb * f, 1.0);
}

fn rect_sample(r: vec4<f32>, uv: vec2<f32>) -> vec4<f32> {
    // GL_REPEAT inside one atlas tile
    let f = uv - floor(uv);
    return textureSampleLevel(tex, samp, r.xy + f * (r.zw - r.xy), 0.0);
}

// RenderEndPortal: sixteen layers with object-linear S/T, eye-linear Q and
// a texture matrix per layer; layer 0 is alpha-blended, the rest added.
@fragment
fn fs_portal(i: PortalOut) -> @location(0) vec4<f32> {
    let cam = g.portal_cam.xyz;
    let obj = g.portal_obj.xyz;
    let time = g.portal_cam.w;
    let y0 = i.rel.y;
    let f = fog_factor(length(i.rel));
    var add = vec3<f32>(0.0, 0.0, 0.0);
    var base = vec4<f32>(0.0, 0.0, 0.0, 0.0);
    for (var l: i32 = 0; l < 16; l = l + 1) {
        var depth = f32(16 - l);
        var scale = 0.0625;
        if (l == 0) {
            depth = 65.0;
            scale = 0.125;
        }
        if (l == 1) {
            scale = 0.5;
        }
        let v17 = -y0;
        let v18 = v17 + obj.y;
        let v19 = v17 + depth + obj.y;
        let v20 = y0 + v18 / v19;
        // glTexGen: S = x, T = z, R = 1 (object linear), Q = eye-space y
        // relative to the plane translated to v20.
        let q = y0 - v20;
        var s = i.rel.x;
        var t = i.rel.z;
        var r = 1.0;
        // texture matrix, applied right to left
        let k = depth / v18;
        s = s + obj.x * k * q;
        t = t + obj.z * k * q;
        r = r - cam.y * q;
        s = s - cam.x * q;
        t = t - cam.z * q;
        r = r - cam.y * q;
        s = s - 0.5 * q;
        t = t - 0.5 * q;
        let ang = radians(f32(l * l * 4321 + l * 9) * 2.0);
        let cs = cos(ang);
        let sn = sin(ang);
        let s4 = cs * s - sn * t;
        let t4 = sn * s + cs * t;
        s = s4 + 0.5 * q;
        t = t4 + 0.5 * q;
        s = s * scale;
        t = t * scale;
        t = t + time * q;
        let uv = vec2<f32>(s / q, t / q);
        let c = g.portal_layers[l];
        if (l == 0) {
            let tx = rect_sample(g.end_sky_rect, uv);
            let col = mix(g.fog_color.rgb, tx.rgb * c.rgb, f);
            base = vec4<f32>(col * tx.a, tx.a);
        } else {
            let tx = rect_sample(g.end_portal_rect, uv);
            add = add + mix(g.fog_color.rgb, tx.rgb * c.rgb, f);
        }
    }
    return vec4<f32>(base.rgb + add, base.a);
}

@vertex
fn vs_line(@location(0) pos: vec3<f32>) -> @builtin(position) vec4<f32> {
    if (pc.offset.w > 0.5) {
        return vec4<f32>(pos.xy, 0.0, 1.0);
    }
    return g.view_proj * vec4<f32>(pos + pc.offset.xyz, 1.0);
}

@fragment
fn fs_line() -> @location(0) vec4<f32> {
    return pc.color;
}
"#;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Globals {
    pub view_proj: Mat4,
    /// Celestial rotation applied to the star field.
    pub sky_rot: Mat4,
    /// Projection (with camera shake) for the first-person hand, view space.
    pub hand_proj: Mat4,
    pub cam_right: [f32; 4],
    pub cam_up: [f32; 4],
    pub cam_fwd: [f32; 4],
    pub fog_color: [f32; 4],
    pub sky_color: [f32; 4],
    /// start, end, density, mode (0 linear, 1 exp)
    pub fog_params: [f32; 4],
    /// xyz sun direction, w = eye height above the horizon
    pub sun_dir: [f32; 4],
    /// sky fog end, sun/moon alpha
    pub sky_params: [f32; 4],
    pub sun_rect: [f32; 4],
    pub moon_rect: [f32; 4],
    pub void_color: [f32; 4],
    pub lightmap: [[f32; 4]; 256],
    /// `RenderEndPortal` layer colours (`Random(31100)`, times `var16`).
    pub portal_layers: [[f32; 4]; 16],
    /// Camera world position (as floats) and `getSystemTime() % 700000 / 700000`.
    pub portal_cam: [f32; 4],
    /// `ActiveRenderInfo.objectX/Y/Z`
    pub portal_obj: [f32; 4],
    pub end_sky_rect: [f32; 4],
    pub end_portal_rect: [f32; 4],
}

pub struct Frame<'a> {
    pub globals: &'a Globals,
    /// `EntityRenderer.anaglyph`'s second eye: its own camera (`setupCameraTransform`
    /// offsets the modelview and projection by 0.1 and 0.07) and fog-free
    /// globals; the world is drawn twice, once per field.
    pub anaglyph: Option<&'a Globals>,
    pub cam: [f64; 3],
    /// Selection box of the block under the crosshair: min and max corners
    /// in world coordinates.
    pub outline: Option<[f64; 6]>,
    /// `RenderFish`'s line: camera-relative segment ends (line list).
    pub fish_line: &'a [[f32; 3]],
    /// `RenderManager.debugBoundingBox`: camera-relative line list.
    pub hitbox_lines: &'a [[f32; 3]],
    pub gui_scale: f32,
    pub screenshot: Option<std::path::PathBuf>,
    /// `World.getStarBrightness`
    pub star_brightness: f32,
    /// Sunrise/sunset glow: colour with alpha, and whether it is on the sunset side.
    pub sunrise: Option<([f32; 4], bool)>,
    pub clouds: Option<CloudDraw>,
    /// GUI triangles (see `vs_ui`), in GUI pixels.
    pub ui: &'a [Vertex],
    /// Vertex ranges of `ui` drawn with the additive glint pipeline, and
    /// the atlas tile of `textures/misc/enchanted_item_glint.png`.
    pub ui_glint: &'a [(u32, u32)],
    /// Leading vertices of `ui` that are `GuiIngame.renderVignette`.
    pub ui_vignette: (u32, u32),
    pub glint_rect: [f32; 4],
    /// Camera-relative quads drawn with the terrain shader (dropped items).
    pub dynamic: &'a [Vertex],
    /// Block-breaking overlay quads (camera-relative).
    pub crack: &'a [Vertex],
    /// First-person hand / held item quads, in view space.
    pub hand: &'a [Vertex],
    /// The enchantment glint's layers over `dynamic` and over `hand`.
    pub glint: &'a [Vertex],
    pub hand_glint: &'a [Vertex],
    /// Camera-relative quads added to what is there (lightning).
    pub additive: &'a [Vertex],
    /// Rain and snow streaks (camera-relative, alpha blended).
    pub weather: &'a [Vertex],
    /// `RenderEndPortal` quads (camera-relative, at y + 0.75).
    pub end_portals: &'a [Vertex],
    /// `RendererLivingEntity.renderLivingLabel`: the backing and faint
    /// text drawn with the depth test off (camera-relative).
    pub labels: &'a [Vertex],
    pub crosshair: bool,
}

const UI_BUF_INITIAL_SIZE: u64 = 128 << 10;
/// Camera-relative entity, crack, hand and weather quads.
const WORLD_BUF_SIZE: u64 = 16 << 20;

pub struct CloudDraw {
    /// Mesh origin relative to the camera.
    pub offset: [f32; 3],
    pub color: [f32; 3],
    /// Below the cloud layer they are drawn before the terrain.
    pub before_terrain: bool,
}

/// The quads of one 16x16x16 render chunk inside a vertex arena block: the
/// opaque pass first, then the translucent one.
#[derive(Clone, Copy, Default)]
struct GpuSection {
    block: u32,
    /// First vertex within the block.
    first: u32,
    opaque_quads: u32,
    translucent_quads: u32,
}

impl GpuSection {
    fn verts(&self) -> u32 {
        (self.opaque_quads + self.translucent_quads) * 4
    }
}

/// The render chunks of one chunk column.
#[derive(Default)]
struct GpuColumn {
    secs: [GpuSection; 16],
}

/// A large device-local vertex buffer the render chunks are packed into, so
/// that drawing the world binds a handful of buffers instead of one per chunk.
struct ArenaBlock {
    buffer: vk::Buffer,
    memory: vk::DeviceMemory,
    /// Free ranges `(first vertex, count)`, sorted by position.
    free: Vec<(u32, u32)>,
}

/// Vertices per arena block (20 MB).
const ARENA_VERTS: u32 = 1 << 20;
/// Bytes of new chunk geometry copied to the GPU per frame.
const MESH_STAGE_SIZE: u64 = 16 << 20;

/// A render chunk that passed the frustum test this frame.
#[derive(Clone, Copy)]
struct Visible {
    dist: f32,
    origin: [f32; 3],
    sec: GpuSection,
}

/// `EntityRenderer.anaglyphField`: which copy of a world pipeline an anaglyph
/// pass draws with (`None` = anaglyph off).
fn world_pipe(pipes: &[vk::Pipeline; 3], field: Option<usize>) -> vk::Pipeline {
    pipes[field.map_or(0, |f| f + 1)]
}

struct PerFrame {
    cmd: vk::CommandBuffer,
    image_available: vk::Semaphore,
    render_finished: vk::Semaphore,
    fence: vk::Fence,
    ubo: vk::Buffer,
    ubo_mem: vk::DeviceMemory,
    ubo_ptr: *mut u8,
    /// The second eye's `Globals` (`EntityRenderer.anaglyph`).
    ubo2: vk::Buffer,
    ubo2_mem: vk::DeviceMemory,
    ubo2_ptr: *mut u8,
    dynbuf: vk::Buffer,
    dyn_mem: vk::DeviceMemory,
    dyn_ptr: *mut u8,
    /// Coloured dynamic geometry (sunrise glow).
    dyn2: vk::Buffer,
    dyn2_mem: vk::DeviceMemory,
    dyn2_ptr: *mut u8,
    /// Staging area for animated texture uploads.
    stage: vk::Buffer,
    stage_mem: vk::DeviceMemory,
    stage_ptr: *mut u8,
    ui_buf: vk::Buffer,
    ui_mem: vk::DeviceMemory,
    ui_ptr: *mut u8,
    ui_size: u64,
    /// Dynamic world geometry: items, then crack overlay, then the hand.
    world_buf: vk::Buffer,
    world_mem: vk::DeviceMemory,
    world_ptr: *mut u8,
    /// Staging area for new chunk geometry on its way into the arena.
    mesh_stage: vk::Buffer,
    mesh_stage_mem: vk::DeviceMemory,
    mesh_stage_ptr: *mut u8,
    set: vk::DescriptorSet,
    set2: vk::DescriptorSet,
}

/// One animated tile frame waiting to be copied into the atlas.
pub struct TileUpdate {
    pub x: u32,
    pub y: u32,
    pub size: u32,
    pub mips: Vec<Vec<u8>>,
}

const STAGE_SIZE: u64 = 1 << 20;

const FRAMES: usize = 2;
const DYN_SIZE: u64 = 1 << 20;

const DEPTH_FORMAT: vk::Format = vk::Format::D32_SFLOAT;

pub struct Renderer {
    _entry: ash::Entry,
    instance: ash::Instance,
    surface_loader: ash::khr::surface::Instance,
    surface: vk::SurfaceKHR,
    pdev: vk::PhysicalDevice,
    device: ash::Device,
    queue: vk::Queue,
    swap_loader: ash::khr::swapchain::Device,
    swapchain: vk::SwapchainKHR,
    format: vk::SurfaceFormatKHR,
    pub extent: vk::Extent2D,
    images: Vec<vk::Image>,
    views: Vec<vk::ImageView>,
    depth: (vk::Image, vk::DeviceMemory, vk::ImageView),
    layout: vk::PipelineLayout,
    set_layout: vk::DescriptorSetLayout,
    desc_pool: vk::DescriptorPool,
    /// World pipelines come in three copies (`anaglyph`: 0 off, 1 left eye,
    /// 2 right eye).
    pipe_sky: [vk::Pipeline; 3],
    pipe_portal: [vk::Pipeline; 3],
    pipe_opaque: [vk::Pipeline; 3],
    pipe_translucent: [vk::Pipeline; 3],
    pipe_line: [vk::Pipeline; 3],
    pipe_ui: vk::Pipeline,
    pipe_gui_glint: vk::Pipeline,
    pipe_gui_vignette: vk::Pipeline,
    pipe_sky_alpha: [vk::Pipeline; 3],
    pipe_sky_add: [vk::Pipeline; 3],
    pipe_cloud_depth: [vk::Pipeline; 3],
    pipe_cloud_color: [vk::Pipeline; 3],
    pipe_gui: vk::Pipeline,
    pipe_crack: [vk::Pipeline; 3],
    pipe_hand: [vk::Pipeline; 3],
    pipe_world_glint: [vk::Pipeline; 3],
    pipe_additive: [vk::Pipeline; 3],
    pipe_label: [vk::Pipeline; 3],
    ui_tex: (vk::Image, vk::DeviceMemory, vk::ImageView),
    stars: (vk::Buffer, vk::DeviceMemory, u32),
    cloud_mesh: Option<(vk::Buffer, vk::DeviceMemory, u32)>,
    tile_updates: Vec<TileUpdate>,
    pool: vk::CommandPool,
    frames: Vec<PerFrame>,
    frame_index: usize,
    frame_no: u64,
    atlas: (vk::Image, vk::DeviceMemory, vk::ImageView),
    sampler: vk::Sampler,
    sampler_linear: vk::Sampler,
    index_buf: (vk::Buffer, vk::DeviceMemory),
    index_quads: u32,
    meshes: HashMap<(i32, i32), GpuColumn>,
    arena: Vec<ArenaBlock>,
    /// Built render chunks waiting for room in the staging buffer.
    uploads: std::collections::VecDeque<((i32, i32), SectionMesh)>,
    /// Scratch list of the render chunks in view.
    visible: Vec<Visible>,
    garbage: Vec<(u64, vk::Buffer, vk::DeviceMemory)>,
    /// Arena ranges of replaced render chunks: frame, block, first, count.
    garbage_ranges: Vec<(u64, u32, u32, u32)>,
    mem_props: vk::PhysicalDeviceMemoryProperties,
    wide_lines: bool,
    needs_recreate: bool,
    /// `GameSettings.enableVsync` (`Display.setVSyncEnabled`).
    vsync: bool,
    mipmap_levels: i32,
    pub device_name: String,
    /// `RenderGlobal.getDebugInfoRenders` for the render chunks inside the
    /// `renderDistanceChunks` grid around the camera: first-pass render
    /// chunks drawn and those outside the view (`renderersBeingRendered`,
    /// `renderersBeingClipped`).
    pub debug_renders: (u32, u32),
    /// `renderDistanceChunks` for the grid above
    pub debug_rd: i32,
    /// Render chunks uploaded so far (`WorldRenderer.chunksUpdated`).
    pub sections_built: u64,
    debug: Option<(ash::ext::debug_utils::Instance, vk::DebugUtilsMessengerEXT)>,
}

/// Messages reported by the validation layer so far.
pub static VALIDATION_MESSAGES: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

unsafe extern "system" fn debug_callback(
    severity: vk::DebugUtilsMessageSeverityFlagsEXT,
    _types: vk::DebugUtilsMessageTypeFlagsEXT,
    data: *const vk::DebugUtilsMessengerCallbackDataEXT<'_>,
    _user: *mut std::ffi::c_void,
) -> vk::Bool32 {
    VALIDATION_MESSAGES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let msg = if data.is_null() || (*data).p_message.is_null() {
        "".into()
    } else {
        CStr::from_ptr((*data).p_message).to_string_lossy()
    };
    eprintln!("[vulkan {severity:?}] {msg}");
    vk::FALSE
}

fn compile_shader() -> Vec<u32> {
    let module = match naga::front::wgsl::parse_str(SHADER) {
        Ok(m) => m,
        Err(e) => panic!("shader parse error:\n{}", e.emit_to_string(SHADER)),
    };
    let info = naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::all(),
    )
    .validate(&module)
    .unwrap_or_else(|e| panic!("shader validation error: {e:?}"));
    let mut opts = naga::back::spv::Options::default();
    opts.flags = naga::back::spv::WriterFlags::empty();
    naga::back::spv::write_vec(&module, &info, &opts, None).expect("SPIR-V generation failed")
}

impl Renderer {
    fn mem_type(&self, bits: u32, flags: vk::MemoryPropertyFlags) -> u32 {
        find_mem_type(&self.mem_props, bits, flags)
    }

    fn create_buffer(
        &self,
        size: u64,
        usage: vk::BufferUsageFlags,
        flags: vk::MemoryPropertyFlags,
    ) -> (vk::Buffer, vk::DeviceMemory) {
        unsafe {
            let buf = self
                .device
                .create_buffer(
                    &vk::BufferCreateInfo::default()
                        .size(size)
                        .usage(usage)
                        .sharing_mode(vk::SharingMode::EXCLUSIVE),
                    None,
                )
                .unwrap();
            let req = self.device.get_buffer_memory_requirements(buf);
            let mem = self
                .device
                .allocate_memory(
                    &vk::MemoryAllocateInfo::default()
                        .allocation_size(req.size)
                        .memory_type_index(self.mem_type(req.memory_type_bits, flags)),
                    None,
                )
                .unwrap();
            self.device.bind_buffer_memory(buf, mem, 0).unwrap();
            (buf, mem)
        }
    }

    fn write_buffer(&self, mem: vk::DeviceMemory, data: &[u8]) {
        unsafe {
            let p = self
                .device
                .map_memory(mem, 0, data.len() as u64, vk::MemoryMapFlags::empty())
                .unwrap() as *mut u8;
            std::ptr::copy_nonoverlapping(data.as_ptr(), p, data.len());
            self.device.unmap_memory(mem);
        }
    }

    pub fn new(window: &winit::window::Window, atlas: &Atlas) -> Result<Renderer, String> {
        use winit::raw_window_handle::{HasDisplayHandle, HasWindowHandle};
        unsafe {
            let entry = ash::Entry::load().map_err(|e| format!("Vulkan loader not found: {e}"))?;
            let dh = window.display_handle().map_err(|e| e.to_string())?.as_raw();
            let wh = window.window_handle().map_err(|e| e.to_string())?.as_raw();
            let exts = ash_window::enumerate_required_extensions(dh).map_err(|e| e.to_string())?;
            let app = vk::ApplicationInfo::default()
                .application_name(c"Minecraft 1.7.10")
                .api_version(vk::API_VERSION_1_3);
            // Optional Khronos validation (`--validate`): every message it
            // reports is counted and printed.
            let mut exts: Vec<*const std::ffi::c_char> = exts.to_vec();
            let mut layers: Vec<*const std::ffi::c_char> = Vec::new();
            let want_validation = std::env::var_os("MINERUST_VALIDATE").is_some();
            let mut validation = false;
            if want_validation {
                let available = entry
                    .enumerate_instance_layer_properties()
                    .unwrap_or_default();
                validation = available.iter().any(|l| {
                    CStr::from_ptr(l.layer_name.as_ptr()) == c"VK_LAYER_KHRONOS_validation"
                });
                if validation {
                    layers.push(c"VK_LAYER_KHRONOS_validation".as_ptr());
                    exts.push(ash::ext::debug_utils::NAME.as_ptr());
                    println!("Vulkan validation: enabled");
                } else {
                    println!("Vulkan validation: VK_LAYER_KHRONOS_validation is not installed on this system");
                }
            }
            let instance = entry
                .create_instance(
                    &vk::InstanceCreateInfo::default()
                        .application_info(&app)
                        .enabled_extension_names(&exts)
                        .enabled_layer_names(&layers),
                    None,
                )
                .map_err(|e| format!("create_instance: {e}"))?;
            let debug = if validation {
                let loader = ash::ext::debug_utils::Instance::new(&entry, &instance);
                let info = vk::DebugUtilsMessengerCreateInfoEXT::default()
                    .message_severity(
                        vk::DebugUtilsMessageSeverityFlagsEXT::ERROR
                            | vk::DebugUtilsMessageSeverityFlagsEXT::WARNING,
                    )
                    .message_type(
                        vk::DebugUtilsMessageTypeFlagsEXT::GENERAL
                            | vk::DebugUtilsMessageTypeFlagsEXT::VALIDATION
                            | vk::DebugUtilsMessageTypeFlagsEXT::PERFORMANCE,
                    )
                    .pfn_user_callback(Some(debug_callback));
                loader
                    .create_debug_utils_messenger(&info, None)
                    .ok()
                    .map(|m| (loader, m))
            } else {
                None
            };
            let surface = ash_window::create_surface(&entry, &instance, dh, wh, None)
                .map_err(|e| format!("create_surface: {e}"))?;
            let surface_loader = ash::khr::surface::Instance::new(&entry, &instance);

            let mut chosen = None;
            for pd in instance
                .enumerate_physical_devices()
                .map_err(|e| e.to_string())?
            {
                let props = instance.get_physical_device_properties(pd);
                // Vulkan 1.3: dynamic rendering and synchronization2 are core
                // and required by every 1.3 driver.
                if props.api_version < vk::API_VERSION_1_3 {
                    continue;
                }
                for (i, q) in instance
                    .get_physical_device_queue_family_properties(pd)
                    .iter()
                    .enumerate()
                {
                    if q.queue_flags.contains(vk::QueueFlags::GRAPHICS)
                        && surface_loader
                            .get_physical_device_surface_support(pd, i as u32, surface)
                            .unwrap_or(false)
                    {
                        let score = if props.device_type == vk::PhysicalDeviceType::DISCRETE_GPU {
                            2
                        } else {
                            1
                        };
                        if chosen.map_or(true, |(_, _, s)| score > s) {
                            chosen = Some((pd, i as u32, score));
                        }
                        break;
                    }
                }
            }
            let (pdev, qf, _) = chosen.ok_or(
                "no Vulkan 1.3 device can present to this window (update the graphics driver)",
            )?;
            let props = instance.get_physical_device_properties(pdev);
            let device_name = CStr::from_ptr(props.device_name.as_ptr())
                .to_string_lossy()
                .into_owned();
            let feats = instance.get_physical_device_features(pdev);
            let wide_lines = feats.wide_lines == vk::TRUE;
            let enabled = vk::PhysicalDeviceFeatures::default().wide_lines(wide_lines);
            let prio = [1.0f32];
            let qci = [vk::DeviceQueueCreateInfo::default()
                .queue_family_index(qf)
                .queue_priorities(&prio)];
            let dev_exts = [ash::khr::swapchain::NAME.as_ptr()];
            let mut v13 = vk::PhysicalDeviceVulkan13Features::default()
                .dynamic_rendering(true)
                .synchronization2(true);
            let device = instance
                .create_device(
                    pdev,
                    &vk::DeviceCreateInfo::default()
                        .queue_create_infos(&qci)
                        .enabled_extension_names(&dev_exts)
                        .enabled_features(&enabled)
                        .push_next(&mut v13),
                    None,
                )
                .map_err(|e| format!("create_device: {e}"))?;
            let queue = device.get_device_queue(qf, 0);
            let swap_loader = ash::khr::swapchain::Device::new(&instance, &device);
            let mem_props = instance.get_physical_device_memory_properties(pdev);

            let formats = surface_loader
                .get_physical_device_surface_formats(pdev, surface)
                .map_err(|e| e.to_string())?;
            let format = formats
                .iter()
                .copied()
                .find(|f| {
                    f.format == vk::Format::B8G8R8A8_UNORM
                        && f.color_space == vk::ColorSpaceKHR::SRGB_NONLINEAR
                })
                .or_else(|| {
                    formats
                        .iter()
                        .copied()
                        .find(|f| f.format == vk::Format::R8G8B8A8_UNORM)
                })
                .unwrap_or(formats[0]);

            // Vulkan 1.3 dynamic rendering: no render pass or framebuffer objects.
            // Pipelines only need the attachment formats.
            let color_formats = [format.format];

            // Descriptors
            let bindings = [
                vk::DescriptorSetLayoutBinding::default()
                    .binding(0)
                    .descriptor_type(vk::DescriptorType::UNIFORM_BUFFER)
                    .descriptor_count(1)
                    .stage_flags(vk::ShaderStageFlags::VERTEX | vk::ShaderStageFlags::FRAGMENT),
                vk::DescriptorSetLayoutBinding::default()
                    .binding(1)
                    .descriptor_type(vk::DescriptorType::SAMPLED_IMAGE)
                    .descriptor_count(1)
                    .stage_flags(vk::ShaderStageFlags::FRAGMENT),
                vk::DescriptorSetLayoutBinding::default()
                    .binding(2)
                    .descriptor_type(vk::DescriptorType::SAMPLER)
                    .descriptor_count(1)
                    .stage_flags(vk::ShaderStageFlags::FRAGMENT),
                vk::DescriptorSetLayoutBinding::default()
                    .binding(3)
                    .descriptor_type(vk::DescriptorType::SAMPLED_IMAGE)
                    .descriptor_count(1)
                    .stage_flags(vk::ShaderStageFlags::FRAGMENT),
                vk::DescriptorSetLayoutBinding::default()
                    .binding(4)
                    .descriptor_type(vk::DescriptorType::SAMPLER)
                    .descriptor_count(1)
                    .stage_flags(vk::ShaderStageFlags::FRAGMENT),
            ];
            let set_layout = device
                .create_descriptor_set_layout(
                    &vk::DescriptorSetLayoutCreateInfo::default().bindings(&bindings),
                    None,
                )
                .map_err(|e| e.to_string())?;
            let set_layouts = [set_layout];
            let pc_ranges = [vk::PushConstantRange {
                stage_flags: vk::ShaderStageFlags::VERTEX | vk::ShaderStageFlags::FRAGMENT,
                offset: 0,
                size: 32,
            }];
            let layout = device
                .create_pipeline_layout(
                    &vk::PipelineLayoutCreateInfo::default()
                        .set_layouts(&set_layouts)
                        .push_constant_ranges(&pc_ranges),
                    None,
                )
                .map_err(|e| e.to_string())?;
            let pool_sizes = [
                vk::DescriptorPoolSize {
                    ty: vk::DescriptorType::UNIFORM_BUFFER,
                    descriptor_count: 2 * FRAMES as u32,
                },
                vk::DescriptorPoolSize {
                    ty: vk::DescriptorType::SAMPLED_IMAGE,
                    descriptor_count: 4 * FRAMES as u32,
                },
                vk::DescriptorPoolSize {
                    ty: vk::DescriptorType::SAMPLER,
                    descriptor_count: 4 * FRAMES as u32,
                },
            ];
            let desc_pool = device
                .create_descriptor_pool(
                    &vk::DescriptorPoolCreateInfo::default()
                        .max_sets(2 * FRAMES as u32)
                        .pool_sizes(&pool_sizes),
                    None,
                )
                .map_err(|e| e.to_string())?;

            let pool = device
                .create_command_pool(
                    &vk::CommandPoolCreateInfo::default()
                        .queue_family_index(qf)
                        .flags(vk::CommandPoolCreateFlags::RESET_COMMAND_BUFFER),
                    None,
                )
                .map_err(|e| e.to_string())?;

            // Pipelines
            let spv = compile_shader();
            let module = device
                .create_shader_module(&vk::ShaderModuleCreateInfo::default().code(&spv), None)
                .map_err(|e| e.to_string())?;
            // `EntityRenderer.renderWorld`'s two anaglyph fields draw with
            // `glColorMask`: the left eye keeps green and blue, the right eye
            // red, both with alpha (`RenderGlobal` lines 683-691 and the
            // second mask in `EntityRenderer` lines 1063-1068). Vulkan has no
            // dynamic colour write mask, so every world pipeline exists in
            // three copies: normal, left eye and right eye.
            let write_mask = std::cell::Cell::new(vk::ColorComponentFlags::RGBA);
            let mk = |vs: &CStr, fs: &CStr, kind_in: u32| -> vk::Pipeline {
                // kind 13: the GUI pipeline (9) with RenderItem.renderGlint's
                // additive blend
                let glint = kind_in == 13;
                // kind 14: the GUI pipeline with renderVignette's blend
                let vignette = kind_in == 14;
                // kind 16: the crack pipeline (10, depth bias, no depth
                // write) with the world glint's additive blend
                let world_glint = kind_in == 16;
                // kind 17: the translucent world pipeline (2) adding
                // (GL_SRC_ALPHA, GL_ONE): the lightning bolt
                let additive = kind_in == 17;
                let kind = if glint || vignette {
                    9
                } else if world_glint {
                    10
                } else if additive {
                    2
                } else {
                    kind_in
                };
                // kind: 0 sky, 1 opaque, 2 translucent, 3 line, 4 ui
                let stages = [
                    vk::PipelineShaderStageCreateInfo::default()
                        .stage(vk::ShaderStageFlags::VERTEX)
                        .module(module)
                        .name(vs),
                    vk::PipelineShaderStageCreateInfo::default()
                        .stage(vk::ShaderStageFlags::FRAGMENT)
                        .module(module)
                        .name(fs),
                ];
                // kind: 5 sky alpha, 6 sky additive, 7 cloud depth, 8 cloud colour
                let stride = if kind == 3 || kind == 4 {
                    12
                } else {
                    std::mem::size_of::<Vertex>() as u32
                };
                let va_color = [
                    vk::VertexInputAttributeDescription {
                        location: 0,
                        binding: 0,
                        format: vk::Format::R32G32B32_SFLOAT,
                        offset: 0,
                    },
                    vk::VertexInputAttributeDescription {
                        location: 2,
                        binding: 0,
                        format: vk::Format::R8G8B8A8_UNORM,
                        offset: 20,
                    },
                ];
                let vb = [vk::VertexInputBindingDescription {
                    binding: 0,
                    stride,
                    input_rate: vk::VertexInputRate::VERTEX,
                }];
                let va_terrain = [
                    vk::VertexInputAttributeDescription {
                        location: 0,
                        binding: 0,
                        format: vk::Format::R32G32B32_SFLOAT,
                        offset: 0,
                    },
                    vk::VertexInputAttributeDescription {
                        location: 1,
                        binding: 0,
                        format: vk::Format::R32G32_SFLOAT,
                        offset: 12,
                    },
                    vk::VertexInputAttributeDescription {
                        location: 2,
                        binding: 0,
                        format: vk::Format::R8G8B8A8_UNORM,
                        offset: 20,
                    },
                    vk::VertexInputAttributeDescription {
                        location: 3,
                        binding: 0,
                        format: vk::Format::R8G8B8A8_UNORM,
                        offset: 24,
                    },
                ];
                let mut vi = vk::PipelineVertexInputStateCreateInfo::default();
                if kind == 1 || kind == 2 || kind == 9 || kind == 10 || kind == 11 {
                    vi = vi
                        .vertex_binding_descriptions(&vb)
                        .vertex_attribute_descriptions(&va_terrain);
                } else if kind == 3 || kind == 4 || kind == 12 {
                    vi = vi
                        .vertex_binding_descriptions(&vb)
                        .vertex_attribute_descriptions(&va_terrain[..1]);
                } else if kind >= 5 && kind != 9 {
                    vi = vi
                        .vertex_binding_descriptions(&vb)
                        .vertex_attribute_descriptions(&va_color);
                }
                let ia =
                    vk::PipelineInputAssemblyStateCreateInfo::default().topology(if kind == 3 {
                        vk::PrimitiveTopology::LINE_LIST
                    } else {
                        vk::PrimitiveTopology::TRIANGLE_LIST
                    });
                let vp = vk::PipelineViewportStateCreateInfo::default()
                    .viewport_count(1)
                    .scissor_count(1);
                let rs = vk::PipelineRasterizationStateCreateInfo::default()
                    .depth_bias_enable(kind == 10 && !world_glint)
                    .depth_bias_constant_factor(-3.0)
                    .depth_bias_slope_factor(-3.0)
                    .polygon_mode(vk::PolygonMode::FILL)
                    .cull_mode(if kind == 1 || kind == 2 || kind == 12 {
                        vk::CullModeFlags::BACK
                    } else {
                        vk::CullModeFlags::NONE
                    })
                    .front_face(vk::FrontFace::COUNTER_CLOCKWISE)
                    .line_width(1.0);
                let ms = vk::PipelineMultisampleStateCreateInfo::default()
                    .rasterization_samples(vk::SampleCountFlags::TYPE_1);
                let ds = vk::PipelineDepthStencilStateCreateInfo::default()
                    .depth_test_enable(
                        (1..=3).contains(&kind)
                            || kind == 7
                            || kind == 8
                            || kind == 10
                            || kind == 11
                            || kind == 12,
                    )
                    // EntityRenderer.renderWorld draws the translucent pass
                    // (water, ice, stained glass) with glDepthMask(false), so
                    // translucent faces never hide one another and always blend
                    .depth_write_enable(kind == 1 || kind == 7 || kind == 11 || kind == 12)
                    .depth_compare_op(if world_glint {
                        // glDepthFunc(GL_EQUAL): only where the item itself is
                        vk::CompareOp::EQUAL
                    } else {
                        vk::CompareOp::LESS_OR_EQUAL
                    });
                let mut att = vk::PipelineColorBlendAttachmentState::default().color_write_mask(
                    if kind == 7 {
                        vk::ColorComponentFlags::empty()
                    } else {
                        write_mask.get()
                    },
                );
                if kind == 10 {
                    // glBlendFunc(GL_DST_COLOR, GL_SRC_COLOR)
                    att = att
                        .blend_enable(true)
                        .src_color_blend_factor(vk::BlendFactor::DST_COLOR)
                        .dst_color_blend_factor(vk::BlendFactor::SRC_COLOR)
                        .color_blend_op(vk::BlendOp::ADD)
                        .src_alpha_blend_factor(vk::BlendFactor::ZERO)
                        .dst_alpha_blend_factor(vk::BlendFactor::ONE)
                        .alpha_blend_op(vk::BlendOp::ADD);
                }
                if kind == 12 {
                    // layer 0 (SRC_ALPHA, ONE_MINUS_SRC_ALPHA) then (ONE, ONE)
                    // layers, folded into one premultiplied output
                    att = att
                        .blend_enable(true)
                        .src_color_blend_factor(vk::BlendFactor::ONE)
                        .dst_color_blend_factor(vk::BlendFactor::ONE_MINUS_SRC_ALPHA)
                        .color_blend_op(vk::BlendOp::ADD)
                        .src_alpha_blend_factor(vk::BlendFactor::ONE)
                        .dst_alpha_blend_factor(vk::BlendFactor::ONE_MINUS_SRC_ALPHA)
                        .alpha_blend_op(vk::BlendOp::ADD);
                }
                if kind == 6 {
                    att = att
                        .blend_enable(true)
                        .src_color_blend_factor(vk::BlendFactor::SRC_ALPHA)
                        .dst_color_blend_factor(vk::BlendFactor::ONE)
                        .color_blend_op(vk::BlendOp::ADD)
                        .src_alpha_blend_factor(vk::BlendFactor::ONE)
                        .dst_alpha_blend_factor(vk::BlendFactor::ZERO)
                        .alpha_blend_op(vk::BlendOp::ADD);
                }
                if kind == 2 || kind == 3 || kind == 5 || kind == 8 || kind == 9 || kind == 15 {
                    att = att
                        .blend_enable(true)
                        .src_color_blend_factor(vk::BlendFactor::SRC_ALPHA)
                        .dst_color_blend_factor(vk::BlendFactor::ONE_MINUS_SRC_ALPHA)
                        .color_blend_op(vk::BlendOp::ADD)
                        .src_alpha_blend_factor(vk::BlendFactor::ONE)
                        .dst_alpha_blend_factor(vk::BlendFactor::ONE_MINUS_SRC_ALPHA)
                        .alpha_blend_op(vk::BlendOp::ADD);
                } else if kind == 4 {
                    att = att
                        .blend_enable(true)
                        .src_color_blend_factor(vk::BlendFactor::ONE_MINUS_DST_COLOR)
                        .dst_color_blend_factor(vk::BlendFactor::ONE_MINUS_SRC_COLOR)
                        .color_blend_op(vk::BlendOp::ADD)
                        .src_alpha_blend_factor(vk::BlendFactor::ONE)
                        .dst_alpha_blend_factor(vk::BlendFactor::ZERO)
                        .alpha_blend_op(vk::BlendOp::ADD);
                }
                if vignette {
                    // glBlendFunc(GL_ZERO, GL_ONE_MINUS_SRC_COLOR): what is
                    // there, darkened by the texture
                    att = att
                        .blend_enable(true)
                        .src_color_blend_factor(vk::BlendFactor::ZERO)
                        .dst_color_blend_factor(vk::BlendFactor::ONE_MINUS_SRC_COLOR)
                        .color_blend_op(vk::BlendOp::ADD)
                        .src_alpha_blend_factor(vk::BlendFactor::ZERO)
                        .dst_alpha_blend_factor(vk::BlendFactor::ONE)
                        .alpha_blend_op(vk::BlendOp::ADD);
                }
                if additive {
                    att = att
                        .blend_enable(true)
                        .src_color_blend_factor(vk::BlendFactor::SRC_ALPHA)
                        .dst_color_blend_factor(vk::BlendFactor::ONE)
                        .color_blend_op(vk::BlendOp::ADD)
                        .src_alpha_blend_factor(vk::BlendFactor::ZERO)
                        .dst_alpha_blend_factor(vk::BlendFactor::ONE)
                        .alpha_blend_op(vk::BlendOp::ADD);
                }
                if world_glint {
                    att = att
                        .blend_enable(true)
                        .src_color_blend_factor(vk::BlendFactor::SRC_COLOR)
                        .dst_color_blend_factor(vk::BlendFactor::ONE)
                        .color_blend_op(vk::BlendOp::ADD)
                        .src_alpha_blend_factor(vk::BlendFactor::ZERO)
                        .dst_alpha_blend_factor(vk::BlendFactor::ONE)
                        .alpha_blend_op(vk::BlendOp::ADD);
                }
                if glint {
                    // glBlendFunc(GL_DST_ALPHA, GL_ONE) over an opaque target
                    att = att
                        .blend_enable(true)
                        .src_color_blend_factor(vk::BlendFactor::ONE)
                        .dst_color_blend_factor(vk::BlendFactor::ONE)
                        .color_blend_op(vk::BlendOp::ADD)
                        .src_alpha_blend_factor(vk::BlendFactor::ZERO)
                        .dst_alpha_blend_factor(vk::BlendFactor::ONE)
                        .alpha_blend_op(vk::BlendOp::ADD);
                }
                let atts = [att];
                let cb = vk::PipelineColorBlendStateCreateInfo::default().attachments(&atts);
                let dyn_states = [
                    vk::DynamicState::VIEWPORT,
                    vk::DynamicState::SCISSOR,
                    vk::DynamicState::LINE_WIDTH,
                ];
                let dy = vk::PipelineDynamicStateCreateInfo::default().dynamic_states(&dyn_states);
                let mut rendering = vk::PipelineRenderingCreateInfo::default()
                    .color_attachment_formats(&color_formats)
                    .depth_attachment_format(DEPTH_FORMAT);
                let info = vk::GraphicsPipelineCreateInfo::default()
                    .push_next(&mut rendering)
                    .stages(&stages)
                    .vertex_input_state(&vi)
                    .input_assembly_state(&ia)
                    .viewport_state(&vp)
                    .rasterization_state(&rs)
                    .multisample_state(&ms)
                    .depth_stencil_state(&ds)
                    .color_blend_state(&cb)
                    .dynamic_state(&dy)
                    .layout(layout);
                device
                    .create_graphics_pipelines(vk::PipelineCache::null(), &[info], None)
                    .expect("pipeline creation failed")[0]
            };
            let mk3 = |vs: &CStr, fs: &CStr, kind_in: u32| -> [vk::Pipeline; 3] {
                [
                    {
                        write_mask.set(vk::ColorComponentFlags::RGBA);
                        mk(vs, fs, kind_in)
                    },
                    {
                        write_mask.set(
                            vk::ColorComponentFlags::G
                                | vk::ColorComponentFlags::B
                                | vk::ColorComponentFlags::A,
                        );
                        mk(vs, fs, kind_in)
                    },
                    {
                        write_mask.set(vk::ColorComponentFlags::R | vk::ColorComponentFlags::A);
                        mk(vs, fs, kind_in)
                    },
                ]
            };
            let pipe_sky = mk3(c"vs_sky", c"fs_sky", 0);
            let pipe_opaque = mk3(c"vs_terrain", c"fs_terrain", 1);
            let pipe_translucent = mk3(c"vs_terrain", c"fs_terrain", 2);
            let pipe_line = mk3(c"vs_line", c"fs_line", 3);
            write_mask.set(vk::ColorComponentFlags::RGBA);
            let pipe_ui = mk(c"vs_line", c"fs_line", 4);
            let pipe_sky_alpha = mk3(c"vs_color", c"fs_color", 5);
            let pipe_sky_add = mk3(c"vs_color", c"fs_color", 6);
            let pipe_cloud_depth = mk3(c"vs_color", c"fs_color_fog", 7);
            let pipe_cloud_color = mk3(c"vs_color", c"fs_color_fog", 8);
            write_mask.set(vk::ColorComponentFlags::RGBA);
            let pipe_gui = mk(c"vs_ui", c"fs_ui", 9);
            let pipe_gui_glint = mk(c"vs_ui", c"fs_ui", 13);
            let pipe_gui_vignette = mk(c"vs_ui", c"fs_ui", 14);
            let pipe_crack = mk3(c"vs_terrain", c"fs_crack", 10);
            let pipe_hand = mk3(c"vs_terrain", c"fs_terrain", 11);
            let pipe_world_glint = mk3(c"vs_terrain", c"fs_glint", 16);
            let pipe_additive = mk3(c"vs_terrain", c"fs_terrain", 17);
            let pipe_portal = mk3(c"vs_portal", c"fs_portal", 12);
            let pipe_label = mk3(c"vs_terrain", c"fs_terrain", 15);
            device.destroy_shader_module(module, None);

            let sampler = device
                .create_sampler(
                    &vk::SamplerCreateInfo::default()
                        .mag_filter(vk::Filter::NEAREST)
                        .min_filter(vk::Filter::NEAREST)
                        .mipmap_mode(vk::SamplerMipmapMode::LINEAR)
                        .address_mode_u(vk::SamplerAddressMode::CLAMP_TO_EDGE)
                        .address_mode_v(vk::SamplerAddressMode::CLAMP_TO_EDGE)
                        .address_mode_w(vk::SamplerAddressMode::CLAMP_TO_EDGE)
                        .max_lod((MIP_LEVELS - 1) as f32),
                    None,
                )
                .map_err(|e| e.to_string())?;
            let sampler_linear = device
                .create_sampler(
                    &vk::SamplerCreateInfo::default()
                        .mag_filter(vk::Filter::LINEAR)
                        .min_filter(vk::Filter::LINEAR)
                        .mipmap_mode(vk::SamplerMipmapMode::NEAREST)
                        .address_mode_u(vk::SamplerAddressMode::CLAMP_TO_EDGE)
                        .address_mode_v(vk::SamplerAddressMode::CLAMP_TO_EDGE)
                        .address_mode_w(vk::SamplerAddressMode::CLAMP_TO_EDGE)
                        .max_lod(0.0),
                    None,
                )
                .map_err(|e| e.to_string())?;

            let mut r = Renderer {
                _entry: entry,
                instance,
                surface_loader,
                surface,
                pdev,
                device,
                queue,
                swap_loader,
                swapchain: vk::SwapchainKHR::null(),
                format,
                extent: vk::Extent2D::default(),
                images: Vec::new(),
                views: Vec::new(),
                depth: (
                    vk::Image::null(),
                    vk::DeviceMemory::null(),
                    vk::ImageView::null(),
                ),
                layout,
                set_layout,
                desc_pool,
                pipe_sky,
                pipe_portal,
                pipe_opaque,
                pipe_translucent,
                pipe_line,
                pipe_ui,
                pipe_gui_glint,
                pipe_gui_vignette,
                pipe_sky_alpha,
                pipe_sky_add,
                pipe_cloud_depth,
                pipe_cloud_color,
                pipe_gui,
                pipe_crack,
                pipe_label,
                pipe_hand,
                pipe_world_glint,
                pipe_additive,
                ui_tex: (
                    vk::Image::null(),
                    vk::DeviceMemory::null(),
                    vk::ImageView::null(),
                ),
                stars: (vk::Buffer::null(), vk::DeviceMemory::null(), 0),
                cloud_mesh: None,
                tile_updates: Vec::new(),
                pool,
                frames: Vec::new(),
                frame_index: 0,
                frame_no: 0,
                atlas: (
                    vk::Image::null(),
                    vk::DeviceMemory::null(),
                    vk::ImageView::null(),
                ),
                sampler,
                sampler_linear,
                index_buf: (vk::Buffer::null(), vk::DeviceMemory::null()),
                index_quads: 0,
                meshes: HashMap::new(),
                arena: Vec::new(),
                uploads: std::collections::VecDeque::new(),
                visible: Vec::new(),
                garbage: Vec::new(),
                garbage_ranges: Vec::new(),
                mem_props,
                wide_lines,
                needs_recreate: false,
                vsync: true,
                debug_renders: (0, 0),
                debug_rd: 8,
                sections_built: 0,
                mipmap_levels: MIP_LEVELS as i32 - 1,
                device_name,
                debug,
            };
            r.upload_atlas(atlas);
            r.upload_ui(atlas);
            r.ensure_indices(65536);
            r.create_stars();
            let size = window.inner_size();
            r.create_swapchain(size.width, size.height);

            // Per-frame resources
            let cmds = r
                .device
                .allocate_command_buffers(
                    &vk::CommandBufferAllocateInfo::default()
                        .command_pool(r.pool)
                        .level(vk::CommandBufferLevel::PRIMARY)
                        .command_buffer_count(FRAMES as u32),
                )
                .map_err(|e| e.to_string())?;
            // Two sets per frame: the camera's `Globals` and the second
            // anaglyph eye's.
            let layouts = [r.set_layout; 2 * FRAMES];
            let sets = r
                .device
                .allocate_descriptor_sets(
                    &vk::DescriptorSetAllocateInfo::default()
                        .descriptor_pool(r.desc_pool)
                        .set_layouts(&layouts),
                )
                .map_err(|e| e.to_string())?;
            let host =
                vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT;
            for i in 0..FRAMES {
                let ubo_size = std::mem::size_of::<Globals>() as u64;
                let (ubo, ubo_mem) =
                    r.create_buffer(ubo_size, vk::BufferUsageFlags::UNIFORM_BUFFER, host);
                let ubo_ptr = r
                    .device
                    .map_memory(ubo_mem, 0, ubo_size, vk::MemoryMapFlags::empty())
                    .unwrap() as *mut u8;
                let (ubo2, ubo2_mem) =
                    r.create_buffer(ubo_size, vk::BufferUsageFlags::UNIFORM_BUFFER, host);
                let ubo2_ptr = r
                    .device
                    .map_memory(ubo2_mem, 0, ubo_size, vk::MemoryMapFlags::empty())
                    .unwrap() as *mut u8;
                let (dynbuf, dyn_mem) =
                    r.create_buffer(DYN_SIZE, vk::BufferUsageFlags::VERTEX_BUFFER, host);
                let dyn_ptr = r
                    .device
                    .map_memory(dyn_mem, 0, DYN_SIZE, vk::MemoryMapFlags::empty())
                    .unwrap() as *mut u8;
                let (dyn2, dyn2_mem) =
                    r.create_buffer(DYN_SIZE, vk::BufferUsageFlags::VERTEX_BUFFER, host);
                let dyn2_ptr = r
                    .device
                    .map_memory(dyn2_mem, 0, DYN_SIZE, vk::MemoryMapFlags::empty())
                    .unwrap() as *mut u8;
                let (ui_buf, ui_mem) = r.create_buffer(
                    UI_BUF_INITIAL_SIZE,
                    vk::BufferUsageFlags::VERTEX_BUFFER,
                    host,
                );
                let ui_ptr = r
                    .device
                    .map_memory(ui_mem, 0, UI_BUF_INITIAL_SIZE, vk::MemoryMapFlags::empty())
                    .unwrap() as *mut u8;
                let (world_buf, world_mem) =
                    r.create_buffer(WORLD_BUF_SIZE, vk::BufferUsageFlags::VERTEX_BUFFER, host);
                let world_ptr = r
                    .device
                    .map_memory(world_mem, 0, WORLD_BUF_SIZE, vk::MemoryMapFlags::empty())
                    .unwrap() as *mut u8;
                let (mesh_stage, mesh_stage_mem) =
                    r.create_buffer(MESH_STAGE_SIZE, vk::BufferUsageFlags::TRANSFER_SRC, host);
                let mesh_stage_ptr = r
                    .device
                    .map_memory(
                        mesh_stage_mem,
                        0,
                        MESH_STAGE_SIZE,
                        vk::MemoryMapFlags::empty(),
                    )
                    .unwrap() as *mut u8;
                let ui_info = [vk::DescriptorImageInfo {
                    sampler: vk::Sampler::null(),
                    image_view: r.ui_tex.2,
                    image_layout: vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
                }];
                let (stage, stage_mem) =
                    r.create_buffer(STAGE_SIZE, vk::BufferUsageFlags::TRANSFER_SRC, host);
                let stage_ptr = r
                    .device
                    .map_memory(stage_mem, 0, STAGE_SIZE, vk::MemoryMapFlags::empty())
                    .unwrap() as *mut u8;
                let bi = [vk::DescriptorBufferInfo {
                    buffer: ubo,
                    offset: 0,
                    range: ubo_size,
                }];
                let bi2 = [vk::DescriptorBufferInfo {
                    buffer: ubo2,
                    offset: 0,
                    range: ubo_size,
                }];
                let ii = [vk::DescriptorImageInfo {
                    sampler: vk::Sampler::null(),
                    image_view: r.atlas.2,
                    image_layout: vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
                }];
                let si = [vk::DescriptorImageInfo {
                    sampler: r.sampler,
                    image_view: vk::ImageView::null(),
                    image_layout: vk::ImageLayout::UNDEFINED,
                }];
                let sl = [vk::DescriptorImageInfo {
                    sampler: r.sampler_linear,
                    image_view: vk::ImageView::null(),
                    image_layout: vk::ImageLayout::UNDEFINED,
                }];
                for (dst, buffer_info) in [(sets[2 * i], &bi[..]), (sets[2 * i + 1], &bi2[..])] {
                    let writes = [
                        vk::WriteDescriptorSet::default()
                            .dst_set(dst)
                            .dst_binding(0)
                            .descriptor_type(vk::DescriptorType::UNIFORM_BUFFER)
                            .buffer_info(buffer_info),
                        vk::WriteDescriptorSet::default()
                            .dst_set(dst)
                            .dst_binding(1)
                            .descriptor_type(vk::DescriptorType::SAMPLED_IMAGE)
                            .image_info(&ii),
                        vk::WriteDescriptorSet::default()
                            .dst_set(dst)
                            .dst_binding(2)
                            .descriptor_type(vk::DescriptorType::SAMPLER)
                            .image_info(&si),
                        vk::WriteDescriptorSet::default()
                            .dst_set(dst)
                            .dst_binding(3)
                            .descriptor_type(vk::DescriptorType::SAMPLED_IMAGE)
                            .image_info(&ui_info),
                        vk::WriteDescriptorSet::default()
                            .dst_set(dst)
                            .dst_binding(4)
                            .descriptor_type(vk::DescriptorType::SAMPLER)
                            .image_info(&sl),
                    ];
                    r.device.update_descriptor_sets(&writes, &[]);
                }
                let sem = vk::SemaphoreCreateInfo::default();
                r.frames.push(PerFrame {
                    cmd: cmds[i],
                    image_available: r.device.create_semaphore(&sem, None).unwrap(),
                    render_finished: r.device.create_semaphore(&sem, None).unwrap(),
                    fence: r
                        .device
                        .create_fence(
                            &vk::FenceCreateInfo::default().flags(vk::FenceCreateFlags::SIGNALED),
                            None,
                        )
                        .unwrap(),
                    ubo,
                    ubo_mem,
                    ubo_ptr,
                    ubo2,
                    ubo2_mem,
                    ubo2_ptr,
                    dynbuf,
                    dyn_mem,
                    dyn_ptr,
                    dyn2,
                    dyn2_mem,
                    dyn2_ptr,
                    stage,
                    stage_mem,
                    stage_ptr,
                    ui_buf,
                    ui_mem,
                    ui_ptr,
                    ui_size: UI_BUF_INITIAL_SIZE,
                    world_buf,
                    world_mem,
                    world_ptr,
                    mesh_stage,
                    mesh_stage_mem,
                    mesh_stage_ptr,
                    set: sets[2 * i],
                    set2: sets[2 * i + 1],
                });
            }
            Ok(r)
        }
    }

    fn one_shot(&self, f: impl FnOnce(vk::CommandBuffer)) {
        unsafe {
            let cmd = self
                .device
                .allocate_command_buffers(
                    &vk::CommandBufferAllocateInfo::default()
                        .command_pool(self.pool)
                        .level(vk::CommandBufferLevel::PRIMARY)
                        .command_buffer_count(1),
                )
                .unwrap()[0];
            self.device
                .begin_command_buffer(
                    cmd,
                    &vk::CommandBufferBeginInfo::default()
                        .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT),
                )
                .unwrap();
            f(cmd);
            self.device.end_command_buffer(cmd).unwrap();
            let cmds = [cmd];
            self.device
                .queue_submit(
                    self.queue,
                    &[vk::SubmitInfo::default().command_buffers(&cmds)],
                    vk::Fence::null(),
                )
                .unwrap();
            self.device.queue_wait_idle(self.queue).unwrap();
            self.device.free_command_buffers(self.pool, &cmds);
        }
    }

    fn upload_atlas(&mut self, atlas: &Atlas) {
        unsafe {
            let info = vk::ImageCreateInfo::default()
                .image_type(vk::ImageType::TYPE_2D)
                .format(vk::Format::R8G8B8A8_UNORM)
                .extent(vk::Extent3D {
                    width: ATLAS_SIZE,
                    height: ATLAS_SIZE,
                    depth: 1,
                })
                .mip_levels(MIP_LEVELS)
                .array_layers(1)
                .samples(vk::SampleCountFlags::TYPE_1)
                .tiling(vk::ImageTiling::OPTIMAL)
                .usage(vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::TRANSFER_DST)
                .initial_layout(vk::ImageLayout::UNDEFINED);
            let image = self.device.create_image(&info, None).unwrap();
            let req = self.device.get_image_memory_requirements(image);
            let mem =
                self.device
                    .allocate_memory(
                        &vk::MemoryAllocateInfo::default()
                            .allocation_size(req.size)
                            .memory_type_index(self.mem_type(
                                req.memory_type_bits,
                                vk::MemoryPropertyFlags::DEVICE_LOCAL,
                            )),
                        None,
                    )
                    .unwrap();
            self.device.bind_image_memory(image, mem, 0).unwrap();
            let mut all = Vec::new();
            let mut offsets = Vec::new();
            for m in &atlas.mips {
                offsets.push(all.len() as u64);
                all.extend_from_slice(m);
            }
            let host =
                vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT;
            let (sb, sm) =
                self.create_buffer(all.len() as u64, vk::BufferUsageFlags::TRANSFER_SRC, host);
            self.write_buffer(sm, &all);
            let range = vk::ImageSubresourceRange {
                aspect_mask: vk::ImageAspectFlags::COLOR,
                base_mip_level: 0,
                level_count: MIP_LEVELS,
                base_array_layer: 0,
                layer_count: 1,
            };
            let dev = &self.device;
            self.one_shot(|cmd| {
                let b1 = [vk::ImageMemoryBarrier2::default()
                    .old_layout(vk::ImageLayout::UNDEFINED)
                    .new_layout(vk::ImageLayout::TRANSFER_DST_OPTIMAL)
                    .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                    .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                    .image(image)
                    .subresource_range(range)
                    .dst_access_mask(vk::AccessFlags2::TRANSFER_WRITE)];
                dev.cmd_pipeline_barrier2(
                    cmd,
                    &vk::DependencyInfo::default().image_memory_barriers(&with_stages(
                        b1,
                        vk::PipelineStageFlags2::NONE,
                        vk::PipelineStageFlags2::TRANSFER,
                    )),
                );
                let regions: Vec<vk::BufferImageCopy> = (0..MIP_LEVELS)
                    .map(|l| {
                        vk::BufferImageCopy::default()
                            .buffer_offset(offsets[l as usize])
                            .image_subresource(vk::ImageSubresourceLayers {
                                aspect_mask: vk::ImageAspectFlags::COLOR,
                                mip_level: l,
                                base_array_layer: 0,
                                layer_count: 1,
                            })
                            .image_extent(vk::Extent3D {
                                width: ATLAS_SIZE >> l,
                                height: ATLAS_SIZE >> l,
                                depth: 1,
                            })
                    })
                    .collect();
                dev.cmd_copy_buffer_to_image(
                    cmd,
                    sb,
                    image,
                    vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                    &regions,
                );
                let b2 = [vk::ImageMemoryBarrier2::default()
                    .old_layout(vk::ImageLayout::TRANSFER_DST_OPTIMAL)
                    .new_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)
                    .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                    .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                    .image(image)
                    .subresource_range(range)
                    .src_access_mask(vk::AccessFlags2::TRANSFER_WRITE)
                    .dst_access_mask(vk::AccessFlags2::SHADER_READ)];
                dev.cmd_pipeline_barrier2(
                    cmd,
                    &vk::DependencyInfo::default().image_memory_barriers(&with_stages(
                        b2,
                        vk::PipelineStageFlags2::TRANSFER,
                        vk::PipelineStageFlags2::FRAGMENT_SHADER,
                    )),
                );
            });
            self.device.destroy_buffer(sb, None);
            self.device.free_memory(sm, None);
            let view = self
                .device
                .create_image_view(
                    &vk::ImageViewCreateInfo::default()
                        .image(image)
                        .view_type(vk::ImageViewType::TYPE_2D)
                        .format(vk::Format::R8G8B8A8_UNORM)
                        .subresource_range(range),
                    None,
                )
                .unwrap();
            self.atlas = (image, mem, view);
        }
    }

    /// Uploads the Unicode glyph cache region of the GUI sheet when
    /// `FontRenderer` loaded new glyphs.
    pub fn sync_glyphs(&mut self, atlas: &Atlas) {
        use super::atlas::{GLYPH_X, GLYPH_Y};
        let pixels = {
            let mut g = atlas.glyphs.lock().unwrap();
            if !g.dirty {
                return;
            }
            g.dirty = false;
            g.pixels.clone()
        };
        self.upload_ui_region(GLYPH_X, GLYPH_Y, 1024, 1024, &pixels);
    }

    /// Replaces a `w` x `h` RGBA region of the GUI sheet at (`x`, `y`).
    pub fn upload_ui_region(&mut self, x: u32, y: u32, w: u32, h: u32, pixels: &[u8]) {
        unsafe {
            let host =
                vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT;
            let (sb, sm) = self.create_buffer(
                pixels.len() as u64,
                vk::BufferUsageFlags::TRANSFER_SRC,
                host,
            );
            self.write_buffer(sm, pixels);
            let range = vk::ImageSubresourceRange {
                aspect_mask: vk::ImageAspectFlags::COLOR,
                base_mip_level: 0,
                level_count: 1,
                base_array_layer: 0,
                layer_count: 1,
            };
            let image = self.ui_tex.0;
            let dev = &self.device;
            self.one_shot(|cmd| {
                let b1 = [vk::ImageMemoryBarrier2::default()
                    .old_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)
                    .new_layout(vk::ImageLayout::TRANSFER_DST_OPTIMAL)
                    .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                    .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                    .image(image)
                    .subresource_range(range)
                    .src_access_mask(vk::AccessFlags2::SHADER_READ)
                    .dst_access_mask(vk::AccessFlags2::TRANSFER_WRITE)];
                dev.cmd_pipeline_barrier2(
                    cmd,
                    &vk::DependencyInfo::default().image_memory_barriers(&with_stages(
                        b1,
                        vk::PipelineStageFlags2::FRAGMENT_SHADER,
                        vk::PipelineStageFlags2::TRANSFER,
                    )),
                );
                let region = [vk::BufferImageCopy::default()
                    .image_subresource(vk::ImageSubresourceLayers {
                        aspect_mask: vk::ImageAspectFlags::COLOR,
                        mip_level: 0,
                        base_array_layer: 0,
                        layer_count: 1,
                    })
                    .image_offset(vk::Offset3D {
                        x: x as i32,
                        y: y as i32,
                        z: 0,
                    })
                    .image_extent(vk::Extent3D {
                        width: w,
                        height: h,
                        depth: 1,
                    })];
                dev.cmd_copy_buffer_to_image(
                    cmd,
                    sb,
                    image,
                    vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                    &region,
                );
                let b2 = [vk::ImageMemoryBarrier2::default()
                    .old_layout(vk::ImageLayout::TRANSFER_DST_OPTIMAL)
                    .new_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)
                    .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                    .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                    .image(image)
                    .subresource_range(range)
                    .src_access_mask(vk::AccessFlags2::TRANSFER_WRITE)
                    .dst_access_mask(vk::AccessFlags2::SHADER_READ)];
                dev.cmd_pipeline_barrier2(
                    cmd,
                    &vk::DependencyInfo::default().image_memory_barriers(&with_stages(
                        b2,
                        vk::PipelineStageFlags2::TRANSFER,
                        vk::PipelineStageFlags2::FRAGMENT_SHADER,
                    )),
                );
            });
            self.device.destroy_buffer(sb, None);
            self.device.free_memory(sm, None);
        }
    }

    /// Uploads the GUI sheet (no mipmaps).
    fn upload_ui(&mut self, atlas: &Atlas) {
        use super::atlas::UI_SIZE;
        unsafe {
            let info = vk::ImageCreateInfo::default()
                .image_type(vk::ImageType::TYPE_2D)
                .format(vk::Format::R8G8B8A8_UNORM)
                .extent(vk::Extent3D {
                    width: UI_SIZE,
                    height: UI_SIZE,
                    depth: 1,
                })
                .mip_levels(1)
                .array_layers(1)
                .samples(vk::SampleCountFlags::TYPE_1)
                .tiling(vk::ImageTiling::OPTIMAL)
                .usage(vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::TRANSFER_DST)
                .initial_layout(vk::ImageLayout::UNDEFINED);
            let image = self.device.create_image(&info, None).unwrap();
            let req = self.device.get_image_memory_requirements(image);
            let mem =
                self.device
                    .allocate_memory(
                        &vk::MemoryAllocateInfo::default()
                            .allocation_size(req.size)
                            .memory_type_index(self.mem_type(
                                req.memory_type_bits,
                                vk::MemoryPropertyFlags::DEVICE_LOCAL,
                            )),
                        None,
                    )
                    .unwrap();
            self.device.bind_image_memory(image, mem, 0).unwrap();
            let host =
                vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT;
            let (sb, sm) = self.create_buffer(
                atlas.ui.len() as u64,
                vk::BufferUsageFlags::TRANSFER_SRC,
                host,
            );
            self.write_buffer(sm, &atlas.ui);
            let range = vk::ImageSubresourceRange {
                aspect_mask: vk::ImageAspectFlags::COLOR,
                base_mip_level: 0,
                level_count: 1,
                base_array_layer: 0,
                layer_count: 1,
            };
            let dev = &self.device;
            self.one_shot(|cmd| {
                let b1 = [vk::ImageMemoryBarrier2::default()
                    .old_layout(vk::ImageLayout::UNDEFINED)
                    .new_layout(vk::ImageLayout::TRANSFER_DST_OPTIMAL)
                    .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                    .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                    .image(image)
                    .subresource_range(range)
                    .dst_access_mask(vk::AccessFlags2::TRANSFER_WRITE)];
                dev.cmd_pipeline_barrier2(
                    cmd,
                    &vk::DependencyInfo::default().image_memory_barriers(&with_stages(
                        b1,
                        vk::PipelineStageFlags2::NONE,
                        vk::PipelineStageFlags2::TRANSFER,
                    )),
                );
                let region = [vk::BufferImageCopy::default()
                    .image_subresource(vk::ImageSubresourceLayers {
                        aspect_mask: vk::ImageAspectFlags::COLOR,
                        mip_level: 0,
                        base_array_layer: 0,
                        layer_count: 1,
                    })
                    .image_extent(vk::Extent3D {
                        width: UI_SIZE,
                        height: UI_SIZE,
                        depth: 1,
                    })];
                dev.cmd_copy_buffer_to_image(
                    cmd,
                    sb,
                    image,
                    vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                    &region,
                );
                let b2 = [vk::ImageMemoryBarrier2::default()
                    .old_layout(vk::ImageLayout::TRANSFER_DST_OPTIMAL)
                    .new_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)
                    .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                    .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                    .image(image)
                    .subresource_range(range)
                    .src_access_mask(vk::AccessFlags2::TRANSFER_WRITE)
                    .dst_access_mask(vk::AccessFlags2::SHADER_READ)];
                dev.cmd_pipeline_barrier2(
                    cmd,
                    &vk::DependencyInfo::default().image_memory_barriers(&with_stages(
                        b2,
                        vk::PipelineStageFlags2::TRANSFER,
                        vk::PipelineStageFlags2::FRAGMENT_SHADER,
                    )),
                );
            });
            self.device.destroy_buffer(sb, None);
            self.device.free_memory(sm, None);
            let view = self
                .device
                .create_image_view(
                    &vk::ImageViewCreateInfo::default()
                        .image(image)
                        .view_type(vk::ImageViewType::TYPE_2D)
                        .format(vk::Format::R8G8B8A8_UNORM)
                        .subresource_range(range),
                    None,
                )
                .unwrap();
            self.ui_tex = (image, mem, view);
        }
    }

    /// `RenderGlobal.renderStars`: 1500 candidate quads from `Random(10842)`.
    fn create_stars(&mut self) {
        let mut r = crate::java::JavaRandom::new(10842);
        let mut verts: Vec<Vertex> = Vec::new();
        for _ in 0..1500 {
            let mut x = (r.next_float() * 2.0f32 - 1.0f32) as f64;
            let mut y = (r.next_float() * 2.0f32 - 1.0f32) as f64;
            let mut z = (r.next_float() * 2.0f32 - 1.0f32) as f64;
            let size = (0.15f32 + r.next_float() * 0.1f32) as f64;
            let mut d = x * x + y * y + z * z;
            if d < 1.0 && d > 0.01 {
                d = 1.0 / d.sqrt();
                x *= d;
                y *= d;
                z *= d;
                let (px, py, pz) = (x * 100.0, y * 100.0, z * 100.0);
                let a = x.atan2(z);
                let (sa, ca) = (a.sin(), a.cos());
                let b = (x * x + z * z).sqrt().atan2(y);
                let (sb, cb) = (b.sin(), b.cos());
                let rot = r.next_double() * std::f64::consts::PI * 2.0;
                let (sr, cr) = (rot.sin(), rot.cos());
                for k in 0..4i32 {
                    let e = ((k & 2) - 1) as f64 * size;
                    let f = (((k + 1) & 2) - 1) as f64 * size;
                    let g = e * cr - f * sr;
                    let h = f * cr + e * sr;
                    let i2 = g * sb;
                    let j = -g * cb;
                    let vx = j * sa - h * ca;
                    let vz = h * sa + j * ca;
                    verts.push(Vertex {
                        pos: [(px + vx) as f32, (py + i2) as f32, (pz + vz) as f32],
                        uv: [0.0; 2],
                        color: [255; 4],
                        light: [0; 4],
                    });
                }
            }
        }
        let host = vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT;
        let bytes = unsafe {
            std::slice::from_raw_parts(
                verts.as_ptr() as *const u8,
                verts.len() * std::mem::size_of::<Vertex>(),
            )
        };
        let (buf, mem) = self.create_buffer(
            bytes.len() as u64,
            vk::BufferUsageFlags::VERTEX_BUFFER,
            host,
        );
        self.write_buffer(mem, bytes);
        self.stars = (buf, mem, (verts.len() / 4) as u32);
    }

    /// Replaces the cloud layer mesh (quads in `Vertex` format).
    pub fn set_clouds(&mut self, verts: &[Vertex]) {
        if let Some((b, m, _)) = self.cloud_mesh.take() {
            self.garbage.push((self.frame_no, b, m));
        }
        if verts.is_empty() {
            return;
        }
        self.ensure_indices((verts.len() / 4) as u32);
        let host = vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT;
        let bytes = unsafe {
            std::slice::from_raw_parts(
                verts.as_ptr() as *const u8,
                verts.len() * std::mem::size_of::<Vertex>(),
            )
        };
        let (buf, mem) = self.create_buffer(
            bytes.len() as u64,
            vk::BufferUsageFlags::VERTEX_BUFFER,
            host,
        );
        self.write_buffer(mem, bytes);
        self.cloud_mesh = Some((buf, mem, (verts.len() / 4) as u32));
    }

    /// Queues a new frame of an animated tile; applied at the next frame.
    pub fn queue_tile_update(&mut self, u: TileUpdate) {
        // Only the newest frame of a tile matters.
        self.tile_updates.retain(|t| t.x != u.x || t.y != u.y);
        self.tile_updates.push(u);
    }

    fn ensure_indices(&mut self, quads: u32) {
        if quads <= self.index_quads {
            return;
        }
        let quads = quads.next_power_of_two();
        let mut data: Vec<u32> = Vec::with_capacity(quads as usize * 6);
        for q in 0..quads {
            let b = q * 4;
            data.extend_from_slice(&[b, b + 1, b + 2, b, b + 2, b + 3]);
        }
        let host = vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT;
        let (buf, mem) = self.create_buffer(
            data.len() as u64 * 4,
            vk::BufferUsageFlags::INDEX_BUFFER,
            host,
        );
        let bytes =
            unsafe { std::slice::from_raw_parts(data.as_ptr() as *const u8, data.len() * 4) };
        self.write_buffer(mem, bytes);
        if self.index_buf.0 != vk::Buffer::null() {
            self.garbage
                .push((self.frame_no, self.index_buf.0, self.index_buf.1));
        }
        self.index_buf = (buf, mem);
        self.index_quads = quads;
    }

    fn destroy_swapchain_views(&mut self) {
        unsafe {
            for &v in &self.views {
                self.device.destroy_image_view(v, None);
            }
            self.views.clear();
            if self.depth.0 != vk::Image::null() {
                self.device.destroy_image_view(self.depth.2, None);
                self.device.destroy_image(self.depth.0, None);
                self.device.free_memory(self.depth.1, None);
                self.depth = (
                    vk::Image::null(),
                    vk::DeviceMemory::null(),
                    vk::ImageView::null(),
                );
            }
        }
    }

    fn create_swapchain(&mut self, w: u32, h: u32) {
        unsafe {
            self.device.device_wait_idle().unwrap();
            self.destroy_swapchain_views();
            let caps = self
                .surface_loader
                .get_physical_device_surface_capabilities(self.pdev, self.surface)
                .unwrap();
            let extent = if caps.current_extent.width != u32::MAX {
                caps.current_extent
            } else {
                vk::Extent2D {
                    width: w.clamp(caps.min_image_extent.width, caps.max_image_extent.width),
                    height: h.clamp(caps.min_image_extent.height, caps.max_image_extent.height),
                }
            };
            self.extent = extent;
            if extent.width == 0 || extent.height == 0 {
                return;
            }
            let mut count = caps.min_image_count + 1;
            if caps.max_image_count > 0 {
                count = count.min(caps.max_image_count);
            }
            let old = self.swapchain;
            // Display.setVSyncEnabled: without it frames are shown as soon as
            // they are finished (tearing allowed), as LWJGL does.
            let modes = self
                .surface_loader
                .get_physical_device_surface_present_modes(self.pdev, self.surface)
                .unwrap_or_default();
            let present_mode = if self.vsync {
                vk::PresentModeKHR::FIFO
            } else if modes.contains(&vk::PresentModeKHR::IMMEDIATE) {
                vk::PresentModeKHR::IMMEDIATE
            } else if modes.contains(&vk::PresentModeKHR::MAILBOX) {
                vk::PresentModeKHR::MAILBOX
            } else {
                vk::PresentModeKHR::FIFO
            };
            let info = vk::SwapchainCreateInfoKHR::default()
                .surface(self.surface)
                .min_image_count(count)
                .image_format(self.format.format)
                .image_color_space(self.format.color_space)
                .image_extent(extent)
                .image_array_layers(1)
                .image_usage(
                    vk::ImageUsageFlags::COLOR_ATTACHMENT
                        | (caps.supported_usage_flags & vk::ImageUsageFlags::TRANSFER_SRC),
                )
                .image_sharing_mode(vk::SharingMode::EXCLUSIVE)
                .pre_transform(caps.current_transform)
                .composite_alpha(vk::CompositeAlphaFlagsKHR::OPAQUE)
                .present_mode(present_mode)
                .clipped(true)
                .old_swapchain(old);
            self.swapchain = self.swap_loader.create_swapchain(&info, None).unwrap();
            if old != vk::SwapchainKHR::null() {
                self.swap_loader.destroy_swapchain(old, None);
            }
            self.images = self
                .swap_loader
                .get_swapchain_images(self.swapchain)
                .unwrap();
            // Depth
            let dinfo = vk::ImageCreateInfo::default()
                .image_type(vk::ImageType::TYPE_2D)
                .format(DEPTH_FORMAT)
                .extent(vk::Extent3D {
                    width: extent.width,
                    height: extent.height,
                    depth: 1,
                })
                .mip_levels(1)
                .array_layers(1)
                .samples(vk::SampleCountFlags::TYPE_1)
                .tiling(vk::ImageTiling::OPTIMAL)
                .usage(vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT);
            let dimg = self.device.create_image(&dinfo, None).unwrap();
            let req = self.device.get_image_memory_requirements(dimg);
            let dmem =
                self.device
                    .allocate_memory(
                        &vk::MemoryAllocateInfo::default()
                            .allocation_size(req.size)
                            .memory_type_index(self.mem_type(
                                req.memory_type_bits,
                                vk::MemoryPropertyFlags::DEVICE_LOCAL,
                            )),
                        None,
                    )
                    .unwrap();
            self.device.bind_image_memory(dimg, dmem, 0).unwrap();
            let drange = vk::ImageSubresourceRange {
                aspect_mask: vk::ImageAspectFlags::DEPTH,
                base_mip_level: 0,
                level_count: 1,
                base_array_layer: 0,
                layer_count: 1,
            };
            let dview = self
                .device
                .create_image_view(
                    &vk::ImageViewCreateInfo::default()
                        .image(dimg)
                        .view_type(vk::ImageViewType::TYPE_2D)
                        .format(DEPTH_FORMAT)
                        .subresource_range(drange),
                    None,
                )
                .unwrap();
            self.depth = (dimg, dmem, dview);
            let crange = vk::ImageSubresourceRange {
                aspect_mask: vk::ImageAspectFlags::COLOR,
                base_mip_level: 0,
                level_count: 1,
                base_array_layer: 0,
                layer_count: 1,
            };
            for &img in &self.images {
                let v = self
                    .device
                    .create_image_view(
                        &vk::ImageViewCreateInfo::default()
                            .image(img)
                            .view_type(vk::ImageViewType::TYPE_2D)
                            .format(self.format.format)
                            .subresource_range(crange),
                        None,
                    )
                    .unwrap();
                self.views.push(v);
            }
            self.needs_recreate = false;
        }
    }

    pub fn resize(&mut self) {
        self.needs_recreate = true;
    }

    /// `GameSettings.mipmapLevels` (0..4): `GL_TEXTURE_MAX_LEVEL` of the
    /// block atlas; 0 samples the full-size texture only.
    pub fn set_mipmap_levels(&mut self, levels: i32) {
        let levels = levels.clamp(0, MIP_LEVELS as i32 - 1);
        if levels == self.mipmap_levels {
            return;
        }
        self.mipmap_levels = levels;
        unsafe {
            self.device.device_wait_idle().unwrap();
            let sampler = self
                .device
                .create_sampler(
                    &vk::SamplerCreateInfo::default()
                        .mag_filter(vk::Filter::NEAREST)
                        .min_filter(vk::Filter::NEAREST)
                        .mipmap_mode(vk::SamplerMipmapMode::LINEAR)
                        .address_mode_u(vk::SamplerAddressMode::CLAMP_TO_EDGE)
                        .address_mode_v(vk::SamplerAddressMode::CLAMP_TO_EDGE)
                        .address_mode_w(vk::SamplerAddressMode::CLAMP_TO_EDGE)
                        .max_lod(levels as f32),
                    None,
                )
                .unwrap();
            let si = [vk::DescriptorImageInfo {
                sampler,
                image_view: vk::ImageView::null(),
                image_layout: vk::ImageLayout::UNDEFINED,
            }];
            for f in &self.frames {
                let w = [vk::WriteDescriptorSet::default()
                    .dst_set(f.set)
                    .dst_binding(2)
                    .descriptor_type(vk::DescriptorType::SAMPLER)
                    .image_info(&si)];
                self.device.update_descriptor_sets(&w, &[]);
            }
            self.device.destroy_sampler(self.sampler, None);
            self.sampler = sampler;
        }
    }

    pub fn set_vsync(&mut self, on: bool) {
        if self.vsync != on {
            self.vsync = on;
            self.needs_recreate = true;
        }
    }

    pub fn has_mesh(&self, key: (i32, i32)) -> bool {
        self.meshes.contains_key(&key)
    }

    pub fn mesh_count(&self) -> usize {
        self.meshes.len()
    }

    /// Render chunks built but not yet copied to the GPU.
    pub fn pending_uploads(&self) -> usize {
        self.uploads.len()
    }

    pub fn remove_mesh(&mut self, key: (i32, i32)) {
        if let Some(col) = self.meshes.remove(&key) {
            for s in col.secs {
                if s.verts() > 0 {
                    self.garbage_ranges
                        .push((self.frame_no, s.block, s.first, s.verts()));
                }
            }
            self.uploads.retain(|u| u.0 != key);
        }
    }

    /// Takes the rebuilt render chunks of a column; they replace the old
    /// ones as the staging buffer has room (see `flush_uploads`).
    pub fn upload_mesh(&mut self, mesh: ChunkMesh) {
        let key = (mesh.cx, mesh.cz);
        self.meshes.entry(key).or_default();
        for sec in mesh.sections {
            // only the newest build of a render chunk matters
            self.uploads.retain(|u| u.0 != key || u.1.sy != sec.sy);
            self.uploads.push_back((key, sec));
        }
    }

    fn arena_alloc(&mut self, n: u32) -> (u32, u32) {
        for (bi, b) in self.arena.iter_mut().enumerate() {
            if let Some(i) = b.free.iter().position(|&(_, len)| len >= n) {
                let (start, len) = b.free[i];
                if len == n {
                    b.free.remove(i);
                } else {
                    b.free[i] = (start + n, len - n);
                }
                return (bi as u32, start);
            }
        }
        let verts = ARENA_VERTS.max(n);
        let (buffer, memory) = self.create_buffer(
            verts as u64 * std::mem::size_of::<Vertex>() as u64,
            vk::BufferUsageFlags::VERTEX_BUFFER | vk::BufferUsageFlags::TRANSFER_DST,
            vk::MemoryPropertyFlags::DEVICE_LOCAL,
        );
        let mut free = Vec::new();
        if verts > n {
            free.push((n, verts - n));
        }
        self.arena.push(ArenaBlock {
            buffer,
            memory,
            free,
        });
        (self.arena.len() as u32 - 1, 0)
    }

    fn arena_free(&mut self, block: u32, first: u32, n: u32) {
        let free = &mut self.arena[block as usize].free;
        let i = free.partition_point(|&(s, _)| s < first);
        free.insert(i, (first, n));
        if i + 1 < free.len() && free[i].0 + free[i].1 == free[i + 1].0 {
            free[i].1 += free[i + 1].1;
            free.remove(i + 1);
        }
        if i > 0 && free[i - 1].0 + free[i - 1].1 == free[i].0 {
            free[i - 1].1 += free[i].1;
            free.remove(i);
        }
    }

    /// Copies queued render chunks into the arena through the staging buffer
    /// of this frame; the copies are recorded ahead of the render pass.
    unsafe fn flush_uploads(&mut self, cmd: vk::CommandBuffer, stage: vk::Buffer, ptr: *mut u8) {
        let vs = std::mem::size_of::<Vertex>();
        let mut staged = 0usize;
        let mut copied = false;
        let mut max_quads = 0u32;
        while let Some((_, sec)) = self.uploads.front() {
            let bytes = (sec.opaque.len() + sec.translucent.len()) * vs;
            if bytes > MESH_STAGE_SIZE as usize {
                self.uploads.pop_front();
                continue;
            }
            if staged + bytes > MESH_STAGE_SIZE as usize {
                break;
            }
            let (key, sec) = self.uploads.pop_front().unwrap();
            let Some(old) = self.meshes.get(&key).map(|c| c.secs[sec.sy as usize]) else {
                continue;
            };
            let mut new = GpuSection::default();
            if bytes > 0 {
                let (block, first) = self.arena_alloc((bytes / vs) as u32);
                std::ptr::copy_nonoverlapping(
                    sec.opaque.as_ptr() as *const u8,
                    ptr.add(staged),
                    sec.opaque.len() * vs,
                );
                std::ptr::copy_nonoverlapping(
                    sec.translucent.as_ptr() as *const u8,
                    ptr.add(staged + sec.opaque.len() * vs),
                    sec.translucent.len() * vs,
                );
                self.device.cmd_copy_buffer(
                    cmd,
                    stage,
                    self.arena[block as usize].buffer,
                    &[vk::BufferCopy {
                        src_offset: staged as u64,
                        dst_offset: first as u64 * vs as u64,
                        size: bytes as u64,
                    }],
                );
                staged += bytes;
                copied = true;
                new = GpuSection {
                    block,
                    first,
                    opaque_quads: (sec.opaque.len() / 4) as u32,
                    translucent_quads: (sec.translucent.len() / 4) as u32,
                };
                max_quads = max_quads.max(new.opaque_quads.max(new.translucent_quads));
            }
            self.meshes.get_mut(&key).unwrap().secs[sec.sy as usize] = new;
            self.sections_built += 1;
            if old.verts() > 0 {
                self.garbage_ranges
                    .push((self.frame_no, old.block, old.first, old.verts()));
            }
        }
        if copied {
            self.ensure_indices(max_quads);
            let mb = [vk::MemoryBarrier2::default()
                .src_access_mask(vk::AccessFlags2::TRANSFER_WRITE)
                .dst_access_mask(vk::AccessFlags2::VERTEX_ATTRIBUTE_READ)];
            self.device.cmd_pipeline_barrier2(
                cmd,
                &vk::DependencyInfo::default().memory_barriers(&with_stages(
                    mb,
                    vk::PipelineStageFlags2::TRANSFER,
                    vk::PipelineStageFlags2::VERTEX_INPUT,
                )),
            );
        }
    }

    fn collect_garbage(&mut self) {
        let now = self.frame_no;
        let mut i = 0;
        while i < self.garbage_ranges.len() {
            let (f, block, first, n) = self.garbage_ranges[i];
            if f + 3 <= now {
                self.garbage_ranges.swap_remove(i);
                self.arena_free(block, first, n);
            } else {
                i += 1;
            }
        }
        let dev = &self.device;
        self.garbage.retain(|&(f, b, m)| {
            if f + 3 <= now {
                unsafe {
                    dev.destroy_buffer(b, None);
                    dev.free_memory(m, None);
                }
                false
            } else {
                true
            }
        });
    }

    /// Called after the frame's previous submission has completed.
    fn ensure_ui_capacity(&mut self, frame: usize, required: u64) {
        if required <= self.frames[frame].ui_size {
            return;
        }
        let size = required.next_power_of_two();
        let flags = vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT;
        let (buffer, memory) = self.create_buffer(size, vk::BufferUsageFlags::VERTEX_BUFFER, flags);
        let f = &mut self.frames[frame];
        unsafe {
            let ptr = self
                .device
                .map_memory(memory, 0, size, vk::MemoryMapFlags::empty())
                .unwrap() as *mut u8;
            self.device.unmap_memory(f.ui_mem);
            self.device.destroy_buffer(f.ui_buf, None);
            self.device.free_memory(f.ui_mem, None);
            f.ui_buf = buffer;
            f.ui_mem = memory;
            f.ui_ptr = ptr;
            f.ui_size = size;
        }
    }

    /// Renders one frame. Returns false if nothing was presented.
    pub fn render(&mut self, frame: &Frame, window_size: (u32, u32)) -> bool {
        unsafe {
            if self.needs_recreate || self.extent.width == 0 || self.extent.height == 0 {
                if window_size.0 == 0 || window_size.1 == 0 {
                    return false;
                }
                self.create_swapchain(window_size.0, window_size.1);
                if self.extent.width == 0 || self.extent.height == 0 {
                    return false;
                }
            }
            self.frame_no += 1;
            self.collect_garbage();
            let need = (frame
                .dynamic
                .len()
                .max(frame.crack.len())
                .max(frame.hand.len())
                .max(frame.weather.len())
                .max(frame.glint.len())
                .max(frame.hand_glint.len())
                .max(frame.additive.len())
                / 4
                + 1) as u32;
            self.ensure_indices(need);
            let fi = self.frame_index;
            self.frame_index = (fi + 1) % FRAMES;
            let (
                cmd,
                fence,
                image_available,
                render_finished,
                set,
                set2,
                dynbuf,
                dyn_ptr,
                ubo_ptr,
                ubo2_ptr,
                dyn2,
                dyn2_ptr,
                stage,
                stage_ptr,
            ) = {
                let f = &self.frames[fi];
                (
                    f.cmd,
                    f.fence,
                    f.image_available,
                    f.render_finished,
                    f.set,
                    f.set2,
                    f.dynbuf,
                    f.dyn_ptr,
                    f.ubo_ptr,
                    f.ubo2_ptr,
                    f.dyn2,
                    f.dyn2_ptr,
                    f.stage,
                    f.stage_ptr,
                )
            };
            self.device
                .wait_for_fences(&[fence], true, u64::MAX)
                .unwrap();
            let ui_bytes = std::mem::size_of_val(frame.ui);
            self.ensure_ui_capacity(fi, ui_bytes as u64);
            let image_index = match self.swap_loader.acquire_next_image(
                self.swapchain,
                u64::MAX,
                image_available,
                vk::Fence::null(),
            ) {
                Ok((i, sub)) => {
                    if sub {
                        self.needs_recreate = true;
                    }
                    i
                }
                Err(vk::Result::ERROR_OUT_OF_DATE_KHR) => {
                    self.needs_recreate = true;
                    return false;
                }
                Err(e) => panic!("acquire_next_image: {e}"),
            };
            self.device.reset_fences(&[fence]).unwrap();
            std::ptr::copy_nonoverlapping(
                frame.globals as *const Globals as *const u8,
                ubo_ptr,
                std::mem::size_of::<Globals>(),
            );
            if let Some(g) = frame.anaglyph {
                std::ptr::copy_nonoverlapping(
                    g as *const Globals as *const u8,
                    ubo2_ptr,
                    std::mem::size_of::<Globals>(),
                );
            }

            // Dynamic geometry: selection box lines + crosshair quads.
            let mut dynv: Vec<[f32; 3]> = Vec::new();
            let mut outline_count = 0u32;
            if let Some(b) = frame.outline {
                let e = 0.002f32;
                let (x0, y0, z0, x1, y1, z1) = (
                    (b[0] - frame.cam[0]) as f32 - e,
                    (b[1] - frame.cam[1]) as f32 - e,
                    (b[2] - frame.cam[2]) as f32 - e,
                    (b[3] - frame.cam[0]) as f32 + e,
                    (b[4] - frame.cam[1]) as f32 + e,
                    (b[5] - frame.cam[2]) as f32 + e,
                );
                let c = [
                    [x0, y0, z0],
                    [x1, y0, z0],
                    [x1, y0, z1],
                    [x0, y0, z1],
                    [x0, y1, z0],
                    [x1, y1, z0],
                    [x1, y1, z1],
                    [x0, y1, z1],
                ];
                for (a, b) in [
                    (0, 1),
                    (1, 2),
                    (2, 3),
                    (3, 0),
                    (4, 5),
                    (5, 6),
                    (6, 7),
                    (7, 4),
                    (0, 4),
                    (1, 5),
                    (2, 6),
                    (3, 7),
                ] {
                    dynv.push(c[a]);
                    dynv.push(c[b]);
                }
                outline_count = 24;
            }
            let line_first = dynv.len() as u32;
            dynv.extend_from_slice(frame.fish_line);
            let line_count = dynv.len() as u32 - line_first;
            let hit_first = dynv.len() as u32;
            // room left for the crosshair; each box is 24 ends
            let room = (DYN_SIZE as usize / 12).saturating_sub(dynv.len() + 64) / 24 * 24;
            dynv.extend_from_slice(&frame.hitbox_lines[..frame.hitbox_lines.len().min(room)]);
            let hit_count = dynv.len() as u32 - hit_first;
            let cross_first = dynv.len() as u32;
            {
                let sx = 2.0 * frame.gui_scale / self.extent.width as f32;
                let sy = 2.0 * frame.gui_scale / self.extent.height as f32;
                let mut rect = |x0: f32, y0: f32, x1: f32, y1: f32| {
                    let (a, b, c, d) = (
                        [x0 * sx, y0 * sy, 0.0],
                        [x1 * sx, y0 * sy, 0.0],
                        [x1 * sx, y1 * sy, 0.0],
                        [x0 * sx, y1 * sy, 0.0],
                    );
                    dynv.extend_from_slice(&[a, b, c, a, c, d]);
                };
                // The 9x9 plus of icons.png, 1 GUI pixel thick.
                rect(-0.5, -4.5, 0.5, 4.5);
                rect(-4.5, -0.5, -0.5, 0.5);
                rect(0.5, -0.5, 4.5, 0.5);
            }
            let cross_count = dynv.len() as u32 - cross_first;
            std::ptr::copy_nonoverlapping(dynv.as_ptr() as *const u8, dyn_ptr, dynv.len() * 12);

            // Render chunks in view (`WorldRenderer.updateInFrustum`), nearest
            // first (`RenderSorter`).
            let planes = super::frustum_planes(&frame.globals.view_proj);
            let inside = |mn: [f32; 3], mx: [f32; 3]| super::box_in_frustum(&planes, mn, mx);
            let mut visible = std::mem::take(&mut self.visible);
            visible.clear();
            let (ccx, ccz) = (
                (frame.cam[0] / 16.0).floor() as i32,
                (frame.cam[2] / 16.0).floor() as i32,
            );
            let rd = self.debug_rd;
            let (mut drawn, mut clipped) = (0u32, 0u32);
            for (&(cx, cz), col) in &self.meshes {
                let in_grid = (cx - ccx).abs() <= rd && (cz - ccz).abs() <= rd;
                let o = [
                    ((cx * 16) as f64 - frame.cam[0]) as f32,
                    (0.0 - frame.cam[1]) as f32,
                    ((cz * 16) as f64 - frame.cam[2]) as f32,
                ];
                // plants lean a quarter of a block out of their chunk
                let e = 1.0f32;
                if !inside(
                    [o[0] - e, o[1] - e, o[2] - e],
                    [o[0] + 16.0 + e, o[1] + 256.0 + e, o[2] + 16.0 + e],
                ) {
                    if in_grid {
                        clipped += col.secs.iter().filter(|s| s.opaque_quads > 0).count() as u32;
                    }
                    continue;
                }
                for (sy, sec) in col.secs.iter().enumerate() {
                    if sec.verts() == 0 {
                        continue;
                    }
                    let y0 = o[1] + (sy * 16) as f32;
                    let seen = inside(
                        [o[0] - e, y0 - e, o[2] - e],
                        [o[0] + 16.0 + e, y0 + 16.0 + e, o[2] + 16.0 + e],
                    );
                    // RenderGlobal.renderSortedRenderers, pass 0: empty for
                    // the pass counts as skipped, then clipped, then drawn
                    if in_grid && sec.opaque_quads > 0 {
                        if seen {
                            drawn += 1;
                        } else {
                            clipped += 1;
                        }
                    }
                    if seen {
                        let (dx, dy, dz) = (o[0] + 8.0, y0 + 8.0, o[2] + 8.0);
                        visible.push(Visible {
                            dist: dx * dx + dy * dy + dz * dz,
                            origin: o,
                            sec: *sec,
                        });
                    }
                }
            }
            self.debug_renders = (drawn, clipped);
            visible.sort_unstable_by(|a, b| a.dist.total_cmp(&b.dist));

            // Sunrise / sunset glow: a fan from the zenith of the rotated frame
            // (glRotatef(90, X), glRotatef(0 or 180, Z), glRotatef(90, Z)).
            let mut fan_count = 0u32;
            if let Some((c, flip)) = frame.sunrise {
                let m = super::mul(
                    &super::mul(
                        &super::rot_x(90.0),
                        &super::rot_z(if flip { 180.0 } else { 0.0 }),
                    ),
                    &super::rot_z(90.0),
                );
                let tr = |p: [f32; 3]| {
                    let o = super::transform(&m, [p[0], p[1], p[2], 1.0]);
                    [o[0], o[1], o[2]]
                };
                let cb = |a: f32| {
                    [
                        (c[0] * 255.0) as u8,
                        (c[1] * 255.0) as u8,
                        (c[2] * 255.0) as u8,
                        (a * 255.0) as u8,
                    ]
                };
                let centre = Vertex {
                    pos: tr([0.0, 100.0, 0.0]),
                    uv: [0.0; 2],
                    color: cb(c[3]),
                    light: [0; 4],
                };
                let rim = |i: i32| {
                    let a = i as f32 * std::f32::consts::PI * 2.0 / 16.0;
                    let (s, co) = (crate::util::math::sin(a), crate::util::math::cos(a));
                    Vertex {
                        pos: tr([s * 120.0, co * 120.0, -co * 40.0 * c[3]]),
                        uv: [0.0; 2],
                        color: cb(0.0),
                        light: [0; 4],
                    }
                };
                let mut fan: Vec<Vertex> = Vec::with_capacity(48);
                for i in 0..16 {
                    fan.extend_from_slice(&[centre, rim(i), rim(i + 1)]);
                }
                std::ptr::copy_nonoverlapping(
                    fan.as_ptr() as *const u8,
                    dyn2_ptr,
                    fan.len() * std::mem::size_of::<Vertex>(),
                );
                fan_count = fan.len() as u32;
            }

            self.device
                .reset_command_buffer(cmd, vk::CommandBufferResetFlags::empty())
                .unwrap();
            self.device
                .begin_command_buffer(cmd, &vk::CommandBufferBeginInfo::default())
                .unwrap();
            let (mesh_stage, mesh_stage_ptr) =
                (self.frames[fi].mesh_stage, self.frames[fi].mesh_stage_ptr);
            self.flush_uploads(cmd, mesh_stage, mesh_stage_ptr);
            let dev = &self.device;

            // Animated tiles: copy the new frames into the atlas.
            if !self.tile_updates.is_empty() {
                let mut regions = Vec::new();
                let mut off = 0usize;
                for u in self.tile_updates.drain(..) {
                    let mut s = u.size;
                    for (level, px) in u.mips.iter().enumerate() {
                        if off + px.len() > STAGE_SIZE as usize {
                            break;
                        }
                        std::ptr::copy_nonoverlapping(px.as_ptr(), stage_ptr.add(off), px.len());
                        regions.push(
                            vk::BufferImageCopy::default()
                                .buffer_offset(off as u64)
                                .image_subresource(vk::ImageSubresourceLayers {
                                    aspect_mask: vk::ImageAspectFlags::COLOR,
                                    mip_level: level as u32,
                                    base_array_layer: 0,
                                    layer_count: 1,
                                })
                                .image_offset(vk::Offset3D {
                                    x: (u.x >> level) as i32,
                                    y: (u.y >> level) as i32,
                                    z: 0,
                                })
                                .image_extent(vk::Extent3D {
                                    width: s,
                                    height: s,
                                    depth: 1,
                                }),
                        );
                        off += px.len();
                        if s > 1 {
                            s /= 2;
                        }
                    }
                }
                let range = vk::ImageSubresourceRange {
                    aspect_mask: vk::ImageAspectFlags::COLOR,
                    base_mip_level: 0,
                    level_count: MIP_LEVELS,
                    base_array_layer: 0,
                    layer_count: 1,
                };
                let barrier = |old, new, sa, da| {
                    [vk::ImageMemoryBarrier2::default()
                        .old_layout(old)
                        .new_layout(new)
                        .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                        .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                        .image(self.atlas.0)
                        .subresource_range(range)
                        .src_access_mask(sa)
                        .dst_access_mask(da)]
                };
                dev.cmd_pipeline_barrier2(
                    cmd,
                    &vk::DependencyInfo::default().image_memory_barriers(&with_stages(
                        barrier(
                            vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
                            vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                            vk::AccessFlags2::SHADER_READ,
                            vk::AccessFlags2::TRANSFER_WRITE,
                        ),
                        vk::PipelineStageFlags2::FRAGMENT_SHADER,
                        vk::PipelineStageFlags2::TRANSFER,
                    )),
                );
                dev.cmd_copy_buffer_to_image(
                    cmd,
                    stage,
                    self.atlas.0,
                    vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                    &regions,
                );
                dev.cmd_pipeline_barrier2(
                    cmd,
                    &vk::DependencyInfo::default().image_memory_barriers(&with_stages(
                        barrier(
                            vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                            vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
                            vk::AccessFlags2::TRANSFER_WRITE,
                            vk::AccessFlags2::SHADER_READ,
                        ),
                        vk::PipelineStageFlags2::TRANSFER,
                        vk::PipelineStageFlags2::FRAGMENT_SHADER,
                    )),
                );
            }
            let fc = frame.globals.fog_color;
            let clears = [
                vk::ClearValue {
                    color: vk::ClearColorValue {
                        float32: [fc[0], fc[1], fc[2], 1.0],
                    },
                },
                vk::ClearValue {
                    depth_stencil: vk::ClearDepthStencilValue {
                        depth: 1.0,
                        stencil: 0,
                    },
                },
            ];
            let area = vk::Rect2D {
                offset: vk::Offset2D { x: 0, y: 0 },
                extent: self.extent,
            };
            // Vulkan 1.3 dynamic rendering. The swapchain image and the shared
            // depth buffer are cleared every frame, so their old contents are
            // discarded (UNDEFINED); the depth barrier also orders this frame's
            // depth writes after the previous frame's.
            let color_range = vk::ImageSubresourceRange {
                aspect_mask: vk::ImageAspectFlags::COLOR,
                base_mip_level: 0,
                level_count: 1,
                base_array_layer: 0,
                layer_count: 1,
            };
            let depth_tests = vk::PipelineStageFlags2::EARLY_FRAGMENT_TESTS
                | vk::PipelineStageFlags2::LATE_FRAGMENT_TESTS;
            dev.cmd_pipeline_barrier2(
                cmd,
                &vk::DependencyInfo::default().image_memory_barriers(&[
                    vk::ImageMemoryBarrier2::default()
                        .src_stage_mask(vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT)
                        .src_access_mask(vk::AccessFlags2::NONE)
                        .dst_stage_mask(vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT)
                        .dst_access_mask(vk::AccessFlags2::COLOR_ATTACHMENT_WRITE)
                        .old_layout(vk::ImageLayout::UNDEFINED)
                        .new_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)
                        .image(self.images[image_index as usize])
                        .subresource_range(color_range),
                    vk::ImageMemoryBarrier2::default()
                        .src_stage_mask(depth_tests)
                        .src_access_mask(vk::AccessFlags2::DEPTH_STENCIL_ATTACHMENT_WRITE)
                        .dst_stage_mask(depth_tests)
                        .dst_access_mask(
                            vk::AccessFlags2::DEPTH_STENCIL_ATTACHMENT_READ
                                | vk::AccessFlags2::DEPTH_STENCIL_ATTACHMENT_WRITE,
                        )
                        .old_layout(vk::ImageLayout::UNDEFINED)
                        .new_layout(vk::ImageLayout::DEPTH_ATTACHMENT_OPTIMAL)
                        .image(self.depth.0)
                        .subresource_range(vk::ImageSubresourceRange {
                            aspect_mask: vk::ImageAspectFlags::DEPTH,
                            ..color_range
                        }),
                ]),
            );
            let color_att = [vk::RenderingAttachmentInfo::default()
                .image_view(self.views[image_index as usize])
                .image_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)
                .load_op(vk::AttachmentLoadOp::CLEAR)
                .store_op(vk::AttachmentStoreOp::STORE)
                .clear_value(clears[0])];
            let depth_att = vk::RenderingAttachmentInfo::default()
                .image_view(self.depth.2)
                .image_layout(vk::ImageLayout::DEPTH_ATTACHMENT_OPTIMAL)
                .load_op(vk::AttachmentLoadOp::CLEAR)
                .store_op(vk::AttachmentStoreOp::DONT_CARE)
                .clear_value(clears[1]);
            dev.cmd_begin_rendering(
                cmd,
                &vk::RenderingInfo::default()
                    .render_area(area)
                    .layer_count(1)
                    .color_attachments(&color_att)
                    .depth_attachment(&depth_att),
            );
            dev.cmd_set_viewport(
                cmd,
                0,
                &[vk::Viewport {
                    x: 0.0,
                    y: 0.0,
                    width: self.extent.width as f32,
                    height: self.extent.height as f32,
                    min_depth: 0.0,
                    max_depth: 1.0,
                }],
            );
            dev.cmd_set_scissor(cmd, 0, &[area]);
            dev.cmd_set_line_width(cmd, 1.0);
            dev.cmd_bind_descriptor_sets(
                cmd,
                vk::PipelineBindPoint::GRAPHICS,
                self.layout,
                0,
                &[set],
                &[],
            );
            let stages = vk::ShaderStageFlags::VERTEX | vk::ShaderStageFlags::FRAGMENT;
            let push = |offset: [f32; 4], color: [f32; 4]| {
                let d = [offset, color];
                dev.cmd_push_constants(
                    cmd,
                    self.layout,
                    stages,
                    0,
                    std::slice::from_raw_parts(d.as_ptr() as *const u8, 32),
                );
            };
            push([0.0; 4], [0.0; 4]);

            let anaglyph = frame.anaglyph.is_some();
            let fields = if anaglyph { 2 } else { 1 };
            for pass in 0..fields {
                let field = if anaglyph { Some(pass) } else { None };
                let pipe = |p: &[vk::Pipeline; 3]| world_pipe(p, field);
                if pass > 0 {
                    // `EntityRenderer.renderWorld` clears each anaglyph field
                    // afresh: the colour of the first eye stays, the depth
                    // buffer starts over (lines 929-945).
                    dev.cmd_end_rendering(cmd);
                    let color_load = [vk::RenderingAttachmentInfo::default()
                        .image_view(self.views[image_index as usize])
                        .image_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)
                        .load_op(vk::AttachmentLoadOp::LOAD)
                        .store_op(vk::AttachmentStoreOp::STORE)];
                    let depth_clear = [vk::RenderingAttachmentInfo::default()
                        .image_view(self.depth.2)
                        .image_layout(vk::ImageLayout::DEPTH_ATTACHMENT_OPTIMAL)
                        .load_op(vk::AttachmentLoadOp::CLEAR)
                        .store_op(vk::AttachmentStoreOp::DONT_CARE)
                        .clear_value(clears[1])];
                    dev.cmd_begin_rendering(
                        cmd,
                        &vk::RenderingInfo::default()
                            .render_area(area)
                            .layer_count(1)
                            .color_attachments(&color_load)
                            .depth_attachment(&depth_clear[0]),
                    );
                    dev.cmd_set_viewport(
                        cmd,
                        0,
                        &[vk::Viewport {
                            x: 0.0,
                            y: 0.0,
                            width: self.extent.width as f32,
                            height: self.extent.height as f32,
                            min_depth: 0.0,
                            max_depth: 1.0,
                        }],
                    );
                    dev.cmd_set_scissor(cmd, 0, &[area]);
                    dev.cmd_set_line_width(cmd, 1.0);
                    dev.cmd_bind_descriptor_sets(
                        cmd,
                        vk::PipelineBindPoint::GRAPHICS,
                        self.layout,
                        0,
                        &[set2],
                        &[],
                    );
                }
                dev.cmd_bind_pipeline(cmd, vk::PipelineBindPoint::GRAPHICS, pipe(&self.pipe_sky));
                dev.cmd_draw(cmd, 3, 1, 0, 0);

                dev.cmd_bind_index_buffer(cmd, self.index_buf.0, 0, vk::IndexType::UINT32);
                if fan_count > 0 {
                    dev.cmd_bind_pipeline(
                        cmd,
                        vk::PipelineBindPoint::GRAPHICS,
                        pipe(&self.pipe_sky_alpha),
                    );
                    push([0.0; 4], [1.0; 4]);
                    dev.cmd_bind_vertex_buffers(cmd, 0, &[dyn2], &[0]);
                    dev.cmd_draw(cmd, fan_count, 1, 0, 0);
                }
                if frame.star_brightness > 0.0 && self.stars.2 > 0 {
                    let b = frame.star_brightness;
                    dev.cmd_bind_pipeline(
                        cmd,
                        vk::PipelineBindPoint::GRAPHICS,
                        pipe(&self.pipe_sky_add),
                    );
                    push([0.0, 0.0, 0.0, 2.0], [b, b, b, b]);
                    dev.cmd_bind_vertex_buffers(cmd, 0, &[self.stars.0], &[0]);
                    dev.cmd_draw_indexed(cmd, self.stars.2 * 6, 1, 0, 0, 0);
                }
                // Fancy clouds: depth first, then colour, so only the nearest
                // surface of the layer is blended.
                let draw_clouds = |c: &CloudDraw| {
                    if let Some((buf, _, quads)) = self.cloud_mesh {
                        dev.cmd_bind_vertex_buffers(cmd, 0, &[buf], &[0]);
                        push(
                            [c.offset[0], c.offset[1], c.offset[2], 0.0],
                            [c.color[0], c.color[1], c.color[2], 0.8],
                        );
                        dev.cmd_bind_pipeline(
                            cmd,
                            vk::PipelineBindPoint::GRAPHICS,
                            pipe(&self.pipe_cloud_depth),
                        );
                        dev.cmd_draw_indexed(cmd, quads * 6, 1, 0, 0, 0);
                        dev.cmd_bind_pipeline(
                            cmd,
                            vk::PipelineBindPoint::GRAPHICS,
                            pipe(&self.pipe_cloud_color),
                        );
                        dev.cmd_draw_indexed(cmd, quads * 6, 1, 0, 0, 0);
                    }
                };
                if let Some(c) = &frame.clouds {
                    if c.before_terrain {
                        draw_clouds(c);
                    }
                }
                dev.cmd_bind_pipeline(
                    cmd,
                    vk::PipelineBindPoint::GRAPHICS,
                    pipe(&self.pipe_opaque),
                );
                let mut bound = u32::MAX;
                for v in &visible {
                    let (o, s) = (v.origin, v.sec);
                    if s.opaque_quads > 0 {
                        if s.block != bound {
                            bound = s.block;
                            let b = self.arena[bound as usize].buffer;
                            dev.cmd_bind_vertex_buffers(cmd, 0, &[b], &[0]);
                        }
                        push([o[0], o[1], o[2], 0.0], [0.5, 0.0, 0.0, 0.0]);
                        dev.cmd_draw_indexed(cmd, s.opaque_quads * 6, 1, 0, s.first as i32, 0);
                    }
                }
                // Dropped items, then the crack overlay, all camera-relative quads.
                let vsz = std::mem::size_of::<Vertex>();
                let cap = WORLD_BUF_SIZE as usize / vsz;
                let n_dyn = frame.dynamic.len().min(cap);
                let n_crack = frame.crack.len().min(cap - n_dyn);
                let n_hand = frame.hand.len().min(cap - n_dyn - n_crack);
                let n_weather = frame.weather.len().min(cap - n_dyn - n_crack - n_hand);
                let n_portal = frame
                    .end_portals
                    .len()
                    .min(cap - n_dyn - n_crack - n_hand - n_weather);
                let n_label = frame
                    .labels
                    .len()
                    .min(cap - n_dyn - n_crack - n_hand - n_weather - n_portal);
                let wptr = self.frames[fi].world_ptr;
                let wbuf = self.frames[fi].world_buf;
                std::ptr::copy_nonoverlapping(
                    frame.dynamic.as_ptr() as *const u8,
                    wptr,
                    n_dyn * vsz,
                );
                std::ptr::copy_nonoverlapping(
                    frame.crack.as_ptr() as *const u8,
                    wptr.add(n_dyn * vsz),
                    n_crack * vsz,
                );
                std::ptr::copy_nonoverlapping(
                    frame.hand.as_ptr() as *const u8,
                    wptr.add((n_dyn + n_crack) * vsz),
                    n_hand * vsz,
                );
                std::ptr::copy_nonoverlapping(
                    frame.weather.as_ptr() as *const u8,
                    wptr.add((n_dyn + n_crack + n_hand) * vsz),
                    n_weather * vsz,
                );
                let portal_at = n_dyn + n_crack + n_hand + n_weather;
                std::ptr::copy_nonoverlapping(
                    frame.end_portals.as_ptr() as *const u8,
                    wptr.add(portal_at * vsz),
                    n_portal * vsz,
                );
                let label_at = portal_at + n_portal;
                std::ptr::copy_nonoverlapping(
                    frame.labels.as_ptr() as *const u8,
                    wptr.add(label_at * vsz),
                    n_label * vsz,
                );
                let glint_at = label_at + n_label;
                let n_glint = frame.glint.len().min(cap - glint_at);
                std::ptr::copy_nonoverlapping(
                    frame.glint.as_ptr() as *const u8,
                    wptr.add(glint_at * vsz),
                    n_glint * vsz,
                );
                let hglint_at = glint_at + n_glint;
                let n_hglint = frame.hand_glint.len().min(cap - hglint_at);
                std::ptr::copy_nonoverlapping(
                    frame.hand_glint.as_ptr() as *const u8,
                    wptr.add(hglint_at * vsz),
                    n_hglint * vsz,
                );
                let add_at = hglint_at + n_hglint;
                let n_add = frame.additive.len().min(cap - add_at);
                std::ptr::copy_nonoverlapping(
                    frame.additive.as_ptr() as *const u8,
                    wptr.add(add_at * vsz),
                    n_add * vsz,
                );
                if n_dyn >= 4 {
                    dev.cmd_bind_pipeline(
                        cmd,
                        vk::PipelineBindPoint::GRAPHICS,
                        pipe(&self.pipe_opaque),
                    );
                    push([0.0; 4], [0.0; 4]);
                    dev.cmd_bind_vertex_buffers(cmd, 0, &[wbuf], &[0]);
                    dev.cmd_draw_indexed(cmd, (n_dyn / 4) as u32 * 6, 1, 0, 0, 0);
                }
                if n_glint >= 4 {
                    dev.cmd_bind_pipeline(
                        cmd,
                        vk::PipelineBindPoint::GRAPHICS,
                        pipe(&self.pipe_world_glint),
                    );
                    push([0.0; 4], frame.glint_rect);
                    dev.cmd_bind_vertex_buffers(cmd, 0, &[wbuf], &[(glint_at * vsz) as u64]);
                    dev.cmd_draw_indexed(cmd, (n_glint / 4) as u32 * 6, 1, 0, 0, 0);
                }
                // Tile entity renderers after the entities (RenderEndPortal).
                if n_portal >= 4 {
                    dev.cmd_bind_pipeline(
                        cmd,
                        vk::PipelineBindPoint::GRAPHICS,
                        pipe(&self.pipe_portal),
                    );
                    push([0.0; 4], [0.0; 4]);
                    dev.cmd_bind_vertex_buffers(cmd, 0, &[wbuf], &[(portal_at * vsz) as u64]);
                    dev.cmd_draw_indexed(cmd, (n_portal / 4) as u32 * 6, 1, 0, 0, 0);
                }
                if n_crack >= 4 {
                    dev.cmd_bind_pipeline(
                        cmd,
                        vk::PipelineBindPoint::GRAPHICS,
                        pipe(&self.pipe_crack),
                    );
                    push([0.0; 4], [0.0; 4]);
                    dev.cmd_bind_vertex_buffers(cmd, 0, &[wbuf], &[(n_dyn * vsz) as u64]);
                    dev.cmd_draw_indexed(cmd, (n_crack / 4) as u32 * 6, 1, 0, 0, 0);
                }
                if outline_count > 0 {
                    dev.cmd_bind_pipeline(
                        cmd,
                        vk::PipelineBindPoint::GRAPHICS,
                        pipe(&self.pipe_line),
                    );
                    if self.wide_lines {
                        dev.cmd_set_line_width(cmd, 2.0);
                    }
                    push([0.0; 4], [0.0, 0.0, 0.0, 0.4]);
                    dev.cmd_bind_vertex_buffers(cmd, 0, &[dynbuf], &[0]);
                    dev.cmd_draw(cmd, outline_count, 1, 0, 0);
                }
                if line_count > 0 {
                    // RenderFish: GL_LINE_STRIP, setColorOpaque_I(0), width 1
                    dev.cmd_bind_pipeline(
                        cmd,
                        vk::PipelineBindPoint::GRAPHICS,
                        pipe(&self.pipe_line),
                    );
                    if self.wide_lines {
                        dev.cmd_set_line_width(cmd, 1.0);
                    }
                    push([0.0; 4], [0.0, 0.0, 0.0, 1.0]);
                    dev.cmd_bind_vertex_buffers(cmd, 0, &[dynbuf], &[0]);
                    dev.cmd_draw(cmd, line_count, 1, line_first, 0);
                }
                if hit_count > 0 {
                    // drawOutlinedBoundingBox(box, 16777215), line width 1
                    dev.cmd_bind_pipeline(
                        cmd,
                        vk::PipelineBindPoint::GRAPHICS,
                        pipe(&self.pipe_line),
                    );
                    if self.wide_lines {
                        dev.cmd_set_line_width(cmd, 1.0);
                    }
                    push([0.0; 4], [1.0, 1.0, 1.0, 1.0]);
                    dev.cmd_bind_vertex_buffers(cmd, 0, &[dynbuf], &[0]);
                    dev.cmd_draw(cmd, hit_count, 1, hit_first, 0);
                }
                dev.cmd_bind_pipeline(
                    cmd,
                    vk::PipelineBindPoint::GRAPHICS,
                    pipe(&self.pipe_translucent),
                );
                let mut bound = u32::MAX;
                for v in visible.iter().rev() {
                    let (o, s) = (v.origin, v.sec);
                    if s.translucent_quads > 0 {
                        if s.block != bound {
                            bound = s.block;
                            let b = self.arena[bound as usize].buffer;
                            dev.cmd_bind_vertex_buffers(cmd, 0, &[b], &[0]);
                        }
                        push([o[0], o[1], o[2], 0.0], [0.0; 4]);
                        dev.cmd_draw_indexed(
                            cmd,
                            s.translucent_quads * 6,
                            1,
                            0,
                            (s.first + s.opaque_quads * 4) as i32,
                            0,
                        );
                    }
                }
                if n_weather >= 4 {
                    push([0.0; 4], [0.0; 4]);
                    dev.cmd_bind_vertex_buffers(
                        cmd,
                        0,
                        &[wbuf],
                        &[((n_dyn + n_crack + n_hand) * vsz) as u64],
                    );
                    dev.cmd_draw_indexed(cmd, (n_weather / 4) as u32 * 6, 1, 0, 0, 0);
                }
                if n_add >= 4 {
                    dev.cmd_bind_pipeline(
                        cmd,
                        vk::PipelineBindPoint::GRAPHICS,
                        pipe(&self.pipe_additive),
                    );
                    push([0.0; 4], [0.0; 4]);
                    dev.cmd_bind_vertex_buffers(cmd, 0, &[wbuf], &[(add_at * vsz) as u64]);
                    dev.cmd_draw_indexed(cmd, (n_add / 4) as u32 * 6, 1, 0, 0, 0);
                }
                if let Some(c) = &frame.clouds {
                    if !c.before_terrain {
                        draw_clouds(c);
                    }
                }
                if n_label >= 4 {
                    dev.cmd_bind_pipeline(
                        cmd,
                        vk::PipelineBindPoint::GRAPHICS,
                        pipe(&self.pipe_label),
                    );
                    push([0.0; 4], [0.0; 4]);
                    dev.cmd_bind_vertex_buffers(cmd, 0, &[wbuf], &[(label_at * vsz) as u64]);
                    dev.cmd_draw_indexed(cmd, (n_label / 4) as u32 * 6, 1, 0, 0, 0);
                }
                // First-person hand: its own depth range (EntityRenderer.renderHand
                // clears the depth buffer first).
                if n_hand >= 4 {
                    let clear = [vk::ClearAttachment {
                        aspect_mask: vk::ImageAspectFlags::DEPTH,
                        color_attachment: 0,
                        clear_value: vk::ClearValue {
                            depth_stencil: vk::ClearDepthStencilValue {
                                depth: 1.0,
                                stencil: 0,
                            },
                        },
                    }];
                    let rect = [vk::ClearRect {
                        rect: area,
                        base_array_layer: 0,
                        layer_count: 1,
                    }];
                    dev.cmd_clear_attachments(cmd, &clear, &rect);
                    dev.cmd_bind_pipeline(
                        cmd,
                        vk::PipelineBindPoint::GRAPHICS,
                        pipe(&self.pipe_hand),
                    );
                    push([0.0, 0.0, 0.0, 1.0], [0.0; 4]);
                    dev.cmd_bind_index_buffer(cmd, self.index_buf.0, 0, vk::IndexType::UINT32);
                    dev.cmd_bind_vertex_buffers(
                        cmd,
                        0,
                        &[wbuf],
                        &[((n_dyn + n_crack) * vsz) as u64],
                    );
                    dev.cmd_draw_indexed(cmd, (n_hand / 4) as u32 * 6, 1, 0, 0, 0);
                    if n_hglint >= 4 {
                        dev.cmd_bind_pipeline(
                            cmd,
                            vk::PipelineBindPoint::GRAPHICS,
                            pipe(&self.pipe_world_glint),
                        );
                        push([0.0, 0.0, 0.0, 1.0], frame.glint_rect);
                        dev.cmd_bind_vertex_buffers(cmd, 0, &[wbuf], &[(hglint_at * vsz) as u64]);
                        dev.cmd_draw_indexed(cmd, (n_hglint / 4) as u32 * 6, 1, 0, 0, 0);
                    }
                }
            }
            if anaglyph {
                // The GUI is drawn once, over both eyes, with the full colour
                // mask again (`EntityRenderer` line 1103 resets it before the
                // overlay).
                dev.cmd_end_rendering(cmd);
                let color_load = [vk::RenderingAttachmentInfo::default()
                    .image_view(self.views[image_index as usize])
                    .image_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)
                    .load_op(vk::AttachmentLoadOp::LOAD)
                    .store_op(vk::AttachmentStoreOp::STORE)];
                let depth_load = [vk::RenderingAttachmentInfo::default()
                    .image_view(self.depth.2)
                    .image_layout(vk::ImageLayout::DEPTH_ATTACHMENT_OPTIMAL)
                    .load_op(vk::AttachmentLoadOp::LOAD)
                    .store_op(vk::AttachmentStoreOp::DONT_CARE)];
                dev.cmd_begin_rendering(
                    cmd,
                    &vk::RenderingInfo::default()
                        .render_area(area)
                        .layer_count(1)
                        .color_attachments(&color_load)
                        .depth_attachment(&depth_load[0]),
                );
                dev.cmd_set_viewport(
                    cmd,
                    0,
                    &[vk::Viewport {
                        x: 0.0,
                        y: 0.0,
                        width: self.extent.width as f32,
                        height: self.extent.height as f32,
                        min_depth: 0.0,
                        max_depth: 1.0,
                    }],
                );
                dev.cmd_set_scissor(cmd, 0, &[area]);
                dev.cmd_bind_descriptor_sets(
                    cmd,
                    vk::PipelineBindPoint::GRAPHICS,
                    self.layout,
                    0,
                    &[set],
                    &[],
                );
            }
            // GUI: positions are in scaled GUI pixels with the origin top-left.
            let ui_count = frame.ui.len();
            if ui_count > 0 {
                std::ptr::copy_nonoverlapping(
                    frame.ui.as_ptr() as *const u8,
                    self.frames[fi].ui_ptr,
                    ui_bytes,
                );
                dev.cmd_bind_pipeline(cmd, vk::PipelineBindPoint::GRAPHICS, self.pipe_gui);
                push(
                    [
                        2.0 * frame.gui_scale / self.extent.width as f32,
                        2.0 * frame.gui_scale / self.extent.height as f32,
                        0.0,
                        0.0,
                    ],
                    [1.0; 4],
                );
                dev.cmd_bind_vertex_buffers(cmd, 0, &[self.frames[fi].ui_buf], &[0]);
                // the glint ranges go through the additive pipeline, in order
                let scale = [
                    2.0 * frame.gui_scale / self.extent.width as f32,
                    2.0 * frame.gui_scale / self.extent.height as f32,
                    0.0,
                    0.0,
                ];
                let mut at = 0usize;
                let v0 = (frame.ui_vignette.0 as usize).min(ui_count);
                let vg = (frame.ui_vignette.1 as usize).min(ui_count);
                if vg > v0 {
                    // the water and fire overlays under it
                    if v0 > 0 {
                        dev.cmd_draw(cmd, v0 as u32, 1, 0, 0);
                    }
                    dev.cmd_bind_pipeline(
                        cmd,
                        vk::PipelineBindPoint::GRAPHICS,
                        self.pipe_gui_vignette,
                    );
                    push(scale, [1.0; 4]);
                    dev.cmd_draw(cmd, (vg - v0) as u32, 1, v0 as u32, 0);
                    dev.cmd_bind_pipeline(cmd, vk::PipelineBindPoint::GRAPHICS, self.pipe_gui);
                    push(scale, [1.0; 4]);
                    at = vg;
                }
                for &(a, b) in frame.ui_glint {
                    let (a, b) = ((a as usize).min(ui_count), (b as usize).min(ui_count));
                    if a > at {
                        dev.cmd_draw(cmd, (a - at) as u32, 1, at as u32, 0);
                    }
                    if b > a {
                        dev.cmd_bind_pipeline(
                            cmd,
                            vk::PipelineBindPoint::GRAPHICS,
                            self.pipe_gui_glint,
                        );
                        push(scale, frame.glint_rect);
                        dev.cmd_draw(cmd, (b - a) as u32, 1, a as u32, 0);
                        dev.cmd_bind_pipeline(cmd, vk::PipelineBindPoint::GRAPHICS, self.pipe_gui);
                        push(scale, [1.0; 4]);
                    }
                    at = b.max(at);
                }
                if ui_count > at {
                    dev.cmd_draw(cmd, (ui_count - at) as u32, 1, at as u32, 0);
                }
            }
            dev.cmd_bind_pipeline(cmd, vk::PipelineBindPoint::GRAPHICS, self.pipe_ui);
            push([0.0, 0.0, 0.0, 1.0], [1.0, 1.0, 1.0, 1.0]);
            dev.cmd_bind_vertex_buffers(cmd, 0, &[dynbuf], &[0]);
            if frame.crosshair {
                dev.cmd_draw(cmd, cross_count, 1, cross_first, 0);
            }
            dev.cmd_end_rendering(cmd);
            // Hand the finished image to the presentation engine.
            dev.cmd_pipeline_barrier2(
                cmd,
                &vk::DependencyInfo::default().image_memory_barriers(&[
                    vk::ImageMemoryBarrier2::default()
                        .src_stage_mask(vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT)
                        .src_access_mask(vk::AccessFlags2::COLOR_ATTACHMENT_WRITE)
                        .dst_stage_mask(vk::PipelineStageFlags2::NONE)
                        .dst_access_mask(vk::AccessFlags2::NONE)
                        .old_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)
                        .new_layout(vk::ImageLayout::PRESENT_SRC_KHR)
                        .image(self.images[image_index as usize])
                        .subresource_range(color_range),
                ]),
            );

            // Optional screenshot readback.
            let mut shot: Option<(vk::Buffer, vk::DeviceMemory)> = None;
            if frame.screenshot.is_some() {
                let size = self.extent.width as u64 * self.extent.height as u64 * 4;
                let host =
                    vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT;
                let (b, mem) = self.create_buffer(size, vk::BufferUsageFlags::TRANSFER_DST, host);
                let img = self.images[image_index as usize];
                let range = vk::ImageSubresourceRange {
                    aspect_mask: vk::ImageAspectFlags::COLOR,
                    base_mip_level: 0,
                    level_count: 1,
                    base_array_layer: 0,
                    layer_count: 1,
                };
                let bar = |old, new, sa, da| {
                    [vk::ImageMemoryBarrier2::default()
                        .old_layout(old)
                        .new_layout(new)
                        .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                        .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                        .image(img)
                        .subresource_range(range)
                        .src_access_mask(sa)
                        .dst_access_mask(da)]
                };
                dev.cmd_pipeline_barrier2(
                    cmd,
                    &vk::DependencyInfo::default().image_memory_barriers(&with_stages(
                        bar(
                            vk::ImageLayout::PRESENT_SRC_KHR,
                            vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
                            vk::AccessFlags2::COLOR_ATTACHMENT_WRITE,
                            vk::AccessFlags2::TRANSFER_READ,
                        ),
                        vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT,
                        vk::PipelineStageFlags2::TRANSFER,
                    )),
                );
                let region = [vk::BufferImageCopy::default()
                    .image_subresource(vk::ImageSubresourceLayers {
                        aspect_mask: vk::ImageAspectFlags::COLOR,
                        mip_level: 0,
                        base_array_layer: 0,
                        layer_count: 1,
                    })
                    .image_extent(vk::Extent3D {
                        width: self.extent.width,
                        height: self.extent.height,
                        depth: 1,
                    })];
                dev.cmd_copy_image_to_buffer(
                    cmd,
                    img,
                    vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
                    b,
                    &region,
                );
                dev.cmd_pipeline_barrier2(
                    cmd,
                    &vk::DependencyInfo::default().image_memory_barriers(&with_stages(
                        bar(
                            vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
                            vk::ImageLayout::PRESENT_SRC_KHR,
                            vk::AccessFlags2::TRANSFER_READ,
                            vk::AccessFlags2::empty(),
                        ),
                        vk::PipelineStageFlags2::TRANSFER,
                        vk::PipelineStageFlags2::NONE,
                    )),
                );
                shot = Some((b, mem));
            }
            dev.end_command_buffer(cmd).unwrap();

            let wait = [vk::SemaphoreSubmitInfo::default()
                .semaphore(image_available)
                .stage_mask(vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT)];
            let signal_info = [vk::SemaphoreSubmitInfo::default()
                .semaphore(render_finished)
                .stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)];
            let cmds = [vk::CommandBufferSubmitInfo::default().command_buffer(cmd)];
            dev.queue_submit2(
                self.queue,
                &[vk::SubmitInfo2::default()
                    .wait_semaphore_infos(&wait)
                    .command_buffer_infos(&cmds)
                    .signal_semaphore_infos(&signal_info)],
                fence,
            )
            .unwrap();
            let signal = [render_finished];

            if let (Some((b, mem)), Some(path)) = (shot, frame.screenshot.as_ref()) {
                dev.wait_for_fences(&[fence], true, u64::MAX).unwrap();
                let (w, h) = (self.extent.width, self.extent.height);
                let size = (w * h * 4) as usize;
                let p = dev
                    .map_memory(mem, 0, size as u64, vk::MemoryMapFlags::empty())
                    .unwrap() as *const u8;
                let src = std::slice::from_raw_parts(p, size);
                let mut rgb = Vec::with_capacity((w * h * 3) as usize);
                let bgr = self.format.format == vk::Format::B8G8R8A8_UNORM
                    || self.format.format == vk::Format::B8G8R8A8_SRGB;
                for px in src.chunks(4) {
                    if bgr {
                        rgb.extend_from_slice(&[px[2], px[1], px[0]]);
                    } else {
                        rgb.extend_from_slice(&[px[0], px[1], px[2]]);
                    }
                }
                dev.unmap_memory(mem);
                dev.destroy_buffer(b, None);
                dev.free_memory(mem, None);
                if let Ok(file) = std::fs::File::create(path) {
                    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), w, h);
                    enc.set_color(png::ColorType::Rgb);
                    enc.set_depth(png::BitDepth::Eight);
                    if let Ok(mut wr) = enc.write_header() {
                        let _ = wr.write_image_data(&rgb);
                    }
                }
            }

            self.visible = visible;
            let swapchains = [self.swapchain];
            let indices = [image_index];
            match self.swap_loader.queue_present(
                self.queue,
                &vk::PresentInfoKHR::default()
                    .wait_semaphores(&signal)
                    .swapchains(&swapchains)
                    .image_indices(&indices),
            ) {
                Ok(sub) => {
                    if sub {
                        self.needs_recreate = true;
                    }
                }
                Err(vk::Result::ERROR_OUT_OF_DATE_KHR) => self.needs_recreate = true,
                Err(e) => panic!("queue_present: {e}"),
            }
            true
        }
    }
}

/// Barriers built by the recording code carry layouts and access masks; this
/// adds the synchronization2 stage masks shared by one `cmd_pipeline_barrier2`.
trait StageMasks: Sized {
    fn stages(self, src: vk::PipelineStageFlags2, dst: vk::PipelineStageFlags2) -> Self;
}
impl StageMasks for vk::ImageMemoryBarrier2<'_> {
    fn stages(self, src: vk::PipelineStageFlags2, dst: vk::PipelineStageFlags2) -> Self {
        self.src_stage_mask(src).dst_stage_mask(dst)
    }
}
impl StageMasks for vk::MemoryBarrier2<'_> {
    fn stages(self, src: vk::PipelineStageFlags2, dst: vk::PipelineStageFlags2) -> Self {
        self.src_stage_mask(src).dst_stage_mask(dst)
    }
}
fn with_stages<T: StageMasks, const N: usize>(
    barriers: [T; N],
    src: vk::PipelineStageFlags2,
    dst: vk::PipelineStageFlags2,
) -> [T; N] {
    barriers.map(|b| b.stages(src, dst))
}

fn find_mem_type(
    props: &vk::PhysicalDeviceMemoryProperties,
    bits: u32,
    flags: vk::MemoryPropertyFlags,
) -> u32 {
    for i in 0..props.memory_type_count {
        if bits & (1 << i) != 0
            && props.memory_types[i as usize]
                .property_flags
                .contains(flags)
        {
            return i;
        }
    }
    panic!("no suitable Vulkan memory type");
}

impl Drop for Renderer {
    fn drop(&mut self) {
        unsafe {
            let _ = self.device.device_wait_idle();
            for (_, b, m) in self.garbage.drain(..) {
                self.device.destroy_buffer(b, None);
                self.device.free_memory(m, None);
            }
            self.meshes.clear();
            for b in self.arena.drain(..) {
                self.device.destroy_buffer(b.buffer, None);
                self.device.free_memory(b.memory, None);
            }
            for f in self.frames.drain(..) {
                self.device.destroy_semaphore(f.image_available, None);
                self.device.destroy_semaphore(f.render_finished, None);
                self.device.destroy_fence(f.fence, None);
                self.device.destroy_buffer(f.ubo, None);
                self.device.free_memory(f.ubo_mem, None);
                self.device.destroy_buffer(f.dynbuf, None);
                self.device.free_memory(f.dyn_mem, None);
                self.device.destroy_buffer(f.dyn2, None);
                self.device.free_memory(f.dyn2_mem, None);
                self.device.destroy_buffer(f.stage, None);
                self.device.free_memory(f.stage_mem, None);
                self.device.destroy_buffer(f.ubo2, None);
                self.device.free_memory(f.ubo2_mem, None);
                self.device.destroy_buffer(f.ui_buf, None);
                self.device.free_memory(f.ui_mem, None);
                self.device.destroy_buffer(f.world_buf, None);
                self.device.free_memory(f.world_mem, None);
                self.device.destroy_buffer(f.mesh_stage, None);
                self.device.free_memory(f.mesh_stage_mem, None);
            }
            self.destroy_swapchain_views();
            self.device.destroy_buffer(self.index_buf.0, None);
            self.device.free_memory(self.index_buf.1, None);
            self.device.destroy_image_view(self.atlas.2, None);
            self.device.destroy_image(self.atlas.0, None);
            self.device.free_memory(self.atlas.1, None);
            self.device.destroy_sampler(self.sampler, None);
            self.device.destroy_sampler(self.sampler_linear, None);
            self.device.destroy_image_view(self.ui_tex.2, None);
            self.device.destroy_image(self.ui_tex.0, None);
            self.device.free_memory(self.ui_tex.1, None);
            self.device.destroy_pipeline(self.pipe_gui, None);
            self.device.destroy_pipeline(self.pipe_ui, None);
            self.device.destroy_pipeline(self.pipe_gui_glint, None);
            self.device.destroy_pipeline(self.pipe_gui_vignette, None);
            self.device.destroy_buffer(self.stars.0, None);
            self.device.free_memory(self.stars.1, None);
            if let Some((b, m, _)) = self.cloud_mesh.take() {
                self.device.destroy_buffer(b, None);
                self.device.free_memory(m, None);
            }
            for pipes in [
                self.pipe_sky,
                self.pipe_opaque,
                self.pipe_translucent,
                self.pipe_line,
                self.pipe_sky_alpha,
                self.pipe_sky_add,
                self.pipe_cloud_depth,
                self.pipe_cloud_color,
                self.pipe_crack,
                self.pipe_hand,
                self.pipe_world_glint,
                self.pipe_additive,
                self.pipe_portal,
                self.pipe_label,
            ] {
                for p in pipes {
                    self.device.destroy_pipeline(p, None);
                }
            }
            self.device.destroy_pipeline_layout(self.layout, None);
            self.device
                .destroy_descriptor_set_layout(self.set_layout, None);
            self.device.destroy_descriptor_pool(self.desc_pool, None);
            self.device.destroy_command_pool(self.pool, None);
            if self.swapchain != vk::SwapchainKHR::null() {
                self.swap_loader.destroy_swapchain(self.swapchain, None);
            }
            self.device.destroy_device(None);
            self.surface_loader.destroy_surface(self.surface, None);
            if let Some((loader, m)) = self.debug.take() {
                loader.destroy_debug_utils_messenger(m, None);
            }
            self.instance.destroy_instance(None);
        }
    }
}
