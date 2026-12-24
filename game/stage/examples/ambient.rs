//! Offline sky visibility (R) and short-range ambient visibility (G) volumes.
//! Run from pc: cargo run --release --locked -p broto_stage --example ambient
//! An optional list of map IDs restricts which assets are regenerated.
use broto_sim::{data, Map};
use broto_stage::{ambient_cell, ambient_size, world};
use flate2::{write::GzEncoder, Compression};
use glam::Vec3;
use std::env;
use std::f32::consts::TAU;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::Path;
use std::time::Instant;

// Ambient visibility looks for nearby obstacles up to 1.5 m away. Padding
// lets rays cross the edge of the exported volume without a false bright rim.
const PAD: usize = 8;
const LOCAL_RANGE: f32 = 1.5;
const BLOCK: usize = 4;
const SHADOW_PIXEL: f32 = 0.20;
const SKY_RINGS: usize = 5;
const SKY_AZIMUTHS: usize = 12;
const AMBIENT_RAYS: usize = 48;

type Triangle = [Vec3; 3];

/// Coordinates are world x/y/z; texture rows are x, then z, then y.
/// Authoring and runtime sample exactly the same metric grid.
#[derive(Clone, Copy)]
struct Grid {
    cell: f32,
    x: usize,
    z: usize,
    y: usize,
    px: usize,
    pz: usize,
    py: usize,
    bx: usize,
    bz: usize,
    by: usize,
    origin: Vec3,
}
impl Grid {
    fn new(id: &str) -> Self {
        let cell = ambient_cell(id);
        let [x, z, y] = ambient_size(id).map(|n| n as usize);
        let px = x + 2 * PAD;
        let pz = z + 2 * PAD;
        let py = y + 2 * PAD;
        Self {
            cell,
            x,
            z,
            y,
            px,
            pz,
            py,
            bx: px.div_ceil(BLOCK),
            bz: pz.div_ceil(BLOCK),
            by: py.div_ceil(BLOCK),
            origin: Vec3::new(-(x as f32) * cell * 0.5, 0., -(z as f32) * cell * 0.5),
        }
    }

    fn extent(self) -> Vec3 {
        Vec3::new(self.x as f32, self.y as f32, self.z as f32) * self.cell
    }

    fn voxels(self) -> usize {
        self.x * self.z * self.y
    }

    fn index(self, x: usize, y: usize, z: usize) -> usize {
        (y * self.z + z) * self.x + x
    }

    fn padded_index(self, x: usize, y: usize, z: usize) -> usize {
        (y * self.pz + z) * self.px + x
    }

    fn block_index(self, x: usize, y: usize, z: usize) -> usize {
        (y * self.bz + z) * self.bx + x
    }
}

fn triangles(grid: Grid, id: &str, mut glow: Option<&mut [Vec3]>) -> Vec<Triangle> {
    let scene = world(id);
    let poses = scene.poses(0.0);
    let mut triangles = Vec::new();
    for (i, mesh) in scene.meshes.iter().enumerate() {
        let caster = scene.is_static(i);
        if !caster && (glow.is_none() || !scene.stationary(i)) {
            continue;
        }
        let positions: Vec<_> = mesh
            .vertices
            .iter()
            .map(|v| poses[i].transform_point3(Vec3::new(v[0], v[1], v[2])))
            .collect();
        for idx in mesh.indices.chunks_exact(3) {
            let a = positions[idx[0] as usize];
            let b = positions[idx[1] as usize];
            let c = positions[idx[2] as usize];
            if let Some(lights) = glow.as_deref_mut() {
                let color = Vec3::from_slice(&mesh.vertices[idx[0] as usize][9..12]);
                if color.max_element() > 0.03 {
                    light_surface(grid, lights, [a, b, c], color * color);
                }
            }
            // Ground artwork and very low plinths must not darken a flat floor.
            if !caster || a.y.max(b.y).max(c.y) <= 0.15 {
                continue;
            }
            if (b - a).cross(c - a).length_squared() > 1e-12 {
                triangles.push([a, b, c]);
            }
        }
    }
    triangles
}

// Split large luminous faces along the longest edge. Deposit actual surface
// area rather than vertex count, so a finely modelled bulb is not a floodlight.
fn light_surface(grid: Grid, lights: &mut [Vec3], points: Triangle, color: Vec3) {
    let [a, b, c] = points;
    if a.min(b).min(c).cmpgt(grid.origin + grid.extent()).any()
        || a.max(b).max(c).cmplt(grid.origin).any()
    {
        return;
    }
    let midpoint = (a + b + c) / 3.;
    let size = [
        a.distance_squared(b),
        b.distance_squared(c),
        c.distance_squared(a),
    ];
    let longest = if size[0] >= size[1] && size[0] >= size[2] {
        0
    } else if size[1] >= size[2] {
        1
    } else {
        2
    };
    if size[longest] > grid.cell * grid.cell {
        let (u, v, w) = (
            points[longest],
            points[(longest + 1) % 3],
            points[(longest + 2) % 3],
        );
        let m = (u + v) * 0.5;
        light_surface(grid, lights, [u, m, w], color);
        light_surface(grid, lights, [m, v, w], color);
        return;
    }
    let cell = ((midpoint - grid.origin) / grid.cell).floor().as_ivec3();
    if cell.min_element() >= 0
        && cell.x < grid.x as i32
        && cell.y < grid.y as i32
        && cell.z < grid.z as i32
    {
        let area = (b - a).cross(c - a).length() * 0.5;
        lights[grid.index(cell.x as usize, cell.y as usize, cell.z as usize)] += color * area;
    }
}

// Diffuse the light of signs, furnace grilles and bioluminescent fungi
// through empty voxels. Sealed walls cannot transmit it into the next room.
fn emissive_bounce(grid: Grid, mut light: Vec<Vec3>, solid: &[u8]) -> Vec<u8> {
    let mut free = Vec::new();
    for y in 1..grid.y - 1 {
        for z in 1..grid.z - 1 {
            for x in 1..grid.x - 1 {
                let i = grid.index(x, y, z);
                if light[i].max_element() > 0. {
                    light[i] = light[i] / (0.034 + light[i].max_element());
                } else if solid[grid.padded_index(x + PAD, y + PAD, z + PAD)] == 0 {
                    free.push(i);
                }
            }
        }
    }
    let mut scratch = light.clone();
    let plane = grid.x * grid.z;
    for _ in 0..18 {
        for &i in &free {
            scratch[i] = (light[i - 1]
                + light[i + 1]
                + light[i - grid.x]
                + light[i + grid.x]
                + light[i - plane]
                + light[i + plane])
                * (0.965 / 6.);
        }
        std::mem::swap(&mut scratch, &mut light);
    }
    // Half-resolution, square-root encoding to preserve the dimmest tints.
    let mut bytes = Vec::with_capacity(grid.voxels() * 3 / 8);
    for y in (0..grid.y).step_by(2) {
        for z in (0..grid.z).step_by(2) {
            for x in (0..grid.x).step_by(2) {
                let start = grid.index(x, y, z);
                let mut avg = Vec3::ZERO;
                for j in [0, grid.x, plane, plane + grid.x] {
                    avg += light[start + j] + light[start + j + 1];
                }
                bytes.extend(
                    avg.to_array()
                        .map(|t| ((t / 8.).clamp(0., 1.).sqrt() * 255.).round() as u8),
                );
            }
        }
    }
    assert!(
        bytes.iter().any(|&v| v > 30),
        "nenhuma superfície emissiva nas amostras"
    );
    bytes
}

// Each direction sees the whole static mesh, including roofs higher than
// the exported volume. Rasterizing a directional depth map once is much
// cheaper than tracing that direction separately for every probe.
struct ShadowMap {
    basis: [Vec3; 3],
    offset: Vec3,
    width: usize,
    height: usize,
    depth: Vec<f32>,
}

impl ShadowMap {
    fn new(grid: Grid, dir: Vec3, triangles: &[Triangle]) -> Self {
        let right = Vec3::Y.cross(dir).normalize();
        let up = dir.cross(right);
        let basis = [right / SHADOW_PIXEL, up / SHADOW_PIXEL, dir];
        let center = grid.origin + grid.extent() * 0.5;
        let half = center - grid.origin;
        let u_radius = basis[0].abs().dot(half);
        let v_radius = basis[1].abs().dot(half);
        let width = (2.0 * u_radius).ceil() as usize + 4;
        let height = (2.0 * v_radius).ceil() as usize + 4;
        let offset = Vec3::new(
            (width - 1) as f32 * 0.5 - basis[0].dot(center),
            (height - 1) as f32 * 0.5 - basis[1].dot(center),
            0.0,
        );
        let mut shadow = Self {
            basis,
            offset,
            width,
            height,
            depth: vec![f32::NEG_INFINITY; width * height],
        };
        for triangle in triangles {
            let projected = triangle.map(|p| shadow.project(p));
            shadow.rasterize(projected);
        }
        shadow
    }

    fn project(&self, p: Vec3) -> Vec3 {
        Vec3::new(
            self.basis[0].dot(p),
            self.basis[1].dot(p),
            self.basis[2].dot(p),
        ) + self.offset
    }

    fn rasterize(&mut self, [a, b, c]: Triangle) {
        let min = a.min(b).min(c);
        let max = a.max(b).max(c);
        let x0 = min.x.ceil().max(0.0) as i32;
        let x1 = max.x.floor().min((self.width - 1) as f32) as i32;
        let y0 = min.y.ceil().max(0.0) as i32;
        let y1 = max.y.floor().min((self.height - 1) as f32) as i32;
        if x0 > x1 || y0 > y1 {
            return;
        }

        let ab = b - a;
        let ac = c - a;
        let area = ab.x * ac.y - ab.y * ac.x;
        if area.abs() < 1e-7 {
            return;
        }
        let inv_area = area.recip();
        // Include triangle edges so shared edges don't cut gaps into roofs.
        for y in y0..=y1 {
            let row = y as usize * self.width;
            let dy = y as f32 - a.y;
            for x in x0..=x1 {
                let dx = x as f32 - a.x;
                let u = (dx * ac.y - dy * ac.x) * inv_area;
                let v = (ab.x * dy - ab.y * dx) * inv_area;
                if u >= -1e-5 && v >= -1e-5 && u + v <= 1.00001 {
                    let d = a.z + u * ab.z + v * ac.z;
                    let pixel = &mut self.depth[row + x as usize];
                    *pixel = (*pixel).max(d);
                }
            }
        }
    }

    fn add_visibility(&self, grid: Grid, values: &mut [f32], weight: f32) {
        let dx = Vec3::new(self.basis[0].x, self.basis[1].x, self.basis[2].x) * grid.cell;
        let dy = Vec3::new(self.basis[0].y, self.basis[1].y, self.basis[2].y) * grid.cell;
        let dz = Vec3::new(self.basis[0].z, self.basis[1].z, self.basis[2].z) * grid.cell;
        let start = self.project(grid.origin + Vec3::splat(grid.cell * 0.5));
        for y in 0..grid.y {
            for z in 0..grid.z {
                let row = start + dy * y as f32 + dz * z as f32;
                for (x, value) in values[grid.index(0, y, z)..grid.index(0, y, z) + grid.x]
                    .iter_mut()
                    .enumerate()
                {
                    let p = row + dx * x as f32;
                    // Bias handles probes on a surface. Compare each depth
                    // before interpolating (PCF); interpolating depths across
                    // a window or the edge of a roof causes light leaks.
                    let receiver = p.z + 0.12;
                    let px = p.x as usize;
                    let py = p.y as usize;
                    let fx = p.x - px as f32;
                    let fy = p.y - py as f32;
                    let i = py * self.width + px;
                    let a = (receiver >= self.depth[i]) as u8 as f32;
                    let b = (receiver >= self.depth[i + 1]) as u8 as f32;
                    let c = (receiver >= self.depth[i + self.width]) as u8 as f32;
                    let d = (receiver >= self.depth[i + self.width + 1]) as u8 as f32;
                    let top = a + (b - a) * fx;
                    let bottom = c + (d - c) * fx;
                    *value += weight * (top + (bottom - top) * fy);
                }
            }
        }
    }
}

fn sky_visibility(grid: Grid, triangles: &[Triangle]) -> Vec<f32> {
    let mut values = vec![0.0; grid.voxels()];
    // Almost equal-solid-angle rings sample horizon, openings in walls,
    // sloped roofs and zenith. Stagger the azimuths between rings.
    for ring in 0..SKY_RINGS {
        let y = (ring as f32 + 0.7) / (SKY_RINGS as f32 + 0.35);
        let radius = (1.0 - y * y).sqrt();
        for k in 0..SKY_AZIMUTHS {
            let phi = TAU * (k as f32 + ring as f32 * 0.382) / SKY_AZIMUTHS as f32;
            let dir = Vec3::new(radius * phi.cos(), y, radius * phi.sin());
            ShadowMap::new(grid, dir, triangles).add_visibility(
                grid,
                &mut values,
                1.0 / (SKY_RINGS * SKY_AZIMUTHS) as f32,
            );
        }
    }
    values
}

// Conservative triangle/voxel overlap using the separating axis test. Test
// the triangle plane and the nine edge/voxel-axis cross products. Unlike
// AABB-only rasterization this preserves diagonal walls and curved furniture.
fn voxelize(grid: Grid, triangles: &[Triangle]) -> Vec<u8> {
    let origin = grid.origin - Vec3::splat(PAD as f32 * grid.cell);
    let far = Vec3::new(grid.px as f32, grid.py as f32, grid.pz as f32);
    let mut solid = vec![0; grid.px * grid.pz * grid.py];
    for triangle in triangles {
        let [a, b, c] = triangle.map(|p| (p - origin) / grid.cell);
        let min = a.min(b).min(c);
        let max = a.max(b).max(c);
        if min.cmpge(far).any() || max.cmplt(Vec3::ZERO).any() {
            continue;
        }
        let lo = min.floor().max(Vec3::ZERO);
        let hi = max.floor().min(far - Vec3::ONE);
        let edges = [b - a, c - b, a - c];
        let mut axes = [Vec3::ZERO; 10];
        axes[0] = edges[0].cross(edges[1]);
        for (i, edge) in edges.iter().enumerate() {
            axes[3 * i + 1] = edge.cross(Vec3::X);
            axes[3 * i + 2] = edge.cross(Vec3::Y);
            axes[3 * i + 3] = edge.cross(Vec3::Z);
        }
        let spans = axes.map(|axis| {
            let pa = axis.dot(a);
            let pb = axis.dot(b);
            let pc = axis.dot(c);
            let radius = axis.abs().element_sum() * 0.5;
            (
                axis,
                pa.min(pb).min(pc) - radius,
                pa.max(pb).max(pc) + radius,
            )
        });
        for y in lo.y as usize..=hi.y as usize {
            for z in lo.z as usize..=hi.z as usize {
                for x in lo.x as usize..=hi.x as usize {
                    let i = grid.padded_index(x, y, z);
                    if solid[i] != 0 {
                        continue;
                    }
                    let center = Vec3::new(x as f32, y as f32, z as f32) + Vec3::splat(0.5);
                    if spans.iter().all(|&(axis, min, max)| {
                        let p = axis.dot(center);
                        p >= min - 1e-5 && p <= max + 1e-5
                    }) {
                        solid[i] = 1;
                    }
                }
            }
        }
    }
    solid
}

// Short rays traverse the occupied voxels in distance order. All probes
// share paths relative to their centers, so grid stepping is precomputed.
fn ray_steps(grid: Grid, dir: Vec3) -> Vec<(isize, f32)> {
    let inv = dir.abs().recip() * grid.cell;
    let mut next = inv * 0.5;
    let sign = dir.signum().as_ivec3();
    let mut p = glam::IVec3::ZERO;
    let mut steps = Vec::new();
    loop {
        let dist = next.min_element();
        if dist >= LOCAL_RANGE {
            break;
        }
        if dist == next.x {
            p.x += sign.x;
            next.x += inv.x;
        } else if dist == next.y {
            p.y += sign.y;
            next.y += inv.y;
        } else {
            p.z += sign.z;
            next.z += inv.z;
        }
        let offset =
            p.x as isize + grid.px as isize * (p.z as isize + grid.pz as isize * p.y as isize);
        let t = dist / LOCAL_RANGE;
        let occlusion = 1.0 - t * t * (3.0 - 2.0 * t);
        steps.push((offset, occlusion));
    }
    steps
}

// Mark only coarse blocks close enough to an obstacle to require local rays.
fn near_geometry(grid: Grid, solid: &[u8]) -> Vec<bool> {
    let mut occupied = vec![false; grid.bx * grid.bz * grid.by];
    for y in 0..grid.py {
        for z in 0..grid.pz {
            for x in 0..grid.px {
                if solid[grid.padded_index(x, y, z)] != 0 {
                    occupied[grid.block_index(x / BLOCK, y / BLOCK, z / BLOCK)] = true;
                }
            }
        }
    }
    let mut near = vec![false; occupied.len()];
    // A 1.5 m ray visits at most six cells along any axis. Two 4-cell
    // blocks in each direction therefore cover every possible hit.
    for y in 0..grid.by {
        for z in 0..grid.bz {
            for x in 0..grid.bx {
                if !occupied[grid.block_index(x, y, z)] {
                    continue;
                }
                for by in y.saturating_sub(2)..=(y + 2).min(grid.by - 1) {
                    for bz in z.saturating_sub(2)..=(z + 2).min(grid.bz - 1) {
                        for bx in x.saturating_sub(2)..=(x + 2).min(grid.bx - 1) {
                            near[grid.block_index(bx, by, bz)] = true;
                        }
                    }
                }
            }
        }
    }
    near
}

fn ambient_visibility(grid: Grid, solid: &[u8]) -> Vec<f32> {
    let near = near_geometry(grid, solid);
    let mut rays = Vec::new();
    // Opposite pairs on a Fibonacci hemisphere distribute equally across
    // azimuth and near vertical directions, with no axis-aligned stripes.
    for i in 0..AMBIENT_RAYS / 2 {
        let y = (i as f32 + 0.5) / (AMBIENT_RAYS / 2) as f32;
        let phi = i as f32 * TAU * 0.381966;
        let radius = (1.0 - y * y).sqrt();
        let dir = Vec3::new(radius * phi.cos(), y, radius * phi.sin());
        rays.push(ray_steps(grid, dir));
        rays.push(ray_steps(grid, -dir));
    }
    let mut values = vec![1.0; grid.voxels()];
    for y in 0..grid.y {
        for z in 0..grid.z {
            for x in 0..grid.x {
                let (px, py, pz) = (x + PAD, y + PAD, z + PAD);
                if !near[grid.block_index(px / BLOCK, py / BLOCK, pz / BLOCK)] {
                    continue;
                }
                // Disregard the starting voxel. The grid conservatively
                // contains triangles, including some probes on a surface.
                let i = grid.padded_index(px, py, pz) as isize;
                let mut occlusion = 0.0;
                for steps in &rays {
                    for &(offset, weight) in steps {
                        if solid[(i + offset) as usize] != 0 {
                            occlusion += weight;
                            break;
                        }
                    }
                }
                values[grid.index(x, y, z)] = 1.0 - occlusion / AMBIENT_RAYS as f32;
            }
        }
    }
    values
}

// Lightly filter each axis to soften discretization and integrate sub-voxel
// samples. Wide filters would transmit sky visibility through the walls.
fn smooth(grid: Grid, values: &mut Vec<f32>, side_weight: f32) {
    let mut scratch = vec![0.0; values.len()];
    for axis in 0..3 {
        let (stride, length) = match axis {
            0 => (1, grid.x),
            1 => (grid.x, grid.z),
            _ => (grid.x * grid.z, grid.y),
        };
        for (i, out) in scratch.iter_mut().enumerate() {
            let coordinate = (i / stride) % length;
            let prev = if coordinate > 0 { i - stride } else { i };
            let next = if coordinate + 1 < length {
                i + stride
            } else {
                i
            };
            *out =
                values[i] * (1.0 - 2.0 * side_weight) + (values[prev] + values[next]) * side_weight;
        }
        std::mem::swap(values, &mut scratch);
    }
}

fn diagnostic(grid: Grid, map: &Map, sky: &[f32]) {
    let height = 1.45;
    let gy = height / grid.cell - 0.5;
    let y0 = gy.floor() as usize;
    let fy = gy - y0 as f32;
    let at_height =
        |x, z| sky[grid.index(x, y0, z)] * (1.0 - fy) + sky[grid.index(x, y0 + 1, z)] * fy;
    for room in &map.rooms {
        let mut sum = 0.0;
        let mut n = 0;
        for z in 0..grid.z {
            for x in 0..grid.x {
                let p = grid.origin + Vec3::new(x as f32 + 0.5, 0.0, z as f32 + 0.5) * grid.cell;
                if (p.x - room.x).abs() > room.w * 0.5 - 0.55
                    || (p.z - room.z).abs() > room.d * 0.5 - 0.55
                    || !map.can_stand_height(p, 0.12, height)
                {
                    continue;
                }
                sum += at_height(x, z);
                n += 1;
            }
        }
        if n > 0 {
            println!(
                "  {} R={:.0}/255 ({} amostras livres)",
                room.name,
                sum * 255.0 / n as f32,
                n
            );
        }
    }
    let mut sum = 0.0;
    let mut n = 0;
    for &[sx, sz] in &map.spawns {
        if map
            .rooms
            .iter()
            .any(|room| (sx - room.x).abs() < room.w * 0.5 && (sz - room.z).abs() < room.d * 0.5)
        {
            continue;
        }
        let x = ((sx - grid.origin.x) / grid.cell).floor() as usize;
        let z = ((sz - grid.origin.z) / grid.cell).floor() as usize;
        if x < grid.x && z < grid.z {
            sum += at_height(x, z);
            n += 1;
        }
    }
    if n > 0 {
        println!(
            "  Spawns exteriores R={:.0}/255 ({} pontos)",
            sum * 255.0 / n as f32,
            n
        );
    }
}

fn bake(map: &Map, destination: &Path) -> io::Result<()> {
    let start = Instant::now();
    let grid = Grid::new(&map.id);
    let mut lights = matches!(
        map.id
            .trim_start_matches("defesa-")
            .trim_start_matches("arena-")
            .trim_start_matches("longa-"),
        "neon" | "fungos" | "vulcao"
    )
    .then(|| vec![Vec3::ZERO; grid.voxels()]);
    let triangles = triangles(grid, &map.id, lights.as_deref_mut());
    println!("{}: {} triângulos estáticos", map.id, triangles.len());
    let mut sky = sky_visibility(grid, &triangles);
    smooth(grid, &mut sky, 0.18);
    diagnostic(grid, map, &sky);
    println!("  Céu: {:.1}s", start.elapsed().as_secs_f32());

    let local_start = Instant::now();
    let solid = voxelize(grid, &triangles);
    let mut ambient = ambient_visibility(grid, &solid);
    smooth(grid, &mut ambient, 0.18);
    println!(
        "  Oclusão local: {:.1}s",
        local_start.elapsed().as_secs_f32()
    );

    let to_byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    let mut bytes = Vec::with_capacity(grid.voxels() * 2);
    for (r, g) in sky.into_iter().zip(ambient) {
        bytes.extend([to_byte(r), to_byte(g)]);
    }
    let mut len = save_volume(destination, &map.id, "rg", &bytes)?;
    if let Some(lights) = lights {
        len += save_volume(
            destination,
            &map.id,
            "rgb",
            &emissive_bounce(grid, lights, &solid),
        )?;
    }
    println!(
        "  {} KiB em {:.1}s",
        len.div_ceil(1024),
        start.elapsed().as_secs_f32()
    );
    Ok(())
}
fn save_volume(destination: &Path, id: &str, fmt: &str, bytes: &[u8]) -> io::Result<u64> {
    let path = destination.join(format!("{id}.{fmt}.gz"));
    let pending = destination.join(format!("{id}.{fmt}.gz.tmp"));
    let mut writer = GzEncoder::new(File::create(&pending)?, Compression::best());
    writer.write_all(bytes)?;
    let len = writer.finish()?.metadata()?.len();
    fs::rename(pending, path)?;
    Ok(len)
}

fn main() -> io::Result<()> {
    let args: Vec<_> = env::args().skip(1).collect();
    let maps: Vec<_> = data().arenas().collect();
    for id in &args {
        if !maps.iter().any(|map| &map.id == id) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("Mapa desconhecido: {id}"),
            ));
        }
    }
    let destination = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/ambient");
    fs::create_dir_all(&destination)?;
    for map in maps {
        if args.is_empty() || args.contains(&map.id) {
            bake(map, &destination)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expanded_arena_grid_has_separate_horizontal_strides_and_unchanged_cell_size() {
        let grid = Grid::new("arena-vila");
        assert_eq!(grid.origin, Vec3::new(-50., 0., -28.));
        assert_eq!(grid.extent(), Vec3::new(100., 12., 56.));
        assert_eq!(grid.index(399, 47, 223), grid.voxels() - 1);
        assert_eq!(grid.index(0, 0, 1), 400);
        assert_eq!(grid.index(0, 1, 0), 400 * 224);
        assert_eq!(ray_steps(grid, Vec3::X)[0].0, 1);
        assert_eq!(ray_steps(grid, Vec3::Z)[0].0, grid.px as isize);
        assert_eq!(ray_steps(grid, Vec3::Y)[0].0, (grid.px * grid.pz) as isize);
        for id in ["vila", "defesa-vila"] {
            let solo = Grid::new(id);
            assert_eq!(solo.origin, Vec3::new(-36., 0., -28.));
            assert_eq!(solo.extent(), Vec3::new(72., 12., 56.));
        }
    }

    #[test]
    fn expanded_arena_directional_shadow_reaches_cover_past_the_original_edge() {
        let grid = Grid::new("arena-vila");
        let a = Vec3::new(38., 3., -2.);
        let b = Vec3::new(42., 3., -2.);
        let c = Vec3::new(42., 3., 2.);
        let d = Vec3::new(38., 3., 2.);
        let dir = Vec3::new(0.08, 1., 0.06).normalize();
        let shadow = ShadowMap::new(grid, dir, &[[a, b, c], [a, c, d]]);
        let depth = |p| {
            let p = shadow.project(p);
            let i = p.y.round() as usize * shadow.width + p.x.round() as usize;
            shadow.depth[i] - p.z
        };
        assert!(depth(Vec3::new(40., 1., 0.)) > 1.);
        assert!(depth(Vec3::new(35., 1., 0.)) < 0.);
    }
}
