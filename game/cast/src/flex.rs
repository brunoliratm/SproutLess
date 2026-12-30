//! Secondary motion is scoped to the animated actor. It has no gameplay
//! colliders and is sampled only once for both the shadow and colour passes.
use super::*;

// Each column is a flexible strip with six successively softer sections.
// Side springs transmit gusts across the width without locking the edge.
const STRIPS: usize = 9;
pub(super) const LINKS: usize = 6;
type Waves = [[f32; LINKS]; STRIPS];

#[derive(Clone, Copy, Debug, Default)]
pub struct Sway {
    middle: Vec3,
    tip: Vec3,
    ripple: Waves,
}

#[derive(Default)]
pub struct FlexMotion {
    offset: Sway,
    speed: Sway,
    previous: Option<(Vec3, Waves)>,
}

impl Sway {
    // Timeless studio poses sample the same force field without needing a
    // previous frame. During play both links have their own inertia.
    fn wind(time: f32, s: &State, yaw: f32, exposure: f32) -> Waves {
        let motion = 0.82 * s.movement
            + 0.28 * s.turn.abs()
            + 0.28 * s.jump.abs()
            + 0.30 * s.impulse.length()
            + 0.16 * s.attack;
        // A long gust lifts the fabric, pauses, then breaks into smaller
        // eddies. Its leading edge travels across the exposed side first.
        let lull = 0.89 + 0.25 * (1.83 * time - 0.41).sin() + 0.14 * (3.3 * time).sin();
        let energy = (lull * exposure + motion) * (1. - ease(s.dead));
        let speed = time * 4.7 + 0.85 * (1.43 * time).sin() + 0.44 * s.phase;
        let cross = (yaw - 0.4).cos();
        std::array::from_fn(|i| {
            let x = i as f32 * 2. / (STRIPS - 1) as f32 - 1.;
            let phase = speed - x * (2.45 * cross + 0.50 * (time * 1.58 + s.phase).sin());
            let gust = 0.56 * phase.sin()
                + 0.28 * (1.63 * speed - 4.3 * x).sin()
                + 0.16 * (2.42 * speed + 5.4 * x).sin();
            std::array::from_fn(|j| {
                let y = (j + 1) as f32 / LINKS as f32;
                let large = (phase - y * 2.65).sin();
                let crease = (speed * 2.13 - x * 5.5 - 6.5 * y).sin();
                energy * (0.40 * gust + 0.47 * large + 0.29 * crease * y) + s.turn * x * 0.25
            })
        })
    }

    // Continuous local wind plus the inertia of the whole character.
    fn force(time: f32, state: &State, yaw: f32, exposure: f32) -> Vec3 {
        let gust = (time * 1.56).sin() + 0.48 * (time * 3.7 + state.phase).sin();
        let wind = Vec3::new(
            0.26 + 0.29 * gust,
            0.085 * gust,
            -0.15 + 0.23 * (time * 1.26 + state.phase * 0.35).cos(),
        );
        let motion = Vec3::new(
            -0.55 * state.strafe * state.movement - 0.46 * state.turn,
            -0.45 * state.jump + 0.65 * state.landing,
            -0.82 * state.forward * state.movement - 0.25 * state.special,
        );
        let air = Quat::from_rotation_y(-yaw) * wind * exposure;
        ((air + motion + state.motion_lag * 0.52 - state.impulse * 0.78) * (1. - ease(state.dead)))
            .clamp_length_max(1.4)
    }

    pub(super) fn studio(time: f32, s: &State) -> Self {
        Self {
            middle: Self::force(time - 0.08, s, 0., 1.),
            tip: Self::force(time - 0.23, s, 0., 1.),
            ripple: Self::wind(time, s, 0., 1.),
        }
    }

    pub(super) fn direction(&self, t: f32) -> Vec3 {
        self.middle.lerp(self.tip, t)
    }
    pub(super) fn blade(&self, direction: Vec3, root: Vec3) -> [f32; LINKS] {
        // Nearby leaves see the same gust at slightly different times.
        let angle = direction.x.atan2(direction.z) + root.y * 0.87;
        let u = angle.rem_euclid(2. * PI) * STRIPS as f32 / (2. * PI);
        let i = (u as usize).min(STRIPS - 1);
        let t = u - i as f32;
        std::array::from_fn(|j| self.ripple[i][j] * (1. - t) + self.ripple[(i + 1) % STRIPS][j] * t)
    }
    pub(super) fn leaf(&self, radial: Vec3) -> f32 {
        (self.tip.dot(radial) + 0.5 * self.tip.y).clamp(-1., 1.)
    }
}

impl FlexMotion {
    pub fn step(&mut self, time: f32, dt: f32, yaw: f32, state: &State, exposure: f32) -> Sway {
        if dt <= 0. {
            return self.offset;
        }
        let target = Sway::wind(time, state, yaw, exposure);
        let next = Sway::force(time, state, yaw, exposure);
        let (prior, old_wind) = self
            .previous
            .replace((next, target))
            .unwrap_or((next, target));
        if dt > 0.2 {
            // Returning from a pause must not inject a large impulse.
            self.offset.middle = next;
            self.offset.tip = self.offset.middle;
            self.offset.ripple = target;
            self.speed = Sway::default();
            return self.offset;
        }
        let steps = (dt * 120.).ceil().max(1.) as u32;
        let h = dt / steps as f32;
        let spring = |x: &mut Vec3, v: &mut Vec3, target: Vec3, omega: f32| {
            *v += ((target - *x) * omega - *v * 1.44) * (h * omega);
            *x = (*x + *v * h).clamp_length_max(1.6);
        };
        for i in 0..steps {
            let t = (i + 1) as f32 / steps as f32;
            let force = prior.lerp(next, t);
            spring(&mut self.offset.middle, &mut self.speed.middle, force, 17.);
            spring(
                &mut self.offset.tip,
                &mut self.speed.tip,
                self.offset.middle,
                11.,
            );
            let previous = self.offset.ripple;
            for x in 0..STRIPS {
                for y in 0..LINKS {
                    let current = previous[x][y];
                    let cross =
                        previous[x.saturating_sub(1)][y] + previous[(x + 1).min(STRIPS - 1)][y];
                    let wind = old_wind[x][y] + t * (target[x][y] - old_wind[x][y]);
                    let upstream = if y == 0 { wind } else { previous[x][y - 1] };
                    let pull = 0.62 * wind + 0.22 * upstream + 0.08 * cross;
                    let k = 20. - 1.9 * y as f32;
                    let rate = &mut self.speed.ripple[x][y];
                    *rate += ((pull - current) * k - *rate * 1.26) * (k * h);
                    self.offset.ripple[x][y] = (current + *rate * h).clamp(-1.45, 1.45);
                }
            }
        }
        self.offset
    }
}

#[derive(Clone, Debug)]
pub(super) struct Cape {
    node: usize,
    parts: Vec<usize>,
    robe: Vec<usize>,
    joints: Vec<(usize, Vec3, f32)>,
    pinned: f32,
}

impl Cape {
    pub(super) fn new(model: &Model) -> Option<Self> {
        let nodes = &model.rig.nodes;
        let node = nodes
            .iter()
            .position(|n| matches!(n.name.as_str(), "cape" | "cloak"))?;
        let parts = model
            .parts
            .iter()
            .enumerate()
            .filter_map(|(i, p)| (p.node == node).then_some(i))
            .collect();
        // The long robes and their braid share the torso batch. Carry
        // both through the same transform below the waist.
        let robe = model
            .parts
            .iter()
            .enumerate()
            .filter_map(|(i, p)| {
                (matches!(model.id.as_str(), "geada" | "matriarca")
                    && nodes[p.node].name == "body"
                    && p.surge_root.is_none())
                .then_some(i)
            })
            .collect();
        let mut joints = Vec::new();
        for (i, n) in nodes.iter().enumerate() {
            match n.name.as_str() {
                "legL" | "legR" => {
                    let radius = if nodes[0].data.big { 0.187 } else { 0.152 };
                    for t in [0., 0.33, 0.67, 1.] {
                        joints.push((i, Vec3::NEG_Y * (0.35 * t), radius - 0.025 * t));
                    }
                }
                "legLShin" | "legRShin" => joints.push((i, Vec3::new(0., -0.15, 0.), 0.115)),
                "tail" => {
                    for t in [0., 0.2, 0.4, 0.6] {
                        joints.push((i, Vec3::NEG_Y * t, 0.25 - 0.13 * t));
                    }
                }
                _ => {}
            }
        }
        // The leather loops pin the archer's cloak to the quiver strap.
        let pinned = if model.id == "arqueiro" { 0.255 } else { 0.045 };
        Some(Self {
            node,
            parts,
            robe,
            joints,
            pinned,
        })
    }

    // A rigid skirt follows the leaning chest and reveals the front knee
    // on each stride. Unwind the lean below the waist, then let the leading
    // knee tent just the panel in front of it, leaving the rest to swing.
    fn drape_robe(&self, model: &Model, globals: &[Mat4], sway: &Sway, out: &mut Vec<Fabric>) {
        let nodes = &model.rig.nodes;
        let torso = model.parts[self.robe[0]].node;
        let upper = nodes[torso].parent as usize;
        let hips = globals[nodes[upper].parent as usize];
        let to_body = globals[torso].inverse() * hips;
        let in_hips = hips.inverse();
        let legs: Vec<_> = self
            .joints
            .iter()
            .map(|&(node, point, r)| {
                (
                    in_hips.transform_point3(globals[node].transform_point3(point)),
                    r,
                )
            })
            .collect();
        let large = model.id == "matriarca";
        for &index in &self.robe {
            let mut vertices = model.parts[index].vertices.clone();
            for v in &mut vertices {
                let p = Vec3::from_slice(v);
                let weight = smoothstep(0., 0.3, 0.94 - p.y);
                if weight <= 0. {
                    continue;
                }
                let radius = Vec3::new(p.x, 0., p.z + 0.014);
                let dir = radius.normalize_or_zero();
                let skirt = (0.91 - p.y).clamp(0., 0.65);
                let width = if large {
                    0.34 + skirt * 0.48
                } else {
                    0.251 + skirt * 0.24
                };
                let mut extension = 0f32;
                for &(c, r) in &legs {
                    let vertical = (c.y - p.y).abs();
                    // Support of the joint in this radial section. Broaden
                    // the bulge beyond the joint itself for a soft fold.
                    let support =
                        dir.dot(c + Vec3::Z * 0.014) + r + 0.015 - vertical * vertical * 1.8;
                    extension = extension.max(support - width);
                }
                let breeze = sway.direction(skirt * 1.55);
                let loose = (breeze.dot(dir) * 0.10 + 0.06 * sway.leaf(dir)) * skirt * skirt;
                let panel = p + dir * (extension + loose.max(-0.014));
                let q = p.lerp(to_body.transform_point3(panel), weight);
                let n = Vec3::from_slice(&v[3..]);
                let normal = n.lerp(to_body.transform_vector3(n), weight).normalize_or(n);
                v[..3].copy_from_slice(&q.to_array());
                v[3..6].copy_from_slice(&normal.to_array());
            }
            out.push(Fabric { index, vertices });
        }
    }

    // Each strip only rests on nearby joints. Spread the contact across
    // adjacent strips so the hem can curl on one side as the other knee rises.
    fn backstop(&self, globals: &[Mat4], span: f32, sway: &Sway) -> [f32; STRIPS] {
        let inv = globals[self.node].inverse();
        let mut floor = [0f32; STRIPS];
        let spacing = 2. * span / (STRIPS - 1) as f32;
        for &(joint, local, r) in &self.joints {
            let p = inv.transform_point3(globals[joint].transform_point3(local));
            let down = -p.y - self.pinned;
            if down <= 0.05 || -p.y > 0.89 + r {
                continue;
            }
            let axis = p.z.hypot(down).max(0.001);
            let contact =
                ((-p.z).atan2(down) + ((r + 0.022) / axis).clamp(0., 1.).asin()).clamp(0., 1.19);
            let drift = sway.direction(down.min(1.)).x * down * (0.11 + 0.215 * down);
            for (i, limit) in floor.iter_mut().enumerate() {
                let lateral = (spacing * i as f32 - span + drift - p.x).abs();
                let weight = 1. - smoothstep(r + 0.045, r + 0.34, lateral);
                *limit = limit.max(contact * weight);
            }
        }
        floor
    }

    pub(super) fn skin(
        &self,
        model: &Model,
        globals: &[Mat4],
        s: &State,
        surge: f32,
    ) -> Vec<Fabric> {
        let sway = s.sway.unwrap_or_default();
        let skirt: f32 = match model.id.as_str() {
            // Leave room for the flared skirts behind both ice robes.
            "matriarca" => 0.28,
            "geada" => 0.17,
            _ => 0.,
        };
        // Integrate the strip tangents instead of stretching the vertices.
        // Curls reach the hem later, with more freedom at the free edges.
        const N: usize = LINKS * 2;
        const STEP: f32 = 0.08;
        let span = if model.rig.nodes[0].data.big {
            0.56
        } else {
            0.40
        };
        let spacing = 2. * span / (STRIPS - 1) as f32;
        let limits = self.backstop(globals, span, &sway);
        let mut shifts = [[Vec3::ZERO; N + 1]; STRIPS];
        for (x, strip) in shifts.iter_mut().enumerate() {
            let min_angle = limits[x].max(skirt);
            let edge = (x as f32 * 2. / (STRIPS - 1) as f32 - 1.).abs();
            for i in 0..N {
                let t = (i as f32 + 0.5) * STEP;
                let air = sway.middle.lerp(sway.tip, smoothstep(0.04, 0.58, t));
                let wave = sway.ripple[x][i / 2] * smoothstep(0., 0.53, t) * (0.86 + 0.25 * edge);
                let side = (air.x * (0.11 + 0.43 * t) + 0.095 * wave).clamp(-0.56, 0.56);
                let free = 0.12 - air.z * (0.36 + 0.34 * t) + air.y * 0.30 + 0.18 * t;
                let lift = 0.59 * wave;
                // The loose end can curl back after a gust even if the
                // upper panel is held away from a moving knee.
                let floor = (min_angle - 0.27 * smoothstep(0.47, 0.83, t)).max(-0.12);
                let angle = (free.max(min_angle + 0.12) + lift).clamp(floor, 1.27);
                let (sin, cos) = angle.sin_cos();
                let axis = (1. - side * side).sqrt();
                strip[i + 1] = strip[i] + Vec3::new(side, 1. - cos * axis, -sin * axis) * STEP;
            }
        }
        let growth = match model.id.as_str() {
            "arqueiro" => 0.23,
            "geada" => 0.19,
            _ => 0.,
        } * surge;
        let mut out = Vec::with_capacity(self.parts.len() + self.robe.len());
        if !self.robe.is_empty() {
            self.drape_robe(model, globals, &sway, &mut out);
        }
        for &index in &self.parts {
            let part = &model.parts[index];
            let amount = if part.surge_root.is_some() { surge } else { 1. };
            if amount <= 0.0001 {
                continue;
            }
            let origin = part.surge_root.unwrap_or_default();
            let mut vertices = part.vertices.clone();
            for v in &mut vertices {
                let local = Vec3::from_slice(v);
                let p = origin.lerp(local, amount);
                let depth = -p.y - self.pinned;
                if depth <= 0. {
                    continue;
                }
                let row = (depth / STEP).min(N as f32 - 0.0001);
                let i = row as usize;
                let x = ((p.x + span) / spacing).clamp(0., (STRIPS - 1) as f32 - 0.0001);
                let k = x as usize;
                let u = x - k as f32;
                let sample = |i: usize| shifts[k][i].lerp(shifts[k + 1][i], u);
                let lo = sample(i);
                let hi = sample(i + 1);
                let a = row - i as f32;
                let mut offset = lo.lerp(hi, a);
                let across = (shifts[k + 1][i] - shifts[k][i])
                    .lerp(shifts[k + 1][i + 1] - shifts[k][i + 1], a)
                    / spacing;
                let mut dx = Vec3::X + across;
                let mut dy = Vec3::Y - (hi - lo) / STEP;
                let spread = growth * depth;
                offset.x += p.x * spread;
                dx.x += spread;
                dy.x -= p.x * growth;
                let n = (v[3] * dy.cross(Vec3::Z) + v[4] * Vec3::Z.cross(dx) + v[5] * dx.cross(dy))
                    .normalize_or_zero();
                v[..3].copy_from_slice(&(local + offset / amount).to_array());
                v[3..6].copy_from_slice(&n.to_array());
            }
            out.push(Fabric { index, vertices });
        }
        out
    }
}

pub(super) struct Fabric {
    pub(super) index: usize,
    pub(super) vertices: Vec<[f32; 12]>,
}

impl Model {
    pub fn flexible(&self) -> bool {
        self.loose_clothing || self.cape.is_some() || !self.leaves.is_empty()
    }
    pub fn keeps_vertices(&self, index: usize) -> bool {
        self.cape
            .as_ref()
            .is_some_and(|c| c.parts.contains(&index) || c.robe.contains(&index))
    }
}
impl Pose {
    pub fn fabric(&self, index: usize) -> Option<&[[f32; 12]]> {
        self.fabric
            .iter()
            .find(|p| p.index == index)
            .map(|p| p.vertices.as_slice())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wind_is_local_to_each_actor_and_stable_across_frame_rates() {
        let simulate = |fps: usize| {
            let mut flex = FlexMotion::default();
            for frame in 1..=fps * 4 {
                let t = frame as f32 / fps as f32;
                let state = State {
                    movement: 1.,
                    forward: (t * 2.).sin(),
                    turn: (3. * t).cos(),
                    ..Default::default()
                };
                flex.step(t, 1. / fps as f32, 0., &state, 1.);
            }
            let last = flex.offset;
            let paused = flex.step(40., 0., 2., &State::default(), 0.);
            assert_eq!(last.tip, paused.tip);
            let reset = flex.step(45., 5., 2., &State::default(), 0.);
            assert_eq!(reset.tip, Vec3::ZERO);
            last
        };
        let slow = simulate(30);
        for fps in [60, 144] {
            let fast = simulate(fps);
            assert!(slow.middle.distance(fast.middle) < 0.016);
            assert!(slow.tip.distance(fast.tip) < 0.016);
            for (a, b) in slow
                .ripple
                .iter()
                .flatten()
                .zip(fast.ripple.iter().flatten())
            {
                assert!((a - b).abs() < 0.075, "{fps} Hz, {a} vs {b}");
            }
        }
        let mut runner = FlexMotion::default();
        let mut still = FlexMotion::default();
        for frame in 1..=30 {
            let t = frame as f32 / 60.;
            let s = State {
                movement: 1.,
                forward: 1.,
                ..Default::default()
            };
            runner.step(t, 1. / 60., 0., &s, 0.);
            still.step(t, 1. / 60., 0., &State::default(), 0.);
        }
        assert!(runner.offset.tip.z < -0.6);
        assert_eq!(still.offset.tip, Vec3::ZERO);
        let braking = runner.step(0.52, 0.02, 0., &State::default(), 0.);
        assert!(braking.middle.z > braking.tip.z && braking.tip.z < -0.6);
    }

    #[test]
    fn a_gust_rolls_across_a_stationary_hem() {
        // Use the rendered surface in collar space. A single hinge, a
        // rotating model or a breathing animation cannot pass this test.
        for id in [
            "capitao",
            "arqueiro",
            "geada",
            "ilusionista",
            "almirante",
            "matriarca",
        ] {
            let model = actor(id);
            let cape = model.cape.as_ref().unwrap();
            let index = cape.parts[0];
            let rest = &model.parts[index].vertices;
            let corner = |side: f32| {
                rest.iter()
                    .enumerate()
                    .max_by(|(_, a), (_, b)| {
                        let score = |v: &[f32; 12]| side * v[0] * 0.5 - v[1];
                        score(a).total_cmp(&score(b))
                    })
                    .unwrap()
                    .0
            };
            let (left, right) = (corner(-1.), corner(1.));
            let mut flex = FlexMotion::default();
            let mut lo = Vec3::splat(f32::MAX);
            let mut hi = -lo;
            let mut last = None;
            let mut fastest = 0f32;
            for frame in 1..=240 {
                let t = frame as f32 / 60.;
                let mut s = State::default();
                s.sway = Some(flex.step(t, 1. / 60., 2.65, &s, 1.));
                let pose = model.pose(0., &s);
                let cloth = pose.fabric(index).unwrap();
                let displacement =
                    |i: usize| Vec3::from_slice(&cloth[i]) - Vec3::from_slice(&rest[i]);
                let (l, r) = (displacement(left), displacement(right));
                let sample = Vec3::new(l.x, l.y, l.z - r.z);
                lo = lo.min(sample);
                hi = hi.max(sample);
                if let Some(old) = last {
                    fastest = fastest.max(l.distance(old));
                }
                last = Some(l);
            }
            let span = hi - lo;
            println!("{id} hem spans {span:.3}, max frame {fastest:.4}");
            assert!(
                span.x > 0.013 && span.y > 0.009 && span.z > 0.036,
                "{id} {span}"
            );
            assert!(fastest < 0.033, "{id} hem snapped by {fastest}");
        }
    }

    #[test]
    fn capes_keep_their_collars_and_clear_moving_legs() {
        for id in [
            "arqueiro",
            "ilusionista",
            "geada",
            "capitao",
            "almirante",
            "matriarca",
        ] {
            let model = actor(id);
            let cape = model.cape.as_ref().unwrap();
            let base = cape.parts[0];
            let mut flex = FlexMotion::default();
            let mut clearance = f32::MAX;
            let mut hem_motion = 0f32;
            for j in 0..96 {
                let t = j as f32 / 30.;
                let movement = smoothstep(0., 0.6, t) - smoothstep(2., 2.3, t);
                let mut s = State {
                    movement,
                    running: movement,
                    gait: t * 15.,
                    step_length: 0.63,
                    turn: (t * 2.).sin(),
                    strafe: (t * 5.).sin() * 0.6,
                    forward: if j < 54 { 1. } else { -1. },
                    phase: 0.8,
                    ranged: true,
                    attack: (t * 7.).sin().max(0.),
                    aim_yaw: 0.48 * (t * 5.).cos(),
                    aim_pitch: 0.54 * (t * 3.).sin(),
                    form: t.min(2.),
                    surge: smoothstep(0.7, 1.3, t),
                    airborne: f32::from((18..38).contains(&j)),
                    jump: if (18..38).contains(&j) {
                        1. - (j - 18) as f32 * 0.1
                    } else {
                        0.
                    },
                    landing: f32::from(j == 38),
                    ..Default::default()
                };
                s.sway = Some(flex.step(t, 1. / 30., 0., &s, 1.));
                let pose = model.pose(t, &s);
                let matrix = pose.matrices[base];
                let collision: Vec<_> = cape
                    .joints
                    .iter()
                    .map(|&(node, local, r)| {
                        let n = model.parts.iter().position(|p| p.node == node).unwrap();
                        (
                            matrix
                                .inverse()
                                .transform_point3(pose.matrices[n].transform_point3(local)),
                            r,
                        )
                    })
                    .collect();
                for &i in &cape.parts {
                    if model.parts[i].surge_root.is_some() && pose.surge <= 0.0001 {
                        continue;
                    }
                    let posed = pose.fabric(i).unwrap();
                    for (old, v) in model.parts[i].vertices.iter().zip(posed) {
                        assert!(v.iter().all(|n| n.is_finite()));
                        assert!(Vec3::from_slice(&v[3..]).is_normalized());
                        if i != base {
                            continue;
                        }
                        if -old[1] <= cape.pinned {
                            assert_eq!(&old[..3], &v[..3]);
                        } else {
                            hem_motion = hem_motion.max((old[2] - v[2]).abs());
                        }
                        let vertex = Vec3::from_slice(v);
                        for &(center, r) in &collision {
                            clearance = clearance.min(vertex.distance(center) - r);
                        }
                    }
                }
            }
            assert!(hem_motion > 0.04);
            assert!(
                clearance >= 0.,
                "{id} entered a limb by {} rig units",
                -clearance
            );
        }
    }
}
