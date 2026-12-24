# OpenBench

How Calvin's matches move to [OpenBench](https://github.com/AndyGrant/OpenBench) (step F1 of the plan, decisions 55 and 57, [issue 6](https://github.com/kunwon1/calvin/issues/6)). **Calvin's side is ready. The server has been rented and set up since 2026-12-24; the website is open, with a certificate and two accounts. It played its first match on 2026-12-24, on two PCs at home.** Written on 2026-12-23 from OpenBench's own documentation and code at that date.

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
- **New accounts have no default engine.** Until it is set to Calvin on the profile page, the form for a new test opens with OpenBench's own rules in place of ours.
- **The first test on it repeats one that Levy has decided,** so that a difference in the setup shows before anything depends on it.

## The first match

kira-17 against kira-15, both in the code of `openbench` at `50ad969`, 2026-12-24: **passed [0, 5] after 402 games, 265 won, 101 drawn, 36 lost.** That is 225 ± 33 Elo. Pairs by points of kira-17, from 0 to 2: 4, 8, 29, 75, 85. No crash and no game lost on time, in 43 minutes on two six-core PCs with four games at once each, the second for the last 21 minutes.

Levy measured release 0.5.0, which has kira-17, at 177 ± 37 over release 0.4.0, which has kira-15. The two agree within their margins, but both margins are wide, and a sequential test that stops early tends to read high.

**The second match was a sharper comparison:** step C3 against `main`, the same day. **Passed [0, 5] after 1,348 games, 457 won, 591 drawn, 300 lost: +41 ± 13.** Pairs: 28, 129, 243, 206, 68. Levy had measured +47 ± 17 in 826 games on a rented server. No crash and no game lost on time, in 1 hour 36 minutes on the two PCs. **So the two ways of testing agree, and a verdict of OpenBench counts like one of Levy.**

**The third was a check on the tester itself:** `main` against `main`, a fixed 4,000 games, the same day. A fair tester should call it even. **4,004 games, 1,096 won, 1,753 drawn, 1,155 lost: −5 ± 6.** Pairs: 89, 360, 1,146, 335, 72. Even is inside the margin; two equal engines land this far apart, one way or the other, about one time in nine. No crash and no game lost on time, in 5 hours 50 minutes. Both sides got the same clock time and searched the same number of nodes, to within a tenth of a percent.

- By PC: −9 ± 10 on one, −2 ± 8 on the other.
- **What it does not settle:** a bias of a few Elo against the new version would still fit these games, and that matters when a test looks for 0 to 5. A longer self test, about 16,000 games, would halve the margin. Until then, a change that fails narrowly on OpenBench deserves a second look.
