// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! `cloud up`: one server at a time, that deletes itself.
//!
//! Before anything is created, it refuses unless no other server exists, the
//! GitHub workflow that deletes overdue servers is running and passing, and
//! the size's price is within what was approved; then it states the price and
//! the most the run can cost, and asks. The server's name carries its
//! deadline, and its start-up script installs `reaper.sh` as a service that
//! deletes the server then. It never locks a server, which would block
//! deletion, and never switches one to monthly billing.

use std::env;
use std::path::PathBuf;

use super::time::{HOUR, MINUTE, name, span};
use super::{Ovh, Server, list, project, store};
use crate::{TaskError, TaskResult, say};

/// A size of server that may be rented.
#[derive(Debug, PartialEq, Eq)]
pub struct Size {
    /// OVH's name for it.
    pub name: &'static str,
    /// The most it may cost an hour, in hundred-millionths of a dollar as
    /// OVH's price list counts. A price rise above this stops `up`.
    pub most_price: u64,
    /// Only for trying the safeguards: the smallest size.
    pub trial: bool,
}

/// The sizes that may be rented, the trial size first. Prices on 2026-12-20:
/// C3-4 $0.054 an hour, C3-64 $0.8616.
pub const SIZES: [Size; 2] = [
    Size {
        name: "c3-4",
        most_price: 10_000_000,
        trial: true,
    },
    Size {
        name: "c3-64",
        most_price: 100_000_000,
        trial: false,
    },
];

/// Where servers are made, and from what.
const REGION: &str = "US-EAST-VA-1";
const IMAGE: &str = "Ubuntu 24.04";

/// OVH's public price list for the US.
const CATALOG: &str = "https://api.us.ovhcloud.com/1.0/order/catalog/public/cloud?ovhSubsidiary=US";

/// The GitHub workflow that deletes overdue servers.
const WORKFLOW: &str = "cloud-reap.yml";

/// Its last finished run must be this recent, when the watchdog on this PC
/// has not passed. GitHub can start scheduled runs hours late.
const WORKFLOW_FRESH: i64 = 2 * HOUR;

/// The deadline when none is asked for, and the longest allowed.
const USUAL_HOURS: i64 = 4;
const MOST_HOURS: i64 = 12;

/// How long a new server may take to be ready, and how often to look.
const READY_WITHIN: i64 = 15 * MINUTE;
const LOOK_EVERY: std::time::Duration = std::time::Duration::from_secs(15);

/// The script the server runs to delete itself.
const REAPER: &str = include_str!("reaper.sh");

/// The script the server runs to report its status to storage.
const STATUS: &str = include_str!("status.sh");

/// What `up` was asked for.
#[derive(Debug, PartialEq, Eq)]
pub struct Request {
    size: &'static Size,
    hours: i64,
    self_delete: bool,
}

/// Reads `[SIZE [HOURS]] [--no-self-delete]`.
pub fn request(arguments: &[&str]) -> Result<Request, TaskError> {
    let usage = || {
        let names: Vec<&str> = SIZES.iter().map(|size| size.name).collect();
        TaskError::Usage(format!(
            "usage: cargo xtask cloud up [SIZE [HOURS]] [--no-self-delete]\n\
             SIZE is one of {}, {} by default; HOURS is 1 to {MOST_HOURS}, {USUAL_HOURS} by default.\n\
             --no-self-delete is for trying the other safeguards, on the trial size only.",
            names.join(", "),
            SIZES[1].name
        ))
    };
    let (self_delete, arguments) = match arguments {
        [rest @ .., "--no-self-delete"] => (false, rest),
        _ => (true, arguments),
    };
    let (size, hours) = match arguments {
        [] => (SIZES[1].name, None),
        [size] => (*size, None),
        [size, hours] => (*size, Some(*hours)),
        _ => return Err(usage()),
    };
    let size = SIZES
        .iter()
        .find(|known| known.name == size)
        .ok_or_else(usage)?;
    let hours = match hours {
        None => USUAL_HOURS,
        Some(text) => text.parse().map_err(|_| usage())?,
    };
    if !(1..=MOST_HOURS).contains(&hours) || (!self_delete && !size.trial) {
        return Err(usage());
    }
    Ok(Request {
        size,
        hours,
        self_delete,
    })
}

fn refuse(reason: &str) -> TaskError {
    TaskError::Problems(vec![format!("not created: {reason}")])
}

/// The hourly price of a size, from OVH's price list.
fn price(catalog: &str, size: &str) -> Option<u64> {
    let compact: String = catalog.chars().filter(|c| !c.is_whitespace()).collect();
    if !compact.contains("\"currencyCode\":\"USD\"") {
        return None;
    }
    let entry = compact.split("\"planCode\":").find(|entry| {
        entry.starts_with(&format!("\"{size}.consumption\""))
            && entry.contains("\"pricingType\":\"consumption\"")
    })?;
    let after = entry.split_once("\"price\":")?.1;
    let digits: String = after.chars().take_while(char::is_ascii_digit).collect();
    digits.parse().ok()
}

/// A price in dollars: `$0.8616` an hour.
fn dollars(price: u64) -> String {
    format!(
        "${}.{:04}",
        price / 100_000_000,
        price % 100_000_000 / 10_000
    )
}

/// What `hours` cost at `price` an hour, rounded up to the cent.
fn cost(price: u64, hours: i64) -> String {
    let cents = (price * u64::try_from(hours).unwrap_or(0)).div_ceil(1_000_000);
    format!("${}.{:02}", cents / 100, cents % 100)
}

/// Where the watchdog on this PC records its last pass, from the home folder.
const PC_PASS: &str = "calvin-tools/watchdog/last-pass";

/// It runs every 15 minutes, so an older pass means it has stopped.
const PC_FRESH: i64 = 30 * MINUTE;

/// What is known of the two watchdogs that delete overdue servers: the one on
/// this PC, and the GitHub workflow.
pub struct Watchdogs {
    pc: Option<i64>,
    active: Option<String>,
    last: Option<(String, i64)>,
    scheduled: Option<i64>,
}

/// The workflow's newest finished run, of one kind of event or any.
fn last_run(ovh: &mut impl Ovh, event: Option<&str>) -> Option<(String, i64)> {
    let mut arguments = vec!["run", "list", "--workflow", WORKFLOW, "--limit", "10"];
    if let Some(event) = event {
        arguments.extend(["--event", event]);
    }
    arguments.extend([
        "--json",
        "status,conclusion,createdAt",
        "--jq",
        r#"[.[] | select(.status == "completed")][0] | .conclusion + " " + .createdAt"#,
    ]);
    let last = ovh.other("gh", &arguments).ok()?;
    let mut parts = last.split_whitespace();
    let conclusion = parts.next()?.to_string();
    Some((conclusion, super::time::moment(parts.next()?)?))
}

/// Looks at both watchdogs. What cannot be read counts as not known.
pub fn watchdogs(ovh: &mut impl Ovh) -> Watchdogs {
    let pc = ovh.read(&at_home(PC_PASS)).ok();
    let path = format!("repos/{{owner}}/{{repo}}/actions/workflows/{WORKFLOW}");
    let active = ovh.other("gh", &["api", &path, "--jq", ".state"]).ok();
    Watchdogs {
        pc: pc.and_then(|text| super::time::moment(text.trim())),
        active: active.map(|state| state.trim().to_string()),
        last: last_run(ovh, None),
        scheduled: last_run(ovh, Some("schedule")).map(|(_, when)| when),
    }
}

impl Watchdogs {
    fn pc_fresh(&self, now: i64) -> bool {
        self.pc.is_some_and(|when| now - when <= PC_FRESH)
    }

    /// Why GitHub's watchdog does not count, if it does not.
    fn github_fault(&self, now: i64) -> Option<String> {
        match (&self.active, &self.last) {
            (Some(state), _) if state != "active" => {
                Some(format!("workflow is {state}, not active"))
            }
            (None, _) => Some("workflow could not be read".to_string()),
            (_, Some((conclusion, when))) if conclusion != "success" => Some(format!(
                "last run did not pass: {conclusion} {} ago",
                span(now - when)
            )),
            (_, Some((_, when))) if now - when > WORKFLOW_FRESH => {
                Some(format!("last run passed {} ago", span(now - when)))
            }
            (_, None) => Some("workflow has never run".to_string()),
            _ => None,
        }
    }

    /// Lines for people, with warnings for whatever needs looking at.
    #[must_use]
    pub fn report(&self, now: i64) -> Vec<String> {
        let ago = |when: i64| format!("{} ago", span(now - when));
        let mut lines = vec![
            match self.pc {
                Some(when) => format!("watchdog on this PC: last passed {}", ago(when)),
                None => "watchdog on this PC: no pass recorded".to_string(),
            },
            match &self.last {
                Some((conclusion, when)) => {
                    format!("GitHub watchdog: last run {}, {conclusion}", ago(*when))
                }
                None => "GitHub watchdog: no finished run found".to_string(),
            },
            match self.scheduled {
                Some(when) => format!("GitHub watchdog: last run on its schedule {}", ago(when)),
                None => "GitHub watchdog: never run on its schedule yet".to_string(),
            },
        ];
        if !self.pc_fresh(now) {
            lines.push("WARNING: the watchdog on this PC has not passed in 30 minutes; see Task Scheduler, \"Calvin cloud watchdog\"".to_string());
        }
        if self
            .scheduled
            .is_none_or(|when| now - when > WORKFLOW_FRESH)
        {
            lines.push(
                "WARNING: GitHub is not running the watchdog on its schedule; see docs/operations.md 12.3"
                    .to_string(),
            );
        }
        lines
    }
}

/// Fails unless a watchdog has passed recently: the one on this PC within
/// 30 minutes, or the GitHub workflow, active, within 2 hours.
fn watchdog(ovh: &mut impl Ovh) -> TaskResult {
    let dogs = watchdogs(ovh);
    let now = ovh.now();
    for line in dogs.report(now) {
        say(&line);
    }
    match dogs.github_fault(now) {
        Some(fault) if !dogs.pc_fresh(now) => Err(refuse(&format!(
            "no watchdog has passed recently: this PC's {}, and GitHub's {fault}",
            dogs.pc
                .map_or("has never passed".to_string(), |when| format!(
                    "last passed {} ago",
                    span(now - when)
                ))
        ))),
        _ => Ok(()),
    }
}

/// The size's hourly price from OVH's price list, if within what was approved.
fn current_price(ovh: &mut impl Ovh, size: &Size) -> Result<u64, TaskError> {
    let catalog = ovh.other("curl", &["--silent", "--show-error", "--fail", CATALOG])?;
    let price = price(&catalog, size.name)
        .ok_or_else(|| refuse(&format!("no hourly price in US dollars for {}", size.name)))?;
    if price > size.most_price {
        return Err(refuse(&format!(
            "{} now costs {} an hour, more than the {} approved",
            size.name,
            dollars(price),
            dollars(size.most_price)
        )));
    }
    Ok(price)
}

/// The server's own key, from a file of two lines, `client_id=` and
/// `client_secret=`.
fn server_key(text: &str) -> Option<(String, String)> {
    let value = |field: &str| {
        let value = text
            .lines()
            .find_map(|line| line.trim().strip_prefix(field))?
            .trim();
        let plain = value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"._-".contains(&byte));
        (plain && !value.is_empty()).then(|| value.to_string())
    };
    Some((value("client_id=")?, value("client_secret=")?))
}

/// A public SSH key, if the file holds one on a single line.
fn ssh_key(text: &str) -> Option<String> {
    let key = text.trim();
    let plain = key
        .bytes()
        .all(|byte| byte.is_ascii_graphic() || byte == b' ');
    (key.starts_with("ssh-") && plain).then(|| key.to_string())
}

/// The file in the home folder at this path.
fn at_home(path: &str) -> PathBuf {
    let home = env::var_os("USERPROFILE").or_else(|| env::var_os("HOME"));
    home.map_or_else(|| PathBuf::from("."), PathBuf::from)
        .join(path)
}

/// Where the server's key is kept.
fn key_file() -> PathBuf {
    env::var_os("CALVIN_SERVER_KEY").map_or_else(
        || at_home("calvin-tools/ovhcloud/server-key.txt"),
        PathBuf::from,
    )
}

/// What the server is given to delete itself.
struct Reaper<'a> {
    project: &'a str,
    name: &'a str,
    deadline: i64,
    key: &'a (String, String),
    /// Where the server uploads its results, and its status.
    results_link: &'a str,
    status_link: &'a str,
}

/// The server's start-up instructions, for cloud-init.
fn start_up(reaper: &Reaper<'_>, ssh: Option<&str>, self_delete: bool) -> String {
    let indent = |text: &str| {
        text.lines()
            .map(|line| {
                if line.is_empty() {
                    String::new()
                } else {
                    format!("      {line}")
                }
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    let mut lines = vec!["#cloud-config".to_string()];
    if let Some(ssh) = ssh {
        lines.push("ssh_authorized_keys:".to_string());
        lines.push(format!("  - {ssh}"));
    }
    let settings = format!(
        "OVH_ENDPOINT=ovh-us\nOVH_CLIENT_ID={}\nOVH_CLIENT_SECRET={}\n\
         CALVIN_PROJECT={}\nCALVIN_NAME={}\nCALVIN_DEADLINE={}",
        reaper.key.0, reaper.key.1, reaper.project, reaper.name, reaper.deadline
    );
    let service = "[Unit]\nDescription=Deletes this server at its deadline\n\
         After=network-online.target\nWants=network-online.target\n\n\
         [Service]\nExecStart=/usr/local/bin/calvin-reaper\nRestart=on-failure\nRestartSec=60\n\n\
         [Install]\nWantedBy=multi-user.target";
    let status = "[Unit]\nDescription=Reports this server's status to storage\n\
         After=network-online.target\nWants=network-online.target\n\n\
         [Service]\nExecStart=/usr/local/bin/calvin-status\nRestart=always\nRestartSec=60\n\n\
         [Install]\nWantedBy=multi-user.target";
    lines.push("write_files:".to_string());
    for (path, permissions, content) in [
        ("/etc/calvin/reaper.env", "0600", settings.as_str()),
        ("/etc/calvin/results-link", "0600", reaper.results_link),
        ("/etc/calvin/status-link", "0600", reaper.status_link),
        ("/usr/local/bin/calvin-reaper", "0755", REAPER),
        ("/usr/local/bin/calvin-status", "0755", STATUS),
        ("/etc/systemd/system/calvin-reaper.service", "0644", service),
        ("/etc/systemd/system/calvin-status.service", "0644", status),
    ] {
        lines.push(format!("  - path: {path}"));
        lines.push(format!("    permissions: '{permissions}'"));
        lines.push("    content: |".to_string());
        lines.push(indent(content));
    }
    lines.push("runcmd:".to_string());
    lines.push("  - [systemctl, daemon-reload]".to_string());
    lines.push("  - [systemctl, enable, --now, calvin-status.service]".to_string());
    if self_delete {
        lines.push("  - [systemctl, enable, --now, calvin-reaper.service]".to_string());
    }
    lines.join("\n") + "\n"
}

/// The one id a filtered list should give.
fn only_id(listed: &str, what: &str) -> Result<String, TaskError> {
    let ids: Vec<&str> = listed.split_whitespace().collect();
    match ids[..] {
        [id] => Ok(id.to_string()),
        _ => Err(refuse(&format!("expected one {what}, found {}", ids.len()))),
    }
}

/// The ids of the size and of the system image, in the region.
fn parts(ovh: &mut impl Ovh, project: &str, size: &Size) -> Result<(String, String), TaskError> {
    let place = format!("location.region==\"{REGION}\"");
    let flavors = ovh.call(&[
        "cloud",
        "instance",
        "flavor",
        "list",
        "--cloud-project",
        project,
        "--filter",
        &format!("name==\"{}\" && {place}", size.name),
        "-o",
        "id",
    ])?;
    let flavor = only_id(&flavors, &format!("size {} in {REGION}", size.name))?;
    let images = ovh.call(&[
        "cloud",
        "instance",
        "image",
        "list",
        "--cloud-project",
        project,
        "--filter",
        &format!("name==\"{IMAGE}\" && {place}"),
        "-o",
        "id",
    ])?;
    let image = only_id(&images, &format!("image {IMAGE} in {REGION}"))?;
    Ok((flavor, image))
}

/// The links a server uploads its results and its status through. They
/// outlive its deadline, `left` seconds away, by two hours, for a job that
/// ends late.
fn links(
    ovh: &mut impl Ovh,
    project: &str,
    name: &str,
    left: i64,
) -> Result<(String, String), TaskError> {
    let container = store::container(ovh, project)?;
    let lasts = left + 2 * HOUR;
    let results = store::link(ovh, project, &container, "PUT", &store::object(name), lasts)?;
    let status = store::link(
        ovh,
        project,
        &container,
        "PUT",
        &store::status_object(name),
        lasts,
    )?;
    Ok((results, status))
}

/// Rents one server, after the checks and a yes.
pub fn up(ovh: &mut impl Ovh, request: &Request) -> TaskResult {
    let size = request.size;
    let project = project(ovh)?;
    let existing = list(ovh, &project)?;
    if !existing.is_empty() {
        return Err(refuse(&format!(
            "{} server(s) already exist; one at a time, so `cargo xtask cloud down` first",
            existing.len()
        )));
    }
    watchdog(ovh)?;
    let price = current_price(ovh, size)?;
    let key_file = key_file();
    let key = server_key(&ovh.read(&key_file)?).ok_or_else(|| {
        refuse(&format!(
            "{} needs a client_id= line and a client_secret= line",
            key_file.display()
        ))
    })?;
    let ssh = ovh
        .read(&at_home(".ssh/id_ed25519.pub"))
        .ok()
        .and_then(|text| ssh_key(&text));

    let (flavor, image) = parts(ovh, &project, size)?;

    let now = ovh.now();
    let deadline = now + request.hours * HOUR;
    let deadline = deadline - deadline % MINUTE;
    let name = name(deadline);
    let (results_link, status_link) = links(ovh, &project, &name, deadline - now)?;
    say(&format!(
        "about to create {name}: {} in {REGION}, {}",
        size.name,
        if ssh.is_some() {
            "with your SSH key"
        } else {
            "with no SSH key"
        }
    ));
    say(&format!(
        "it costs {} an hour; at most {} by its deadline in {}h, {} if every safeguard but the {MOST_HOURS}-hour limit failed",
        dollars(price),
        cost(price, request.hours),
        request.hours,
        cost(price, MOST_HOURS)
    ));
    if !request.self_delete {
        say("it will NOT delete itself: only the GitHub workflow and `cloud down` will");
    }
    if !ovh.ask("type yes to create it: ") {
        return Err(refuse("not confirmed"));
    }

    let reaper = Reaper {
        project: &project,
        name: &name,
        deadline,
        key: &key,
        results_link: &results_link,
        status_link: &status_link,
    };
    let script = start_up(&reaper, ssh.as_deref(), request.self_delete);
    ovh.call(&[
        "cloud",
        "instance",
        "create",
        REGION,
        "--cloud-project",
        &project,
        "--name",
        &name,
        "--flavor",
        &flavor,
        "--boot-from.image",
        &image,
        "--network.public",
        "--user-data",
        &script,
    ])?;
    let server = ready(ovh, &project, &name)?;
    say(&ovh.call(&[
        "cloud",
        "instance",
        "get",
        &server.id,
        "--cloud-project",
        &project,
    ])?);
    say(&format!(
        "{name} is ready. It will be deleted by {} from now at the latest; \
         `cargo xtask cloud down` deletes it sooner",
        span(deadline - ovh.now())
    ));
    Ok(())
}

/// Waits until the new server is ready. One that fails or takes too long is
/// deleted at once.
fn ready(ovh: &mut impl Ovh, project: &str, name: &str) -> Result<Server, TaskError> {
    let started = ovh.now();
    loop {
        let found = list(ovh, project)?
            .into_iter()
            .find(|server| server.name == name);
        let late = ovh.now() - started >= READY_WITHIN;
        match found {
            Some(server) if server.status == "READY" => return Ok(server),
            Some(server) if server.status == "ERROR" || late => {
                super::delete(ovh, project, &server)?;
                return Err(TaskError::Problems(vec![format!(
                    "{name} was {} after {}, so it has been deleted",
                    server.status,
                    span(ovh.now() - started)
                )]));
            }
            None if late => {
                return Err(TaskError::Problems(vec![format!(
                    "{name} never appeared; run `cargo xtask cloud status` to check"
                )]));
            }
            _ => ovh.pause(LOOK_EVERY),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cloud::tests::{Fake, server};
    use crate::cloud::time::tests::EVENING;

    #[test]
    fn requests_are_read_with_care() {
        let read =
            |arguments: &[&str]| request(arguments).map(|r| (r.size.name, r.hours, r.self_delete));
        assert_eq!(read(&[]).unwrap(), ("c3-64", 4, true));
        assert_eq!(read(&["c3-4"]).unwrap(), ("c3-4", 4, true));
        assert_eq!(read(&["c3-64", "12"]).unwrap(), ("c3-64", 12, true));
        assert_eq!(
            read(&["c3-4", "1", "--no-self-delete"]).unwrap(),
            ("c3-4", 1, false)
        );
        for wrong in [
            &["c3-128"][..],
            &["c3-64", "13"],
            &["c3-64", "0"],
            &["c3-64", "many"],
            &["c3-64", "4", "x"],
            &["c3-64", "--no-self-delete"],
        ] {
            let error = request(wrong).unwrap_err().to_string();
            assert!(error.starts_with("usage"), "{wrong:?}");
        }
    }

    const CATALOG_PART: &str = r#"{ "locale": { "currencyCode": "USD" }, "addons": [
        { "planCode": "c3-4.consumption", "pricingType": "consumption",
          "pricings": [ { "description": "hourly prices", "price": 5400000 } ] },
        { "planCode": "c3-64.monthly.postpaid", "pricingType": "rental",
          "pricings": [ { "price": 99 } ] },
        { "planCode": "c3-64.consumption", "pricingType": "consumption",
          "pricings": [ { "price": 86160000 } ] } ] }"#;

    #[test]
    fn reads_prices() {
        assert_eq!(price(CATALOG_PART, "c3-4"), Some(5_400_000));
        assert_eq!(price(CATALOG_PART, "c3-64"), Some(86_160_000));
        assert_eq!(price(CATALOG_PART, "c3-8"), None);
        assert_eq!(price(&CATALOG_PART.replace("USD", "EUR"), "c3-4"), None);
        assert_eq!(dollars(86_160_000), "$0.8616");
        assert_eq!(dollars(150_000_000), "$1.5000");
        assert_eq!(cost(86_160_000, 4), "$3.45");
        assert_eq!(cost(86_160_000, 12), "$10.34");
        assert_eq!(cost(5_400_000, 1), "$0.06");
    }

    #[test]
    fn reads_keys() {
        let key = server_key("client_id=US.abc\r\nclient_secret=x_Y-1.2\n").unwrap();
        assert_eq!(key, ("US.abc".to_string(), "x_Y-1.2".to_string()));
        for wrong in [
            "client_id=a",
            "client_id=a\nclient_secret=",
            "client_id=a b\nclient_secret=c",
        ] {
            assert_eq!(server_key(wrong), None, "{wrong}");
        }
        assert_eq!(
            ssh_key("ssh-ed25519 AAAA me@here\n").as_deref(),
            Some("ssh-ed25519 AAAA me@here")
        );
        assert_eq!(ssh_key("-----BEGIN"), None);
        assert_eq!(ssh_key("ssh-ed25519 AAAA\nmore"), None);
        assert!(key_file().to_string_lossy().contains("server-key"));
    }

    #[test]
    fn start_up_installs_the_reaper() {
        let key = ("US.id".to_string(), "secret".to_string());
        let reaper = Reaper {
            project: "abc123",
            name: "calvin-until-20261220T1930Z",
            deadline: EVENING,
            key: &key,
            results_link: "https://store/results/x.tar.gz?sig=1",
            status_link: "https://store/results/x.status.txt?sig=2",
        };
        let script = start_up(&reaper, Some("ssh-ed25519 AAAA me"), true);
        assert!(
            script.starts_with("#cloud-config\nssh_authorized_keys:\n  - ssh-ed25519 AAAA me\n")
        );
        for part in [
            "      OVH_CLIENT_SECRET=secret\n",
            "      CALVIN_DEADLINE=1797795000\n",
            "      CALVIN_NAME=calvin-until-20261220T1930Z\n",
            "    permissions: '0600'\n",
            "  - path: /etc/calvin/results-link\n",
            "      https://store/results/x.tar.gz?sig=1\n",
            "      #!/bin/bash\n",
            "  - [systemctl, enable, --now, calvin-reaper.service]\n",
        ] {
            assert!(script.contains(part), "{part}");
        }
        // Blank lines of the script stay blank, so no line ends in spaces.
        assert!(!script.lines().any(|line| line.ends_with(' ')));
        let quiet = start_up(&reaper, None, false);
        assert!(
            !quiet.contains("ssh_authorized_keys") && !quiet.contains("calvin-reaper.service]")
        );
        assert!(quiet.contains("  - [systemctl, enable, --now, calvin-status.service]\n"));
    }

    /// Runs the reaper script with a pretend `ovhcloud` that records calls.
    fn run_reaper(argument: &str, deadline: i64) -> String {
        let folder =
            env::temp_dir().join(format!("calvin-reaper-{}-{argument}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = |name: &str| folder.join(name).to_string_lossy().replace('\\', "/");
        std::fs::write(folder.join("reaper.sh"), REAPER).unwrap();
        std::fs::write(
            folder.join("ovhcloud"),
            format!(
                "#!/bin/bash\necho \"$@\" >> '{}'\n[ \"$3\" = list ] && echo id-1\nexit 0\n",
                path("calls")
            ),
        )
        .unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let program = folder.join("ovhcloud");
            std::fs::set_permissions(program, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        std::fs::write(
            folder.join("reaper.env"),
            format!("CALVIN_PROJECT=abc123\nCALVIN_NAME=calvin-x\nCALVIN_DEADLINE={deadline}\n"),
        )
        .unwrap();
        // `sh`, not `bash`: on Windows, `bash` may be the one for Linux
        // inside Windows, which cannot see these files.
        let status = std::process::Command::new("sh")
            .arg(path("reaper.sh"))
            .arg(argument)
            .env("CALVIN_REAPER_ENV", path("reaper.env"))
            .env("CALVIN_OVHCLOUD", path("ovhcloud"))
            .output()
            .unwrap();
        assert!(status.status.success(), "{status:?}");
        let calls = std::fs::read_to_string(folder.join("calls")).unwrap();
        std::fs::remove_dir_all(&folder).unwrap();
        calls
    }

    #[test]
    fn the_status_says_what_the_job_is_doing() {
        let folder = env::temp_dir().join(format!("calvin-status-{}", std::process::id()));
        let job = folder.join("job");
        std::fs::create_dir_all(&job).unwrap();
        let path = |name: &str| folder.join(name).to_string_lossy().replace('\\', "/");
        std::fs::write(folder.join("status.sh"), STATUS).unwrap();
        std::fs::write(job.join("stage"), "train\n").unwrap();
        std::fs::write(job.join("job.log"), "one\ntwo\n").unwrap();
        std::fs::write(folder.join("link"), "https://store/s?sig=2").unwrap();
        std::fs::write(
            folder.join("reaper.env"),
            "CALVIN_NAME=calvin-x\nCALVIN_DEADLINE=0\n",
        )
        .unwrap();
        std::fs::write(
            folder.join("curl"),
            format!(
                "#!/bin/bash\ncp \"$5\" '{}'\necho \"$6\" > '{}'\n",
                path("sent"),
                path("sent-to")
            ),
        )
        .unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let program = folder.join("curl");
            std::fs::set_permissions(program, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let output = std::process::Command::new("sh")
            .arg(path("status.sh"))
            .arg("once")
            .env("CALVIN_REAPER_ENV", path("reaper.env"))
            .env("CALVIN_STATUS_LINK", path("link"))
            .env("CALVIN_JOB", path("job"))
            .env("CALVIN_CURL", path("curl"))
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        let sent = std::fs::read_to_string(folder.join("sent")).unwrap();
        assert!(sent.starts_with("server: calvin-x\nat: "), "{sent}");
        assert!(
            sent.contains("job: running\nstage: train\nlog:\n  one\n  two\n"),
            "{sent}"
        );
        let to = std::fs::read_to_string(folder.join("sent-to")).unwrap();
        assert_eq!(to.trim(), "https://store/s?sig=2");
        // A failed upload is reported as failed.
        std::fs::write(folder.join("curl"), "#!/bin/bash\nexit 22\n").unwrap();
        let failed = std::process::Command::new("sh")
            .arg(path("status.sh"))
            .arg("once")
            .env("CALVIN_REAPER_ENV", path("reaper.env"))
            .env("CALVIN_STATUS_LINK", path("link"))
            .env("CALVIN_JOB", path("job"))
            .env("CALVIN_CURL", path("curl"))
            .output()
            .unwrap();
        assert!(!failed.status.success(), "{failed:?}");
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn the_reaper_deletes_its_own_server() {
        let expected = "cloud instance list --cloud-project abc123 \
            --filter targetSpec.name==\"calvin-x\" -o id\n\
            cloud instance delete id-1 --cloud-project abc123\n";
        // At once when asked, and when the deadline has passed.
        assert_eq!(run_reaper("now", i64::MAX), expected);
        assert_eq!(run_reaper("later", 0), expected);
    }

    fn ready_to_rent(now: i64) -> Fake {
        let mut ovh = Fake::new(Vec::new(), now);
        ovh.answers = vec![
            ("gh api".to_string(), "active\n".to_string()),
            (
                "gh run".to_string(),
                "success 2026-12-20T19:00:00Z\n".to_string(),
            ),
            ("curl".to_string(), CATALOG_PART.to_string()),
            ("flavor list".to_string(), "flavor-1\n".to_string()),
            ("image list".to_string(), "image-1\n".to_string()),
            (
                "bucket list".to_string(),
                "calvin-results-ab12\n".to_string(),
            ),
            (
                "generate-presigned-url".to_string(),
                "https://store/results/x.tar.gz?sig=1\n".to_string(),
            ),
            ("instance get".to_string(), "a server\n".to_string()),
        ];
        ovh.files = vec![
            (
                "server-key.txt".to_string(),
                "client_id=US.id\nclient_secret=s3\n".to_string(),
            ),
            (
                "id_ed25519.pub".to_string(),
                "ssh-ed25519 AAAA me\n".to_string(),
            ),
        ];
        ovh.yes = true;
        ovh
    }

    #[test]
    fn rents_one_server_after_a_yes() {
        let mut ovh = ready_to_rent(EVENING);
        ovh.ready_after = 2;
        up(&mut ovh, &request(&["c3-4", "2"]).unwrap()).unwrap();
        let create = ovh
            .calls
            .iter()
            .find(|call| call.contains("instance create"))
            .unwrap();
        assert!(create.starts_with(
            "cloud instance create US-EAST-VA-1 --cloud-project abc123 \
             --name calvin-until-20261220T2130Z --flavor flavor-1 --boot-from.image image-1 \
             --network.public --user-data #cloud-config"
        ));
        assert!(create.contains("CALVIN_DEADLINE=1797802200"));
        assert!(ovh.asked.contains("type yes"));
        for call in &ovh.calls {
            assert!(
                !call.contains("lock") && !call.contains("monthly"),
                "{call}"
            );
        }
        assert_eq!(ovh.servers.len(), 1);
    }

    #[test]
    fn rents_nothing_without_a_yes() {
        let mut ovh = ready_to_rent(EVENING);
        ovh.yes = false;
        let error = up(&mut ovh, &request(&[]).unwrap())
            .unwrap_err()
            .to_string();
        assert!(error.contains("not confirmed"), "{error}");
        assert!(
            !ovh.calls
                .iter()
                .any(|call| call.contains("instance create"))
        );
    }

    /// A name, a change that removes one safeguard, and what the refusal says.
    type Case = (&'static str, fn(&mut Fake), &'static str);

    #[test]
    fn refuses_when_a_safeguard_is_missing() {
        let cases: [Case; 8] = [
            (
                "one at a time",
                |ovh| ovh.servers.push(server("a", EVENING, "x")),
                "already exist",
            ),
            (
                "workflow off",
                |ovh| ovh.answer("gh api", "disabled_inactivity\n"),
                "not active",
            ),
            (
                "workflow failing",
                |ovh| ovh.answer("gh run", "failure 2026-12-20T19:00:00Z\n"),
                "did not pass",
            ),
            (
                "workflow stale",
                |ovh| ovh.answer("gh run", "success 2026-12-20T16:00:00Z\n"),
                "last run passed 3h 30m ago",
            ),
            (
                "price rise",
                |ovh| ovh.answer("curl", &CATALOG_PART.replace("86160000", "150000000")),
                "more than the $1.0000",
            ),
            (
                "no price",
                |ovh| ovh.answer("curl", "{}"),
                "no hourly price",
            ),
            (
                "no key",
                |ovh| ovh.files.retain(|file| file.0 != "server-key.txt"),
                "server-key",
            ),
            (
                "bad key",
                |ovh| ovh.files[0].1 = "client_id=x\n".to_string(),
                "client_secret= line",
            ),
        ];
        for (case, change, expected) in cases {
            let mut ovh = ready_to_rent(EVENING);
            change(&mut ovh);
            let error = up(&mut ovh, &request(&[]).unwrap())
                .unwrap_err()
                .to_string();
            assert!(error.contains(expected), "{case}: {error}");
            assert!(ovh.asked.is_empty(), "{case}");
        }
        let mut ovh = ready_to_rent(EVENING);
        ovh.answer("image list", "a\nb\n");
        let error = up(&mut ovh, &request(&[]).unwrap())
            .unwrap_err()
            .to_string();
        assert!(error.contains("expected one image Ubuntu 24.04"), "{error}");
    }

    #[test]
    fn either_watchdog_will_do() {
        // The PC's watchdog passed 10 minutes ago, so GitHub's may be failing.
        let mut ovh = ready_to_rent(EVENING);
        ovh.answer("gh run", "failure 2026-12-20T19:00:00Z\n");
        ovh.files
            .push(("last-pass".to_string(), "2026-12-20T19:20:00Z".to_string()));
        up(&mut ovh, &request(&["c3-4", "1"]).unwrap()).unwrap();
        // Not when its last pass is over 30 minutes old.
        let mut ovh = ready_to_rent(EVENING);
        ovh.answer("gh run", "failure 2026-12-20T19:00:00Z\n");
        ovh.files
            .push(("last-pass".to_string(), "2026-12-20T18:50:00Z".to_string()));
        let error = up(&mut ovh, &request(&[]).unwrap())
            .unwrap_err()
            .to_string();
        assert!(error.contains("this PC's last passed 40m ago"), "{error}");
    }

    #[test]
    fn the_report_warns_about_what_needs_looking_at() {
        let mut ovh = ready_to_rent(EVENING);
        let dogs = watchdogs(&mut ovh);
        let report = dogs.report(EVENING).join("\n");
        assert!(
            report.contains("watchdog on this PC: no pass recorded"),
            "{report}"
        );
        assert!(
            report.contains("GitHub watchdog: last run 30m ago, success"),
            "{report}"
        );
        assert!(
            report.contains("last run on its schedule 30m ago"),
            "{report}"
        );
        assert!(
            report.contains("WARNING: the watchdog on this PC"),
            "{report}"
        );
        assert!(
            !report.contains("not running the watchdog on its schedule"),
            "{report}"
        );
        ovh.answers.clear();
        ovh.files
            .push(("last-pass".to_string(), "2026-12-20T19:25:00Z".to_string()));
        let report = watchdogs(&mut ovh).report(EVENING).join("\n");
        assert!(report.contains("last passed 5m ago"), "{report}");
        assert!(report.contains("no finished run found"), "{report}");
        assert!(report.contains("never run on its schedule yet"), "{report}");
        assert!(
            report.contains("WARNING: GitHub is not running"),
            "{report}"
        );
        assert!(
            !report.contains("WARNING: the watchdog on this PC"),
            "{report}"
        );
        let quiet = Watchdogs {
            pc: None,
            active: None,
            last: None,
            scheduled: None,
        };
        assert!(
            quiet
                .github_fault(EVENING)
                .unwrap()
                .contains("could not be read")
        );
        let never = Watchdogs {
            pc: None,
            active: Some("active".to_string()),
            last: None,
            scheduled: None,
        };
        assert!(never.github_fault(EVENING).unwrap().contains("never run"));
    }

    #[test]
    fn a_server_that_is_not_ready_in_time_is_deleted() {
        let mut ovh = ready_to_rent(EVENING);
        ovh.ready_after = 1000;
        let error = up(&mut ovh, &request(&["c3-4"]).unwrap())
            .unwrap_err()
            .to_string();
        assert!(error.contains("so it has been deleted"), "{error}");
        assert!(
            ovh.calls
                .iter()
                .any(|call| call.contains("instance delete"))
        );
        let mut ovh = ready_to_rent(EVENING);
        ovh.fails_to_appear = true;
        let error = up(&mut ovh, &request(&["c3-4"]).unwrap())
            .unwrap_err()
            .to_string();
        assert!(error.contains("never appeared"), "{error}");
        let mut ovh = ready_to_rent(EVENING);
        ovh.files.retain(|file| file.0 != "id_ed25519.pub");
        ovh.ready_after = 0;
        up(
            &mut ovh,
            &request(&["c3-4", "1", "--no-self-delete"]).unwrap(),
        )
        .unwrap();
        let create = ovh
            .calls
            .iter()
            .find(|call| call.contains("instance create"))
            .unwrap();
        assert!(
            !create.contains("calvin-reaper.service]") && !create.contains("ssh_authorized_keys")
        );
        assert!(create.contains("calvin-status.service]"));
    }
}
