// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! Draws the chart in README.md: the strength of every release.
//!
//! The numbers are in docs/strength.txt. GitHub shows readers the light or
//! the dark picture, whichever suits their theme.

use std::fmt::Write;

use crate::{TaskError, TaskResult, shell};

const DATA: &str = "docs/strength.txt";

/// The picture's size, and the part of it that the line may use.
const WIDTH: i32 = 800;
const HEIGHT: i32 = 300;
const LEFT: i32 = 60;
const TOP: i32 = 92;
const BOTTOM: i32 = HEIGHT - 52;
/// How far the lowest point stays above the bottom, in Elo.
const ROOM: i32 = 250;

/// The colours of one picture.
struct Theme {
    file: &'static str,
    background: &'static str,
    text: &'static str,
    quiet: &'static str,
    line: &'static str,
}

const THEMES: [Theme; 2] = [
    Theme {
        file: "docs/strength-light.svg",
        background: "#f6f8fa",
        text: "#1f2328",
        quiet: "#59636e",
        line: "#257de0",
    },
    Theme {
        file: "docs/strength-dark.svg",
        background: "#151b23",
        text: "#f0f6fc",
        quiet: "#9198a1",
        line: "#338ced",
    },
];

/// Draws both pictures anew.
pub fn draw() -> TaskResult {
    let releases = parse(&shell::read(DATA)?)?;
    for theme in &THEMES {
        shell::write(theme.file, &picture(&releases, theme))?;
    }
    Ok(())
}

/// The releases and their strengths, one a line.
fn parse(data: &str) -> Result<Vec<(String, i32)>, TaskError> {
    let lines = data.lines().filter(|line| !line.starts_with('#'));
    let releases: Vec<_> = lines
        .filter(|line| !line.trim().is_empty())
        .map(|line| {
            let mut words = line.split_whitespace();
            let version = words.next().filter(|word| is_version(word));
            let elo = words.next().and_then(|word| word.parse().ok());
            match (version, elo, words.next()) {
                (Some(version), Some(elo @ 0..=5000), None) => Ok((version.to_string(), elo)),
                _ => Err(TaskError::Problems(vec![format!(
                    "{DATA}: not a version and its Elo: {line}"
                )])),
            }
        })
        .collect::<Result<_, _>>()?;
    if releases.is_empty() {
        return Err(TaskError::Problems(vec![format!("{DATA}: no releases")]));
    }
    Ok(releases)
}

/// Digits and full stops need no escaping in a picture.
fn is_version(word: &str) -> bool {
    word.chars().all(|c| c.is_ascii_digit() || c == '.')
}

fn picture(releases: &[(String, i32)], theme: &Theme) -> String {
    let Theme {
        background,
        text,
        quiet,
        line,
        ..
    } = theme;
    let elos = releases.iter().map(|release| release.1);
    let highest = elos.clone().max().unwrap_or(0);
    let lowest = elos.min().unwrap_or(0) - ROOM;
    let gaps = i32::try_from(releases.len()).unwrap_or(i32::MAX) - 1;
    let points: Vec<(i32, i32)> = (0..)
        .zip(releases)
        .map(|(number, release)| {
            let x = LEFT + number * (WIDTH - 2 * LEFT) / gaps.max(1);
            let y = TOP + (highest - release.1) * (BOTTOM - TOP) / (highest - lowest);
            (x, y)
        })
        .collect();
    let path: Vec<String> = points.iter().map(|(x, y)| format!("{x},{y}")).collect();
    let path = path.join(" ");
    let end = points.last().map_or(LEFT, |point| point.0);
    let mut marks = String::new();
    for ((version, elo), (x, y)) in releases.iter().zip(&points) {
        // Writing to a string cannot fail.
        let _ = writeln!(
            marks,
            r#"<circle cx="{x}" cy="{y}" r="6" fill="{line}" stroke="{background}" stroke-width="3"/>
<text x="{x}" y="{}" font-size="19" font-weight="700" text-anchor="middle" fill="{text}">{elo}</text>
<text x="{x}" y="{}" font-size="13" text-anchor="middle" fill="{quiet}">{version}</text>"#,
            y - 18,
            HEIGHT - 22,
        );
    }
    format!(
        r#"<!-- SPDX-FileCopyrightText: 2026 David Moore -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->
<!-- Drawn by `cargo xtask chart`; do not edit. -->
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {WIDTH} {HEIGHT}" font-family="system-ui, -apple-system, Segoe UI, sans-serif">
<defs><linearGradient id="fade" x1="0" y1="0" x2="0" y2="1">
<stop offset="0" stop-color="{line}" stop-opacity="0.28"/>
<stop offset="1" stop-color="{line}" stop-opacity="0"/>
</linearGradient></defs>
<rect width="{WIDTH}" height="{HEIGHT}" rx="10" fill="{background}"/>
<text x="28" y="36" font-size="16" font-weight="600" fill="{text}">Estimated Elo by release</text>
<polygon fill="url(#fade)" points="{LEFT},{BOTTOM} {path} {end},{BOTTOM}"/>
<polyline fill="none" stroke="{line}" stroke-width="3" stroke-linejoin="round" points="{path}"/>
{marks}</svg>
"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pictures_show_the_numbers_on_file() {
        let releases = parse(&shell::read(DATA).unwrap()).unwrap();
        for theme in &THEMES {
            assert_eq!(
                shell::read(theme.file).unwrap(),
                picture(&releases, theme),
                "{} is out of date: cargo xtask chart",
                theme.file
            );
        }
    }

    #[test]
    fn mistakes_in_the_numbers_are_reported() {
        assert_eq!(
            parse("# note\n\n0.1.0 1760\n").unwrap(),
            [("0.1.0".to_string(), 1760)]
        );
        for wrong in [
            "",
            "0.1.0",
            "0.1.0 many",
            "0.1.0 9000",
            "0.1.0 1760 45",
            "<b> 1760",
        ] {
            assert!(parse(wrong).is_err(), "{wrong}");
        }
    }

    #[test]
    fn points_stay_inside_and_higher_is_stronger() {
        for elos in [&[1500][..], &[2000, 2000], &[1760, 2500, 2400, 3100]] {
            let releases: Vec<_> = elos.iter().map(|&elo| ("1.0".to_string(), elo)).collect();
            let picture = picture(&releases, &THEMES[0]);
            let marks = picture
                .lines()
                .filter_map(|line| line.strip_prefix(r#"<circle cx=""#));
            let places: Vec<(i32, i32)> = marks
                .map(|mark| {
                    let mut parts = mark.split('"');
                    let x = parts.next().unwrap().parse().unwrap();
                    (x, parts.nth(1).unwrap().parse().unwrap())
                })
                .collect();
            assert_eq!(places.len(), elos.len());
            for (x, y) in &places {
                assert!((LEFT..=WIDTH - LEFT).contains(x) && (TOP..BOTTOM).contains(y));
            }
            for (pair, elo) in places.windows(2).zip(elos.windows(2)) {
                assert!(pair[0].0 < pair[1].0);
                assert_eq!(pair[0].1.cmp(&pair[1].1), elo[1].cmp(&elo[0]));
            }
        }
    }
}
