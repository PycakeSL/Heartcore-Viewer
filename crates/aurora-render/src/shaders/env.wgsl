// Original copyright notices of the code this file ports or follows, from the
// Second Life viewer and Firestorm sources (indra/):
//   newview/app_settings/shaders/class1/deferred/deferredUtil.glsl
//     Copyright (C) 2007, Linden Research, Inc.
//     Copyright (c) 2018 Sascha Willems
//     originally LGPL 2.1 only, with parts under the MIT licence
//   newview/app_settings/shaders/class1/deferred/pbrterrainUtilF.glsl
//     Copyright (C) 2023, Linden Research, Inc.
//     Copyright © 2015 Inigo Quilez
//     originally LGPL 2.1 only, with parts under the MIT licence
//   newview/app_settings/shaders/class1/windlight/atmosphericsFuncs.glsl,
//   newview/app_settings/shaders/class1/deferred/cloudsF.glsl,
//   newview/app_settings/shaders/class1/deferred/cloudsV.glsl,
//   newview/app_settings/shaders/class3/deferred/hazeF.glsl,
//   newview/lldrawpoolterrain.cpp, newview/lldrawpoolterrain.h,
//   newview/lldrawpoolwater.cpp, newview/lldrawpoolwater.h,
//   newview/lldrawpoolwlsky.cpp, newview/lldrawpoolwlsky.h,
//   newview/llsurfacepatch.cpp, newview/llsurfacepatch.h,
//   newview/llterrainpaintmap.cpp, newview/llterrainpaintmap.h,
//   newview/llvosky.cpp, newview/llvosky.h, newview/llvowlsky.cpp,
//   newview/llvowlsky.h,
//   newview/app_settings/shaders/class1/deferred/moonF.glsl,
//   newview/app_settings/shaders/class1/deferred/pbrterrainF.glsl,
//   newview/app_settings/shaders/class1/deferred/pbrterrainV.glsl,
//   newview/pipeline.cpp, newview/pipeline.h,
//   newview/app_settings/shaders/class3/deferred/reflectionProbeF.glsl,
//   newview/app_settings/shaders/class1/deferred/skyF.glsl,
//   newview/app_settings/shaders/class3/deferred/softenLightF.glsl,
//   newview/app_settings/shaders/class1/deferred/starsF.glsl,
//   newview/app_settings/shaders/class1/deferred/sunDiscF.glsl,
//   newview/app_settings/shaders/class1/deferred/terrainF.glsl,
//   newview/app_settings/shaders/class1/deferred/terrainV.glsl,
//   newview/app_settings/shaders/class1/deferred/textureUtilV.glsl,
//   newview/app_settings/shaders/class3/environment/waterF.glsl,
//   newview/app_settings/shaders/class1/environment/waterV.glsl
//     Copyright (C) 2005-2024, Linden Research, Inc.
//     originally LGPL 2.1 only
// From PyKat Resident's Radiance Viewer, ported with the author's permission
// (indra/):
//   newview/rdwetdrip.cpp
//   newview/rdwatersplash.cpp
//     Copyright (C) 2026, Radiance Viewer contributors
//     originally LGPL 2.1 only
// Firestorm's changes to these sources: Copyright (C) The Phoenix Firestorm
// Project, Inc. Translated to Rust and modified by the Aurora Viewer
// contributors from October 2026 on (dates in the Git history). LGPL 2.1 code
// is distributed here under GPL-3.0-or-later.
// See NOTICE.md.

// The triplanar mapping of the PBR terrain follows, through Firestorm's
// pbrterrainUtilF.glsl, Inigo Quilez' example shader
// (https://www.shadertoy.com/view/MtsGWH), MIT License:
//
// Copyright (C) 2015 Inigo Quilez
//
// Permission is hereby granted, free of charge, to any person obtaining a copy
// of this software and associated documentation files (the "Software"), to deal
// in the Software without restriction, including without limitation the rights
// to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
// copies of the Software, and to permit persons to whom the Software is
// furnished to do so, subject to the following conditions:
//
// The above copyright notice and this permission notice shall be included in all
// copies or substantial portions of the Software.
//
// THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
// IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
// FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
// AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
// LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
// OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
// SOFTWARE.

// Sky, terrain and water. Concatenated after common.wgsl and object.wgsl.
//
// Water wave layering and fresnel follow the Second Life viewer's water
// shaders (class3/environment/waterF.glsl, class1/environment/waterV.glsl),
// Copyright (C) Linden Research, Inc., LGPL 2.1.

// ------------------------------------------------------------------- sky

struct SkyOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) ndc: vec2<f32>,
};

@vertex
fn vs_sky(@builtin(vertex_index) vi: u32) -> SkyOut {
    let x = f32((vi << 1u) & 2u);
    let y = f32(vi & 2u);
    var out: SkyOut;
    let p = vec2<f32>(x * 2.0 - 1.0, y * 2.0 - 1.0);
    // reverse-Z: far plane is 0
    out.clip = vec4<f32>(p, 0.0, 1.0);
    out.ndc = p;
    return out;
}

// ------------------------------------------------------------- night sky
//
// The stars of stars.rs: a catalogue sorted into the cells of a cube map,
// each star listed in every cell its point reaches, so that a pixel reads
// its own cell only. `frame.sky_stars` turns the region's directions into
// the catalogue's frame.

const STAR_FACE_CELLS: u32 = 24u;   // stars.rs FACE_CELLS
const STAR_CELL_TABLE: u32 = 3460u; // stars.rs CELL_TABLE
const STAR_MARGIN: f32 = 0.025;     // stars.rs MARGIN (radians)
// a cell holds about 6 stars, up to a few dozen in the Milky Way
const STAR_MAX_PER_CELL: u32 = 96u;
// the Milky Way's light at its brightest, and the size of its points
// (sigma, pixels)
const MW_GLOW: f32 = 0.12;
const MW_GRAIN_SIGMA: f32 = 0.6;
// the band's light left as a haze, the rest in points; points per lattice
// cell at the band's brightest; the floor of the points' mean (see milky_way)
const MW_HAZE: f32 = 0.45;
const MW_POINTS: f32 = 2.0;
const MW_POINT_MEAN_MIN: f32 = 0.6;

struct GpuStar {
    pos: vec4<f32>,   // unit direction, peak intensity
    color: vec4<f32>, // linear colour, point size (pixels)
};

// The Milky Way map (stars.rs MILKY_WAY_*): galactic longitude -180° to
// 180° across, latitude -MW_REACH to +MW_REACH down.
const MW_WIDTH: u32 = 2048u;
const MW_HEIGHT: u32 = 512u;
const MW_REACH: f32 = 0.785398163; // 45°

struct StarSky {
    cells: array<u32, 6920>, // 2 * STAR_CELL_TABLE: real sky, then the Legacy Viewer's
    stars: array<GpuStar>,
};

@group(0) @binding(24) var<storage, read> star_sky: StarSky;
// The Milky Way map (stars.rs milky_way_texels), MW_WIDTH x MW_HEIGHT, one
// packed texel per element (mw_texel)
@group(0) @binding(25) var milky_way_map: texture_2d<u32>;

// stars.rs cell_of
fn star_cell(q: vec3<f32>) -> u32 {
    let a = abs(q);
    var face: u32;
    var uv: vec2<f32>;
    var m: f32;
    if (a.x >= a.y && a.x >= a.z) {
        face = select(1u, 0u, q.x >= 0.0);
        uv = q.yz;
        m = a.x;
    } else if (a.y >= a.z) {
        face = select(3u, 2u, q.y >= 0.0);
        uv = q.xz;
        m = a.y;
    } else {
        face = select(5u, 4u, q.z >= 0.0);
        uv = q.xy;
        m = a.z;
    }
    let n = f32(STAR_FACE_CELLS);
    let c = vec2<u32>(clamp(floor((uv / max(m, 1e-20) * 0.5 + 0.5) * n), vec2<f32>(0.0), vec2<f32>(n - 1.0)));
    return face * STAR_FACE_CELLS * STAR_FACE_CELLS + c.y * STAR_FACE_CELLS + c.x;
}

// Pixel size of this pass: `frame.sky_star_pass` when set (the water and
// mirror reflections draw into smaller targets than `frame.screen`), else
// `frame.screen`.
fn sky_pass_pixel() -> vec2<f32> {
    if (frame.sky_star_pass.x > 0.0) {
        return frame.sky_star_pass.zw;
    }
    return frame.screen.zw;
}

fn sky_ray(ndc: vec2<f32>) -> vec3<f32> {
    let w = frame.inv_view_proj_rot * vec4<f32>(ndc, 0.5, 1.0);
    return normalize(w.xyz / w.w);
}

// How the region direction changes over one pixel of this pass, across and
// down, at `ndc`: the pixel's own footprint, so stars keep a round shape of
// the same size in pixels anywhere in the view and in off-centre photo
// tiles.
struct SkyFootprint {
    across: vec3<f32>,
    down: vec3<f32>,
};

fn sky_footprint(ndc: vec2<f32>, dir: vec3<f32>) -> SkyFootprint {
    let step = 2.0 * sky_pass_pixel();
    var f: SkyFootprint;
    f.across = sky_ray(ndc + vec2<f32>(step.x, 0.0)) - dir;
    f.down = sky_ray(ndc + vec2<f32>(0.0, step.y)) - dir;
    return f;
}

fn hash3(p: vec3<f32>) -> f32 {
    return fract(sin(dot(p, vec3<f32>(12.9898, 78.233, 37.719))) * 43758.5453);
}

// PCG hash of a lattice point (Jarzynski and Olano 2020, pcg3d): integer
// only, so it stays random far from the origin, unlike a sine hash.
fn pcg3(v0: vec3<u32>) -> vec3<u32> {
    var v = v0 * 1664525u + 1013904223u;
    v.x += v.y * v.z;
    v.y += v.z * v.x;
    v.z += v.x * v.y;
    v ^= v >> vec3<u32>(16u);
    v.x += v.y * v.z;
    v.y += v.z * v.x;
    v.z += v.x * v.y;
    return v;
}

// One texel of the Milky Way map: glow (square root of the light), grain
// (stars of V 6.5 to 9.5 per texel, x 16) and B-V colour (x 100), 0..255.
fn mw_texel(x: i32, y: i32) -> vec3<f32> {
    let xi = (x + i32(MW_WIDTH)) % i32(MW_WIDTH);
    let yi = clamp(y, 0, i32(MW_HEIGHT) - 1);
    let t = textureLoad(milky_way_map, vec2<i32>(xi, yi), 0).x;
    return vec3<f32>(f32(t & 255u), f32((t >> 8u) & 255u), f32((t >> 16u) & 255u));
}

// The map between texel centres (`uv` in texels, centres on the integers).
fn mw_bilinear(uv: vec2<f32>) -> vec3<f32> {
    let i = vec2<i32>(floor(uv));
    let f = uv - floor(uv);
    return mix(mix(mw_texel(i.x, i.y), mw_texel(i.x + 1, i.y), f.x), mix(mw_texel(i.x, i.y + 1), mw_texel(i.x + 1, i.y + 1), f.x), f.y);
}

// The chance that a lattice cell holds a point, from the map's light and its
// counted stars there.
fn mw_occupancy(t: vec3<f32>) -> f32 {
    let glow = (t.x / 255.0) * (t.x / 255.0);
    return 1.0 - exp(-(glow * MW_POINTS + t.y / 16.0 / 4.0));
}

// The Milky Way at catalogue direction `q` (J2000 equatorial), linear,
// from the map of the real stars too faint for the naked eye (stars.rs,
// Tycho-2): their glow, with its clouds and dark lanes, and their grain,
// faint points scattered as densely as the counted stars, fixed in the
// sky. `ax`, `ay`: the pixel's footprint across and down (catalogue
// frame), `pixel` its angle (radians).
fn milky_way(q: vec3<f32>, ax: vec3<f32>, ay: vec3<f32>, pixel: f32) -> vec3<f32> {
    // J2000 equatorial to galactic (IAU 1958, Hipparcos values; the same
    // rows as scripts/generate-star-catalog.py)
    let m0 = vec3<f32>(-0.0548756, -0.8734371, -0.4838350);
    let m1 = vec3<f32>(0.4941094, -0.4448296, 0.7469822);
    let m2 = vec3<f32>(-0.8676661, -0.1980764, 0.4559838);
    let g = vec3<f32>(dot(m0, q), dot(m1, q), dot(m2, q));
    let b = asin(clamp(g.z, -1.0, 1.0));
    if (abs(b) >= MW_REACH) {
        return vec3<f32>(0.0);
    }
    let l = atan2(g.y, g.x);
    // texel coordinates, centres on the integers
    let uv = vec2<f32>((l / 6.28318531 + 0.5) * f32(MW_WIDTH), (b / MW_REACH * 0.5 + 0.5) * f32(MW_HEIGHT)) - 0.5;
    let t = mw_bilinear(uv);
    if (t.x + t.y < 0.5) {
        return vec3<f32>(0.0);
    }
    let glow = (t.x / 255.0) * (t.x / 255.0);
    // dust reddens the light towards the centre; the eye sees little colour
    let warm = clamp((t.z / 100.0 - 0.45) / 0.9, 0.0, 1.0);
    let tint = mix(vec3<f32>(0.82, 0.88, 1.0), vec3<f32>(1.0, 0.87, 0.70), warm);
    let light = tint * glow * MW_GLOW;

    // The band is made of stars: part of its light stays a haze (the stars
    // too faint to tell apart), the rest is gathered into faint points on a
    // lattice fixed in the sky, two cells per texel each way, each holding a
    // star or none, as many as the map's light and its counted stars say at
    // the cell's centre (so every pixel that sees a point agrees whether it
    // is there). The points keep the band's mean light; where a pixel covers
    // more than a cell (wide views, reflection probes) they would shimmer,
    // and give way to that mean.
    let cell = MW_REACH * 2.0 / f32(MW_HEIGHT * 2u);
    let sparkle = 1.0 - smoothstep(0.8 * cell, 1.6 * cell, pixel);
    if (sparkle <= 0.0) {
        return light;
    }
    // the chance here, for the field's expected mean below
    let p = mw_occupancy(t);
    // the pixel's footprint along longitude (east) and latitude (north),
    // and back: a point's offset in pixels
    let east = vec3<f32>(-sin(l), cos(l), 0.0);
    let north = vec3<f32>(-sin(b) * cos(l), -sin(b) * sin(l), cos(b));
    let gx = vec3<f32>(dot(m0, ax), dot(m1, ax), dot(m2, ax));
    let gy = vec3<f32>(dot(m0, ay), dot(m1, ay), dot(m2, ay));
    let j = mat2x2<f32>(vec2<f32>(dot(east, gx), dot(north, gx)), vec2<f32>(dot(east, gy), dot(north, gy)));
    let det = j[0].x * j[1].y - j[1].x * j[0].y;
    if (abs(det) < 1e-20) {
        return light;
    }
    let inv = mat2x2<f32>(vec2<f32>(j[1].y, -j[0].y), vec2<f32>(-j[1].x, j[0].x)) * (1.0 / det);
    let c = uv * 2.0 + 0.5; // cell coordinates
    // the pixel's cell and its eight neighbours: a point of any other cell
    // is at least a cell away, where each point has faded to nothing
    // (`reach`), so none is cut off as the sky turns
    let base = vec2<i32>(floor(c)) - 1;
    let reach = cell * max(cos(b), 0.1) / max(pixel, 1e-9);
    var field = vec3<f32>(0.0);
    for (var k = 0; k < 9; k++) {
        let ci = base + vec2<i32>(k % 3, k / 3);
        let h = pcg3(vec3<u32>(u32((ci.x + i32(MW_WIDTH * 2u)) % i32(MW_WIDTH * 2u)), u32(ci.y + 4), 0x5717u));
        let r = vec3<f32>(h & vec3<u32>(0xffffu)) / 65535.0;
        // the cell's centre is at c = ci + 0.5, so uv = ci / 2
        if (r.z >= mw_occupancy(mw_bilinear(vec2<f32>(ci) * 0.5))) {
            continue;
        }
        let d = (vec2<f32>(ci) + r.xy - c) * vec2<f32>(cell * cos(b), cell);
        let px = inv * d;
        let r2 = dot(px, px) / (MW_GRAIN_SIGMA * MW_GRAIN_SIGMA);
        let fade = 1.0 - smoothstep(0.5 * reach, reach, sqrt(dot(px, px)));
        if (r2 < 9.0 && fade > 0.0) {
            // brightness: the faint ones the more numerous (star counts
            // grow about 2.5 times a magnitude over three magnitudes), mean 1
            let u = mix(0.0316, 1.0, f32(h.z >> 16u) / 65535.0);
            let w = 0.518 * pow(u, -0.6);
            // a little colour of its own, bluer or redder than the band
            let hue = f32((h.x >> 16u) & 255u) / 255.0 - 0.5;
            field += w * fade * exp(-0.5 * r2) * (vec3<f32>(1.0) + vec3<f32>(0.12, 0.0, -0.12) * hue);
        }
    }
    // the field's mean over a pixel: occupied cells per pixel times a
    // point's area (within its fade, about). The points are scaled by it, but
    // never by less than a floor, so that zooming in shows separate points
    // rather than ever brighter ones; the light the floor holds back stays as
    // haze, so the band keeps its mean light at every zoom.
    let cells = pixel * pixel / (cell * cell * max(cos(b), 0.1));
    let kept = 0.75 * reach / MW_GRAIN_SIGMA;
    let area = 6.2831853 * MW_GRAIN_SIGMA * MW_GRAIN_SIGMA * (1.0 - exp(-0.5 * kept * kept));
    let expected = p * area * cells;
    let mean = max(expected, MW_POINT_MEAN_MIN);
    let points = mix(vec3<f32>(1.0), field / mean + vec3<f32>(1.0 - expected / mean), sparkle);
    return light * (MW_HAZE + (1.0 - MW_HAZE) * points);
}

// Stars and Milky Way in region direction `d` (unit), linear, before the
// clouds' cover. `background` is the sky's own linear colour there: in the
// real sky a bright sky drowns them (twilight shows the brightest first,
// daylight none), where the Legacy Viewer adds its stars whatever the sky.
// LLDrawPoolWLSky::renderStarsDeferred passes the sky's star_brightness / 500, which starsF.glsl turns into
// smoothstep(0, 0.9, ...) * 32 on the star texture's alpha: full brightness
// from about 100, dimmer only below. The same curve, without the 32 times
// overdrive.
fn sky_stars(d: vec3<f32>, background: vec3<f32>, foot: SkyFootprint) -> vec3<f32> {
    let catalogue = frame.sky_stars[0].w;
    let gain = min(smoothstep(0.0, 0.9, frame.sky_misc.w / 500.0) * 8.0, 1.0);
    if (catalogue < 0.0 || gain <= 0.0 || d.z <= 0.0) {
        return vec3<f32>(0.0);
    }
    let q = vec3<f32>(dot(frame.sky_stars[0].xyz, d), dot(frame.sky_stars[1].xyz, d), dot(frame.sky_stars[2].xyz, d));
    let legacy = catalogue > 0.5;
    // atmospheric extinction: stars dim and vanish towards the horizon
    let airmass = 1.0 / (d.z + 0.025);
    let extinction = select(exp(-0.3 * (airmass - 1.0)), 1.0, legacy);
    let glow = dot(background, vec3<f32>(0.2126, 0.7152, 0.0722)) / 0.045;
    let glow2 = glow * glow;
    let glare = select(1.0 / (1.0 + glow2 * glow2), 1.0, legacy);
    // daylight, or right on the horizon: nothing would show
    if (gain * extinction * glare < 0.003) {
        return vec3<f32>(0.0);
    }
    // the pixel's footprint in the catalogue's frame
    let ax = vec3<f32>(dot(frame.sky_stars[0].xyz, foot.across), dot(frame.sky_stars[1].xyz, foot.across), dot(frame.sky_stars[2].xyz, foot.across));
    let ay = vec3<f32>(dot(frame.sky_stars[0].xyz, foot.down), dot(frame.sky_stars[1].xyz, foot.down), dot(frame.sky_stars[2].xyz, foot.down));
    let ax2 = max(dot(ax, ax), 1e-14);
    let ay2 = max(dot(ay, ay), 1e-14);
    let pixel = sqrt(max(ax2, ay2));
    let t = frame.camera_pos.w;
    let cell = select(0u, STAR_CELL_TABLE, legacy) + star_cell(q);
    let first = star_sky.cells[cell];
    let last = min(star_sky.cells[cell + 1u], first + STAR_MAX_PER_CELL);
    var sum = vec3<f32>(0.0);
    for (var i = first; i < last; i++) {
        let s = star_sky.stars[i];
        // the star's offset from this pixel, in this pass's pixels
        let off = s.pos.xyz - q;
        let px = dot(off, ax) / ax2;
        let py = dot(off, ay) / ay2;
        // the real stars' size is in pixels; the Legacy Viewer's is an
        // angle in the sky (stars.rs legacy_sigma), at least 0.75 px wide
        let sigma = select(s.color.w, max(s.color.w / pixel, 0.75), legacy);
        let r2 = (px * px + py * py) / (sigma * sigma);
        // stars are listed in the cells within STAR_MARGIN only: on coarse
        // targets (reflection probes) the widest points are cut there
        let reach = STAR_MARGIN / (pixel * sigma);
        let reach2 = reach * reach;
        // the bright stars' soft glow, four times wider (the eye's
        // scattering, as on a photograph of the sky)
        if (s.pos.w > 0.3 && r2 < min(144.0, reach2)) {
            sum += s.color.rgb * (s.pos.w - 0.3) * 0.05 * exp(-0.5 * r2 / 16.0);
        }
        if (r2 < min(9.0, reach2)) {
            // scintillation: slow and slight overhead, stronger low down
            // (the Legacy Viewer's stars flicker, starsF.glsl twinkle)
            let seed = hash3(floor(s.pos.xyz * 4096.0));
            let depth = select(mix(0.35, 0.05, clamp(d.z * 2.0, 0.0, 1.0)), 0.4, legacy);
            let wave = sin(t * (2.3 + 3.1 * seed) + seed * 40.0) * sin(t * (0.9 + 1.3 * seed) + seed * 17.0);
            sum += s.color.rgb * s.pos.w * exp(-0.5 * r2) * (1.0 + depth * wave);
        }
    }
    // Preferences › "Star brightness" (1 for the Legacy Viewer's stars)
    var col = sum * max(frame.sky_stars[2].w, 0.0);
    if (frame.sky_stars[1].w > 0.0) {
        col += milky_way(q, ax, ay, pixel) * frame.sky_stars[1].w;
    }
    return col * gain * extinction * glare;
}

// Texel of a heavenly body's texture in direction `dir`, as stored: rgb in the
// texture's sRGB, not premultiplied, a its alpha (0 outside the quad).
// `radius` is LLHeavenBody's disc radius (SUN_DISK_RADIUS 0.5, the moon 0.9
// of it). LLVOSky::updateHeavenlyBodyGeometry lays the quad at
// HEAVENLY_BODY_DIST with half sides HEAVENLY_BODY_DIST x 0.1 x radius x
// scale, wider and taller towards the horizon: as tangents, 0.1 x radius x
// scale x (1 + 0.3 (1 - z)) across and (1 + 0.2 (1 - z)) up.
fn body_disc(dir: vec3<f32>, body: vec3<f32>, radius: f32, scale: f32, slot: u32) -> vec4<f32> {
    let b = normalize(body);
    let low = 1.0 - b.z;
    let half_size = vec2<f32>(1.0 + low * 0.3, 1.0 + low * 0.2) * (0.1 * radius * scale);
    let mu = dot(dir, b);
    if (mu < 0.0) {
        return vec4<f32>(0.0);
    }
    var right = cross(b, vec3<f32>(0.0, 0.0, 1.0));
    if (dot(right, right) < 1e-6) {
        right = vec3<f32>(1.0, 0.0, 0.0);
    }
    right = normalize(right);
    let up = cross(right, b);
    let p = dir / mu - b;
    let uv = vec2<f32>(dot(p, right), -dot(p, up)) / half_size * 0.5 + vec2<f32>(0.5);
    if (any(uv < vec2<f32>(0.0)) || any(uv > vec2<f32>(1.0))) {
        return vec4<f32>(0.0);
    }
    return sample_tex_level(slot, uv, 0.0);
}

// Rainbow and 22° halo, port of skyF.glsl's rainbow() and halo22() (Second
// Life viewer, Copyright (C) Linden Research, Inc., LGPL 2.1). `d` is the
// cosine between the view and the light. The textures hold Second Life's
// coordinates, whose v runs up the image: sampled at 1 - v, with the repeat
// wrap the GL texture had.
fn sky_rainbow(d: f32) -> vec3<f32> {
    let moisture = frame.sky_optics.x;
    let slot = frame.sky_optics_tex.x;
    if (slot == 0u || moisture <= 0.0) {
        return vec3<f32>(0.0);
    }
    // the colors sit at v 0.175..0.25 (view nearly opposite the light);
    // above 0.25 the interior is stretched over the rest of the texture
    var v = clamp(-0.575 - d, 0.0, 1.0);
    v = clamp(v, 0.0, 0.25) + max(0.0, v - 0.25) * 4.2857;
    let rad = (frame.sky_optics.y - 5.0) / 1024.0;
    let t = sample_tex_level(slot, vec2<f32>(rad + 0.5, 1.0 - v), 0.0).rgb;
    return pow(t, vec3<f32>(1.8)) * moisture;
}

fn sky_halo(d: f32) -> vec3<f32> {
    let ice = frame.sky_optics.z;
    let slot = frame.sky_optics_tex.y;
    if (slot == 0u || ice <= 0.0) {
        return vec3<f32>(0.0);
    }
    let c = clamp(d, 0.1, 1.0);
    let v = sqrt(clamp(1.0 - c * c, 0.0, 1.0));
    return sample_tex_level(slot, vec2<f32>(0.0, 1.0 - v), 0.0).rgb * ice;
}

// The sky seen along a ray whose own footprint is not known (bent by the
// water, reflected): the size of the view's middle pixel, laid at right
// angles to the ray. The middle pixel's own axes would lie along a ray far
// from the view and draw its stars as dashes.
fn sky_full(dir: vec3<f32>) -> vec3<f32> {
    let centre = sky_ray(vec2<f32>(0.0));
    let middle = sky_footprint(vec2<f32>(0.0), centre);
    let d = normalize(dir);
    let side = select(vec3<f32>(0.0, 0.0, 1.0), vec3<f32>(1.0, 0.0, 0.0), abs(d.z) > 0.9);
    let u = normalize(cross(side, d));
    var foot: SkyFootprint;
    foot.across = u * length(middle.across);
    foot.down = cross(d, u) * length(middle.down);
    return sky_full_at(dir, foot);
}

fn sky_full_at(dir: vec3<f32>, foot: SkyFootprint) -> vec3<f32> {
    let d = normalize(dir);
    let a = atmos_eval(d, false);
    // skyF.glsl: added to the haze color before its x 2, under the clouds
    let haze = a.color + sky_rainbow(a.light_dot) + sky_halo(a.light_dot);
    var c = clamp(haze * 2.0, vec3<f32>(0.0), vec3<f32>(5.0));
    // Sun then moon over the haze, under the clouds, like
    // LLDrawPoolWLSky::renderHeavenlyBodies (lldrawpoolwlsky.cpp): plain alpha
    // blending (BT_ALPHA) of the texel as stored, in the same space as the
    // haze, so softenLightF's srgb_to_linear x sky_hdr_scale below applies to
    // both. sunDiscF.glsl draws the texel as it is; moonF.glsl scales its rgb
    // by the moon brightness, fades its alpha near the horizon and discards
    // alpha <= 2/255. Premultiplying in linear and adding the sun x 6 (moon at
    // 90 % opacity) blew soft halos out to a white disc with stepped rings and
    // a visible quad (#2782).
    var hidden = 0.0;
    let sd = normalize(frame.sky_sun.xyz);
    if (frame.tex_slots.y != 0u) {
        let s = body_disc(d, sd, 0.5, frame.sky_sun.w, frame.tex_slots.y);
        c = mix(c, s.rgb, s.a);
        // the Legacy Viewer's sun quad writes depth and hides every star
        // behind it, even where it is clear: here only as much as it covers
        hidden = s.a;
    }
    if (frame.tex_slots.z != 0u) {
        let md = normalize(frame.sky_moon.xyz);
        let m = body_disc(d, md, 0.45, frame.sky_moon.w, frame.tex_slots.z);
        if (m.a > 2.0 / 255.0) {
            let fade = select(1.0, clamp(md.z * md.z * 4.0, 0.0, 1.0), md.z > 0.0);
            c = mix(c, m.rgb * frame.sky_misc.z, m.a * fade);
            // SL-14113: the moon's kept texels write depth, the stars behind
            // them are hidden
            hidden = 1.0;
        }
    }
    // (frame.features.w: the main view's clouds are composited over the sky
    // by the volumetric layer, clouds.rs; the Legacy layer is skipped)
    var clouds = vec4<f32>(0.0);
    if (frame.features.w == 0u) {
        clouds = sky_clouds(d);
    }
    c = mix(c, clouds.rgb, clouds.a);
    var col = srgb_to_linear(c) * frame.sky_cloud_pd2.w;
    let cover = 1.0 - clouds.a;
    // stars and Milky Way (above) behind the clouds and the sun and moon
    col += sky_stars(d, col, foot) * (1.0 - hidden) * cover;
    if (frame.tex_slots.y == 0u) {
        let mu = dot(d, sd);
        let disk = smoothstep(0.99955, 0.9997, mu) * clamp(sd.z * 10.0 + 1.0, 0.0, 1.0);
        col += frame.sun_color.rgb * disk * 6.0 * cover;
    }
    return col;
}

// The volumetric clouds' weather map (clouds.rs), drawn when the sky's cloud
// parameters or the cloud texture change, never per frame. One tile of the
// map is one repeat of the cloud texture, as the Legacy layer's `alpha1`
// (sky_clouds) cuts its coverage from it: the same two taps (the texture,
// and the texture 16 times smaller as detail), the same cover shift from
// `cloud_shadow`. The scroll and the placement are applied by the trace.
// R: coverage, G: the share of the continuous sheet (0 for heaps, 1 for an
// overcast sky; the trace closes the sheet's gaps with it), B: the detail
// tap, which varies the cloud tops, A: unused.
const CLOUD_WEATHER_SIZE: f32 = 512.0;
const HEAP_KNEE: f32 = 0.4;
const HEAP_SLOPE: f32 = 0.2;

@fragment
fn fs_cloud_weather(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    if (frame.tex_slots.x == 0u) {
        return vec4<f32>(0.0);
    }
    // The map's v runs north over the layer (clouds.wgsl `weather_at`); the
    // flat layer's v runs south (`sky_clouds`, from the dome's texture
    // coordinates of LLVOWLSky::buildStripsBuffer and cloudsV.glsl), so the
    // texture is read at -v: the volumetric clouds lie the way the flat
    // layer does.
    let uv = pos.xy / CLOUD_WEATHER_SIZE * vec2<f32>(1.0, -1.0);
    let pd2 = frame.sky_cloud_pd2.xyz;
    let density = 2.0 * (frame.sky_sunlight.w - 0.25);
    let n1 = cloud_noise(uv) - 0.5;
    let detail = cloud_noise(uv * 8.0);
    let fine = n1 + (detail - 0.5) * pd2.z * 0.35;
    let wc0 = smoothstep(-0.05, 0.45, fine + density);
    // Two coverage channels (Haggstrom 2018): separate heaps from `wc0`, and
    // as the sky's cover passes one half a continuous sheet `wc1` whose own
    // light and dark patches (thin and thick places) give it structure.
    let gc = smoothstep(0.0, 1.0, saturate((frame.sky_sunlight.w - 0.1) / 0.56));
    let wc1 = 0.55 + 0.45 * smoothstep(-0.25, 0.25, fine);
    let sheet = saturate((gc - 0.5) * 2.0);
    // Until the sheet takes over the heaps never close up: above HEAP_KNEE
    // their cover rises at a fifth of the pace and tops out at 0.52 (a full
    // cover makes a slab of them), the gaps stay and fair heaps are untouched.
    let heaps = mix(min(wc0, HEAP_KNEE) + max(wc0 - HEAP_KNEE, 0.0) * HEAP_SLOPE, wc0, sheet);
    return vec4<f32>(mix(heaps, wc1, sheet), sheet, detail, 0.0);
}

fn sky_pixel(in: SkyOut) -> vec4<f32> {
    // from the camera, not region positions minus the camera: those rounded
    // differently each frame and the sky shook as it moved (#1059)
    let dir = sky_ray(in.ndc);
    // Under the rim of the dome a probe's capture has no sky: LLVOWLSky::calcPhi
    // ends the dome at pi/8 from its apex, and LLDrawPoolWLSky::renderDome
    // lowers it by the dome offset (about 5.4 degrees under the horizon by
    // default). The Legacy Viewer's captures draw the water there; Aurora's have
    // no water pass, so this stands in for the open sea around the terrain: the
    // sky in the mirror, by a Fresnel term. Haze here lit the sides of everything
    // outdoors; black left a band the Legacy Viewer does not have.
    if ((frame_light_mode_z() & PROBE_CAPTURE_DOME) != 0u) {
        let rim_up = 0.92387953 - frame.sky_misc.x;
        let d = normalize(dir);
        if (d.z < rim_up / sqrt(0.14644661 + rim_up * rim_up)) {
            let fresnel = 0.02 + 0.98 * pow(1.0 - min(abs(d.z), 1.0), 5.0);
            return vec4<f32>(sky_color(vec3<f32>(d.x, d.y, abs(d.z))) * fresnel, 1.0);
        }
    }
    var col = sky_full_at(dir, sky_footprint(in.ndc, dir));
    if (camera_underwater()) {
        let wf = water_fog_view(dir * 512.0, frame.water_normal.w);
        col = col * wf.transmission + wf.color;
    }
    return vec4<f32>(col, 1.0);
}

@fragment
fn fs_sky(in: SkyOut) -> @location(0) vec4<f32> {
    return sky_pixel(in);
}

@fragment
fn fs_sky_g(in: SkyOut) -> GOut {
    var o: GOut;
    o.color = sky_pixel(in);
    o.gbuf = vec4<f32>(0.5, 0.5, 1.0, 0.0);
    return o;
}

// --------------------------------------------------------------- terrain

// Classic terrain (four detail textures). The PBR terrain has its own
// stage (TerrainPbrOut, vs_terrain_pbr, fs_terrain_pbr): one shader each, so
// that textured regions keep the cost of the classic one (its varyings,
// implicit-gradient samples and registers).
struct TerrainOut {
    @invariant @builtin(position) clip: vec4<f32>,
    @location(0) world_pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) comp: f32,
    @location(4) @interpolate(flat) record: u32,
};

struct TerrainPbrOut {
    @invariant @builtin(position) clip: vec4<f32>,
    @location(0) world_pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) comp: f32,
    @location(4) @interpolate(flat) record: u32,
    @location(5) region_pos: vec3<f32>,
    @location(6) tangent0: vec4<f32>,
    @location(7) tangent1: vec4<f32>,
    @location(8) tangent2: vec4<f32>,
    @location(9) tangent3: vec4<f32>,
    @location(10) blend_noise: f32,
};

// textureUtilV.glsl terrain_tangent_space_transform, applied per vertex
// before interpolation, as pbrterrainV.glsl does for each of the four layers.
fn terrain_transform_tangent(rec: DrawRecord, n: vec3<f32>, raw: vec4<f32>) -> vec4<f32> {
    let scale_sign = sign(rec.uv_st.xy);
    var weights = vec2<f32>(cos(rec.params.x), sin(rec.params.x)) * scale_sign;
    weights.x += 1.0 - abs(sign(sign(weights.x) + 0.5 * sign(weights.y)));
    weights.y = -weights.y;
    let t = weights.x * raw.xyz + weights.y * raw.w * cross(n, raw.xyz);
    return vec4<f32>(normalize(t), raw.w * scale_sign.x * scale_sign.y);
}

@vertex
fn vs_terrain(in: VsIn) -> TerrainOut {
    let rec = records[in.instance];
    // The position of vs_depth, operation for operation: the depth prepass
    // draws the terrain with it, and without multisampling the scene pass
    // tests the terrain against that very depth. Computed in region
    // coordinates here, the depth differed by a rounding and patches of
    // terrain were rejected, showing the sky.
    let model = eye_model(rec, in);
    let morph = lip_delta(rec, in);
    let rest = vec4<f32>(in.pos + morph[0], 1.0);
    let ep = model * rest;
    var out: TerrainOut;
    out.clip = eye_clip(rec, ep);
    // (lighting, shadows and fog keep region coordinates)
    out.world_pos = ep.xyz + frame.eye.xyz;
    out.normal = vertex_normal(rec, in, morph[1]);
    // region metres; the composition in uv.x (world/terrain.rs build_chunk)
    out.uv = in.pos.xy;
    out.comp = in.uv.x;
    out.record = in.instance;
    return out;
}

@vertex
fn vs_terrain_pbr(in: VsIn) -> TerrainPbrOut {
    let rec = records[in.instance];
    // the position of vs_terrain, operation for operation (same prepass)
    let model = eye_model(rec, in);
    let morph = lip_delta(rec, in);
    let rest = vec4<f32>(in.pos + morph[0], 1.0);
    let ep = model * rest;
    var out: TerrainPbrOut;
    out.clip = eye_clip(rec, ep);
    out.world_pos = ep.xyz + frame.eye.xyz;
    out.normal = vertex_normal(rec, in, morph[1]);
    if (rec.legacy.w >= 0.0) {
        let raw = vec4<f32>(terrain_tangent(in.weights), in.normal.w);
        out.tangent0 = terrain_transform_tangent(records[rec.tex.x], out.normal, raw);
        out.tangent1 = terrain_transform_tangent(records[rec.tex.y], out.normal, raw);
        out.tangent2 = terrain_transform_tangent(records[rec.tex.z], out.normal, raw);
        out.tangent3 = terrain_transform_tangent(records[rec.tex.w], out.normal, raw);
    }
    out.uv = in.pos.xy;
    out.region_pos = in.pos;
    out.comp = in.uv.x;
    out.blend_noise = in.uv.y;
    out.record = in.instance;
    return out;
}

// IMG_ALPHA_GRAD (skins/default/textures/alpha_gradient.tga, Second Life
// viewer, Copyright (C) Linden Research, Inc., LGPL 2.1): 256 x 1 alpha
// ramp from 255 down to 0, slightly eased at both ends. Four 8-bit texels
// per word, first texel in the low byte.
const TERRAIN_ALPHA_RAMP: array<u32, 64> = array<u32, 64>(
    0xfdfdfeffu, 0xfbfbfbfcu, 0xf9f9fafau, 0xf6f6f7f7u, 0xf3f4f4f5u, 0xf0f1f1f2u, 0xedeeeeefu, 0xeaeaebecu,
    0xe6e7e7e8u, 0xe3e3e4e5u, 0xdfe0e1e2u, 0xdbdcdddfu, 0xd7d9d9dau, 0xd3d5d5d7u, 0xcfd0d2d3u, 0xcbcccdcfu,
    0xc7c8c9cau, 0xc2c3c5c6u, 0xbebfc0c1u, 0xb9babbbdu, 0xb5b6b7b9u, 0xb0b1b2b4u, 0xabacaeafu, 0xa7a8a9abu,
    0xa2a4a4a6u, 0x9d9ea0a1u, 0x989a9b9cu, 0x94959697u, 0x8f8f9193u, 0x8a8a8c8du, 0x84868788u, 0x80818283u,
    0x7b7b7d7eu, 0x7676787au, 0x70727374u, 0x6c6c6f6fu, 0x6768696au, 0x62636466u, 0x5d5e5f61u, 0x585a5b5cu,
    0x53545657u, 0x4f505152u, 0x4a4c4d4eu, 0x45474849u, 0x41424344u, 0x3d3d3f3fu, 0x38393a3bu, 0x34353537u,
    0x2f303232u, 0x2c2c2e2fu, 0x2728292bu, 0x23242527u, 0x20212223u, 0x1d1e1e1fu, 0x19191b1cu, 0x15161718u,
    0x12131415u, 0x0f101111u, 0x0c0d0d0fu, 0x090a0a0bu, 0x06070909u, 0x04050506u, 0x02020303u, 0x00010101u,
);

fn terrain_ramp_texel(i: u32) -> f32 {
    return f32((TERRAIN_ALPHA_RAMP[i >> 2u] >> ((i & 3u) * 8u)) & 0xffu) / 255.0;
}

// texture(alpha_ramp, vec2(u, ..)).a with the ramp's GL_LINEAR filtering
// and TAM_CLAMP addressing (texel centers at (i + 0.5) / 256).
fn terrain_ramp(u: f32) -> f32 {
    let x = clamp(u * 256.0 - 0.5, 0.0, 255.0);
    let i = u32(x);
    return mix(terrain_ramp_texel(i), terrain_ramp_texel(min(i + 1u, 255u)), x - f32(i));
}

// terrainF.glsl / terrainV.glsl layer weights for the composition value c
// in [0, 3]: mix(mix(d3, d2, R(c - 2)), mix(d1, d0, R(c)), R(c - 1)) with R
// the alpha ramp, written as one weight per detail texture.
fn terrain_weights(c: f32) -> vec4<f32> {
    let a1 = terrain_ramp(c);
    let a2 = terrain_ramp(c - 2.0);
    let af = terrain_ramp(c - 1.0);
    return vec4<f32>(af * a1, af * (1.0 - a1), (1.0 - af) * a2, (1.0 - af) * (1.0 - a2));
}

// LLDrawPoolTerrain binds IMG_ALPHA_GRAD_2D, not the one-dimensional ramp
// used by the old approximation above. Slot 6 is reserved by TextureTable.
// Its decoded image is top-down; LLSurfacePatch::eval supplies GL coordinates.
fn terrain_noise_weights(c: f32, noise: f32, dx: vec2<f32>, dy: vec2<f32>, clamp_sampler: sampler) -> vec4<f32> {
    let ramp_loc = tex_loc.values[6u];
    let uv = vec2<f32>(c, 1.0 - noise);
    let gx = dx * vec2<f32>(1.0, -1.0);
    let gy = dy * vec2<f32>(1.0, -1.0);
    let a = textureSampleGrad(tex_pages[texture_page_index(ramp_loc)], clamp_sampler, uv, ramp_loc & 0xffffu, gx, gy).r;
    let b = textureSampleGrad(tex_pages[texture_page_index(ramp_loc)], clamp_sampler, uv - vec2<f32>(2.0, 0.0), ramp_loc & 0xffffu, gx, gy).r;
    let f = textureSampleGrad(tex_pages[texture_page_index(ramp_loc)], clamp_sampler, uv - vec2<f32>(1.0, 0.0), ramp_loc & 0xffffu, gx, gy).r;
    return vec4<f32>(f * a, f * (1.0 - a), (1.0 - f) * b, (1.0 - f) * (1.0 - b));
}

fn terrain_mix_weights(in: TerrainPbrOut, dx: vec3<f32>, dy: vec3<f32>, blend_dx: vec2<f32>, blend_dy: vec2<f32>, clamp_sampler: sampler) -> vec4<f32> {
    let rec = records[in.record];
    if (rec.flags.z != 0u) {
        // LLTerrainPaintMap stores slots 2..4 in linear RGB; slot 1 is the
        // remainder. No height/noise threshold is applied to a paintmap.
        let slot = rec.flags.z;
        let loc = tex_loc.values[slot];
        // Clamp each mip level at region edges; detail maps use repeat.
        let uv = in.region_pos.xy / rec.mat_uv.xy;
        var other = max(textureSampleGrad(tex_pages[texture_page_index(loc)], clamp_sampler, uv, loc & 0xffffu, dx.xy / rec.mat_uv.xy, dy.xy / rec.mat_uv.xy).rgb, vec3<f32>(0.0));
        other /= max(1.0, dot(other, vec3<f32>(1.0)));
        return vec4<f32>(max(0.0, 1.0 - dot(other, vec3<f32>(1.0))), other);
    }
    let weights = max(terrain_noise_weights(clamp(in.comp, 0.0, 3.0), in.blend_noise, blend_dx, blend_dy, clamp_sampler) - vec4<f32>(0.1), vec4<f32>(0.0));
    return weights / dot(weights, vec4<f32>(1.0));
}

// LLDrawPoolTerrain::renderFullShaderPBR and pbrterrainUtilF.glsl:
// 8 m repeats, triplanar sharpness 8, material cutoff .1, plane cutoff .01.
// Shared material records keep the ordinary bindless texture table and make
// terrain edits independent of the chunk geometry. Explicit gradients let
// zero-weight layers/planes leave without sampling any maps.
struct TerrainMaterial {
    color: vec4<f32>,
    orm: vec3<f32>,
    normal: vec3<f32>,
    emissive: vec3<f32>,
    cutoff: f32,
};

fn terrain_uv(p: vec2<f32>, rec: DrawRecord) -> vec2<f32> {
    let v = p * rec.uv_st.xy;
    let c = cos(rec.params.x);
    let s = sin(rec.params.x);
    // terrain_texture_transform flips V before and after KHR's rotation.
    return vec2<f32>(c*v.x-s*v.y, s*v.x+c*v.y);
}

fn terrain_sample(slot: u32, uv: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>) -> vec4<f32> {
    let loc = tex_loc.values[slot];
    return textureSampleGrad(tex_pages[texture_page_index(loc)], tex_sampler, uv, loc & 0xffffu, dx, dy);
}

fn terrain_layer(rec: DrawRecord, p: vec3<f32>, dx: vec3<f32>, dy: vec3<f32>, n: vec3<f32>, tangent: vec4<f32>, planes: vec3<f32>, alpha_only: bool) -> TerrainMaterial {
    var result = TerrainMaterial(vec4<f32>(0.0), vec3<f32>(0.0), vec3<f32>(0.0), vec3<f32>(0.0), rec.params.w);
    let tangent_sign = tangent.w;
    for (var axis = 0u; axis < 3u; axis++) {
        if (planes[axis] <= 0.0) { continue; }
        var uv = p.xy;
        var ux = dx.xy;
        var uy = dy.xy;
        if (axis == 0u) {
            let sign = select(-1.0, 1.0, n.x >= 0.0);
            uv = p.yz * vec2<f32>(sign, 1.0);
            ux = dx.yz * vec2<f32>(sign, 1.0);
            uy = dy.yz * vec2<f32>(sign, 1.0);
        } else if (axis == 1u) {
            let sign = select(1.0, -1.0, n.y >= 0.0);
            uv = p.xz * vec2<f32>(sign, 1.0);
            ux = dx.xz * vec2<f32>(sign, 1.0);
            uy = dy.xz * vec2<f32>(sign, 1.0);
        }
        let gl_tc = terrain_uv(uv, rec) + vec2<f32>(rec.uv_st.z, -rec.uv_st.w);
        let gl_tx = terrain_uv(ux, rec);
        let gl_ty = terrain_uv(uy, rec);
        // LLImageRaw is bottom-up; our decoded JPEG2000 rows are top-down.
        // Convert the completed GL transform, including offset and gradients.
        let tc = vec2<f32>(gl_tc.x, 1.0 - gl_tc.y);
        let tx = gl_tx * vec2<f32>(1.0, -1.0);
        let ty = gl_ty * vec2<f32>(1.0, -1.0);
        let color = terrain_sample(rec.tex.x, tc, tx, ty);
        result.color += vec4<f32>(srgb_to_linear(color.rgb), color.a) * rec.base_color * planes[axis];
        if (alpha_only) { continue; }
        let orm = terrain_sample(rec.tex.z, tc, tx, ty).rgb * vec3<f32>(1.0, rec.params.z, rec.params.y);
        let emission = srgb_to_linear(terrain_sample(rec.tex.w, tc, tx, ty).rgb) * rec.emissive.rgb;
        var mapped = vec3<f32>(0.0, 0.0, 1.0);
        if (rec.tex.y != 1u) {
            mapped = terrain_sample(rec.tex.y, tc, tx, ty).rgb * 2.0 - vec3<f32>(1.0);
        }
        // pbrterrainUtilF.glsl's axial normal orientation. Blend tangent-space
        // samples first, then apply the material's transformed Mikk basis once.
        mapped = vec3<f32>(mapped.xy * select(1.0, -1.0, n[axis] < 0.0), mapped.z);
        if (axis == 0u) { mapped = vec3<f32>(vec2<f32>(-mapped.y, mapped.x) * tangent_sign, mapped.z); }
        if (axis == 1u) { mapped = vec3<f32>(-mapped.xy, mapped.z); }
        result.orm += orm * planes[axis];
        result.normal += mapped * planes[axis];
        result.emissive += emission * planes[axis];
    }
    if (!alpha_only) {
        // MikkTSpace leaves T interpolated here; renormalizing it or deriving
        // it from N changes relief on curved terrain (pbrterrainF.glsl).
        let t = tangent.xyz;
        let b = tangent_sign * cross(n, t);
        result.normal = normalize(t * result.normal.x + b * result.normal.y + n * result.normal.z);
    }
    return result;
}

fn terrain_material(in: TerrainPbrOut, dx: vec3<f32>, dy: vec3<f32>, blend_dx: vec2<f32>, blend_dy: vec2<f32>, alpha_only: bool, clamp_sampler: sampler) -> TerrainMaterial {
    let rec = records[in.record];
    // The alpha pass already samples the whole base colour, including
    // paint weights, triplanar projections, transforms and tint.
    let base_only = rec.legacy.w < 0.0;
    let n = normalize(in.normal);
    let tangents = array<vec4<f32>, 4>(in.tangent0, in.tangent1, in.tangent2, in.tangent3);
    var result = TerrainMaterial(vec4<f32>(0.0), vec3<f32>(0.0), vec3<f32>(0.0), vec3<f32>(0.0), 0.0);
    let weights = terrain_mix_weights(in, dx, dy, blend_dx, blend_dy, clamp_sampler);
    var planes = pow(abs(n), vec3<f32>(8.0));
    planes /= dot(planes, vec3<f32>(1.0));
    planes = max(planes - vec3<f32>(0.01), vec3<f32>(0.0));
    planes /= dot(planes, vec3<f32>(1.0));
    for (var layer = 0u; layer < 4u; layer++) {
        if (weights[layer] <= 0.0) { continue; }
        let layer_record = records[rec.tex[layer]];
        let tangent = tangents[layer];
        let sample = terrain_layer(layer_record, in.region_pos, dx, dy, n, tangent, planes, alpha_only || base_only);
        result.color += sample.color * weights[layer];
        result.orm += sample.orm * weights[layer];
        result.normal += sample.normal * weights[layer];
        result.emissive += sample.emissive * weights[layer];
        result.cutoff += sample.cutoff * weights[layer];
    }
    if (base_only) {
        // The rough, nonmetallic surface of the classic terrain.
        result.normal = n;
        result.orm = vec3<f32>(1.0, 0.92, 0.0);
    } else {
        result.normal = normalize(result.normal + n * 0.000001);
    }
    return result;
}

fn terrain_color(in: TerrainOut) -> vec3<f32> {
    let rec = records[in.record];
    // uv is region-space meters; detail textures repeat every uv_st.x meters
    let tc = in.uv / max(rec.uv_st.x, 0.1);
    let t0 = sample_tex(rec.tex.x, tc).rgb;
    let t1 = sample_tex(rec.tex.y, tc).rgb;
    let t2 = sample_tex(rec.tex.z, tc).rgb;
    let t3 = sample_tex(rec.tex.w, tc).rgb;
    let w = terrain_weights(clamp(in.comp, 0.0, 3.0));
    let w0 = w.x;
    let w1 = w.y;
    let w2 = w.z;
    let w3 = w.w;
    var albedo = srgb_to_linear(t0 * w0 + t1 * w1 + t2 * w2 + t3 * w3);
    if (rec.tex.x == 0u && rec.tex.y == 0u) {
        // no detail textures: flat palette (sand, grass, earth, rock)
        let p0 = vec3<f32>(0.62, 0.55, 0.40);
        let p1 = vec3<f32>(0.20, 0.32, 0.14);
        let p2 = vec3<f32>(0.30, 0.25, 0.18);
        let p3 = vec3<f32>(0.42, 0.42, 0.44);
        albedo = srgb_to_linear(p0 * w0 + p1 * w1 + p2 * w2 + p3 * w3) * 1.6;
    }
    var wet=0.0;
    // the backwash's draining sheet over the sand (0..1)
    var sheet=0.0;
    var rim=0.0;
    if(water_fx_on(1024u)) {
        let level=water_fx_bed(in.world_pos.xy).y;
        let e=in.world_pos.z-level;
        wet=(1.0-smoothstep(0.05,0.45,e))*smoothstep(-2.0,-0.1,e);
        // with the wind's waves the sand is wet as far up as the swash
        // runs: soaked under its front, damp below its highest, drying in
        // its backwash, so each wave leaves its line on the beach
        if(water_fx_on(1u) && water_fx.counts.w==0u && e>0.0 && e<1.1) {
            // (at low quality, a damp band as high as the main swell's
            // swash runs on the whole, not each wave's own run up the sand
            // and back: 0.2 ms of the frame on a beach, RTX 3090,
            // 2026-12-05; only as far as the swell reaches and the shore
            // is open to it, one read of the sea grid: none in a harbour,
            // up a lee shore or round a lake, as the swash)
            let c=water_fx_sea_cell(in.world_pos.xy);
            let open=clamp(c.shelter.x,0.0,1.0)*clamp(c.shadow,0.0,1.0);
            let top=clamp(0.9*water_fx.sea.trains[0].w,0.45,1.1);
            wet=max(wet,(1.0-smoothstep(0.6*top,top,e))*smoothstep(-2.0,-0.1,e)*0.8*open);
        } else if(water_fx_on(1u) && e>0.0 && e<1.1) {
            let at=water_fx_sea_at(in.world_pos.xy);
            // (all of the swash here is the beach's share of it: none, and
            // nothing more is worked out)
            let beach=water_swash_beach(at);
            let shift=water_swash_shift(at);
            let theta=water_main_theta(water_fx.sea,at,frame.camera_pos.w)+shift;
            var reach=0.0;
            if(beach>0.0){reach=water_swash_reach(water_fx.sea,at,water_sets(water_fx.sea,at,in.world_pos.xy,frame.camera_pos.w,shift));}
            if(reach>0.03) {
                wet=max(wet,water_swash_wet(theta,reach,e)*beach);
                let back=water_sand_backwash(in.world_pos.xy,at,theta,reach,e);
                sheet=back.x;
                // water standing on the sand: darker, tinted like the
                // shallows, under the foam it carries
                albedo=mix(albedo,albedo*vec3<f32>(0.55,0.57,0.58),sheet);
                albedo=mix(albedo,vec3<f32>(0.66,0.68,0.7),back.y);
                // the swash's frothy leading edge (water_swash_rim)
                if(water_fx_on(2u)){rim=water_swash_rim(in.world_pos.xy,at,theta,reach,e)*water_fx.sea.look.x;}
            }
        }
        albedo*=1.0-wet*0.32*(1.0-sheet);
        albedo=mix(albedo,vec3<f32>(0.86,0.88,0.9),clamp(rim,0.0,1.0));
    }
    g_albedo = albedo;
    let n = normalize(in.normal);
    let v = normalize(frame.camera_pos.xyz - in.world_pos);
    let dist = distance(in.world_pos, frame.camera_pos.xyz);
    set_shadow_surface(in.clip, in.world_pos, in.normal);
    let sh = sun_shadow(in.world_pos, n, dist, in.clip.xy);
    var wet_light=vec3<f32>(0.0);
    if(wet>0.0) {
        let l=normalize(frame.sun_dir.xyz);let half_vec=normalize(l+v);
        let nv=max(dot(n,v),0.001);let nl=max(dot(n,l),0.0);
        let fresnel=0.02037+0.97963*pow(1.0-nv,5.0);
        let glint=d_ggx(max(dot(n,half_vec),0.0),0.08)*v_smith(nv,nl,0.08)*nl*0.02;
        // (the backwash's sheet is a mirror of water over the sand: its
        // surface is level, whatever the grains under it)
        let mirror=normalize(mix(n,vec3<f32>(0.0,0.0,1.0),sheet*0.7));
        let sheet_fresnel=0.02037+0.97963*pow(1.0-max(dot(mirror,v),0.001),5.0);
        // (a few centimetres of water: some sky, not a mirror's, which
        // tinted whole banks blue)
        wet_light=(sky_color(reflect(-v,n))*fresnel*0.25*(1.0-sheet)+sky_color(reflect(-v,mirror))*sheet_fresnel*0.4*sheet+frame.sun_color.rgb*sun_glass*min(glint,2.0)*(1.0+sheet)*select(sh, shadow_lift(sh), is_classic_sky()))*wet;
    }
    // (asked once for both skies: water_fogs_source)
    let in_water = water_fogs_source(in.world_pos);
    if (is_classic_sky()) {
        let a = ll_atmos(in.world_pos - frame.camera_pos.xyz);
        // (classic lighting, its local lights kept aside for water_scene_lit;
        // a classic sky's `sh` is not lifted: `sun_shadow` leaves that to
        // `classic_shadowed`, so the caustics lift it here)
        let local = ll_local_diffuse(albedo, n, in.world_pos, in.clip.xy);
        let hazed = ll_haze(ll_classic_sun_ambient(albedo, n, sh, in.clip.xy, a) * ll_final_scale() + local + wet_light + albedo*water_caustic_light(in.world_pos,n)*shadow_lift(sh), a);
        var color=water_scene_lit(hazed,local*a.atten,in.world_pos);
        if(in_water){color=apply_fog_known(color,in.world_pos,true);}
        return light_tiles_checked(debug_view(color, in.world_pos, n, dist, in.clip.xy), in.world_pos, in.clip.xy);
    }
    let col = shade_pbr(albedo, 0.0, mix(0.92,0.4,wet), mix(0.92,0.4,wet), 1.0, n, v, in.world_pos, sh, in.clip.xy, true) + wet_light + albedo*water_caustic_light(in.world_pos,n)*sh;
    return light_tiles_checked(debug_view(apply_fog_known(water_scene_lit(col, shade_pbr_local, in.world_pos), in.world_pos, in_water), in.world_pos, n, dist, in.clip.xy), in.world_pos, in.clip.xy);
}

fn terrain_pbr_shaded(in: TerrainPbrOut) -> Shaded {
    let dx = dpdx(in.region_pos);
    let dy = dpdy(in.region_pos);
    let blend_dx = dpdx(vec2<f32>(in.comp, in.blend_noise));
    let blend_dy = dpdy(vec2<f32>(in.comp, in.blend_noise));
    set_shadow_surface(in.clip, in.world_pos, in.normal);
    let geo = normalize(in.normal);
    let material = terrain_material(in, dx, dy, blend_dx, blend_dy, false, lin_clamp);
    let base_only = records[in.record].legacy.w < 0.0;
    surface_occlusion = normal_map_occlusion(geo, material.normal, in.world_pos, 1.0 / in.clip.w);
    screen_share = 1.0;
    contact_share = 1.0;
    // The shading only on the branch that keeps the fragment, the discard on
    // the other (see fs_terrain). `!(a < cutoff)` keeps a NaN alpha, as before.
    var out: Shaded;
    if (!(material.color.a < material.cutoff)) {
        let n = material.normal;
        let v = normalize(frame.camera_pos.xyz - in.world_pos);
        let dist = distance(in.world_pos, frame.camera_pos.xyz);
        let sh = sun_shadow(in.world_pos, geo, dist, in.clip.xy);
        let metal = clamp(material.orm.b, 0.0, 1.0);
        // pbrterrainF.glsl writes the material's ORM unchanged. Broadening its
        // roughness from normal derivatives washes out terrain relief.
        let rough = clamp(material.orm.g, 0.03, 1.0);
        let ao = select(1.0, material.orm.r, frame_sky_ll().z > 0.5);
        // pbrterrainF.glsl writes its emissive only with HAS_EMISSIVE
        let emissive = select(material.emissive, vec3<f32>(0.0), deferred_emissive_off());
        var color: vec3<f32>;
        let in_water = water_fogs_source(in.world_pos);
        if (is_classic_sky()) {
            let a = ll_atmos(in.world_pos - frame.camera_pos.xyz);
            var local: vec3<f32>;
            if (base_only) {
                local = ll_local_diffuse(material.color.rgb, n, in.world_pos, in.clip.xy);
                color = ll_classic_sun_ambient(material.color.rgb, n, sh, in.clip.xy, a) * ll_final_scale() + local;
            } else {
                local = ll_classic_pbr_local(material.color.rgb, metal, rough, n, v, in.world_pos, in.clip.xy);
                color = (ll_classic_pbr(material.color.rgb, metal, rough, rough, ao, n, v, in.world_pos, sh, in.clip.xy, a)
                    + emissive) * ll_final_scale() + local;
            }
            // (the caustics lift the classic sky's shadow themselves, as above)
            color = ll_haze(color + material.color.rgb * water_caustic_light(in.world_pos, n) * shadow_lift(sh), a);
            if (in_water) {
                color = apply_fog_known(water_scene_lit(color, (local + emissive * ll_final_scale()) * a.atten, in.world_pos), in.world_pos, true);
            }
        } else {
            color = shade_pbr(material.color.rgb, metal, rough, rough, ao, n, v, in.world_pos, sh, in.clip.xy, base_only) + emissive;
            let own = shade_pbr_local + emissive;
            color += material.color.rgb * water_caustic_light(in.world_pos, n) * sh;
            color = apply_fog_known(water_scene_lit(color, own, in.world_pos), in.world_pos, in_water);
        }
        color = debug_view(color, in.world_pos, n, dist, in.clip.xy);
        g_albedo = material.color.rgb;
        out = Shaded(vec4<f32>(light_tiles_checked(color, in.world_pos, in.clip.xy), 1.0), n, rough, metal);
    } else {
        discard;
    }
    return out;
}

@fragment
fn fs_terrain(in: TerrainOut) -> @location(0) vec4<f32> {
    // The shading only on the branch that keeps the fragment, the discard
    // on the other: with the discard after it, Apple's shader compiler on
    // M3 and later (AGX G15/G16) aborts while emitting this pipeline.
    var out = vec4<f32>(0.0);
    if (!reflection_clip(in.world_pos)) {
        out = vec4<f32>(terrain_color(in), 1.0);
    } else {
        discard;
    }
    return out;
}

@fragment
fn fs_terrain_g(in: TerrainOut) -> GOut {
    var o: GOut;
    o.color = vec4<f32>(terrain_color(in), 1.0);
    o.gbuf = vec4<f32>(oct_encode(normalize(in.normal)), 1.0, 0.0);
    return o;
}

@fragment
fn fs_terrain_pbr(in: TerrainPbrOut) -> @location(0) vec4<f32> {
    let shaded = terrain_pbr_shaded(in);
    if (reflection_clip(in.world_pos)) {
        discard;
    }
    return shaded.color;
}

@fragment
fn fs_terrain_pbr_g(in: TerrainPbrOut) -> GOut {
    var o: GOut;
    let shaded = terrain_pbr_shaded(in);
    o.color = shaded.color;
    o.gbuf = gbuffer(shaded);
    return o;
}

// Match the main terrain mask before writing either single-sample depth or
// MSAA depth. Alpha-only sampling skips ORM, normal and emissive maps.
fn terrain_depth_mask(in: TerrainPbrOut) {
    let dx = dpdx(in.region_pos);
    let dy = dpdy(in.region_pos);
    let blend_dx = dpdx(vec2<f32>(in.comp, in.blend_noise));
    let blend_dy = dpdy(vec2<f32>(in.comp, in.blend_noise));
    if ((records[in.record].flags.x & FLAG_ALPHA_MASK) != 0u) {
        let material = terrain_material(in, dx, dy, blend_dx, blend_dy, true, lin_clamp);
        if (material.color.a < material.cutoff) { discard; }
    }
}

// Terrain shadow casters (the renderer's `shadow_terrain` pipeline, when not
// drawn depth only): vs_shadow's placement plus the terrain's inputs, so
// that the other casters keep vs_shadow / fs_shadow without them.
struct TerrainShadowOut {
    @builtin(position) clip: vec4<f32>,
    @location(1) @interpolate(flat) record: u32,
    @location(2) world_pos: vec3<f32>,
    @location(3) normal: vec3<f32>,
    @location(4) region_pos: vec3<f32>,
    @location(5) comp: f32,
    @location(6) blend_noise: f32,
};

@vertex
fn vs_shadow_terrain(in: VsIn) -> TerrainShadowOut {
    let rec = records[in.instance];
    let morph = lip_delta(rec, in);
    let wp = skinned_model(rec, in) * vec4<f32>(in.pos + morph[0], 1.0);
    var out: TerrainShadowOut;
    out.clip = shadow_params.vp * wp;
    out.record = in.instance;
    out.world_pos = wp.xyz;
    out.normal = vertex_normal(rec, in, morph[1]);
    out.region_pos = in.pos;
    out.comp = in.uv.x;
    out.blend_noise = in.uv.y;
    return out;
}

// Sun cascades and projector shadows use the same region coordinates,
// composition and triplanar alpha as colour, depth and picking. Derivatives
// precede the material branch so neighbouring fragments can use other modes.
fn terrain_shadow_mask(in: TerrainShadowOut) {
    let dx = dpdx(in.region_pos);
    let dy = dpdy(in.region_pos);
    let blend_dx = dpdx(vec2<f32>(in.comp, in.blend_noise));
    let blend_dy = dpdy(vec2<f32>(in.comp, in.blend_noise));
    if ((records[in.record].flags.x & (FLAG_TERRAIN | FLAG_PBR | FLAG_ALPHA_MASK)) == (FLAG_TERRAIN | FLAG_PBR | FLAG_ALPHA_MASK)) {
        var surface: TerrainPbrOut;
        surface.normal = in.normal;
        surface.region_pos = in.region_pos;
        surface.comp = in.comp;
        surface.blend_noise = in.blend_noise;
        surface.record = in.record;
        let material = terrain_material(surface, dx, dy, blend_dx, blend_dy, true, shadow_clamp);
        if (material.color.a < material.cutoff) { discard; }
    }
}

@fragment
fn fs_shadow_terrain(in: TerrainShadowOut) {
    terrain_shadow_mask(in);
}

// Masked PBR terrain only: the other terrain is drawn by vs_depth.
@fragment
fn fs_terrain_depth(in: TerrainPbrOut) {
    terrain_depth_mask(in);
}

@fragment
fn fs_terrain_depth_normal(in: TerrainPbrOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    terrain_depth_mask(in);
    // the terrain stays put: the camera's motion alone
    let ep = curve_eye(vec4<f32>(in.world_pos - frame.eye.xyz, 1.0));
    return depth_normal(in.normal, front, frame.motion_vp * ep, frame.motion_prev_vp * ep, 0.0);
}

// Picking gives the region metres as the surface coordinates of a hit (the
// vertex uv holds the composition): classic and opaque PBR terrain.
@fragment
fn fs_terrain_pick(in: TerrainOut) -> @location(0) vec4<u32> {
    return vec4<u32>(in.record + 1u, bitcast<u32>(in.clip.z), bitcast<u32>(in.uv.x), bitcast<u32>(in.uv.y));
}

// Masked PBR terrain: its holes are no targets.
@fragment
fn fs_terrain_pick_mask(in: TerrainPbrOut) -> @location(0) vec4<u32> {
    terrain_depth_mask(in);
    return vec4<u32>(in.record + 1u, bitcast<u32>(in.clip.z), bitcast<u32>(in.uv.x), bitcast<u32>(in.uv.y));
}

// ----------------------------------------------------------------- water

struct WaterOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world_pos: vec3<f32>,
    @location(1) level: f32,
    // where this point of the surface lies before the waves move it
    // (water_pixel reads the surface's detail there)
    @location(2) rest: vec2<f32>,
};

// The waves' grids (scene/water.rs `lod_params`, the same table): the
// finest level the quality takes, and how many of a level's cells away from
// the camera it holds (level l's cells are 12.5 cm · 2^l).
fn water_lod_params(q: u32) -> vec2<f32> {
    return array<vec2<f32>, 4>(vec2<f32>(2.0, 32.0), vec2<f32>(1.0, 48.0), vec2<f32>(0.0, 64.0), vec2<f32>(0.0, 96.0))[min(q, 3u)];
}
// A waves' grid vertex at `p` (on its lattice of `cell` m) slid onto each
// coarser level's lattice as its distance from the camera passes three
// quarters of that level's reach, all the way by its reach: where
// scene/water.rs `draws` gives the patches that coarser grid, so two
// patches of different levels meet on the same vertices (no crack) and a
// patch changing level changes nothing on the screen (no pop). By where the
// vertex is in the world and not by its patch, so nothing swims as the
// camera moves. It also gives the cells the vertex stands in, slid part way
// to the coarser ones (z), for the waves' shape they can show
// (water_fx_wave_mesh). scene/water.rs `lod_morph` gives the same place, for
// its tests; nothing on the CPU needs the cells.
fn water_lod_morph(p: vec2<f32>, cell: f32, z: f32) -> vec3<f32> {
    let k = water_lod_params(water_fx.counts.w).y;
    var q = p;
    var c = cell;
    var cells = cell;
    // (levels up to the coarsest's, 32 m)
    for (var i = 0; i < 9 && c < 32.5; i++) {
        let top = k * c;
        let m = smoothstep(0.75 * top, top, distance(vec3<f32>(q, z), frame.camera_pos.xyz));
        if (m <= 0.0) { break; }
        // (the odd lines of this lattice onto the even ones: the coarser's)
        let index = round(q / c);
        let odd = index - floor(index * 0.5) * 2.0;
        q -= odd * c * m;
        cells = c * (1.0 + m);
        c *= 2.0;
    }
    return vec3<f32>(q, cells);
}
fn water_vertex(in: VsIn) -> WaterOut {
    let rec = records[in.instance];
    var wp = rec.model * vec4<f32>(in.pos, 1.0);
    // a waves' grid (scene/water.rs `lod_mesh`): its u.y marks it, past 999,
    // with its cells across its patch
    var cells = 0.0;
    if (in.uv.y > 999.0) {
        let cell = length(rec.model[0].xyz) / max(in.uv.y - 1000.0, 1.0);
        let morphed = water_lod_morph(wp.xy, cell, wp.z);
        wp = vec4<f32>(morphed.xy, wp.z, 1.0);
        cells = morphed.z;
    }
    // (on a 4 mm lattice: a vertex on the edge two patches share comes out
    // of each one's own transform a hair apart, the waves are read at the
    // two places, and a steep high sea opened single pixels between them,
    // dotted black lines along every patch's edge in a gale, unfogged in a
    // fog bank: the human, 2026-11-29. Skirts hung under the patches' edges
    // made it worse, not better: the water's nearest-interface test
    // (water_pixel) dropped the surface over them along every edge.)
    wp = vec4<f32>(round(wp.xy * 256.0) / 256.0, wp.z, 1.0);
    let still = wp.xyz;
    var wave = vec3<f32>(0.0);
    if (water_fx_on(1u) || water_fx_on(16u)) { wave = water_fx_wave_mesh(wp.xy, wp.z, cells); }
    // Huge void tiles cannot resolve waves. Fade their geometry to avoid aliasing.
    let tile = max(length(rec.model[0].xyz), length(rec.model[1].xyz));
    let geometry = 1.0 - smoothstep(70.0, 140.0, tile);
    wp = vec4<f32>(wp.xyz + wave * geometry, 1.0);
    var out: WaterOut;
    out.clip = world_clip(wp.xyz);
    out.world_pos = wp.xyz;
    out.level = still.z;
    out.rest = still.xy;
    return out;
}

@vertex
fn vs_water(in:VsIn)->WaterOut { return water_vertex(in); }

@vertex
fn vs_water_unclipped(in:VsIn)->WaterOut {
    var out=water_vertex(in);
    // Preserve XY/W and perspective interpolation of the actual surface.
    // Only raster depth changes; the fragment restores its physical depth.
    out.clip.z=out.clip.w*0.5;
    return out;
}

fn analytic_wave(p: vec2<f32>, t: f32) -> vec3<f32> {
    var g = vec2<f32>(0.0);
    let dirs = array<vec2<f32>, 4>(
        vec2<f32>(0.8, 0.6), vec2<f32>(-0.6, 0.8), vec2<f32>(0.3, -0.95), vec2<f32>(-0.9, -0.35));
    let freqs = array<f32, 4>(0.35, 0.6, 1.3, 2.1);
    let amps = array<f32, 4>(0.12, 0.07, 0.035, 0.02);
    let speeds = array<f32, 4>(0.9, 1.3, 1.9, 2.6);
    for (var i = 0; i < 4; i++) {
        let ph = dot(dirs[i], p) * freqs[i] + t * speeds[i];
        g += dirs[i] * cos(ph) * freqs[i] * amps[i];
    }
    return normalize(vec3<f32>(-g.x, -g.y, 1.0));
}

// Reuse opaque depth/color: no second scene render or GPU/CPU synchronization.
// The water fog a point of the scene copy already holds (apply_fog).
fn water_source_fog(source:vec3<f32>)->WaterFog {
    if(!water_fogs_source(source)){return WaterFog(vec3<f32>(0.0),vec3<f32>(1.0));}
    return water_fog_view(source-frame.camera_pos.xyz,water_source_density());
}

// Rays cover the same 200 m at every quality, with finer steps at high quality.
// Missing/offscreen geometry falls back to the environment, as with water SSR.
fn water_scene_ray(origin:vec3<f32>,direction:vec3<f32>,level:f32,above:bool)->vec4<f32> {
    let steps=12u+water_fx.counts.w*6u;
    let growth=pow(2000.0,1.0/f32(steps));
    var t=0.1*growth;var previous=0.0;
    for(var i=0u;i<steps;i++) {
        let p=origin+direction*t;
        let clip=world_clip(p);
        if(clip.w<=0.01){break;}
        let ndc=clip.xyz/clip.w;
        let uv=vec2<f32>(ndc.x*0.5+0.5,0.5-ndc.y*0.5);
        if(any(uv<vec2<f32>(0.001)) || any(uv>vec2<f32>(0.999))){break;}
        let depth=scene_depth_at(uv);
        if(depth>0.0 && depth>ndc.z) {
            let hit=world_from_depth(uv,depth);
            let gap=distance(hit,frame.camera_pos.xyz)-distance(p,frame.camera_pos.xyz);
            if(abs(gap)<max(t-previous,0.15)*1.5) {
                var lo=previous;var hi=t;var hit_uv=uv;
                for(var k=0u;k<4u;k++) {
                    let mid=(lo+hi)*0.5;
                    let c=world_clip(origin+direction*mid);
                    let q=c.xyz/c.w;
                    let u=vec2<f32>(q.x*0.5+0.5,0.5-q.y*0.5);
                    if(scene_depth_at(u)>q.z){hi=mid;hit_uv=u;}else{lo=mid;}
                }
                let source=world_from_depth(hit_uv,scene_depth_at(hit_uv));
                if(select(source.z>level+0.04,source.z<level-0.04,above)){return vec4<f32>(0.0);}
                // Terrain has a continuous bathymetric fallback below. Sparse
                // screen-space hits must not paint alternating bright/dark bands.
                if(!above && source.z<water_fx_bed(source.xy).x+0.35){return vec4<f32>(0.0);}
                let source_fog=water_source_fog(source);
                let sampled=textureSampleLevel(scene_tex,lin_clamp,hit_uv,0.0).rgb;
                // The source was already fogged in the opaque pass. Recover its
                // incident radiance before applying the actual surface path once.
                var color=max(sampled-source_fog.color,vec3<f32>(0.0))/max(source_fog.transmission,vec3<f32>(0.05));
                if(!above) {
                    let reflected_fog=water_fog_segment(source-origin,frame.water_normal.w,max(level-origin.z,0.0),max(level-source.z,0.0));
                    color=color*reflected_fog.transmission+reflected_fog.color;
                }
                let edge=min(min(hit_uv.x,1.0-hit_uv.x),min(hit_uv.y,1.0-hit_uv.y));
                let confidence=smoothstep(0.0,0.035,edge)*smoothstep(0.03,0.12,max(max(source_fog.transmission.r,source_fog.transmission.g),source_fog.transmission.b));
                return vec4<f32>(color,confidence);
            }
        }
        previous=t;t*=growth;
    }
    return vec4<f32>(0.0);
}

fn water_bottom_reflection(surface:vec3<f32>,direction:vec3<f32>,level:f32)->vec3<f32> {
    // Approximate the rough, multiple-bounce floor lobe continuously when a
    // micro-normal sends the single reflected ray back toward the underside.
    let floor_ray=normalize(vec3<f32>(direction.xy,-sqrt(direction.z*direction.z+0.0144)));
    var t=clamp((water_fx_bed(surface.xy).x-surface.z)/floor_ray.z,0.05,200.0);
    for(var i=0u;i<2u;i++) {
        let p=surface+floor_ray*t;
        t=clamp((water_fx_bed(p.xy).x-surface.z)/floor_ray.z,0.05,200.0);
    }
    let bottom=surface+floor_ray*t;
    let c=world_clip(bottom);
    if(c.w<=0.01){return frame.water_fog.rgb;}
    // Outside the image, extend blurred bottom radiance rather than inventing
    // sharp offscreen geometry or falling through to black gaps between SSR hits.
    let uv=clamp(vec2<f32>(c.x/c.w*0.5+0.5,0.5-c.y/c.w*0.5),vec2<f32>(0.015),vec2<f32>(0.985));
    let depth=scene_depth_at(uv);
    if(depth<=0.0){return frame.water_fog.rgb;}
    let source=world_from_depth(uv,depth);
    if(source.z>level-0.03){return frame.water_fog.rgb;}
    let sampled=(textureSampleLevel(scene_tex,lin_clamp,uv,0.0).rgb
        +textureSampleLevel(scene_tex,lin_clamp,uv+vec2<f32>(0.006,0.0),0.0).rgb
        +textureSampleLevel(scene_tex,lin_clamp,uv-vec2<f32>(0.006,0.0),0.0).rgb
        +textureSampleLevel(scene_tex,lin_clamp,uv+vec2<f32>(0.0,0.006),0.0).rgb
        +textureSampleLevel(scene_tex,lin_clamp,uv-vec2<f32>(0.0,0.006),0.0).rgb)*0.2;
    let source_fog=water_source_fog(source);
    let incoming=max(sampled-source_fog.color,vec3<f32>(0.0))/max(source_fog.transmission,vec3<f32>(0.05));
    let fog=water_fog_segment(floor_ray*t,frame.water_normal.w,0.0,max(level-bottom.z,0.0));
    return incoming*fog.transmission+fog.color;
}

// Exterior geometry has its own wider view: refracted rays commonly reach
// objects outside the main image. Two depth-guided steps correct near parallax.
fn water_exterior(surface:vec3<f32>,direction:vec3<f32>)->vec4<f32> {
    var point=surface+direction*200.0;
    var uv=vec2<f32>(0.5);
    for(var i=0u;i<3u;i++) {
        // the capture is drawn on the curved planet: bend the point to find
        // it, and take the bend back from what its depth gives
        let clip=frame.water_air_vp*vec4<f32>(apply_curvature(point,frame.curvature),1.0);
        if(clip.w<=0.0001){return vec4<f32>(0.0);}
        uv=clip.xy/clip.w*vec2<f32>(0.5,-0.5)+0.5;
        if(any(uv<vec2<f32>(0.001)) || any(uv>vec2<f32>(0.999))){return vec4<f32>(0.0);}
        let size=vec2<i32>(textureDimensions(water_air_depth));
        let depth=textureLoad(water_air_depth,vec2<i32>(uv*vec2<f32>(size)),0);
        if(depth<=0.0){break;}
        let world=frame.water_air_inv_vp*vec4<f32>(uv*vec2<f32>(2.0,-2.0)+vec2<f32>(-1.0,1.0),depth,1.0);
        let source=remove_curvature(world.xyz/world.w,frame.curvature);
        let along=dot(source-surface,direction);
        if(along<=0.0){return vec4<f32>(0.0);}
        point=surface+direction*along;
    }
    let edge=min(min(uv.x,1.0-uv.x),min(uv.y,1.0-uv.y));
    return vec4<f32>(textureSampleLevel(water_air_color,lin_clamp,uv,0.0).rgb,smoothstep(0.0,0.025,edge));
}

fn water_dielectric(cos_i:f32)->f32 {
    let eta=1.333;
    let sin_t2=eta*eta*(1.0-cos_i*cos_i);
    if(sin_t2>=1.0){return 1.0;}
    let cos_t=sqrt(max(1.0-sin_t2,0.0));
    let rs=(eta*cos_i-cos_t)/max(eta*cos_i+cos_t,0.001);
    let rp=(cos_i-eta*cos_t)/max(cos_i+eta*cos_t,0.001);
    return (rs*rs+rp*rp)*0.5;
}

fn water_underside(surface:vec3<f32>,level:f32,incident:vec3<f32>,normal:vec3<f32>)->vec3<f32> {
    let fog=water_fog_segment(surface-frame.camera_pos.xyz,frame.water_normal.w,max(camera_water_level()-frame.camera_pos.z,0.0),0.0);
    if(!water_fx_on(512u)) {
        // The disabled/master-off path keeps inexpensive baseline transparency.
        let clip=world_clip(surface);
        let ndc=clip.xy/clip.w;
        let uv=vec2<f32>(ndc.x*0.5+0.5,0.5-ndc.y*0.5);
        var distorted=clamp(uv+normal.xy*0.008,vec2<f32>(0.001),vec2<f32>(0.999));
        var depth=scene_depth_at(distorted);
        if(depth>0.0 && world_from_depth(distorted,depth).z<level-0.04){distorted=uv;depth=scene_depth_at(uv);}
        var color=sky_full(incident);
        if(depth>0.0) {
            let source=world_from_depth(distorted,depth);
            let source_fog=water_source_fog(source);
            let sampled=textureSampleLevel(scene_tex,lin_clamp,distorted,0.0).rgb;
            color=max(sampled-source_fog.color,vec3<f32>(0.0))/max(source_fog.transmission,vec3<f32>(0.05));
        }
        return color*fog.transmission+fog.color;
    }
    let eta=1.333;
    let cos_i=clamp(dot(-normal,-incident),0.0,1.0);
    var reflected=frame.water_fog.rgb;
    var transmitted=vec3<f32>(0.0);
    let reflectance=water_dielectric(cos_i);
    if(reflectance<1.0) {
        let direction=refract(incident,-normal,eta);
        transmitted=sky_full(direction);
        var hit=vec4<f32>(0.0);
        if(frame_water_air().x>0.5){hit=water_exterior(surface,direction);}
        else {hit=water_scene_ray(surface+direction*0.025,direction,level,true);}
        transmitted=mix(transmitted,hit.rgb,hit.a);
    }
    if(reflectance>0.04) {
        let direction=reflect(incident,normal);
        reflected=water_bottom_reflection(surface,direction,level);
        let hit=water_scene_ray(surface+direction*0.025,direction,level,false);
        reflected=mix(reflected,hit.rgb,hit.a);
    }
    return mix(transmitted,reflected,reflectance)*fog.transmission+fog.color;
}

// A unit vector, or straight up when `v` has no length: a normal scale of
// 0 (a valid EEP value) leaves the waves flat, and normalize(0) gives NaN,
// which turned the whole surface white or black.
fn water_unit(v: vec3<f32>) -> vec3<f32> {
    let l = length(v);
    if (!(l > 1e-6)) { return vec3<f32>(0.0, 0.0, 1.0); }
    return v / l;
}

// pbrPunctual (deferredUtil.glsl) for the water: metallic 1, so no diffuse;
// returns clamp(nl x specContrib, 0, 10), before the light, shadow and haze.
// The sun on water a pixel's waves are too small to draw (water_pixel's
// LEAN share): GGX of `alpha` with Smith's masking and Schlick's Fresnel at
// water's 2% reflectance, times n·l: what the light's radiance becomes.
fn water_broad_glint(n: vec3<f32>, v: vec3<f32>, l: vec3<f32>, alpha: f32) -> vec3<f32> {
    let h = normalize(l + v);
    let nl = clamp(dot(n, l), 0.0, 1.0);
    let nv = clamp(dot(n, v), 0.001, 1.0);
    let nh = clamp(dot(n, h), 0.0, 1.0);
    let vh = clamp(dot(v, h), 0.0, 1.0);
    let a2 = max(alpha * alpha, 1e-5);
    let dd = (nh * a2 - nh) * nh + 1.0;
    let d = a2 / (PI * dd * dd);
    let g = 2.0 * nl / (nl + sqrt(a2 + (1.0 - a2) * nl * nl)) * (2.0 * nv / (nv + sqrt(a2 + (1.0 - a2) * nv * nv)));
    let f = 0.02 + 0.98 * pow(1.0 - vh, 5.0);
    return vec3<f32>(clamp(d * g * f / (4.0 * max(nl, 0.001) * nv) * nl, 0.0, 10.0));
}
// The sun's angular radius as enhanced water's sea sees it (rad): twice
// the disc's, for its aureole (water_pixel).
const WATER_SUN_RADIUS: f32 = 0.0093;
// The sea's light through its crests (fs_water): seawater's scattering
// coefficient (1/m; clear ocean some 0.04, coastal water 0.2 to 0.5,
// Petzold's harbour 1.6), and a factor over the physical glow (1: as water
// scatters). 2.5: chosen by eye on 2026-11-26 against 1 and the thin
// crest's physical glow, a lift the crests show against a low sun without
// the old neon (to be checked on the grid).
const WATER_SCATTERING: f32 = 0.3;
const WATER_CREST_GLOW: f32 = 2.5;
// The Henyey-Greenstein phase function (sr⁻¹) at the scattering angle's
// cosine `c`, of asymmetry `g`: how much light a particle scatters that way.
fn water_hg_phase(c: f32, g: f32) -> f32 {
    let d = 1.0 + g * g - 2.0 * g * c;
    return (1.0 - g * g) / (4.0 * PI * d * sqrt(d));
}
fn legacy_water_punctual(n: vec3<f32>, v: vec3<f32>, l: vec3<f32>, roughness: f32, specular: vec3<f32>) -> vec3<f32> {
    let perceptual = max(roughness, 8.0 / 255.0);
    let a = perceptual * perceptual;
    let reflectance90 = clamp(max(max(specular.r, specular.g), specular.b) * 25.0, 0.0, 1.0);
    let h = normalize(l + v);
    let nl = clamp(dot(n, l), 0.001, 1.0);
    let nv = clamp(abs(dot(n, v)), 0.001, 1.0);
    let nh = clamp(dot(n, h), 0.0, 1.0);
    let vh = clamp(dot(v, h), 0.0, 1.0);
    let f = specular + (vec3<f32>(reflectance90) - specular) * pow(1.0 - vh, 5.0);
    let a2 = a * a;
    let g = 2.0 * nl / (nl + sqrt(a2 + (1.0 - a2) * nl * nl)) * (2.0 * nv / (nv + sqrt(a2 + (1.0 - a2) * nv * nv)));
    let dd = (nh * a2 - nh) * nh + 1.0;
    let d = a2 / (PI * dd * dd);
    return clamp(nl * (f * g * d / (4.0 * nl * nv)), vec3<f32>(0.0), vec3<f32>(10.0));
}

// The water line on what stands in the water, from the water's side
// (water_pixel): a thin pale line of the sky and the sun in the water
// climbing it, on the pixels whose scene behind the surface (`d0` at `uv`)
// lies within about a pixel under it. Only on steep faces standing clear of
// the terrain under them, within the grid that knows that terrain: never
// along a beach, nor over a deck awash.
fn water_meniscus(color:vec3<f32>,surface:vec3<f32>,uv:vec2<f32>,d0:f32)->vec3<f32> {
    let hit=world_from_depth(uv,d0);
    let g=water_fx_uv(hit.xy);
    if(any(g<vec2<f32>(0.0)) || any(g>vec2<f32>(1.0))){return color;}
    let clearance=surface.z-hit.z;
    if(clearance<-0.01 || clearance>2.0){return color;}
    // (some two and a half pixels up the face, where it stands, as it drew
    // near the camera: by the water's own footprint, a pixel along the
    // water, metres long seen low across it, the line stood many pixels
    // tall and white on every far wall, post and buoy; at a pixel and a
    // fifth up the face, it was gone near the camera, 2026-12-11. Measured
    // on the screen, 10 cm up the face: any field of view, any zoom.)
    let a=world_clip(hit);let b=world_clip(hit+vec3<f32>(0.0,0.0,0.1));
    let pixels=abs(b.y/max(b.w,1e-4)-a.y/max(a.w,1e-4))*0.5*frame.screen.y/0.1;
    let width=max(0.006,2.5/max(pixels,1e-3));
    if(clearance>width){return color;}
    let obstacle=smoothstep(0.15,0.4,hit.z-water_fx_bed(hit.xy).x);
    if(obstacle<=0.0){return color;}
    let wall=1.0-smoothstep(0.55,0.8,abs(depth_facing(uv,hit).z));
    let line=obstacle*wall*(1.0-smoothstep(width*0.5,width,clearance))*water_fx.wet.w;
    if(line<=0.0){return color;}
    let v=normalize(frame.camera_pos.xyz-surface);
    // (the water's curve as it climbs the face: leaning up toward the eye)
    let curve=normalize(vec3<f32>(v.xy*0.6,1.0));
    let fres=0.35+0.65*pow(1.0-max(dot(curve,v),0.0),5.0);
    var glow=sky_color(reflect(-v,curve))*fres;
    if(frame.sun_dir.w>0.01) {
        let h=normalize(normalize(frame.sun_dir.xyz)+v);
        glow+=frame.sun_color.rgb*frame.sun_dir.w*pow(max(dot(curve,h),0.0),80.0)*0.8;
    }
    return mix(color,glow,line*0.6);
}

// The sun glint under which its shadow is not looked up (water_pixel):
// 1 / 255 / 1000 of the white the surface is capped at.
const WATER_GLINT_FLOOR: f32 = 0.0000039;

// The planar reflection as a wave's facet sees it, along its own reflected
// ray. The picture is the world turned over the still water, seen by the
// main camera: the same ray turned over goes through it as a ray goes
// through the screen, and the picture's depth tells where it meets
// something. A point seen in still water sends its ray along the view's own
// line, which is one pixel of the picture: a mirror-flat sea's reflection is
// the plain one. (The picture was read at the pixel's own place, moved a few
// pixels by the slope: an island stood across the waves' faces that look at
// the sky, as if the sea were flat.) Aurora's own: the reference viewers
// have no planar reflection, their water reads the probes along the waves'
// normal (class3/environment/waterF.glsl).
fn water_mirror(surface: vec3<f32>, dir: vec3<f32>) -> vec3<f32> {
    let origin = vec3<f32>(surface.xy, 2.0 * frame.params.y - surface.z);
    let ray = vec3<f32>(dir.xy, -dir.z);
    let size = vec2<f32>(textureDimensions(water_refl_depth));
    let last = vec2<i32>(size) - 1;
    // `world_clip` along the ray, worked out once: a line, and the planet's
    // drop (apply_curvature), which goes with the distance squared
    let from_eye = origin.xy - frame.curvature.xy;
    let drop = frame.curvature.z * vec3<f32>(dot(from_eye, from_eye), 2.0 * dot(from_eye, ray.xy), dot(ray.xy, ray.xy));
    let down = frame.view_proj[2];
    let start = frame.view_proj * vec4<f32>(origin, 1.0) - down * drop.x;
    let along = frame.view_proj * vec4<f32>(ray, 0.0);
    let way = along - down * drop.y;
    let bend = down * drop.z;
    // from 1 m to 2 km off (what is nearer is found from 0 below), 9 steps
    // at Medium water quality to 13 at Ultra (Low has no trace)
    let steps = 7u + water_fx.counts.w * 2u;
    let growth = pow(2000.0, 1.0 / f32(steps - 1u));
    var t = 1.0;
    var before = 0.0;
    var reached = start.w;
    for (var i = 0u; i < steps; i++) {
        let c = start + (way - bend * t) * t;
        if (c.w <= 0.01) { break; }
        // (a little past the picture's edge, what stands at the edge goes on:
        // ripples along the screen's sides keep their reflection)
        let out_at = c.xy / c.w * vec2<f32>(0.5, -0.5) + 0.5;
        let at = clamp(out_at, vec2<f32>(0.0), vec2<f32>(1.0));
        if (distance(out_at, at) > 0.15) { break; }
        // (reversed depth, near / distance with clip z the near distance:
        // what is drawn there stands before the ray when its own is larger)
        let depth = textureLoad(water_refl_depth, min(vec2<i32>(at * size), last), 0);
        if (depth * c.w > c.z) {
            // (met on this step only if it is no nearer than the last one
            // reached: else the ray passes behind it. With some room, as
            // the step's pixel may show a surface a little nearer than where
            // the ray crossed it (the ground, seen low), but less than a
            // quarter of the step: on the first ones, a post just before
            // the wave stays out of its reflection. None on the very first,
            // which starts at the wave: nothing nearer can be met)
            let floor_w = select(reached - min(0.1 * reached, 0.25 * max(c.w - reached, 0.0)), reached, i == 0u);
            if (depth * floor_w < c.z) {
                var lo = before;
                var hi = t;
                var hit = at;
                for (var k = 0u; k < 4u; k++) {
                    let mid = (lo + hi) * 0.5;
                    let m = start + (way - bend * mid) * mid;
                    let u = m.xy / m.w * vec2<f32>(0.5, -0.5) + 0.5;
                    let d = textureLoad(water_refl_depth, clamp(vec2<i32>(u * size), vec2<i32>(0), last), 0);
                    // (the same rule: what the ray passes behind is not met)
                    if (d * m.w > m.z && d * floor_w < m.z) {
                        hi = mid;
                        hit = u;
                    } else {
                        lo = mid;
                    }
                }
                return textureSampleLevel(water_refl_tex, lin_clamp, hit, 0.0).rgb;
            }
        }
        before = t;
        reached = c.w;
        t *= growth;
    }
    // Nothing on the way: the picture's far end, the sky with its clouds. A
    // steep facet looks past the picture's edge, higher than it goes: it
    // takes the sky at the edge. Where something nearer stands in front of
    // that sky, a boat between the camera and the wave, the ray left it
    // behind: the plain sky, or its colours would be strewn over the waves
    // far past it.
    let far = clamp(along.xy / max(along.w, 0.001) * vec2<f32>(0.5, -0.5) + 0.5, vec2<f32>(0.001), vec2<f32>(0.999));
    let depth = textureLoad(water_refl_depth, min(vec2<i32>(far * size), last), 0);
    if (depth * 2000.0 * max(along.w, 0.5) > start.z) { return sky_color(dir); }
    return textureSampleLevel(water_refl_tex, lin_clamp, far, 0.0).rgb;
}

fn water_pixel(in: WaterOut) -> vec4<f32> {
    if(water_excluded(in.world_pos)){discard;}
    if(water_fx_on(1u) || water_fx_on(16u)) {
        let depth=water_interface_depth(in.clip.w);
        // Single-sample interface coverage must also retain MSAA edge samples.
        let tolerance=0.6*(abs(dpdx(depth))+abs(dpdy(depth)))+0.000001;
        let first=textureLoad(water_interface,vec2<i32>(in.clip.xy),0);
        if(depth+tolerance<first){discard;}
    }
    let uv = screen_uv(in.clip.xy);
    let t = frame.camera_pos.w * 0.5;
    let rel = in.world_pos - frame.camera_pos.xyz;
    let dist = length(rel);
    let view_vec = rel / max(dist, 1e-4);

    // Enhanced water's waves move the surface: its detail (the region's
    // normal maps, the ripples, the spectrum's slopes and folds, the foam)
    // is read where this point of it lies before they move it (`in.rest`,
    // the vertex's own place), so it rides the water. A crest's ripples and
    // foam go forward with it as it passes and slide back over its top as
    // it moves on (Sea of Thieves' water does), and its slopes and folds
    // line up with the crest drawn, instead of the waves sliding under maps
    // fixed in place.
    let flow = select(in.world_pos.xy, in.rest, water_fx_on(1u));
    // SL wave layers (big wave + two little waves) from the normal map
    var v = flow;
    v.x += (cos(v.x * 0.08) + sin(v.y * 0.02)) * 6.0;
    let w1d = frame.water_waves.xy;
    let w2d = frame.water_waves.zw;
    let big = v * 0.04 + w1d * t * 0.055;
    let little1 = v * vec2<f32>(0.45, 0.9) + w2d * t * 0.13;
    let little2 = v * vec2<f32>(0.1, 0.2) + w1d * t * 0.1;
    let slot = frame.tex_slots.w;
    var wave1 = sample_tex(slot, big).xyz * 2.0 - vec3<f32>(1.0);
    var wave2 = sample_tex(slot, little1).xyz * 2.0 - vec3<f32>(1.0);
    var wave3 = sample_tex(slot, little2).xyz * 2.0 - vec3<f32>(1.0);
    if (slot == 0u) {
        wave1 = analytic_wave(flow, t * 2.0);
        wave2 = wave1;
        wave3 = wave1;
    }
    let wavef = (wave1 + wave2 * 0.4 + wave3 * 0.6) * 0.5;
    var n = wavef * frame.water_normal.xyz;
    n.z *= 2.0;
    let fine_dx=dpdx(in.world_pos.xy);
    let fine_dy=dpdy(in.world_pos.xy);
    let footprint=max(length(fine_dx),length(fine_dy));
    // (the GPU's maps, mipmapped and read anisotropically, resolve the
    // detail by the pixel's mean size on the water; the CPU's maps and the
    // ripple waves, read point by point, must fade by its longest side, or
    // they alias into bands across the sea: water_fx_ocean, water_micro)
    let detail_footprint=sqrt(max(length(fine_dx)*length(fine_dy),1e-10));
    // The terrain and the water's own level under this point, and the swell
    // at it: read once, for the wake, the normal and the foam below.
    var bed=vec2<f32>(0.0);
    if((water_fx.counts.z&31u)!=0u){bed=water_fx_bed(in.world_pos.xy);}
    var swell=WaterSwell(vec3<f32>(0.0),vec2<f32>(0.0),0.0,0.0,0.0,0.0,0.0,0.0,0.0,0.0);
    // the swash read here, for its foam
    var swash_at:WaterSeaAt;
    var swash_theta=0.0;
    // the sea left here by what stands in the water (piers, walls, decks)
    var shelter=1.0;
    // the open sea's share of the wind sea here (water_ocean_weights): less
    // over a short fetch, where the lakes' chop takes over
    var open=1.0;
    if((water_fx.counts.z&11u)!=0u){
        // where the sea is read: the wave depth (smoothed: no wall of
        // water at a step of the bed or a region's edge), the shelter and
        // the refracted swell
        let at=water_fx_sea_at(flow);
        shelter=at.shelter;
        open=water_ocean_weights(at.chop).x;
        swash_at=at;
        swash_theta=water_main_theta(water_fx.sea,at,frame.camera_pos.w)+water_swash_shift(at);
        swell=water_sea(flow,frame.camera_pos.w,water_fx.counts.w,water_fx.sea,at,water_fx_ocean(flow,footprint,true,at),footprint);
    }
    let rest=flow;
    let wake=water_wake_at(in.world_pos.xy,in.level,bed.y);
    let furrow=1.0-smoothstep(0.003,0.035,-wake.z)*0.7;
    // the GPU's finer maps of the wind sea, when on (water_fx_fine)
    var fine=WaterFine(vec2<f32>(0.0),0.0,0.0);
    // the gradient of its fold on the water (per metre), for the small
    // crests' lips below: taken here, while the control flow is uniform
    // (screen derivatives are not allowed after the underwater return)
    var fold_grad=vec2<f32>(0.0);
    if(water_fx_on(1u)) {
        let micro=water_micro(flow,frame.camera_pos.w,water_fx.counts.w,footprint);
        let detail=clamp(length(frame.water_normal.xy)*0.35,0.5,1.5);
        // The wind's ripples: a shimmer in a calm, stronger as it blows, in
        // gust patches (cat's paws) drifting with it across a lake.
        let u=water_fx.sea.wind.z;
        let gusts=smoothstep(0.35,0.75,water_fx_noise((in.world_pos.xy-water_wind_drift(water_fx.sea,0.5,0.08))*0.035));
        let ripple=mix(0.35,1.6,smoothstep(0.5,9.0,u))*mix(1.0,mix(0.6,1.5,gusts),smoothstep(0.5,3.0,u));
        // and the wakes of those in it stand out more the calmer it is
        let stir=mix(1.6,1.0,smoothstep(0.1,0.6,water_fx.sea.frame.w));
        // Where the spectrum's wind sea blows, its own short cascade has
        // the ripples, in the wind's way: the region's normal maps and the
        // fixed ripple waves on top of it doubled the slopes into a regular
        // egg-crate of round blobs (plain under an overcast sky). They stay
        // as fine detail (a fifth of it once the spectrum's ripples are
        // up: more of it put SL's pattern into the glints), and in full on
        // a calm.
        let spectral=select(0.0,smoothstep(2.0,7.0,u),water_fx.sea.shore.w>0.0);
        // and its short waves and finest ripples from the GPU's finer
        // maps, jagged, as calm as the sea here (the shelter); the foam
        // their folds leave joins the long chop's
        fine=water_fx_fine(flow,fine_dx,fine_dy,swell.chop*shelter,open);
        // (the foam the crests leave is the CPU maps' alone, whose folds
        // the whitecaps' are measured on: the finer maps' short waves,
        // drawn in more detail, fold far past them, and taking their foam
        // too covered a gale's sea in pale streaks)
        // (dpdx = g·∂p/∂x and dpdy = g·∂p/∂y, solved for g)
        let fold_x=dpdx(fine.fold);let fold_y=dpdy(fine.fold);
        let fold_det=fine_dx.x*fine_dy.y-fine_dx.y*fine_dy.x;
        if(abs(fold_det)>1e-12){fold_grad=vec2<f32>(fine_dy.y*fold_x-fine_dx.y*fold_y,fine_dx.x*fold_y-fine_dy.x*fold_x)/fold_det;}
        n=normalize(vec3<f32>((n.xy*0.18*(1.0-0.8*spectral)-micro.xy*detail*ripple*(1.0-0.8*spectral))*furrow,1.0)+water_fx_normal(in.world_pos.xy,in.level,wake.xy*stir,swell.gradient+fine.slope*furrow,bed.x));
    } else { n=water_unit(n+water_fx_normal(in.world_pos.xy,in.level,wake.xy,swell.gradient,bed.x)); }
    // waterF.glsl: the reflection follows the waves scaled by the EEP normal
    // scale (wave_ibl), the sun glint the unscaled waves flattened with
    // distance (enhanced water off). With a normal scale of 0, wave_ibl is
    // normalize(0), NaN on the GPU, and what follows depends on the driver:
    // NaN through mix/max, or a probe lookup giving 0. We take the latter:
    // the water keeps its refraction and fog and loses its reflection,
    // which is what the reported region shows in the Legacy Viewer (a flat,
    // dark sea) and what its creator chose. That rule holds with enhanced
    // water on too: its own normals would otherwise mirror the sky.
    // legacy_water: no enhanced effect at all (the master switch off gives
    // no flag; bit 1 alone is only its Waves option)
    let legacy_water = water_fx.counts.z == 0u;
    var wave_ibl = wavef * frame.water_normal.xyz;
    wave_ibl.z *= 2.0;
    let legacy_reflects = length(wave_ibl) > 1e-6;
    var legacy_glint_n = n;
    if (legacy_water) {
        let vdu = clamp(-view_vec.z * 2.0, 0.0, 1.0);
        let up_bias = max(dist, 32.0) / 32.0 * (1.0 - vdu);
        legacy_glint_n = water_unit(water_unit(wavef) + vec3<f32>(0.0, 0.0, up_bias));
    }

    // Below water, transmit the world through the moving Snell window and
    // reflect the submerged scene at grazing angles. The sky itself is unchanged.
    let geometric=cross(dpdx(in.world_pos),dpdy(in.world_pos));
    let up=geometric*select(-1.0,1.0,geometric.z>=0.0);
    // (from under the water only: a crest the chop folds over shows its
    // back to a camera in the air, and its underside, fogged as if the
    // camera looked up through the whole sea, was a dark dash on every
    // crest far out in a gale, through the haze, which
    // it never took: the human, 2026-11-29. From the air it is the surface.)
    let below=camera_underwater() && dot(frame.camera_pos.xyz-in.world_pos,up)<0.0;
    if(below) {
        return vec4<f32>(water_underside(in.world_pos,in.level,view_vec,n),1.0);
    }

    let d0 = scene_depth_at(uv);
    // The foam of enhanced water, how much of it: here, while the terrain
    // and the swell it shares with the normal are at hand (kept any longer,
    // they weigh on the whole shader, the plain water included), and before
    // the sun's shadow, looked up only where the glint or the foam shows it.
    var foam = 0.0;
    // the whitecaps' foam before its lace, how old it is (0 fresh, 1 old)
    // and the lace's thickness where it shows (the foam's look, below)
    var foam_body = 0.0;
    var foam_age = 0.0;
    // what the crests left behind, as it thins: drawn apart from the
    // fresh foam (strands and streaks only, below)
    var old_foam = 0.0;
    var foam_thick = 0.6;
    if((water_fx.counts.z &14u)!=0u) {
        let p=in.world_pos.xy;let depth=max(in.level-bed.x,0.0);
        // Shore depth always comes from terrain, never an avatar or submerged
        // mesh in the opaque depth. Contact refinement is masked below.
        foam=smoothstep(0.3,0.95,water_fx_foam(p))*0.55;
        let rough=water_fx.sea.frame.w;
        // Without the wind's waves, timed bands of foam lap the shore. With
        // them, the waves' own breakers and swash whiten it (below): the
        // timed bands, unrelated to the sea, drew thin lines on a calm lake.
        if(water_fx_on(2u) && !water_fx_on(1u) && depth<2.0) {
            // Travel along the depth gradient: the front approaches every coast orientation.
            let phase=depth*3.4+frame.camera_pos.w*1.25+water_fx_noise(p*0.32)*1.1;
            let breaker=pow(max(sin(phase),0.0),4.0);
            let runup=0.12+0.28*sin(frame.camera_pos.w*0.6+water_fx_noise(p*0.15));
            let front=exp(-pow((depth-0.18-runup)*5.0,2.0));
            foam=max(foam,front*breaker*0.95);
            foam=max(foam,breaker*exp(-pow((depth-0.7)*2.8,2.0))*0.65);
        }
        if(water_fx_on(4u) && d0>0.0) {
            // the obstacles' field is read only where something stands
            // behind the surface
            let contact=water_fx_sample(p).w;
            if(contact>0.02) {
                let hit=world_from_depth(uv,d0);
                let ground=water_fx_bed(hit.xy).x;
                let clearance=in.level-hit.z;
                // The visible intersection refines the proxy to the actual mesh silhouette.
                let obstacle=smoothstep(0.18,0.55,hit.z-ground);
                foam+=obstacle*(1.0-smoothstep(0.03,0.42,clearance))*smoothstep(-0.08,0.03,clearance)*0.45*contact;
            }
        }
        // breakers: the shore train as it breaks on a beach, and the wind's
        // waves where flat shallows are too shallow for them (a sandbar).
        // By the beach's surf similarity: on a gentle beach the waves spill,
        // foam rolling down their whole front; on a steeper one they plunge,
        // white along the crest; on rocks and walls they crash, churning
        // white where they hit. The swash's thin leading edge is white too.
        if(water_fx_on(2u) && water_fx_on(1u) && swell.breaking>0.01) {
            let plunge=smoothstep(0.4,1.2,swell.surf);
            let crash=smoothstep(2.5,4.0,swell.surf);
            // (a spilling wave's white runs down its front from the crest,
            // not over its whole back: from the middle of the wave up it
            // laid a smooth sheet round every gentle shore)
            let spilling=smoothstep(0.0,0.6,swell.crest)*0.85;
            let plunging=smoothstep(0.35,0.95,swell.crest);
            // The waves lean and steepen from where they start to break
            // (`breaking`, as the depth holds them), but they foam up white
            // only as they break in earnest, over the last of the shallows
            // before the beach: whitened all the way in from where they
            // started, a big swell laid a smooth sheet with a hard rim round
            // every island ("only should really start to foam up when
            // breaking on the beach", the human, 2026-11-29). Broken into
            // patches that drift with the water, its edge ragged.
            // (crisper: a finer octave and a narrow cut, and thinner behind
            // the white front, so the foam texture tears it into a lace, as
            // a real surf's; two soft octaves cut wide drew blurred blotches,
            // the human, 2026-11-30)
            let blots=water_fx_noise(p*0.17+vec2<f32>(frame.camera_pos.w*0.04,0.0))*0.5
                +water_fx_noise(p*0.53+vec2<f32>(7.0,frame.camera_pos.w*0.07))*0.3
                +water_fx_noise(p*1.7+vec2<f32>(2.3,frame.camera_pos.w*0.12))*0.2;
            let earnest=smoothstep(0.6,0.78,swell.breaking+(blots-0.5)*0.4);
            foam=max(foam,earnest*mix(spilling,plunging,plunge)*(0.45+0.4*rough)*(0.6+0.4*blots));
            // the water over the bed now, the swash's sheet included
            let wet=in.world_pos.z-bed.x;
            foam=max(foam,crash*swell.breaking*exp(-max(wet,0.0)*2.5)*(0.6+0.4*rough));
        }
        // the swash: its lace of foam over the water running up and back
        // (the backwash's sheet on the sand draws the same lace). (A thin
        // white line at its edge followed the coarse bathymetry, not the
        // real waterline, and drew a line along every beach: left out.)
        if(water_fx_on(2u) && swell.swash>0.01) {
            let reach=water_swash_reach(water_fx.sea,swash_at,water_sets(water_fx.sea,swash_at,flow,frame.camera_pos.w,water_swash_shift(swash_at)));
            foam=max(foam,swell.swash*water_swash_foam(p,swash_at,swash_theta,reach)*(0.7+0.25*rough)*water_fx.sea.look.x);
        }
        // Whitecaps: where the crests fold over (the displacement's Jacobian
        // under 1: `breakers` above 0, the chop's own). A breeze whitens a crest here and
        // there, a gale most of them (whitecap coverage grows about as
        // U^3.4): the fold it takes falls with the roughness. Each cap is a
        // dense core on the fold in a thinner veil the pattern tears, so it
        // fades into the water instead of reading as a cut-out flake. The
        // patches are drawn out along the wind and drift with it. (Long wind
        // streaks between the crests read as painted stripes: left out.)
        // (from a fresh breeze on: a Beaufort 4 sea already shows scattered
        // white horses)
        // (as many as the wind makes on the sea drawn: Monahan's coverage,
        // water_cap_folds. A fold falling by hand with the wind whitened
        // some four tenths of a near gale's sea, where whitecaps cover a
        // twentieth, and the faint veil's edges, cut on the CPU maps' coarse
        // fold, drew grey jagged shapes in the shade.)
        // (the veil starts on a real fold, however rough the sea: from
        // `cap_start - 0.12`, under 0 past a strong breeze, a sea that does
        // not fold at all, a swell with no chop or a lake's flat water,
        // took the veil wherever the gusts' patches lay, as large white
        // blotches)
        let folds=water_cap_folds(water_fx.sea);
        let cap_start=folds.x;
        let veil_start=folds.y;
        // Foam has a life (Beaufort 6 to 8: "foam from breaking waves
        // begins to be blown in streaks along the direction of the wind"):
        // a burst where a crest breaks, then what it leaves, stretched out
        // downwind behind the wave as it thins, then a lace of strands
        // that dissolves. The maps keep each crest's fold where it broke,
        // fading over some 4.5 s and spread along the wind (water_fft.rs
        // `linger`); `left` is it against the fold a whitecap starts at:
        // 1 as the crest breaks, falling to nothing some 10 s after. It
        // showed only while still past that fold, a second or so, so every
        // patch on the sea was a fresh one and no crest left a trail ("all
        // the foam is the same age", 2026-11-27). `foam_age` (0 fresh, 1
        // old) draws the old foam's lace streaked along the wind, thinner
        // and greyer; `foam_body`, the foam before its lace, the bubbles
        // the breaking drove under the surface (the glow below).
        let left=clamp(swell.linger/max(cap_start,0.06),0.0,1.5);
        if(water_fx_on(8u) && (swell.breakers>veil_start-0.04 || left>0.12)) {
            let along=water_wind_frame(water_fx.sea,p);
            let drift=vec2<f32>(water_wind_run(water_fx.sea,0.3,0.04),0.0);
            // warped, so the patches never line up in straight dashes along
            // the wind
            let q=along-drift;
            let warp=vec2<f32>(water_fx_noise(q*0.045),water_fx_noise(q*0.045+vec2<f32>(3.1,8.7)))-0.5;
            let w=q+warp*vec2<f32>(10.0,6.0);
            let windpatch=0.65*water_fx_noise(w*vec2<f32>(0.11,0.19))+0.35*water_fx_noise(w*vec2<f32>(0.27,0.4)+vec2<f32>(9.0,2.0));
            let gusty=smoothstep(0.3-0.25*rough,0.75-0.25*rough,windpatch);
            // (each eased in round its fold, half there at it: the folds
            // mark the share of the sea each covers. From the fold up to
            // 0.35 past it, as it was, only the crests far past it turned
            // white, a fraction of Monahan's share, and the chop looked
            // bare: "the old foam is completely gone from the chops", the
            // human, 2026-11-27)
            let core=smoothstep(cap_start-0.06,cap_start+0.12,swell.breakers);
            let veil=smoothstep(veil_start-0.04,veil_start+0.08,swell.breakers);
            // what the crests left: thick at first, thinning as it fades
            let trail=smoothstep(0.12,0.9,left)*(1.0-core);
            // (the Sea panel's foam: more or less of it)
            // (past 100 %, more of the dense core only: the veil and what
            // lingers, turned up with it, spread the faint foam behind every
            // crest into a grey haze)
            let soft=min(water_fx.sea.look.x,1.0);
            // (what the crests left is drawn apart from the fresh foam, its
            // strands and streaks alone, however young: mixed into one
            // amount with the fresh, a trail took the fresh lace's soft veil
            // and the bubbles' glow, and showed as a long see-through sheet,
            // the coarse maps' texels in its edges. The fresh foam of a
            // breaking crest is its fold, `core`. "White stripes", on the
            // grid, 2026-11-28 and 29; only the long cascade leaves foam
            // now, water_fft.rs `linger`)
            let left_behind=trail*0.42*soft*gusty;
            foam+=(core*(0.5+0.35*rough)*water_fx.sea.look.x+veil*0.28*soft)*gusty;
            old_foam=left_behind;
            foam_age=select(0.0,old_foam/max(foam+old_foam,1e-4),old_foam>0.0);
        }
        // The crests of the small wind waves: a young wind sea's short waves
        // are steep however small, and from a gentle breeze on (Beaufort 3,
        // some 4 m/s: "crests begin to break") their tips spill over in thin
        // white lips, long before whole whitecaps (above) form. Where the
        // GPU's short cascade alone pinches the surface together (its own
        // fold, `fine.fold`: the sea's whole fold takes the long swell with
        // it and seldom reaches the threshold on a small crest), a crisp
        // sliver along the crest, more of them the harder it blows, torn
        // into dashes a metre or two long that run with the short waves.
        // Read through the maps' mips, it fades far out before it aliases.
        // (On a 7 m/s sea the fold passes 0.2 only along the small crests'
        // tops, in slivers a few centimetres to decimetres wide and up to a
        // couple of metres long, and seldom passes 0.3 (seen in the demo
        // with the fold drawn in colour): those slivers are the lips. A
        // lower threshold drew the fold's broad patches, soft white smudges
        // a metre or two wide. A crest spills forward, so the side of the
        // sliver the fold falls downwind from takes the lip.)
        // (`fold_grad`: the fold's gradient on the water, read with `fine`)
        // (drawn after the foam texture's lace, below, as it is: the lace,
        // made to tear whitecaps, tore a thin lip into a faint grey veil)
        var lip_foam=0.0;
        if(water_fx_on(8u) && water_fine_on() && fine.fold>0.12) {
            let u=water_fx.sea.wind.z;
            // (the fold the lips take stays put as the wind rises: the
            // short waves steepen with it, and their fold is what grows. It
            // fell to 0.14 in a gale, and the tops of nearly every small
            // wave went white, in stripes across the sea: "a zebra", the
            // human, 2026-11-27)
            let start=mix(0.27,0.2,smoothstep(4.0,12.0,u));
            let toward=water_fx.sea.wind.xy;
            let steep=length(fold_grad);
            let leading=smoothstep(-0.2,0.5,-dot(fold_grad,toward)/max(steep,1e-6));
            let lip=smoothstep(start,start+0.06,fine.fold)*leading;
            // (running at the short waves' phase speed, some 1.5 to 3 m/s:
            // as far as they have run, Sea::run, never that speed times the
            // clock)
            let crest_way=water_wind_frame(water_fx.sea,rest)-vec2<f32>(water_fx.sea.run.z,0.0);
            let dash=smoothstep(0.32,0.62,water_fx_noise(crest_way*vec2<f32>(0.35,0.7)+vec2<f32>(0.0,frame.camera_pos.w*0.06)));
            // (the shelter is in the fold already: the maps are read at the
            // chop it leaves)
            // From a strong breeze on, only on the larger waves' crests that
            // are close to breaking white (the chop's fold nearing the
            // whitecaps' veil: Monahan's share of the sea, water_cap_folds),
            // as a rough sea's foam tips only its bigger waves (Sea of
            // Thieves' wave-peak mask alike); in a breeze, where whitecaps
            // are rare, the small waves' lips are the first white and stay.
            let larger=smoothstep(veil_start-0.15,veil_start,swell.breakers);
            let gated=mix(1.0,larger,smoothstep(7.0,12.0,u));
            lip_foam=lip*dash*gated*smoothstep(3.5,7.0,u)*0.9*min(water_fx.sea.look.x,1.5);
        }
        // Fine breaking filaments already have a narrow, resolved footprint.
        // Applying the coarse accumulation threshold twice erased slow swimmers.
        // The torn pattern is the costly part: one for both, and none where
        // neither the field (under 0.08) nor a wake has foam to tear.
        var wake_foam=0.0;
        if(water_fx_on(4u)){wake_foam=smoothstep(0.018,0.18,wake.w);}
        foam_body=foam;
        if(foam>=0.08 || wake_foam>0.0 || old_foam>0.02) {
            if(water_foam_textured()) {
                // the foam texture's lace, filtered along the pixel's own
                // span on the water (water_foam_lace_grad: by one size for
                // the pixel, its mean or its longest side, it either
                // stepped from pixel to pixel along the view, or gave way
                // to its smooth average close in)
                // (where the waves break and the swash runs, read where the
                // water is drawn, not where it rests: short steep waves
                // leaning forward moved it far, and the lace squeezed on
                // their fronts and stretched on their backs as it came in
                // to the shore, the human, 2026-11-30. Faded from one to
                // the other, not read between them: a place between the two
                // folded the lace into itself on each crest.)
                let drawn=clamp(max(swell.breaking,swell.swash),0.0,1.0);
                var lace=water_foam_lace_grad(rest,fine_dx,fine_dy);
                if(drawn>0.0){lace=mix(lace,water_foam_lace_grad(in.world_pos.xy,fine_dx,fine_dy),drawn);}
                foam_thick=lace.y;
                // Old foam, what a crest left as it thins, keeps fewer of
                // its strands as it goes, each still drawn, rather than a
                // fainter sheet: near, the streaked lace's strands, the
                // more of them cut away the thinner it is; where they are
                // too fine to draw (a pixel past 7 cm on the water, a few
                // metres from the camera), long thin streaks along the wind
                // of its own, metres long and a decimetre or two across,
                // drifting downwind as the foam does; farther out, their
                // faint average. (Through the lace's cover, made for fresh
                // whitecaps, a trail's 0.1 to 0.4 came out at a few
                // hundredths, and where the strands were too fine it was
                // faded out: every trail vanished half a second after its
                // crest broke, all but under the camera. Seen in motion in
                // the demo, 2026-11-28.)
                var old=0.0;
                if(old_foam>0.02) {
                // (its lace streaked along the wind: water_foam_streak_grad)
                let streak=water_foam_streak_grad(rest,fine_dx,fine_dy);
                let thin=smoothstep(0.02,0.4,old_foam);
                let cut=mix(0.86,0.5,thin);
                let strands=smoothstep(cut,cut+0.12,streak.x);
                let wl=water_wind_frame(water_fx.sea,rest)-vec2<f32>(water_wind_run(water_fx.sea,0.02,0.004),0.0);
                let bend=water_fx_noise(wl*vec2<f32>(0.05,0.2))-0.5;
                let band=water_fx_noise(vec2<f32>(wl.x*0.18,(wl.y+bend*2.5)*2.2));
                // (the lines give way to a faint average before a pixel
                // spans a fifth of their spacing: kept sharper, they
                // shimmered into bands racing across the sea as the view
                // moved; and that average is faint: a quarter of the foam,
                // every trail far off read as an even pale band, the sea
                // striped white, on the grid, 2026-11-28)
                let lines=mix(smoothstep(cut-0.12,cut+0.06,band),0.1*thin,smoothstep(0.03,0.09,footprint));
                old=mix(lines,strands,streak.z)*mix(0.45,0.85,thin);
                }
                foam=max(water_foam_lace_cover(foam,lace),old);
                foam+=wake_foam*water_foam_lace_cover(0.7,lace)*0.7;
            } else {
                let pattern=water_foam_pattern(p,footprint);
                foam=water_foam_coverage(foam+old_foam*0.5,pattern)+wake_foam*water_foam_coverage(1.0,pattern)*0.55;
            }
        } else {
            foam=0.0;
        }
        foam=max(foam,lip_foam);
        // (over the swash's sheet the water stands above the still level)
        // (the swash is a sheet of a few centimetres: its foam stays on it
        // until it is gone, instead of fading with the thin water)
        let thick=max(depth,in.world_pos.z-bed.x);
        foam=clamp(foam,0.0,1.0)*mix(smoothstep(0.0,0.06,thick),smoothstep(-0.002,0.012,thick),clamp(swell.swash,0.0,1.0));
    }

    // fresnel (calculateFresnelFactors)
    let fs = frame.water_params.y;
    let fo = frame.water_params.z;
    var df3 = max(vec3<f32>(0.0), vec3<f32>(
        dot(view_vec, wave1), dot(view_vec, (wave2 + wave3) * 0.5), dot(view_vec, wave3)) * fs + vec3<f32>(fo));
    df3 *= df3;
    let df2 = max(vec2<f32>(0.0), vec2<f32>(df3.x + df3.y + df3.z, dot(view_vec, water_unit(wavef)) * fs + fo));

    // refraction of the scene behind the surface
    let dmod = sqrt(dist);
    let waver = wavef * 3.0;
    let ref_scale = 0.018;
    var distortion=waver.xy*ref_scale/max(dmod,1.0)*2.0;
    if(water_fx_on(1u) || water_fx_on(16u)){distortion=n.xy*0.08/max(dmod,1.0);}
    var distort2=clamp(uv+distortion,vec2<f32>(0.0),vec2<f32>(0.999));
    let surf_dist = dist;
    var refr_dist = 1e5;
    if (d0 > 0.0) {
        refr_dist = distance(world_from_depth(uv, d0), frame.camera_pos.xyz);
    }
    // shoreline: no distortion where the water is shallow
    let fade = clamp((refr_dist - surf_dist) / 10.0, 0.0, 1.0);
    if(water_fx_on(1u) || water_fx_on(16u)) {
        let water_path=clamp(refr_dist-surf_dist,0.0,30.0);
        distort2=clamp(uv+n.xy*min(water_path*0.018,0.16)/max(dmod*0.5,1.0),vec2<f32>(0.0),vec2<f32>(0.999));
    }
    distort2 = mix(uv, distort2, min(1.0, fade * 10.0));
    var d1 = scene_depth_at(distort2);
    var ref_pos = frame.camera_pos.xyz + view_vec * 1e5;
    if (d1 > 0.0) {
        ref_pos = world_from_depth(distort2, d1);
    }
    if (distance(ref_pos, frame.camera_pos.xyz) < surf_dist - 0.05) {
        // the distorted sample is in front of the water: don't refract it.
        // The depth goes back to the pixel's own with it: kept, the depth of
        // what stands in front (a leaf, a cliff's edge) left the void behind
        // deep water without its fog below, and the bare sky showed as white
        // ripples along everything standing over the sea.
        distort2 = uv;
        d1 = d0;
        ref_pos = frame.camera_pos.xyz + view_vec * refr_dist;
    }
    var fb = textureSampleLevel(scene_tex, lin_clamp, distort2, 0.0).rgb;
    // Fog of the water volume between the surface and the refracted point.
    if (water_fx_on(256u)) {
        let source_fog=water_source_fog(ref_pos);
        fb=max(fb-source_fog.color,vec3<f32>(0.0))/max(source_fog.transmission,vec3<f32>(0.05));
        // (the depth its light comes from: where nothing is drawn behind
        // (the sky over a crest, the void past the regions), the water's
        // some 60 m along the view, not the far end's: that is none just
        // over the horizon and kilometres just under it, and a wave's face
        // drew the horizon through it as a hard line, pale over it, dark
        // under it, the human, 2026-12-01)
        var end_depth=max(in.level-ref_pos.z,0.0);
        if(d1<=0.0){end_depth=max(in.level-(in.world_pos.z+view_vec.z*60.0),0.0);}
        let volume=water_fog_segment(ref_pos-in.world_pos,frame.water_normal.w,0.0,end_depth);
        fb=fb*volume.transmission+volume.color;
    } else if (d1 <= 0.0) {
        // Legacy fog: what lies under the water holds its own already, each
        // layer by its own depth (water_fogs_source; waterF.glsl adds none
        // to its screen copy). Only where nothing was drawn behind the
        // surface (the void, the sky under the horizon) does the water take
        // its fog here, to its far end.
        let wf = water_fog_view(ref_pos - frame.camera_pos.xyz, frame.water_fog.w);
        fb = fb * wf.transmission + wf.color;
    }

    // reflection: planar texture, screen-space rays, or the sky
    var r = reflect(view_vec, normalize(mix(vec3<f32>(0.0, 0.0, 1.0), n, 0.6)));
    // the direction the sky and the probes are read along: kept above the
    // horizon for Aurora's softened normal; along wave_ibl's ray as it is,
    // as doProbeSample reads it. A steep facet then reflects the probe's
    // lower half, not the sky flipped up, which put a second sun on the
    // water beside the glint (the Legacy Viewer shows one)
    var sky_dir = vec3<f32>(r.x, r.y, abs(r.z));
    if (legacy_water && legacy_reflects) {
        r = reflect(view_vec, normalize(wave_ibl));
        sky_dir = r;
    }
    var radiance = vec3<f32>(0.0);
    if (frame_misc().z > 0.5) {
        // (not at Low water quality: the trace adds a third to the water's
        // time there, 0.65 ms on an RTX 2070 at 1600 x 900, and Low is for
        // the weakest GPUs)
        if (water_fx_on(1u) && water_fx.counts.w > 0u) {
            // Enhanced water's waves: each one looks along its own ray. By
            // the waves' own slope, with a third of the ripples' on it: in
            // full, neighbouring pixels looked at the sky, the shore and the
            // next wave in turn, a grain over the whole sea. Far off, where
            // a pixel spans the waves, it settles to their mean.
            let far_off = smoothstep(0.15, 1.2, footprint);
            // (the ripples much sooner: on a crest seen edge-on, two pixels side
            // by side are on two ripples, and one took the sky, the other the
            // pier over it, a speckle)
            let ripple_off = smoothstep(0.02, 0.25, footprint);
            let wave = -swell.gradient;
            let ripple = n.xy / max(n.z, 0.2) - wave;
            let tilt = wave * mix(1.0, 0.5, far_off) + ripple * mix(0.35, 0.08, ripple_off);
            let ray = reflect(view_vec, normalize(vec3<f32>(tilt, 1.0)));
            // What stands low over the sea is hidden from a tilted facet by
            // the waves around it, all of it once its ray goes well down: it
            // meets the next wave there. None of this without a slope, where
            // every ray goes up.
            let slope = length(tilt);
            let hidden = (1.0 - smoothstep(-0.35 * slope - 0.05, 0.15 * slope, ray.z)) * (1.0 - far_off);
            if (hidden < 1.0 && legacy_reflects) {
                radiance = water_mirror(in.world_pos, normalize(vec3<f32>(ray.xy, max(ray.z, 0.001))));
            }
            // (the next wave's near face: mostly the water's own colour,
            // with a little of the sky)
            radiance = mix(radiance, mix(fb, frame.sky_horizon.rgb * 0.3, 0.25), hidden);
        } else {
            // the planar reflection stands for the sky and the probes:
            // neither is read under it
            let ruv = clamp(uv + n.xy * 0.035 / max(dmod * 0.25, 1.0), vec2<f32>(0.001), vec2<f32>(0.999));
            radiance = textureSampleLevel(water_refl_tex, lin_clamp, ruv, 0.0).rgb;
        }
    } else {
        radiance = sky_color(vec3<f32>(sky_dir.x, sky_dir.y, abs(sky_dir.z)));
        if (probes_on()) {
            // without a planar reflection the water reflects its probes
            // as blurred as the EEP asks (doProbeSample: lod = (1 - gloss) x
            // max lod, gloss = 1 - blur_multiplier): a sharp sun disc and haze
            // at lod 0 whitened the surface
            let lod = clamp(frame.water_params.w, 0.0, 1.0) * probe_max_lod();
            let s = sample_probes_water(in.world_pos, in.clip.xy, sky_dir, lod);
            if (s.w > 0.0) {
                radiance = s.rgb;
            }
        }
        if (frame_misc().y > 0.5) {
            let hit = ssr_trace(in.world_pos + vec3<f32>(0.0, 0.0, 0.02), r, select(40,16 + i32(water_fx.counts.w) * 12,water_fx.counts.z!=0u));
            radiance = mix(radiance, hit.rgb, hit.a);
        }
    }
    if (!water_fx_on(512u)) { radiance *= df2.y; }
    if (!legacy_reflects) { radiance = vec3<f32>(0.0); }

    // sun glint (punctual light, roughness = blur multiplier)
    let l = normalize(frame.sun_dir.xyz);
    let vv = -view_vec;
    let h = normalize(l + vv);
    var rough=clamp(frame.water_params.w,0.02,1.0);
    if(water_fx_on(1u)){rough=clamp(rough*0.65+footprint*0.06,0.035,0.25);}
    rough=mix(rough,0.055,smoothstep(0.004,0.045,-wake.z)*0.65);
    // The wave detail a pixel no longer draws still tilts the water under
    // it: its slopes' variance widens the sun's lobe instead (LEAN mapping:
    // Olano and Baker, 2010; GGX's alpha about √2 times the slopes' RMS), so
    // the far sea keeps a rough, broad glitter rather than turning into a
    // smooth mirror past where its waves fade. The sea's mean square slope
    // is Cox and Munk's (0.003 + 0.00512 U), about a tenth of it in the
    // long chop, half in the short waves, the rest in the finest ripples
    // (water_ocean_gpu.rs's test), each lost as it is filtered out. That
    // share of the glint is drawn as water reflects (water_broad_glint):
    // the Legacy Viewer's glint, tuned for a sharp point, whitened the whole
    // sea once widened.
    var broad_share = 0.0;
    var broad_alpha = 0.0;
    if (water_fx_on(1u) && water_fx.sea.shore.w > 0.0) {
        let msq = (0.003 + 0.00512 * water_fx.sea.wind.z) * min(swell.chop, 1.5);
        let long_kept = 1.0 - smoothstep(0.5, 2.0, 0.63 * footprint);
        let short_kept = select(1.0 - smoothstep(0.5, 2.0, 2.5 * footprint), 1.0 - smoothstep(0.1, 0.5, detail_footprint), water_fine_on());
        let lost = msq * (0.11 * (1.0 - long_kept) + 0.51 * (1.0 - short_kept) + 0.38 * (1.0 - fine.kept));
        let a = rough * rough;
        broad_alpha = min(sqrt(a * a + 2.0 * lost), 0.5);
        broad_share = clamp(lost / max(msq, 1e-5), 0.0, 1.0);
    }
    // (the sun's glints see the finest facets steeper than the reflection
    // does: Sea of Thieves' glints, and a real sea's under a low sun, are
    // the ripples' sharp faces catching it one by one; at their real slope
    // the broad waves' gloss outshone them)
    var gn = select(n, legacy_glint_n, legacy_water);
    if (!legacy_water && water_fine_on()) {
        gn = normalize(vec3<f32>(n.xy - fine.slope * 0.8 * furrow, n.z));
    }
    // waterF.glsl: punctual = clamp(nl x (diffPunc + specPunc), 0, 10) x
    // sunlit_linear x shadow x atten, metallic 1 (no diffuse), roughness the
    // blur multiplier, F0 the `specular` uniform (LLDrawPoolWater: the
    // light's colour normalized, x (1.5 + 6 x its horizontal part squared),
    // made linear). The sun colour used to multiply the highlight before the
    // clamp: its faint tail became a second, larger sun beside the reflected
    // one (the Legacy Viewer shows one).
    let light_rgb = frame.sky_obj_light.rgb;
    let light_hue = select(vec3<f32>(0.0), light_rgb / max(length(light_rgb), 1e-6), dot(light_rgb, light_rgb) > 0.0);
    let spec_color = srgb_to_linear(light_hue * (1.5 + 6.0 * dot(l.xy, l.xy)));
    let perceptual = select(rough, frame.water_params.w, legacy_water);
    let atm = ll_atmos(in.world_pos - frame.camera_pos.xyz);
    // calcAtmosphericVarsLinear: sunlit made linear only on a sky with a
    // probe ambiance, then x sky_sunlight_scale (1.5)
    let sunlit_linear = select(srgb_to_linear(atm.sunlit), atm.sunlit, frame_sky_ll().x > 0.5) * 1.5;
    // Enhanced water's sea takes the sun as the disc it is, not a point
    // (Karis 2013, "Real Shading in Unreal Engine 4": the light's direction
    // moved to the point of the disc nearest the reflected ray, and the lobe
    // widened by the disc's size, its energy kept). Its ripples are sharp
    // enough (roughness down to 0.035) that a point sun made each facet a
    // pinprick; as a disc, every facet that sees any of it shines, and a low
    // sun draws a broad, broken path. (Twice the sun's 0.27°: its bright
    // aureole too.) The legacy water keeps its point light.
    var sun_l = l;
    var sun_norm = 1.0;
    if (water_fx_on(1u) && !legacy_water) {
        let radius = WATER_SUN_RADIUS;
        let r = reflect(-vv, gn);
        let to_ray = dot(l, r) * r - l;
        sun_l = normalize(l + to_ray * clamp(radius / max(length(to_ray), 1e-6), 0.0, 1.0));
        let a = max(perceptual, 8.0 / 255.0) * max(perceptual, 8.0 / 255.0);
        let widened = clamp(a + radius * 0.5, 0.0, 1.0);
        // (Karis' normalization is (a / widened)²: kept to its root, the
        // disc's facets shine as a sea's do, where the full one dimmed the
        // whole path below the point sun's: past white either way, that
        // one's energy was not seen)
        sun_norm = a / widened;
    }
    var glint_lit = legacy_water_punctual(gn, vv, sun_l, perceptual, spec_color) * sun_norm * sunlit_linear * atm.atten;
    if (broad_share > 0.0) {
        let broad = water_broad_glint(gn, vv, l, broad_alpha) * srgb_to_linear(light_hue) * sunlit_linear * atm.atten;
        glint_lit = mix(glint_lit, broad, broad_share);
    }
    // The sun's shadow, the costliest lookup of the surface, only where
    // something shows it: the glint, a narrow lobe that is next to nothing
    // over most of the water (under WATER_GLINT_FLOOR, a thousandth of the
    // smallest step an 8-bit image can show), or the foam.
    var shadow = 1.0;
    // (the glitter, below, strews sparkles wider than the glint's lobe)
    let glitter_on = water_fx_on(1u) && !legacy_water && l.z > 0.0;
    if (foam > 0.0 || max(glint_lit.r, max(glint_lit.g, glint_lit.b)) > WATER_GLINT_FLOOR || (glitter_on && dot(n, h) > 0.92)) {
        shadow = shadow_lift(shadow_factor(in.world_pos, vec3<f32>(0.0, 0.0, 1.0), dist));
    }
    let punctual = glint_lit * shadow;

    // Sun glitter, far out: where a pixel spans the finest ripples (nearer,
    // their own jagged facets draw the glints: water_fx_fine), the tiny
    // facets under it each throw the sun's disc back for a moment:
    // sparkles strewn along the sun's path, wider the rougher the sea. One
    // facet per cell of a pixel and a half or more, tilted at random and
    // drawn again five times a second (each cell on its own beat).
    var glitter = vec3<f32>(0.0);
    if (glitter_on && dot(n, h) > 0.92 && fine.kept < 0.98) {
        let spread = mix(0.05, 0.2, smoothstep(1.0, 12.0, water_fx.sea.wind.z));
        let cell = max(0.06, footprint * 1.6);
        let id = floor(in.world_pos.xy / cell);
        let seed = water_fx_hash(id);
        let epoch = floor(frame.camera_pos.w * 5.0 + seed.x * 7.0);
        let tilt = water_fx_hash(id + vec2<f32>(epoch * 13.0, -epoch * 7.0)) - 0.5;
        let facet = normalize(n + vec3<f32>(tilt * 2.0 * spread, 0.0));
        let hit = smoothstep(0.99955, 0.99985, dot(facet, h));
        glitter = hit * spec_color * sunlit_linear * atm.atten * shadow * (0.3 + 0.7 * seed.y) * 2.5 * (1.0 - fine.kept);
    }
    // Light through the waves (enhanced water's sea): the sun's light
    // scattered in the water comes back out through the thin crests; and
    // the sky's light scattered under the surface lifts the deep water from
    // black, more in the crests. Into what the surface transmits: the
    // reflection still covers it at grazing angles, and shallow water shows
    // its bed instead. The crests are where the waves stand high or the
    // chop pinches the surface together (Sea of Thieves' wave-peak mask,
    // from its chop: Ang et al., "The Technical Art of Sea of Thieves",
    // SIGGRAPH 2018).
    //
    // The sun's share is single scattering, as water does it: sunlight
    // enters through the crest's back face; a part of it, by the water's
    // scattering over the crest's thickness, is turned toward the eye, by
    // the phase function of seawater's particles (strongly forward:
    // Henyey-Greenstein, g 0.9 for the particles with a broad tenth, close
    // to Petzold's measurements), and leaves through the front face; the
    // water takes its red on the way. A sheet of white paper in the same
    // sun is the scale: physically, a thin crest seen against a low sun
    // gives some 10 to 25 % of it, a few % 30° off the sun's way, next to
    // nothing beyond; drawn at WATER_CREST_GLOW times that. (It was the
    // sun's whole light x 4/π by the view's bearing to the sun squared:
    // some 1.3 times the paper over half the sea, in the fog's colour at
    // full strength, a neon cyan.)
    if (water_fx_on(1u) && (water_fx.counts.z & 11u) != 0u) {
        // (its green held back a little: the light that comes back out of
        // a crest has crossed less water than the fog's colour stands for,
        // and in full it read as too green on the grid)
        let fog_hue = frame.water_fog.rgb * vec3<f32>(1.0, 0.8, 1.0);
        let tint = fog_hue / max(max(fog_hue.r, fog_hue.g), max(fog_hue.b, 0.001));
        let behind = smoothstep(1.0, 8.0, refr_dist - surf_dist);
        // (and the small wind waves' crests, by their own fold: a 30 cm
        // wave's crest is thin, and lets the light through as a metre's
        // does, where its height alone gave it a tenth of the glow)
        let big_crest = max(smoothstep(-0.1, 1.2, swell.offset.z), smoothstep(-0.05, 0.4, swell.compression));
        let small_crest = smoothstep(0.04, 0.45, fine.fold) * 0.85;
        let crest = max(big_crest, small_crest) * shelter;
        // the crest's thickness the light crosses (m): a big wave's some
        // 0.8 m, a small one's 0.3 m (fewer particles on the way: a small
        // crest glows less, as it does)
        let thick = max(big_crest * 0.8, small_crest * 0.3);
        let up = smoothstep(-0.02, 0.12, l.z);
        // the sun's light on a surface facing it, and the sky's: the paper's
        // scale is `sun_e / PI` (classic skies keep their own units)
        var sun_e = frame.sun_color.rgb * up;
        var sky_in = frame.sky_horizon.rgb * 0.3;
        if (is_classic_sky()) {
            sun_e = frame.sun_color.rgb * up * 0.6 * PI;
            sky_in = frame.sky_horizon.rgb * 0.32;
        }
        // The scattering angle is the one between the sun's light and the
        // way to the eye as they are in the air: a thin, steep crest is a
        // sheet of water the light crosses nearly straight, in at its back
        // and out at its front. (Each ray refracted at the mean surface
        // instead, both bent down into the water some 45° and met near
        // 90°, where water scatters next to nothing: on a 7 to 9 m/s sea
        // the glow was gone, only the steepest crests kept a trace.)
        let cos_s = dot(-l, vv);
        let phase = mix(water_hg_phase(cos_s, 0.3), water_hg_phase(cos_s, 0.9), 0.9);
        // scattered over the thickness, the water's own red taken over the
        // path in and out (its fog colour as what 4 m of it lets through)
        let scattered = 1.0 - exp(-WATER_SCATTERING * thick);
        let path = 0.6 + 1.5 * thick;
        let kept = pow(max(tint, vec3<f32>(0.02)), vec3<f32>(path / 4.0));
        // (the phase function is held under 3 sr⁻¹: in the sun's very line
        // the crest passes the sun's own disc, refracted, which the glint
        // and the bloom draw)
        let sun_out = sun_e * crest * scattered * min(phase, 3.0) * kept * WATER_CREST_GLOW;
        let facing = max(dot(vv, n), 0.0);
        let sky_out = tint * sky_in * (0.04 + 0.12 * crest) * facing * facing;
        fb += max(sun_out + sky_out, vec3<f32>(0.0)) * behind;
    }
    var reflectance = min(1.0,df2.x);
    var glint = punctual + glitter;
    if (water_fx_on(512u)) {
        // (the glint has its own fresnel, F of pbrPunctual)
        let cos_i = clamp(dot(n,vv),0.0,1.0);
        reflectance = 0.02037+0.97963*pow(1.0-cos_i,5.0);
    }
    var color = mix(fb, radiance, reflectance) + glint;
    color = mix(fb, color, min(1.0, fade * 60.0));
    if(foam>0.0 || foam_body>0.02) {
        // Foam lies on the waves: lit by the slope of the wave under it, a
        // little wrapped (a heap of bubbles, not a flat sheet), so the
        // foam on a face turned to the sun is brighter than on the back of
        // the crest. (Lit as if lying flat, every patch was the same white
        // and read as a paper cut-out on the sea.)
        let foam_n=normalize(mix(vec3<f32>(0.0,0.0,1.0),n,0.75));
        let nl=clamp((dot(foam_n,l)+0.1)/1.1,0.0,1.0)*smoothstep(-0.05,0.1,l.z);
        // (foam is a near-white diffuser under the whole sky: out of the
        // sun it gives back most of the sky's light, as pale bluish white.
        // With a third of it, foam in the shade of a wall or a crest drew
        // grey, darker than the water round it.)
        var foam_light=(frame.sky_horizon.rgb*0.6*(0.75+0.25*foam_n.z)+frame.sun_color.rgb*nl*shadow/PI)*0.75;
        if(is_classic_sky()) {
            // Classic water uses the sky's radiance units. Limit highlights
            // without shifting their hue or inheriting the seabed's GTAO.
            let lit=(frame.sky_horizon.rgb*0.38+frame.sun_color.rgb*nl*shadow*0.7)*0.85;
            let peak=max(lit.r,max(lit.g,lit.b));
            foam_light=lit/max(1.0,peak/1.15);
        }
        foam_light=max(foam_light,vec3<f32>(0.0));
        // The bubbles a breaking crest drives under the surface scatter the
        // light back up through the water: a pale glow round and under the
        // foam, in the water's own hue lifted toward white (the turquoise
        // round a real whitecap and in its wake). Taken on the foam before
        // its lace, which is smooth and reaches a little past it, and
        // fainter as the foam ages and its bubbles rise out.
        let fog_hue=frame.water_fog.rgb*vec3<f32>(1.0,0.8,1.0);
        let hue=fog_hue/max(max(fog_hue.r,fog_hue.g),max(fog_hue.b,0.001));
        let aerated=foam_light*mix(hue,vec3<f32>(1.0),0.45)*0.55;
        let cloud=smoothstep(0.25,0.8,foam_body)*0.25*(1.0-foam_age);
        color=mix(color,aerated,cloud);
        // foam is aerated water: lit like the sky and the sun, but keeping
        // some of the water's own colour, and never quite opaque. Thin
        // lace lets more of the water through than a thick heap, and old
        // foam, thinning, more than fresh.
        let heap=clamp(foam_thick,0.0,1.0);
        let heaped=mix(0.8,1.06,heap);
        let tinted=mix(foam_light*heaped,color*1.15+foam_light*0.35,mix(0.42,0.22,heap));
        color=mix(color,tinted,foam*mix(0.82,0.62,foam_age));
    }
    // the meniscus where the water meets what stands in it (the Sea page's
    // "Water line"; an avatar's own is on its body, object.wgsl
    // `avatar_wet_on`): the water's pixels round the contact, where what is
    // seen through the surface lies just under it, at the waves' surface
    // here, ripples and all
    if(water_fx.wet.w>0.0 && d0>0.0) {
        color=water_meniscus(color,in.world_pos,uv,d0);
    }
    // waterF.glsl: frag_color = min(vec4(1), max(color, vec4(0))). The
    // surface never goes past white before the exposure, and a value that is
    // not a number does not spread through the bloom.
    color = clamp(select(color, vec3<f32>(0.0), color != color), vec3<f32>(0.0), vec3<f32>(1.0));
    // The upper face is viewed through air. Opaque source water fog was
    // removed above; do not add another fictitious submerged interval here.
    if(camera_underwater()) {
        let fog=water_fog_view(rel,frame.water_normal.w);
        color=color*fog.transmission+fog.color;
    } else {
        // The Legacy air haze, enhanced water or not: waterF.glsl has none of
        // its own, but the water writes depth and doAtmospherics runs after
        // it (renderGeomPostDeferred: "just before post water alpha"), so
        // hazeF.glsl blends over the surface, on every sky. Aurora's classic
        // air fog (a mix to a fog colour) made that colour near white under
        // a hazy, bright classic sky. Through ll_haze, as the objects beside
        // it (hazeF.glsl's blend uses atten.r, ll_haze the whole atten:
        // the AV plan), with calcAtmosphericVars in hazeF's eye space
        // (ll_atmos_eye): in world space its glow put a second sun on the sea.
        color = ll_haze(color, ll_atmos_eye(in.world_pos - frame.camera_pos.xyz));
    }
    return vec4<f32>(color, 1.0);
}

// The planar water reflection's gate (water_gate.rs): [0..4) the counts the
// reflection's draws read (its terrain, PBR terrain and objects lists, its
// GPU bin), shut (zeros) before the main view's water is tested here;
// [4..8) the same counts kept for them; [8] open. (Before `fs_water`: the
// water's entries from there are compiled alone by a test.)
@group(3) @binding(40) var<storage, read_write> water_gate: array<u32, 12>;

// The main view's water against the prepass's depth, with the water's own
// vertex stage and depth test: the test comes first (`force`), so only a
// fragment the water pass would draw runs, and the first opens the gate
// (the others read it open: no write).
// Plain words, not atomics: every visible pixel of the water reads the flag,
// and an atomic read goes past the shader cores' caches to the same word of
// memory each time. Nothing needs the order: whoever writes a word writes
// the same value, a fragment that still reads the gate shut writes the same
// counts again, and the reflection's draws read them after the pass.
@fragment
@early_depth_test(force)
fn fs_water_seen(in:WaterOut) {
    if (water_gate[8] == 0u) {
        for (var i = 0u; i < 4u; i++) {
            water_gate[i] = water_gate[4u + i];
        }
        water_gate[8] = 1u;
    }
}

@fragment
fn fs_water(in: WaterOut) -> @location(0) vec4<f32> {
    return water_pixel(in);
}

struct WaterDepthOut {
    @location(0) color:vec4<f32>,
    @builtin(frag_depth) depth:f32,
};

// The fragment's own 1/w (`@builtin(position).w`) divides, not the w of the
// interpolated world position: on a sheet that crosses the camera's near
// plane, a few millimetres away, the interpolated position is a few
// centimetres off on some drivers (AMD Vulkan), enough to read the water as
// lying behind what it covers. The raster's 1/w is exact, and the reversed
// infinite projection's clip z does not depend on the position at all.
fn water_physical_depth(world:vec3<f32>,inv_w:f32)->f32 {
    let clip=world_clip(world);
    return clamp(clip.z*inv_w,0.0,1.0);
}

@fragment
fn fs_water_unclipped(in:WaterOut)->WaterDepthOut {
    return WaterDepthOut(water_pixel(in),water_physical_depth(in.world_pos,in.clip.w));
}

fn water_interface_depth(inv_w:f32)->f32 {
    // Standard near-clamped depth merges all interfaces before near. This
    // ordering retains their true distance, including millimetre crossings.
    // 1/(1+w) from the fragment's exact 1/w (see water_physical_depth).
    let w=max(inv_w,0.0);
    return w/(w+1.0);
}

struct WaterMaskOut {
    @location(0) color:vec4<f32>,
    @builtin(frag_depth) depth:f32,
};

@fragment
fn fs_water_mask(in:WaterOut)->WaterMaskOut {
    return WaterMaskOut(vec4<f32>(1.0),water_interface_depth(in.clip.w));
}

@fragment
fn fs_water_exclusion(in:VsOut)->WaterMaskOut {
    return WaterMaskOut(vec4<f32>(0.0,0.0,0.0,1.0),water_interface_depth(in.clip.w));
}

@fragment
fn fs_water_interface(in:WaterOut)->@builtin(frag_depth) f32 {
    return water_interface_depth(in.clip.w);
}

// Event history is small; all droplet/bubble trajectories are evaluated on GPU.
struct WaterParticleOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) life: f32,
    @location(3) @interpolate(flat) kind: u32,
    @location(4) @interpolate(flat) level: f32,
    @location(5) normal: vec3<f32>,
    // a crash burst's own seed (0..1), so no two look alike
    @location(6) @interpolate(flat) seed: f32,
};
fn particle_water_level(p:vec2<f32>,level:f32)->f32 {
    if(!water_fx_on(1u)){return level;}
    let bed=water_fx_bed(p);
    // the swell is the region water's: a prim water volume's level (#2008),
    // away from it, stays flat
    let region=1.0-smoothstep(0.25,0.5,abs(level-bed.y));
    let at=water_fx_sea_at(p);
    return level+water_sea(p,water_fx.clock.x,water_fx.counts.w,water_fx.sea,at,water_fx_ocean(p,0.0,false,at),0.0).offset.z*region*smoothstep(0.08,2.4,level-bed.x);
}
@vertex
fn vs_water_particle(@builtin(vertex_index) vertex: u32,@builtin(instance_index) instance: u32) -> WaterParticleOut {
    let counts=array<u32,4>(4u,6u,8u,12u); let count=counts[min(water_fx.counts.w,3u)]; let event=water_events[instance/count]; let index=instance%count;
    let age=water_fx.clock.x-event.position.w; let bubble=event.params.y==1.0;
    let entry=event.params.y==5.0;let fan=event.params.y==7.0;
    // a wave crashing on a wall or a rock, and the white water it leaves
    // (scene/water_crash.rs, water_crash_particle)
    let crash=event.params.y==9.0 || event.params.y==10.0;
    let drip=event.params.y==11.0;
    let footfall=fan && event.params.w>0.5;
    let h=water_fx_hash(vec2<f32>(f32(index)+event.motion.x*8.0,event.position.w*19.0+event.motion.y*8.0));
    let angle=h.x*6.283185; let direction=vec2<f32>(cos(angle),sin(angle));
    var pos=event.position.xyz; var size=0.004+h.y*0.006; var life=0.0;
    var velocity=vec3<f32>(0.0);var elongation=0.0;
    if(bubble && water_fx_on(128u)) {
        let rise=0.22+h.y*0.14;
        pos+=vec3<f32>(direction*0.035*sin(age*2.2+h.x)+event.motion.xy*age*0.025,rise*age);
        size*=1.0+age*0.1;
        life=smoothstep(0.0,0.15,age)*(1.0-smoothstep(2.5,3.0,age));
        life*=smoothstep(0.0,0.04,particle_water_level(pos.xy,event.params.z)-pos.z);
        let bubbles=2u+min(water_fx.counts.w,2u);
        if(index>=bubbles){life=0.0;}
    } else if (event.params.y==11.0 && water_fx_on(64u)) {
        // Drops dripping off a wet avatar (scene/avatar_drip.rs, after
        // Radiance's rdwetdrip.cpp): the event's drops leave one after
        // another (params.w s apart: close together, a stream), from about
        // where it starts, with the limb's motion; air drag holds them near
        // 7 m/s (drops of a few millimetres); each stretches with its speed
        // and ends where it stops falling (params.z: the water, the ground
        // or the feet), where the CPU rings the water.
        let t=age-(f32(index)+h.x*0.4)*event.params.w;
        let start=event.position.xyz+vec3<f32>((h.xy-0.5)*0.01,0.0);
        let fall=7.0;let k=9.81/fall;
        let ease=(1.0-exp(-max(t,0.0)*1.5))/1.5;
        let drop=fall/k*log(cosh(k*max(t,0.0)));
        pos=start+vec3<f32>(event.motion.xy*ease,event.motion.z*(1.0-exp(-max(t,0.0)*2.0))*0.5-drop);
        velocity=vec3<f32>(event.motion.xy*exp(-max(t,0.0)*1.5),event.motion.z*exp(-max(t,0.0)*2.0)-fall*tanh(k*max(t,0.0)));
        // never thinner than DROP_MIN_PX pixels, fainter by as much (a drop
        // of a few millimetres vanished at arm's length), and
        // streaked over the eye's 1/20 s as it falls
        let clip0=world_clip(pos);let clip1=world_clip(pos+frame.cam_right.xyz);
        let px_per_m=length((clip1.xy/max(clip1.w,1e-3)-clip0.xy/max(clip0.w,1e-3))*frame.screen.xy*0.5);
        let real=event.params.x*(0.75+0.5*h.y)*2.0;
        let wide=max(real,DROP_MIN_PX*1.25/max(px_per_m,1e-3));
        size=wide*0.5;
        elongation=min(length(velocity)*DROP_EXPOSURE,0.3);
        life=smoothstep(0.0,0.02,t)*step(event.params.z,pos.z)*pow(clamp(real/wide,0.0,1.0),0.5);
        if(index>=u32(event.motion.w)){life=0.0;}
    } else if ((event.params.y==0.0 || entry || fan) && water_fx_on(64u)) {
        var launch=0.85+h.y*0.65+event.motion.w*0.9;
        var horizontal=direction*(0.25+event.motion.w*0.5)+event.motion.xy*0.15;
        var origin=direction*event.params.x*0.5;
        var flight=age;
        if(entry) {
            // Each sector throws droplets through its own rim. Delayed release
            // breaks up the sheet instead of making a simultaneous particle ring.
            let theta=atan2(event.motion.y,event.motion.x)+(h.x-0.5)*event.params.w;
            let radial=vec2<f32>(cos(theta),sin(theta));
            launch=2.0+h.y*1.7+event.motion.w*1.1;
            horizontal=radial*(0.8+h.y*0.7+event.motion.w*0.65);
            origin=radial*event.params.x;
            flight=age-h.x*0.09;
            size=0.009+h.y*0.020;
        } else if(fan) {
            // Walking/strokes push water aside in low fans, rather than throwing
            // an isotropic fountain from the avatar's center.
            let forward=normalize(event.motion.xy+vec2<f32>(0.0001,0.0));
            let side=vec2<f32>(-forward.y,forward.x)*select(-1.0,1.0,index%2u==0u);
            let radial=normalize(forward*(0.15+h.x*0.45)+side);
            launch=0.6+h.y*0.5+event.motion.w*1.4;
            horizontal=radial*(0.45+event.motion.w*1.1)+event.motion.xy*0.06;
            origin=side*event.params.x*0.55+forward*0.12;
            size=0.007+h.y*0.008;
            if(footfall) {
                // A foot slap expels a small, uneven rim; most of the water
                // stays close to the shoe. Faster landings lift it farther.
                let power=sqrt(max(event.motion.w,0.0));
                let theta=6.283185*(f32(index)/f32(count)+h.x*0.12);
                let rim=vec2<f32>(cos(theta),sin(theta));
                launch=0.35+power*1.45+h.y*0.25;
                horizontal=rim*(0.25+power*0.85)+event.motion.xy*0.04;
                origin=rim*event.params.x*0.65;
                flight=age-h.x*0.035;
                size=0.004+h.y*0.006;
            }
        }
        let travel=(1.0-exp(-max(flight,0.0)*1.1))/1.1;
        pos+=vec3<f32>(origin+horizontal*travel,0.018+launch*flight-4.905*flight*flight);
        velocity=vec3<f32>(horizontal*exp(-max(flight,0.0)*1.1),launch-9.81*flight);
        elongation=min(length(velocity)*select(0.010,0.016,entry),select(0.035,0.09,entry));
        life=smoothstep(0.0,0.025,flight)*(1.0-smoothstep(select(0.28,0.7,entry),select(0.65,1.5,entry),flight));
        life*=smoothstep(-0.01,0.025,pos.z-particle_water_level(pos.xy,event.params.z));
        var droplets=select(min(count,max(3u,u32(ceil(event.motion.w*10.0)))),count,entry || fan);
        if(footfall){droplets=min(count,max(4u,2u+u32(ceil(event.motion.w*10.0))));}
        if(index>=droplets){life=0.0;}
    }
    if(age<0.0 || age>3.0){life=0.0;}
    let corners=array<vec2<f32>,6>(vec2<f32>(-1.0,-1.0),vec2<f32>(1.0,-1.0),vec2<f32>(1.0,1.0),vec2<f32>(-1.0,-1.0),vec2<f32>(1.0,1.0),vec2<f32>(-1.0,1.0));
    let corner=corners[vertex%6u];
    let segment=f32(vertex/6u);
    if(entry && index<2u) {
        // Two connected patches per sector leave droplets even at Low quality.
        // Both dives and cannonballs use the same geometry, scaled by impact.
        let radial=normalize(event.motion.xy+vec2<f32>(0.00001,0.0));
        let u=(f32(index)*3.0+segment+corner.x*0.5+0.5)/6.0;
        let top=corner.y*0.5+0.5;
        let theta=atan2(radial.y,radial.x)+(u-0.5)*event.params.w;
        let direction=vec2<f32>(cos(theta),sin(theta));
        let tip=0.9+0.075*sin(theta*7.0+event.position.w*3.0)+0.045*sin(theta*13.0-event.position.w);
        let height=max(0.0,(1.8+event.motion.w*1.05)*age-4.905*age*age)*tip;
        let radius=event.params.x+age*(0.85+event.motion.w*0.3)+top*top*height*0.5;
        pos=vec3<f32>(event.position.xy+direction*radius,event.params.z+0.012+top*height);
        life=smoothstep(0.0,0.035,age)*(1.0-smoothstep(0.65,1.2,age))*smoothstep(0.0,0.05,height);
        if(age<0.0 || !water_fx_on(64u)){life=0.0;}
        var crown:WaterParticleOut;
        crown.clip=world_clip(pos);crown.world=pos;crown.uv=vec2<f32>(u*2.0-1.0,top*2.0-1.0);
        crown.life=life;crown.kind=2u;crown.level=event.params.z;
        crown.normal=normalize(vec3<f32>(direction,-top));
        return crown;
    }
    if(crash) {
        return water_crash_particle(event,index,corner,f32(vertex/6u),age);
    }
    if(event.params.y==12.0) {
        return water_spindrift_particle(event,index,corner*select(0.0,1.0,segment<0.5),age);
    }
    if(event.params.y==13.0) {
        return water_avatar_splash(event,index,corner*select(0.0,1.0,segment<0.5),age);
    }
    if(fan && index<2u) {
        let forward=normalize(event.motion.xy+vec2<f32>(0.0001,0.0));
        let side=vec2<f32>(-forward.y,forward.x)*select(-1.0,1.0,index==0u);
        var center=event.position.xy+forward*0.12+side*event.params.x*0.45;
        let top=corner.y*0.5+0.5;
        let across=(segment+corner.x*0.5+0.5)/3.0*2.0-1.0;
        let theta=atan2(side.y,side.x)+across*select(0.65,0.95,footfall);
        let radial=vec2<f32>(cos(theta),sin(theta));
        var height=max(0.0,(1.05+event.motion.w*1.5)*age-4.905*age*age);
        var radius=0.04+age*(0.5+event.motion.w)+top*height*0.65;
        if(footfall) {
            center=event.position.xy+forward*event.params.x*0.2+side*event.params.x*0.25;
            height=max(0.0,(0.35+sqrt(max(event.motion.w,0.0))*1.5)*age-4.905*age*age);
            radius=event.params.x*0.45+age*(0.25+event.motion.w*0.75)+top*height*0.4;
        }
        pos=vec3<f32>(center+radial*radius+event.motion.xy*min(age,0.3)*0.05,event.position.z+0.008+top*height);
        life=smoothstep(0.0,0.025,age)*smoothstep(0.0,select(0.035,0.012,footfall),height);
        if(age<0.0 || !water_fx_on(64u)){life=0.0;}
        var sheet:WaterParticleOut;
        sheet.clip=world_clip(pos);sheet.world=pos;sheet.uv=vec2<f32>(across,corner.y);
        sheet.life=life;sheet.kind=4u;sheet.level=event.params.z;
        sheet.normal=normalize(vec3<f32>(radial,-top*1.3));
        return sheet;
    }
    if(vertex>=6u){size=0.0;elongation=0.0;}
    let projected=vec2<f32>(dot(velocity,frame.cam_right.xyz),dot(velocity,frame.cam_up.xyz));
    let along=normalize(projected+vec2<f32>(0.00001,0.001));
    let across=vec2<f32>(along.y,-along.x);
    let offset=across*corner.x*size+along*corner.y*(size+elongation);
    pos+=frame.cam_right.xyz*offset.x+frame.cam_up.xyz*offset.y;
    var out: WaterParticleOut; out.clip=world_clip(pos);out.world=pos;out.uv=corner;
    out.life=life;out.kind=select(select(select(0u,3u,entry),1u,bubble),6u,drip);out.level=event.params.z;out.normal=vec3<f32>(0.0,0.0,1.0);
    // a drip is shaded as a cylinder of water (water_drip_lit): its
    // side across the streak, in the world
    if(drip){out.normal=normalize(frame.cam_right.xyz*across.x+frame.cam_up.xyz*across.y);}
    return out;
}
// A wave crashing on a wall or a rock (scene/water_crash.rs). Kind 9, the
// burst, per event: three sheets of water fanned out from where the crest
// hit (index 0 to 2: curved strips from the water to their rim, rising,
// spreading and tearing apart, water_crash_sheet_lit) and fine droplets
// torn off their rims (3 and up: sharp specks streaked by their speed).
// Kind 10, the white water it leaves: a lace of foam spreading on the sea
// at the foot of the face (index 0, laid on the waves) and the water
// streaming back down the face (1, `motion.z` the face's height above the
// water). Each burst draws its own shapes (`params.w` its seed).
fn water_crash_particle(event: WaterFxEvent, index: u32, quad: vec2<f32>, segment: f32, age: f32) -> WaterParticleOut {
    // (a sheet is a strip of the instance's three quads; anything else is
    // one quad, the other two collapsed)
    let sheet=event.params.y==9.0 && index<3u;
    let corner=quad*select(select(0.0,1.0,segment<0.5),1.0,sheet);
    let power=max(event.motion.w,0.1);
    let away=normalize(event.motion.xy+vec2<f32>(0.0001,0.0));
    let along=vec2<f32>(-away.y,away.x);
    let h=water_fx_hash(vec2<f32>(f32(index)*3.7+event.params.w*61.0,event.position.w*11.3));
    let g=water_fx_hash(vec2<f32>(f32(index)*7.1+event.params.w*17.0,event.position.w*5.9+1.3));
    let level=event.params.z;
    // the sea's surface there now: the spray rises from the waves, not from
    // the still level, and is cut a little under them (cut at the still
    // level, the waves moving through its foot made it flicker)
    let water=particle_water_level(event.position.xy,level);
    var o:WaterParticleOut;
    o.seed=fract(event.params.w*13.0+f32(index)*0.37);
    o.level=water-0.15;
    o.normal=vec3<f32>(0.0,0.0,1.0);
    o.uv=corner;
    var pos=vec3<f32>(event.position.xy,level);
    var size=0.0;var life=0.0;
    // a camera-facing sprite, or (droplets) one streaked along their flight
    var velocity=vec3<f32>(0.0);var streak=0.0;
    if(event.params.y==10.0) {
        if(index==0u) {
            // the foam spreading at the foot, laid on the waves
            let radius=event.params.x*(0.6+age*0.35)+0.3;
            let centre=event.position.xy+away*(radius*0.6);
            let at=centre+(along*corner.x+away*corner.y)*radius;
            pos=vec3<f32>(at,particle_water_level(at,level)+0.03);
            life=smoothstep(0.1,0.4,age)*(1.0-smoothstep(1.8,4.2,age));
            o.kind=9u;o.level=-1e9;
        } else if(index==1u) {
            // the water streaming back down the face, once the burst falls
            // (lying along a face that slopes back: `motion.xy` is longer
            // by how much it does)
            let height=clamp(event.motion.z,0.2,6.0);
            let slope_back=clamp(length(event.motion.xy)-1.0,0.0,1.0);
            let up=corner.y*0.5+0.5;
            let at=event.position.xy+away*0.2+along*corner.x*event.params.x-away*up*height*slope_back;
            pos=vec3<f32>(at,mix(water-0.05,level+height,up));
            life=smoothstep(0.5,0.8,age)*(1.0-smoothstep(1.6,3.2,age));
            o.kind=10u;
        }
        if(age<0.0 || !water_fx_on(64u)){life=0.0;}
        o.life=life;o.world=pos;o.clip=frame.view_proj*vec4<f32>(pos,1.0);
        return o;
    }
    let foot=event.position.xy+along*(h.x*2.0-1.0)*event.params.x*0.5;
    // the room above (a deck, a floor on stilts): nothing goes through it
    let roof=level+select(50.0,event.motion.z,event.motion.z>0.0)-0.05;
    // the jet: how fast the water is thrown up the face, and when it tops out
    let jet=(4.5+2.6*min(power,2.5))*(0.75+0.5*g.x);
    let apex=jet/9.81;
    if(index<3u) {
        // Sheets of water thrown up the face: three fanned out from where
        // the crest hit (one straight up, two leaning along the face), each
        // a curved strip from the water to its rim that rises, spreads and
        // bends out to sea as it goes, then tears apart and falls (drawn as
        // water going white, water_crash_sheet_lit).
        let k=f32(index);
        let fan=select(select(0.75,-0.75,index==1u),0.0,index==0u)+(h.x-0.5)*0.5;
        let t=age-k*0.04-h.y*0.06;let tt=max(t,0.0);
        let v0=jet*(0.85+0.3*g.y)*(1.0-0.15*k);
        let height=max(v0*tt-4.905*tt*tt,0.0);
        let u=(segment+quad.x*0.5+0.5)/3.0;
        let across=u*2.0-1.0;
        let s=quad.y*0.5+0.5;
        let lean=(0.35+0.3*min(power,2.5))*tt*(0.8+0.5*h.y);
        let curve=s*s;
        let half=event.params.x*(0.35+0.9*s*(0.4+tt));
        // (up a sloping face the water runs up the slope as it rises:
        // `motion.xy` is longer by how much the face slopes back)
        let slope_back=clamp(length(event.motion.xy)-1.0,0.0,1.0);
        // (a shallow shell round the impact, its middle further out: a flat
        // strip seen edge on was a line)
        let shell=(1.0-across*across)*(0.25+0.35*s)*min(height,3.0)*0.35;
        let flat=foot+along*(across*half+fan*(0.3+lean*curve*1.4))+away*(0.12+lean*curve+shell)-away*height*s*slope_back*0.8;
        // (under a deck the sheet slaps its underside and flattens there)
        pos=vec3<f32>(flat,min(water+height*s*(1.0-0.3*slope_back)+0.05,roof));
        let top=v0/9.81;
        life=smoothstep(0.0,0.04,t)*(1.0-smoothstep(0.9*top,1.6*top,tt))*smoothstep(0.0,0.2,height);
        if(age<0.0 || !water_fx_on(64u)){life=0.0;}
        o.uv=vec2<f32>(across,s*2.0-1.0);
        o.normal=normalize(vec3<f32>(away*(0.6+curve)+along*(fan*0.4+across*0.7),0.25-0.6*curve));
        o.kind=11u;
        // (its own seed, and how far it has torn: from its rim down, as it
        // slows and falls; smoothly, or its holes would jump)
        o.seed=floor(fract(event.params.w*13.0+k*0.37)*1000.0)+clamp(tt/max(top,0.05),0.0,1.9)*0.5;
        o.life=life;o.world=pos;o.clip=frame.view_proj*vec4<f32>(pos,1.0);
        return o;
    }
    {
        // droplets torn off the sheets' rims as they rise, flying on alone
        // and falling back
        let release=h.y*apex*0.8;
        let t=age-release;let tt=max(t,0.0);
        let rim=jet*release-4.905*release*release;
        let theta=(h.x*2.0-1.0)*1.3;
        let out=away*cos(theta)*0.7+along*sin(theta);
        let speed=(1.0+1.2*min(power,2.5))*(0.5+g.y);
        let up=(jet-9.81*release)*(0.8+0.4*g.x);
        pos=vec3<f32>(foot+away*(0.3+0.4*release)+out*speed*tt,water+0.05+rim+up*tt-4.905*tt*tt);
        velocity=vec3<f32>(out*speed,up-9.81*tt);
        size=0.008+g.x*0.014;
        streak=min(length(velocity)*0.03,0.3);
        life=smoothstep(0.0,0.03,t)*(1.0-smoothstep(1.0,1.6,t))*smoothstep(water-0.1,water+0.1,pos.z)*step(pos.z,roof);
        o.kind=5u;
    }
    if(age<0.0 || !water_fx_on(64u)){life=0.0;}
    let projected=vec2<f32>(dot(velocity,frame.cam_right.xyz),dot(velocity,frame.cam_up.xyz));
    let dir=select(vec2<f32>(0.0,1.0),normalize(projected),length(projected)>1e-4);
    let side=vec2<f32>(dir.y,-dir.x);
    let offset=side*corner.x*size+dir*corner.y*(size+streak);
    pos+=frame.cam_right.xyz*offset.x+frame.cam_up.xyz*offset.y;
    o.life=life;o.world=pos;o.clip=frame.view_proj*vec4<f32>(pos,1.0);
    return o;
}
// Spindrift (scene/water_spindrift.rs): in a strong wind, spray torn off a
// breaking crest and blown downwind as a thin mist. Each wisp of the event
// leaves the crest a moment apart, a little to the side, barely lifted and
// blown off at about a third of the wind's speed (`motion.xy` the wind),
// drawn out along it, thinning out within a second or so. `motion.w` how
// hard the crest broke. (Round puffs lifted higher and slower read as small
// clouds; blown off at over half the wind's speed, large, it flew all over
// the sea.)
//
// The crests' own spray (`params.x` 2: a breaking crest's lip; 1: crests
// meeting, thrown up higher) follows GodotOceanWaves' sea spray (MIT, Ethan
// Truong): a splash kept on the water, breaking up into drops as it fades
// (water_crash_lit, kind 13): a burst of white water blooming out at its
// foot, and clusters of drops fanned out of it, each hopping off on a
// flight of its own (`motion.z`) and falling back, streaked along the way
// it flies. (One hop shared by all, popping up and flattening, read as a
// sprite set on the crest.) It goes on with its crest, the way it folds
// over at the speed its foam rides (`motion.xy`: scene/water_spindrift.rs
// `squeeze`), its height the surface's there (water_surface_z) as the waves
// lift and drop it. (Thrown as cards stretched along the wind, at up to
// 0.9 m, they flew off the crests.)
fn water_spindrift_particle(event: WaterFxEvent, index: u32, quad: vec2<f32>, age: f32) -> WaterParticleOut {
    let h=water_fx_hash(vec2<f32>(f32(index)*5.3+event.params.w*31.0,event.position.w*7.7));
    let g=water_fx_hash(vec2<f32>(f32(index)*2.9+event.params.w*13.0,event.position.w*3.1+0.7));
    let u=max(length(event.motion.xy),0.1);
    let toward=event.motion.xy/u;
    let side=vec2<f32>(-toward.y,toward.x);
    var pos:vec3<f32>;
    var life:f32;
    var offset:vec2<f32>;
    if(event.params.x>=0.9) {
        let lip=event.params.x>=1.9;
        let delay=h.x*select(0.12,0.1,lip);
        let t=max(age-delay,0.0);
        // carried on with the crest (`u`), each cluster has a flight of its
        // own off it: the first two a burst of white water at its foot that
        // blooms out and settles, the others drops fanned out from it
        // (ahead, to the sides, up), which arc and fall back one by one
        let bloom=index<2u;
        let vz=select(event.motion.z*(0.45+0.55*g.x),0.0,bloom);
        let ahead=select(0.15+0.8*g.y,0.1,bloom)*select(0.5,1.0,lip);
        let aside=(h.y-0.5)*select(1.6,1.1,lip);
        let hop=max(vz*t-4.905*t*t,0.0);
        let span=select(vz/4.905+0.25,0.7+0.2*g.x,bloom);
        let turn=t/span;
        let origin=event.position.xy+side*(h.y-0.5)*select(0.3,1.2,lip);
        let xy=origin+toward*(u+ahead)*t+side*aside*t;
        let size=select(select(0.08+0.1*h.y,0.05+0.07*h.y,lip)*(1.0+0.8*t),(0.15+0.1*g.x)*(1.0+2.5*log(1.0+3.0*t)),bloom);
        let surface=water_surface_z(xy,event.params.z);
        pos=vec3<f32>(xy,surface+hop+select(0.6*size,0.3*size,bloom));
        life=smoothstep(0.0,0.04,age-delay)*(1.0-smoothstep(select(0.6,0.35,bloom),1.0,turn));
        // (no big splash in one's face)
        life*=smoothstep(1.5,4.0,distance(pos,frame.camera_pos.xyz));
        // drawn out along the way it flies off the crest as it is seen
        // (a streak rising fast, a round drop at the top of its arc, a
        // streak again falling), the bloom flattened on the water
        let flight=vec3<f32>(toward*ahead+side*aside,vz-9.81*t);
        let seen=vec2<f32>(dot(flight,frame.cam_right.xyz),dot(flight,frame.cam_up.xyz));
        let speed=length(seen);
        let dir=select(vec2<f32>(0.0,1.0),seen/max(speed,1e-4),speed>0.05);
        let stretch=select(1.0+min(speed*0.35,2.0),1.0,bloom);
        let squash=select(1.0,0.45,bloom);
        offset=select(dir*quad.y*size*stretch+vec2<f32>(dir.y,-dir.x)*quad.x*size,vec2<f32>(quad.x*size,quad.y*size*squash),bloom);
    } else {
        let t=max(age-h.x*0.25,0.0);
        let drift=u*0.35*(1.0-exp(-t*0.8))/0.8;
        let lift=(0.05+0.2*g.x)*(1.0-exp(-t*4.0))-0.08*t*t;
        let size=(0.12+0.18*h.y)*(1.0+t*0.7)*(0.6+0.5*min(event.motion.w,1.0));
        life=smoothstep(0.0,0.1,age-h.x*0.25)*(1.0-smoothstep(0.4,1.2,t));
        let start=event.position.xy+side*(h.y-0.5)*1.4;
        pos=vec3<f32>(start+toward*drift+side*(g.y-0.5)*t*0.3,event.position.z+max(lift,-0.05));
        // a wisp drawn out along the wind as it is seen (up to two and a
        // half times as long as it is wide)
        let along=vec3<f32>(toward,0.0);
        let seen=vec2<f32>(dot(along,frame.cam_right.xyz),dot(along,frame.cam_up.xyz));
        let dir=select(vec2<f32>(1.0,0.0),normalize(seen),length(seen)>0.05);
        let stretch=1.0+1.5*min(length(seen),1.0);
        offset=dir*quad.x*size*stretch+vec2<f32>(-dir.y,dir.x)*quad.y*size;
    }
    if(age<0.0 || !water_fx_on(64u)){life=0.0;}
    pos+=frame.cam_right.xyz*offset.x+frame.cam_up.xyz*offset.y;
    var o:WaterParticleOut;
    // (the water thrown up, denser drops than the spindrift's mist: kind 13)
    o.clip=frame.view_proj*vec4<f32>(pos,1.0);o.world=pos;o.uv=quad;o.life=life;o.kind=select(12u,13u,event.params.x>=0.9);
    o.level=-1e9;o.normal=vec3<f32>(0.0,0.0,1.0);o.seed=fract(event.params.w*7.0+f32(index)*0.29);
    return o;
}
// An avatar's splash (scene/water_contacts.rs, `WaterEvent` kind 13), after
// Radiance Viewer's rdwatersplash.cpp (PyKat Resident's, originally LGPL
// 2.1): masses of spray that bloom out of the contact point fast, then
// slowly, and settle back into the water, and clusters of drops thrown out
// of it on arcs of their own (air drag, gravity; the light splashes' drops
// fall slower, to hang a moment), streaked along their flight, gone where
// they meet the water. What happened (`params.x`) sets how many of each and
// how they fly: a step (a burst and drops kicked forward and up), an arm or
// a leg slapping in (a burst, a few drops), a limb leaving the water fast
// (drops thrown along its swing), a part ploughing through the surface
// (spray off its leading edge), the torso jumped in (a ring of bursts low
// on the water, a core, a top, a crown of drops out and a jet up).
// `motion.xyz` the part's velocity through the water, `motion.w` the
// splash's size. Drawn as the crests' drops, water_crash_lit kind 13.
fn water_avatar_splash(event: WaterFxEvent, index: u32, quad: vec2<f32>, age: f32) -> WaterParticleOut {
    var o:WaterParticleOut;
    o.clip=vec4<f32>(0.0,0.0,-1.0,1.0);o.world=vec3<f32>(0.0);o.uv=quad;o.life=0.0;o.kind=13u;
    o.level=-1e9;o.normal=vec3<f32>(0.0,0.0,1.0);o.seed=0.0;
    if(age<0.0 || !water_fx_on(64u)){return o;}
    let h=water_fx_hash(vec2<f32>(f32(index)*5.3+event.params.w*31.0,event.position.w*7.7));
    let g=water_fx_hash(vec2<f32>(f32(index)*2.9+event.params.w*13.0,event.position.w*3.1+0.7));
    let what=u32(event.params.x+0.5);
    let s=event.motion.w;
    let v=event.motion.xyz;
    let drift=vec3<f32>(v.xy,0.0);
    let up=vec3<f32>(0.0,0.0,1.0);
    let angle=6.283185*g.x;
    let out=vec3<f32>(cos(angle),sin(angle),0.0);
    let level=event.params.z;
    // how many bursts lead the event's instances; the rest are drops
    var bursts=1u;
    if(what==4u){bursts=4u;}
    if(what==2u || (what==3u && h.y>0.4)){bursts=0u;}
    var pos=event.position.xyz;
    var size=0.0;
    var life=0.0;
    var flight=vec3<f32>(0.0,0.0,1.0);
    if(index<bursts) {
        // a mass of spray on the contact point: zooming out of it fast, then
        // slowly, fading in, then out, sinking into the water from a third
        // of its life (Radiance's burst_update)
        var reach=select((0.45+0.25*h.x)*(0.6+0.4*s),(0.55+0.2*h.x)*s,what==4u);
        var offset=up*(0.3*reach);
        var span=0.75+0.2*h.y;
        if(what==4u) {
            // the torso's: a ring low on the water, a core, and a top
            if(index==3u){offset=out*(0.1*reach)+up*(1.1*reach);span=0.9;}
            else if(index==2u){offset=out*(0.1*reach)+up*(0.55*reach);reach*=1.3;span=1.0;}
            else {offset=out*(0.55*reach)+up*(0.2*reach);reach*=1.2;span=1.1;}
        }
        if(what==2u){reach*=0.7;}
        let t=clamp(age/span,0.0,1.0);
        let rest=(1.0-t)*(1.0-t);
        let zoom=mix(0.2,1.0,1.0-rest*rest);
        let sink=max(t-0.3,0.0)/0.7;
        let moved=drift*0.2*(1.0-exp(-age*3.0))/3.0;
        pos=event.position.xyz+moved+offset*zoom-up*(offset.z+0.4*reach)*sink*sink;
        size=0.5*reach*zoom;
        let fade=smoothstep(0.0,0.1,t);
        life=fade*pow(1.0-t,1.3)*0.9;
        o.seed=fract(event.params.w*7.0+f32(index)*0.29);
    } else {
        // drops thrown out of it
        var velocity=vec3<f32>(0.0);
        var gravity=5.0;var drag=0.8;var size0=0.05*(0.5+0.5*s);
        if(what==0u) {
            velocity=out*(0.2+0.4*h.x)+up*((0.8+0.6*h.y)*s)+drift*0.3;
        } else if(what==1u) {
            velocity=out*(0.3+0.5*h.x)+up*((0.8+0.8*h.y)*s)+drift*0.4;
        } else if(what==2u) {
            // along the limb's swing
            velocity=v*(0.5+0.3*h.x)+vec3<f32>((h.y-0.5)*0.4,(g.y-0.5)*0.4,(h.x-0.3)*0.3);
            size0=0.04+0.02*h.y;
        } else if(what==3u) {
            velocity=drift*(0.4+0.3*h.x)+up*(0.6+0.7*h.y)+vec3<f32>((g.y-0.5)*0.3,(h.y-0.5)*0.3,0.0);
        } else {
            // the torso's: a crown thrown out, every third a jet straight up
            let jet=index%3u==0u;
            let rise=select(0.95+0.35*h.y,1.4+0.14*h.y,jet);
            let speed=select(3.0+1.5*h.x,4.5+2.5*h.x,jet)*sqrt(s);
            velocity=(out*cos(rise)+up*sin(rise))*speed+drift*0.2;
            gravity=9.81;drag=0.7;size0=(0.06+0.03*h.y)*(0.7+0.3*s);
        }
        let delay=h.y*0.05;
        let t=max(age-delay,0.0);
        let k=drag;
        let ease=(1.0-exp(-k*t))/k;
        // (drag on the throw, gravity on the fall: near enough for drops
        // a moment in the air)
        let start=event.position.xyz+out*(0.1*s)+up*0.06;
        pos=start+velocity*ease-up*0.5*gravity*t*t;
        flight=velocity*exp(-k*t)-up*gravity*t;
        size=size0*(0.6+0.4*(1.0-exp(-t*4.0)));
        // gone where they meet the water, fading as they reach it
        let water=particle_water_level(pos.xy,level);
        let above=pos.z-water;
        life=smoothstep(0.0,0.03,age-delay)*smoothstep(-0.02,0.06,above)*select(1.0,0.0,flight.z<0.0 && above<-0.02);
        life*=1.0-smoothstep(1.4,2.0,t);
        o.seed=fract(event.params.w*3.0+f32(index)*0.41);
    }
    // (no splash in one's face)
    life*=smoothstep(0.3,1.0,distance(pos,frame.camera_pos.xyz));
    // drawn out along its flight as it is seen (a burst stays round)
    let seen=vec2<f32>(dot(flight,frame.cam_right.xyz),dot(flight,frame.cam_up.xyz));
    let speed=length(seen);
    let dir=select(vec2<f32>(0.0,1.0),seen/max(speed,1e-4),speed>0.05);
    let stretch=select(1.0+min(speed*0.35,2.0),1.0,index<bursts);
    let offset=dir*quad.y*size*stretch+vec2<f32>(dir.y,-dir.x)*quad.x*size;
    pos+=frame.cam_right.xyz*offset.x+frame.cam_up.xyz*offset.y;
    o.clip=frame.view_proj*vec4<f32>(pos,1.0);o.world=pos;o.life=life;
    return o;
}
// The crests' fuzz (water_effects.rs `crest_mist`): from a fresh breeze
// on, a fuzz of fine spray on every crest breaking white round the camera,
// all the time, as the driving waves of a stylised game sea carry it. No
// events, nothing from the CPU but how many: each puff is at a place on the
// water round the camera (more of them near), a new one each time round
// its second-long loop, and shows only while the surface drawn there is
// breaking white now: the whitecaps' own test (the surface's fold past
// `cap_start`, in the wind's gusty patches: vs_water's foam), on the swell
// and the chop together. It sits on the water where the waves have moved
// it, lifts a little off the cap and is blown on downwind as it thins, and
// fades as the cap moves on or ebbs, so it stays on the breaking water.
// GodotOceanWaves' sea spray (MIT, Ethan Truong) does the same over a
// fixed grid. (One band along each swell crest ignored the chop the crests
// are drawn with, and read as a wall of fog.) Drawn as the spindrift's
// mist, water_crash_lit kind 12.
@vertex
fn vs_water_crest_mist(@builtin(vertex_index) vertex: u32, @builtin(instance_index) instance: u32) -> WaterParticleOut {
    var o:WaterParticleOut;
    o.clip=vec4<f32>(0.0,0.0,-1.0,1.0);o.world=vec3<f32>(0.0);o.uv=vec2<f32>(0.0);o.life=0.0;o.kind=12u;
    o.level=-1e9;o.normal=vec3<f32>(0.0,0.0,1.0);o.seed=0.0;
    let sea=water_fx.sea;
    let breeze=smoothstep(8.0,16.0,sea.wind.z);
    if(breeze<=0.0 || !water_fx_on(1u) || !water_fx_on(8u) || !water_fx_on(64u) || camera_underwater()){return o;}
    let corners=array<vec2<f32>,6>(vec2<f32>(-1.0,-1.0),vec2<f32>(1.0,-1.0),vec2<f32>(1.0,1.0),vec2<f32>(-1.0,-1.0),vec2<f32>(1.0,1.0),vec2<f32>(-1.0,1.0));
    let quad=corners[vertex%6u];let puff=f32(vertex/6u);
    let time=frame.camera_pos.w;
    // (each puff's loop, and its place this time round: within 45 m,
    // as many per metre of distance near as far)
    let g=water_fx_hash(vec2<f32>(f32(instance)*3.1+puff*17.3,11.7));
    let period=0.8+0.6*g.x;
    let cycle=time/period+g.y;
    let turn=fract(cycle);
    let r=water_fx_hash(vec2<f32>(f32(instance)*5.7+puff*7.9,floor(cycle)*1.37+3.3));
    let r2=water_fx_hash(r*vec2<f32>(91.7,37.3)+vec2<f32>(puff,1.9));
    let cam=frame.camera_pos.xy;
    let far=3.0+42.0*r.x;
    let p=cam+vec2<f32>(cos(r.y*6.283185),sin(r.y*6.283185))*far;
    let level=frame.cam_up.w;
    let bed=water_fx_bed(p);
    // (the region's water only, deep enough to break in open water)
    let region=(1.0-smoothstep(0.25,0.5,abs(level-bed.y)))*smoothstep(1.0,3.0,level-bed.x);
    if(region<=0.0){return o;}
    let at=water_fx_sea_at(p);
    let swell=water_sea(p,time,water_fx.counts.w,sea,at,water_fx_ocean(p,0.0,false,at),0.0);
    let shown=vec3<f32>(p,level)+swell.offset*region;
    // the whitecaps' test where it is drawn (vs_water's `core`, `gusty`)
    let rough=sea.frame.w;
    let cap_start=water_cap_folds(sea).x;
    let toward=sea.wind.xy;
    let q=water_wind_frame(sea,shown.xy)-vec2<f32>(water_wind_run(sea,0.3,0.04),0.0);
    let warp=vec2<f32>(water_fx_noise(q*0.045),water_fx_noise(q*0.045+vec2<f32>(3.1,8.7)))-0.5;
    let w=q+warp*vec2<f32>(10.0,6.0);
    let windpatch=0.65*water_fx_noise(w*vec2<f32>(0.11,0.19))+0.35*water_fx_noise(w*vec2<f32>(0.27,0.4)+vec2<f32>(9.0,2.0));
    let gusty=smoothstep(0.3-0.25*rough,0.75-0.25*rough,windpatch);
    let cap=smoothstep(cap_start+0.05,cap_start+0.35,swell.breakers)*gusty*at.shelter;
    let fade=smoothstep(2.0,5.0,far)*(1.0-smoothstep(32.0,45.0,far));
    let strength=cap*breeze*fade*region;
    if(strength<=0.02){return o;}
    let t=turn*period;
    let size=(0.25+0.3*r2.x)*(1.0+1.2*turn)*(0.7+0.3*cap);
    let xy=shown.xy+toward*(0.3+0.04*sea.wind.z)*t+vec2<f32>(-toward.y,toward.x)*(r2.y-0.5)*0.5;
    var pos=vec3<f32>(xy,shown.z+0.05+(0.1+0.25*r2.x)*sqrt(turn)*cap+0.4*size);
    // drawn out a little along the wind as it is seen
    let wind=vec3<f32>(toward,0.0);
    let seen=vec2<f32>(dot(wind,frame.cam_right.xyz),dot(wind,frame.cam_up.xyz));
    let d=select(vec2<f32>(1.0,0.0),normalize(seen),length(seen)>0.05);
    let stretch=1.0+0.6*min(length(seen),1.0);
    let offset=d*quad.x*size*stretch+vec2<f32>(-d.y,d.x)*quad.y*size*0.8;
    pos+=frame.cam_right.xyz*offset.x+frame.cam_up.xyz*offset.y;
    o.clip=frame.view_proj*vec4<f32>(pos,1.0);o.world=pos;o.uv=quad;
    // (twice the spindrift's mist, as thick as the cap)
    o.life=smoothstep(0.0,0.15,turn)*(1.0-smoothstep(0.4,1.0,turn))*strength*2.0;
    o.seed=fract(r2.x*7.0+puff*0.31);
    return o;
}
// The white water of a splash (kind 13), drawn here rather than taken from
// a texture: billows at three scales, each layer turned from the last and
// the whole warped, so that cut at a threshold it leaves round lumps and
// torn wisps. (One layer of the value noise cut so read as a muddy blotch
// with square bites out of it.)
// Light on the water's white water out of it (spray, splashes, a crash's
// sheets, the drops round them), held as the foam on the water is under a
// classic sky (water_pixel's foam_light): there the frame is in Second
// Life's own units and not tone mapped, and what the sun lit over white
// burnt out. A splash's thin wisps lit by a low sun behind them, some six
// times the foam's light, drew as flashes of white light (reported by a
// tester on the grid, 2026-12-01).
fn water_spray_held(c: vec3<f32>) -> vec3<f32> {
    if(!is_classic_sky()){return c;}
    let peak=max(c.r,max(c.g,c.b));
    return c/max(1.0,peak/1.15);
}
fn water_spray_billows(p: vec2<f32>, seed: f32) -> f32 {
    let o=vec2<f32>(seed*17.0,seed*29.0);
    let warp=vec2<f32>(water_fx_noise(p*1.7+o),water_fx_noise(p*1.7+o.yx+vec2<f32>(5.2,1.3)))-0.5;
    let q=p+warp*0.9;
    let a=water_fx_noise(q*2.7+o);
    let b=water_fx_noise(vec2<f32>(q.x*0.6-q.y*0.8,q.x*0.8+q.y*0.6)*5.9+o.yx);
    let c=water_fx_noise(vec2<f32>(q.x*0.28+q.y*0.96,q.y*0.28-q.x*0.96)*12.7+vec2<f32>(3.1,o.x));
    return a*0.52+b*0.31+c*0.17;
}
// The colour of a crash's particles (water_crash_particle): its sheets
// (water_crash_sheet_lit), droplets, and the white water it leaves, lit
// by the sun and greyed by the sky's light under. `foot`: how much of the
// quad's uv a pixel spans (taken at the fragment's entry, where the
// derivatives are allowed).
fn water_crash_lit(in: WaterParticleOut, foot: f32) -> WaterParticleLit {
    if(in.life<=0.001){discard;}
    if(in.kind==11u){return water_crash_sheet_lit(in);}
    let sun=normalize(frame.sun_dir.xyz);
    let day=clamp(frame.sun_dir.z*2.5,0.15,1.0);
    var alpha=0.0;var lit=0.6;var up=0.5;
    let r=length(in.uv);
    let view=normalize(frame.camera_pos.xyz-in.world);
    // in the sun's shadow (taken once here, out of the branches below)
    let shade=sun_shadow(in.world,vec3<f32>(0.0,0.0,1.0),distance(in.world,frame.camera_pos.xyz),in.clip.xy);
    // the loose drops of water thrown off a crest (kind 13), drawn as
    // beads of clear water over its white core: the light they send
    // (`bead`, weighed by `bead_l`, how much of the pixel they fill) and
    // how much of what is behind them they hide (`bead_a`)
    var bead=vec3<f32>(0.0);var bead_l=0.0;var bead_a=0.0;
    // how much brighter the sun makes the fine mist (kind 12) than as foam
    var forward=1.0;
    if(in.kind==9u) {
        // the foam spreading at the foot: a lace of thin strands over a
        // faint veil, its rim torn and ragged. (A disc with blotches cut in
        // it read as a sprite: the rim is the disc's radius bent by noise,
        // the strands two scales of ridged noise warped together.)
        let p=in.world.xy;
        let warp=vec2<f32>(water_fx_noise(p*0.4+in.seed*9.0),water_fx_noise(p*0.4+vec2<f32>(4.1,in.seed*5.0)))-0.5;
        let q=p+warp*2.5;
        let ridge=1.0-abs(water_fx_noise(q*1.3)*0.6+water_fx_noise(q*3.4+vec2<f32>(3.0,8.0))*0.4-0.5)*2.0;
        let fine=1.0-abs(water_fx_noise(q*7.0+vec2<f32>(in.seed*13.0,1.7))-0.5)*2.0;
        let wobble=water_fx_noise(in.uv*1.4+vec2<f32>(in.seed*11.0,2.3))*0.6+water_fx_noise(in.uv*3.6+vec2<f32>(5.1,in.seed*7.0))*0.4;
        let rim=1.0-smoothstep(0.25,1.0,r*(0.7+0.7*wobble));
        var lace=smoothstep(0.58,0.86,ridge)*mix(0.55,1.0,smoothstep(0.4,0.8,fine));
        if(water_foam_textured()) {
            // the foam texture's lace, thinning as it spreads (life)
            let t=water_foam_lace(p,distance(in.world,frame.camera_pos.xyz)*0.0012+0.002);
            lace=water_foam_lace_cover(0.35+0.45*in.life,t);
        }
        alpha=rim*(0.12+0.6*lace)*0.75;
        lit=0.75;up=1.0;
    } else if(in.kind==13u) {
        // water thrown up off a crest (water_spindrift_particle): a
        // cluster of drops, denser than the mist, with a few loose drops
        // round it; breaking up into drops as it fades (GodotOceanWaves'
        // dissolve: fewer of its blobs clear the noise's rising cut)
        // (its billows drifting outward as it opens up; no edge to the quad)
        let opened=in.uv*mix(0.75,1.0,in.life);
        let edge=1.0-smoothstep(0.55,1.0,r);
        // denser toward its heart, so that it breaks up from its rim in as
        // the cut rises; the cut's edge as soft as a pixel's span of the
        // billows (some three of their units per unit of uv), so that far
        // off it does not crawl
        let heart=exp(-r*r*1.8)*0.45;
        let dense=water_spray_billows(opened,in.seed)+heart-0.45;
        let cut=mix(0.5,0.16,in.life);
        let soft=0.04+foot*3.0;
        let cover=smoothstep(cut-soft,cut+soft+0.1,dense);
        let thick=smoothstep(cut,cut+0.35,dense);
        alpha=edge*cover*(0.4+0.4*thick);
        // Lit from the sun's side: a step toward the sun as it is seen,
        // into thinner water, is the sunlit side of a billow, into denser
        // water its shaded side. Its thin wisps glow with the sun behind
        // them (drops scatter forward, as the mist does), and are dim with
        // the sun behind the camera. (Lit alike all over, it was a flat
        // grey patch.)
        let toward=vec2<f32>(dot(sun,frame.cam_right.xyz),dot(sun,frame.cam_up.xyz));
        let sideways=min(length(toward),1.0);
        let nudge=toward/max(length(toward),1e-4)*0.16;
        let rs=length(in.uv+nudge);
        let sunward=water_spray_billows(opened+nudge,in.seed)+exp(-rs*rs*1.8)*0.45-0.45;
        let side=clamp(0.5+(dense-sunward)*3.0,0.0,1.0);
        let thin=1.0-thick;
        forward=1.0+(min(water_hg_phase(dot(-sun,view),0.7)*4.0*PI,6.0)-1.0)*0.6*thin;
        lit=0.85*mix(1.0,0.45+1.1*side,0.8*sideways);up=0.9;
        // The loose drops round it are water, not foam: clear beads a few
        // millimetres across that mirror the sky at their rims (Fresnel),
        // show the sky bent through them (a sphere of water is a strong
        // lens), and catch the sun as a sharp glint, and as a glow when it
        // is behind them. (Drawn white as the foam is, they read as flecks
        // of foam thrown up.) Each bead's surface as a sphere facing the
        // camera, its quad's way across the view taken as the camera's.
        // What is behind a bead is the pixel under it, left to the blend
        // (what it hides, `bead_a`): the scene's copy lacks the water and
        // all drawn after it, and showed through the beads as dark specks.
        let q=opened*6.0+vec2<f32>(in.seed*31.0,in.seed*17.0);
        let cell=floor(q);
        let at=water_fx_hash(cell);
        let d=(fract(q)-0.5-(at-0.5)*0.6)/0.12;
        // A bead is some 0.04 of the uv across; under two pixels it is
        // drawn as a soft point of two, as faint as it is small (sharp and
        // smaller than a pixel, the beads crawled as a pepper of specks)
        let px=0.04/max(foot,1e-5);
        let grow=clamp(2.0/px,1.0,3.0);
        let rr=length(d)/grow;
        let faint=min(px/2.0,1.0);
        let drop=(1.0-smoothstep(0.5,1.05,rr))*step(0.55,water_fx_hash(cell+vec2<f32>(3.7,1.3)).x)*edge*faint*faint;
        if(drop>0.0) {
            let dn=d/grow;
            let n=normalize(frame.cam_right.xyz*dn.x+frame.cam_up.xyz*dn.y+view*sqrt(max(1.0-min(rr*rr,1.0),0.0)));
            let fresnel=0.02037+0.97963*pow(1.0-max(dot(n,view),0.0),5.0);
            let refl=reflect(-view,n);
            let sky=sky_color(vec3<f32>(refl.xy,abs(refl.z)));
            let glint=frame.sun_color.rgb*frame.sun_dir.w*pow(max(dot(refl,sun),0.0),90.0)*4.0*shade;
            // the sun through it from behind, focused toward the camera
            let through=frame.sun_color.rgb*frame.sun_dir.w*pow(max(dot(-view,sun),0.0),6.0)*0.6*shade;
            bead=sky*(0.15+0.85*fresnel)+frame.sky_horizon.rgb*0.08+glint+through;
            bead_l=drop;
            bead_a=drop*(0.2+0.6*fresnel);
        }
    } else if(in.kind==12u) {
        // spindrift and the crests' fuzz: a soft, torn puff of fine mist
        // (water_spindrift_particle, vs_water_crest_mist), with a grain of
        // its own
        let n=water_fx_noise(in.uv*1.7+vec2<f32>(in.seed*13.0,frame.camera_pos.w*0.4))*0.6+water_fx_noise(in.uv*4.3+vec2<f32>(3.0,in.seed*7.0))*0.4;
        let grain=water_fx_noise(in.uv*11.0+vec2<f32>(in.seed*23.0,frame.camera_pos.w*1.3));
        alpha=exp(-r*r*2.2)*smoothstep(0.3,0.8,n)*(0.75+0.5*grain)*0.12;
        // Droplets of mist scatter the sun mostly forward (Mie: drops of
        // tens of micrometres, g some 0.8): a veil of spray glows against a
        // low sun and is hardly there with the sun behind the camera, where
        // lit as foam it was the same from every side. Over an isotropic
        // particle's (1/4π), held under eight times its light.
        forward=min(water_hg_phase(dot(-sun,view),0.8)*4.0*PI,8.0)*0.6+0.4;
        lit=0.85;up=0.9;
    } else if(in.kind==10u) {
        // white water streaming down the face in ropes
        let top=in.uv.y*0.5+0.5;
        let bend=water_fx_noise(vec2<f32>(top*3.0+in.seed*7.0,in.uv.x*2.0))-0.5;
        let n=water_fx_noise(vec2<f32>((in.uv.x+bend*0.15)*11.0+in.seed*19.0,top*(1.2+in.seed)+frame.camera_pos.w*2.2))*0.7+water_fx_noise(vec2<f32>(in.uv.x*23.0,top*4.0+frame.camera_pos.w*3.1))*0.3;
        alpha=smoothstep(0.58,0.82,n)*(1.0-smoothstep(0.5,1.0,abs(in.uv.x)))*(1.0-smoothstep(0.6,1.0,top))*smoothstep(0.0,0.15,top)*0.45;
        lit=0.55;up=0.4;
    } else {
        // a fine droplet
        alpha=(1.0-smoothstep(0.4,1.0,r))*0.85;
        lit=0.8;up=0.8;
    }
    alpha*=in.life;
    bead_l*=in.life;bead_a*=in.life;
    // (faded where it meets what is solid, over a few decimetres: lying on
    // a rock's uneven face it went in and out of it, flickering)
    let solid_depth=scene_depth_at(screen_uv(in.clip.xy));
    if(solid_depth>0.0) {
        let solid=world_from_depth(screen_uv(in.clip.xy),solid_depth);
        let near=clamp((distance(solid,frame.camera_pos.xyz)-distance(in.world,frame.camera_pos.xyz))/0.35,0.0,1.0);
        alpha*=near;bead_l*=near;bead_a*=near;
    }
    if(alpha<0.004 && bead_l<0.004){discard;}
    // lit as the foam on the water is (water_pixel's foam_light), in the
    // sun's shadow: brighter, it stood out as if fullbright
    let color=water_spray_held((frame.sky_horizon.rgb*(0.25+0.15*up)+frame.sun_color.rgb*(0.04+lit/PI)*forward*shade*day)*0.8);
    // (the beads behind the white of the core where it covers them)
    let out_a=alpha+bead_a*(1.0-alpha);
    return WaterParticleLit(color,alpha,water_spray_held(bead),bead_l*(1.0-alpha),out_a,true);
}
// A sheet of a crash (water_crash_particle): water first, see-through and
// mirroring the sky, going white as it is torn and aerated toward its rim
// and as it falls apart; ragged holes open from the rim down as it goes.
// `seed`: its own (whole part, 0..999) and how far it has torn (twice the
// fraction, 0..1.9).
fn water_crash_sheet_lit(in: WaterParticleOut) -> WaterParticleLit {
    let top=in.uv.y*0.5+0.5;
    let torn=fract(in.seed)*2.0;
    let own=floor(in.seed)/1000.0;
    // The pattern is the sheet's own (across it, up it), not the world's:
    // it rises with the water and stretches as the sheet grows, drawn out
    // upward the way flung water is. (In world space the sheet rose through
    // a still pattern, as if a light swept up a patterned wall.) Warped, in
    // turned layers: thresholded plain value noise tore into square blocks.
    let q=vec2<f32>(in.uv.x*2.2,top*3.0)+vec2<f32>(own*41.0,-own*7.0);
    let warp=vec2<f32>(water_fx_noise(q*1.3),water_fx_noise(q*1.3+vec2<f32>(5.1,2.7)))-0.5;
    let w=q+warp*1.6;
    let ragged=water_fx_noise(w*2.3)*0.6+water_fx_noise(vec2<f32>(w.x*0.7-w.y*0.7,w.x*0.7+w.y*0.7)*4.1+vec2<f32>(3.3,1.9))*0.4;
    let fine=water_fx_noise(vec2<f32>(w.x*0.5+w.y*0.87,w.y*0.5-w.x*0.87)*8.3+vec2<f32>(own*13.0,0.0));
    let streaks=water_fx_noise(vec2<f32>((in.uv.x+own)*5.0+warp.x*2.0,top*2.4+own*5.0));
    // the sheet tears from its rim down, and more as it falls
    let tear=0.12+top*0.38+max(torn-0.6,0.0)*0.55;
    let holes=smoothstep(tear,tear+0.22,ragged*0.6+fine*0.28+streaks*0.12);
    let sides=1.0-smoothstep(0.65,1.0,abs(in.uv.x));
    let foot=smoothstep(0.0,0.06,top);
    let white=clamp(0.15+top*0.65+torn*0.35+(fine-0.5)*0.3,0.0,1.0);
    let rim=smoothstep(0.82,0.97,top)*(0.6+fine*0.4);
    let view=normalize(frame.camera_pos.xyz-in.world);
    let normal=normalize(in.normal+vec3<f32>((ragged-0.5)*0.25,(fine-0.5)*0.25,(streaks-0.5)*0.15));
    let facing=abs(dot(normal,view));
    let fresnel=0.02037+0.97963*pow(1.0-facing,5.0);
    let sun=normalize(frame.sun_dir.xyz);
    let day=clamp(frame.sun_dir.z*2.5,0.15,1.0);
    let lit=abs(dot(normal,sun));
    let uv=clamp(screen_uv(in.clip.xy)+vec2<f32>(dot(normal,frame.cam_right.xyz),-dot(normal,frame.cam_up.xyz))*0.02,vec2<f32>(0.001),vec2<f32>(0.999));
    let behind=textureSampleLevel(scene_tex,lin_clamp,uv,0.0).rgb;
    let reflected=sky_color(reflect(-view,normal));
    let water=mix(behind*vec3<f32>(0.82,0.92,0.94),reflected,fresnel*0.75);
    // (lit as the foam on the water, in the sun's shadow)
    let shade=sun_shadow(in.world,normal,distance(in.world,frame.camera_pos.xyz),in.clip.xy);
    let foam=(frame.sky_horizon.rgb*0.32+frame.sun_color.rgb*(0.04+lit/PI)*shade*day)*0.8;
    let color=water_spray_held(mix(water,foam,max(white,rim)));
    // (fading out as it turns edge on: never a line across the view)
    let edge_on=smoothstep(0.06,0.32,abs(dot(normalize(in.normal),view)));
    var alpha=(0.3+0.6*max(white,rim)+fresnel*0.25)*holes*sides*foot*in.life*edge_on;
    alpha=min(alpha,0.95);
    if(alpha<0.004){discard;}
    let depth=scene_depth_at(screen_uv(in.clip.xy));
    var a=alpha;
    if(depth>0.0) {
        let solid=world_from_depth(screen_uv(in.clip.xy),depth);
        a*=clamp((distance(solid,frame.camera_pos.xyz)-distance(in.world,frame.camera_pos.xyz))/0.35,0.0,1.0);
    }
    return WaterParticleLit(color,a,vec3<f32>(0.0),0.0,a,false);
}
// A drop dripping off a wet avatar (kind 6, scene/avatar_drip.rs): a thin
// cylinder of water across
// its streak (`normal` its side), reflecting the sky, the sun shining
// through it from behind and the lamps around lighting it; soft where it
// meets what is behind. Only the light it adds: what is behind it comes from the scene's copy, which lacks
// what is drawn later (a blended prim the avatar stands on showed the sea
// under it through the drops, as if they fell behind it), and a drop of a
// few millimetres shows what is behind it hardly bent.
const DRIP_BODY: f32 = 0.55;
fn water_drip_lit(in: WaterParticleOut) -> WaterParticleLit {
    if(in.life<=0.001){discard;}
    let across=in.uv.x;
    let r=1.0-across*across;
    if(r<=0.0){discard;}
    let view=normalize(frame.camera_pos.xyz-in.world);
    let normal=normalize(in.normal*across+view*sqrt(r));
    let taper=1.0-smoothstep(0.55,1.0,abs(in.uv.y));
    let fresnel=0.02037+0.97963*pow(1.0-max(dot(normal,view),0.0),5.0);
    let suv=screen_uv(in.clip.xy);
    let reflection=reflect(-view,normal);
    let reflected=sky_color(vec3<f32>(reflection.xy,abs(reflection.z)));
    let toward_sun=max(dot(-view,frame.sun_dir.xyz),0.0);
    let glint=frame.sun_color.rgb*frame.sun_dir.w*(pow(toward_sun,12.0)*1.5+pow(toward_sun,3.0)*0.15);
    let ambient=frame.sky_horizon.rgb*0.12;
    let lamps=drop_lamps(in.world,in.clip.xy,view);
    // a body of its own: the sky it reflects across it (brightest at its
    // edges) and a soft fill, over what is behind (only added light was
    // too faint to see)
    let color=water_spray_held(reflected*(0.3+0.7*fresnel)+frame.sky_horizon.rgb*0.12+(glint+ambient)*(0.35+fresnel)+lamps*(0.3+fresnel*0.5));
    var alpha=taper*sqrt(r)*(0.45+fresnel*0.55)*in.life;
    let depth=scene_depth_at(suv);
    if(depth>0.0){
        let behind=world_from_depth(suv,depth);
        alpha*=clamp((distance(behind,frame.camera_pos.xyz)-distance(in.world,frame.camera_pos.xyz))/0.05,0.0,1.0);
    }
    if(alpha<0.003){discard;}
    // (covering what is behind up to some half at its core: DRIP_BODY)
    return WaterParticleLit(color,alpha,vec3<f32>(0.0),0.0,alpha*DRIP_BODY,false);
}
// A water particle, lit, before the fog: its colour and what it covers
// (`c1` by `w1`; a crash's beads add `c2` by `w2` where `two`), `a` its
// alpha. Every kind is fogged at its own point (`in.world`), so the fog's
// test is asked once, in `water_particle_color`: one call of it per kind was
// the sea's waves (water_fx_wave) five times in the compiled shader, the
// slowest pipelines of a first start.
struct WaterParticleLit {
    c1: vec3<f32>,
    w1: f32,
    c2: vec3<f32>,
    w2: f32,
    a: f32,
    two: bool,
}
// After every discard of the kinds, as each asked it before.
fn water_particle_color(in: WaterParticleOut, foot: f32) -> vec4<f32> {
    let lit=water_particle_lit(in,foot);
    let in_water=water_fogs_source(in.world);
    var rgb=apply_fog_known(lit.c1,in.world,in_water)*lit.w1;
    if(lit.two){rgb+=apply_fog_known(lit.c2,in.world,in_water)*lit.w2;}
    return vec4<f32>(rgb,lit.a);
}
fn water_particle_lit(in: WaterParticleOut, foot: f32) -> WaterParticleLit {
    if(in.kind>=7u) {
        return water_crash_lit(in,foot);
    }
    if(in.kind==6u) {
        return water_drip_lit(in);
    }
    if(in.kind==2u || in.kind==4u) {
        let top=in.uv.y*0.5+0.5;
        let ragged=water_fx_noise(in.world.xy*7.0+vec2<f32>(in.level,top*3.0));
        let fine=water_fx_noise(in.world.xy*19.0+top*2.0);
        let holes=smoothstep(0.14+top*0.43,0.30+top*0.43,ragged*0.7+fine*0.3);
        let edge=smoothstep(0.72,0.98,top)*(0.55+fine*0.45);
        let view=normalize(frame.camera_pos.xyz-in.world);
        let normal=normalize(in.normal+vec3<f32>((ragged-0.5)*0.12,(fine-0.5)*0.12,0.0));
        let fresnel=0.02037+0.97963*pow(1.0-abs(dot(normal,view)),5.0);
        var alpha=(0.22+fresnel*0.28+edge*0.32)*holes*in.life;
        let uv=clamp(screen_uv(in.clip.xy)+vec2<f32>(dot(normal,frame.cam_right.xyz),-dot(normal,frame.cam_up.xyz))*0.006*in.life,vec2<f32>(0.001),vec2<f32>(0.999));
        let transmitted=textureSampleLevel(scene_tex,lin_clamp,uv,0.0).rgb;
        let reflection=reflect(-view,normal);
        let reflected=sky_color(vec3<f32>(reflection.xy,abs(reflection.z)));
        let light=frame.sky_horizon.rgb*0.4+frame.sun_color.rgb*max(frame.sun_dir.z,0.0)*0.4;
        let color=mix(transmitted*0.94,reflected,fresnel*0.7)+light*(0.04+edge*select(0.42,0.65,in.kind==4u));
        let depth=scene_depth_at(screen_uv(in.clip.xy));
        if(depth>0.0) {
            let behind=world_from_depth(screen_uv(in.clip.xy),depth);
            alpha*=clamp((distance(behind,frame.camera_pos.xyz)-distance(in.world,frame.camera_pos.xyz))/0.12,0.0,1.0);
        }
        return WaterParticleLit(color,alpha,vec3<f32>(0.0),0.0,alpha,false);
    }
    let radius=length(in.uv); if(radius>1.0 || in.life<=0.001){discard;}
    var alpha=(1.0-smoothstep(0.2,1.0,radius))*0.4;
    if(in.kind==1u){alpha=exp(-pow((radius-0.8)*14.0,2.0))*0.3+exp(-length(in.uv-vec2<f32>(-0.25,0.3))*18.0)*0.1;}
    let depth=scene_depth_at(screen_uv(in.clip.xy));
    if(depth>0.0){let behind=world_from_depth(screen_uv(in.clip.xy),depth);alpha*=clamp((distance(behind,frame.camera_pos.xyz)-distance(in.world,frame.camera_pos.xyz))/0.15,0.0,1.0);}
    let sphere=normalize(vec3<f32>(in.uv,sqrt(max(1.0-radius*radius,0.001))));
    let normal=frame.cam_right.xyz*sphere.x+frame.cam_up.xyz*sphere.y+normalize(frame.camera_pos.xyz-in.world)*sphere.z;
    let reflected=sky_color(reflect(normalize(in.world-frame.camera_pos.xyz),normal));
    let sun=pow(max(dot(reflect(-normalize(frame.sun_dir.xyz),normal),normalize(frame.camera_pos.xyz-in.world)),0.0),64.0);
    var lighting=reflected*0.35+frame.sun_color.rgb*sun*0.5+frame.sky_horizon.rgb*0.15;
    if(in.kind==3u){lighting+=frame.sky_horizon.rgb*0.32+frame.sun_color.rgb*0.12;alpha*=1.3;}
    alpha*=in.life;
    return WaterParticleLit(lighting,alpha,vec3<f32>(0.0),0.0,alpha,false);
}
@fragment
fn fs_water_particle(in: WaterParticleOut) -> @location(0) vec4<f32> {
    // (how much of the quad a pixel spans, before anything is discarded)
    let foot=max(fwidth(in.uv.x),fwidth(in.uv.y));
    if(!camera_underwater() && in.world.z<in.level){discard;}
    return water_particle_color(in,foot)*water_particle_unhidden(in);
}
// How much of a particle seen from above the water the sea in front of it
// leaves visible: the water writes no depth, so without this a crest or its
// foam between the camera and the spray behind it did not hide it. The
// nearest water surface of the pixel (water_interface, the displaced waves)
// against the particle's own distance, faded over a few decimetres.
fn water_particle_unhidden(in: WaterParticleOut) -> f32 {
    if(camera_underwater()){return 1.0;}
    let first=textureLoad(water_interface,vec2<i32>(in.clip.xy),0);
    if(first<=0.0){return 1.0;}
    let water=1.0/first-1.0;
    let mine=1.0/water_interface_depth(in.clip.w)-1.0;
    return clamp((water-mine)/0.8+1.0,0.0,1.0);
}
@fragment
fn fs_water_particle_under(in: WaterParticleOut) -> @location(0) vec4<f32> {
    let foot=max(fwidth(in.uv.x),fwidth(in.uv.y));
    if(camera_underwater() || in.world.z>=in.level){discard;}
    return water_particle_color(in,foot);
}

// ------------------------------------------------------------------ drops
// How long the eye smears a falling drop into a streak (s).
const DROP_EXPOSURE: f32 = 0.05;
// Drops are never drawn thinner than this many pixels (they fade instead).
const DROP_MIN_PX: f32 = 1.3;

// The light local lights give a drop: some all around it, much more when the
// lamp is behind it seen from the camera (the halo of the drops around a
// street light). Point lights only; projectors are left out.
fn drop_lamps(world: vec3<f32>, frag: vec2<f32>, view: vec3<f32>) -> vec3<f32> {
    var lights = light_walk(world, frag);
    var sum = vec3<f32>(0.0);
    for (var i = next_light(&lights); i >= 0; i = next_light(&lights)) {
        let lt = frame.lights[i];
        let to_l = lt.pos_radius.xyz - world;
        let dist = length(to_l);
        let radius = lt.pos_radius.w;
        if (dist >= radius) { continue; }
        let atten = ll_light_atten(dist / radius, lt.color_falloff.w);
        let behind = max(dot(-view, to_l / max(dist, 1e-4)), 0.0);
        sum += lt.color_falloff.rgb * atten * (0.06 + pow(behind, 8.0) * 1.1);
    }
    return sum;
}

// The facing from the depth: the nearer neighbour on each axis (no seams
// at edges). Flat on each triangle.
fn depth_facing(uv: vec2<f32>, world: vec3<f32>) -> vec3<f32> {
    let px = frame.screen.zw;
    let r0 = world_from_depth(uv + vec2<f32>(px.x, 0.0), scene_depth_at(uv + vec2<f32>(px.x, 0.0))) - world;
    let l0 = world - world_from_depth(uv - vec2<f32>(px.x, 0.0), scene_depth_at(uv - vec2<f32>(px.x, 0.0)));
    let d0 = world_from_depth(uv + vec2<f32>(0.0, px.y), scene_depth_at(uv + vec2<f32>(0.0, px.y))) - world;
    let u0 = world - world_from_depth(uv - vec2<f32>(0.0, px.y), scene_depth_at(uv - vec2<f32>(0.0, px.y)));
    let dx = select(l0, r0, dot(r0, r0) < dot(l0, l0));
    let dy = select(u0, d0, dot(d0, d0) < dot(u0, u0));
    var n = normalize(cross(dx, dy));
    if (dot(n, frame.camera_pos.xyz - world) < 0.0) { n = -n; }
    return n;
}

// The backwash on the sand (water_backwash): how much of a draining sheet
// of water lies here (x, 0..1) and the swash's foam on it (y, 0..1), the
// same lace as on the water, dragged seaward with it, so the wave is seen
// pulling back out to sea instead of sinking into the sand. `at` the sea read here, `theta` the
// swell's phase, `reach` how high the swash runs, `e` the sand's height
// above the still water (m).
fn water_sand_backwash(p:vec2<f32>,at:WaterSeaAt,theta:f32,reach:f32,e:f32)->vec2<f32> {
    let beach=water_swash_beach(at);
    let rise=water_swash_rise(theta).x;
    let back=water_backwash(theta,rise*reach,reach,e);
    let sheet=smoothstep(0.002,0.02,back.x)*beach;
    if(sheet<0.01 || !water_fx_on(2u)){return vec2<f32>(sheet,0.0);}
    // the swash's lace, as the water over it drew it (water_swash_foam):
    // where the water has sunk under the sand, its foam goes on sliding
    // back on the draining sheet, and fades with it
    let lace=water_swash_foam(p,at,theta,reach);
    let foam=sheet*lace*(0.7+0.25*water_fx.sea.frame.w)*water_fx.sea.look.x;
    return vec2<f32>(sheet,clamp(foam,0.0,1.0));
}
