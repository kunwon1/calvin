// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! `cloud run` and `cloud fetch`: work on the rented server.
//!
//! A job is a folder with a `job.sh` in it. `run` copies the folder to the
//! server, starts `job.sh` there so that it carries on if this computer goes
//! away, then waits. Whatever the job leaves in `results` comes back into the
//! folder, with its log, and then the server is deleted. `fetch` does the
//! waiting again, for a `run` that was interrupted.
//!
//! When the job ends, the server gives `fetch` [`GRACE`] to collect the
//! results, then deletes itself, so a computer that is off costs half an
//! hour, not the rest of the deadline.

use std::env;
use std::path::Path;
use std::time::Duration;

use super::time::{MINUTE, PREFIX, name, span};
use super::{Ovh, PROJECT, Server, down, list, project};
use crate::{TaskError, TaskResult, say};

/// How long a finished job's server waits for its results to be fetched.
const GRACE: &str = "30min";

/// The user on OVH's Ubuntu image.
const USER: &str = "ubuntu";

/// How often to look at a running job, and how many failed looks in a row
/// mean the server is gone.
const LOOK_EVERY: Duration = Duration::from_mins(1);
const MOST_MISSED: u32 = 10;

/// How long a new server may take to accept connections and finish setting
/// itself up.
const SETTLE_WITHIN: i64 = 10 * MINUTE;
const TRY_EVERY: Duration = Duration::from_secs(15);

/// Starts the job so that it outlives the connection, records how it ended,
/// and has the server delete itself after the grace period.
fn start() -> String {
    format!(
        "cd ~/job && setsid nohup bash -c \
         'bash job.sh > job.log 2>&1; echo $? > exit-code; \
         sudo systemd-run --on-active={GRACE} /usr/local/bin/calvin-reaper now' \
         > /dev/null 2>&1 < /dev/null &"
    )
}

/// Says whether the job has ended, then the end of its log.
const LOOK: &str =
    "cat ~/job/exit-code 2>/dev/null || echo running; tail -n 3 ~/job/job.log 2>/dev/null";

/// The server a job runs on: the only one, and ready.
fn the_server(ovh: &mut impl Ovh, project: &str) -> Result<Server, TaskError> {
    let servers = list(ovh, project)?;
    match &servers[..] {
        [server] if server.status == "READY" => Ok(server.clone()),
        [server] => Err(TaskError::Problems(vec![format!(
            "{} is {}, not ready",
            server.name, server.status
        )])),
        _ => Err(TaskError::Problems(vec![format!(
            "expected one server in {PROJECT}, found {}; `cargo xtask cloud up` makes one",
            servers.len()
        )])),
    }
}

/// The server's public IPv4 address, from OVH's description of it.
fn address(described: &str) -> Option<String> {
    let compact: String = described.chars().filter(|c| !c.is_whitespace()).collect();
    compact.split("\"ip\":\"").skip(1).find_map(|rest| {
        let ip = rest.split('"').next()?;
        let parts: Vec<&str> = ip.split('.').collect();
        let numbers = parts.iter().all(|part| part.parse::<u8>().is_ok());
        let private = ip.starts_with("10.") || ip.starts_with("192.168.");
        (parts.len() == 4 && numbers && !private).then(|| ip.to_string())
    })
}

/// How to reach the server over SSH.
struct Remote {
    host: String,
    known_hosts: String,
}

impl Remote {
    fn new(ovh: &mut impl Ovh, project: &str, server: &Server) -> Result<Self, TaskError> {
        let arguments = [
            "cloud",
            "instance",
            "get",
            &server.id,
            "--cloud-project",
            project,
        ];
        let described = ovh.call(&[&arguments[..], &["-o", "json"]].concat())?;
        let ip = address(&described).ok_or_else(|| {
            TaskError::Problems(vec![format!("no public address for {}", server.name)])
        })?;
        // Addresses are reused, so each server gets its own record of keys.
        let known_hosts = env::temp_dir().join(format!("calvin-known-hosts-{}", server.name));
        Ok(Self {
            host: format!("{USER}@{ip}"),
            known_hosts: known_hosts.to_string_lossy().replace('\\', "/"),
        })
    }

    fn options(&self) -> Vec<String> {
        [
            "BatchMode=yes",
            "ConnectTimeout=15",
            "ServerAliveInterval=30",
            "StrictHostKeyChecking=accept-new",
            &format!("UserKnownHostsFile={}", self.known_hosts),
        ]
        .iter()
        .flat_map(|option| ["-o".to_string(), (*option).to_string()])
        .collect()
    }

    fn ssh(&self, ovh: &mut impl Ovh, command: &str) -> Result<String, TaskError> {
        let mut arguments = self.options();
        arguments.extend([self.host.clone(), command.to_string()]);
        let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
        ovh.other("ssh", &arguments)
    }

    fn copy(&self, ovh: &mut impl Ovh, from: &str, to: &str) -> TaskResult {
        let mut arguments = self.options();
        arguments.extend(["-r".to_string(), from.to_string(), to.to_string()]);
        let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
        ovh.other("scp", &arguments).map(drop)
    }

    fn remote(&self, path: &str) -> String {
        format!("{}:{path}", self.host)
    }
}

/// Waits until the server accepts connections and has finished setting
/// itself up, and says whether it will delete itself.
fn settle(ovh: &mut impl Ovh, remote: &Remote) -> TaskResult {
    let started = ovh.now();
    loop {
        match remote.ssh(
            ovh,
            "cloud-init status --wait > /dev/null; cloud-init status",
        ) {
            Ok(status) if status.contains("done") => break,
            Ok(status) => {
                return Err(TaskError::Problems(vec![format!(
                    "the server did not set itself up: {}",
                    status.trim()
                )]));
            }
            Err(error) if ovh.now() - started >= SETTLE_WITHIN => return Err(error),
            Err(_) => ovh.pause(TRY_EVERY),
        }
    }
    let reaper = remote.ssh(ovh, "systemctl is-active calvin-reaper || true")?;
    if reaper.trim() == "active" {
        say("the server will delete itself at its deadline");
    } else {
        say(
            "WARNING: the server will not delete itself; the GitHub workflow and the 12-hour limit still stand",
        );
    }
    Ok(())
}

/// Copies a job to the server, starts it, and waits for it with [`fetch`].
pub fn run(ovh: &mut impl Ovh, folder: &Path) -> TaskResult {
    if !folder.join("job.sh").is_file() {
        return Err(TaskError::Usage(format!(
            "{} has no job.sh",
            folder.display()
        )));
    }
    let project = project(ovh)?;
    let server = the_server(ovh, &project)?;
    let remote = Remote::new(ovh, &project, &server)?;
    settle(ovh, &remote)?;
    remote.ssh(ovh, "rm -rf ~/job")?;
    remote.copy(ovh, &folder.to_string_lossy(), &remote.remote("job"))?;
    remote.ssh(ovh, &start())?;
    say(&format!("started {} on {}", folder.display(), server.name));
    wait(ovh, &server, &remote, folder)
}

/// Waits for the job on the server to end, fetches its results, and deletes
/// the server.
pub fn fetch(ovh: &mut impl Ovh, folder: &Path) -> TaskResult {
    let project = project(ovh)?;
    let server = the_server(ovh, &project)?;
    let remote = Remote::new(ovh, &project, &server)?;
    wait(ovh, &server, &remote, folder)
}

fn wait(ovh: &mut impl Ovh, server: &Server, remote: &Remote, folder: &Path) -> TaskResult {
    let started = ovh.now();
    let mut missed = 0;
    let mut last = String::new();
    let exit = loop {
        match remote.ssh(ovh, LOOK) {
            Ok(seen) => {
                missed = 0;
                let mut lines = seen.lines();
                let state = lines.next().unwrap_or("").trim().to_string();
                let log: Vec<&str> = lines.collect();
                let log = log.join("\n");
                if log != last {
                    say(&format!("[{}] {log}", span(ovh.now() - started)));
                    last = log;
                }
                if let Ok(code) = state.parse::<i32>() {
                    break code;
                }
            }
            Err(error) => {
                missed += 1;
                if missed >= MOST_MISSED {
                    return Err(TaskError::Problems(vec![
                        format!("lost touch with {} {missed} times in a row", server.name),
                        error.to_string(),
                    ]));
                }
            }
        }
        ovh.pause(LOOK_EVERY);
    };

    let stamp = name(ovh.now());
    let stamp = stamp.trim_start_matches(PREFIX);
    let results = folder.join(format!("results-{stamp}"));
    let results = results.to_string_lossy().into_owned();
    let log = folder.join(format!("job-{stamp}.log"));
    let fetched = remote.copy(ovh, &remote.remote("job/results"), &results);
    let logged = remote.copy(ovh, &remote.remote("job/job.log"), &log.to_string_lossy());
    say(&format!(
        "the job ended with exit code {exit} after {}",
        span(ovh.now() - started)
    ));
    if let Err(error) = fetched.and(logged) {
        return Err(TaskError::Problems(vec![
            format!(
                "could not fetch everything, so {} is left for `cargo xtask cloud fetch`; \
                 it deletes itself {GRACE} after the job ended",
                server.name
            ),
            error.to_string(),
        ]));
    }
    say(&format!("results are in {results}"));
    down(ovh)?;
    if exit == 0 {
        Ok(())
    } else {
        Err(TaskError::Problems(vec![format!(
            "the job failed with exit code {exit}; its log is in {}",
            log.display()
        )]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cloud::tests::{Fake, server};
    use crate::cloud::time::tests::EVENING;

    #[test]
    fn finds_the_public_address() {
        let described = r#"{"currentState": {"networks": [
            {"id": "x", "addresses": [{"ip": "10.0.0.5", "version": 4}]},
            {"addresses": [{"ip": "2604:2dc0::1", "version": 6},
                           {"ip": "51.81.1.2", "type": "public", "version": 4}]}]}}"#;
        assert_eq!(address(described).as_deref(), Some("51.81.1.2"));
        assert_eq!(address(r#"{"ip": "300.1.1.1"}"#), None);
        assert_eq!(address("{}"), None);
    }

    fn job_folder(test: &str, with_script: bool) -> std::path::PathBuf {
        let folder = env::temp_dir().join(format!("calvin-job-{}-{test}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        if with_script {
            std::fs::write(folder.join("job.sh"), "echo hello\n").unwrap();
        }
        folder
    }

    fn with_a_server() -> Fake {
        let mut ovh = Fake::new(
            vec![server("s-1", EVENING, "calvin-until-20261220T2330Z")],
            EVENING,
        );
        ovh.answers = vec![
            (
                "instance get".to_string(),
                r#"{"ip": "51.81.1.2"}"#.to_string(),
            ),
            (
                "cloud-init status".to_string(),
                "status: done\n".to_string(),
            ),
            ("is-active".to_string(), "active\n".to_string()),
            ("ssh".to_string(), String::new()),
            ("scp".to_string(), String::new()),
        ];
        ovh
    }

    #[test]
    fn runs_a_job_and_brings_back_its_results() {
        let folder = job_folder("ran", true);
        let mut ovh = with_a_server();
        ovh.queued = vec![
            (
                "cat ~/job/exit-code".to_string(),
                "running\nstep 1\n".to_string(),
            ),
            (
                "cat ~/job/exit-code".to_string(),
                "running\nstep 2\n".to_string(),
            ),
            (
                "cat ~/job/exit-code".to_string(),
                "0\nall done\n".to_string(),
            ),
        ];
        run(&mut ovh, &folder).unwrap();
        let calls = ovh.calls.join("\n");
        assert!(calls.contains("ubuntu@51.81.1.2 rm -rf ~/job"), "{calls}");
        assert!(calls.contains(&format!("-r {} ubuntu@51.81.1.2:job", folder.display())));
        assert!(calls.contains("setsid nohup bash -c"));
        assert!(calls.contains("ubuntu@51.81.1.2:job/results"));
        // Fetched, then deleted.
        assert!(calls.contains("cloud instance delete s-1"));
        assert_eq!(ovh.servers, []);
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_failed_job_still_brings_back_its_log() {
        let folder = job_folder("failed", true);
        let mut ovh = with_a_server();
        ovh.queued = vec![("cat ~/job/exit-code".to_string(), "3\nbroken\n".to_string())];
        let error = fetch(&mut ovh, &folder).unwrap_err().to_string();
        assert!(error.contains("exit code 3"), "{error}");
        assert!(ovh.calls.iter().any(|call| call.contains("job/job.log")));
        assert_eq!(ovh.servers, []);
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn results_that_cannot_be_fetched_keep_the_server() {
        let folder = job_folder("kept", true);
        let mut ovh = with_a_server();
        ovh.queued = vec![("cat ~/job/exit-code".to_string(), "0\n".to_string())];
        ovh.answer("scp", "");
        ovh.failing = vec!["job/results".to_string()];
        let error = fetch(&mut ovh, &folder).unwrap_err().to_string();
        assert!(error.contains("cloud fetch"), "{error}");
        assert_eq!(ovh.servers.len(), 1);
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_server_that_goes_away_is_noticed() {
        let folder = job_folder("gone", true);
        let mut ovh = with_a_server();
        ovh.failing = vec!["exit-code".to_string()];
        let error = fetch(&mut ovh, &folder).unwrap_err().to_string();
        assert!(error.contains("lost touch"), "{error}");
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn needs_a_job_and_one_ready_server() {
        let empty = job_folder("empty", false);
        let error = run(&mut with_a_server(), &empty).unwrap_err().to_string();
        assert!(error.contains("no job.sh"), "{error}");
        let folder = job_folder("needs", true);
        let mut none = with_a_server();
        none.servers.clear();
        assert!(
            run(&mut none, &folder)
                .unwrap_err()
                .to_string()
                .contains("found 0")
        );
        let mut busy = with_a_server();
        busy.servers[0].status = "DELETING".to_string();
        assert!(
            run(&mut busy, &folder)
                .unwrap_err()
                .to_string()
                .contains("not ready")
        );
        let mut odd = with_a_server();
        odd.answer("cloud-init status", "status: error\n");
        assert!(
            run(&mut odd, &folder)
                .unwrap_err()
                .to_string()
                .contains("did not set itself up")
        );
        let mut unreachable = with_a_server();
        unreachable.failing = vec!["cloud-init".to_string()];
        assert!(run(&mut unreachable, &folder).is_err());
        let mut lonely = with_a_server();
        lonely.answer("is-active", "inactive\n");
        lonely.queued = vec![("cat ~/job/exit-code".to_string(), "0\n".to_string())];
        run(&mut lonely, &folder).unwrap();
        let mut hidden = with_a_server();
        hidden.answer("instance get", "{}");
        assert!(
            run(&mut hidden, &folder)
                .unwrap_err()
                .to_string()
                .contains("no public address")
        );
        std::fs::remove_dir_all(&empty).unwrap();
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
