use super::*;
use crate::menu::LanAct;
use std::{net::Ipv4Addr, thread};

fn loading_pair(mode: &str, ally: bool) -> (Network, Network, Game, Game) {
    let mut server = Network::default();
    let mut client = Network::default();
    let mut host = Lobby::new(&Config {
        mode: mode.into(),
        ..Config::default()
    });
    let pref = Config {
        plant: "milho".into(),
        fighter: "geada".into(),
        ..Config::default()
    };
    let mut guest = Lobby::new(&pref);
    server.listen(&mut host, Room::host_at(Ipv4Addr::LOCALHOST, 0).unwrap());
    guest.act(LanAct::Join);
    guest.address = host.address.clone();
    guest.code = host.code.clone();
    client.command(LanCmd::Connect, &mut guest, 0).unwrap();
    let limit = Instant::now() + Duration::from_secs(5);
    let mut playing = None;
    while Instant::now() < limit {
        if playing.is_none() {
            server.lobby(&mut host, &pref).unwrap();
            if host.view == LanView::Ready {
                playing = server.command(LanCmd::Start, &mut host, 19).unwrap();
            }
        }
        if let Some(g) = client.lobby(&mut guest, &pref).unwrap() {
            return (server, client, playing.unwrap(), g);
        }
        if guest.view == LanView::Pick {
            guest.act(LanAct::Ally(ally));
            client.command(LanCmd::Ready, &mut guest, 0).unwrap();
        }
        thread::sleep(Duration::from_millis(1));
    }
    panic!("timeout na conexão da sala")
}

fn pair(mode: &str, ally: bool) -> (Network, Network, Game, Game) {
    let (mut host, mut guest, mut a, mut b) = loading_pair(mode, ally);
    host.scene_drawn();
    guest.scene_drawn();
    pump_until(&mut host, &mut guest, &mut a, &mut b, |a, b| {
        a.time > 0. && b.time > 0.
    });
    (host, guest, a, b)
}

#[test]
fn team_opening_waits_for_the_guest_and_holds_both_sides() {
    for mode in ["equipes", "dominio"] {
        for ally in [true, false] {
            let (mut host, mut guest, mut a, mut b) = loading_pair(mode, ally);
            let positions = |g: &Game| {
                std::iter::once(g.player.pos)
                    .chain(g.allies.iter().chain(&g.enemies).map(|z| z.pos))
                    .collect::<Vec<_>>()
            };
            let start = positions(&a);
            let clock = a.mission.remaining;
            let early = Input {
                forward: 1.,
                fire: true,
                power: true,
                dash: true,
                jump: true,
                ..Default::default()
            };
            // A slow PC may already have the first snapshot and be pumping
            // the socket without having shown a frame yet.
            if ally {
                host.scene_drawn();
            } else {
                guest.scene_drawn();
            }
            for _ in 0..160 {
                host.tick(&mut a, &early, INTERVAL).unwrap();
                guest.tick(&mut b, &early, INTERVAL).unwrap();
            }
            assert_eq!(a.time, 0., "{mode}: play before both PCs are ready");
            assert_eq!((host.countdown(), guest.countdown()), (0, 0));
            assert!(host.waiting(&a).is_some() && guest.waiting(&b).is_some());
            host.scene_drawn();
            guest.scene_drawn();
            let mut elapsed = 0.;
            let mut counts = [Vec::new(), Vec::new()];
            let mut delayed = false;
            for _ in 0..180 {
                host.tick(&mut a, &early, INTERVAL).unwrap();
                guest.tick(&mut b, &early, INTERVAL).unwrap();
                if host.countdown() > 0 {
                    elapsed += INTERVAL;
                }
                if !delayed && guest.countdown() == 3 {
                    // The guest's window stops rendering on the first beat.
                    // Both sockets still pump, for longer than the countdown.
                    host.scene_drawn();
                    for _ in 0..160 {
                        host.tick(&mut a, &early, INTERVAL).unwrap();
                        guest.tick(&mut b, &early, INTERVAL).unwrap();
                    }
                    assert_eq!((host.countdown(), guest.countdown()), (3, 3));
                    delayed = true;
                }
                host.scene_drawn();
                guest.scene_drawn();
                for (seq, net) in counts.iter_mut().zip([&host, &guest]) {
                    let n = net.countdown();
                    if n != 0 && seq.last() != Some(&n) {
                        seq.push(n);
                    }
                }
                if host.countdown() == 0 && counts[0].last() == Some(&1) {
                    break;
                }
                assert_eq!(a.time, 0., "{mode}: missing countdown");
            }
            assert_eq!(counts, [vec![3, 2, 1], vec![3, 2, 1]]);
            assert!(delayed);
            // Each beat needs one round trip to acknowledge presentation.
            assert!((3.0..3.15).contains(&elapsed), "{elapsed}");
            assert_eq!(a.mission.remaining, clock);
            assert_eq!(positions(&a), start);
            assert_eq!((a.stats.shots, b.stats.shots), (0, 0));
            pump_until(&mut host, &mut guest, &mut a, &mut b, |_, b| b.time > 0.12);
            assert_eq!((a.stats.shots, b.stats.shots), (0, 0));
            assert_eq!(a.player.pos, start[0]);
        }
    }
}

#[test]
fn localhost_one_world_with_allies_and_opponents() {
    for mode in ["defesa", "equipes", "dominio", "escolta"] {
        for ally in [true, false] {
            if !ally && mode == "defesa" {
                continue;
            }
            let (mut host, mut guest, mut a, mut b) = pair(mode, ally);
            assert_eq!(b.hero.id, if ally { "milho" } else { "geada" });
            let id = a.partner_id().unwrap();
            let first = b.player.pos;
            let dt = 1. / 45.;
            let input = Input {
                forward: 1.,
                fire: true,
                ..Input::default()
            };
            for _ in 0..65 {
                a.events.clear();
                b.events.clear();
                host.tick(&mut a, &Input::default(), dt).unwrap();
                guest.tick(&mut b, &input, dt).unwrap();
                assert_eq!(
                    a.mission.friendly,
                    if ally {
                        b.mission.friendly
                    } else {
                        b.mission.hostile
                    }
                );
            }
            let p = if ally { &a.allies } else { &a.enemies }
                .iter()
                .find(|z| z.id == id)
                .unwrap();
            assert!((p.pos - b.player.pos).length() < 0.4);
            if mode != "escolta" {
                assert!(b.player.pos.distance(first) > 0.45, "{mode}");
                assert!(
                    b.stats.shots > 0,
                    "{mode}, ally={ally}, {first:?} => {:?}, base={:?}",
                    b.player.pos,
                    b.base(true).map(|r| r.center())
                );
                assert_eq!(a.stats.shots, 0);
            }
        }
    }
}

#[test]
fn short_click_reaches_host_once_even_if_released_before_flush() {
    let (mut host, mut guest, mut a, mut b) = pair("defesa", true);
    let idle = Input::default();
    let click = Input {
        fire: true,
        ..Default::default()
    };
    let frame = 1. / 45.;
    host.tick(&mut a, &idle, frame).unwrap();
    guest.tick(&mut b, &idle, frame).unwrap();
    // First click occurs in a render frame between two client writes.
    guest.tick(&mut b, &click, 0.002).unwrap();
    guest.tick(&mut b, &idle, 0.011).unwrap();
    // And is followed by a release in a separate packet before one host tick.
    guest.tick(&mut b, &idle, 0.013).unwrap();
    for _ in 0..45 {
        host.tick(&mut a, &idle, frame).unwrap();
        guest.tick(&mut b, &idle, frame).unwrap();
    }
    assert!(
        b.stats.shots > 0 && b.stats.shots <= 3,
        "tiros da rajada: {}",
        b.stats.shots
    );
}

// Drive the real connection until both ends have observed the expected frame.
// The application consumes these events after each video frame as well.
fn pump_until(
    host: &mut Network,
    guest: &mut Network,
    a: &mut Game,
    b: &mut Game,
    ready: impl Fn(&Game, &Game) -> bool,
) {
    let limit = Instant::now() + Duration::from_secs(5);
    while Instant::now() < limit {
        a.events.clear();
        b.events.clear();
        host.tick(a, &Input::default(), INTERVAL).unwrap();
        guest.tick(b, &Input::default(), INTERVAL).unwrap();
        host.scene_drawn();
        guest.scene_drawn();
        if ready(a, b) {
            return;
        }
        thread::sleep(Duration::from_millis(1));
    }
    panic!("timeout aguardando quadro da partida LAN");
}

#[test]
fn garden_perk_wait_rejects_old_commands_before_and_after_either_player_finishes() {
    for guest_first in [true, false] {
        let (mut host, mut guest, mut a, mut b) = pair("defesa", true);
        let idle = Input::default();
        let before = guest.session().unwrap().saw_life;
        a.mission.prep = 0.;
        a.mission.queue.clear();
        a.enemies.clear();
        pump_until(&mut host, &mut guest, &mut a, &mut b, |a, b| {
            a.waiting_for_perk() && b.choices.is_some()
        });
        let paused = guest.session().unwrap().saw_life;
        assert_ne!(before, paused);
        let weapon = Input {
            fire: true,
            power: true,
            ..Default::default()
        };
        let send_old_play = |guest: &mut Network, life, keys: Input| {
            guest
                .session()
                .unwrap()
                .send(Message::Play {
                    keys,
                    yaw: 1.,
                    pitch: 0.,
                    life,
                })
                .unwrap();
        };
        send_old_play(&mut guest, before, weapon.clone());
        if guest_first {
            assert!(!guest.perk(&mut b, 0).unwrap());
            pump_until(&mut host, &mut guest, &mut a, &mut b, |a, b| {
                a.waiting_for_perk() && b.choices.is_none()
            });
            // The guest has already chosen, while the host's perk page is open.
            guest.tick(&mut b, &weapon, INTERVAL).unwrap();
            let keys = &guest.session().unwrap().keys;
            assert!(!keys.fire && !keys.power);
            send_old_play(&mut guest, paused, weapon.clone());
            assert!(host.perk(&mut a, 1).unwrap());
        } else {
            assert!(host.perk(&mut a, 1).unwrap());
            assert!(a.waiting_for_perk());
            assert!(!guest.perk(&mut b, 0).unwrap());
            send_old_play(&mut guest, paused, weapon.clone());
        }
        pump_until(&mut host, &mut guest, &mut a, &mut b, |a, b| {
            a.mission.wave == 2 && b.mission.wave == 2
        });
        assert_ne!(guest.session().unwrap().saw_life, paused);
        // Delayed commands from the old life must also be ignored in the new wave.
        send_old_play(
            &mut guest,
            paused,
            Input {
                fire: true,
                ..Default::default()
            },
        );
        for _ in 0..30 {
            a.events.clear();
            b.events.clear();
            host.tick(&mut a, &idle, INTERVAL).unwrap();
            guest.tick(&mut b, &idle, INTERVAL).unwrap();
        }
        assert_eq!(a.stats.shots, 0);
        assert_eq!(b.stats.shots, 0, "guest_first={guest_first}");
        assert_eq!(b.player.power_cd, 0.);
        assert_eq!(a.perks.len(), 1);
        assert_eq!(b.perks.len(), 1);

        // A click from the current life still works after releasing the pause.
        guest
            .tick(
                &mut b,
                &Input {
                    fire: true,
                    ..Default::default()
                },
                INTERVAL,
            )
            .unwrap();
        pump_until(&mut host, &mut guest, &mut a, &mut b, |_, b| {
            b.stats.shots > 0
        });
        assert_eq!(a.stats.shots, 0);

        // A late duplicate perk from wave 1 cannot pick a reward for wave 2.
        a.mission.prep = 0.;
        a.mission.queue.clear();
        a.enemies.clear();
        pump_until(&mut host, &mut guest, &mut a, &mut b, |a, b| {
            a.waiting_for_perk() && b.choices.is_some()
        });
        guest
            .session()
            .unwrap()
            .send(Message::Perk { index: 0, wave: 1 })
            .unwrap();
        // A valid second command arriving after the stale one must remain usable.
        assert!(!guest.perk(&mut b, 1).unwrap());
        let selected = b.choices.as_ref().unwrap()[1].id.clone();
        pump_until(&mut host, &mut guest, &mut a, &mut b, |a, b| {
            a.waiting_for_perk() && b.choices.is_none()
        });
        assert_eq!(b.perks.last(), Some(&selected));
        assert_eq!(b.perks.len(), 2);
        assert_eq!(a.perks.len(), 1);
    }
}

#[test]
fn lan_parity_guest_keyboard_turn_slowdown_while_aiming() {
    let (_host, mut guest, _a, mut b) = pair("equipes", false);
    let keys = Input {
        turn: 1.,
        look: 1.,
        aim: true,
        ..Default::default()
    };
    let dt = 1. / 45.;
    b.player.aim = 1.;
    b.player.yaw = 1.;
    b.player.pitch = 0.;
    guest.tick(&mut b, &keys, dt).unwrap();
    assert!((b.player.yaw - 1. - dt * 2.65 * 0.4).abs() < 0.00001);
    assert!((b.player.pitch - dt * 1.95 * 0.4).abs() < 0.00001);
}
