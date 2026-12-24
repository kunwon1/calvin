# OpenBench

How Calvin's matches move to [OpenBench](https://github.com/AndyGrant/OpenBench) (step F1 of the plan, decisions 55 and 57, [issue 6](https://github.com/kunwon1/calvin/issues/6)). **Calvin's side is ready. The server has been rented and set up since 2026-12-24; the website is open, with a certificate and two accounts. No worker has connected yet.** Written on 2026-12-23 from OpenBench's own documentation and code at that date.

## What it is

A website that keeps a list of tests, and workers that ask it for work, build both versions of Calvin from GitHub, play games and send the results back. It runs sequential tests, matches of a fixed length, and SPSA tuning, which step C6 needs.

## What it asks of Calvin

| Need | State |
|---|---|
| `calvin bench` ends with `N nodes M nps` and gives the same count everywhere | It did already |
| `Hash` and `Threads` options | They were there already |
| `make EXE=NAME` builds the program | `openbench/Makefile`; GitHub's checks run it |
| `EVALFILE=FILE` builds a network in | `crates/calvin/build.rs`, which refuses a broken file |
| The numbers to tune as UCI options | Step C6 |

**A network of another width needs its own branch,** because the width is a constant in the source.

## The server

- **It needs an OVH project of its own,** `calvin-openbench`. In `calvin-dev` the watchdogs delete any server after 12 hours, `cargo xtask cloud up` refuses to rent while another exists, and `cloud down` deletes them all. Those rules stay as they are: they are what makes a rented server impossible to forget.
- **OVH's d2-4,** approved by David on 2026-12-23 at $14.18 a month: 2 cores, 4 GB of memory, 50 GB of disk, in US-EAST-VA-1. OVH bills it by the hour ($0.0256, about $18.70 a month) until monthly billing is switched on.
- **Small is enough:** it hands out work and stores results, and plays no games. OpenBench's guide asks for MySQL, Gunicorn and nginx.
- **Encrypted connections are a must,** because workers send a name and a password with every request. That takes a domain name, or a certificate for the bare address.
- **`openbench/server/setup.sh` sets it all up,** and says at its top how to run it. It ran without a fault on the new server on 2026-12-24, in about four minutes. From outside, only the ports for SSH and the website answer.
- **What it changes from OpenBench's defaults:** a secret key of our own, debug mode off, a login needed to see anything, no open sign-ups, OpenBench and fastchess each pinned to one commit, and a database that only the server itself can open, without a password. Until the certificate is there, the website stays closed.
- **David types the passwords,** with OpenBench's `Scripts/create_user.py`: one account for David and one for the workers.
- **Backups:** the script keeps 14 daily copies of the database on the server. *Still to do:* a copy kept elsewhere.
- **The server's address and every password stay out of this repository.**

## The workers

The rented C3-64, as now, for as long as there is work. A worker runs OpenBench's client instead of a job folder. The deadline and the watchdogs stay.

## What changes in how we work

- **A version must be on GitHub before it can be tested,** since workers build from there. Test branches are pushed before their match, not after.
- **The rules for matches stay** (`docs/standards.md`): 8 s + 0.08, one thread, Hash 16, the same bounds, our own openings.
- **The first test on it repeats one that Levy has decided,** so that a difference in the setup shows before anything depends on it.
