// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! The project's object storage container, where servers leave results.
//!
//! Nothing here needs a storage key. `cloud up` asks OVH, with the saved
//! login, for a link that allows uploading one named file, and gives it to
//! the server; downloading uses a link made the same way. A link allows only
//! its own file, and only until it expires. The container deletes results
//! after 90 days by a rule set on it in OVH.

use std::path::Path;

use super::Ovh;
use crate::TaskError;

/// How the container's name begins; the rest is random, since names must be
/// unique across all of OVH.
const PREFIX: &str = "calvin-results-";

/// The container's one folder.
const FOLDER: &str = "results/";

/// The name of the file a server's results are kept in.
pub fn object(server: &str) -> String {
    format!("{FOLDER}{server}.tar.gz")
}

/// The name of the file a server reports its status in.
pub fn status_object(server: &str) -> String {
    format!("{FOLDER}{server}.status.txt")
}

/// The status a server last reported, if it has reported one.
pub fn status(ovh: &mut impl Ovh, project: &str, server: &str) -> Option<String> {
    let container = container(ovh, project).ok()?;
    let link = link(ovh, project, &container, "GET", &status_object(server), 600).ok()?;
    ovh.other("curl", &["--fail", "--silent", "--show-error", &link])
        .ok()
}

/// The project's results container: the only one whose name begins right.
pub fn container(ovh: &mut impl Ovh, project: &str) -> Result<String, TaskError> {
    let listed = ovh.call(&[
        "cloud",
        "storage",
        "object",
        "bucket",
        "list",
        "--cloud-project",
        project,
        "-o",
        "targetSpec.name",
    ])?;
    let names: Vec<&str> = listed
        .split_whitespace()
        .filter(|name| name.starts_with(PREFIX))
        .collect();
    match names[..] {
        [name] => Ok(name.to_string()),
        _ => Err(TaskError::Problems(vec![format!(
            "expected one storage container named {PREFIX}…, found {}",
            names.len()
        )])),
    }
}

/// A link that allows one request, `GET` or `PUT`, on one file, for this
/// many seconds.
pub fn link(
    ovh: &mut impl Ovh,
    project: &str,
    container: &str,
    method: &str,
    object: &str,
    seconds: i64,
) -> Result<String, TaskError> {
    let seconds = seconds.to_string();
    let made = ovh.call(&[
        "cloud",
        "storage",
        "object",
        "bucket",
        "generate-presigned-url",
        container,
        "--cloud-project",
        project,
        "--method",
        method,
        "--object",
        object,
        "--expire",
        &seconds,
        "-o",
        "details.url",
    ])?;
    let link = made.trim();
    if link.starts_with("https://") && !link.contains(char::is_whitespace) {
        Ok(link.to_string())
    } else {
        Err(TaskError::Problems(vec![format!(
            "OVH gave no link for {object}"
        )]))
    }
}

/// The newest server whose results are stored. Names carry their deadlines,
/// so the newest sorts last.
pub fn newest(
    ovh: &mut impl Ovh,
    project: &str,
    container: &str,
) -> Result<Option<String>, TaskError> {
    let listed = ovh.call(&[
        "cloud",
        "storage",
        "object",
        "bucket",
        "object",
        "list",
        container,
        "--cloud-project",
        project,
        "-o",
        "key",
    ])?;
    Ok(listed
        .split_whitespace()
        .filter_map(|key| key.strip_prefix(FOLDER)?.strip_suffix(".tar.gz"))
        .max()
        .map(str::to_string))
}

/// Downloads a server's stored results and unpacks them into `into`, which
/// must exist. False if there are none yet.
pub fn download(
    ovh: &mut impl Ovh,
    project: &str,
    server: &str,
    into: &Path,
) -> Result<bool, TaskError> {
    let container = container(ovh, project)?;
    let link = link(ovh, project, &container, "GET", &object(server), 600)?;
    let file = into.join("results.tar.gz");
    let file = file.to_string_lossy();
    let fetched = ovh.other(
        "curl",
        &[
            "--fail",
            "--silent",
            "--show-error",
            "--output",
            &file,
            &link,
        ],
    );
    if fetched.is_err() {
        return Ok(false);
    }
    let into = into.to_string_lossy();
    ovh.other("tar", &["-xzf", &file, "-C", &into])?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cloud::tests::Fake;
    use crate::cloud::time::tests::EVENING;

    #[test]
    fn finds_the_container_and_makes_links() {
        let mut ovh = Fake::new(Vec::new(), EVENING);
        ovh.answers = vec![
            (
                "bucket list".to_string(),
                "other\ncalvin-results-ab12\n".to_string(),
            ),
            (
                "generate-presigned-url".to_string(),
                "https://store/results/x.tar.gz?sig=1\n".to_string(),
            ),
            (
                "object list".to_string(),
                "results/calvin-until-20261220T1930Z.tar.gz\n\
                 results/calvin-until-20261221T0100Z.tar.gz\nnotes.txt\n"
                    .to_string(),
            ),
        ];
        assert_eq!(
            container(&mut ovh, "abc123").unwrap(),
            "calvin-results-ab12"
        );
        let made = link(&mut ovh, "abc123", "c", "PUT", "results/x.tar.gz", 7200).unwrap();
        assert_eq!(made, "https://store/results/x.tar.gz?sig=1");
        assert!(
            ovh.calls
                .iter()
                .any(|call| call.contains("--method PUT --object results/x.tar.gz --expire 7200"))
        );
        assert_eq!(
            newest(&mut ovh, "abc123", "c").unwrap().as_deref(),
            Some("calvin-until-20261221T0100Z")
        );
        assert_eq!(object("s"), "results/s.tar.gz");
        assert_eq!(status_object("s"), "results/s.status.txt");

        ovh.answer("generate-presigned-url", "no link\n");
        assert!(link(&mut ovh, "abc123", "c", "GET", "x", 60).is_err());
        ovh.answer("bucket list", "a\nb\n");
        let error = container(&mut ovh, "abc123").unwrap_err().to_string();
        assert!(error.contains("found 0"), "{error}");
        ovh.answer("object list", "");
        assert_eq!(newest(&mut ovh, "abc123", "c").unwrap(), None);
    }

    #[test]
    fn status_shows_what_each_server_reported() {
        let mut ovh = Fake::new(
            vec![crate::cloud::tests::server(
                "s-1",
                EVENING,
                "calvin-until-20261220T2330Z",
            )],
            EVENING,
        );
        ovh.answers = vec![
            (
                "bucket list".to_string(),
                "calvin-results-ab12\n".to_string(),
            ),
            (
                "generate-presigned-url".to_string(),
                "https://store/results/s.status.txt?sig=1\n".to_string(),
            ),
            (
                "curl".to_string(),
                "job: running\nstage: train\n".to_string(),
            ),
        ];
        assert_eq!(
            status(&mut ovh, "abc123", "s").as_deref(),
            Some("job: running\nstage: train\n")
        );
        crate::cloud::status(&mut ovh).unwrap();
        assert!(
            ovh.calls.iter().any(
                |call| call.contains("--object results/calvin-until-20261220T2330Z.status.txt")
            )
        );
        ovh.failing = vec!["curl".to_string()];
        assert_eq!(status(&mut ovh, "abc123", "s"), None);
        crate::cloud::status(&mut ovh).unwrap();
    }
}
