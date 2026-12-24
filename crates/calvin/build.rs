// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! Chooses the network that is built in: the best one in `networks`, or the
//! file that the environment variable `EVALFILE` names. `OpenBench` builds test
//! versions that way.

use std::error::Error;
use std::path::{Path, PathBuf};
use std::{env, fs};

use kira_net::Network;

/// The best network so far. Learning rounds put new ones in this folder, and
/// the tests make sure that this is always the newest.
const BEST_NETWORK: &str = "../../networks/kira-18.kira";

fn main() -> Result<(), Box<dyn Error>> {
    println!("cargo::rerun-if-env-changed=EVALFILE");
    let given = env::var_os("EVALFILE").filter(|name| !name.is_empty());
    let path = given.map_or_else(
        || Path::new(env!("CARGO_MANIFEST_DIR")).join(BEST_NETWORK),
        PathBuf::from,
    );
    let named = |error: &dyn Error| format!("{}: {error}", path.display());
    let path = path.canonicalize().map_err(|error| named(&error))?;
    // The engine would play with random numbers in place of a broken file.
    let bytes = fs::read(&path).map_err(|error| named(&error))?;
    Network::from_bytes(&bytes).map_err(|error| named(&error))?;

    println!("cargo::rerun-if-changed={}", path.display());
    println!("cargo::rustc-env=CALVIN_NETWORK={}", path.display());
    Ok(())
}
