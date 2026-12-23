// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! The Adam optimiser: decides how far to move each weight.
//!
//! It keeps a running average of each weight's gradient and of its square, so
//! that weights with small but steady gradients move as readily as others.

use rayon::prelude::*;

use crate::model::Model;
use kira_net::HIDDEN;

/// How slowly the averages change, and what keeps the division safe. These are
/// the values the paper suggests.
const FIRST_DECAY: f32 = 0.9;
const SECOND_DECAY: f32 = 0.999;
const EPSILON: f32 = 1e-8;

/// How many layers are worth giving to another thread.
const LAYERS_AT_ONCE: usize = 32;

#[derive(Debug)]
pub struct Adam {
    first: Model,
    second: Model,
    /// What the averages still lack because they began at zero.
    first_gap: f32,
    second_gap: f32,
}

impl Adam {
    pub fn new() -> Self {
        Self {
            first: Model::zero(),
            second: Model::zero(),
            first_gap: 1.0,
            second_gap: 1.0,
        }
    }

    /// Moves every weight against its gradient, which is the sum of `parts`,
    /// each times `share`.
    ///
    /// Several threads each take some of the layers. The parts are always
    /// added in the same order, so the threads make no difference.
    pub fn step(&mut self, model: &mut Model, parts: &[Model], share: f32, rate: f32) {
        self.first_gap *= FIRST_DECAY;
        self.second_gap *= SECOND_DECAY;
        let first_scale = 1.0 / (1.0 - self.first_gap);
        let second_scale = 1.0 / (1.0 - self.second_gap);
        let averages = self.first.layers_mut().zip(self.second.layers_mut());
        let mut parts: Vec<_> = parts.iter().map(Model::layers).collect();
        let layers = model.layers_mut().zip(averages).map(|(weights, averages)| {
            let gradients: Vec<_> = parts.iter_mut().filter_map(Iterator::next).collect();
            (weights, averages, gradients)
        });
        let layers: Vec<_> = layers.collect();
        let work = layers.into_par_iter().with_min_len(LAYERS_AT_ONCE);
        work.for_each(|(weights, (firsts, seconds), gradients)| {
            let mut total = [0.0; HIDDEN];
            for gradient in gradients {
                for (total, number) in total.iter_mut().zip(gradient) {
                    *total += number * share;
                }
            }
            let numbers = weights.iter_mut().zip(total).zip(firsts).zip(seconds);
            for (((weight, gradient), first), second) in numbers {
                *first += (1.0 - FIRST_DECAY) * (gradient - *first);
                *second += (1.0 - SECOND_DECAY) * (gradient * gradient - *second);
                let size = (*second * second_scale).sqrt() + EPSILON;
                *weight -= rate * *first * first_scale / size;
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_step_is_the_full_rate_whatever_the_size() {
        let mut model = Model::zero();
        let mut gradient = Model::zero();
        gradient.output_bias = 0.001;
        gradient.biases[0] = -5.0;
        Adam::new().step(&mut model, &[gradient], 1.0, 0.01);
        assert!((model.output_bias + 0.01).abs() < 1e-5);
        assert!((model.biases[0] - 0.01).abs() < 1e-5);
        assert!(model.biases[1].abs() < 1e-9);
    }

    #[test]
    fn finds_the_bottom_of_a_valley() {
        // The loss is (x - 3) squared, so its slope is 2 (x - 3).
        let mut model = Model::zero();
        let mut adam = Adam::new();
        for _ in 0..1000 {
            let mut gradient = Model::zero();
            gradient.output_bias = 2.0 * (model.output_bias - 3.0);
            // Two halves of twice the gradient.
            adam.step(&mut model, &[gradient.clone(), gradient], 0.5, 0.05);
        }
        assert!((model.output_bias - 3.0).abs() < 0.01);
    }
}
