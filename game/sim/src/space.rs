use crate::{Map, Obstacle};
use glam::Vec3;
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};

pub fn point(v: [f32; 2]) -> Vec3 {
    Vec3::new(v[0], 0., v[1])
}
pub fn flat(v: Vec3) -> Vec3 {
    Vec3::new(v.x, 0., v.z)
}
pub fn dist(a: Vec3, b: Vec3) -> f32 {
    flat(b - a).length()
}
pub fn direction(yaw: f32, pitch: f32) -> Vec3 {
    Vec3::new(
        yaw.sin() * pitch.cos(),
        pitch.sin(),
        -yaw.cos() * pitch.cos(),
    )
}
// Compare against the same rounded endpoints that resolve a collision.
// Subtracting a distant wall centre from a clamped position can otherwise
// put the player a few micrometres inside it on the perpendicular axis.
fn inside_axis(p: f32, centre: f32, reach: f32) -> bool {
    p > centre - reach && p < centre + reach
}

pub(crate) fn overlaps_horizontal(o: &Obstacle, p: Vec3, r: f32) -> bool {
    inside_axis(p.x, o.x, o.w * 0.5 + r) && inside_axis(p.z, o.z, o.d * 0.5 + r)
}
pub fn can_stand(boxes: &[Obstacle], p: Vec3, r: f32) -> bool {
    can_stand_height(boxes, p, r, 1.8)
}
pub(crate) fn body_overlaps(o: &Obstacle, p: Vec3, r: f32, height: f32) -> bool {
    o.h > p.y + 0.001 && o.base < p.y + height - 0.001 && overlaps_horizontal(o, p, r)
}
const STEP_HEIGHT: f32 = 0.262;
const WALK_SAMPLE: f32 = 0.16;
const DEFAULT_HALF: [f32; 2] = [24., 24.];

fn clamp_to_bounds(mut p: Vec3, half: [f32; 2], r: f32) -> Vec3 {
    let x = (half[0] - r).max(0.);
    let z = (half[1] - r).max(0.);
    p.x = p.x.clamp(-x, x);
    p.z = p.z.clamp(-z, z);
    p
}

pub fn can_stand_height(boxes: &[Obstacle], p: Vec3, r: f32, height: f32) -> bool {
    can_stand_in(boxes, DEFAULT_HALF, p, r, height)
}
fn can_stand_in(boxes: &[Obstacle], half: [f32; 2], p: Vec3, r: f32, height: f32) -> bool {
    p.x.abs() <= half[0] - r
        && p.z.abs() <= half[1] - r
        && !boxes.iter().any(|o| body_overlaps(o, p, r, height))
}

impl Map {
    // Mantém a mesma margem de descarte fora de cada lado, inclusive nas alas maiores.
    pub(crate) fn inside_projectile_bounds(&self, p: Vec3) -> bool {
        p.x.abs() < self.half[0] + 7. && p.z.abs() < self.half[1] + 7.
    }

    pub fn can_stand(&self, p: Vec3, radius: f32) -> bool {
        self.can_stand_height(p, radius, 1.8)
    }

    pub fn can_stand_height(&self, p: Vec3, radius: f32, height: f32) -> bool {
        can_stand_in(&self.obstacles, self.half, p, radius, height)
    }

    pub(crate) fn move_player(&self, p: &mut Vec3, movement: Vec3, enemy_base: usize) {
        self.move_body(p, movement, crate::PLAYER_RADIUS, p.y);
        if let Some(rooms) = &self.bases {
            rooms[enemy_base].repel(p, crate::PLAYER_RADIUS);
        }
    }

    /// The highest authored walkable surface under the body's footprint.
    /// Other obstacles can still be jumped onto, but never trigger auto-climb.
    pub fn terrain_height(&self, p: Vec3, radius: f32) -> f32 {
        terrain_height(
            self.walkable.iter().filter_map(|&i| self.obstacles.get(i)),
            p,
            radius,
        )
    }

    pub fn ground_position(&self, p: Vec3, radius: f32) -> Vec3 {
        p.with_y(self.terrain_height(p, radius))
    }

    /// Contact below the feet. An intersecting wall cannot raise a falling
    /// actor; only the step solver may explicitly lift it onto the riser.
    pub fn support_below(&self, p: Vec3, radius: f32, previous_y: f32) -> f32 {
        floor_height_from(&self.obstacles, p, radius, previous_y)
    }

    pub fn move_player_step(
        &self,
        p: &mut Vec3,
        movement: Vec3,
        enemy_base: usize,
        grounded: bool,
    ) {
        if grounded && !self.walkable.is_empty() {
            self.move_ground_body(p, movement, crate::PLAYER_RADIUS, 1.8);
            if let Some(rooms) = &self.bases {
                rooms[enemy_base].repel(p, crate::PLAYER_RADIUS);
            }
        } else {
            self.move_player(p, movement, enemy_base);
        }
    }

    /// Same axis-separated horizontal collision as the legacy mover, with
    /// an optional step only onto the annotated terrain and room overhead.
    pub(crate) fn move_ground_body(&self, p: &mut Vec3, movement: Vec3, radius: f32, height: f32) {
        if self.walkable.is_empty() {
            self.move_body_height(p, movement, radius, p.y, height);
            return;
        }
        let steps = (movement.x.abs().max(movement.z.abs()) / WALK_SAMPLE)
            .ceil()
            .max(1.) as u32;
        let step = movement / steps as f32;
        for _ in 0..steps {
            for delta in [Vec3::X * step.x, Vec3::Z * step.z] {
                if delta == Vec3::ZERO {
                    continue;
                }
                let grounded = p.y <= self.support_below(*p, radius, p.y) + 0.003;
                let target = clamp_to_bounds(*p + delta, self.half, radius);
                let raised = self.ground_position(target, radius);
                let dy = raised.y - p.y;
                if grounded
                    && dy > 0.001
                    && dy <= STEP_HEIGHT
                    && self.can_stand_height(raised, radius, height)
                    && clear_path_body(
                        &self.obstacles,
                        p.with_y(raised.y),
                        raised,
                        (radius - 0.001).max(0.),
                        raised.y,
                        height,
                    )
                {
                    *p = raised;
                } else {
                    self.move_body_height(p, delta, radius, p.y, height);
                    if grounded {
                        let floor = self.support_below(*p, radius, p.y);
                        if p.y - floor <= STEP_HEIGHT {
                            p.y = floor;
                        }
                    }
                }
            }
        }
    }

    /// Is a straight walk possible along the terrain? Check both the rising
    /// treads and descending edge, using the same step envelope as movement.
    pub fn walk_segment(&self, a: Vec3, b: Vec3, radius: f32, height: f32) -> bool {
        if self.walkable.is_empty() {
            return clear_path_body(&self.obstacles, a, b, radius, a.y, height);
        }
        walk_segment_in(
            &self.obstacles,
            self.walkable.iter().filter_map(|&i| self.obstacles.get(i)),
            self.half,
            a,
            b,
            radius,
            height,
        )
    }

    pub fn move_body(&self, p: &mut Vec3, movement: Vec3, radius: f32, y: f32) {
        self.move_body_height(p, movement, radius, y, 1.8)
    }

    pub fn move_body_height(&self, p: &mut Vec3, movement: Vec3, radius: f32, y: f32, height: f32) {
        move_body_in(&self.obstacles, self.half, p, movement, radius, y, height);
    }
}
fn terrain_height<'a>(surfaces: impl Iterator<Item = &'a Obstacle>, p: Vec3, radius: f32) -> f32 {
    surfaces
        .filter(|o| o.base <= 0. && overlaps_horizontal(o, p, radius))
        .map(|o| o.h)
        .fold(0., f32::max)
}

fn walk_segment_in<'a>(
    boxes: &[Obstacle],
    terrain: impl Iterator<Item = &'a Obstacle>,
    half: [f32; 2],
    a: Vec3,
    b: Vec3,
    radius: f32,
    height: f32,
) -> bool {
    let ground = a.y <= 0.003 && b.y <= 0.003;
    if ground && clear_path_body(boxes, a, b, radius, 0., height) {
        return true;
    }
    // Reject distant obstacles once per link. The samples then inspect
    // just the stair run and any cover touching its swept footprint.
    let near = |o: &Obstacle| {
        o.x + o.w * 0.5 + radius >= a.x.min(b.x)
            && o.x - o.w * 0.5 - radius <= a.x.max(b.x)
            && o.z + o.d * 0.5 + radius >= a.z.min(b.z)
            && o.z - o.d * 0.5 - radius <= a.z.max(b.z)
    };
    let surfaces: Vec<&Obstacle> = terrain.filter(|o| o.base <= 0. && near(o)).collect();
    // A blocked street can only become passable if there is a step to climb.
    if ground && surfaces.is_empty() {
        return false;
    }
    let colliders: Vec<Obstacle> = boxes.iter().filter(|o| near(o)).copied().collect();
    let height_at = |p| terrain_height(surfaces.iter().copied(), p, radius);
    let steps = (dist(a, b) / WALK_SAMPLE).ceil().max(1.) as u32;
    let mut previous = a;
    for i in 1..=steps {
        let p = a.lerp(b, i as f32 / steps as f32);
        let next = p.with_y(height_at(p));
        if (next.y - previous.y).abs() > STEP_HEIGHT
            || !can_stand_in(&colliders, half, next, radius, height)
            || !clear_path_body(
                &colliders,
                previous,
                next,
                (radius - 0.001).max(0.),
                previous.y.max(next.y),
                height,
            )
        {
            return false;
        }
        previous = next;
    }
    (previous.y - b.y).abs() < 0.005
}

pub fn floor_height(boxes: &[Obstacle], p: Vec3, r: f32) -> f32 {
    floor_height_from(boxes, p, r, p.y)
}
pub fn floor_height_from(boxes: &[Obstacle], p: Vec3, r: f32, previous_y: f32) -> f32 {
    boxes
        .iter()
        .filter(|o| o.h <= previous_y + 0.003 && overlaps_horizontal(o, p, r))
        .map(|o| o.h)
        .fold(0., f32::max)
}
pub fn ceiling_height(boxes: &[Obstacle], p: Vec3, r: f32, height: f32, previous_y: f32) -> f32 {
    boxes
        .iter()
        .filter(|o| {
            o.base > 0. && previous_y + height <= o.base + 0.002 && overlaps_horizontal(o, p, r)
        })
        .map(|o| o.base - height)
        .fold(f32::INFINITY, f32::min)
}
pub fn move_body(boxes: &[Obstacle], p: &mut Vec3, movement: Vec3, r: f32, y: f32) {
    move_body_height(boxes, p, movement, r, y, 1.8)
}
pub fn move_body_height(
    boxes: &[Obstacle],
    p: &mut Vec3,
    movement: Vec3,
    r: f32,
    y: f32,
    height: f32,
) {
    move_body_in(boxes, DEFAULT_HALF, p, movement, r, y, height);
}
fn move_body_in(
    boxes: &[Obstacle],
    half: [f32; 2],
    p: &mut Vec3,
    movement: Vec3,
    r: f32,
    y: f32,
    height: f32,
) {
    let x_bound = (half[0] - r).max(0.);
    let z_bound = (half[1] - r).max(0.);
    let steps = (movement.x.abs().max(movement.z.abs()) / 0.33)
        .ceil()
        .max(1.) as u32;
    let step = movement / steps as f32;
    for _ in 0..steps {
        let mut x = (p.x + step.x).clamp(-x_bound, x_bound);
        for o in boxes {
            if o.h <= y + 0.001
                || o.base >= y + height - 0.001
                || !inside_axis(p.z, o.z, o.d * 0.5 + r)
            {
                continue;
            }
            let w = o.w * 0.5 + r;
            if inside_axis(x, o.x, w) {
                x = o.x + if p.x < o.x { -w } else { w }
            }
        }
        p.x = x.clamp(-x_bound, x_bound);
        let mut z = (p.z + step.z).clamp(-z_bound, z_bound);
        for o in boxes {
            if o.h <= y + 0.001
                || o.base >= y + height - 0.001
                || !inside_axis(p.x, o.x, o.w * 0.5 + r)
            {
                continue;
            }
            let d = o.d * 0.5 + r;
            if inside_axis(z, o.z, d) {
                z = o.z + if p.z < o.z { -d } else { d }
            }
        }
        p.z = z.clamp(-z_bound, z_bound);
    }
}
fn slab(p: Vec3, dir: Vec3, o: &Obstacle, extra: f32, mut far: f32) -> f32 {
    let mut near: f32 = 0.;
    for (center, half, pos, dir) in [
        (o.x, o.w * 0.5 + extra, p.x, dir.x),
        (o.z, o.d * 0.5 + extra, p.z, dir.z),
    ] {
        if dir.abs() < 1e-8 {
            if (pos - center).abs() > half {
                return f32::INFINITY;
            }
        } else {
            let a = (center - half - pos) / dir;
            let b = (center + half - pos) / dir;
            near = near.max(a.min(b));
            far = far.min(a.max(b));
        }
    }
    if near <= far {
        near
    } else {
        f32::INFINITY
    }
}
pub fn clear_path(boxes: &[Obstacle], a: Vec3, b: Vec3, r: f32, y: f32) -> bool {
    !boxes
        .iter()
        .any(|o| o.h > y && o.base <= y && slab(a, b - a, o, r, 1.).is_finite())
}
pub fn clear_path_body(boxes: &[Obstacle], a: Vec3, b: Vec3, r: f32, y: f32, height: f32) -> bool {
    // Reject boxes outside the segment's swept bounds before the exact slab
    // test. Keep tangencies (including roundoff at long distances) for slab.
    let dir = b - a;
    let min = a.min(b) - Vec3::splat(r + 0.0001);
    let max = a.max(b) + Vec3::splat(r + 0.0001);
    !boxes.iter().any(|o| {
        o.h > y + 0.001
            && o.base < y + height - 0.001
            && o.x + o.w * 0.5 >= min.x
            && o.x - o.w * 0.5 <= max.x
            && o.z + o.d * 0.5 >= min.z
            && o.z - o.d * 0.5 <= max.z
            && slab(a, dir, o, r, 1.).is_finite()
    })
}
pub fn wall_distance(boxes: &[Obstacle], p: Vec3, dir: Vec3, limit: f32, extra: f32) -> f32 {
    trace(boxes, p, dir, limit, extra, 0.)
}

// Visibility only needs one blocker before the destination, while a shot
// needs the nearest contact. Both queries use the same exact narrow phase.
fn trace(boxes: &[Obstacle], p: Vec3, dir: Vec3, limit: f32, extra: f32, stop_below: f32) -> f32 {
    let mut nearest = limit;
    let ray = crate::cover::Ray::new(p, dir, extra);
    let mut previous = 0;
    if dir.y < 0. {
        nearest = nearest.min((extra - p.y) / dir.y)
    }
    let end = p + dir * nearest;
    let padding = Vec3::splat(extra + 0.0001);
    let min = p.min(end) - padding;
    let max = p.max(end) + padding;
    for o in boxes {
        if o.shape != 0 {
            // Vehicles can have separate chassis and cabin walk colliders.
            if o.shape != previous {
                nearest = ray.hit(o.shape, nearest);
                if nearest < stop_below {
                    break;
                }
                previous = o.shape;
            }
            continue;
        }
        // The walking footprint of a detailed prop may be smaller than its
        // visible mesh. Only reject ordinary boxes by their footprint.
        if o.x + o.w * 0.5 < min.x
            || o.x - o.w * 0.5 > max.x
            || o.z + o.d * 0.5 < min.z
            || o.z - o.d * 0.5 > max.z
        {
            continue;
        }
        let low = o.base - extra;
        let high = o.h + extra;
        let (start, end) = if dir.y.abs() < 1e-8 {
            if p.y < low || p.y > high {
                continue;
            }
            (0., nearest)
        } else {
            let a = (low - p.y) / dir.y;
            let b = (high - p.y) / dir.y;
            (a.min(b).max(0.), b.max(a).min(nearest))
        };
        if start > end {
            continue;
        }
        nearest = nearest.min(start + slab(p + dir * start, dir, o, extra, end - start));
        if nearest < stop_below {
            break;
        }
    }
    nearest.max(0.)
}
/// A ray segment with both endpoint elevations included.
pub fn visible_segment(boxes: &[Obstacle], a: Vec3, b: Vec3, extra: f32) -> bool {
    let d = b - a;
    let len = d.length();
    let threshold = len - 0.001;
    len < 0.0001 || trace(boxes, a, d / len, len, extra, threshold) >= threshold
}
pub fn body_distance(p: Vec3, dir: Vec3, target: Vec3, r: f32, height: f32, limit: f32) -> f32 {
    let delta = flat(p - target);
    let f = flat(dir);
    let a = f.length_squared();
    let b = delta.dot(f);
    let c = delta.length_squared() - r * r;
    let disc = b * b - a * c;
    if disc < 0. {
        return f32::INFINITY;
    }
    let mut low: f32 = 0.;
    let mut high = limit;
    if a < 1e-9 {
        if c > 0. {
            return f32::INFINITY;
        }
    } else {
        low = low.max((-b - disc.sqrt()) / a);
        high = high.min((-b + disc.sqrt()) / a);
    }
    if dir.y.abs() < 1e-8 {
        if p.y < target.y || p.y > target.y + height {
            return f32::INFINITY;
        }
    } else {
        let u = (target.y - p.y) / dir.y;
        let v = (target.y + height - p.y) / dir.y;
        low = low.max(u.min(v));
        high = high.min(u.max(v));
    }
    if low <= high {
        low
    } else {
        f32::INFINITY
    }
}
// Stopping short of the corner by more than its clearance makes the
// planner keep selecting a waypoint the mover considers already reached.
const CORNER_MARGIN: f32 = 0.08;
pub(crate) const WAYPOINT_REACH: f32 = CORNER_MARGIN * 0.35;

// Allow floating-point tangency, but never plan a corridor noticeably
// narrower than the body that must actually traverse it.
pub(crate) fn path_radius(radius: f32) -> f32 {
    (radius - 0.0001).max(0.1)
}

// Use one navigation plane at the bottom of the bob, never a separate
// cached graph for every animated wing beat.
pub(crate) const FLIGHT_CENTER: f32 = 1.6;
pub(crate) const FLIGHT_BOB: f32 = 0.25;
pub(crate) const FLIGHT_FLOOR: f32 = FLIGHT_CENTER - FLIGHT_BOB;
type Graph = Vec<(Vec3, Vec<(usize, f32)>)>;

struct CachedGraph {
    static_graph: Graph,
    overlay: Option<Graph>,
}

fn same_boxes(a: &[Obstacle], b: &[Obstacle]) -> bool {
    a.len() == b.len()
        && a.iter().zip(b).all(|(a, b)| {
            a.x == b.x && a.z == b.z && a.w == b.w && a.d == b.d && a.h == b.h && a.base == b.base
        })
}

fn add_corners(
    nodes: &mut Graph,
    candidates: &[Obstacle],
    boxes: &[Obstacle],
    half: [f32; 2],
    radius: f32,
    height: f32,
    y: f32,
) {
    for o in candidates {
        if o.h <= y + 0.001 || o.base >= y + height - 0.001 {
            continue;
        }
        for i in [-1., 1.] {
            for j in [-1., 1.] {
                let p = Vec3::new(
                    o.x + i * (o.w * 0.5 + radius + CORNER_MARGIN),
                    y,
                    o.z + j * (o.d * 0.5 + radius + CORNER_MARGIN),
                );
                if can_stand_in(boxes, half, p, radius, height) {
                    nodes.push((p, Vec::new()))
                }
            }
        }
    }
}

fn connect_nodes(nodes: &mut Graph, first: usize, boxes: &[Obstacle], r: f32, height: f32) {
    for i in first..nodes.len() {
        for j in 0..i {
            let (a, b) = (nodes[i].0, nodes[j].0);
            if clear_path_body(boxes, a, b, r, a.y, height) {
                let d = dist(a, b);
                nodes[i].1.push((j, d));
                nodes[j].1.push((i, d));
            }
        }
    }
}

fn build_overlay(
    static_graph: &Graph,
    boxes: &[Obstacle],
    dynamic: &[Obstacle],
    half: [f32; 2],
    radius: f32,
    r: f32,
    height: f32,
    y: f32,
) -> Graph {
    let mut nodes = Graph::with_capacity(static_graph.len() + 4 * dynamic.len());
    // Keep only static corners which fit with the current defenses.
    let index = static_graph
        .iter()
        .map(|(p, links)| {
            if can_stand_in(dynamic, half, *p, radius, height) {
                let i = nodes.len();
                nodes.push((*p, Vec::with_capacity(links.len())));
                Some(i)
            } else {
                None
            }
        })
        .collect::<Vec<_>>();
    // Static edges have already been tested against the map. The temporary
    // geometry can only close these links, so test each edge against it once.
    for (old, (_, links)) in static_graph.iter().enumerate() {
        let Some(i) = index[old] else { continue };
        for &(neighbor, cost) in links {
            if neighbor >= old {
                continue;
            }
            let Some(j) = index[neighbor] else { continue };
            if clear_path_body(dynamic, nodes[i].0, nodes[j].0, r, y, height) {
                nodes[i].1.push((j, cost));
                nodes[j].1.push((i, cost));
            }
        }
    }
    // The corners of new obstacles can open useful detours; only their links
    // need to be checked against the entire map.
    let first = nodes.len();
    add_corners(&mut nodes, dynamic, boxes, half, radius, height, y);
    connect_nodes(&mut nodes, first, boxes, r, height);
    nodes
}

fn link_walk(
    nodes: &mut Graph,
    i: usize,
    j: usize,
    boxes: &[Obstacle],
    terrain: &[Obstacle],
    half: [f32; 2],
    radius: f32,
    height: f32,
) {
    let a = nodes[i].0;
    let b = nodes[j].0;
    if i != j && walk_segment_in(boxes, terrain.iter(), half, a, b, radius, height) {
        let cost = a.distance(b);
        nodes[i].1.push((j, cost));
        nodes[j].1.push((i, cost));
    }
}

fn local_walk(terrain: &[Obstacle], a: Vec3, b: Vec3, radius: f32) -> bool {
    dist(a, b) < 2.0
        || (a.y > 0.003
            && b.y > 0.003
            && terrain
                .iter()
                .any(|o| overlaps_horizontal(o, a, radius) && overlaps_horizontal(o, b, radius)))
}

/// Add the high-side corners of obstacles on a deck. Their links stay local;
/// the lower streets continue to use the inexpensive planar graph.
fn add_high_corners(
    nodes: &mut Graph,
    candidates: &[Obstacle],
    boxes: &[Obstacle],
    terrain: &[Obstacle],
    half: [f32; 2],
    radius: f32,
    height: f32,
) {
    for o in candidates {
        if o.base <= 0.003 {
            continue;
        }
        for i in [-1., 1.] {
            for j in [-1., 1.] {
                let p = Vec3::new(
                    o.x + i * (o.w * 0.5 + radius + CORNER_MARGIN),
                    0.,
                    o.z + j * (o.d * 0.5 + radius + CORNER_MARGIN),
                );
                let p = p.with_y(terrain_height(terrain.iter(), p, radius));
                if p.y > 0.003
                    && o.h > p.y + 0.001
                    && o.base < p.y + height - 0.001
                    && can_stand_in(boxes, half, p, radius, height)
                {
                    let index = nodes.len();
                    nodes.push((p, Vec::new()));
                    for other in 0..index {
                        if nodes[other].0.y > 0.003
                            && local_walk(terrain, p, nodes[other].0, radius)
                        {
                            link_walk(nodes, index, other, boxes, terrain, half, radius, height);
                        }
                    }
                }
            }
        }
    }
}

/// Attach local stair edges to the existing static street graph once per
/// body size. A street portal connects through the same visibility links as
/// the corners of walls; it does not require its own route query.
fn attach_terrain(
    nodes: &mut Graph,
    boxes: &[Obstacle],
    terrain: &[Obstacle],
    half: [f32; 2],
    radius: f32,
    height: f32,
) {
    let r = path_radius(radius);
    let lower_count = nodes.len();
    let mut entries = Vec::new();
    let mut centers = vec![None; terrain.len()];
    let ground_position = |p: Vec3| p.with_y(terrain_height(terrain.iter(), p, radius));
    for (i, o) in terrain.iter().enumerate() {
        let p = ground_position(Vec3::new(o.x, 0., o.z));
        if can_stand_in(boxes, half, p, radius, height) {
            centers[i] = Some(nodes.len());
            nodes.push((p, Vec::new()));
        }
    }
    for (i, o) in terrain.iter().enumerate() {
        let Some(center) = centers[i] else { continue };
        for (j, n) in terrain.iter().enumerate().take(i) {
            let Some(neighbor) = centers[j] else { continue };
            let x_gap = (o.x - n.x).abs() - (o.w + n.w) * 0.5;
            let z_gap = (o.z - n.z).abs() - (o.d + n.d) * 0.5;
            if x_gap <= 0.08 && z_gap <= 0.08 && (o.h - n.h).abs() <= STEP_HEIGHT {
                // A shared landing also connects an offset stair to a broad deck.
                let x = ((o.x - o.w * 0.5).max(n.x - n.w * 0.5)
                    + (o.x + o.w * 0.5).min(n.x + n.w * 0.5))
                    * 0.5;
                let z = ((o.z - o.d * 0.5).max(n.z - n.d * 0.5)
                    + (o.z + o.d * 0.5).min(n.z + n.d * 0.5))
                    * 0.5;
                let p = ground_position(Vec3::new(x, 0., z));
                if can_stand_in(boxes, half, p, radius, height) {
                    let landing = nodes.len();
                    nodes.push((p, Vec::new()));
                    link_walk(nodes, landing, center, boxes, terrain, half, radius, height);
                    link_walk(
                        nodes, landing, neighbor, boxes, terrain, half, radius, height,
                    );
                }
                link_walk(
                    nodes, center, neighbor, boxes, terrain, half, radius, height,
                );
            }
        }
        if o.h <= STEP_HEIGHT {
            for side in [Vec3::X, -Vec3::X, Vec3::Z, -Vec3::Z] {
                let edge = Vec3::new(o.x, 0., o.z)
                    + side
                        * (if side.x != 0. { o.w * 0.5 } else { o.d * 0.5 }
                            + radius
                            + CORNER_MARGIN);
                if ground_position(edge).y <= 0.003
                    && can_stand_in(boxes, half, edge, radius, height)
                {
                    let entry = nodes.len();
                    nodes.push((edge, Vec::new()));
                    link_walk(nodes, entry, center, boxes, terrain, half, radius, height);
                    if !nodes[entry].1.is_empty() {
                        // Connect this portal to street corners and earlier portals.
                        for neighbor in (0..lower_count).chain(entries.iter().copied()) {
                            let p = nodes[neighbor].0;
                            if clear_path_body(boxes, edge, p, r, 0., height) {
                                let cost = dist(edge, p);
                                nodes[entry].1.push((neighbor, cost));
                                nodes[neighbor].1.push((entry, cost));
                            }
                        }
                        entries.push(entry);
                    } else {
                        nodes.pop();
                    }
                }
            }
        }
    }
    add_high_corners(nodes, boxes, boxes, terrain, half, radius, height);
}

fn build_walk_overlay(
    static_graph: &Graph,
    boxes: &[Obstacle],
    dynamic: &[Obstacle],
    terrain: &[Obstacle],
    half: [f32; 2],
    radius: f32,
    height: f32,
) -> Graph {
    let r = path_radius(radius);
    let mut nodes = Graph::with_capacity(static_graph.len() + 4 * dynamic.len());
    let index: Vec<_> = static_graph
        .iter()
        .map(|(p, links)| {
            if can_stand_in(dynamic, half, *p, radius, height) {
                let i = nodes.len();
                nodes.push((*p, Vec::with_capacity(links.len())));
                Some(i)
            } else {
                None
            }
        })
        .collect();
    for (old, (_, links)) in static_graph.iter().enumerate() {
        let Some(i) = index[old] else { continue };
        for &(neighbor, cost) in links {
            if neighbor >= old {
                continue;
            }
            let Some(j) = index[neighbor] else { continue };
            let a = nodes[i].0;
            let b = nodes[j].0;
            let clear = if a.y <= 0.003 && b.y <= 0.003 {
                clear_path_body(dynamic, a, b, r, 0., height)
            } else {
                // The static step geometry is already validated. Only moving
                // obstacles intersecting this link need another height sample.
                !dynamic
                    .iter()
                    .any(|o| slab(a, b - a, o, radius, 1.).is_finite())
                    || walk_segment_in(dynamic, terrain.iter(), half, a, b, radius, height)
            };
            if clear {
                nodes[i].1.push((j, cost));
                nodes[j].1.push((i, cost));
            }
        }
    }
    let first = nodes.len();
    add_corners(&mut nodes, dynamic, boxes, half, radius, height, 0.);
    for i in first..nodes.len() {
        for j in 0..i {
            if nodes[j].0.y > 0.003 {
                continue;
            }
            let a = nodes[i].0;
            let b = nodes[j].0;
            if clear_path_body(boxes, a, b, r, 0., height) {
                let cost = dist(a, b);
                nodes[i].1.push((j, cost));
                nodes[j].1.push((i, cost));
            }
        }
    }
    add_high_corners(&mut nodes, dynamic, boxes, terrain, half, radius, height);
    nodes
}

pub struct Navigation {
    half: [f32; 2],
    graphs: HashMap<(u32, u32, u32), CachedGraph>,
    walk_graphs: HashMap<(u32, u32), CachedGraph>,
    terrain_boxes: Vec<Obstacle>,
    static_boxes: Vec<Obstacle>,
    dynamic_boxes: Vec<Obstacle>,
    dynamic_count: usize,
}
impl Default for Navigation {
    fn default() -> Self {
        Self::with_bounds(DEFAULT_HALF)
    }
}
impl Navigation {
    pub fn with_bounds(half: [f32; 2]) -> Self {
        Self {
            half,
            graphs: HashMap::new(),
            walk_graphs: HashMap::new(),
            terrain_boxes: Vec::new(),
            static_boxes: Vec::new(),
            dynamic_boxes: Vec::new(),
            dynamic_count: 0,
        }
    }

    /// Mark the last n obstacles (cart, temporary defences) as movable.
    /// A geometry change with an unchanged count is detected by route_at.
    pub fn set_dynamic_count(&mut self, n: usize) {
        if self.dynamic_count == n {
            return;
        }
        self.dynamic_count = n;
        self.invalidate_overlay();
    }

    fn invalidate_overlay(&mut self) {
        for graph in self
            .graphs
            .values_mut()
            .chain(self.walk_graphs.values_mut())
        {
            graph.overlay = None;
        }
    }

    fn refresh_geometry(&mut self, static_boxes: &[Obstacle], dynamic_boxes: &[Obstacle]) {
        if !same_boxes(&self.static_boxes, static_boxes) {
            self.static_boxes = static_boxes.to_vec();
            self.graphs.clear();
            self.walk_graphs.clear();
        }
        // Compare geometry as well as length: a replacement defense may
        // leave the number of temporary boxes unchanged.
        if !same_boxes(&self.dynamic_boxes, dynamic_boxes) {
            self.dynamic_boxes.clear();
            self.dynamic_boxes.extend_from_slice(dynamic_boxes);
            self.invalidate_overlay();
        }
    }

    fn static_graph(
        &mut self,
        static_boxes: &[Obstacle],
        radius: f32,
        height: f32,
        y: f32,
    ) -> &mut CachedGraph {
        let half = self.half;
        let r = path_radius(radius);
        self.graphs
            .entry((radius.to_bits(), height.to_bits(), y.to_bits()))
            .or_insert_with(|| {
                let mut nodes = Graph::new();
                add_corners(
                    &mut nodes,
                    static_boxes,
                    static_boxes,
                    half,
                    radius,
                    height,
                    y,
                );
                connect_nodes(&mut nodes, 0, static_boxes, r, height);
                CachedGraph {
                    static_graph: nodes,
                    overlay: None,
                }
            })
    }

    fn street_graph(&mut self, boxes: &[Obstacle], radius: f32, height: f32, y: f32) -> &Graph {
        let half = self.half;
        let r = path_radius(radius);
        let (static_boxes, dynamic_boxes) =
            boxes.split_at(boxes.len().saturating_sub(self.dynamic_count));
        self.refresh_geometry(static_boxes, dynamic_boxes);
        let graph = self.static_graph(static_boxes, radius, height, y);
        if dynamic_boxes.is_empty() {
            &graph.static_graph
        } else {
            graph.overlay.get_or_insert_with(|| {
                build_overlay(
                    &graph.static_graph,
                    boxes,
                    dynamic_boxes,
                    half,
                    radius,
                    r,
                    height,
                    y,
                )
            })
        }
    }

    fn walking_graph(
        &mut self,
        map: &Map,
        boxes: &[Obstacle],
        radius: f32,
        height: f32,
    ) -> (&Graph, &[Obstacle]) {
        let half = self.half;
        let (static_boxes, dynamic_boxes) =
            boxes.split_at(boxes.len().saturating_sub(self.dynamic_count));
        self.refresh_geometry(static_boxes, dynamic_boxes);
        let terrain: Vec<Obstacle> = map
            .walkable
            .iter()
            .filter_map(|&i| map.obstacles.get(i))
            .copied()
            .collect();
        if !same_boxes(&self.terrain_boxes, &terrain) {
            self.terrain_boxes = terrain;
            self.walk_graphs.clear();
        }
        let key = (radius.to_bits(), height.to_bits());
        if !self.walk_graphs.contains_key(&key) {
            let base_graph = self.static_graph(static_boxes, radius, height, 0.);
            let mut nodes = base_graph.static_graph.clone();
            attach_terrain(
                &mut nodes,
                static_boxes,
                &self.terrain_boxes,
                half,
                radius,
                height,
            );
            self.walk_graphs.insert(
                key,
                CachedGraph {
                    static_graph: nodes,
                    overlay: None,
                },
            );
        }
        let terrain = &self.terrain_boxes;
        let graph = self.walk_graphs.get_mut(&key).unwrap();
        let nodes = if dynamic_boxes.is_empty() {
            &graph.static_graph
        } else {
            graph.overlay.get_or_insert_with(|| {
                build_walk_overlay(
                    &graph.static_graph,
                    boxes,
                    dynamic_boxes,
                    terrain,
                    half,
                    radius,
                    height,
                )
            })
        };
        (nodes, terrain)
    }

    pub(crate) fn prepare(&mut self, map: &Map, boxes: &[Obstacle], radius: f32, height: f32) {
        if map.walkable.is_empty() {
            self.street_graph(boxes, radius, height, 0.);
        } else {
            self.walking_graph(map, boxes, radius, height);
        }
    }

    /// Walking routes share the cached planar street graph and its dynamic
    /// obstacle policy, adding only the local links of the authored terrain.
    pub fn walk_route(
        &mut self,
        map: &Map,
        start: Vec3,
        end: Vec3,
        radius: f32,
        height: f32,
    ) -> Vec<Vec3> {
        self.walk_route_in(map, &map.obstacles, start, end, radius, height)
    }

    // `boxes` may start with the virtual base footprints. Terrain metadata
    // still indexes the actual map, so no cloned Map or shifted index list.
    pub(crate) fn walk_route_in(
        &mut self,
        map: &Map,
        boxes: &[Obstacle],
        start: Vec3,
        end: Vec3,
        radius: f32,
        height: f32,
    ) -> Vec<Vec3> {
        if map.walkable.is_empty() {
            return self.route_height(boxes, start, end, radius, height);
        }
        let half = self.half;
        let start = clamp_to_bounds(start, half, radius);
        let end = map.ground_position(clamp_to_bounds(end, half, radius), radius);
        if walk_segment_in(
            boxes,
            map.walkable.iter().filter_map(|&i| map.obstacles.get(i)),
            half,
            start,
            end,
            radius,
            height,
        ) {
            return vec![end];
        }
        let r = path_radius(radius);
        let (nodes, terrain) = self.walking_graph(map, boxes, radius, height);
        let connected = |a: Vec3, b: Vec3| {
            if a.y <= 0.003 && b.y <= 0.003 {
                clear_path_body(boxes, a, b, r, 0., height)
            } else {
                local_walk(terrain, a, b, radius)
                    && walk_segment_in(boxes, terrain.iter(), half, a, b, radius, height)
            }
        };
        let mut path = find_route(nodes, start, end, connected, Vec3::distance);
        // A wide stair can link its centre to an exit outside the local
        // search radius. Replanning on that centre must advance to the exit
        // instead of asking the walker to reach the same point every tick.
        let reached = path
            .iter()
            .take_while(|&&p| dist(start, p) <= WAYPOINT_REACH)
            .count();
        if reached > 0
            && reached < path.len()
            && walk_segment_in(
                boxes,
                terrain.iter(),
                half,
                start,
                path[reached],
                radius,
                height,
            )
        {
            path.drain(..reached);
        }
        path
    }

    pub fn route(&mut self, boxes: &[Obstacle], start: Vec3, end: Vec3, radius: f32) -> Vec<Vec3> {
        self.route_height(boxes, start, end, radius, 1.8)
    }
    pub fn route_height(
        &mut self,
        boxes: &[Obstacle],
        start: Vec3,
        end: Vec3,
        radius: f32,
        height: f32,
    ) -> Vec<Vec3> {
        self.route_at(boxes, start, end, radius, height, 0.)
    }
    pub(crate) fn route_at(
        &mut self,
        boxes: &[Obstacle],
        start: Vec3,
        end: Vec3,
        radius: f32,
        height: f32,
        y: f32,
    ) -> Vec<Vec3> {
        let half = self.half;
        let start = clamp_to_bounds(start.with_y(y), half, radius);
        let end = clamp_to_bounds(end.with_y(y), half, radius);
        let r = path_radius(radius);
        let clear = |a, b| clear_path_body(boxes, a, b, r, y, height);
        if clear(start, end) {
            return vec![end];
        }
        let nodes = self.street_graph(boxes, radius, height, y);
        find_route(nodes, start, end, clear, dist)
    }
}

fn find_route(
    nodes: &Graph,
    start: Vec3,
    end: Vec3,
    clear: impl Fn(Vec3, Vec3) -> bool,
    metric: impl Fn(Vec3, Vec3) -> f32,
) -> Vec<Vec3> {
    let n = nodes.len();
    let mut costs = vec![f32::INFINITY; n];
    let mut prev = vec![None; n];
    let mut closed = vec![false; n];
    // The f-scores are finite and nonnegative, so their bit order is numeric.
    // Lower vertex indices still win ties, preserving replay determinism.
    let mut queue = BinaryHeap::new();
    for (i, (pos, _)) in nodes.iter().enumerate() {
        if clear(start, *pos) {
            costs[i] = metric(start, *pos);
            queue.push(Reverse(((costs[i] + metric(*pos, end)).to_bits(), i)));
        }
    }
    let mut best = None;
    let mut remaining = f32::INFINITY;
    let mut complete = false;
    while let Some(Reverse((_, next))) = queue.pop() {
        if closed[next] {
            continue;
        }
        closed[next] = true;
        let (current, links) = &nodes[next];
        if metric(*current, end) < remaining {
            remaining = metric(*current, end);
            best = Some(next);
        }
        if clear(*current, end) {
            best = Some(next);
            complete = true;
            break;
        }
        for &(neighbor, cost) in links {
            if costs[next] + cost < costs[neighbor] {
                costs[neighbor] = costs[next] + cost;
                prev[neighbor] = Some(next);
                let score = costs[neighbor] + metric(nodes[neighbor].0, end);
                queue.push(Reverse((score.to_bits(), neighbor)));
            }
        }
    }
    // If a target is pressed against a wall, approach as far as a body
    // of this size can actually fit, without routing through the wall.
    let mut path = if complete { vec![end] } else { Vec::new() };
    while let Some(i) = best {
        path.push(nodes[i].0);
        best = prev[i];
    }
    if path.is_empty() {
        path.push(start)
    }
    path.reverse();
    path
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wall(x: f32, z: f32, w: f32, d: f32) -> Obstacle {
        Obstacle {
            shape: 0,
            x,
            z,
            w,
            d,
            h: 3.,
            base: 0.,
        }
    }

    #[test]
    fn sight_can_stop_early_but_shots_find_the_nearest_surface() {
        let boxes = [wall(7., 0., 1., 2.), wall(3., 0., 1., 2.)];
        let eye = Vec3::new(0., 1., 1.25);
        // The centre line clears the two walls. The expanded ray is tangent.
        assert!(visible_segment(&boxes, eye, eye + Vec3::X * 10., 0.));
        assert!(!visible_segment(&boxes, eye, eye + Vec3::X * 10., 0.25));
        assert_eq!(wall_distance(&boxes, eye, Vec3::X, 10., 0.25), 2.25);
        assert_eq!(wall_distance(&boxes, eye, Vec3::X, 2., 0.25), 2.);
        let high = eye + Vec3::Y * 2.5;
        assert!(visible_segment(&boxes, high, high + Vec3::X * 10., 0.25));
    }

    #[test]
    fn sight_preserves_contact_tolerance_and_ground_hits() {
        let boxes = [wall(3., 0., 1., 2.)];
        let eye = Vec3::Y;
        assert!(visible_segment(&boxes, eye, eye, 0.));
        assert!(visible_segment(&boxes, eye, eye + Vec3::X * 2.5005, 0.));
        assert!(!visible_segment(&boxes, eye, eye + Vec3::X * 2.502, 0.));
        assert!(!visible_segment(&boxes, eye, -eye, 0.));
        assert_eq!(wall_distance(&boxes, eye, -Vec3::Y, 5., 0.25), 0.75);
    }

    fn assert_clear_route(boxes: &[Obstacle], start: Vec3, path: &[Vec3]) {
        assert!(!path.is_empty());
        let mut from = start;
        for &to in path {
            assert!(can_stand_height(boxes, to, 0.5, 1.9), "{to:?}");
            assert!(
                clear_path_body(boxes, from, to, 0.488, 0., 1.9),
                "{from:?} -> {to:?}"
            );
            from = to;
        }
    }

    fn terrace() -> Map {
        let mut map = crate::data().maps[0].clone();
        map.obstacles.clear();
        map.walkable.clear();
        for i in 0..4 {
            let mut step = wall(0.6 + i as f32 * 1.2, 0., 1.2, 3.4);
            step.h = (i + 1) as f32 * 0.25;
            map.walkable.push(map.obstacles.len());
            map.obstacles.push(step);
        }
        let mut deck = wall(6.8, 0., 4., 7.);
        deck.h = 1.25;
        map.walkable.push(map.obstacles.len());
        map.obstacles.push(deck);
        map
    }

    fn bank() -> Map {
        let mut map = terrace();
        for i in 0..4 {
            let mut step = wall(9.4 + i as f32 * 1.2, 0., 1.2, 3.4);
            step.h = (4 - i) as f32 * 0.25;
            map.walkable.push(map.obstacles.len());
            map.obstacles.push(step);
        }
        map
    }

    #[test]
    fn two_ramps_connect_streets_directly_without_building_a_graph() {
        let map = bank();
        let start = Vec3::new(-1.5, 0., 0.);
        let end = Vec3::new(15., 0., 0.);
        assert!(!clear_path_body(&map.obstacles, start, end, 0.55, 0., 1.95));
        let mut nav = Navigation::with_bounds(map.half);
        assert!(map.walk_segment(start, end, 0.55, 1.95));
        assert_eq!(nav.walk_route(&map, start, end, 0.55, 1.95), vec![end]);
        assert_eq!(nav.walk_route(&map, end, start, 0.55, 1.95), vec![start]);
        assert!(nav.walk_graphs.is_empty());

        // A virtual spawn footprint is still a barrier, even when the
        // real geometry would otherwise permit a direct traverse.
        let footprint = wall(6.8, 0., 2., 5.);
        let mut boxes = vec![footprint];
        boxes.extend_from_slice(&map.obstacles);
        let mut nav = Navigation::with_bounds(map.half);
        let path = nav.walk_route_in(&map, &boxes, start, end, 0.55, 1.95);
        assert!(path.len() > 1);
        assert_eq!(path.last(), Some(&end));
        let mut previous = start;
        for waypoint in path {
            assert!(clear_path_body(
                &[footprint],
                previous,
                waypoint,
                0.538,
                previous.y.min(waypoint.y),
                1.95
            ));
            previous = waypoint;
        }
    }

    #[test]
    fn elevated_graph_reuses_static_links_when_entrances_are_blocked() {
        let mut map = bank();
        let start = Vec3::new(6.8, 0., -5.);
        let deck = Vec3::new(6.8, 1.25, 0.);
        let mut nav = Navigation::with_bounds(map.half);
        let first = nav.walk_route(&map, start, deck, 0.55, 1.95);
        assert_eq!(first.last(), Some(&deck));
        let key = (0.55_f32.to_bits(), 1.95_f32.to_bits());
        let graph = &nav.walk_graphs[&key];
        let static_ptr = graph.static_graph.as_ptr();
        let static_len = graph.static_graph.len();
        let mut barrier = wall(0.6, 0., 0.3, 5.6);
        barrier.h = 3.;
        map.obstacles.push(barrier);
        nav.set_dynamic_count(1);
        for x in [0.6, 13.0, 0.6] {
            map.obstacles.last_mut().unwrap().x = x;
            let path = nav.walk_route(&map, start, deck, 0.55, 1.95);
            assert_eq!(path.last(), Some(&deck), "{path:?}");
            if x < deck.x {
                assert!(path.iter().any(|p| p.x > 8.8 && p.y > 0.003), "{path:?}");
            } else {
                assert!(path.iter().any(|p| p.x < 4.8 && p.y > 0.003), "{path:?}");
            }
            let graph = &nav.walk_graphs[&key];
            assert_eq!(graph.static_graph.as_ptr(), static_ptr);
            assert_eq!(graph.static_graph.len(), static_len);
            assert!(graph.overlay.is_some());
        }
        map.obstacles.pop();
        nav.set_dynamic_count(0);
        assert_eq!(nav.walk_route(&map, start, deck, 0.55, 1.95), first);
        assert_eq!(nav.walk_graphs[&key].static_graph.as_ptr(), static_ptr);
        assert!(nav.walk_graphs[&key].overlay.is_none());
    }

    #[test]
    fn annotated_steps_support_bodies_in_both_directions() {
        let mut map = terrace();
        let mut p = Vec3::new(-1.5, 0., 0.);
        for _ in 0..64 {
            map.move_ground_body(&mut p, Vec3::X * 0.13, 0.55, 1.95);
            assert!(map.can_stand_height(p, 0.55, 1.95));
        }
        assert!((p.y - 1.25).abs() < 0.003, "{p:?}");
        for _ in 0..64 {
            map.move_ground_body(&mut p, -Vec3::X * 0.13, 0.55, 1.95);
            assert!(map.can_stand_height(p, 0.55, 1.95));
        }
        assert_eq!(p.y, 0.);
        assert!((p.x + 1.5).abs() < 0.01, "{p:?}");
        // An identical low obstacle is not a stair until it is annotated.
        let mut cover = wall(-3.0, 0., 1.2, 2.);
        cover.h = 0.25;
        map.obstacles.push(cover);
        map.move_ground_body(&mut p, -Vec3::X * 3.0, 0.55, 1.95);
        assert_eq!(p.y, 0.);
        assert!(p.x > -2.0);
        // The next tread cannot push the actor into a low ceiling.
        let mut ceiling = wall(0.0, 0., 1.8, 3.4);
        ceiling.base = 2.05;
        ceiling.h = 2.4;
        map.obstacles.push(ceiling);
        p = Vec3::new(-1.5, 0., 0.);
        map.move_ground_body(&mut p, Vec3::X * 3.0, 0.55, 1.95);
        assert_eq!(p.y, 0.);
        assert!(p.x <= -0.55 + 0.003);
    }

    #[test]
    fn terrace_routes_use_side_access_and_recover_a_ground_goal() {
        let map = terrace();
        let start = Vec3::new(6.8, 0., -5.);
        let raised = Vec3::new(6.8, 1.25, 0.);
        assert!(!map.walk_segment(start, raised, 0.55, 1.95));
        let mut nav = Navigation::with_bounds(map.half);
        for (from, to) in [(start, raised), (raised, start)] {
            let path = nav.walk_route(&map, from, to, 0.55, 1.95);
            assert!(path.len() > 1, "{path:?}");
            assert_eq!(path.last(), Some(&to));
            let mut p = from;
            for waypoint in path {
                for _ in 0..1200 {
                    let d = flat(waypoint - p);
                    if d.length() < 0.005 {
                        break;
                    }
                    map.move_ground_body(&mut p, d.clamp_length_max(0.10), 0.55, 1.95);
                }
                assert!(
                    dist(p, waypoint) < 0.04,
                    "stuck at {p:?} before {waypoint:?}"
                );
                assert!(
                    (p.y - waypoint.y).abs() <= STEP_HEIGHT,
                    "{p:?}, {waypoint:?}"
                );
            }
            assert!(p.distance(to) < 0.04, "{p:?} != {to:?}");
        }
    }

    #[test]
    fn rectangular_bounds_allow_movement_on_the_extended_axis_only() {
        let mut map = crate::data().maps[0].clone();
        map.half = [45., 24.];
        map.obstacles.clear();
        let start = Vec3::new(40., 0., 0.);
        assert!(map.can_stand(start, 0.5));
        assert!(!can_stand(&map.obstacles, start, 0.5));
        assert!(!map.can_stand(Vec3::new(0., 0., 24.), 0.5));
        let mut p = start;
        map.move_body(&mut p, Vec3::new(8., 0., 28.), 0.5, 0.);
        assert_eq!(p, Vec3::new(44.5, 0., 23.5));
        map.obstacles.push(wall(40., 10., 1., 4.));
        p = Vec3::new(37., 0., 10.);
        map.move_body_height(&mut p, Vec3::X * 6., 0.5, 0., 1.9);
        assert!((p.x - 39.).abs() < 0.001);
        assert!(map.can_stand_height(p, 0.5, 1.9));
    }

    #[test]
    fn rectangular_bounds_route_around_static_and_dynamic_cover_outside_old_square() {
        let half = [45., 24.];
        let mut map = crate::data().maps[0].clone();
        map.half = half;
        map.obstacles = vec![wall(32., 0., 2., 12.)];
        let start = Vec3::new(27., 0., 0.);
        let end = Vec3::new(40., 0., 0.);
        for dynamic_count in [0, 1] {
            let mut nav = Navigation::with_bounds(half);
            nav.set_dynamic_count(dynamic_count);
            let path = nav.route_height(&map.obstacles, start, end, 0.5, 1.9);
            assert!(path.len() > 1, "{path:?}");
            assert_eq!(path.last(), Some(&end));
            let mut from = start;
            for p in path {
                assert!(map.can_stand_height(p, 0.5, 1.9), "{p:?}");
                assert!(clear_path_body(&map.obstacles, from, p, 0.488, 0., 1.9));
                from = p;
            }
        }
        let mut nav = Navigation::with_bounds(half);
        assert_eq!(
            nav.route(&[], start, Vec3::new(80., 0., -80.), 0.5),
            vec![Vec3::new(44.5, 0., -23.5)]
        );
    }

    #[test]
    fn temporary_wall_adds_detour_corners_and_removal_restores_direct_route() {
        let mut nav = Navigation::default();
        let start = Vec3::X * -6.;
        let end = Vec3::X * 6.;
        let mut boxes = vec![wall(0., 0., 0.62, 3.3)];
        nav.set_dynamic_count(1);
        let path = nav.route_height(&boxes, start, end, 0.5, 1.9);
        assert_clear_route(&boxes, start, &path);
        assert!(path.len() > 1);
        assert_eq!(path.last(), Some(&end));
        boxes.clear();
        nav.set_dynamic_count(0);
        assert_eq!(nav.route_height(&boxes, start, end, 0.5, 1.9), vec![end]);
        assert!(nav.graphs.values().all(|g| g.overlay.is_none()));
    }

    #[test]
    fn alternating_closed_doorways_reuse_static_graphs_and_restore_old_edges() {
        let mut nav = Navigation::default();
        let start = Vec3::X * -7.;
        let end = Vec3::X * 7.;
        // Three pieces of the static divider leave two 4m doorways.
        let mut boxes = vec![
            wall(0., -15.5, 0.62, 17.),
            wall(0., 0., 0.62, 6.),
            wall(0., 15.5, 0.62, 17.),
        ];
        let initial = nav.route_height(&boxes, start, end, 0.5, 1.9);
        assert_clear_route(&boxes, start, &initial);
        assert_eq!(initial.last(), Some(&end));
        let key = (0.5_f32.to_bits(), 1.9_f32.to_bits(), 0_f32.to_bits());
        let static_ptr = nav.graphs[&key].static_graph.as_ptr();
        let static_len = nav.graphs[&key].static_graph.len();

        boxes.push(wall(0., -5., 0.62, 3.3));
        nav.set_dynamic_count(1);
        for closed_door in [-5., 5., -5., 5.] {
            // Move the temporary barrier without changing the total count.
            boxes[3].z = closed_door;
            nav.set_dynamic_count(1);
            let path = nav.route_height(&boxes, start, end, 0.5, 1.9);
            assert_clear_route(&boxes, start, &path);
            assert_eq!(path.last(), Some(&end));
            assert!(path[..path.len() - 1]
                .iter()
                .all(|p| p.z * closed_door < 0.));
            assert_eq!(nav.graphs.len(), 1);
            let graph = &nav.graphs[&key];
            assert_eq!(graph.static_graph.as_ptr(), static_ptr);
            assert!(graph.overlay.as_ref().unwrap().len() <= static_len + 4);
        }

        boxes.pop();
        nav.set_dynamic_count(0);
        assert_eq!(nav.route_height(&boxes, start, end, 0.5, 1.9), initial);
        assert_eq!(nav.graphs[&key].static_graph.as_ptr(), static_ptr);
        assert!(nav.graphs[&key].overlay.is_none());
    }

    #[test]
    fn fully_blocked_path_keeps_safe_waypoint_and_reopens_after_moving_barrier() {
        let mut nav = Navigation::default();
        let start = Vec3::X * -5.;
        let end = Vec3::X * 5.;
        let mut boxes = vec![wall(0., 0., 1., 48.)];
        nav.set_dynamic_count(1);
        assert_eq!(nav.route_height(&boxes, start, end, 0.5, 1.9), vec![start]);
        // The count can stay unchanged when the geometry changes.
        boxes[0].d = 2.;
        let path = nav.route_height(&boxes, start, end, 0.5, 1.9);
        assert_clear_route(&boxes, start, &path);
        assert_eq!(path.last(), Some(&end));
    }
}
