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
fn the_host_continues_with_a_bot_after_losing_the_last_guest() {
    for mode in ["equipes", "dominio", "escolta", "defesa"] {
        let (mut host, guest, mut game, _) = pair(mode, true);
        let before = game.time;
        let partner = game.guest_id(0).unwrap();
        drop(guest);
        let deadline = Instant::now() + Duration::from_secs(3);
        loop {
            host.tick(&mut game, &Input::default(), INTERVAL).unwrap();
            if game.guest_id(0).is_none() {
                assert!(game.allies.iter().any(|z| z.id == partner && z.hero.is_some()));
                if mode == "defesa" {
                    assert!(game.garden_bot());
                    assert_eq!(game.allies.len(), 1);
                } else {
                    assert!(!game.is_human_id(partner));
                    assert_eq!((game.allies.len(), game.enemies.len()), (3, 4));
                }
                assert!(game.time > before);
                break;
            }
            assert!(Instant::now() < deadline, "saída do convidado em {mode}");
            thread::sleep(Duration::from_millis(1));
        }
    }
}

#[test]
fn losing_the_guest_while_waiting_for_an_upgrade_resumes_the_next_wave() {
    let (mut host, mut guest, mut a, mut b) = pair("defesa", true);
    a.mission.prep = 0.;
    a.mission.queue.clear();
    a.enemies.clear();
    pump_until(&mut host, &mut guest, &mut a, &mut b, |a, b| {
        a.waiting_for_perk() && b.choices.is_some()
    });
    assert!(a.choose(0));
    assert!(a.waiting_for_perk());
    drop(guest);
    let limit = Instant::now() + Duration::from_secs(3);
    while a.waiting_for_perk() {
        assert!(Instant::now() < limit);
        host.tick(&mut a, &Input::default(), INTERVAL).unwrap();
        thread::sleep(Duration::from_millis(1));
    }
    assert!(a.garden_bot());
    assert_eq!(a.mission.wave, 2);
    assert!(host.waiting(&a).is_none());
}

#[test]
fn a_guest_cannot_keep_a_match_running_after_the_host_leaves() {
    for mode in ["defesa", "equipes"] {
        let (host, mut guest, _, mut game) = pair(mode, true);
        drop(host);
        let deadline = Instant::now() + Duration::from_secs(3);
        while guest.tick(&mut game, &Input::default(), INTERVAL).is_ok() {
            assert!(Instant::now() < deadline, "saída do anfitrião em {mode}");
            thread::sleep(Duration::from_millis(1));
        }
    }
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

struct Visitor {
    net: Network,
    lobby: Lobby,
}

impl Visitor {
    fn join(host: &Lobby) -> Self {
        let mut net = Network::default();
        let mut lobby = Lobby::default();
        lobby.act(LanAct::Join);
        lobby.address = host.address.clone();
        lobby.code = host.code.clone();
        net.command(LanCmd::Connect, &mut lobby, 0).unwrap();
        Self { net, lobby }
    }

    fn poll(&mut self) -> Result<Option<Game>, String> {
        self.net.lobby(
            &mut self.lobby,
            &Config {
                plant: "milho".into(),
                fighter: "geada".into(),
                ..Config::default()
            },
        )
    }

    fn ready(&mut self, ally: bool) {
        assert_eq!(self.lobby.view, LanView::Pick);
        self.lobby.act(LanAct::Ally(ally));
        self.net.command(LanCmd::Ready, &mut self.lobby, 0).unwrap();
    }
}

fn room(mode: &str) -> (Network, Lobby) {
    let mut net = Network::default();
    let mut host = Lobby::new(&Config {
        mode: mode.into(),
        difficulty: 0,
        ..Config::default()
    });
    net.listen(&mut host, Room::host_at(Ipv4Addr::LOCALHOST, 0).unwrap());
    assert_eq!(host.config.difficulty, if mode == "defesa" { 0 } else { 2 });
    (net, host)
}

fn wait_room(
    net: &mut Network,
    host: &mut Lobby,
    visitors: &mut [Visitor],
    ready: impl Fn(&Lobby, &[Visitor]) -> bool,
) {
    let limit = Instant::now() + Duration::from_secs(5);
    loop {
        net.lobby(host, &Config::default()).unwrap();
        for visitor in &mut *visitors {
            assert!(visitor.poll().unwrap().is_none());
        }
        if ready(host, visitors) {
            return;
        }
        assert!(Instant::now() < limit, "timeout no lobby");
        thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn every_guest_must_confirm_but_a_bot_never_holds_up_the_host() {
    let (mut net, mut host) = room("equipes");
    host.bots[0] = vec!["cebola".into()];
    let mut clients = vec![Visitor::join(&host), Visitor::join(&host)];
    wait_room(&mut net, &mut host, &mut clients, |_, clients| {
        clients.iter().all(|c| c.lobby.view == LanView::Pick)
    });
    clients[0].ready(true);
    wait_room(&mut net, &mut host, &mut clients, |h, _| {
        h.guests.iter().flatten().count() == 1
    });
    assert_eq!(host.view, LanView::Hosting);
    assert_eq!(host.act(LanAct::Start), LanCmd::None);
    assert!(net.command(LanCmd::Start, &mut host, 0).is_err());
    clients[1].ready(false);
    wait_room(&mut net, &mut host, &mut clients, |h, _| h.view == LanView::Ready);
    assert_eq!(host.act(LanAct::Start), LanCmd::Start);
    assert!(net.command(LanCmd::Start, &mut host, 0).unwrap().is_some());
}

fn expect_full(net: &mut Network, host: &mut Lobby) {
    let mut extra = Visitor::join(host);
    let limit = Instant::now() + Duration::from_secs(5);
    loop {
        net.lobby(host, &Config::default()).unwrap();
        if let Err(error) = extra.poll() {
            assert!(error.contains("cheia"), "{error}");
            return;
        }
        assert!(Instant::now() < limit && extra.lobby.view == LanView::Connecting);
        thread::yield_now();
    }
}

#[test]
fn switching_rules_keeps_the_invited_seat_and_rejects_incompatible_parties() {
    let find = |id: &str| broto_sim::data().modes.iter().find(|m| m.id == id).unwrap();
    let (mut net, mut host) = room("equipes");
    let code = host.code.clone();
    host.bots[0] = vec!["milho".into(), "abacaxi".into(), "hortela".into()];
    assert_eq!(host.act(LanAct::Slot(0, 2)), LanCmd::None);
    host.act(LanAct::Invite(true));
    let mut guests = vec![Visitor::join(&host)];
    wait_room(&mut net, &mut host, &mut guests, |_, v| {
        v[0].lobby.view == LanView::Pick
    });
    assert!(!net.change_mode(&mut host, find("dominio"), 0));
    guests[0].ready(true);
    wait_room(&mut net, &mut host, &mut guests, |h, _| {
        h.view == LanView::Ready
    });
    let bots = host.bots.clone();
    for (mode, level) in [("defesa", 0), ("escolta", 2), ("dominio", 2)] {
        assert!(net.change_mode(&mut host, find(mode), 0));
        wait_room(&mut net, &mut host, &mut guests, |_, v| {
            v[0].lobby.config.mode == mode
        });
        let g = &guests[0].lobby;
        assert!(host.config.same_room(&g.config));
        assert_eq!(g.config.difficulty, level);
        assert_eq!(g.config.plant, "milho");
        assert_eq!(g.seats, [(0, if mode == "defesa" { 0 } else { 2 })]);
        assert_eq!(host.seats, [(0, 2)]);
        assert_eq!(host.code, code);
        assert_eq!(host.bots, bots);
        assert_eq!(g.bots, bots);
        assert!(!net.change_mode(&mut host, find("treino"), 0));
        assert!(!net.change_mode(&mut host, find("infinito"), 0));
    }
    guests.push(Visitor::join(&host));
    wait_room(&mut net, &mut host, &mut guests, |_, v| {
        v[1].lobby.view == LanView::Pick
    });
    guests[1].ready(false);
    wait_room(&mut net, &mut host, &mut guests, |h, _| {
        h.view == LanView::Ready
    });
    assert!(!net.change_mode(&mut host, find("defesa"), 0));
    guests.remove(0);
    wait_room(&mut net, &mut host, &mut guests, |h, _| h.guests.len() == 1);
    assert!(!net.change_mode(&mut host, find("defesa"), 0));
    assert_eq!(host.config.mode, "dominio");
    assert!(net.command(LanCmd::Start, &mut host, 19).unwrap().is_some());
}

#[test]
fn defense_room_keeps_its_difficulty_and_reuses_the_single_guest_seat() {
    let (mut net, mut host) = room("defesa");
    let mut guests = vec![Visitor::join(&host)];
    wait_room(&mut net, &mut host, &mut guests, |_, guests| {
        guests[0].lobby.view == LanView::Pick
    });
    guests[0].ready(true);
    wait_room(&mut net, &mut host, &mut guests, |h, _| {
        h.view == LanView::Ready
    });
    expect_full(&mut net, &mut host);
    assert_eq!(host.view, LanView::Ready);
    guests.clear();
    // The last ready guest closed the socket between rendering and the click.
    assert!(net.command(LanCmd::Start, &mut host, 19).unwrap().is_none());
    assert_eq!(host.view, LanView::Hosting);
    wait_room(&mut net, &mut host, &mut guests, |h, _| h.guests.is_empty());
    assert!(host.friend.is_none());
    guests.push(Visitor::join(&host));
    wait_room(&mut net, &mut host, &mut guests, |_, guests| {
        guests[0].lobby.view == LanView::Pick
    });
    assert_eq!(guests[0].lobby.config.difficulty, 0);
    guests[0].ready(true);
    wait_room(&mut net, &mut host, &mut guests, |h, _| {
        h.view == LanView::Ready
    });
    assert!(net.command(LanCmd::Start, &mut host, 19).unwrap().is_some());
}

#[test]
fn a_bad_lobby_message_only_removes_its_sender_and_reindexes_the_rest() {
    let (mut net, mut host) = room("equipes");
    let mut guests = vec![Visitor::join(&host), Visitor::join(&host)];
    wait_room(&mut net, &mut host, &mut guests, |_, guests| {
        guests.iter().all(|v| v.lobby.guests.len() == 2)
    });
    let mut invalid = guests.remove(0);
    let mut config = invalid.lobby.config.clone();
    config.difficulty = 0;
    invalid
        .net
        .session()
        .unwrap()
        .send(Message::Ready(config))
        .unwrap();
    guests[0].ready(false);
    wait_room(&mut net, &mut host, &mut guests, |h, guests| {
        h.view == LanView::Ready
            && guests[0].lobby.guests.len() == 1
            && guests[0].lobby.guests[0].is_some()
    });
    assert_eq!(guests[0].lobby.guest_index, Some(0));
    assert_eq!(host.friend.unwrap().side, "zombie");
}

#[test]
fn guest_chooses_the_other_team_or_leaves_without_erasing_a_picked_bot() {
    let (mut net, mut host) = room("equipes");
    host.bots[0] = vec!["abacaxi".into(), "milho".into(), "cebola".into()];
    host.bots[1] = vec!["geada".into(), "".into(), "medico".into(), "ninja".into()];
    let draft = host.bots.clone();
    host.act(LanAct::Slot(0, 1));
    host.act(LanAct::Invite(true));
    let mut clients = vec![Visitor::join(&host)];
    wait_room(&mut net, &mut host, &mut clients, |_, clients| {
        clients[0].lobby.seats == [(0, 1)]
    });
    assert_eq!(host.active_bots()[0], ["abacaxi", "cebola"]);
    assert_eq!(host.bots, draft);
    host.act(LanAct::Slot(0, 1));
    assert!(!host.is_editing());
    clients[0].ready(false);
    wait_room(&mut net, &mut host, &mut clients, |h, clients| {
        h.view == LanView::Ready && clients[0].lobby.seats == [(1, 1)]
    });
    assert_eq!(host.active_bots()[0], draft[0]);
    assert_eq!(host.active_bots()[1], ["geada", "medico", "ninja"]);
    assert_eq!(clients[0].lobby.active_bots(), host.active_bots());
    clients.clear();
    wait_room(&mut net, &mut host, &mut clients, |h, _| {
        h.guests.is_empty()
    });
    assert!(host.seats.is_empty());
    assert_eq!(host.active_bots(), draft);
}

#[test]
fn a_room_update_cannot_replace_an_acknowledged_guest() {
    for remove in [false, true] {
        let (mut net, mut host) = room("equipes");
        let mut visitors = vec![Visitor::join(&host)];
        wait_room(&mut net, &mut host, &mut visitors, |_, v| {
            v[0].lobby.view == LanView::Pick
        });
        visitors[0].ready(true);
        wait_room(&mut net, &mut host, &mut visitors, |_, v| {
            v[0].lobby.guests.first().is_some_and(Option::is_some)
        });
        let Network::Hosting(server) = &mut net else {
            unreachable!()
        };
        let guests = if remove {
            vec![None]
        } else {
            vec![Some(host.config.clone())]
        };
        server.guests[0]
            .send(Message::Roster {
                host: host.config.clone(),
                guests,
                seats: host.seats.clone(),
                index: 0,
                bots: host.bots_for_wire(),
            })
            .unwrap();
        let deadline = Instant::now() + Duration::from_secs(2);
        loop {
            server.lobby(&mut host).unwrap();
            if let Err(e) = visitors[0].poll() {
                assert_eq!(e, MISMATCH);
                break;
            }
            assert!(Instant::now() < deadline, "troca inválida de vaga aceita");
            thread::sleep(Duration::from_millis(1));
        }
    }
}

#[test]
fn lobby_skins_belong_to_individual_players_even_on_the_same_hero() {
    use broto_sim::Skin;

    let (mut net, mut host) = room("equipes");
    host.config.plant = "maracuja".into();
    host.config.skin = Skin::Aurora;
    host.invitation_ally = true;
    let mut visitors = [Visitor::join(&host)];
    wait_room(&mut net, &mut host, &mut visitors, |_, v| {
        v[0].lobby.view == LanView::Pick
    });
    let visitor = &mut visitors[0];
    assert_eq!(visitor.lobby.friend.as_ref().unwrap().skin, Skin::Aurora);
    assert_eq!(visitor.lobby.config.skin, Skin::Original);
    visitor.lobby.config.plant = "maracuja".into();
    visitor
        .lobby
        .config
        .fighter
        .clone_from(&host.config.fighter);
    assert!(!same_character(&host.config, &visitor.lobby.config));
    visitor.ready(true);
    wait_room(&mut net, &mut host, &mut visitors, |h, v| {
        h.view == LanView::Ready && v[0].lobby.guests.first().is_some_and(Option::is_some)
    });
    let game = net.command(LanCmd::Start, &mut host, 19).unwrap().unwrap();
    let limit = Instant::now() + Duration::from_secs(5);
    let client = loop {
        if let Some(game) = visitors[0].poll().unwrap() {
            break game;
        }
        assert!(Instant::now() < limit);
        thread::yield_now();
    };
    let id = game.guest_id(0).unwrap();
    assert_eq!(game.config.skin, Skin::Aurora);
    assert_eq!(client.config.skin, Skin::Original);
    for (view, skin) in [(&game, Skin::Original), (&client, Skin::Aurora)] {
        let ally = view.allies.iter().find(|z| z.id == id).unwrap();
        assert_eq!(ally.kind, "maracuja");
        assert_eq!(ally.skin, skin);
    }
}

#[test]
fn a_roster_cannot_reuse_a_guest_seat_or_occupy_the_wrong_team() {
    let mut host = Config {
        mode: "equipes".into(),
        ..Config::default()
    };
    let guests = [Some(host.clone()), None];
    assert!(valid_seats(&host, &guests, &[(0, 1), (1, 3)]));
    for bad in [
        [(0, 1), (0, 1)],
        [(0, 3), (0, 1)],
        [(1, 0), (0, 2)],
        [(0, 1), (2, 1)],
    ] {
        assert!(!valid_seats(&host, &guests, &bad));
    }
    assert!(!valid_seats(&host, &guests, &[(0, 0)]));
    host.mode = "defesa".into();
    assert!(!valid_seats(&host, &[None], &[(1, 0)]));
}

fn four_players(mode: &str, allies: [bool; 3]) -> (Network, Game, Vec<(Network, Game)>) {
    let (mut net, mut host) = room(mode);
    let mut guests = Vec::new();
    for (index, ally) in allies.into_iter().enumerate() {
        host.invitation_ally = index != 1;
        guests.push(Visitor::join(&host));
        wait_room(&mut net, &mut host, &mut guests, |_, guests| {
            guests.iter().all(|v| v.lobby.guests.len() == index + 1)
        });
        assert_eq!(host.view, LanView::Hosting);
        assert!(host.guests[index].is_none());
        assert_eq!(
            guests[index].lobby.config.side == host.config.side,
            host.invitation_ally
        );
        guests[index].ready(ally);
        wait_room(&mut net, &mut host, &mut guests, |h, guests| {
            h.view == LanView::Ready
                && guests
                    .iter()
                    .all(|v| v.lobby.guests.iter().all(Option::is_some))
        });
    }
    expect_full(&mut net, &mut host);
    host.bots[1] = vec!["geada".into(); 4];
    wait_room(&mut net, &mut host, &mut guests, |h, guests| {
        guests.iter().all(|v| v.lobby.bots == h.bots)
    });
    for (index, visitor) in guests.iter().enumerate() {
        assert_eq!(visitor.lobby.guest_index, Some(index));
        assert_eq!(
            visitor.lobby.friend.as_ref().unwrap().side,
            host.config.side
        );
        for (choice, ally) in visitor.lobby.guests.iter().zip(allies) {
            assert_eq!(choice.as_ref().unwrap().side == host.config.side, ally);
        }
    }
    let game = net.command(LanCmd::Start, &mut host, 19).unwrap().unwrap();
    assert!(std::net::TcpStream::connect(&host.address).is_err());
    let limit = Instant::now() + Duration::from_secs(5);
    let clients = guests
        .into_iter()
        .enumerate()
        .map(|(index, mut visitor)| loop {
            if let Some(replica) = visitor.poll().unwrap() {
                assert_eq!(game.guest_id(index), replica.partner_id());
                assert_eq!(
                    replica.hero.id,
                    if allies[index] { "milho" } else { "geada" }
                );
                assert_eq!(replica.undead, !allies[index]);
                break (visitor.net, replica);
            }
            assert!(Instant::now() < limit);
            thread::yield_now();
        })
        .collect();
    (net, game, clients)
}

#[test]
fn four_players_share_one_clock_with_independent_controls_and_cameras() {
    for (mode, allies) in [
        ("equipes", [true, true, true]),
        ("dominio", [false, true, false]),
        ("escolta", [true, false, true]),
    ] {
        let (mut host, mut game, mut clients) = four_players(mode, allies);
        let idle = Input::default();
        let turn = Input {
            turn: 1.,
            ..Input::default()
        };
        let mut beats = Vec::new();
        // The last PC receives frames but withholds acknowledgement of the first beat.
        let held = if mode == "escolta" { 0 } else { 3 };
        let mut paused = 0;
        for _ in 0..300 {
            host.scene_drawn();
            host.tick(&mut game, &idle, INTERVAL).unwrap();
            let waiting = host.countdown() == held && paused < 65;
            for (index, (net, g)) in clients.iter_mut().enumerate() {
                if index != 2 || !waiting {
                    net.scene_drawn();
                }
                net.tick(g, &idle, INTERVAL).unwrap();
            }
            if waiting {
                paused += 1;
                assert_eq!(game.time, 0.);
            }
            if host.countdown() > 0 && beats.last() != Some(&host.countdown()) {
                beats.push(host.countdown());
            }
            if clients.iter().all(|(_, g)| g.time > 0.) {
                break;
            }
        }
        assert_eq!(paused, 65);
        if held == 3 {
            assert_eq!(beats, [3, 2, 1]);
        }
        assert!(clients.iter().all(|(_, g)| g.time > 0.));
        for (index, (_, g)) in clients.iter_mut().enumerate() {
            g.player.yaw = 0.5 + index as f32;
        }
        // Firing is suppressed inside the spawn room. The middle guest
        // walks through the exit while the others hold their positions.
        for _ in 0..65 {
            host.tick(&mut game, &idle, INTERVAL).unwrap();
            for (index, (net, g)) in clients.iter_mut().enumerate() {
                let input = Input {
                    forward: if index == 1 { 1. } else { 0. },
                    fire: index == 1,
                    ..Input::default()
                };
                net.tick(g, &input, INTERVAL).unwrap();
            }
        }
        for (slot, (_, g)) in clients.iter().enumerate() {
            let squad = if allies[slot] {
                &game.allies
            } else {
                &game.enemies
            };
            let proxy = squad
                .iter()
                .find(|z| Some(z.id) == game.guest_id(slot))
                .unwrap();
            assert!(proxy.pos.distance(g.player.pos) < 0.4);
            assert!((proxy.angle + g.player.yaw - std::f32::consts::PI).abs() < 0.001);
            if mode != "escolta" {
                assert_eq!(
                    g.stats.shots > 0,
                    slot == 1,
                    "{mode}, slot {slot} em {:?}",
                    g.player.pos
                );
            }
        }
        assert_eq!(game.stats.shots, 0);
        let before = game.time;
        let last = game.guest_id(2).unwrap();
        drop(clients.remove(1));
        for _ in 0..12 {
            host.tick(&mut game, &idle, INTERVAL).unwrap();
            let (net, g) = &mut clients[0];
            net.tick(g, &idle, INTERVAL).unwrap();
            let (net, g) = &mut clients[1];
            net.tick(g, &turn, INTERVAL).unwrap();
        }
        assert!(game.guest_id(1).is_none());
        assert_eq!(game.guest_id(2), Some(last));
        assert!(clients.iter().all(|(_, g)| g.time > before));
        let last_body = game
            .allies
            .iter()
            .chain(&game.enemies)
            .find(|z| z.id == last)
            .unwrap();
        assert!((last_body.angle + 2.5 - std::f32::consts::PI).abs() > 0.1);
    }
}
