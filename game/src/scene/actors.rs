//! Character placement and shadow rendering use the same articulated pose.
use super::*;
use broto_sim::{space, Enemy};

fn exposure(game: &Game, pos: Vec3, reduced: bool) -> f32 {
    if reduced {
        0.15
    } else if game.world.rooms.iter().any(|room| room.inside(pos)) {
        0.28
    } else {
        1.
    }
}

pub(super) struct Stride {
    flex: broto_cast::FlexMotion,
    last: Vec3,
    yaw: f32,
    velocity: Vec3,
    lag_velocity: Vec3,
    anim_time: f32,
    landing_impact: f32,
    feet: [PlantedFoot; 2],
    untracked: ObservedGait,
    winding: bool,
    last_attack: f32,
    bite: BiteMotion,
    s: State,
}
#[derive(Clone, Copy, Default)]
struct PlantedFoot {
    anchor: Option<Vec3>,
    previous: Option<Vec3>,
    swinging: bool,
}
impl PlantedFoot {
    fn target(&mut self, nominal: Vec3, swing: f32, reach: f32, resting: bool) -> Vec3 {
        let goal = if swing == 0. || resting {
            if self.swinging {
                // A halted stride sets the raised shoe down where it was.
                // A completed stride plants at its new nominal contact.
                self.anchor = if resting { self.previous } else { None };
            }
            self.swinging = false;
            let anchor = self.anchor.get_or_insert(nominal);
            // Leave the shoe on the terrain unless a sharp turn, collision
            // or direction reversal would extend the leg too far.
            *anchor = nominal + (*anchor - nominal).clamp_length_max(reach);
            *anchor
        } else {
            self.swinging = true;
            let p = (swing / 0.38).clamp(0., 1.);
            if p == 1. {
                self.anchor = None;
            }
            let release = p * p * (3. - 2. * p);
            self.anchor.map_or(nominal, |anchor| {
                nominal + (anchor - nominal).clamp_length_max(reach) * (1. - release)
            })
        };
        self.previous = Some(goal);
        goal
    }
}
// A guest receives positions but no GroundGait. The local player's first
// person bob and audio also have their own clock. Derive a body phase from
// distance in both cases, counting repeated frames only once.
#[derive(Clone, Copy, Default)]
struct ObservedGait {
    phase: f32,
    step: f32,
    grounded: bool,
    elapsed: f32,
}

impl ObservedGait {
    fn advance(
        &mut self,
        delta: f32,
        dt: f32,
        grounded: bool,
        height: f32,
        speed: f32,
        state: &mut State,
    ) {
        if dt > 0. {
            if grounded && self.grounded {
                self.elapsed += dt;
                if delta > 0.00005 {
                    // Prefer the simulation's velocity. A snapshot can cover
                    // two frames now, three frames next, at constant speed.
                    let speed = if speed > 0.01 {
                        speed
                    } else {
                        delta / self.elapsed.min(0.09).max(dt)
                    };
                    let direction = Vec3::new(state.strafe, 0., state.forward);
                    self.step =
                        broto_sim::ground_step_length(height, state.running, direction, speed);
                    self.phase = (self.phase + PI * delta / self.step).rem_euclid(2. * PI);
                    self.elapsed = 0.;
                }
            } else {
                self.elapsed = 0.;
            }
            self.grounded = grounded;
        }
        state.gait = self.phase;
        state.step_length = self.step.max(0.20);
    }
}

#[derive(Clone, Copy, Default)]
pub(super) struct LocalStride {
    last: Option<Vec3>,
    direction: Vec3,
    movement: f32,
    phase: ObservedGait,
    feet: [PlantedFoot; 2],
}

fn plant_feet(
    feet: &mut [PlantedFoot; 2],
    model: &Model,
    state: &mut State,
    frame: (Vec3, Quat),
    height: f32,
    time: f32,
) {
    let Some(contacts) = model.ground_feet(time, state) else {
        *feet = Default::default();
        state.ankles = [None; 2];
        return;
    };
    let (pos, orientation) = frame;
    let center = space::flat(pos);
    for ((foot, contact), goal) in feet.iter_mut().zip(contacts).zip(&mut state.ankles) {
        let nominal = center + orientation * contact.position;
        let target = foot.target(
            nominal,
            contact.swing,
            0.14 * height,
            state.movement < 0.035,
        );
        *goal = Some(orientation.inverse() * (target - center));
    }
}

impl LocalStride {
    fn sample(
        &mut self,
        p: &broto_sim::Player,
        model: &Model,
        state: &mut State,
        time: f32,
        dt: f32,
    ) {
        let rotation = Quat::from_rotation_y(PI - p.yaw);
        let mut delta = space::flat(p.pos - self.last.replace(p.pos).unwrap_or(p.pos));
        let teleported = delta.length() >= 1.8 && delta.length() > 18. * dt;
        if teleported {
            *self = Self {
                last: Some(p.pos),
                ..Self::default()
            };
            delta = Vec3::ZERO;
        }
        let forced = p.dash > 0. || p.tow_left > 0. || p.impulse.moving();
        let grounded = p.grounded && !forced && !p.stance.active();
        // The host sends the velocity after collision resolution. It
        // remains valid on render frames between position snapshots.
        let velocity = if teleported || forced {
            Vec3::ZERO
        } else {
            space::flat(p.velocity)
        };
        if dt > 0. {
            let drive = rotation.inverse() * velocity / velocity.length().max(0.75);
            // Pass through a neutral stance when A/D reverses. Normalising
            // after the blend would flip the whole pose in a single frame.
            self.direction = self.direction.lerp(drive, 1. - (-dt * 12.).exp());
            self.movement += (drive.length() - self.movement) * (1. - (-dt * 16.).exp());
        }
        state.strafe = self.direction.x;
        state.forward = self.direction.z;
        state.movement = self.movement;
        self.phase.advance(
            delta.length(),
            dt,
            grounded,
            model.size.y,
            velocity.length(),
            state,
        );
        if grounded {
            plant_feet(
                &mut self.feet,
                model,
                state,
                (p.pos, rotation),
                model.size.y,
                time,
            );
        } else {
            self.feet = Default::default();
            state.ankles = [None; 2];
        }
    }
}

impl Stride {
    fn new(z: &Enemy, time: f32) -> Self {
        let (phase, step_length, running) = z.gait().unwrap_or_else(|| {
            (
                z.phase.rem_euclid(2. * PI),
                z.step_length(0., Vec3::Z, 1.4),
                0.,
            )
        });
        Self {
            last: z.pos,
            flex: Default::default(),
            yaw: z.angle,
            velocity: Vec3::ZERO,
            lag_velocity: Vec3::ZERO,
            anim_time: time,
            landing_impact: 0.,
            feet: [PlantedFoot::default(); 2],
            untracked: ObservedGait {
                phase,
                step: step_length,
                ..Default::default()
            },
            winding: false,
            last_attack: 0.,
            bite: BiteMotion::default(),
            s: State {
                form: z.form as f32,
                phase: z.phase,
                gait: phase,
                step_length,
                running,
                attack_side: if z.phase.sin() >= 0. { 1. } else { -1. },
                ranged: z.d.shot.is_some()
                    || (z.hero.is_some() && broto_sim::melee(&z.kind).is_none()),
                airborne: if z.d.fly || z.grounded() { 0. } else { 1. },
                ..Default::default()
            },
        }
    }
    fn sample(&mut self, z: &Enemy, dt: f32) {
        if self.s.dead > 0. && z.death <= 0. {
            *self = Self::new(z, self.anim_time);
        }
        let displacement = z.pos - self.last;
        let travelled = space::flat(displacement);
        let distance = travelled.length();
        let angle = z.angle - self.yaw;
        self.last = z.pos;
        self.yaw = z.angle;
        let s = &mut self.s;
        let amount = dt * if z.d.boss { 2.5 } else { 3.8 };
        s.form += (z.form as f32 - s.form).clamp(-amount, amount);
        let gait = z.gait();
        if let Some((phase, step_length, running)) = gait {
            s.gait = phase;
            s.step_length = step_length;
            s.running = running;
        }
        s.dead = (z.death / 0.49).clamp(0., 1.);
        s.hurt = (z.hit / 0.145).clamp(0., 1.);
        if dt <= 0. {
            return;
        }
        // NPC arcs begin and end at floor level (y = 0), including the
        // bosses' scripted leaps. Their vertical velocity is not always
        // populated, so measure the motion of the body itself.
        let airborne = !z.d.fly && !z.grounded();
        if !airborne && displacement.y.abs() > 0.04 {
            self.feet = [PlantedFoot::default(); 2];
            s.ankles = [None; 2];
        }
        let teleported = !z.impulse.moving() && distance >= 1.8 && distance / dt > 18.;
        if teleported {
            self.flex = Default::default();
        }
        let landed = !airborne && !z.d.fly && s.airborne > 0.;
        let vertical_speed = displacement.y / dt;
        let jump_weight = 1. - (-dt * 32.).exp();
        if teleported || z.d.fly {
            self.feet = [PlantedFoot::default(); 2];
            s.ankles = [None; 2];
            s.airborne = if airborne { 1. } else { 0. };
            s.jump = 0.;
            self.landing_impact = 0.;
            s.landing = 0.;
        } else if airborne {
            s.airborne += (1. - s.airborne) * jump_weight;
            s.jump += ((vertical_speed / 10.).clamp(-1., 1.) - s.jump) * jump_weight;
            self.landing_impact = 0.;
        } else {
            if landed {
                self.landing_impact = (-vertical_speed / 10.).max(-s.jump).clamp(0.25, 1.);
            }
            s.airborne = 0.;
            s.jump = 0.;
        }
        s.landing += (self.landing_impact - s.landing) * jump_weight;
        self.landing_impact = (self.landing_impact - dt * 3.5).max(0.);
        let new_attack = z.attack > self.last_attack;
        // Between grains, wind counts down to the next release. Starting
        // a second full wind-up here would mask the previous recoil.
        let burst = z.attack > 0. && matches!(z.kind.as_str(), "milho" | "cacau");
        let winding = z.wind > 0. && z.frozen <= 0. && z.death <= 0. && !burst;
        if z.hero.is_some() && broto_sim::melee(&z.kind).is_some() {
            // A distant character may be culled for the entire wind-up.
            // Sample the actual swing side even on the first visible frame.
            s.attack_side = if z.melee_side { 1. } else { -1. };
        } else if (winding && !self.winding)
            || (burst && new_attack && self.last_attack > 0.)
            // A remote player can release without an AI wind-up. Latch the
            // same side for the articulated mouth and the departing ray.
            || (z.bot_plant && new_attack && !self.winding && !winding)
        {
            s.attack_side = -s.attack_side;
        }
        self.winding = winding;
        self.last_attack = z.attack;
        s.attack = if z.frozen <= 0. && z.death <= 0. && (new_attack || s.attack > 0.) {
            z.attack
        } else {
            0.
        };
        s.boss_melee = z.boss_melee;
        s.combo_step = z.combo_attack_step();
        let rest = (z.combo_recovery() / 0.34).clamp(0., 1.) * (1. - z.attack);
        s.catch_breath += (rest - s.catch_breath) * (1. - (-dt * 9.).exp());
        s.windup = if winding {
            let duration = if z.boss_melee {
                z.melee_windup()
            } else {
                (z.d.windup
                    + if z.d.boss && z.d.shot.is_some() {
                        0.1 * z.form as f32
                    } else {
                        0.
                    })
                .max(0.001)
            };
            (1. - z.wind / duration).clamp(0., 1.)
        } else if s.attack > 0. || z.death > 0. {
            0.
        } else {
            (s.windup - dt * 8.).max(0.)
        };
        s.aim = f32::from(z.scope.unwrap_or_default()) / 255.;
        let (pitch, yaw) = z.aim_angles();
        let amount = 1. - (-dt * 22.).exp();
        s.aim_pitch += (pitch - s.aim_pitch) * amount;
        s.aim_yaw += (yaw - s.aim_yaw) * amount;
        s.grounded_pose = z.stance.amount();
        s.base_turn = z.stance.base_yaw - z.angle;
        // Special actions have their own envelope, distinct from gun wind-up.
        // Keep the release smooth when a charge is cancelled or the cable lets go.
        let power_weight = 1. - (-dt * 24.).exp();
        let load = if z.kind == "milho" && z.pop_prepare > 0. {
            (1. - z.pop_prepare / broto_sim::MILHO_PREPARE).clamp(0., 1.)
        } else {
            0.
        };
        s.pop_load += (load - s.pop_load) * power_weight;
        s.pop_burst = if z.kind == "milho" && z.bonus_time > 0. {
            (1. - (broto_sim::MILHO_AFTER - z.bonus_time) / 0.24).clamp(0., 1.)
        } else {
            0.
        };
        let glide = if z.kind == "orquidea" && z.hp > 0. {
            z.glide
        } else {
            0.
        };
        s.glide += (glide - s.glide).clamp(-dt * 6.5, dt * 7.5);
        let tow = z
            .tow_target
            .filter(|_| z.kind == "mergulhador" && z.tow_left > 0.);
        s.tow += (f32::from(tow.is_some()) - s.tow) * power_weight;
        if let Some(target) = tow {
            let offset = target - z.pos;
            let yaw = offset.x.atan2(offset.z) - z.angle - s.tow_yaw;
            s.tow_yaw += yaw.sin().atan2(yaw.cos()) * power_weight;
            s.tow_yaw = s.tow_yaw.sin().atan2(s.tow_yaw.cos());
        } else {
            s.tow_yaw *= 1. - power_weight;
        }
        let view = Vec3::new(self.yaw.sin(), 0., self.yaw.cos());
        let lateral = Vec3::new(view.z, 0., -view.x);
        let impulse = z.impulse.reaction();
        s.impulse = Vec3::new(lateral.dot(impulse), 0., view.dot(impulse));
        // Stunned bodies still follow arcs under gravity, but cancel attack
        // preparation and keep voluntary locomotion frozen.
        if z.frozen > 0. {
            self.untracked.grounded = false;
            self.velocity = Vec3::ZERO;
            self.lag_velocity = Vec3::ZERO;
            return;
        }
        self.anim_time += dt;
        // Measure the distance actually covered, including steering and
        // collision resolution. Do not animate a blocked NPC from its wish.
        let weight = 1. - (-dt * 16.).exp();
        let velocity = if teleported {
            Vec3::ZERO
        } else if z.impulse.moving() {
            // A taut cable can move an actor much faster than it can run.
            space::flat(z.velocity)
        } else {
            travelled / dt
        };
        if teleported {
            self.velocity = Vec3::ZERO;
            self.lag_velocity = Vec3::ZERO;
            s.forward = 0.;
            s.strafe = 0.;
            s.movement = 0.;
            if gait.is_none() {
                s.running = 0.;
            }
            s.turn = 0.;
        }
        self.velocity = self.velocity.lerp(velocity, weight);
        self.lag_velocity = self.lag_velocity.lerp(velocity, 1. - (-dt * 4.5).exp());
        let lag = (self.velocity - self.lag_velocity) / 2.5;
        s.motion_lag = Vec3::new(lateral.dot(lag), 0., view.dot(lag)).clamp_length_max(1.);
        // A position snapshot can be followed by several identical frames.
        // Average the velocity before normalizing so those frames do not
        // turn a steady sideways stride into a weak forward shuffle.
        let observed = if gait.is_none() {
            self.velocity
        } else {
            velocity
        };
        let speed = observed.length();
        let drive = observed / speed.max(0.75);
        let lean = 1. - (-dt * 12.).exp();
        s.forward += (view.dot(drive) - s.forward) * lean;
        s.strafe += (lateral.dot(drive) - s.strafe) * lean;
        let turn = if teleported {
            0.
        } else {
            (angle.sin().atan2(angle.cos()) / (dt * 4.9)).clamp(-1., 1.)
        };
        s.turn += (turn - s.turn) * weight;
        let pivot = turn.abs() * (1. - speed / 0.7).max(0.);
        let moving = (speed / 0.75).clamp(0., 1.).max(0.40 * pivot);
        s.movement += (moving - s.movement) * weight;
        // The actual locomotion phase comes from each simulation tick. This
        // renderer only smooths the pose envelope and inertia; rendering on
        // a different frame rate cannot change contact times.
        if gait.is_none() {
            let run = z.running.max((speed - 3.8) / 3.4).clamp(0., 1.)
                * s.forward.max(0.)
                * (speed / 3.).min(1.);
            s.running += (run - s.running) * weight;
            let grounded = !airborne && !teleported && !z.impulse.moving() && !z.d.fly;
            self.untracked.advance(
                distance,
                dt,
                grounded,
                z.d.height,
                space::flat(z.velocity).length(),
                s,
            );
        }
    }
    fn ground_feet(&mut self, z: &Enemy, model: &Model) {
        if z.impulse.moving() {
            self.feet = [PlantedFoot::default(); 2];
            self.s.ankles = [None; 2];
            return;
        }
        plant_feet(
            &mut self.feet,
            model,
            &mut self.s,
            (z.pos, Quat::from_rotation_y(z.angle)),
            z.d.height,
            self.anim_time,
        );
    }
}
pub(super) struct LocalBody {
    pub(super) pose: Pose,
    pub(super) transform: Mat4,
    pub(super) muzzle: Vec3,
}

pub(super) struct Body<'a> {
    z: &'a Enemy,
    pose: Pose,
    transform: Mat4,
    visible: bool,
}
impl Body<'_> {
    fn palette(&self, now: f32) -> (Vec3, Vec3) {
        let z = self.z;
        if z.conditions.pollen_until > now && (z.frozen > 0. || z.slow > 0.) {
            (Vec3::new(0.91, 0.75, 1.), Vec3::new(0.10, 0.04, 0.16))
        } else if z.conditions.slip_until > now {
            (Vec3::ONE, Vec3::new(0.075, 0.04, 0.))
        } else if z.frozen > 0. || (z.conditions.ice_until > now && z.slow > 0.) {
            (Vec3::new(0.35, 0.8, 1.), Vec3::new(0.1, 0.38, 0.54))
        } else if z.burn > 0. {
            (Vec3::new(1., 0.69, 0.4), Vec3::new(0.22, 0.025, 0.))
        } else if z.conditions.crown_acid_until > now {
            (Vec3::new(0.83, 1., 0.59), Vec3::new(0.08, 0.12, 0.))
        } else if z.poison > 0. {
            (Vec3::new(0.81, 0.64, 1.), Vec3::new(0.085, 0., 0.15))
        } else if z.spawn_protection > 0. {
            (Vec3::new(1., 0.93, 0.69), Vec3::new(0.24, 0.145, 0.04))
        } else if z.shield > 0. {
            (Vec3::new(0.71, 0.95, 1.), Vec3::new(0.03, 0.13, 0.2))
        } else if z.hidden() {
            (Vec3::new(0.69, 0.38, 0.88), Vec3::new(0.14, 0.035, 0.14))
        } else {
            (Vec3::ONE, Vec3::ZERO)
        }
    }
}
pub(super) fn shield_lift(game: &Game, id: u64, friendly: bool, reduced: bool) -> f32 {
    let Some(leaf) = game.hand_shield(id, friendly) else { return 0. };
    if reduced { return f32::from(leaf.raised); }
    let t = (leaf.projection * if leaf.forge { 1.5 } else { 1.9 }).min(1.);
    t * t * (3. - 2. * t)
}

fn actor_surge(z: &Enemy, reduced: bool) -> f32 {
    if z.hp > 0. && z.death <= 0. && !z.hidden() && !z.buried() && z.burrow <= 0. {
        surge_amount(&z.kind, z.surge.remaining, reduced)
    } else {
        0.
    }
}

/// The visual pivot stays over the soles. With a wall behind the feet the
/// character buckles in place rather than rotating through the wall.
fn slipping(game: &Game, at: Vec3, yaw: Quat, amount: f32, height: f32, side: f32) -> (Quat, Vec3) {
    if amount <= 0. {
        return (yaw, at);
    }
    let rear = yaw * Vec3::NEG_Z;
    let clearance = space::wall_distance(
        &game.world.obstacles,
        at + Vec3::Y * 0.62,
        rear,
        height,
        0.31,
    );
    let lean = amount * (clearance / height.max(0.1)).clamp(0., 1.);
    let tilt = Quat::from_rotation_z(0.14 * side * amount) * Quat::from_rotation_x(-1.23 * lean);
    let lift = height * (0.105 * lean + 0.023 * amount);
    (yaw * tilt, at + Vec3::Y * lift)
}

// A wind-up direction is a pose hint. Only the actor's own contact event
// can stop the leaves on a body, even if a LAN proxy still reports wind-up.
#[derive(Clone, Copy, Default)]
pub(super) struct BiteMotion {
    preparation: Option<Vec3>,
    contact: Option<Vec3>,
    fresh_contact: bool,
}

impl BiteMotion {
    pub(super) fn step(
        &mut self,
        events: &[Event],
        actor: u64,
        winding: bool,
        recovering: bool,
        focus: impl FnOnce() -> Option<Vec3>,
    ) {
        let hit = events
            .iter()
            .find(|e| e.kind == "bite" && e.actor == Some(actor));
        self.fresh_contact = hit.is_some();
        if let Some(hit) = hit {
            self.contact = Some(hit.b);
            self.preparation = None;
        } else if winding {
            self.contact = None;
            // Keep the last direction if the enemy ducks away. The stem
            // retracts along that path, with an empty snap on release.
            self.preparation = focus().or(self.preparation);
        } else if !recovering {
            *self = Self::default();
        }
    }

    fn apply(&self, state: &mut State, transform: Mat4) {
        // A new hit may arrive before the LAN pose. The contact retained
        // through cooldown only guides retraction, never a second lunge.
        if self.fresh_contact && (state.windup > 0. || state.attack <= 0.) {
            state.windup = 0.;
            state.attack = 1.;
        } else if state.windup > 0. {
            // The LAN proxy can still carry recoil from the last swing.
            state.attack = 0.;
        }
        state.bite_point = self
            .contact
            .or(self.preparation)
            .map(|at| transform.inverse().transform_point3(at));
        state.bite_missed = self.contact.is_none() && state.attack > 0.;
    }
}

impl Scene {
    pub(super) fn local_body(
        &mut self,
        game: &Game,
        weapon_state: &State,
        dt: f32,
        reduced: bool,
        husks_only: bool,
    ) -> LocalBody {
        let p = &game.player;
        let rotation = Quat::from_rotation_y(PI - p.yaw);
        let actor = &self.cast[&game.hero.id][&game.config.skin];
        let slip = if husks_only || reduced {
            0.
        } else {
            p.conditions.slip(game.time)
        };
        let (rotation, pos) = slipping(game, p.pos, rotation, slip, 1.9, 1.);
        let transform = Mat4::from_rotation_translation(rotation, pos);
        let mut state = State {
            ranged: !weapon_state.melee,
            special: p.skill,
            attack: p.kick,
            hurt: (p.hurt / 0.48).clamp(0., 1.),
            running: p.sprint,
            aim_pitch: p.pitch,
            aim_yaw: 0.,
            grounded_pose: p.stance.amount(),
            base_turn: p.stance.base_yaw - (PI - p.yaw),
            jump: (p.vy / 9.).clamp(-1., 1.),
            impulse: Vec3::new(-weapon_state.impulse.x, 0., weapon_state.impulse.z),
            tow_yaw: -weapon_state.tow_yaw,
            ..*weapon_state
        };
        self.motion
            .walk
            .sample(p, &actor.model, &mut state, game.scene_time(), dt);
        if game.hero.id == "ninja" {
            // The camera and the remote rig must agree on the active hand and
            // the instant the blade reaches its target, even at Surge speed.
            state.windup = if state.swing < 1. { state.swing } else { 0. };
            state.attack = p.swing.recovery();
        }
        if game.hero.id == "dioneia" {
            let swing = p.swing;
            state.windup = if state.swing < 1. { state.swing } else { 0. };
            state.attack = if state.swing >= 1. {
                (1. - (swing.elapsed - swing.impact) * 4.).max(0.)
            } else {
                0.
            };
            self.motion.bite.apply(&mut state, transform);
        }
        state.sway = Some(self.local_flex.step(
            game.scene_time(),
            dt,
            PI - p.yaw,
            &state,
            exposure(game, p.pos, reduced),
        ));
        let pose = if husks_only {
            actor.model.husk_pose(game.scene_time(), &state)
        } else {
            actor.model.pose(game.scene_time(), &state)
        };
        if game.vanguard.hives.iter().any(|h| h.recipient == 0) {
            if let Some(back) = actor.model.hive_mount(&pose) {
                self.effects.props.set_hive_mount(0, transform * back);
            }
        }
        // Contact attacks have no muzzle. A weapon pushed into cover
        // must still launch on the safe side of that obstacle.
        let muzzle = if pose.muzzle == Vec3::ZERO {
            game.eye()
        } else {
            transform.transform_point3(pose.muzzle)
        };
        let muzzle = if space::visible_segment(&game.world.obstacles, game.eye(), muzzle, 0.) {
            muzzle
        } else {
            game.eye()
        };
        LocalBody {
            pose,
            transform,
            muzzle,
        }
    }

    // Solve each pose once. The same muzzle, shadow and lit body must
    // agree even while the character turns or changes equipment.
    pub(super) fn spear_out(&self, owner: u64, events: &[Event]) -> bool {
        self.effects.props.tether_rendering(owner)
            || events.iter().any(|e| {
                e.actor == Some(owner) && matches!(e.style.as_str(), "tether_wall" | "tether_pull")
            })
    }

    pub(super) fn poses<'a>(
        &mut self,
        game: &'a Game,
        dt: f32,
        reduced: bool,
        events: &[Event],
    ) -> Vec<Body<'a>> {
        for ghost in &game.artifacts.ghosts {
            self.require("pitaya", ghost.skin(game));
        }
        self.effects.props.begin_poses();
        let mut bodies = Vec::with_capacity(game.allies.len() + game.enemies.len());
        self.strides
            .retain(|id, _| game.allies.iter().chain(&game.enemies).any(|z| z.id == *id));
        let shadows = self.quality > 0 && self.budget.scale() >= 0.75;
        for z in game.allies.iter().chain(&game.enemies) {
            if z.burrow > 0. || z.buried() || z.death > 0.49 || (!z.ally && z.hidden()) {
                self.strides.remove(&z.id);
                continue;
            }
            let track = self
                .strides
                .entry(z.id)
                .or_insert_with(|| Stride::new(z, game.scene_time() - dt));
            track.sample(z, dt);
            let human = game.is_human_id(z.id);
            if z.frozen <= 0. {
                track.s.special = if human { z.special } else { z.bot_skill_pose() };
            }
            // A hidden interval can contain the end of one swing and the
            // start of the next. Update contact before camera culling.
            if z.kind == "dioneia" {
                if z.hp <= 0. || z.death > 0. {
                    track.bite = BiteMotion::default();
                } else {
                    track
                        .bite
                        .step(events, z.id, z.wind > 0., z.attack > 0., || {
                            game.bot_bite_focus(z)
                        });
                }
            }
            let (proj, d) = self.camera.project(z.center());
            let pad = z.d.height / d.max(0.1);
            let visible = !self.motion.spectator.is_some_and(|s| s.inside_body(z))
                && d >= -z.d.radius
                && (proj.x - 0.5).abs() <= 0.5 + pad
                && (proj.y - 0.5).abs() <= 0.5 + pad;
            let throw = (z.kind == "bomba")
                .then(|| {
                    game.fields.iter().find(|f| {
                        f.kind == "keg"
                            && f.thrown.is_some()
                            && f.owner == z.id
                            && f.max - f.life < broto_sim::KEG_RELEASE + 0.42
                    })
                })
                .flatten();
            if !visible
                && (!shadows || self.camera.eye.distance(z.pos) > 16.)
                && !events.iter().any(|e| e.actor == Some(z.id))
                && throw.is_none()
                && z.tow_target.is_none()
            {
                track.feet = [PlantedFoot::default(); 2];
                continue;
            }
            self.require(&z.kind, z.skin);
            let actor = &self.cast[&z.kind][&z.skin];
            let spear =
                z.kind == "mergulhador" && (z.tow_target.is_some() || self.spear_out(z.id, events));
            let track = self.strides.get_mut(&z.id).unwrap();
            if z.frozen <= 0. && actor.model.flexible() {
                track.s.sway = Some(track.flex.step(
                    track.anim_time,
                    dt,
                    z.angle,
                    &track.s,
                    exposure(game, z.pos, reduced),
                ));
            }
            track.ground_feet(z, &actor.model);
            let mut state = track.s;
            if human {
                state.attack_side = if z.melee_side { 1. } else { -1. };
            }
            state.reduced_motion = reduced;
            state.surge = actor_surge(z, reduced);
            state.detached_harpoon = spear;
            state.equipment_charge = z.gauge.heat.max(z.gauge.pressure as f32 * 0.5);
            state.ability_pose = game.vanguard_action(z.id);
            state.shield_lift = shield_lift(game, z.id, z.ally, reduced);
            if let Some(f) = throw {
                let age = f.max - f.life;
                let delay = broto_sim::KEG_RELEASE;
                if age < delay {
                    state.windup = (age / delay).clamp(0., 1.);
                    state.attack = 0.;
                } else {
                    state.windup = 0.;
                    state.attack = (1. - (age - delay) / 0.42).max(0.);
                }
            }
            if let Some(result) = game.over.as_ref().filter(|o| !o.draw) {
                let elapsed = broto_sim::RESULT_TIME - game.result_left;
                let amount = ((elapsed - z.phase.sin().abs() * 0.15) / 0.48).clamp(0., 1.);
                state.result = if result.won == z.ally {
                    amount
                } else {
                    -amount
                };
            }
            let slip = if z.d.boss || z.death > 0. || !z.grounded() {
                0.
            } else {
                z.conditions.slip(game.time)
            };
            if slip > 0. {
                state.ankles = [None; 2];
                state.landing = state.landing.max(0.68 * slip);
                state.movement *= 1. - slip;
                state.hurt = state.hurt.max(0.55 * slip);
            }
            let time = track.anim_time;
            let dead = state.dead;
            let shrink = 1. - 0.98 * ((dead - 0.54) / 0.46).clamp(0., 1.).powi(2);
            let pos = z.pos - Vec3::Y * dead * dead * 0.33;
            let (orientation, pos) = slipping(
                game,
                pos,
                Quat::from_rotation_y(z.angle),
                slip,
                z.d.height,
                z.phase.sin().signum(),
            );
            let transform =
                Mat4::from_scale_rotation_translation(Vec3::splat(shrink), orientation, pos);
            if z.kind == "dioneia" && z.death <= 0. {
                track.bite.apply(&mut state, transform);
            }
            let pose = actor.model.pose(time, &state);
            if game.vanguard.hives.iter().any(|h| h.recipient == z.id) {
                if let Some(back) = actor.model.hive_mount(&pose) {
                    self.effects.props.set_hive_mount(z.id, transform * back);
                }
            }
            if let Some(at) = pose.shield_socket {
                self.effects.props.set_shield_emitter(z.id, transform.transform_point3(at));
            }
            if pose.muzzle != Vec3::ZERO {
                self.effects
                    .props
                    .set_muzzle(z.id, transform.transform_point3(pose.muzzle));
            }
            if z.d.boss && z.kind == "almirante" && state.form >= 1.5 {
                self.effects
                    .props
                    .set_barrels(z.id, pose.emitters.map(|p| transform.transform_point3(p)));
            }
            if let Some(rotation) = pose.keg_rotation {
                self.effects
                    .props
                    .set_keg_rotation(z.id, orientation * rotation);
            }
            bodies.push(Body {
                z,
                pose,
                transform,
                visible,
            });
        }
        bodies
    }
    pub(super) fn characters(
        &mut self,
        game: &Game,
        bodies: &[Body],
        local: Option<&LocalBody>,
        reduced: bool,
    ) {
        let shadows = self.quality > 0 && self.budget.scale() >= 0.75;
        if shadows {
            self.moving_shadows(bodies, game, local);
        }
        self.world(shadows, Some(game), bodies);
        self.solid.int("paint", i32::from(self.quality > 0));
        self.solid.int("actor", 1);
        self.sentry.draw(&self.solid, game, None);
        // The decoy replays recorded steps, never the live actor's location.
        // Keep its pose out of muzzle and hit registration.
        for ghost in &game.artifacts.ghosts {
            let a = ghost.pose;
            let rig = &self.cast["pitaya"][&ghost.skin(game)];
            let stride = game.scene_time() * 10.;
            let pose = rig.model.pose(
                game.scene_time(),
                &State {
                    movement: a.moving,
                    forward: a.moving,
                    gait: stride,
                    phase: stride,
                    ranged: true,
                    reduced_motion: reduced,
                    ..Default::default()
                },
            );
            let size = Vec3::new(1., 1. - a.crouch * 0.17, 1.);
            let root = Mat4::from_scale_rotation_translation(
                size,
                Quat::from_rotation_y(PI - a.yaw),
                a.pos,
            );
            let fade = (1. - ghost.life / 0.16).clamp(0., 1.);
            let tint = if ghost.friendly {
                Vec3::new(0.60, 0.91, 1.)
            } else {
                Vec3::ONE
            };
            self.solid.float("hitLight", 0.);
            rig.draw_palette(
                &self.solid,
                root,
                &pose,
                tint,
                Vec3::new(0.32, 0.07, 0.22) * fade,
            );
        }
        for body in bodies.iter().filter(|b| b.visible) {
            let (tint, status) = body.palette(game.time);
            self.solid
                .float("hitLight", (body.z.hit / 0.145).clamp(0., 1.).powi(2));
            self.cast[&body.z.kind][&body.z.skin].draw_palette(
                &self.solid,
                body.transform,
                &body.pose,
                tint,
                status,
            );
        }
        if let Some(body) = local {
            let p = &game.player;
            let (tint, status) = if p.shield > 0. {
                (Vec3::new(0.71, 0.95, 1.), Vec3::new(0.03, 0.13, 0.2))
            } else if p.conditions.pollen_until > game.time && p.slow > 0. {
                (Vec3::new(0.91, 0.75, 1.), Vec3::new(0.10, 0.04, 0.16))
            } else if p.conditions.crown_acid_until > game.time {
                (Vec3::new(0.83, 1., 0.59), Vec3::new(0.08, 0.12, 0.))
            } else if p.slow > 0. && p.conditions.ice_until > game.time {
                (Vec3::new(0.55, 0.84, 1.), Vec3::new(0.04, 0.14, 0.20))
            } else {
                (Vec3::ONE, Vec3::ZERO)
            };
            self.solid
                .float("hitLight", (p.hurt / 0.48).clamp(0., 1.).powi(4));
            self.cast[&game.hero.id][&game.config.skin].draw_palette(
                &self.solid,
                body.transform,
                &body.pose,
                tint,
                status,
            );
        }
        self.solid.float("hitLight", 0.);
    }
    pub(super) fn near_depth(&self, depth: &Shader, bodies: &[Body]) {
        // Only large silhouettes save enough fragment work to justify a
        // second draw. Distant actors still get their full colour pass.
        let focal = self.camera.vp.row(1).truncate().length() * self.target.h as f32 * 0.5;
        for b in bodies.iter().filter(|b| b.visible) {
            let distance = self.camera.vp.row(3).dot(b.z.center().extend(1.));
            if b.z.d.height * focal >= 100. * distance {
                self.cast[&b.z.kind][&b.z.skin].draw_depth(depth, "model", b.transform, &b.pose);
            }
        }
    }
    fn moving_shadows(&self, bodies: &[Body], game: &Game, local: Option<&LocalBody>) {
        self.project_shadows(|light| {
            self.sentry.draw(&self.depth, game, Some(light));
            for b in bodies {
                let transform = light * b.transform;
                self.cast[&b.z.kind][&b.z.skin].draw_depth(&self.depth, "mvp", transform, &b.pose);
            }
            if let Some(body) = local {
                let transform = light * body.transform;
                self.cast[&game.hero.id][&game.config.skin].draw_depth(
                    &self.depth,
                    "mvp",
                    transform,
                    &body.pose,
                );
            }
        });
    }

    pub(super) fn project_shadows(&self, draw: impl FnOnce(Mat4)) {
        let env = self.level.as_ref().unwrap();
        let g = &self.g;
        self.mobile_depth.begin();
        unsafe {
            g.enable(gl::DEPTH_TEST);
            g.depth_mask(true);
            g.disable(gl::CULL_FACE);
            g.disable(gl::BLEND);
            g.clear(gl::DEPTH_BUFFER_BIT);
            g.enable(gl::POLYGON_OFFSET_FILL);
            g.polygon_offset(1.2, 1.3);
        }
        self.depth.bind();
        draw(env.light_mat);
        for (i, (mesh, pose)) in env
            .meshes
            .iter()
            .zip(env.world.poses(self.time))
            .enumerate()
        {
            if env.world.casts_shadow(i) && !env.world.is_static(i) {
                self.depth.mat("mvp", env.light_mat * pose);
                mesh.draw();
            }
        }
        unsafe {
            g.disable(gl::POLYGON_OFFSET_FILL);
        }
        self.mobile_depth.end();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bite_contact_belongs_to_one_actor_and_one_swing() {
        let event = Event {
            kind: "bite".into(),
            actor: Some(17),
            b: Vec3::X * 2.,
            ..Default::default()
        };
        let frame = std::slice::from_ref(&event);
        let mut motion = BiteMotion::default();
        motion.step(frame, 0, false, true, || None);
        assert_eq!(motion.contact, None);
        // The event can precede the updated wind-up clock on a LAN proxy.
        motion.step(frame, 17, true, false, || Some(Vec3::Z));
        let mut state = State {
            windup: 0.9,
            ..Default::default()
        };
        motion.apply(&mut state, Mat4::IDENTITY);
        assert_eq!(state.bite_point, Some(event.b));
        assert_eq!((state.windup, state.attack), (0., 1.));
        // Retraction ends before the swing cooldown. Its last frames are idle.
        for attack in [0.4, 0., 0.] {
            motion.step(&[], 17, false, true, || None);
            let mut retract = State {
                attack,
                ..Default::default()
            };
            motion.apply(&mut retract, Mat4::IDENTITY);
            assert_eq!(retract.attack, attack);
            assert_eq!(retract.bite_point, Some(event.b));
        }

        // No model poses while off camera. Even with residual kick through
        // the next wind-up, a miss must not revive the old victim.
        motion.step(&[], 17, true, true, || None);
        state.windup = 0.3;
        motion.apply(&mut state, Mat4::IDENTITY);
        assert_eq!(state.attack, 0.);
        motion.step(&[], 17, false, true, || Some(Vec3::Z));
        state.windup = 0.;
        state.attack = 1.;
        motion.apply(&mut state, Mat4::IDENTITY);
        assert_eq!(state.bite_point, None);
        assert!(state.bite_missed);
    }

    #[test]
    fn bite_miss_keeps_only_the_visual_retraction_path() {
        let mut motion = BiteMotion::default();
        let at = Vec3::new(2., 1., 0.7);
        motion.step(&[], 17, true, false, || Some(at));
        motion.step(&[], 17, true, false, || None);
        motion.step(&[], 17, false, true, || panic!("retarget on miss"));
        let mut state = State {
            attack: 1.,
            ..Default::default()
        };
        motion.apply(&mut state, Mat4::IDENTITY);
        assert_eq!(state.bite_point, Some(at));
        assert!(state.bite_missed);
        motion.step(&[], 17, false, false, || None);
        assert_eq!(motion.preparation, None);
        assert_eq!(motion.contact, None);
    }

    #[test]
    fn surto_usa_tempo_da_simulacao_e_respeita_estado_do_personagem() {
        let mut z = Enemy::default();
        z.kind = "pitaya".into();
        z.hp = 100.;
        z.surge.remaining = 7.;
        assert_eq!(actor_surge(&z, false), 0.);
        assert_eq!(actor_surge(&z, true), 1.);
        z.surge.remaining = 6.5;
        assert_eq!(actor_surge(&z, false), 1.);
        z.frozen = 1.;
        z.surge.remaining = 0.19;
        assert!((actor_surge(&z, false) - 0.5).abs() < 0.001);
        assert_eq!(actor_surge(&z, true), 1.);
        z.surge.remaining = 3.5;
        z.bonus_time = 1.;
        assert_eq!(actor_surge(&z, false), 0.);
        assert_eq!(actor_surge(&z, true), 0.);
        z.bonus_time = 0.;
        z.death = 0.1;
        assert_eq!(actor_surge(&z, false), 0.);
    }

    #[test]
    fn apoio_lateral_local_acompanha_o_piso_a_30_60_e_120_hz() {
        let model = broto_cast::actor("marujo");
        for hz in [30, 60, 120] {
            let mut p = Game::new(Default::default(), 11).player;
            p.yaw = 0.;
            let dt = 1. / hz as f32;
            let mut walk = LocalStride::default();
            let mut state = State::default();
            let rotation = Quat::from_rotation_y(PI);
            let mut previous = [None; 2];
            let mut contacts = 0;
            let mut distance = 0.;
            let mut peak = 0_f32;
            walk.sample(&p, &model, &mut state, 0., dt);
            for n in 1..=hz * 2 {
                let old = state.gait;
                p.velocity = Vec3::X * 6.06;
                p.pos += p.velocity * dt;
                let now = n as f32 * dt;
                walk.sample(&p, &model, &mut state, now, dt);
                distance += (state.gait - old).rem_euclid(2. * PI) / PI;
                let feet = model.ground_feet(now, &state).unwrap();
                for i in 0..2 {
                    if feet[i].swing > 0. {
                        previous[i] = None;
                        continue;
                    }
                    let world = p.pos + rotation * state.ankles[i].unwrap();
                    if let Some(first) = previous[i] {
                        peak = peak.max(world.distance(first));
                    } else {
                        contacts += 1;
                        previous[i] = Some(world);
                    }
                }
            }
            assert!(
                contacts >= 6 && peak < 0.005,
                "{hz} Hz, {contacts} steps, drift {peak}"
            );
            assert!((distance - 7.26).abs() < 0.1, "{hz} Hz, {distance}");
            assert!(state.strafe < -0.99 && state.forward.abs() < 0.001);
            let before = state.strafe;
            p.velocity = -Vec3::X * 6.06;
            p.pos += p.velocity * dt;
            walk.sample(&p, &model, &mut state, 2. + dt, dt);
            assert!(state.strafe > before && state.strafe < 0.);
            assert!(state.forward.abs() < 0.001);
            let still = state.gait;
            p.velocity = Vec3::ZERO;
            for _ in 0..hz {
                walk.sample(&p, &model, &mut state, 3., dt);
            }
            assert_eq!(still, state.gait);
            assert!(state.movement < 0.001);
            p.grounded = false;
            state.airborne = 1.;
            p.pos.x += 0.1;
            walk.sample(&p, &model, &mut state, 4., dt);
            assert_eq!(state.ankles, [None; 2]);
            assert_eq!(still, state.gait);
            p.grounded = true;
            state.airborne = 0.;
            p.pos.x -= 15.;
            p.velocity = -Vec3::X * 6.06;
            walk.sample(&p, &model, &mut state, 5., dt);
            assert_eq!((state.strafe, state.forward, state.movement), (0., 0., 0.));
        }
    }

    #[test]
    fn convidado_mantem_a_passada_entre_pacotes_da_lan() {
        let model = broto_cast::actor("marujo");
        for hz in [60, 120] {
            let mut p = Game::new(Default::default(), 11).player;
            p.yaw = 0.;
            let mut walk = LocalStride::default();
            let mut state = State::default();
            let dt = 1. / hz as f32;
            let mut last = 0;
            let mut steps = 0.;
            walk.sample(&p, &model, &mut state, 0., dt);
            for n in 1..=hz * 2 {
                let packet = n * 45 / hz;
                let before = state.gait;
                if packet > last {
                    p.velocity = Vec3::X * 6.;
                    p.pos += p.velocity / 45.;
                }
                walk.sample(&p, &model, &mut state, n as f32 * dt, dt);
                if packet == last {
                    assert_eq!(state.gait, before);
                }
                if n > hz / 2 {
                    assert!(
                        state.strafe < -0.95 && state.movement > 0.95,
                        "{hz} Hz at {n}, lean {}, weight {}",
                        state.strafe,
                        state.movement
                    );
                }
                steps += (state.gait - before).rem_euclid(2. * PI) / PI;
                last = packet;
            }
            assert!((steps - 7.24).abs() < 0.05, "{hz} Hz, {steps}");
        }
    }

    #[test]
    fn passos_remotos_so_avancam_com_posicoes_novas() {
        let mut z = Enemy::default();
        z.d.height = 1.95;
        let mut track = Stride::new(&z, 0.);
        let dt = 1. / 60.;
        track.sample(&z, dt);
        let mut intervals = 0.;
        for i in 1..=120 {
            let before = track.s.gait;
            if i % 3 == 0 {
                z.pos.x += 0.30;
            }
            track.sample(&z, dt);
            let phase = (track.s.gait - before).rem_euclid(2. * PI);
            if i % 3 != 0 {
                assert_eq!(phase, 0.);
            }
            intervals += phase / PI;
        }
        assert!((7.0..7.5).contains(&intervals), "{intervals}");
        assert!(
            track.s.strafe > 0.9 && track.s.movement > 0.9,
            "strafe {} weight {}",
            track.s.strafe,
            track.s.movement
        );
    }

    #[test]
    fn movimento_observado_e_congelamento() {
        let mut z = Enemy::default();
        z.d.speed = 4.;
        z.d.height = 1.85;
        z.moving = 1.;
        let mut stride = Stride::new(&z, 0.);
        for _ in 0..20 {
            z.pos.z += 0.05;
            stride.sample(&z, 1. / 60.);
        }
        assert!(stride.s.movement > 0.9);
        let before = stride.s.gait;
        let moment = stride.anim_time;
        z.frozen = 1.;
        z.pos.x += 0.08;
        stride.sample(&z, 1. / 30.);
        assert_eq!(stride.s.gait, before);
        assert_eq!(stride.anim_time, moment);
        z.frozen = 0.;
        z.running = 1.;
        for _ in 0..12 {
            z.pos.x += 0.09;
            stride.sample(&z, 1. / 60.);
        }
        assert!(
            stride.s.running < 0.30 && stride.s.strafe > 0.8,
            "run {} strafe {}",
            stride.s.running,
            stride.s.strafe
        );
        for _ in 0..24 {
            z.pos.z += 0.09;
            stride.sample(&z, 1. / 60.);
        }
        assert!(stride.s.running > 0.80 && stride.s.forward > 0.95);
    }

    #[test]
    fn marcha_re_e_virada_sem_movimento_ao_bloquear() {
        let mut z = Enemy::default();
        z.d.height = 1.85;
        z.d.speed = 4.;
        z.running = 1.;
        z.moving = 1.;
        // With the body facing sideways in world space, translate directly
        // away from its facing while the simulation still requests a run.
        z.angle = PI * 0.5;
        let mut stride = Stride::new(&z, 0.);
        for _ in 0..24 {
            z.pos.x -= 0.05;
            stride.sample(&z, 1. / 60.);
        }
        assert!(stride.s.forward < -0.95 && stride.s.strafe.abs() < 0.01);
        assert!(stride.s.running < 0.01);
        let gait = stride.s.gait;
        for _ in 0..40 {
            stride.sample(&z, 1. / 60.);
        }
        assert!(stride.s.movement < 0.01);
        assert_eq!(stride.s.gait, gait);

        // A turn on the spot takes short repositioning steps. A teleport
        // contributes no footstep, movement impulse or turning momentum.
        for _ in 0..16 {
            z.angle += 0.06;
            stride.sample(&z, 1. / 60.);
        }
        assert!(stride.s.turn > 0.5 && stride.s.movement > 0.20);
        assert_eq!(gait, stride.s.gait);
        z.pos.x += 10.;
        stride.sample(&z, 1. / 60.);
        assert_eq!(stride.s.gait, gait);
        assert_eq!(stride.s.movement, 0.);
        assert_eq!(stride.s.motion_lag, Vec3::ZERO);
    }

    #[test]
    fn pe_de_apoio_permanece_no_mundo_durante_frenagem_e_giro() {
        let model = broto_cast::actor("marujo");
        let mut z = Enemy::default();
        z.d.height = 1.85;
        let mut stride = Stride::new(&z, 0.);
        stride.s.gait = 0.20 * (2. * PI);
        stride.s.step_length = 0.64;
        stride.s.forward = 1.;
        stride.s.movement = 1.;
        stride.ground_feet(&z, &model);
        let contact = stride.s.ankles[0].unwrap();

        // The leg's nominal target and facing change, but its world-space
        // position is unchanged until the next swing.
        z.pos.z += 0.035;
        z.angle += 0.12;
        stride.s.movement = 0.78;
        stride.s.forward = 0.8;
        stride.s.turn = 0.5;
        stride.ground_feet(&z, &model);
        let world = z.pos + Quat::from_rotation_y(z.angle) * stride.s.ankles[0].unwrap();
        assert!(contact.distance(world) < 0.0001);

        // Mid-swing it releases the old floor point and can land again.
        stride.s.gait = 0.82 * (2. * PI);
        stride.ground_feet(&z, &model);
        let nominal = model.ground_feet(0., &stride.s).unwrap()[0].position;
        assert!(stride.s.ankles[0].unwrap().distance(nominal) < 0.0001);
        stride.s.airborne = 1.;
        stride.ground_feet(&z, &model);
        assert_eq!(stride.s.ankles, [None, None]);
    }

    #[test]
    fn parada_no_inicio_do_balanco_nao_desloca_o_pe() {
        let mut foot = PlantedFoot::default();
        let contact = Vec3::new(0.2, 0., 0.1);
        assert_eq!(foot.target(contact, 0., 0.26, false), contact);
        let returning = Vec3::new(0.2, 0., 0.25);
        let released = foot.target(returning, 0.13, 0.26, false);
        assert!(released.z > contact.z && released.z < returning.z);
        let resting = foot.target(returning, 0.13, 0.26, true);
        assert!(resting.distance(released) < 0.0001);
        assert_eq!(foot.target(returning, 0.13, 0.26, true), resting);
    }

    #[test]
    fn salto_pausa_e_aterrissagem() {
        let mut z = Enemy::default();
        z.d.speed = 4.;
        z.d.height = 1.85;
        z.moving = 1.;
        let dt = 1. / 60.;
        let mut stride = Stride::new(&z, 0.);
        for _ in 0..10 {
            z.pos.z += 0.05;
            stride.sample(&z, dt);
        }
        let gait = stride.s.gait;
        for i in 1..=8 {
            z.pos.y = i as f32 * 0.12;
            z.pos.z += 0.07;
            stride.sample(&z, dt);
        }
        assert_eq!(stride.s.gait, gait);
        assert!(stride.s.jump > 0.5 && stride.s.airborne > 0.95);
        for _ in 0..6 {
            stride.sample(&z, dt);
        }
        assert!(stride.s.jump.abs() < 0.04 && stride.s.airborne > 0.99);
        let time = stride.anim_time;
        stride.sample(&z, 0.);
        assert_eq!(stride.anim_time, time);
        assert_eq!(stride.s.gait, gait);
        z.frozen = 1.;
        for i in (0..8).rev() {
            z.pos.y = i as f32 * 0.12;
            z.pos.z += 0.07;
            stride.sample(&z, dt);
            if i > 0 {
                assert_eq!(stride.s.gait, gait);
            }
        }
        assert_eq!(stride.anim_time, time);
        assert_eq!(stride.s.airborne, 0.);
        assert_eq!(stride.s.jump, 0.);
        assert!(stride.s.landing > 0.2);

        z.frozen = 0.;
        let contact = stride.s.gait;
        z.pos.z += 0.08;
        stride.sample(&z, dt);
        assert_eq!(stride.s.gait, contact);
        for _ in 0..30 {
            stride.sample(&z, dt);
        }
        assert!(stride.s.landing < 0.01);
    }

    #[test]
    fn golpe_de_planta_mantem_lado_mesmo_sem_ver_a_preparacao() {
        for id in ["pitaya", "vitoria"] {
            let mut z = Enemy::default();
            z.kind = id.into();
            z.hero = broto_sim::data().plants.iter().find(|h| h.id == id);
            assert!(z.hero.is_some());
            z.attack = 1.;
            for side in [false, true] {
                z.melee_side = side;
                let mut stride = Stride::new(&z, 0.);
                stride.sample(&z, 1. / 60.);
                assert_eq!(stride.s.attack_side > 0., side);
            }
        }
    }

    #[test]
    fn voador_nao_tem_aterrissagem() {
        let mut z = Enemy::default();
        z.d.fly = true;
        z.pos.y = 1.6;
        let mut stride = Stride::new(&z, 0.);
        z.pos.y = 0.;
        stride.sample(&z, 1. / 60.);
        assert_eq!(stride.s.airborne, 0.);
        assert_eq!(stride.s.jump, 0.);
        assert_eq!(stride.s.landing, 0.);
    }

    #[test]
    fn ataque_tem_preparo_contato_e_cancelamento() {
        let mut z = Enemy::default();
        z.d.windup = 0.8;
        z.d.shot = Some("slime".into());
        let mut stride = Stride::new(&z, 0.);
        let dt = 1. / 60.;
        z.wind = z.d.windup;
        stride.sample(&z, dt);
        let side = stride.s.attack_side;
        z.wind = 0.4;
        stride.sample(&z, dt);
        assert_eq!(stride.s.windup, 0.5);
        assert_eq!(stride.s.attack, 0.);
        assert!(stride.s.ranged);

        z.wind = 0.;
        z.attack = 1.;
        stride.sample(&z, dt);
        assert_eq!(stride.s.windup, 0.);
        assert_eq!(stride.s.attack, 1.);
        z.frozen = 1.;
        z.attack = 0.9;
        stride.sample(&z, dt);
        assert_eq!(stride.s.attack, 0.);
        z.frozen = 0.;
        z.attack = 0.8;
        stride.sample(&z, dt);
        assert_eq!(stride.s.attack, 0.);

        z.attack = 0.;
        z.wind = z.d.windup;
        stride.sample(&z, dt);
        assert_eq!(stride.s.attack_side, -side);
        z.wind = 0.3;
        stride.sample(&z, dt);
        let prep = stride.s.windup;
        z.wind = 0.;
        stride.sample(&z, dt);
        assert!(stride.s.windup < prep);
        assert_eq!(stride.s.attack, 0.);
    }
}
