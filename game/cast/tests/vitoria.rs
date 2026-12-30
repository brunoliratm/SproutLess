//! Triangle contacts on the packed, wind-deformed plant models.
use broto_cast::{actor, FlexMotion, Model, Pose, State};
use glam::Vec3;

struct Face {
    points: [Vec3; 3],
    min: Vec3,
    max: Vec3,
}

impl Face {
    fn intersects(&self, other: &Self) -> bool {
        if self.min.cmpgt(other.max).any() || other.min.cmpgt(self.max).any() {
            return false;
        }
        let edges = |[a, b, c]: [Vec3; 3]| [b - a, c - b, a - c];
        let a = edges(self.points);
        let b = edges(other.points);
        let separates = |axis: Vec3| {
            let interval = |t: &Self| {
                let [x, y, z] = t.points.map(|p| axis.dot(p));
                (x.min(y).min(z), x.max(y).max(z))
            };
            let (lo, hi) = interval(self);
            let (u, v) = interval(other);
            lo > v || u > hi
        };
        let na = a[0].cross(a[1]);
        let nb = b[0].cross(b[1]);
        // Include in-plane axes for coplanar edge contacts.
        !separates(na)
            && !separates(nb)
            && !a.iter().any(|u| separates(na.cross(*u)))
            && !b.iter().any(|v| separates(nb.cross(*v)))
            && !a.iter().any(|u| b.iter().any(|v| separates(u.cross(*v))))
    }
}

fn triangles(model: &Model, pose: &Pose, part: usize) -> Vec<Face> {
    let points = pose.points(model, part);
    let mut faces: Vec<_> = model.parts[part]
        .indices
        .chunks_exact(3)
        .map(|t| {
            let points = [t[0], t[1], t[2]]
                .map(|i| pose.matrices[part].transform_point3(points[i as usize]));
            let [a, b, c] = points;
            Face {
                points,
                min: a.min(b).min(c),
                max: a.max(b).max(c),
            }
        })
        .collect();
    faces.sort_unstable_by(|a, b| a.min.y.total_cmp(&b.min.y));
    faces
}

#[test]
fn cacao_surge_pods_clear_the_moving_crown() {
    let model = actor("cacau");
    let rest = model.pose(0., &State::default());
    let grown = model.pose(
        0.,
        &State {
            surge: 1.,
            ..State::default()
        },
    );
    let leaves: Vec<_> = (0..model.parts.len())
        .filter(|&i| model.surge_surface(i, 1.).is_some())
        .collect();
    let branches: Vec<_> = (0..model.parts.len())
        .filter(|&i| {
            rest.matrices[i].determinant().abs() < 1e-9
                && grown.matrices[i].determinant().abs() > 0.1
        })
        .collect();
    assert_eq!(branches.len(), 2);
    assert!(leaves.len() >= 3);
    let mut wind = FlexMotion::default();
    for frame in 1..=48 {
        let t = frame as f32 * 0.075;
        let side = (t * 4.).sin();
        let mut state = State {
            surge: (frame % 24) as f32 / 12.,
            form: (t * 2.).sin().max(0.),
            movement: side.abs(),
            strafe: side,
            turn: side,
            ..State::default()
        };
        state.surge = state.surge.min(2. - state.surge);
        state.sway = Some(wind.step(t, 0.075, t * 2., &state, 1.));
        let pose = model.pose(t, &state);
        for &i in &branches {
            let pod = triangles(&model, &pose, i);
            for &j in &leaves {
                let crown = triangles(&model, &pose, j);
                for a in &pod {
                    for b in crown.iter().take_while(|b| b.min.y <= a.max.y) {
                        assert!(
                            !a.intersects(b),
                            "Cauê frame {frame}, pod {i}, leaf {j} at {:?}",
                            a.points
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn water_lily_petals_clear_neighbours_and_surge_shields() {
    let model = actor("vitoria");
    let rest = model.pose(0., &State::default());
    let petals: Vec<_> = (0..model.parts.len())
        .filter(|&i| {
            rest.blade(i)
                .is_some_and(|palette| palette[0].x_axis.y > 0.7)
        })
        .collect();
    let shields: Vec<_> = (0..model.parts.len())
        .filter(|&i| rest.matrices[i].determinant().abs() < 1e-9)
        .collect();
    assert_eq!(petals.len(), 27);
    assert_eq!(shields.len(), 5);
    // The stem and the eight green sepals below the cheeks form one
    // unskinned foliage batch. They can also cut through the bottom row.
    let sepals = (0..model.parts.len())
        .filter(|&i| {
            model.parts[i].surface == 1 && rest.blade(i).is_none() && !shields.contains(&i)
        })
        .max_by_key(|&i| model.parts[i].vertices.len())
        .expect("stem and sepals");
    let mut wind = FlexMotion::default();
    let mut cuts = std::collections::BTreeSet::new();
    for frame in 0..64 {
        let t = frame as f32 * 0.097;
        let dir = Vec3::new((t * 2.7).sin(), 0., (t * 2.7).cos());
        let mut state = State {
            surge: [0., 0.25, 0.5, 0.75, 1.][frame % 5],
            ..State::default()
        };
        if frame >= 5 {
            state.movement = 1.;
            state.running = 1.;
            state.turn = dir.x;
            state.strafe = dir.x;
            state.forward = dir.z;
            state.motion_lag = -dir * 0.8;
            state.impulse = dir;
            state.attack = (frame % 2) as f32;
            state.special = (frame % 3) as f32 * 0.5;
            state.dead = if frame >= 59 {
                (frame - 59) as f32 / 4.
            } else {
                0.
            };
            state.sway = Some(wind.step(t, 0.097, t * 2., &state, 1.));
        }
        let pose = model.pose(t, &state);
        let mut prior = vec![(sepals, triangles(&model, &pose, sepals))];
        if pose.surge > 0. {
            for &i in &shields {
                prior.push((i, triangles(&model, &pose, i)));
            }
        }
        for &i in &petals {
            let faces = triangles(&model, &pose, i);
            for (j, other) in &prior {
                'pair: for a in &faces {
                    for b in other.iter().take_while(|b| b.min.y <= a.max.y) {
                        if a.intersects(b) {
                            cuts.insert((frame, i, *j));
                            break 'pair;
                        }
                    }
                }
            }
            prior.push((i, faces));
        }
    }
    assert!(
        cuts.is_empty(),
        "Crossings (frame, part, neighbour) {cuts:?}"
    );
}
