//! Offline mesh check. Pass character IDs to inspect just those models.
//! Surfaces are sampled in actor space, without a window or a graphics driver.
use broto_cast::{actor, Model, State, PLANT_IDS, UNDEAD_WEAPON_IDS, ZOMBIE_IDS};
use glam::Vec3;
use std::collections::BTreeMap;

const GAP: f32 = 0.005;

struct Triangle {
    points: [Vec3; 3],
    lo: Vec3,
    hi: Vec3,
    part: usize,
}

impl Triangle {
    fn new(part: usize, points: [Vec3; 3]) -> Self {
        let [a, b, c] = points;
        Self {
            points,
            lo: a.min(b).min(c),
            hi: a.max(b).max(c),
            part,
        }
    }

    fn edges(&self) -> [Vec3; 3] {
        let [a, b, c] = self.points;
        [b - a, c - b, a - c]
    }

    fn extent(&self, axis: Vec3) -> (f32, f32) {
        let [a, b, c] = self.points.map(|v| v.dot(axis));
        (a.min(b).min(c), a.max(b).max(c))
    }

    // Separating axes for two triangles, including in-plane edge normals
    // for coplanar faces. The tolerance is in metres on every tested axis.
    fn touches(&self, other: &Self) -> bool {
        let apart = |axis: Vec3| {
            let (a, b) = self.extent(axis);
            let (c, d) = other.extent(axis);
            (c - b).max(a - d) > GAP * axis.length()
        };
        let (a, b) = (self.edges(), other.edges());
        let (na, nb) = (a[0].cross(a[1]), b[0].cross(b[1]));
        !apart(na)
            && !apart(nb)
            && !a.iter().any(|e| apart(e.cross(na)))
            && !b.iter().any(|e| apart(e.cross(nb)))
            && !a.iter().any(|e| b.iter().any(|f| apart(e.cross(*f))))
    }
}

fn root(parent: &mut [usize], mut i: usize) -> usize {
    while i != parent[i] {
        parent[i] = parent[parent[i]];
        i = parent[i];
    }
    i
}

fn check(model: &Model, state: &State, label: &str) -> usize {
    let pose = model.pose(0.7, state);
    let mut faces = Vec::new();
    for (i, (part, m)) in model.parts.iter().zip(&pose.matrices).enumerate() {
        // Unused equipment folds down to one ten-thousandth of its size.
        if m.x_axis.length_squared() < 1e-6 {
            continue;
        }
        let vertices = pose.points(model, i);
        for tri in part.indices.chunks_exact(3) {
            let points = std::array::from_fn(|j| m.transform_point3(vertices[tri[j] as usize]));
            faces.push(Triangle::new(i, points));
        }
    }
    assert!(!faces.is_empty(), "{} {label}", model.id);
    faces.sort_unstable_by(|a, b| a.lo.y.total_cmp(&b.lo.y));
    let mut parent: Vec<_> = (0..faces.len()).collect();
    for (i, a) in faces.iter().enumerate() {
        let hi = a.hi + Vec3::splat(GAP);
        let lo = a.lo - Vec3::splat(GAP);
        for (j, b) in faces.iter().enumerate().skip(i + 1) {
            if b.lo.y > hi.y {
                break;
            }
            if b.lo.x > hi.x || b.lo.z > hi.z || b.hi.x < lo.x || b.hi.z < lo.z {
                continue;
            }
            let (u, v) = (root(&mut parent, i), root(&mut parent, j));
            if u != v && a.touches(b) {
                parent[u.max(v)] = u.min(v);
            }
        }
    }
    let mut groups = BTreeMap::new();
    for (i, f) in faces.iter().enumerate() {
        let (count, lo, hi) = groups
            .entry(root(&mut parent, i))
            .or_insert((0, f.lo, f.hi));
        *count += 1;
        *lo = lo.min(f.lo);
        *hi = hi.max(f.hi);
    }
    let body = *groups.iter().max_by_key(|(_, g)| g.0).unwrap().0;
    for (&i, &(count, lo, hi)) in &groups {
        if i != body {
            eprintln!(
                "{} · {label} · parte {} · {count} triângulos · centro {:.3} m",
                model.id,
                faces[i].part,
                (lo + hi) * 0.5
            );
        }
    }
    groups.len() - 1
}

fn main() {
    let requested: Vec<_> = std::env::args().skip(1).collect();
    let roster = PLANT_IDS.into_iter().chain(ZOMBIE_IDS);
    for id in &requested {
        assert!(
            roster.clone().any(|s| s == id),
            "Personagem desconhecido: {id}"
        );
    }
    let mut poses = 0;
    let mut loose = 0;
    for id in roster.filter(|id| requested.is_empty() || requested.iter().any(|s| s == id)) {
        let model = actor(id);
        let mut inspect = |label, state| {
            loose += check(&model, &state, label);
            poses += 1;
        };
        let base = State {
            attack_side: 1.,
            ..Default::default()
        };
        inspect("repouso", base);
        inspect(
            "preparo",
            State {
                windup: 0.97,
                ..base
            },
        );
        inspect("golpe", State { attack: 1., ..base });
        inspect(
            "corrida",
            State {
                movement: 1.,
                running: 1.,
                forward: 1.,
                strafe: 0.23,
                turn: 0.15,
                step_length: 1.35,
                ..base
            },
        );
        inspect("impacto", State { hurt: 0.9, ..base });
        inspect("vitória", State { result: 1., ..base });
        inspect(
            "derrota",
            State {
                result: -1.,
                ..base
            },
        );
        if PLANT_IDS.contains(&id) || UNDEAD_WEAPON_IDS.contains(&id) {
            inspect("Surto", State { surge: 1., ..base });
        }
        if matches!(
            id,
            "sucata" | "almirante" | "matriarca" | "faroleiro" | "maquinista" | "cacau"
        ) {
            inspect("transformação", State { form: 2., ..base });
        }
    }
    println!("{poses} poses verificadas · {loose} componentes separados");
    assert_eq!(loose, 0, "Confira os componentes indicados acima.");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distinguish_nearby_skin_from_floating_and_coplanar_details() {
        let skin = Triangle::new(0, [Vec3::ZERO, Vec3::X, Vec3::Y]);
        let mark = |p: Vec3| Triangle::new(1, [p, p + Vec3::X * 0.02, p + Vec3::Y * 0.02]);
        assert!(skin.touches(&mark(Vec3::new(0.3, 0.3, 0.004))));
        assert!(!skin.touches(&mark(Vec3::new(0.3, 0.3, 0.012))));
        assert!(!skin.touches(&mark(Vec3::new(0.8, 0.8, 0.))));
    }
}
