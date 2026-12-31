use crate::profile::Settings;
#[cfg(target_arch = "wasm32")]
pub use crate::web::keyboard::{MouseButton, Scancode};
use broto_sim::Input;
#[cfg(not(target_arch = "wasm32"))]
pub use sdl2::{keyboard::Scancode, mouse::MouseButton};

pub const HOLD: f32 = 0.185;
#[derive(Copy, Clone, PartialEq, Debug)]
pub enum Ability {
    Power,
    Dash,
    Surge,
}
impl Ability {
    const ALL: [Self; 3] = [Self::Power, Self::Dash, Self::Surge];

    pub fn key(self) -> usize {
        match self {
            Self::Power => 6,
            Self::Dash => 7,
            Self::Surge => 12,
        }
    }
}
#[derive(Default)]
pub struct Controls {
    keys: [bool; crate::profile::KEYS.len()],
    shot: bool,
    left: bool,
    right: bool,
    pub map: bool,
    pending: [Option<f32>; Ability::ALL.len()],
    pressed: Input,
}
impl Controls {
    pub fn key(&mut self, s: &Settings, key: Scancode, down: bool) {
        if key == Scancode::Tab {
            self.map = down;
            return;
        }
        let Some(i) = s
            .bindings
            .iter()
            .position(|name| Scancode::from_name(name) == Some(key))
        else {
            return;
        };
        if std::mem::replace(&mut self.keys[i], down) == down {
            return;
        }
        if let Some(action) = Ability::ALL.into_iter().find(|a| a.key() == i) {
            let pending = &mut self.pending[action as usize];
            if down {
                *pending = Some(0.);
                self.map = false;
            } else if pending.take().is_some() {
                match action {
                    Ability::Dash => self.pressed.dash = true,
                    Ability::Power => self.pressed.power = true,
                    Ability::Surge => self.pressed.surge = true,
                }
            }
        } else if down {
            match i {
                4 => self.pressed.jump = true,
                5 => self.pressed.reload = true,
                8 => self.pressed.next_target = 1,
                9 => self.pressed.target_move = true,
                10 => self.shot = true,
                _ => {}
            }
        }
    }
    pub fn mouse(&mut self, btn: MouseButton, down: bool) {
        match btn {
            MouseButton::Left => {
                self.left = down;
                self.shot |= down;
            }
            MouseButton::Right => self.right = down && !self.cancel(),
            _ => {}
        }
    }
    // A press held through death or released on the respawn frame must
    // not fire, zoom or cast in the next life. Tab still shows the map.
    pub fn spectate(&mut self) {
        *self = Self {
            map: self.map,
            ..Default::default()
        };
    }
    pub fn cancel_fire(&mut self) {
        self.pressed.cancel_fire = true;
    }
    pub fn cancel(&mut self) -> bool {
        let canceled = self.pending.iter().any(Option::is_some);
        self.pending.fill(None);
        canceled
    }
    pub fn preview(&self) -> Option<Ability> {
        Ability::ALL
            .into_iter()
            .filter_map(|action| {
                self.pending[action as usize]
                    .filter(|&held| held >= HOLD)
                    .map(|held| (action, held))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|p| p.0)
    }
    pub fn step(&mut self, dt: f32) -> Input {
        for held in self.pending.iter_mut().flatten() {
            *held += dt;
        }
        let mut i = std::mem::take(&mut self.pressed);
        i.forward = self.keys[0] as i32 as f32 - self.keys[1] as i32 as f32;
        i.side = self.keys[3] as i32 as f32 - self.keys[2] as i32 as f32;
        let preview = self.preview().is_some();
        i.cancel_fire |= preview;
        i.fire = (self.shot || self.left || self.keys[10]) && !i.cancel_fire;
        i.jump_held = self.keys[4];
        i.power_alt = self.keys[11] || self.right;
        i.aim = i.power_alt && !preview;
        self.shot = false;
        i
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn keyboard_strafe_keeps_normal_speed_with_shift() {
        let mut controls = Controls::default();
        let settings = Settings::default();
        let mut game = broto_sim::Game::new(
            broto_sim::Config {
                mode: "treino".into(),
                side: "zombie".into(),
                fighter: "marujo".into(),
                ..Default::default()
            },
            37,
        );
        game.world.obstacles.clear();
        game.enemies.clear();
        game.player.pos = glam::Vec3::ZERO;
        game.player.yaw = 0.;
        let dt = 1. / 60.;
        controls.key(&settings, Scancode::D, true);
        for shift in [false, true] {
            controls.key(&settings, Scancode::LShift, shift);
            for _ in 0..60 {
                let input = controls.step(dt);
                assert_eq!((input.side, input.sprint, input.dash), (1., false, false));
                game.step(dt, &input);
            }
            assert!(
                (game.player.velocity.x - 7.05).abs() < 0.002,
                "{:?}",
                game.player.velocity
            );
        }
    }

    #[test]
    fn reload_fire_and_aim_keep_their_default_keys() {
        let mut controls = Controls::default();
        let settings = Settings::default();
        for key in [Scancode::R, Scancode::Return, Scancode::Z] {
            controls.key(&settings, key, true);
        }
        let input = controls.step(0.016);
        assert!(input.reload && input.fire && input.aim);
        let held = controls.step(0.016);
        assert!(!held.reload && held.fire && held.aim);
    }

    #[test]
    fn shift_can_be_bound_to_dash() {
        let mut controls = Controls::default();
        let mut settings = Settings::default();
        settings.assign(Ability::Dash.key(), "Left Shift");
        controls.key(&settings, Scancode::LShift, true);
        controls.key(&settings, Scancode::LShift, false);
        assert!(controls.step(0.016).dash);
    }

    #[test]
    fn a_pause_or_preview_cancels_instead_of_releasing_a_drawn_arrow() {
        let mut c = Controls::default();
        c.cancel_fire();
        assert!(c.step(0.016).cancel_fire);
        assert!(!c.step(0.016).cancel_fire);
        c.mouse(MouseButton::Left, true);
        assert!(c.step(0.016).fire);
        c.key(&Settings::default(), Scancode::Q, true);
        let preview = c.step(HOLD + 0.01);
        assert!(preview.cancel_fire && !preview.fire);
        c.mouse(MouseButton::Left, false);
        c.cancel();
        let i = c.step(0.016);
        assert!(!i.fire && !i.cancel_fire);
    }

    #[test]
    fn spectating_discards_held_fire_aim_and_queued_powers() {
        let mut c = Controls::default();
        let s = Settings::default();
        c.mouse(MouseButton::Left, true);
        c.mouse(MouseButton::Right, true);
        c.key(&s, Scancode::Q, true);
        c.key(&s, Scancode::Tab, true);
        c.spectate();
        c.key(&s, Scancode::Q, false);
        let i = c.step(0.016);
        assert!(c.map && !i.fire && !i.aim && !i.power && !i.power_alt);
        c.mouse(MouseButton::Left, true);
        assert!(c.step(0.016).fire);
    }

    #[test]
    fn held_jump_and_alt_survive_the_power_preview_without_firing_or_zooming() {
        let mut c = Controls::default();
        let s = Settings::default();
        c.key(&s, Scancode::Space, true);
        c.mouse(MouseButton::Right, true);
        c.key(&s, Scancode::Q, true);
        let first = c.step(HOLD + 0.01);
        assert!(first.jump && first.jump_held && first.power_alt && !first.aim);
        let held = c.step(0.016);
        assert!(held.jump_held && !held.jump && !held.power && held.power_alt);
        c.key(&s, Scancode::Q, false);
        c.key(&s, Scancode::Space, false);
        let released = c.step(0.016);
        assert!(released.power && released.power_alt && released.aim && !released.jump_held);
    }
    #[test]
    fn pot_controls_fire_only_on_press() {
        let mut c = Controls::default();
        let s = Settings::default();
        for k in [Scancode::T, Scancode::G, Scancode::N] {
            c.key(&s, k, true);
        }
        let i = c.step(0.016);
        assert!(i.next_target == 1 && i.target_move);
        let i = c.step(0.016);
        assert!(i.next_target == 0 && !i.target_move);
    }
    #[test]
    fn press_hold_cancel() {
        let mut c = Controls::default();
        let s = Settings::default();
        for (key, ability) in [
            (Scancode::Q, Ability::Power),
            (Scancode::E, Ability::Dash),
            (Scancode::C, Ability::Surge),
        ] {
            c.key(&s, key, true);
            assert!(c.preview().is_none());
            c.key(&s, key, false);
            let i = c.step(0.016);
            assert_eq!(
                (i.power, i.dash, i.surge),
                (
                    ability == Ability::Power,
                    ability == Ability::Dash,
                    ability == Ability::Surge
                )
            );
            c.key(&s, key, true);
            let i = c.step(0.22);
            assert!(!i.power && !i.dash && !i.surge);
            assert_eq!(c.preview(), Some(ability));
            c.mouse(MouseButton::Right, true);
            c.key(&s, key, false);
            let i = c.step(0.01);
            assert!(!i.power && !i.dash && !i.surge && !i.aim);
            assert!(c.preview().is_none());
            c.key(&s, key, true);
            c.step(0.5);
            c.key(&s, key, false);
            let i = c.step(0.015);
            assert!(i.power || i.dash || i.surge);
            let i = c.step(0.015);
            assert!(!i.power && !i.dash && !i.surge);
        }
    }
    #[test]
    fn remapped_surge_is_independent_and_only_fires_once_on_release() {
        let mut c = Controls::default();
        let mut s = Settings::default();
        s.assign(Ability::Surge.key(), "Q");
        c.key(&s, Scancode::Q, true);
        c.step(0.22);
        assert_eq!(c.preview(), Some(Ability::Surge));
        c.key(&s, Scancode::C, true);
        c.key(&s, Scancode::C, false);
        let i = c.step(0.016);
        assert!(i.power && !i.surge);
        assert_eq!(c.preview(), Some(Ability::Surge));
        c.key(&s, Scancode::Q, false);
        c.key(&s, Scancode::Q, false);
        assert!(c.step(0.016).surge);
        assert!(!c.step(0.016).surge);
        assert!(c.preview().is_none());
    }

    #[test]
    fn f_is_free_by_default_and_remappable() {
        let mut c = Controls::default();
        let mut s = Settings::default();
        c.key(&s, Scancode::F, true);
        c.step(HOLD + 0.01);
        assert!(c.preview().is_none());
        c.key(&s, Scancode::F, false);
        let i = c.step(0.016);
        assert!(!i.power && !i.dash && !i.surge);
        s.assign(Ability::Surge.key(), "F");
        c.key(&s, Scancode::F, true);
        c.key(&s, Scancode::F, false);
        assert!(c.step(0.016).surge);
    }

    #[test]
    fn cancellation_discards_all_pending_abilities() {
        let mut c = Controls::default();
        let s = Settings::default();
        c.key(&s, Scancode::C, true);
        c.key(&s, Scancode::E, true);
        c.step(0.22);
        assert!(c.cancel());
        c.key(&s, Scancode::C, true);
        c.key(&s, Scancode::C, false);
        c.key(&s, Scancode::E, false);
        let i = c.step(0.016);
        assert!(!i.surge && !i.dash);
        assert!(c.preview().is_none());
    }
}

#[cfg(test)]
#[test]
fn toques_rapidos_no_mesmo_quadro() {
    let mut c = Controls::default();
    let s = Settings::default();
    for k in [Scancode::Q, Scancode::E, Scancode::C] {
        c.key(&s, k, true);
        c.key(&s, k, false);
    }
    let i = c.step(0.033);
    assert!(i.power && i.dash && i.surge);
}
