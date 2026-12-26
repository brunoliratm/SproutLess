use broto_sim::{Config, Game, Input};

#[test]
fn um_comando_de_surto_mesmo_com_quadro_lento() {
    let mut g = Game::new(
        Config {
            mode: "treino".into(),
            ..Config::default()
        },
        42,
    );
    g.step(1. / 60., &Input::default());
    g.events.clear();
    g.step(
        1. / 18.,
        &Input {
            surge: true,
            ..Input::default()
        },
    );
    let sounds = g
        .events
        .iter()
        .filter(|e| e.kind == "sound" && e.name == "surge")
        .count();
    assert_eq!(sounds, 1);
    assert!(g.player.surge.active());
}
