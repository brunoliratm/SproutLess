//! Rear and side views of the flexible parts, including the two boss stages.
//! Their motion goes through the same spring, pose and GPU buffers as in play.
use super::*;
use crate::{
    paint::around,
    scene::{Backdrop, Figure},
};
use glam::Vec2;

pub(super) fn run(a: &mut App, gl: &Device, path: &Path) -> io::Result<()> {
    let path = path.join("tecidos");
    std::fs::create_dir_all(&path)?;
    let mut movie = BufWriter::new(File::create(path.with_extension("rgb"))?);
    let centre = Vec2::new(640., 360.);
    for (pair, (map, ids)) in [
        ("vila", ["milho", "orquidea"]),
        ("farol", ["capitao", "ilusionista"]),
        ("neve", ["arqueiro", "geada"]),
        ("fungos", ["almirante", "matriarca"]),
        ("farol", ["cebola", "coco"]),
    ]
    .into_iter()
    .enumerate()
    {
        let mut plan = Backdrop {
            map,
            rail: None,
            blur: 4.8,
            tint: 0.26,
            pan: 0.,
            figures: ids
                .into_iter()
                .enumerate()
                .map(|(i, id)| Figure::at(id, 330. + 620. * i as f32, 368., 566., 535., 0.))
                .collect(),
        };
        let ramp = |t: f32| {
            let t = t.clamp(0., 1.);
            t * t * (3. - 2. * t)
        };
        for frame in 0..180 {
            let t = frame as f32 * DT;
            for (i, item) in plan.figures.iter_mut().enumerate() {
                let side = 2. * i as f32 - 1.;
                // Three seconds after the break in stride make it possible to
                // judge the wind separately from the gait and the turn.
                let motion = if pair == 4 {
                    0.
                } else {
                    ramp((t - 0.76) * 2.5) - ramp((t - 2.51) * 3.35)
                };
                item.yaw = side
                    * match pair {
                        0 => 0.22 + 1.56 * ramp((t - 0.58) * 0.45),
                        4 => 0.42 + 0.87 * ramp((t - 2.8) * 0.52),
                        _ => 0.37 + (if i == 0 { 1.89 } else { 2.61 }) * ramp((t - 0.34) * 0.42),
                    };
                let s = &mut item.state;
                s.phase = 1.17 * i as f32;
                s.running = motion;
                s.movement = motion;
                s.forward = motion;
                s.step_length = 0.66;
                s.gait += 13.2 * DT * motion;
                s.turn = side * motion * 0.52;
                s.surge = f32::from(pair == 2) * ramp((t - 4.35) * 1.5);
                s.form = f32::from(pair == 3) * 2. * ramp(t * 0.33);
                s.pop_load = f32::from(item.id == "milho") * ramp((t - 4.50) * 1.2);
                s.glide = f32::from(item.id == "orquidea") * ramp((t - 4.50) * 1.2);
            }
            a.scene.resize(W, H, 2, DT, false);
            a.scene
                .menu(&plan, t, around(640., 360., 1280., 720.), centre, false);
            if matches!(frame, 10 | 47 | 68 | 88 | 114 | 133 | 168) {
                capture::save(gl, W, H, path.join(format!("{pair}-{frame}.png")))?;
            }
            movie.write_all(&capture::rgb(gl, W, H))?;
            assert_eq!(unsafe { gl.get_error() }, glow::NO_ERROR);
        }
    }
    movie.flush()
}
