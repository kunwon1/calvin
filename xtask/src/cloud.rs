// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! Servers rented from OVH, through OVH's own `ovhcloud` program.
//!
//! A server costs money for as long as it exists, even switched off, so
//! everything here is about making sure none is forgotten:
//!
//! - every server in the project lives at most [`MOST_LIFE`], whatever made it;
//! - a server's name carries its deadline, `calvin-until-20261220T1930Z`, and
//!   it is deleted once that passes;
//! - `reap` deletes whatever is overdue and is safe to run as often as wanted;
//!   `down` deletes everything and waits until OVH confirms it is gone.
//!
//! The project holds only Calvin's servers, so "everything" is safe to mean
//! everything. `ovhcloud` must be on the `PATH` or named by the `OVHCLOUD`
//! variable, and logged in. It reads a saved login from the folder it starts
//! in, so it is started in the home folder; given a key in the `OVH_CLIENT_ID`
//! and `OVH_CLIENT_SECRET` variables instead, as a restricted key is, it is
//! started where no saved login can be found, because it refuses to choose
//! between two.

use std::env;
use std::path::PathBuf;
use std::process::Command;
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::{TaskError, TaskResult, say};

/// The OVH Public Cloud project that holds Calvin's servers.
const PROJECT: &str = "calvin-dev";

/// The longest any server in the project may exist, in seconds.
pub const MOST_LIFE: i64 = 12 * HOUR;

/// How a server's name begins, before its deadline.
const PREFIX: &str = "calvin-until-";

/// The fields read for each server: its name last, as it may hold spaces.
const FIELDS: &str = r#"id+" "+createdAt+" "+resourceStatus+" "+targetSpec.name"#;

/// How long `down` waits for OVH to confirm, and how often it asks.
const CONFIRM_WITHIN: Duration = Duration::from_mins(10);
const ASK_EVERY: Duration = Duration::from_secs(15);

const MINUTE: i64 = 60;
const HOUR: i64 = 60 * MINUTE;
const DAY: i64 = 24 * HOUR;

/// The way to OVH: a program to call, and time passing.
pub trait Ovh {
    /// Runs `ovhcloud` with these arguments and returns what it prints.
    fn call(&mut self, arguments: &[&str]) -> Result<String, TaskError>;

    /// Waits.
    fn pause(&mut self, time: Duration);

    /// Seconds since 1970 began, in UTC.
    fn now(&self) -> i64;
}

/// The real `ovhcloud` program and the real clock.
pub struct Program {
    path: String,
}

impl Program {
    /// The program the `OVHCLOUD` variable names, or `ovhcloud`.
    pub fn new() -> Self {
        let path = env::var("OVHCLOUD").unwrap_or_else(|_| "ovhcloud".to_string());
        Self { path }
    }
}

impl Ovh for Program {
    fn call(&mut self, arguments: &[&str]) -> Result<String, TaskError> {
        run(&self.path, arguments)
    }

    fn pause(&mut self, time: Duration) {
        thread::sleep(time);
    }

    fn now(&self) -> i64 {
        let since = SystemTime::now().duration_since(UNIX_EPOCH);
        since.map_or(0, |time| i64::try_from(time.as_secs()).unwrap_or(i64::MAX))
    }
}

/// Runs a program in [`folder`] and returns what it prints, or what
/// went wrong in its own words.
fn run(program: &str, arguments: &[&str]) -> Result<String, TaskError> {
    let description = format!("{program} {}", arguments.join(" "));
    let output = Command::new(program)
        .args(arguments)
        .current_dir(folder(env::var_os("OVH_CLIENT_ID").is_some()))
        .output()
        .map_err(|error| TaskError::Io(description.clone(), error))?;
    let printed = String::from_utf8_lossy(&output.stdout).into_owned();
    if output.status.success() {
        Ok(printed)
    } else {
        let complaint = String::from_utf8_lossy(&output.stderr);
        let said = format!("{printed}{complaint}");
        Err(TaskError::Problems(vec![
            format!("failed: {description}"),
            said.trim().to_string(),
        ]))
    }
}

/// Where to start `ovhcloud`: the home folder, where a saved login is, or
/// the temporary folder when a key is given instead.
fn folder(key_given: bool) -> PathBuf {
    if key_given {
        return env::temp_dir();
    }
    env::var_os("USERPROFILE")
        .or_else(|| env::var_os("HOME"))
        .map_or_else(|| PathBuf::from("."), PathBuf::from)
}

/// One server, as OVH describes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Server {
    id: String,
    created: i64,
    status: String,
    name: String,
}

/// What should happen to a server now.
#[derive(Debug, PartialEq, Eq)]
pub enum Verdict {
    /// It may stay this many more seconds.
    Keep(i64),
    /// OVH is already deleting it.
    Going,
    /// It must go, for this reason.
    Delete(String),
}

/// Decides a server's fate at a moment.
pub fn judge(server: &Server, now: i64) -> Verdict {
    if server.status == "DELETING" {
        return Verdict::Going;
    }
    let last = server.created.saturating_add(MOST_LIFE);
    if now >= last {
        return Verdict::Delete(format!("it has existed {}", span(now - server.created)));
    }
    match deadline(&server.name) {
        Some(deadline) if now >= deadline => {
            Verdict::Delete(format!("its deadline passed {} ago", span(now - deadline)))
        }
        Some(deadline) => Verdict::Keep(deadline.min(last) - now),
        None => Verdict::Keep(last - now),
    }
}

/// The deadline written in a server's name, if it has one.
fn deadline(name: &str) -> Option<i64> {
    let stamp = name.strip_prefix(PREFIX)?;
    let bytes = stamp.as_bytes();
    if bytes.len() != 14 || bytes[8] != b'T' || bytes[13] != b'Z' {
        return None;
    }
    let field = |from: usize, to: usize| -> Option<i64> {
        let text = stamp.get(from..to)?;
        text.bytes()
            .all(|byte| byte.is_ascii_digit())
            .then(|| text.parse().ok())?
    };
    let (hour, minute) = (field(9, 11)?, field(11, 13)?);
    let date = date(field(0, 4)?, field(4, 6)?, field(6, 8)?)?;
    (hour < 24 && minute < 60).then_some(date * DAY + hour * HOUR + minute * MINUTE)
}

/// Reads a time like `2026-12-20T00:31:29.969838-05:00` or one ending in `Z`.
fn moment(text: &str) -> Option<i64> {
    let number = |from: usize, to: usize| -> Option<i64> {
        let part = text.get(from..to)?;
        part.bytes()
            .all(|byte| byte.is_ascii_digit())
            .then(|| part.parse().ok())?
    };
    let bytes = text.as_bytes();
    let marks = [(4, b'-'), (7, b'-'), (10, b'T'), (13, b':'), (16, b':')];
    if marks.iter().any(|&(at, mark)| bytes.get(at) != Some(&mark)) {
        return None;
    }
    let day = date(number(0, 4)?, number(5, 7)?, number(8, 10)?)?;
    let (hour, minute, second) = (number(11, 13)?, number(14, 16)?, number(17, 19)?);
    if hour > 23 || minute > 59 || second > 60 {
        return None;
    }
    let mut rest = text.get(19..)?;
    if let Some(fraction) = rest.strip_prefix('.') {
        let digits = fraction.bytes().take_while(u8::is_ascii_digit).count();
        rest = &fraction[digits..];
    }
    let offset = match rest.as_bytes() {
        [b'Z'] => 0,
        [sign @ (b'+' | b'-'), _, _, b':', _, _] => {
            let hours = rest.get(1..3)?.parse::<i64>().ok()?;
            let minutes = rest.get(4..6)?.parse::<i64>().ok()?;
            let size = hours * HOUR + minutes * MINUTE;
            if *sign == b'+' { size } else { -size }
        }
        _ => return None,
    };
    Some(day * DAY + hour * HOUR + minute * MINUTE + second - offset)
}

/// Days since 1970 began, for a date that exists.
///
/// The arithmetic counts years from March, so that the leap day falls last.
fn date(year: i64, month: i64, day: i64) -> Option<i64> {
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let length = match month {
        2 if leap => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        1..=12 => 31,
        _ => return None,
    };
    if !(1..=length).contains(&day) {
        return None;
    }
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let of_era = year - era * 400;
    let shifted = (month + 9) % 12;
    let of_year = (153 * shifted + 2) / 5 + day - 1;
    let of_era_days = of_era * 365 + of_era / 4 - of_era / 100 + of_year;
    Some(era * 146_097 + of_era_days - 719_468)
}

/// A length of time for people: `2h 05m`, or `7m` under an hour.
fn span(seconds: i64) -> String {
    let minutes = seconds.max(0) / MINUTE;
    if minutes < 60 {
        format!("{minutes}m")
    } else {
        format!("{}h {:02}m", minutes / 60, minutes % 60)
    }
}

/// Reads the list of servers, one per line as [`FIELDS`] asks.
fn servers(listed: &str) -> Result<Vec<Server>, TaskError> {
    listed
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| {
            let unreadable = || TaskError::Problems(vec![format!("cannot read server: {line}")]);
            let mut parts = line.trim().splitn(4, ' ');
            let mut part = || parts.next().ok_or_else(unreadable);
            let (id, created, status, name) = (part()?, part()?, part()?, part()?);
            Ok(Server {
                id: id.to_string(),
                created: moment(created).ok_or_else(unreadable)?,
                status: status.to_string(),
                name: name.to_string(),
            })
        })
        .collect()
}

/// The project's id, found by its name.
fn project(ovh: &mut impl Ovh) -> Result<String, TaskError> {
    let filter = format!("name==\"{PROJECT}\"");
    let listed = ovh.call(&["cloud", "project", "list", "--filter", &filter, "-o", "id"])?;
    let ids: Vec<&str> = listed.split_whitespace().collect();
    match ids[..] {
        [id] => Ok(id.to_string()),
        _ => Err(TaskError::Problems(vec![format!(
            "expected one project named {PROJECT}, found {}",
            ids.len()
        )])),
    }
}

/// Every server in the project.
fn list(ovh: &mut impl Ovh, project: &str) -> Result<Vec<Server>, TaskError> {
    let arguments = ["cloud", "instance", "list", "--cloud-project", project];
    servers(&ovh.call(&[&arguments[..], &["-o", FIELDS]].concat())?)
}

fn delete(ovh: &mut impl Ovh, project: &str, server: &Server) -> TaskResult {
    let arguments = ["cloud", "instance", "delete", &server.id];
    ovh.call(&[&arguments[..], &["--cloud-project", project]].concat())
        .map(drop)
}

/// One line about a server.
fn describe(server: &Server, now: i64) -> String {
    let fate = match judge(server, now) {
        Verdict::Keep(left) => format!("deleted in {} at the latest", span(left)),
        Verdict::Going => "being deleted".to_string(),
        Verdict::Delete(why) => format!("overdue: {why}"),
    };
    format!(
        "{} {} {}, up {}, {fate}",
        server.name,
        server.id,
        server.status,
        span(now - server.created)
    )
}

/// Shows every server in the project and when each will be gone.
pub fn status(ovh: &mut impl Ovh) -> TaskResult {
    let project = project(ovh)?;
    let servers = list(ovh, &project)?;
    let now = ovh.now();
    say(&format!("{} servers in {PROJECT}", servers.len()));
    for server in &servers {
        say(&describe(server, now));
    }
    Ok(())
}

/// Deletes every overdue server. Fails if any could not be deleted, so that
/// whoever runs it hears about it.
pub fn reap(ovh: &mut impl Ovh) -> TaskResult {
    let project = project(ovh)?;
    let now = ovh.now();
    let mut failures = Vec::new();
    let servers = list(ovh, &project)?;
    let overdue = servers
        .iter()
        .filter(|server| matches!(judge(server, now), Verdict::Delete(_)));
    say(&format!(
        "{} servers in {PROJECT}, {} overdue",
        servers.len(),
        overdue.count()
    ));
    for server in servers {
        if let Verdict::Delete(why) = judge(&server, now) {
            say(&format!("deleting {} {}: {why}", server.name, server.id));
            if let Err(error) = delete(ovh, &project, &server) {
                failures.push(error.to_string());
            }
        }
    }
    finish(failures)
}

/// Deletes every server in the project, then waits until OVH lists none.
pub fn down(ovh: &mut impl Ovh) -> TaskResult {
    let project = project(ovh)?;
    let mut failures = Vec::new();
    for server in list(ovh, &project)? {
        if server.status != "DELETING" {
            say(&format!("deleting {} {}", server.name, server.id));
            if let Err(error) = delete(ovh, &project, &server) {
                failures.push(error.to_string());
            }
        }
    }
    finish(failures)?;
    let mut waited = Duration::ZERO;
    loop {
        let left = list(ovh, &project)?;
        if left.is_empty() {
            say(&format!("no servers left in {PROJECT}"));
            return Ok(());
        }
        if waited >= CONFIRM_WITHIN {
            let names = left.iter().map(|server| server.name.as_str());
            return Err(TaskError::Problems(vec![format!(
                "still there after {}: {}",
                span(i64::try_from(waited.as_secs()).unwrap_or(i64::MAX)),
                names.collect::<Vec<_>>().join(", ")
            )]));
        }
        ovh.pause(ASK_EVERY);
        waited += ASK_EVERY;
    }
}

fn finish(failures: Vec<String>) -> TaskResult {
    if failures.is_empty() {
        Ok(())
    } else {
        Err(TaskError::Problems(failures))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PROJECT_ID: &str = "abc123";

    // Naming servers belongs to `cloud up`, which comes next; until then
    // only the tests make names.

    /// The name for a server that should be gone at `deadline`.
    fn name(deadline: i64) -> String {
        let (year, month, day) = civil(deadline.div_euclid(DAY));
        let minutes = deadline.rem_euclid(DAY) / MINUTE;
        format!(
            "{PREFIX}{year:04}{month:02}{day:02}T{:02}{:02}Z",
            minutes / 60,
            minutes % 60
        )
    }

    /// The date of a day counted from 1970, the reverse of [`date`].
    fn civil(days: i64) -> (i64, i64, i64) {
        let days = days + 719_468;
        let era = days.div_euclid(146_097);
        let of_era = days - era * 146_097;
        let year_of_era = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
        let of_year = of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
        let shifted = (5 * of_year + 2) / 153;
        let day = of_year - (153 * shifted + 2) / 5 + 1;
        let month = if shifted < 10 {
            shifted + 3
        } else {
            shifted - 9
        };
        let year = year_of_era + era * 400 + i64::from(month <= 2);
        (year, month, day)
    }

    /// A pretend OVH: a list of servers that deletions take away from.
    struct Fake {
        servers: Vec<Server>,
        now: i64,
        calls: Vec<String>,
        /// Deleted servers linger this many lists before they go.
        linger: usize,
        deleting: Vec<(String, usize)>,
        /// Deleting this server fails.
        stuck: Option<String>,
        projects: &'static str,
    }

    impl Fake {
        fn new(servers: Vec<Server>, now: i64) -> Self {
            Self {
                servers,
                now,
                calls: Vec::new(),
                linger: 0,
                deleting: Vec::new(),
                stuck: None,
                projects: "abc123\n",
            }
        }

        fn line(server: &Server) -> String {
            let (year, month, day) = civil(server.created.div_euclid(DAY));
            let time = server.created.rem_euclid(DAY);
            format!(
                "{} {year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.5Z {} {}\n",
                server.id,
                time / HOUR,
                time % HOUR / MINUTE,
                time % MINUTE,
                server.status,
                server.name
            )
        }
    }

    impl Ovh for Fake {
        fn call(&mut self, arguments: &[&str]) -> Result<String, TaskError> {
            self.calls.push(arguments.join(" "));
            match arguments {
                [
                    "cloud",
                    "project",
                    "list",
                    "--filter",
                    "name==\"calvin-dev\"",
                    "-o",
                    "id",
                ] => Ok(self.projects.to_string()),
                [
                    "cloud",
                    "instance",
                    "list",
                    "--cloud-project",
                    PROJECT_ID,
                    "-o",
                    FIELDS,
                ] => {
                    for entry in &mut self.deleting {
                        entry.1 = entry.1.saturating_sub(1);
                    }
                    let gone: Vec<String> = self
                        .deleting
                        .iter()
                        .filter(|entry| entry.1 == 0)
                        .map(|entry| entry.0.clone())
                        .collect();
                    self.servers.retain(|server| !gone.contains(&server.id));
                    Ok(self.servers.iter().map(Self::line).collect())
                }
                [
                    "cloud",
                    "instance",
                    "delete",
                    id,
                    "--cloud-project",
                    PROJECT_ID,
                ] => {
                    if self.stuck.as_deref() == Some(*id) {
                        return Err(TaskError::Program(format!("delete {id}")));
                    }
                    let server = self.servers.iter_mut().find(|server| server.id == *id);
                    let server = server.ok_or_else(|| TaskError::Program("no such".into()))?;
                    server.status = "DELETING".to_string();
                    self.deleting.push((id.to_string(), self.linger + 1));
                    Ok(String::new())
                }
                _ => Err(TaskError::Program(arguments.join(" "))),
            }
        }

        fn pause(&mut self, time: Duration) {
            self.now += i64::try_from(time.as_secs()).unwrap();
        }

        fn now(&self) -> i64 {
            self.now
        }
    }

    /// 2026-12-20 19:30 UTC.
    const EVENING: i64 = 1_797_795_000;

    fn server(id: &str, created: i64, name: &str) -> Server {
        Server {
            id: id.to_string(),
            created,
            status: "READY".to_string(),
            name: name.to_string(),
        }
    }

    #[test]
    fn dates_and_days_agree() {
        assert_eq!(date(1970, 1, 1), Some(0));
        assert_eq!(date(2000, 3, 1), Some(11_017));
        assert_eq!(date(2026, 12, 20), Some(EVENING.div_euclid(DAY)));
        assert_eq!(date(1969, 12, 31), Some(-1));
        for day in [-800_000, -1, 0, 59, 60, 11_016, 20_442, 400_000] {
            let (year, month, day_of_month) = civil(day);
            assert_eq!(date(year, month, day_of_month), Some(day));
        }
        assert_eq!(date(2024, 2, 29), Some(19_782));
        for (year, month, day) in [(2026, 2, 29), (1900, 2, 29), (2026, 4, 31), (2026, 13, 1)] {
            assert_eq!(date(year, month, day), None);
        }
        assert_eq!(date(2026, 1, 0), None);
        assert!(date(2000, 2, 29).is_some());
    }

    #[test]
    fn reads_the_times_ovh_writes() {
        assert_eq!(moment("2026-12-20T19:30:00Z"), Some(EVENING));
        assert_eq!(moment("2026-12-20T14:30:00.969838-05:00"), Some(EVENING));
        assert_eq!(moment("2026-12-21T01:00:00+05:30"), Some(EVENING));
        for wrong in [
            "",
            "2026-12-20",
            "2026-12-20T19:30:00",
            "2026-12-20T19:30:00+05",
            "2026-12-20T24:00:00Z",
            "2026-12-20T19:60:00Z",
            "2026-12-20T19:30:61Z",
            "2026-02-30T19:30:00Z",
            "2026/12/20T19:30:00Z",
            "2026-1a-20T19:30:00Z",
            "2026-12-20T19:30:00Zz",
            "2026-12-20T19:30:00+x5:00",
            "2026-12-20T19:30:00+05:x0",
        ] {
            assert_eq!(moment(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn names_carry_deadlines() {
        assert_eq!(name(EVENING), "calvin-until-20261220T1930Z");
        assert_eq!(deadline("calvin-until-20261220T1930Z"), Some(EVENING));
        assert_eq!(deadline(&name(EVENING + 59)), Some(EVENING));
        for other in [
            "calvin-dev-box",
            "calvin-until-20261220T1930",
            "calvin-until-20261220X1930Z",
            "calvin-until-20261220T2460Z",
            "calvin-until-20261220T2400Z",
            "calvin-until-20261232T1930Z",
            "calvin-until-2026122aT1930Z",
            "calvin-until-+2026122T1930Z",
        ] {
            assert_eq!(deadline(other), None, "{other}");
        }
    }

    #[test]
    fn spans_read_well() {
        assert_eq!(span(-5), "0m");
        assert_eq!(span(7 * MINUTE + 59), "7m");
        assert_eq!(span(2 * HOUR + 5 * MINUTE), "2h 05m");
        assert_eq!(span(3 * DAY), "72h 00m");
    }

    #[test]
    fn servers_go_at_their_deadline() {
        let ours = server("a", EVENING - HOUR, &name(EVENING + 3 * HOUR));
        assert_eq!(judge(&ours, EVENING), Verdict::Keep(3 * HOUR));
        let at = EVENING + 3 * HOUR;
        assert!(matches!(judge(&ours, at), Verdict::Delete(why) if why.contains("deadline")));
    }

    #[test]
    fn nothing_lives_past_twelve_hours() {
        // A deadline further away than twelve hours does not count...
        let greedy = server("a", EVENING, &name(EVENING + 3 * DAY));
        assert_eq!(judge(&greedy, EVENING + HOUR), Verdict::Keep(11 * HOUR));
        let late = EVENING + MOST_LIFE;
        assert!(matches!(judge(&greedy, late), Verdict::Delete(why) if why.contains("12h")));
        // ...and neither does a server made by hand, without one.
        let handmade = server("b", EVENING, "my test box");
        assert_eq!(judge(&handmade, EVENING), Verdict::Keep(MOST_LIFE));
        assert!(matches!(judge(&handmade, late), Verdict::Delete(_)));
    }

    #[test]
    fn servers_being_deleted_are_left_alone() {
        let mut going = server("a", EVENING - DAY, "x");
        going.status = "DELETING".to_string();
        assert_eq!(judge(&going, EVENING), Verdict::Going);
        assert!(describe(&going, EVENING).ends_with("being deleted"));
    }

    #[test]
    fn reads_the_server_list() {
        let fresh = server("a", EVENING, "calvin-until-20261220T2330Z");
        let spaced = server("b", EVENING, "made by hand");
        let listed = Fake::line(&fresh) + "\n" + &Fake::line(&spaced);
        assert_eq!(servers(&listed).unwrap(), [fresh, spaced]);
        assert_eq!(servers("").unwrap(), []);
        for wrong in ["a", "a 2026-12-20T19:30:00Z READY", "a yesterday READY x"] {
            assert!(servers(wrong).is_err(), "{wrong}");
        }
    }

    #[test]
    fn reaping_deletes_only_the_overdue() {
        let mut ovh = Fake::new(
            vec![
                server("keep", EVENING - HOUR, &name(EVENING + HOUR)),
                server("late", EVENING - 2 * HOUR, &name(EVENING - MINUTE)),
                server("old", EVENING - 13 * HOUR, "made by hand"),
            ],
            EVENING,
        );
        reap(&mut ovh).unwrap();
        let deleted: Vec<&str> = ovh
            .calls
            .iter()
            .filter_map(|call| call.strip_prefix("cloud instance delete "))
            .collect();
        assert_eq!(
            deleted,
            ["late --cloud-project abc123", "old --cloud-project abc123"]
        );
        // Running it again finds nothing more to do.
        let before = ovh.calls.len();
        reap(&mut ovh).unwrap();
        assert_eq!(ovh.calls.len(), before + 2);
        status(&mut ovh).unwrap();
    }

    #[test]
    fn reaping_reports_a_delete_that_fails() {
        let mut ovh = Fake::new(
            vec![
                server("stuck", EVENING - DAY, "x"),
                server("fine", EVENING - DAY, "y"),
            ],
            EVENING,
        );
        ovh.stuck = Some("stuck".to_string());
        let error = reap(&mut ovh).unwrap_err().to_string();
        assert!(error.contains("delete stuck"), "{error}");
        // The other server was still deleted.
        assert!(ovh.calls.iter().any(|call| call.contains("delete fine")));
    }

    #[test]
    fn down_waits_until_everything_is_gone() {
        let mut ovh = Fake::new(
            vec![
                server("a", EVENING, &name(EVENING + HOUR)),
                server("b", EVENING, "made by hand"),
            ],
            EVENING,
        );
        ovh.linger = 3;
        down(&mut ovh).unwrap();
        assert_eq!(ovh.servers, []);
        assert_eq!(ovh.now, EVENING + 3 * 15);
    }

    #[test]
    fn down_gives_up_loudly() {
        let mut ovh = Fake::new(vec![server("a", EVENING, "x")], EVENING);
        ovh.linger = 1000;
        let error = down(&mut ovh).unwrap_err().to_string();
        assert!(error.contains("still there after 10m: x"), "{error}");
        let mut ovh = Fake::new(vec![server("a", EVENING, "x")], EVENING);
        ovh.stuck = Some("a".to_string());
        assert!(down(&mut ovh).is_err());
    }

    #[test]
    fn down_does_not_delete_twice() {
        let mut going = server("a", EVENING, "x");
        going.status = "DELETING".to_string();
        let mut ovh = Fake::new(vec![going], EVENING);
        ovh.deleting.push(("a".to_string(), 2));
        down(&mut ovh).unwrap();
        assert!(!ovh.calls.iter().any(|call| call.contains("delete")));
    }

    #[test]
    fn needs_exactly_one_project() {
        for projects in ["", "abc123\ndef456\n"] {
            let mut ovh = Fake::new(Vec::new(), EVENING);
            ovh.projects = projects;
            let error = status(&mut ovh).unwrap_err().to_string();
            assert!(error.contains("expected one project named calvin-dev"));
        }
        let mut ovh = Fake::new(Vec::new(), EVENING);
        status(&mut ovh).unwrap();
        assert!(ovh.call(&["dance"]).is_err());
    }

    #[test]
    fn runs_programs_in_the_home_folder() {
        assert!(
            run("git", &["--version"])
                .unwrap()
                .starts_with("git version")
        );
        let error = run("git", &["no-such-command"]).unwrap_err().to_string();
        assert!(error.starts_with("failed: git no-such-command"), "{error}");
        assert!(run("no-such-program", &[]).is_err());
        let mut program = Program {
            path: "git".to_string(),
        };
        assert!(program.call(&["--version"]).is_ok());
        program.pause(Duration::ZERO);
        assert!(program.now() > EVENING - 365 * DAY);
        assert!(Program::new().path.contains("ovhcloud") || env::var("OVHCLOUD").is_ok());
        assert!(folder(false).is_dir());
        assert_eq!(folder(true), env::temp_dir());
    }
}
