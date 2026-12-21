// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! `cloud run` and `cloud fetch`: work on the rented server.
//!
//! A job is a folder with a `job.sh` in it. `run` copies the folder to the
//! server, starts `job.sh` there so that it carries on if this computer goes
//! away, then waits. When the job ends, the server packs whatever the job
//! left in `results`, with its log and exit code, uploads the pack to the
//! storage container, and deletes itself a minute later. `run` then
//! downloads the pack into a folder named after the server, inside the job's
//! folder, and makes sure the server is gone. `fetch` does the waiting again,
//! or, with no server left, downloads the newest stored results.
//!
//! If the upload fails, the server waits [`GRACE`] instead, so that the
//! results can be copied straight from it.

use std::env;
use std::path::Path;
use std::time::Duration;

use super::time::{MINUTE, span};
use super::{Ovh, PROJECT, Server, down, list, project, store};
use crate::{TaskError, TaskResult, say};

/// How long a finished job's server waits for its results to be copied
/// straight from it, when uploading them failed.
const GRACE: &str = "30min";

/// How many times to look for the stored results, a while apart, since the
/// upload can end after the job's exit code is seen.
const STORE_TRIES: u32 = 8;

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
/// packs and uploads its results with the link `cloud up` gave the server,
/// and has the server delete itself: a minute after a good upload, else
/// after the grace period.
///
/// Only the job goes to the background, with nothing of the connection
/// attached, so that the connection closes at once. Writing `cd ~/job && job &`
/// would send both to the background together, holding the connection open
/// until the job ends.
fn start() -> String {
    format!(
        "cd ~/job || exit 1; setsid nohup bash -c \
         'bash job.sh > job.log 2>&1; echo $? > exit-code; \
         tar czf /tmp/results.tar.gz --ignore-failed-read results job.log exit-code; \
         if curl --fail --silent --show-error --retry 5 --upload-file /tmp/results.tar.gz \
         \"$(sudo cat /etc/calvin/results-link)\" >> upload.log 2>&1; \
         then echo stored > stored; when=1min; else when={GRACE}; fi; \
         sudo systemd-run --on-active=$when /usr/local/bin/calvin-reaper now' \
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
    wait(ovh, &project, &server, &remote, folder)
}

/// Waits for the job on the server to end and collects its results; with no
/// server left, collects the newest stored results.
pub fn fetch(ovh: &mut impl Ovh, folder: &Path) -> TaskResult {
    let project = project(ovh)?;
    if list(ovh, &project)?.is_empty() {
        let container = store::container(ovh, &project)?;
        let newest = store::newest(ovh, &project, &container)?;
        let name = newest.ok_or_else(|| {
            TaskError::Problems(vec!["no server and no stored results".to_string()])
        })?;
        return collect(ovh, &project, &name, None, folder);
    }
    let server = the_server(ovh, &project)?;
    let remote = Remote::new(ovh, &project, &server)?;
    wait(ovh, &project, &server, &remote, folder)
}

/// Shows the job's progress until it ends, then collects its results. A
/// server that stops answering may have deleted itself after storing them,
/// so that is not a failure by itself.
fn wait(
    ovh: &mut impl Ovh,
    project: &str,
    server: &Server,
    remote: &Remote,
    folder: &Path,
) -> TaskResult {
    let started = ovh.now();
    let mut missed = 0;
    let mut last = String::new();
    loop {
        if let Ok(seen) = remote.ssh(ovh, LOOK) {
            missed = 0;
            let mut lines = seen.lines();
            let state = lines.next().unwrap_or("").trim().to_string();
            let log: Vec<&str> = lines.collect();
            let log = log.join("\n");
            if log != last {
                say(&format!("[{}] {log}", span(ovh.now() - started)));
                last = log;
            }
            if state.parse::<i32>().is_ok() {
                say(&format!(
                    "the job ended after {}",
                    span(ovh.now() - started)
                ));
                break;
            }
        } else {
            missed += 1;
            if missed >= MOST_MISSED {
                say(&format!(
                    "{} stopped answering; looking for stored results",
                    server.name
                ));
                break;
            }
        }
        ovh.pause(LOOK_EVERY);
    }
    collect(ovh, project, &server.name, Some(remote), folder)
}

/// Brings a job's results into a folder named after its server: from the
/// storage container, or else straight from the server. Then makes sure no
/// server is left, and reports how the job ended.
fn collect(
    ovh: &mut impl Ovh,
    project: &str,
    server: &str,
    remote: Option<&Remote>,
    folder: &Path,
) -> TaskResult {
    let into = folder.join(server);
    std::fs::create_dir_all(&into)
        .map_err(|error| TaskError::Io(into.display().to_string(), error))?;
    let mut stored = false;
    for attempt in 0..STORE_TRIES {
        if attempt > 0 {
            ovh.pause(TRY_EVERY);
        }
        if store::download(ovh, project, server, &into)? {
            stored = true;
            break;
        }
    }
    if !stored {
        let copied = remote.map_or_else(
            || Err(TaskError::Problems(vec!["the server is gone".to_string()])),
            |remote| {
                let at = |name: &str| into.join(name).to_string_lossy().into_owned();
                remote.copy(ovh, &remote.remote("job/results"), &at("results"))?;
                remote.copy(ovh, &remote.remote("job/job.log"), &at("job.log"))?;
                remote.copy(ovh, &remote.remote("job/exit-code"), &at("exit-code"))
            },
        );
        if let Err(error) = copied {
            return Err(TaskError::Problems(vec![
                format!(
                    "the results of {server} are neither stored nor reachable; if the server \
                     is still there, `cargo xtask cloud fetch` tries again"
                ),
                error.to_string(),
            ]));
        }
        say("results copied straight from the server, not from storage");
    }
    say(&format!("results are in {}", into.display()));
    down(ovh)?;
    let exit = ovh.read(&into.join("exit-code"))?;
    match exit.trim() {
        "0" => Ok(()),
        code => Err(TaskError::Problems(vec![format!(
            "the job failed with exit code {code}; its log is in {}",
            into.join("job.log").display()
        )])),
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
        let answers = [
            ("instance get", r#"{"ip": "51.81.1.2"}"#),
            ("cloud-init status", "status: done\n"),
            ("is-active", "active\n"),
            ("bucket list", "calvin-results-ab12\n"),
            (
                "generate-presigned-url",
                "https://store/results/x.tar.gz?sig=1\n",
            ),
            (
                "object list",
                "results/calvin-until-20261220T2330Z.tar.gz\n",
            ),
            ("ssh", ""),
            ("scp", ""),
            ("curl", ""),
            ("tar", ""),
        ];
        ovh.answers = answers
            .iter()
            .map(|(key, value)| ((*key).to_string(), (*value).to_string()))
            .collect();
        ovh.files = vec![("exit-code".to_string(), "0\n".to_string())];
        ovh
    }

    fn look(state: &str) -> (String, String) {
        ("cat ~/job/exit-code".to_string(), state.to_string())
    }

    fn cleaned(folder: &Path) {
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn the_server_stores_its_results_and_goes() {
        let started = start();
        assert!(started.starts_with("cd ~/job || exit 1; setsid nohup bash -c 'bash job.sh"));
        assert!(started.contains(
            "--upload-file /tmp/results.tar.gz \"$(sudo cat /etc/calvin/results-link)\""
        ));
        assert!(started.contains("when=1min; else when=30min; fi"));
        assert!(started.ends_with("> /dev/null 2>&1 < /dev/null &"));
    }

    #[test]
    fn runs_a_job_and_brings_back_its_results() {
        let folder = job_folder("ran", true);
        let mut ovh = with_a_server();
        ovh.queued = vec![
            look("running\nstep 1\n"),
            look("running\nstep 2\n"),
            look("0\nall done\n"),
        ];
        run(&mut ovh, &folder).unwrap();
        let calls = ovh.calls.join("\n");
        assert!(calls.contains("ubuntu@51.81.1.2 rm -rf ~/job"), "{calls}");
        assert!(calls.contains(&format!("-r {} ubuntu@51.81.1.2:job", folder.display())));
        assert!(calls.contains("setsid nohup bash -c"));
        assert!(calls.contains("--method GET --object results/calvin-until-20261220T2330Z.tar.gz"));
        assert!(calls.contains("tar -xzf"));
        // Taken from storage, not copied from the server.
        assert!(!calls.contains(":job/results"));
        assert!(folder.join("calvin-until-20261220T2330Z").is_dir());
        // Collected, then deleted.
        assert!(calls.contains("cloud instance delete s-1"));
        assert_eq!(ovh.servers, []);
        cleaned(&folder);
    }

    #[test]
    fn a_failed_job_still_brings_back_its_results() {
        let folder = job_folder("failed", true);
        let mut ovh = with_a_server();
        ovh.queued = vec![look("3\nbroken\n")];
        ovh.files = vec![("exit-code".to_string(), "3\n".to_string())];
        let error = fetch(&mut ovh, &folder).unwrap_err().to_string();
        assert!(error.contains("exit code 3"), "{error}");
        assert_eq!(ovh.servers, []);
        cleaned(&folder);
    }

    #[test]
    fn without_stored_results_they_are_copied_from_the_server() {
        let folder = job_folder("copied", true);
        let mut ovh = with_a_server();
        ovh.queued = vec![look("0\n")];
        ovh.failing = vec!["curl".to_string()];
        fetch(&mut ovh, &folder).unwrap();
        assert!(ovh.calls.iter().any(|call| call.contains(":job/results")));
        assert_eq!(ovh.servers, []);
        cleaned(&folder);
    }

    #[test]
    fn results_neither_stored_nor_reachable_keep_the_server() {
        let folder = job_folder("kept", true);
        let mut ovh = with_a_server();
        ovh.queued = vec![look("0\n")];
        ovh.failing = vec!["curl".to_string(), "scp".to_string()];
        let error = fetch(&mut ovh, &folder).unwrap_err().to_string();
        assert!(error.contains("neither stored nor reachable"), "{error}");
        assert_eq!(ovh.servers.len(), 1);
        cleaned(&folder);
    }

    #[test]
    fn a_server_that_stops_answering_may_have_stored_its_results() {
        let folder = job_folder("gone", true);
        let mut ovh = with_a_server();
        ovh.failing = vec!["cat ~/job/exit-code".to_string()];
        fetch(&mut ovh, &folder).unwrap();
        assert!(ovh.calls.iter().any(|call| call.contains("tar -xzf")));
        cleaned(&folder);
    }

    #[test]
    fn fetch_without_a_server_takes_the_newest_stored_results() {
        let folder = job_folder("later", true);
        let mut ovh = with_a_server();
        ovh.servers.clear();
        fetch(&mut ovh, &folder).unwrap();
        assert!(folder.join("calvin-until-20261220T2330Z").is_dir());
        ovh.answer("object list", "");
        let error = fetch(&mut ovh, &folder).unwrap_err().to_string();
        assert!(error.contains("no server and no stored results"), "{error}");
        ovh.failing = vec!["curl".to_string()];
        ovh.answer(
            "object list",
            "results/calvin-until-20261220T2330Z.tar.gz\n",
        );
        let error = fetch(&mut ovh, &folder).unwrap_err().to_string();
        assert!(error.contains("the server is gone"), "{error}");
        cleaned(&folder);
    }

    #[test]
    fn needs_a_job_and_one_ready_server() {
        let empty = job_folder("empty", false);
        let error = run(&mut with_a_server(), &empty).unwrap_err().to_string();
        assert!(error.contains("no job.sh"), "{error}");
        let folder = job_folder("needs", true);
        let mut none = with_a_server();
        none.servers.clear();
        let error = run(&mut none, &folder).unwrap_err().to_string();
        assert!(error.contains("found 0"), "{error}");
        let mut busy = with_a_server();
        busy.servers[0].status = "DELETING".to_string();
        let error = run(&mut busy, &folder).unwrap_err().to_string();
        assert!(error.contains("not ready"), "{error}");
        let mut odd = with_a_server();
        odd.answer("cloud-init status", "status: error\n");
        let error = run(&mut odd, &folder).unwrap_err().to_string();
        assert!(error.contains("did not set itself up"), "{error}");
        let mut unreachable = with_a_server();
        unreachable.failing = vec!["cloud-init".to_string()];
        assert!(run(&mut unreachable, &folder).is_err());
        let mut lonely = with_a_server();
        lonely.answer("is-active", "inactive\n");
        lonely.queued = vec![look("0\n")];
        run(&mut lonely, &folder).unwrap();
        let mut hidden = with_a_server();
        hidden.answer("instance get", "{}");
        let error = run(&mut hidden, &folder).unwrap_err().to_string();
        assert!(error.contains("no public address"), "{error}");
        cleaned(&empty);
        cleaned(&folder);
    }
}
