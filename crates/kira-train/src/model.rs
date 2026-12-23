// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! The network in floating point, and how its error depends on each weight.

use std::slice;

use calvin_core::Rng;
use kira_net::{HIDDEN, INPUTS};

use crate::example::{Example, chances};
use crate::math::double::{exp, ln_1p};

type Layer = [f32; HIDDEN];

/// The weights as fractions. Also used for anything else there is one of for
/// each weight, such as gradients.
#[derive(Clone, Debug, PartialEq)]
pub struct Model {
    pub(crate) inputs: Vec<Layer>,
    pub(crate) biases: Layer,
    pub(crate) outputs: [Layer; 2],
    pub(crate) output_bias: f32,
}

impl Model {
    /// All zeros.
    #[must_use]
    pub fn zero() -> Self {
        Self {
            inputs: vec![[0.0; HIDDEN]; INPUTS],
            biases: [0.0; HIDDEN],
            outputs: [[0.0; HIDDEN]; 2],
            output_bias: 0.0,
        }
    }

    /// Small random weights to begin training from.
    #[must_use]
    pub fn random(seed: u64) -> Self {
        let mut rng = Rng::new(seed);
        let mut model = Self::zero();
        for weight in model.layers_mut().flatten() {
            let [low, high, ..] = rng.next_u64().to_le_bytes();
            // Evenly spread between -0.1 and 0.1.
            *weight = f32::from(i16::from_le_bytes([low, high])) / 327_680.0;
        }
        // Begins with every hidden number in the middle of its range, where
        // it can learn to go either way.
        for bias in &mut model.biases {
            *bias += 0.5;
        }
        model
    }

    /// The numbers a layer at a time, always in the same order. Working on
    /// whole layers lets the compiler use vector instructions.
    pub(crate) fn layers_mut(&mut self) -> impl Iterator<Item = &mut [f32]> {
        let layers = self.inputs.iter_mut().chain([&mut self.biases]);
        layers
            .chain(&mut self.outputs)
            .map(<[f32; HIDDEN]>::as_mut_slice)
            .chain([slice::from_mut(&mut self.output_bias)])
    }

    /// The numbers a layer at a time, in the same order.
    pub(crate) fn layers(&self) -> impl Iterator<Item = &[f32]> {
        let layers = self.inputs.iter().chain([&self.biases]);
        layers
            .chain(&self.outputs)
            .map(<[f32; HIDDEN]>::as_slice)
            .chain([slice::from_ref(&self.output_bias)])
    }

    /// Makes every number zero.
    pub(crate) fn clear(&mut self) {
        self.layers_mut().for_each(|layer| layer.fill(0.0));
    }

    /// The hidden layer for one view, before the cut-off.
    fn hidden(&self, inputs: impl Iterator<Item = usize>) -> Layer {
        let mut hidden = self.biases;
        for weights in inputs.filter_map(|input| self.inputs.get(input)) {
            for (value, weight) in hidden.iter_mut().zip(weights) {
                *value += weight;
            }
        }
        hidden
    }

    /// The network's output for an example, as a logit.
    #[must_use]
    pub fn answer(&self, example: &Example) -> f32 {
        let views = example.views().zip(&self.outputs);
        let sums = views.map(|(inputs, weights)| weigh(&self.hidden(inputs), weights));
        self.output_bias + sums.sum::<f32>()
    }

    /// How wrong the network is about an example: the cross-entropy between
    /// what it expects and the target. Never below zero by much; the lowest
    /// possible is zero for targets of 0 and 1.
    #[must_use]
    pub fn loss(&self, example: &Example) -> f64 {
        cross_entropy(self.answer(example), example.target)
    }

    /// Adds to `gradient` how the loss on an example changes with each weight.
    /// Returns the loss.
    pub fn add_gradient(&self, example: &Example, gradient: &mut Self) -> f64 {
        let [own, other] = &self.outputs;
        let mut hidden = [[0.0; HIDDEN]; 2];
        let mut answer = self.output_bias;
        for ((layer, inputs), weights) in hidden.iter_mut().zip(example.views()).zip([own, other]) {
            *layer = self.hidden(inputs);
            answer += weigh(layer, weights);
        }
        // For this loss, the slope at the output is simply how far off the
        // expectation is.
        let slope = chances(answer) - example.target;
        gradient.output_bias += slope;

        let outputs = gradient.outputs.iter_mut().zip(&self.outputs);
        for ((layer, inputs), (output_gradient, weights)) in
            hidden.iter().zip(example.views()).zip(outputs)
        {
            let mut back = [0.0; HIDDEN];
            let numbers = back.iter_mut().zip(layer).zip(output_gradient).zip(weights);
            for (((back, &value), output_gradient), weight) in numbers {
                *output_gradient += slope * cut_off(value);
                // Beyond the cut-off, small changes make no difference.
                let matters = value > 0.0 && value < 1.0;
                *back = if matters { slope * weight } else { 0.0 };
            }
            add(&mut gradient.biases, &back);
            for input in inputs {
                if let Some(weights) = gradient.inputs.get_mut(input) {
                    add(weights, &back);
                }
            }
        }
        cross_entropy(answer, example.target)
    }
}

fn cross_entropy(answer: f32, target: f32) -> f64 {
    let answer = f64::from(answer);
    // ln(1 + e^x), written so that large numbers do not overflow.
    let softplus = answer.max(0.0) + ln_1p(exp(-answer.abs()));
    softplus - f64::from(target) * answer
}

fn add(total: &mut Layer, layer: &Layer) {
    for (total, value) in total.iter_mut().zip(layer) {
        *total += value;
    }
}

fn cut_off(value: f32) -> f32 {
    value.clamp(0.0, 1.0)
}

/// Adds up in eight columns, then the columns, so that the compiler can use
/// vector instructions. It may not change the order of additions by itself.
fn weigh(layer: &Layer, weights: &Layer) -> f32 {
    let mut columns = [0.0; 8];
    let rows = layer.as_chunks::<8>().0.iter();
    for (values, weights) in rows.zip(weights.as_chunks::<8>().0) {
        for ((column, &value), weight) in columns.iter_mut().zip(values).zip(weights) {
            *column += cut_off(value) * weight;
        }
    }
    columns.iter().sum()
}

const _: () = assert!(HIDDEN.is_multiple_of(8), "a row would be left out");

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem;

    use crate::example::Lessons;
    use calvin_core::Position;
    use kira_datagen::{GameResult, Record};

    fn examples() -> Vec<Example> {
        let mut rng = Rng::new(31);
        let mut position = Position::start();
        let mut examples = Vec::new();
        for result in [
            GameResult::Win,
            GameResult::Loss,
            GameResult::Draw,
            GameResult::Win,
        ] {
            for _ in 0..15 {
                let moves = position.legal_moves();
                position.make(*rng.choose(&moves).unwrap());
            }
            let record = Record::new(&position, 90, result, 30);
            examples.push(Example::new(&record, Lessons::default()));
        }
        examples
    }

    const STEP: f32 = 1.0 / 256.0;

    /// Which hidden numbers come so close to a cut-off, in any example, that
    /// a step could cross it. Their slope changes in the middle of the step,
    /// so it cannot be measured.
    fn near_the_cut_off(model: &Model, examples: &[Example]) -> [bool; HIDDEN] {
        let mut near = [false; HIDDEN];
        for example in examples {
            for inputs in example.views() {
                for (near, value) in near.iter_mut().zip(model.hidden(inputs)) {
                    *near |= value.abs() <= STEP || (value - 1.0).abs() <= STEP;
                }
            }
        }
        near
    }

    /// The gradient must predict what really happens to the loss when a weight
    /// changes a little. This is the test that the training stands on.
    #[test]
    fn gradients_match_measured_slopes() {
        let examples = examples();
        let mut model = Model::random(5);
        let mut gradient = Model::zero();
        for example in &examples {
            let loss = model.add_gradient(example, &mut gradient);
            assert!((loss - model.loss(example)).abs() < 1e-6);
        }
        let near = near_the_cut_off(&model, &examples);
        let skipped = near.iter().filter(|&&near| near).count();
        assert!(skipped < HIDDEN / 4, "{skipped} cannot be measured");
        let total = |model: &Model| -> f64 { examples.iter().map(|e| model.loss(e)).sum() };

        let slopes: Vec<f32> = gradient.layers().flatten().copied().collect();
        let first_layer = (INPUTS + 1) * HIDDEN;
        assert_eq!(slopes.len(), first_layer + 2 * HIDDEN + 1);
        let mut checked = 0;
        for (index, &predicted) in slopes.iter().enumerate() {
            if index < first_layer && near[index % HIDDEN] {
                continue;
            }
            // All biases and output weights, and a share of the input weights
            // that were used. Trying all 49,000 would only repeat the same.
            let is_input = index < INPUTS * HIDDEN;
            if is_input && (predicted.abs() < 1e-9 || index % 7 != 0) {
                continue;
            }
            let mut measure = |step: f32| {
                let weight = |model: &mut Model, value: Option<f32>| {
                    let weight = model.layers_mut().flatten().nth(index).unwrap();
                    value.map_or(*weight, |value| mem::replace(weight, value))
                };
                let before = weight(&mut model, None);
                weight(&mut model, Some(before + step));
                let loss = total(&model);
                weight(&mut model, Some(before));
                loss
            };
            let measured = (measure(STEP) - measure(-STEP)) / f64::from(2.0 * STEP);
            let difference = (measured - f64::from(predicted)).abs();
            assert!(
                difference < 2e-4,
                "weight {index}: predicted {predicted}, measured {measured}"
            );
            checked += 1;
        }
        assert!(checked > 500, "{checked} checked");
    }

    #[test]
    fn inputs_that_are_off_have_no_gradient() {
        let mut gradient = Model::zero();
        Model::random(5).add_gradient(&examples()[0], &mut gradient);
        let used = gradient.inputs.iter().flatten().filter(|g| g.abs() > 0.0);
        let count = used.count();
        assert!(count > 0 && count <= 64 * HIDDEN, "{count}");
    }

    #[test]
    fn values_beyond_the_cut_off_have_no_slope() {
        let mut model = Model::random(5);
        for (index, bias) in model.biases.iter_mut().enumerate() {
            *bias = if index % 2 == 0 { 50.0 } else { -50.0 };
        }
        let mut gradient = Model::zero();
        model.add_gradient(&examples()[0], &mut gradient);
        assert!(gradient.biases.iter().all(|g| g.abs() < 1e-12));
        assert!(gradient.output_bias.abs() > 0.0);
    }

    #[test]
    fn loss_survives_extreme_answers() {
        let mut model = Model::zero();
        let example = &examples()[0];
        for bias in [1000.0, -1000.0] {
            model.output_bias = bias;
            assert!(model.loss(example).is_finite());
        }
    }
}
