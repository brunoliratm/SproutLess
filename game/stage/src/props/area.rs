//! Lingering combat fields and one-shot impacts. Warnings and objectives
//! keep their precise floor markers until the action resolves.
use super::*;
use broto_sim::Field;

// A low, continuous surface with a rolled, irregular meniscus. Reuse the
// same small mesh for each stretch of sludge and rotate it at every sample.
pub(super) fn pool_mesh() -> Mesh {
    const N: u32 = 36;
    let mut mesh = Mesh {
        vertices: Vec::with_capacity((1 + 3 * N) as usize),
        indices: Vec::new(),
    };
    let vertex = |x, y, z, nx, nz, light: f32| {
        let shine = light * 0.27;
        [
            x, y, z, nx, 1., nz, light, light, light, shine, shine, shine,
        ]
    };
    mesh.vertices.push(vertex(0., 1., 0., 0., 0., 0.92));
    for i in 0..N {
        let a = TAU * i as f32 / N as f32;
        let (x, z) = a.sin_cos();
        let r = 0.90 + 0.068 * (a * 4.).cos() + 0.036 * (a * 7. + 0.42).sin();
        let glint = (a * 3. + 0.34).cos();
        for (scale, y, light, slope) in [
            (0.65, 0.93, 0.98 + glint * 0.08, 0.01),
            (0.94, 0.54, 1.27 + glint * 0.21, 0.06),
            (1., 0., 0.7, 0.34),
        ] {
            mesh.vertices.push(vertex(
                x * r * scale,
                y,
                z * r * scale,
                x * slope,
                z * slope,
                light,
            ));
        }
        let left = 1 + i * 3;
        let right = 1 + ((i + 1) % N) * 3;
        mesh.indices.extend([0, left, right]);
        for j in 0..2 {
            let a = left + j;
            let b = right + j;
            mesh.indices.extend([a, a + 1, b, b, a + 1, b + 1]);
        }
    }
    mesh
}

impl DrawList {
    pub(super) fn residue(&mut self, g: &Game, f: &Field, edge: Vec3, simple: bool) {
        let tint = color(&f.color);
        let age = (f.max - f.life).max(0.);
        let fade = (age * 9.).min(1.) * (f.life * 4.).min(1.);
        let time = age * if simple { 0.33 } else { 1. };
        let mut seed = f.id as u32 ^ 0x343692;
        // Keep the footprint still while the material above it moves.
        // Acid has a solid footprint. Reserve room for each patch's outer edge.
        let spread = if f.kind == "acid" { 0.70 } else { 0.89 };
        let count = if simple { 7 } else { 13 };
        for j in 0..count {
            let a = j as f32 * 2.4 + 0.31 * rand(&mut seed);
            let r = f.r * (j as f32 / count as f32).sqrt() * spread;
            let phase = rand(&mut seed);
            let size = (0.36 + 0.12 * rand(&mut seed)) * f.r.min(2.65);
            let u = (time * 1.22 + phase).fract();
            let wave = (u * TAU * 0.5).sin();
            let Some(p) = powers::field_floor(g, f.pos, a, r) else {
                continue;
            };
            let q = Quat::from_rotation_y(a);
            let tone = tint.lerp(edge, if j % 3 == 0 { 0.67 } else { 0.13 });
            match f.kind.as_str() {
                "fire" => {
                    let height = (0.37 + 0.56 * phase) * (0.58 + 0.42 * wave);
                    let tilt = 0.19 * (time * 5. + a).sin();
                    let turn = rot(tilt, a, -0.12);
                    self.add(
                        FLAME,
                        p + Vec3::Y * height * 0.5,
                        v(0.15, height, 0.14),
                        Vec3::ONE,
                        turn,
                        fade,
                    );
                    self.fade(GLOW, p, v(size, 0.19, size), color("#ff661c"), 0.52 * fade);
                    if !simple {
                        self.fade(
                            LIGHT,
                            p + v(tilt, u * 1.21, 0.),
                            v(0.026, 0.045, 0.026),
                            color("#ffb549"),
                            fade * wave,
                        );
                    }
                }
                "acid" => {
                    let size = size.min((f.r - r) * 0.99);
                    self.add(
                        POOL,
                        p,
                        v(size, 0.035 + 0.01 * phase, size * 0.86),
                        tone * 0.85,
                        q,
                        fade * 0.62,
                    );
                    let bubble = (0.047 + 0.056 * phase) * wave;
                    self.fade(
                        BALL,
                        p + Vec3::Y * (0.028 + 0.12 * u * u),
                        Vec3::splat(bubble),
                        tint.lerp(Vec3::ONE, 0.33),
                        fade * 0.76,
                    );
                    if !simple && j % 3 == 0 {
                        self.fade(
                            CLOUD,
                            p + v(0.08 * u, 0.24 + u * 0.43, 0.),
                            v(0.21, 0.31, 0.16),
                            tone,
                            fade * wave * 0.22,
                        );
                    }
                }
                "arrows" | "rain" => {
                    let top = shots::clipped_end(g, p, p + v(-0.68, 3.42, 0.14));
                    let tip = top.lerp(p, u);
                    self.line(tip, tip.lerp(top, 0.25), 0.038, tone, fade * wave);
                    self.add(
                        CHIP,
                        tip,
                        v(0.069, 0.14, 0.068),
                        tone,
                        rot(0., a, -0.19),
                        fade * wave,
                    );
                }
                _ => {
                    let steam = matches!(f.kind.as_str(), "mist" | "steam");
                    self.fade(
                        if steam { CLOUD } else { GLOW },
                        p + q * v(0.23 * u, 0.15 + 0.68 * u, 0.),
                        v(size, 0.26 + 0.28 * u, size),
                        tone,
                        fade * wave * 0.29,
                    );
                    if !steam {
                        self.add(
                            PLUS,
                            p + Vec3::Y * u,
                            Vec3::splat(0.12),
                            tone,
                            q,
                            fade * wave,
                        );
                    }
                }
            }
        }
    }

    pub(super) fn scatter(&mut self, g: &Game, e: &Effect, fade: f32, simple: bool) {
        let explosion = e.kind == "explosion";
        let u = 1. - fade;
        let radius = e.radius * (1. - fade * fade);
        let impact = e.pos + Vec3::Y * 0.13;
        let count = if simple { 7 } else { 13 };
        for j in 0..count {
            let a = e.phase + j as f32 * 2.4;
            let phase = (a * 1.46).cos();
            let outward = v(a.cos(), 0., a.sin());
            let lift = 4. * u * fade * (0.29 + 0.23 * phase);
            let at = impact + outward * (radius * (0.76 + 0.22 * phase)) + Vec3::Y * lift;
            let p = shots::clipped_end(g, impact, at);
            let tone = e.color.lerp(Vec3::ONE, 0.19 + 0.17 * phase);
            let size = (0.061 + 0.034 * phase) * (0.41 + fade);
            self.add(
                CHIP,
                p,
                v(1., 1.4, 0.75) * size,
                tone,
                rot(a, u * 4. + a, u * 5.),
                // Opaque chips are scenery. Keep burst fragments in the
                // particle pass even on frame zero so they fade at the sight.
                0.98 * fade,
            );
            if j % 2 == 0 {
                let start = p.lerp(impact, 0.11 + 0.04 * phase);
                self.line(start, p, size * 0.47, tone, fade * 0.67);
            }
        }
        if explosion {
            let w = (radius * 0.53).min(1.6);
            self.fade(GLOW, impact, v(w, w * 0.69, w), e.color, 0.49 * fade);
            self.fade(
                CLOUD,
                impact + Vec3::Y * u,
                v(w * 0.74, w * 0.64, w * 0.74),
                e.color,
                0.29 * fade,
            );
        }
    }

    pub(super) fn caustic_drops(&mut self, pos: Vec3, radius: f32, remaining: f32, simple: bool) {
        let tint = color("#c0fa46");
        for i in 0..if simple { 3 } else { 7 } {
            let a = i as f32 * 2.4;
            let h = (remaining * 1.55 + i as f32 * 0.37).fract();
            let size = (h * TAU * 0.5).sin() * (remaining * 6.).min(1.);
            let p = pos + v(a.cos(), 0., a.sin()) * radius + Vec3::Y * (0.22 + h * 1.02);
            self.fade(BALL, p, v(0.047, 0.079, 0.047) * size, tint, 0.85 * size);
            if !simple {
                self.fade(GLOW, p, Vec3::splat(0.14), tint, 0.31 * size);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn puddle_triangles_face_up_and_stay_within_contact_distance() {
        let mesh = pool_mesh();
        let pos = |i: u32| Vec3::from_slice(&mesh.vertices[i as usize]);
        for face in mesh.indices.chunks_exact(3) {
            let [a, b, c] = [pos(face[0]), pos(face[1]), pos(face[2])];
            assert!((b - a).cross(c - a).y > 0.);
            assert!(a.with_y(0.).length() < 1.01);
        }
    }

    #[test]
    fn every_acid_patch_stays_inside_the_damage_radius() {
        let mut g = Game::new(broto_sim::Config::default(), 5);
        g.world.obstacles.clear();
        g.world.walkable.clear();
        let mesh = pool_mesh();
        for simple in [false, true] {
            for radius in [1.05, 1.25] {
                let f = Field {
                    kind: "acid".into(),
                    pos: Vec3::ZERO,
                    r: radius,
                    life: 1.,
                    max: 1.65,
                    color: "#c08cff".into(),
                    ..Default::default()
                };
                let mut list = DrawList(Vec::new());
                list.residue(&g, &f, Vec3::ONE, simple);
                let mut reach: f32 = 0.;
                for pool in list.0.iter().filter(|i| i.mesh == POOL) {
                    for vertex in &mesh.vertices {
                        let p = pool.transform.transform_point3(Vec3::from_slice(vertex));
                        reach = reach.max(p.with_y(0.).length());
                    }
                }
                assert!((0.90 * radius..=radius).contains(&reach), "{simple} {reach}");
            }
        }
    }

    #[test]
    fn lasting_damage_uses_the_material_and_the_warning_remains_readable() {
        let mut g = Game::new(broto_sim::Config::default(), 5);
        g.world.obstacles.clear();
        g.world.walkable.clear();
        for simple in [false, true] {
            for (kind, mesh) in [
                ("acid", BALL),
                ("fire", FLAME),
                ("mist", CLOUD),
                ("arrows", CHIP),
                ("peel", BALL),
                ("danger", RING),
            ] {
                g.fields = vec![Field {
                    kind: kind.into(),
                    pos: Vec3::ZERO,
                    r: 3.,
                    life: 2.2,
                    max: 4.,
                    color: "#e2e73f".into(),
                    ..Default::default()
                }];
                let mut list = DrawList(Vec::new());
                list.fields(&g, 1., simple, &HashMap::new());
                assert!(list.0.iter().any(|i| i.mesh == mesh), "{kind}");
                assert_eq!(
                    list.0.iter().any(|i| matches!(i.mesh, RING | DISC)),
                    kind == "danger"
                );
                assert!(list.0.iter().all(|i| i.transform.is_finite()));
                assert!(list.0.len() < 90, "{kind}");
            }
        }
    }
}
