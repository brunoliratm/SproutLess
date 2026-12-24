//! Each pair starts with the same map, actor, target, sight line and cooldown.
//! Only the history presented through the normal perception path varies.
use super::{tests::game, *};
use crate::tactics::line_of_sight;

// Counterfactual for the roster audit only. Compare the same decision
// against the same map, opponents, cover and team reports. The planner is
// read-only and consumes no randomness. Restore the history before moving.
impl Game {
    pub(crate) fn pace_changed_post(
        &mut self,
        z: &Enemy,
        sight: &Awareness,
        victim: Option<Target>,
        spot: Vec3,
    ) -> bool {
        if self.pace_bias(z, sight, victim).abs() <= 0.1 || melee(&z.kind).is_some() {
            return false;
        }
        let post = self.nearest_open(spot, z.d.radius, z.d.height);
        if z.plan.is_some_and(|old| dist(old, post) < 1.) {
            return false;
        }
        let idx = z.ally as usize;
        let history = std::mem::take(&mut self.strategy.pace[idx]);
        let baseline = self.combat_spacing(z, sight, victim);
        self.strategy.pace[idx] = history;
        baseline
            .is_some_and(|(_, p)| dist(self.nearest_open(p, z.d.radius, z.d.height), post) >= 1.)
    }
}

fn observe(g: &mut Game, z: &mut Enemy, distance: f32) {
    g.time += 0.15;
    g.player.pos = Vec3::Z * distance;
    let sight = g.perceive(z, &[Target::Player], 34.);
    g.report_contact(z, &sight);
    z.awareness = sight;
}

fn sample(g: &Game, z: &Enemy) -> f32 {
    g.pace_bias(z, &z.awareness, Some(Target::Player))
}

fn witness(g: &Game) -> Enemy {
    let mut z = g.enemies[0].clone();
    z.angle = 0.;
    z.spawn_protection = 0.;
    z
}

#[test]
fn pace_requires_repeated_observations_and_forgets_when_the_player_switches() {
    let mut g = game("equipes");
    let mut z = witness(&g);
    for i in 0..15 {
        observe(&mut g, &mut z, 17. - i as f32 * 0.43);
        if i < 5 {
            assert_eq!(sample(&g, &z), 0.);
        }
    }
    let advance = sample(&g, &z);
    assert!(advance > 0.8, "{advance}");
    let witnessed = z.awareness.clone();
    g.player.bonus_time = 1.;
    observe(&mut g, &mut z, 4.);
    assert!(z.awareness.observed(g.time).is_none());
    assert_eq!(sample(&g, &z), 0.);
    g.player.bonus_time = 0.;
    for i in 0..23 {
        observe(&mut g, &mut z, 9. + i as f32 * 0.45);
    }
    let back = sample(&g, &z);
    assert!(back < -0.65, "{back}");
    assert_eq!(g.pace_bias(&z, &witnessed, Some(Target::Player)), 0.);
    g.time += 14.;
    observe(&mut g, &mut z, 10.);
    observe(&mut g, &mut z, 10.);
    observe(&mut g, &mut z, 10.);
    assert!(z.awareness.observed(g.time).is_some());
    assert_eq!(sample(&g, &z), 0.);
}

#[test]
fn walking_toward_a_stationary_opponent_and_group_sightings_do_not_invent_a_rush() {
    let mut g = game("equipes");
    let mut z = witness(&g);
    for i in 0..16 {
        z.pos.z = i as f32 * 0.52;
        observe(&mut g, &mut z, 16.);
        assert_eq!(sample(&g, &z), 0.);
    }
    let other = g.enemies[1].clone();
    g.time += 0.15;
    g.player.pos.z -= 0.65;
    let sight = g.perceive(&z, &[Target::Player], 34.);
    for observer in [&z, &other, &z, &z] {
        g.report_contact(observer, &sight);
    }
    assert_eq!(g.pace_bias(&z, &sight, Some(Target::Player)), 0.);
    z.awareness = sight;
    for i in 0..14 {
        observe(&mut g, &mut z, 15. - i as f32 * 0.38);
    }
    assert!(sample(&g, &z) > 0.);
    let mut changed = z.awareness.clone();
    g.allies.push(other);
    changed.contact = Some(Target::Ally(0));
    assert_eq!(g.pace_bias(&z, &changed, changed.contact), 0.);
}

#[test]
fn independent_gunners_see_opposite_motion_regardless_of_report_order() {
    for order in [[0, 1], [1, 0]] {
        let mut g = game("equipes");
        let mut pair = [witness(&g), g.enemies[1].clone()];
        pair[1].pos = Vec3::Z * 30.;
        pair[1].angle = std::f32::consts::PI;
        pair[1].spawn_protection = 0.;
        assert_ne!(pair[0].id, pair[1].id);
        for i in 0..15 {
            g.time += 0.15;
            g.player.pos.z = 17. - 0.43 * i as f32;
            for k in order {
                let z = &mut pair[k];
                let a = g.perceive(z, &[Target::Player], 34.);
                g.report_contact(z, &a);
                z.awareness = a;
            }
        }
        let (front, back) = (sample(&g, &pair[0]), sample(&g, &pair[1]));
        assert!(
            front > 0.8 && back < -0.8,
            "order {order:?}, front {front}, back {back}"
        );
    }
}

#[test]
fn combat_reads_a_reversal_through_normal_inputs_without_resetting_the_match() {
    for mode in ["equipes", "infinito"] {
        let mut g = game(mode);
        if mode == "infinito" {
            g.enemies.clear();
            g.add_enemy("arqueiro", Vec3::ZERO);
            g.mission.moving = true;
            g.mission.spawn_in = 60.;
        }
        g.enemies = vec![witness(&g)];
        g.enemies[0].repath = 0.;
        g.player.pos = Vec3::Z * 23.;
        g.player.yaw = 0.;
        g.player.hp_max = 800.;
        g.player.hp = g.player.hp_max;
        // Drive only the player's movement. The NPC is free to choose
        // its own contacts, timings, speed, direction, attacks and skills.
        let replay = std::env::var_os("BROTO_REPLAY").is_some();
        for (steps, forward) in [(120, 0.80), (210, -0.65)] {
            for step in 0..steps {
                g.step(
                    1. / 60.,
                    &Input {
                        forward,
                        ..Default::default()
                    },
                );
                if replay && step % 4 == 3 {
                    let z = &g.enemies[0];
                    println!(
                        "RITMO {}",
                        serde_json::json!({
                            "mode":mode, "forward":forward, "contact":z.awareness.observed(g.time).is_some(),
                            "distance":dist(g.player.pos,z.pos), "bias":sample(&g,z)
                        })
                    );
                }
            }
            let bot = &g.enemies[0];
            let bias = sample(&g, bot);
            println!(
                "{mode} input {forward} at {}m, bias {bias}, contact {:?}, position {:?}",
                g.player.pos.z, bot.target, bot.pos
            );
            assert!(bias * forward.signum() > 0.4);
        }
    }
}

fn distance_after_history(mode: &str, sign: f32, reset: bool) -> (f32, f32) {
    let mut g = game(mode);
    if mode == "infinito" {
        g.enemies.clear();
        g.add_enemy("arqueiro", Vec3::ZERO);
        g.mission.moving = true;
    }
    let mut z = witness(&g);
    // Start just outside each variant's usual firing distance. A horde
    // gunner can stop sooner but won't run backward to reach that band.
    let start = if mode == "infinito" {
        22.6
    } else {
        z.d.range * 0.78 + 1.2
    };
    for i in 0..16 {
        observe(&mut g, &mut z, start + (15. - i as f32) * 0.36 * sign);
    }
    assert!(z.awareness.observed(g.time).is_some());
    if reset {
        g.strategy.pace[0].clear();
    }
    let bias = sample(&g, &z);
    z.target = Some(Target::Player);
    z.tactic = Tactic::Attack;
    z.plan = Some(g.player.pos);
    z.via = None;
    z.cd = 1.5;
    z.wind = 0.;
    z.repath = 0.1;
    z.focus_until = g.time + 1.;
    z.ability = 5.;
    g.enemies = vec![z];
    for _ in 0..42 {
        g.step(1. / 60., &Input::default());
    }
    (bias, dist(g.player.pos, g.enemies[0].pos))
}

#[test]
fn changing_only_history_changes_real_footwork() {
    for mode in ["equipes", "infinito"] {
        let run = |sign, reset| distance_after_history(mode, sign, reset);
        let press = run(1., false);
        let back = run(-1., false);
        let neutral = run(1., true);
        let other = run(-1., true);
        println!("{mode} spacing in metres: approach {press:?}, retreat {back:?}, control {neutral:?}, second control {other:?}");
        assert!((neutral.1 - other.1).abs() < 0.01);
        assert!(press.1 > neutral.1 + 0.25 && back.1 < neutral.1 - 0.25);
    }
}

#[test]
fn cover_considers_a_second_lane_even_when_the_attacker_is_the_loudest_report() {
    let mut g = game("equipes");
    g.enemies.truncate(1);
    let z = witness(&g);
    let primary = Vec3::Z * 10.;
    for x in [-2.62, 2.62] {
        g.world.obstacles.push(Obstacle {
            shape: 0,
            x,
            z: 3.,
            w: 3.12,
            d: 0.46,
            h: 3.,
            base: 0.,
        });
    }
    let cover = |g: &Game| {
        g.tactical_position(&z, primary, Tactic::Cover)
            .expect("safe cover")
    };
    let exposed = |g: &Game, p, q| {
        line_of_sight(
            &g.world.obstacles,
            p + Vec3::Y * z.d.height * 0.68,
            q + Vec3::Y * 1.25,
        )
    };
    let original = cover(&g);
    let other = Vec3::new(-original.x.signum() * 5., 0., 17.5);
    assert!(!exposed(&g, original, primary));
    assert!(exposed(&g, original, other), "{original:?} {other:?}");
    for now in [5., 7., 9.] {
        g.strategy.reports[0].record(primary, now, Some(z.pos));
    }
    for now in [6., 8.] {
        g.strategy.reports[0].record(other, now, Some(z.pos));
    }
    assert_eq!(g.known_route(&z, z.pos, 21.), Some(primary));
    let learned = cover(&g);
    println!("cover before {original:?} with second lane {learned:?}");
    assert!(!exposed(&g, learned, primary) && !exposed(&g, learned, other));
    g.time += HISTORY;
    assert_eq!(cover(&g), original);
}

#[test]
fn old_reports_change_the_watch_but_never_identify_an_unseen_target() {
    let mut g = game("equipes");
    let z = witness(&g);
    g.player.bonus_time = 100.;
    g.strategy.posts = [-1., 1.]
        .map(|x| Post {
            p: Vec3::new(x * 9., 0., -5.),
            cover: true,
            doorway: true,
        })
        .to_vec();
    let watch = |g: &Game| {
        let unseen = g.perceive(&z, &[Target::Player], 34.);
        assert!(unseen.observed(g.time).is_none() && unseen.contact.is_none());
        g.response(&z, &unseen, Tactic::Patrol, Vec3::ZERO)
    };
    assert!(watch(&g).is_none());
    for turn in [-1., 1.] {
        let lane = Vec3::new(10. * turn, 0., 10.);
        for _ in 0..3 {
            g.time += 2.;
            g.player.bonus_time = 0.;
            g.player.pos = lane;
            let mut observer = witness(&g);
            observer.angle = turn * 0.79;
            observer.awareness = g.perceive(&observer, &[Target::Player], 34.);
            g.time += 0.31;
            let sight = g.perceive(&observer, &[Target::Player], 34.);
            g.report_contact(&observer, &sight);
        }
        g.player.bonus_time = 100.;
        let assigned = watch(&g).unwrap();
        assert_eq!(assigned.lane, lane);
        g.player.pos = -lane;
        let hidden = watch(&g).unwrap();
        assert_eq!((hidden.lane, hidden.post), (lane, assigned.post));
        let reports = std::mem::take(&mut g.strategy.reports[0]);
        assert!(watch(&g).is_none());
        g.strategy.reports[0] = reports;
    }
    g.time += HISTORY;
    assert!(watch(&g).is_none());
}
