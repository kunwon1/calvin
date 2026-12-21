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
use std::fs;
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub mod job;
mod store;
mod time;
pub mod up;

use time::{HOUR, deadline, moment, span};

use crate::{TaskError, TaskResult, say, shell};

/// The OVH Public Cloud project that holds Calvin's servers.
const PROJECT: &str = "calvin-dev";

/// The longest any server in the project may exist, in seconds.
pub const MOST_LIFE: i64 = 12 * HOUR;

/// The fields read for each server: its name last, as it may hold spaces.
const FIELDS: &str = r#"id+" "+createdAt+" "+resourceStatus+" "+targetSpec.name"#;

/// How long `down` waits for OVH to confirm, and how often it asks.
const CONFIRM_WITHIN: Duration = Duration::from_mins(10);
const ASK_EVERY: Duration = Duration::from_secs(15);

/// The world outside: OVH's program, others, files, a person, and time.
pub trait Ovh {
    /// Runs `ovhcloud` with these arguments and returns what it prints.
    fn call(&mut self, arguments: &[&str]) -> Result<String, TaskError>;

    /// Runs another program, `gh` or `curl`, from the repository.
    fn other(&mut self, program: &str, arguments: &[&str]) -> Result<String, TaskError>;

    /// Reads a file.
    fn read(&mut self, path: &Path) -> Result<String, TaskError>;

    /// Asks the person at the keyboard; only `yes` is yes.
    fn ask(&mut self, question: &str) -> bool;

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

    fn other(&mut self, program: &str, arguments: &[&str]) -> Result<String, TaskError> {
        shell::output(program, arguments)
    }

    fn read(&mut self, path: &Path) -> Result<String, TaskError> {
        fs::read_to_string(path).map_err(|error| TaskError::Io(path.display().to_string(), error))
    }

    fn ask(&mut self, question: &str) -> bool {
        let _ = write!(io::stdout(), "{question}");
        let _ = io::stdout().flush();
        let mut answer = String::new();
        let read = io::stdin().lock().read_line(&mut answer);
        read.is_ok_and(|_| answer.trim() == "yes")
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
    let description = format!("{program} {}", shown(arguments));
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

/// The arguments as they may be shown: a server's start-up script holds its
/// key, so it is left out.
fn shown(arguments: &[&str]) -> String {
    let mut hide = false;
    let shown: Vec<&str> = arguments
        .iter()
        .map(|argument| {
            let this = if hide { "<start-up script>" } else { argument };
            hide = *argument == "--user-data";
            this
        })
        .collect();
    shown.join(" ")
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
        match store::status(ovh, &project, &server.name) {
            Some(status) => {
                for line in status.lines() {
                    say(&format!("    {line}"));
                }
            }
            None => say("    no status reported yet"),
        }
    }
    for line in up::watchdogs(ovh).report(now) {
        say(&line);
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
pub mod tests {
    use super::*;
    use time::tests::EVENING;
    use time::{DAY, MINUTE, civil, name};

    const PROJECT_ID: &str = "abc123";

    /// A pretend world: a list of servers that deletions take away from and
    /// creations add to, set answers for other calls, files and a person.
    pub struct Fake {
        pub servers: Vec<Server>,
        pub now: i64,
        pub calls: Vec<String>,
        /// Deleted servers linger this many lists before they go.
        linger: usize,
        deleting: Vec<(String, usize)>,
        /// Deleting this server fails.
        stuck: Option<String>,
        projects: &'static str,
        /// Answers to calls that contain the first text.
        pub answers: Vec<(String, String)>,
        /// Files, by how their paths end.
        pub files: Vec<(String, String)>,
        /// Whether the person says yes, and what they were asked.
        pub yes: bool,
        pub asked: String,
        /// A created server is ready after this many lists...
        pub ready_after: usize,
        /// ...unless it never appears.
        pub fails_to_appear: bool,
        /// Answers used once each, before `answers`.
        pub queued: Vec<(String, String)>,
        /// Calls that contain any of these fail.
        pub failing: Vec<String>,
    }

    impl Fake {
        pub fn new(servers: Vec<Server>, now: i64) -> Self {
            Self {
                servers,
                now,
                calls: Vec::new(),
                linger: 0,
                deleting: Vec::new(),
                stuck: None,
                projects: "abc123\n",
                answers: Vec::new(),
                files: Vec::new(),
                yes: false,
                asked: String::new(),
                ready_after: 0,
                fails_to_appear: false,
                queued: Vec::new(),
                failing: Vec::new(),
            }
        }

        /// Changes the answer to calls that contain `key`.
        pub fn answer(&mut self, key: &str, value: &str) {
            for answer in &mut self.answers {
                if answer.0 == key {
                    answer.1 = value.to_string();
                }
            }
        }

        fn answered(&mut self, call: &str) -> Result<String, TaskError> {
            if self.failing.iter().any(|part| call.contains(part.as_str())) {
                return Err(TaskError::Program(call.to_string()));
            }
            if let Some(at) = self
                .queued
                .iter()
                .position(|queued| call.contains(&queued.0))
            {
                return Ok(self.queued.remove(at).1);
            }
            self.answers
                .iter()
                .find(|answer| call.contains(&answer.0))
                .map(|answer| answer.1.clone())
                .ok_or_else(|| TaskError::Program(call.to_string()))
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
                    for server in &mut self.servers {
                        if server.status == "CREATING" {
                            if self.ready_after == 0 {
                                server.status = "READY".to_string();
                            } else {
                                self.ready_after -= 1;
                            }
                        }
                    }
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
                [
                    "cloud",
                    "instance",
                    "create",
                    _,
                    "--cloud-project",
                    PROJECT_ID,
                    "--name",
                    name,
                    ..,
                ] => {
                    if !self.fails_to_appear {
                        let mut new = server("new-1", self.now, name);
                        new.status = "CREATING".to_string();
                        self.servers.push(new);
                    }
                    Ok("new-1\n".to_string())
                }
                _ => self.answered(&arguments.join(" ")),
            }
        }

        fn other(&mut self, program: &str, arguments: &[&str]) -> Result<String, TaskError> {
            let call = format!("{program} {}", arguments.join(" "));
            self.calls.push(call.clone());
            self.answered(&call)
        }

        fn read(&mut self, path: &Path) -> Result<String, TaskError> {
            let path = path.to_string_lossy();
            let file = self.files.iter().find(|file| path.ends_with(&file.0));
            file.map(|file| file.1.clone())
                .ok_or_else(|| TaskError::Program(format!("no file {path}")))
        }

        fn ask(&mut self, question: &str) -> bool {
            self.asked.push_str(question);
            self.yes
        }

        fn pause(&mut self, time: Duration) {
            self.now += i64::try_from(time.as_secs()).unwrap();
        }

        fn now(&self) -> i64 {
            self.now
        }
    }

    pub fn server(id: &str, created: i64, name: &str) -> Server {
        Server {
            id: id.to_string(),
            created,
            status: "READY".to_string(),
            name: name.to_string(),
        }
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
    fn start_up_scripts_are_never_shown() {
        let arguments = ["create", "--user-data", "secret", "--name", "x"];
        assert_eq!(
            shown(&arguments),
            "create --user-data <start-up script> --name x"
        );
        let error = run("git", &arguments).unwrap_err().to_string();
        assert!(!error.contains("secret"), "{error}");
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
        assert!(program.other("git", &["--version"]).is_ok());
        assert!(program.read(&shell::root().join("LICENSE")).is_ok());
        assert!(program.read(Path::new("no-such-file")).is_err());
        program.pause(Duration::ZERO);
        assert!(program.now() > EVENING - 365 * DAY);
        assert!(Program::new().path.contains("ovhcloud") || env::var("OVHCLOUD").is_ok());
        assert!(folder(false).is_dir());
        assert_eq!(folder(true), env::temp_dir());
    }
}
