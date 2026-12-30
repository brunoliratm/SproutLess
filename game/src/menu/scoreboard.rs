use super::*;
use broto_sim::MatchRow;

const COLUMNS: [f32; 6] = [485., 609., 735., 855., 975., 1111.];
const HEADER: f32 = 33.;
const ROW: f32 = 35.;

fn table(
    p: &mut Paint,
    rows: &[MatchRow],
    friendly: bool,
    undead: bool,
    y: f32,
    merit: u32,
    objective: bool,
    g: &Game,
) {
    let color = if friendly { SKY } else { RED };
    let faction = if undead { "Zumbis" } else { "Plantas" };
    let team = format!(
        "{faction}  ·  {}",
        if friendly { "Sua equipe" } else { "Rivais" }
    );
    p.block(r(96., y, 1088., HEADER), INK);
    p.block(r(96., y, 5., HEADER), color);
    p.title(&team, 112., y + HEADER * 0.5, 23., color);
    for (label, x) in [
        ("Elim.", COLUMNS[0]),
        ("Quedas", COLUMNS[1]),
        ("Dano", COLUMNS[2]),
        ("Apoio", COLUMNS[3]),
        ("Objetivo", COLUMNS[4]),
        ("Mérito", COLUMNS[5]),
    ] {
        p.mid(label, x, y + HEADER * 0.5, 18., PALE);
    }
    for (i, row) in rows.iter().filter(|r| r.friendly == friendly).enumerate() {
        let y = y + HEADER + i as f32 * ROW;
        let cy = y + (ROW - 1.) * 0.5;
        let stats = row.stats;
        let mvp = merit > 0 && stats.merit() == merit;
        let friend = !row.player && g.is_human_id(row.id);
        p.block(
            r(96., y, 1088., ROW - 1.),
            if row.player || friend {
                color.a(0.17)
            } else if i % 2 == 0 {
                DEEP.a(0.82)
            } else {
                INK.a(0.82)
            },
        );
        if row.player || friend {
            p.block(r(96., y, 4., ROW - 1.), color);
        }
        p.sprite(
            row.skin.portrait(&row.hero.id),
            around(125., cy, 34., 34.),
            WHITE,
        );
        p.fit_title(&row.hero.name, 149., cy, 22., 173., CREAM);
        if row.player {
            p.body("Você", 334., cy, 18., color);
        } else if friend {
            p.body("Jogador", 334., cy, 18., color);
        }
        if mvp {
            p.icon("star", 399., cy, 21., GOLD);
            p.title("MVP", 414., cy, 17., GOLD);
        }

        for (j, value) in [
            stats.kills,
            stats.deaths,
            stats.damage.round() as u32,
            stats.support.round() as u32,
            stats.objective.round() as u32,
            stats.merit(),
        ]
        .into_iter()
        .enumerate()
        {
            let label = if j == 4 && !objective {
                "—".into()
            } else {
                value.to_string()
            };
            let ink = if j == 5 && mvp {
                GOLD
            } else if value == 0 {
                PALE
            } else {
                CREAM
            };
            p.center(&label, COLUMNS[j], cy, 22., ink);
        }
    }
}

impl Menu {
    pub(super) fn team_results(&mut self, p: &mut Paint, g: &Game) {
        let result = g.over.as_ref().unwrap();
        let rows = g.match_rows();
        let merit = rows.iter().map(|row| row.stats.merit()).max().unwrap_or(0);
        let mvps: Vec<_> = rows
            .iter()
            .filter(|row| merit > 0 && row.stats.merit() == merit)
            .collect();

        p.center(
            crate::hud::outcome_title(result, &g.mode),
            640.,
            43.,
            53.,
            if result.won { GOLD } else { CREAM },
        );
        let size = 21. * (1090. / p.width(&result.reason, 21., false).max(1.)).min(1.);
        p.mid(&result.reason, 640., 87., size, PALE);

        p.slant(r(290., 109., 700., 54.), 8., DEEP.a(0.95));
        p.slant(r(292., 109., 696., 3.), 1., GOLD);
        if let [row] = mvps.as_slice() {
            p.sprite(
                row.skin.portrait(&row.hero.id),
                around(326., 137., 47., 47.),
                WHITE,
            );
            p.icon("star", 370., 137., 26., GOLD);
            p.title("MVP", 393., 137., 30., GOLD);
            p.fit_title(&row.hero.name, 476., 137., 30., 216., CREAM);
            let side = if row.player {
                "Você"
            } else if self.online && g.is_human_id(row.id) {
                "Jogador"
            } else if row.friendly {
                "Sua equipe"
            } else {
                "Equipe rival"
            };
            p.body(side, 708., 137., 18., if row.friendly { SKY } else { RED });
            p.right(&merit.to_string(), 967., 137., 28., GOLD);
        } else if mvps.is_empty() {
            p.mid("MVP · Sem contribuição registrada", 640., 137., 21., PALE);
        } else {
            p.icon("star", 398., 137., 28., GOLD);
            p.title("MVP compartilhado", 423., 137., 28., GOLD);
            p.body(
                &format!("{} personagens", mvps.len()),
                750.,
                137.,
                18.,
                PALE,
            );
            p.right(&merit.to_string(), 967., 137., 26., GOLD);
        }

        let objective = g.mode != "equipes";
        table(p, &rows, true, g.undead, 177., merit, objective, g);
        table(p, &rows, false, !g.undead, 363., merit, objective, g);
        p.block(r(96., 547., 1088., 1.), PALE.a(0.26));
        p.mid(
            &format!(
                "Você    ·    {} pontos    ·    {} na cabeça    ·    Maior série {}",
                g.score, g.stats.heads, g.stats.best_combo
            ),
            640.,
            565.,
            19.,
            CREAM,
        );

        self.results_reward(p);
    }

    pub(super) fn solo_results(&mut self, p: &mut Paint, g: &Game) {
        let result = g.over.as_ref().unwrap();
        p.center(
            crate::hud::outcome_title(result, &g.mode),
            640.,
            53.,
            61.,
            if result.won { GOLD } else { CREAM },
        );
        let size = 23. * (1090. / p.width(&result.reason, 23., false).max(1.)).min(1.);
        p.mid(&result.reason, 640., 103., size, PALE);
        p.block(r(120., 147., 506., 391.), DEEP.a(0.87));
        p.block(r(654., 147., 506., 391.), DEEP.a(0.87));
        p.block(r(120., 147., 506., 40.), INK);
        p.block(r(654., 147., 506., 40.), INK);
        p.title("Sua contribuição", 137., 167., 27., SKY);
        p.title("Oponentes derrotados", 672., 167., 27., CREAM);

        p.sprite(
            g.config.skin.portrait(&g.hero.id),
            around(174., 232., 81., 81.),
            WHITE,
        );
        p.title(&g.hero.name, 224., 223., 32., CREAM);
        p.body("Você", 226., 254., 18., SKY);
        let stats = &g.stats;
        for (i, (name, value)) in [
            ("Pontos", g.score),
            ("Eliminações", stats.kills),
            ("Dano", stats.damage.round() as u32),
            ("Na cabeça", stats.heads),
            ("Maior série", stats.best_combo),
            ("Chefes derrotados", stats.bosses),
            ("Apoio registrado", stats.assistance.round() as u32),
        ]
        .into_iter()
        .enumerate()
        {
            let y = 288. + i as f32 * 37.;
            p.body(name, 143., y, 20., PALE);
            p.right(&value.to_string(), 602., y, 23., CREAM);
            p.block(r(141., y + 17., 463., 1.), PALE.a(0.16));
        }

        // The solo counters are grouped by opponent type. Defeated hordes
        // provide no roster of persistent individual rivals.
        let mut foes: Vec<_> = stats
            .types
            .iter()
            .filter(|(_, count)| **count > 0)
            .collect();
        foes.sort_by_key(|(id, count)| (std::cmp::Reverse(**count), *id));
        p.right("Elim.", 1135., 202., 18., PALE);
        if foes.is_empty() {
            p.mid("Nenhum oponente eliminado", 907., 314., 21., PALE);
        } else {
            for (i, (id, count)) in foes.iter().take(7).enumerate() {
                let y = 227. + i as f32 * 37.;
                let name = data()
                    .zombies
                    .iter()
                    .find(|z| z.id.as_str() == id.as_str())
                    .map_or(id.as_str(), |z| z.name.as_str());
                p.sprite(id, around(688., y, 32., 32.), WHITE);
                p.body(name, 710., y, 20., CREAM);
                p.right(&count.to_string(), 1135., y, 23., CREAM);
                p.block(r(673., y + 17., 463., 1.), PALE.a(0.16));
            }
            if foes.len() > 7 {
                let others: u32 = foes.iter().skip(7).map(|(_, count)| **count).sum();
                p.body("Outros tipos", 710., 486., 20., PALE);
                p.right(&others.to_string(), 1135., 486., 23., CREAM);
            }
        }
        let progress = format!("Onda alcançada {}", g.mission.wave);
        p.mid(&progress, 640., 563., 20., PALE);
        self.results_reward(p);
    }

    fn results_reward(&mut self, p: &mut Paint) {
        let extra = if self.summary.record {
            "    ·    Novo recorde"
        } else {
            ""
        };
        p.center(
            &format!("+{} XP{extra}", self.summary.xp),
            640.,
            598.,
            27.,
            LIME,
        );
        if !self.summary.medals.is_empty() {
            let medals = self.summary.medals.join("    ·    ");
            let size = 18. * (1080. / p.width(&medals, 18., true)).min(1.);
            p.center(&medals, 640., 622., size, GOLD);
        }
        if self.online {
            self.button(
                p,
                r(450., 638., 380., 57.),
                "Voltar à sala",
                Act::Go(Page::Lan),
                "back",
                GOLD,
            );
            return;
        }
        self.plain(
            p,
            r(258., 641., 324., 55.),
            "Escolher outra partida",
            Act::Back,
        );
        self.button(
            p,
            r(658., 638., 347., 57.),
            "Jogar de novo",
            Act::Start,
            "reload",
            GOLD,
        );
    }
}
