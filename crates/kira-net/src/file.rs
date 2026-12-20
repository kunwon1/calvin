// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! Networks as files.
//!
//! A file holds the letters `KIRA`, the version of this format, the size of
//! the hidden layer, and then every weight: the input layers, the biases, the
//! two output layers and the output bias. All numbers are little-endian.

#![deny(clippy::indexing_slicing)]

use std::error::Error;
use std::fmt;

use crate::network::{HIDDEN, INPUTS, Layer, Network, Weights};

const LETTERS: [u8; 4] = *b"KIRA";
const VERSION: u32 = 1;

/// Why a network was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NetworkError {
    /// The file does not begin as a network file does.
    NotANetwork,
    /// The file is in a format this program does not know.
    Version(u32),
    /// The network does not have the size this program was built for.
    Size,
    /// A weight is too large to add up safely.
    WeightTooLarge,
}

impl fmt::Display for NetworkError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotANetwork => f.write_str("not a Kira network"),
            Self::Version(version) => write!(f, "unknown network format {version}"),
            Self::Size => f.write_str("the network has the wrong size for this program"),
            Self::WeightTooLarge => f.write_str("the network has a weight that is too large"),
        }
    }
}

impl Error for NetworkError {}

impl Network {
    /// The network as the contents of a file.
    #[must_use]
    pub fn to_bytes(&self) -> Vec<u8> {
        let weights = self.weights();
        let mut bytes = Vec::new();
        bytes.extend(LETTERS);
        bytes.extend(VERSION.to_le_bytes());
        bytes.extend(u32::try_from(HIDDEN).unwrap_or(u32::MAX).to_le_bytes());
        let layers = weights.inputs.iter().chain([&weights.biases]);
        for weight in layers.chain(&weights.outputs).flatten() {
            bytes.extend(weight.to_le_bytes());
        }
        bytes.extend(weights.output_bias.to_le_bytes());
        bytes
    }

    /// Reads a network from the contents of a file.
    ///
    /// # Errors
    ///
    /// Fails if the bytes are not a network this program can use.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, NetworkError> {
        let rest = bytes
            .strip_prefix(&LETTERS)
            .ok_or(NetworkError::NotANetwork)?;
        let (version, rest) = rest.split_first_chunk().ok_or(NetworkError::Size)?;
        let version = u32::from_le_bytes(*version);
        if version != VERSION {
            return Err(NetworkError::Version(version));
        }
        let (hidden, rest) = rest.split_first_chunk().ok_or(NetworkError::Size)?;
        if usize::try_from(u32::from_le_bytes(*hidden)) != Ok(HIDDEN) {
            return Err(NetworkError::Size);
        }
        let mut reader = Reader(rest);
        let weights = Weights {
            inputs: (0..INPUTS)
                .map(|_| reader.layer())
                .collect::<Result<_, _>>()?,
            biases: reader.layer()?,
            outputs: [reader.layer()?, reader.layer()?],
            output_bias: i32::from_le_bytes(reader.take()?),
        };
        if reader.0.is_empty() {
            Self::new(weights)
        } else {
            Err(NetworkError::Size)
        }
    }
}

/// Takes numbers off the front of some bytes.
struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn take<const N: usize>(&mut self) -> Result<[u8; N], NetworkError> {
        let (first, rest) = self.0.split_first_chunk().ok_or(NetworkError::Size)?;
        self.0 = rest;
        Ok(*first)
    }

    fn layer(&mut self) -> Result<Layer, NetworkError> {
        let mut layer = [0; HIDDEN];
        for weight in &mut layer {
            *weight = i16::from_le_bytes(self.take()?);
        }
        Ok(layer)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_round_trip() {
        let network = Network::random(3);
        let bytes = network.to_bytes();
        assert_eq!(bytes.len(), 12 + (INPUTS + 3) * HIDDEN * 2 + 4);
        assert_eq!(Network::from_bytes(&bytes), Ok(network));
    }

    #[test]
    fn bad_files_are_refused() {
        let good = Network::random(3).to_bytes();
        let spoiled = |at: usize, byte: u8| {
            let mut bytes = good.clone();
            bytes[at] = byte;
            Network::from_bytes(&bytes).unwrap_err()
        };
        assert_eq!(spoiled(0, b'k'), NetworkError::NotANetwork);
        assert_eq!(spoiled(4, 9), NetworkError::Version(9));
        assert_eq!(spoiled(8, 1), NetworkError::Size);
        assert_eq!(spoiled(13, 0x7F), NetworkError::WeightTooLarge);
        for length in [0, 3, 4, 7, 11, 12, 500, good.len() - 1] {
            assert!(Network::from_bytes(&good[..length]).is_err(), "{length}");
        }
        let longer = [&good[..], &[0]].concat();
        assert_eq!(Network::from_bytes(&longer), Err(NetworkError::Size));
        for error in [
            NetworkError::NotANetwork,
            NetworkError::Version(2),
            NetworkError::Size,
            NetworkError::WeightTooLarge,
        ] {
            assert!(error.to_string().contains("etwork"));
        }
    }
}
