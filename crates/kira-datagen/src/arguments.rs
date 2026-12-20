// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! Command lines of the form `name=value name=value`.

use std::error::Error;
use std::fmt;
use std::str::FromStr;

/// Why a command line was not understood.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ArgumentError {
    /// Not of the form `name=value`.
    Form(String),
    /// A value is not of the right kind.
    Value(String),
    /// A value that has no default is missing.
    Missing(&'static str),
    /// Nothing uses this name.
    Unknown(String),
}

impl fmt::Display for ArgumentError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Form(text) => write!(f, "expected name=value, not {text}"),
            Self::Value(text) => write!(f, "bad value: {text}"),
            Self::Missing(name) => write!(f, "{name}=... is needed"),
            Self::Unknown(name) => write!(f, "nothing is called {name}"),
        }
    }
}

impl Error for ArgumentError {}

/// The arguments of a program. Each is taken out as it is used, so that what
/// is left at the end is a mistake.
#[derive(Clone, Debug)]
pub struct Arguments(Vec<(String, String)>);

impl Arguments {
    /// Splits each argument into a name and a value.
    ///
    /// # Errors
    ///
    /// Fails if one has no `=` in it.
    pub fn new(arguments: impl IntoIterator<Item = String>) -> Result<Self, ArgumentError> {
        arguments
            .into_iter()
            .map(|text| match text.split_once('=') {
                Some((name, value)) => Ok((name.to_string(), value.to_string())),
                None => Err(ArgumentError::Form(text)),
            })
            .collect::<Result<_, _>>()
            .map(Self)
    }

    /// Takes the value with this name, if it was given.
    ///
    /// # Errors
    ///
    /// Fails if the value is not of the right kind.
    pub fn take<T: FromStr>(&mut self, name: &str) -> Result<Option<T>, ArgumentError> {
        let Some(place) = self.0.iter().position(|(given, _)| given == name) else {
            return Ok(None);
        };
        let (name, value) = self.0.remove(place);
        let parsed = value.parse().map(Some);
        parsed.map_err(|_| ArgumentError::Value(format!("{name}={value}")))
    }

    /// Takes the value with this name, which must have been given.
    ///
    /// # Errors
    ///
    /// Fails if it was not, or is not of the right kind.
    pub fn need<T: FromStr>(&mut self, name: &'static str) -> Result<T, ArgumentError> {
        self.take(name)?.ok_or(ArgumentError::Missing(name))
    }

    /// Checks that every argument has been used.
    ///
    /// # Errors
    ///
    /// Fails if one is left.
    pub fn finish(self) -> Result<(), ArgumentError> {
        match self.0.into_iter().next() {
            Some((name, _)) => Err(ArgumentError::Unknown(name)),
            None => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn arguments(text: &str) -> Arguments {
        Arguments::new(text.split(' ').map(str::to_string)).unwrap()
    }

    #[test]
    fn values_are_found_by_name() {
        let mut given = arguments("games=12 out=a=b.data");
        assert_eq!(given.take("games"), Ok(Some(12)));
        assert_eq!(given.take::<u32>("nodes"), Ok(None));
        assert_eq!(given.need("out"), Ok("a=b.data".to_string()));
        assert_eq!(given.finish(), Ok(()));
    }

    #[test]
    fn mistakes_are_explained() {
        let form = Arguments::new(["games".to_string()]).unwrap_err();
        assert!(form.to_string().contains("not games"));
        let mut given = arguments("games=many");
        let value = given.take::<u32>("games").unwrap_err();
        assert!(value.to_string().contains("games=many"));
        let missing = given.need::<u32>("seed").unwrap_err();
        assert!(missing.to_string().contains("seed="));
        let unknown = arguments("gmaes=1").finish().unwrap_err();
        assert!(unknown.to_string().contains("gmaes"));
    }
}
