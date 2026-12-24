// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! Turning trained fractions into the integers Calvin uses.

use kira_datagen::Record;
use kira_net::{
    HIDDEN, LOGIT, MOST_INPUT_WEIGHT, MOST_OUTPUT_WEIGHT, Network, NetworkError, OUTPUT_ONE,
    VALUE_ONE, Weights,
};

use crate::example::{Example, Lessons};
use crate::model::Model;

/// The largest first-layer weight that still fits when exported.
pub fn most_input_weight() -> f32 {
    f32::from(MOST_INPUT_WEIGHT) / f32::from(VALUE_ONE)
}

/// The largest output weight that still fits when exported.
pub fn most_output_weight() -> f32 {
    f32::from(MOST_OUTPUT_WEIGHT) / f32::from(OUTPUT_ONE)
}

/// The network as Calvin will use it.
///
/// # Errors
///
/// Fails if a weight is too large or not a number. Training keeps weights
/// within bounds, so that would be a bug or a training run gone wrong.
pub fn export(model: &Model) -> Result<Network, NetworkError> {
    let layer = |layer: &[f32; HIDDEN], one: i16| {
        let mut rounded = [0; HIDDEN];
        for (number, &weight) in rounded.iter_mut().zip(layer) {
            *number = round(weight * f32::from(one))?;
        }
        Ok(rounded)
    };
    let inputs = model.inputs.iter().map(|weights| layer(weights, VALUE_ONE));
    Network::new(Weights {
        inputs: inputs.collect::<Result<_, _>>()?,
        biases: layer(&model.biases, VALUE_ONE)?,
        outputs: [
            layer(&model.outputs[0], OUTPUT_ONE)?,
            layer(&model.outputs[1], OUTPUT_ONE)?,
        ],
        output_bias: round(model.output_bias * f32::from(VALUE_ONE) * f32::from(OUTPUT_ONE))?,
    })
}

/// The nearest integer.
///
/// Rust has no conversion from fractions to integers that reports failure, so
/// this goes by way of the number's text.
fn round<T: std::str::FromStr>(value: f32) -> Result<T, NetworkError> {
    let text = format!("{value:.0}");
    text.parse().map_err(|_| NetworkError::WeightTooLarge)
}

/// The largest difference between the model and its exported network on some
/// positions, in the units of evaluations. Rounding alone keeps it small.
///
/// Positions no game could produce are skipped.
#[must_use]
pub fn largest_difference(model: &Model, network: &Network, records: &[Record]) -> f32 {
    records
        .iter()
        .filter_map(|record| {
            let position = record.position().ok()?;
            let views = network.look(&position);
            let judged = network.judge(&views, position.side_to_move());
            let judged = f32::from(i16::try_from(judged).ok()?);
            let answer = model.answer(&Example::new(record, Lessons::default())) * f32::from(LOGIT);
            Some((judged - answer).abs())
        })
        .fold(0.0, f32::max)
}

#[cfg(test)]
mod tests {
    use super::*;
    use calvin_core::{Position, Rng};
    use kira_datagen::GameResult;

    #[test]
    fn exported_network_agrees_with_the_model() {
        let model = Model::random(9);
        let network = export(&model).unwrap();
        let mut rng = Rng::new(1);
        let mut position = Position::start();
        let mut records = Vec::new();
        while let Some(&mv) = rng.choose(&position.legal_moves()) {
            records.push(Record::new(&position, 0, GameResult::Draw, 9));
            position.make(mv);
            if records.len() == 300 {
                break;
            }
        }
        let difference = largest_difference(&model, &network, &records);
        assert!(difference > 0.0 && difference < 8.0, "{difference}");
    }

    #[test]
    fn weights_at_the_limit_fit_and_beyond_do_not() {
        let mut model = Model::zero();
        model.biases[0] = -most_input_weight();
        model.outputs[1][5] = most_output_weight();
        let network = export(&model).unwrap();
        assert_eq!(network.weights().biases[0], -MOST_INPUT_WEIGHT);
        assert_eq!(network.weights().outputs[1][5], MOST_OUTPUT_WEIGHT);
        model.biases[0] = 2.0 * most_input_weight();
        assert!(export(&model).is_err());
        model.biases[0] = f32::NAN;
        assert!(export(&model).is_err());
    }
}
