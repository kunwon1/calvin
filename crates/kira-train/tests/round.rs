// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! One whole round of learning, in miniature: play games, train on them, and
//! play with the result.

use std::num::NonZero;

use calvin_core::Position;
use calvin_search::{Game, Limits, Search, StopSignal, TranspositionTable};
use kira_datagen::{GameSettings, generate, read_records, write_records};
use kira_net::Network;
use kira_train::{TrainSettings, export, largest_difference, train};

#[test]
fn games_become_a_network_that_plays() {
    let first = Network::random(1);
    let settings = GameSettings { nodes: 100 };
    let threads = NonZero::new(4).unwrap();
    let data = generate(&first, settings, 1, 40, threads).unwrap();
    let mut file = Vec::new();
    write_records(&mut file, &data.records).unwrap();
    let records = read_records(&file[..]).unwrap();
    assert_eq!(records, data.records);

    let mut losses = Vec::new();
    let settings = TrainSettings {
        epochs: 3,
        batch: 256,
        ..TrainSettings::default()
    };
    let model = train(&records[..], &[], &settings, |report| {
        losses.push(report.training_loss);
    });
    let model = model.unwrap();
    assert!(losses[2] < losses[0], "{losses:?}");

    let exported = export(&model).unwrap();
    // Rounding alone gave up to 18.6 over 96 rounds with other games. It grows
    // with the width of the network, so measure again after changing that.
    let difference = largest_difference(&model, &exported, &records);
    assert!(difference < 25.0, "{difference}");
    let second = Network::from_bytes(&exported.to_bytes()).unwrap();
    assert_ne!(second, first);

    let table = TranspositionTable::new(1).unwrap();
    let stop = StopSignal::default();
    let game = Game::new(Position::start());
    let found = Search::new(&second, &table, &stop).run(&game, &Limits::depth(3), |_| {});
    let best = found.best_move().unwrap();
    assert!(game.position().legal_moves().contains(&best));
}
