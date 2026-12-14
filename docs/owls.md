# How owls work

To run owls, see the [README](../README.md). This page explains how owls
get their names and lists every setting. It also covers running owls with
Docker Compose, with `docker run` or without Docker, and building the owl.

## Names

An owl doesn't choose its own name. roost assigns it one.

On its first start, an owl makes a random **instance ID** and saves it in the
file `instance` in its working directory. Every time the owl starts, it sends
this ID to roost. roost gives back the name it assigned to that ID, or
assigns a free name if the ID has none.

Two owls must never share a working directory. If a second process starts
with an instance ID that a running owl already uses, roost refuses it.

### Named owls

Most owls get a name such as `barn-01` or `snowy-02` and keep it for good.
The same instance ID gets the same name after the owl restarts, after an
outage and after roost has been down. roost gives that name to a different
instance ID only in two cases:

- roost hasn't heard from the owl for a week. roost's `ROOST_CLAIM_DAYS`
  setting sets this time.
- roost's admin releases the name from the dashboard.

### Ephemeral owls

An owl started with `OWL_EPHEMERAL=true` is an **ephemeral owl**. roost names
ephemeral owls from their own list, `owlet-01`, `owlet-02` and so on. roost
registers more of these names as ephemeral owls ask for them, up to roost's
`ROOST_OWLETS` setting.

An ephemeral owl keeps its name when it restarts. Two minutes after it stops,
roost can give that name to another ephemeral owl. So `owlet-07` today may
not be the same process as `owlet-07` yesterday. roost keeps a record of
every run, including who ran it.

### Groups

Named owls and ephemeral owls add each other to groups. An owl that stops
stays listed as a member of its groups. roost treats that member differently
depending on its kind:

- **A stopped named owl still counts.** roost counts each message the owl
  misses as dropped, and shows its groups as unclean.
- **A stopped ephemeral owl doesn't count.** roost doesn't expect it to
  receive messages, so ephemeral owls can come and go without making groups
  look broken.

Owls also remove each other from groups, as often as roost's settings say.
An owl never removes itself, and removes only from a group of three or more.
An owl that has been removed tells roost, which stops expecting it to receive
the group's messages. If another owl adds it to the group again, it joins as
new.

### What owls tell roost

Besides what it sends and receives and what it sees of its groups, an owl
sends roost libchat's warnings and errors, and its own panics, as anomalies.

Each sent and received message carries the ID libchat's SDS layer gave it,
which is the same at every member. An owl also reports each step a message
takes through SDS, under that ID. On the way in:

- **received**: the message reached the group from logos-delivery. Every
  copy counts, so a message fetched again from the store shows twice.
- **ignored**: SDS took it without holding or releasing it: the owl's own
  message coming back, a copy SDS already has, one from before the owl
  joined, or one SDS refused.
- **buffered**: SDS holds it until the messages it depends on arrive. The
  report lists those that never arrived and those that are held too, each
  with the payload to fetch it by. A dependency with none is never fetched.
- **released**: SDS passed it on, with what it carries, such as a commit.
- **lost**: SDS dropped it unreleased: it waited too long (10 minutes), or
  the buffer filled.
- **fetch failed**: asking the store for missing dependencies failed.

Each received message is then ignored, released, or buffered and then
released or lost. One buffered with neither yet is stuck.

On the way out, for the owl's own messages:

- **resent**: no member had acknowledged it yet, so SDS published it again.
- **send failed**: SDS stopped resending it, with no member having
  acknowledged it.

So roost can tell a message that never reached an owl from one SDS ignored,
held, released late or lost.

### In Docker

In Docker, the owl's working directory, `/var/lib/owl`, is a volume.

- **`docker run -v owl-1:/var/lib/owl`**, as in
  [Running an owl with `docker run`](#running-an-owl-with-docker-run), names
  the volume. The volume stays when you delete the container, so the next
  `docker run` with the same volume gets the same instance ID and the same
  name.
- **Docker Compose** gives each container an unnamed volume. The volume
  survives `docker compose up` replacing the container. `docker compose
  down` deletes the containers, and the next `up` creates new volumes, so
  the owls get new instance IDs and new names.

## Pausing

roost's admin can pause an owl from the dashboard. Within about 5 seconds,
the owl sends its last reports, then shuts down its chat client and its
logos-delivery node. While paused, the owl sends nothing on the network and
makes no requests to the auth service. When the admin resumes the owl, it
starts a new run with a new group, because libchat keeps its state only in
memory.

To stop an owl for good, send it SIGTERM.

## When roost loses a run

roost gives each run a token, and the owl sends it with every request. If
roost no longer has the run, for instance because its database started
over, it refuses everything the owl sends. Within about 5 seconds the owl
shuts down its chat client and starts a new run, which gets a name and a
token again. As with any restart, the owl's groups end.

## Fork recovery

roost can order an owl to ask a group to re-add it, when the owl has forked
off that group. The owl picks up the order within about 5 seconds, when it
next asks roost whether it is paused. Then libchat sends a request to the
branch that outranks the owl's, naming one member of that branch. That
member removes the owl and adds it back. The owl joins that branch and
reports its new epoch as a commit.

The owl carries out each order once and reports what came of it:

- **asked**: libchat sent the request.
- **not asked**: libchat sent nothing. It only asks when it sees the owl as
  forked, from the beacons other members send, and when a member of the
  other branch can answer.
- **not in group**: the owl isn't a member of the group.
- **failed**: libchat returned an error.

The report also says where libchat saw the owl just before: synced,
lagging, suspect, forked, or unknown.

An order can ask the next member of that branch instead of the one asked
before. Give the first member time to answer before sending one: if two
members answer at once, the group forks again.

## Settings

The owl reads these environment variables:

| Variable | Meaning |
|---|---|
| `ROOST_URL` | roost's address. Default `http://localhost:30117`. |
| `FLOCK_KEY` | The flock key, the same for every owl. roost's admin gives it out. Required. |
| `OWL_OPERATOR` | The name or handle of the person running the owl, at most 64 characters. roost shows it next to the owl and doesn't check it. Required. |
| `OWL_EPHEMERAL` | `true` runs the owl as an ephemeral owl. Default `false`. |
| `OWL_INSTANCE` | The instance ID to use instead of the one in the file `instance`. |
| `DELIVERY_LOG_LEVEL` | The log level of the logos-delivery node inside the owl. Default `ERROR`. |

With `docker run`, pass each one as `-e NAME=value`. With Docker Compose,
set `ROOST_URL`, `FLOCK_KEY` and `OWL_OPERATOR` in the file `.env`, next to
the compose file.

## At most 5 delivery nodes per public IP address

Each owl runs a λDelivery (logos-delivery) node, and every node keeps at
most 5 peers from one IP address. With more than 5 nodes behind one public
address, other nodes drop their connections to some of them. Those nodes
miss messages and their store requests fail, and roost counts the messages
owls miss as dropped.

The 5 counts every node behind the address, on every machine that shares
it, such as on a home or office network: named and ephemeral owls,
Basecamp, dev instances, and anything else that runs λDelivery.

## Running owls with Docker Compose

[compose.owls.yml](../deploy/compose.owls.yml) runs several owls at once.
It works on its own, without the rest of the repository:

```sh
mkdir flock-owls && cd flock-owls
curl -fsSL -o compose.yaml https://raw.githubusercontent.com/jazzz/o11y-flock/main/deploy/compose.owls.yml
curl -fsSL -o .env https://raw.githubusercontent.com/jazzz/o11y-flock/main/deploy/.env.example
```

Open `.env` and fill in roost's address, the flock key and your name.
Never commit `.env`: it holds the flock key.

The file runs 5 named owls, the most one public IP address allows (see
[At most 5 delivery nodes per public IP address](#at-most-5-delivery-nodes-per-public-ip-address)).
If anything else behind the address runs a delivery node, add `OWLS` to
`.env` with fewer, so that the total stays at 5.

Until all three values are filled in, `docker compose` refuses to start and
names the missing one. A wrong value still lets the owls start, but they
can't reach roost. Their logs show `Dns Failed` for the address, or
`status code 401` for the key.

Then run these commands in that directory:

```sh
docker compose up -d     # start the owls
docker compose ps        # list them
docker compose logs -f   # watch their logs
docker compose stop      # stop them; `up -d` starts them again, with the same names
```

**Don't run `docker compose down`.** It deletes the containers, and the
owls that the next `up` starts get new names. roost holds each old name for
a week.

**Moving owls you already run to this file replaces every owl container.**
Compose stops each owl, which takes up to 30 seconds, and starts it again
from the new file. Let `docker compose up -d` finish. Stopped partway, it
can leave owls stopped, missing, or in a container with a temporary name
such as `6d1559edcd4b_flock-owls-owl-3`.

The owls move to a new build only when roost's admin presses **Update** on
roost's dashboard (see [The owl image](#the-owl-image)). The service
`updater` asks roost every minute which build to run. When a running owl is
on another one, the updater pulls that build and moves the owls to it. The
updated owls keep their names, and as many ephemeral owls keep running as
before. `docker compose logs updater` shows each update. While roost names
no build, or can't be reached, the updater leaves the owls alone. It runs no
image but flock's owl image, whatever roost names. It acts on the project
and files that Compose started it with, so `-p`, `COMPOSE_PROJECT_NAME`,
`-f` and Unraid's Compose Manager all work. Its first log line names them.

An update restarts every owl it moves. An owl keeps its groups only in
memory, so the update ends them.

The updater uses Docker's socket, which lets it control every container on
the machine. To update by hand instead, set `ROOST_UPDATES=0` in `.env`,
and when roost's admin moves the flock to a new build, run:

```sh
docker compose pull && docker compose up -d
```

`UPDATE_EVERY` in `.env` sets how often the updater asks roost, in seconds.
The default is 60.

Ephemeral owls run in the service `owlet`:

```sh
docker compose up -d --scale owlet=2 owlet   # run 2 ephemeral owls
docker compose rm -sf owlet                  # stop and delete every ephemeral owl
```

`--scale owlet=2` sets how many ephemeral owls run. The final `owlet`
limits the command to ephemeral owls, so it leaves the other owls alone.
Ephemeral owls count towards the 5 per public IP address too, so lower
`OWLS` first to make room for them.
`--scale` lasts until the next `up` without it, which goes back to `OWLS`
named owls and no ephemeral owls. To keep some ephemeral owls running
instead, add `OWLETS=2` (or however many) to `.env`.

The file names its Compose project `flock-owls`, the same on every machine.
So a machine has one set of these owls, and every `docker compose` command
that uses this file acts on that set, whichever directory it runs in.

## Running an owl with `docker run`

Without Compose, run each owl with `docker run`, with the three values
filled in:

```sh
docker run -d --pull always --name owl-1 --restart unless-stopped -v owl-1:/var/lib/owl -e ROOST_URL=http://roost.example.org:30117 -e FLOCK_KEY=the-flock-key -e OWL_OPERATOR=your-name ghcr.io/jazzz/flock-owl:flock
```

The volume `owl-1` holds the owl's instance ID, so the owl keeps its name
even if you delete the container and run the command again.

```sh
docker logs -f owl-1     # watch the owl's log
docker stop owl-1        # stop it
docker start owl-1       # start it again, with the same name
```

**This owl doesn't update itself.** When roost's admin moves the flock to a
new build, delete the container, then run the same `docker run` command
again:

```sh
docker stop owl-1 && docker rm owl-1
```

`--pull always` in the command downloads the flock's build, and the new owl
reads its instance ID from the volume `owl-1`.

For more owls, run the command again with `owl-2` in place of `owl-1`, then
`owl-3`, and so on, up to the
[5 owls per public IP address](#at-most-5-delivery-nodes-per-public-ip-address).
`owl-1` appears twice in the command, in `--name owl-1` and in
`-v owl-1:/var/lib/owl`; change both. Every owl needs a volume of its
own.

An ephemeral owl takes no volume, and `OWL_EPHEMERAL=true`:

```sh
docker run -d --rm --pull always --name ephemeral-owl-1 -e ROOST_URL=http://roost.example.org:30117 -e FLOCK_KEY=the-flock-key -e OWL_OPERATOR=your-name -e OWL_EPHEMERAL=true ghcr.io/jazzz/flock-owl:flock
```

`docker stop ephemeral-owl-1` stops the ephemeral owl and deletes it.

## The owl image

CI builds the image `ghcr.io/jazzz/flock-owl` for amd64 and arm64, in
[owl-image.yml](../.github/workflows/owl-image.yml). It publishes these tags:

| Tag | Built from |
|---|---|
| `:latest` | main, whenever the crates, `Cargo.lock` or `docker/` change |
| `:sha-<12 hex>` | the same commits, and every release. This matches the `OWL_REV` that each owl reports to roost. |
| `:1.2.3`, `:1.2` | the git tag `v1.2.3` |
| `:flock` | nothing: it points at a build CI already made, the one roost's admin picks for the flock |

Owls follow libchat's main. Every hour,
[libchat-bump.yml](../.github/workflows/libchat-bump.yml) checks it. If it
has moved, the workflow pins the owl to it and checks that the owl still
compiles. Then it pushes the bump to main and runs owl-image.yml, which
publishes a new `:latest`. A bump that doesn't compile waits on the branch
`libchat-bump` for a fix to the owl, and main keeps the libchat it had.

compose.owls.yml and the `docker run` commands use `:flock`, so a new
`:latest` moves no owl. roost's admin moves the flock to a new build in two
steps:

1. Point `:flock` at the build: Actions → flock tag → Run workflow
   ([flock-tag.yml](../.github/workflows/flock-tag.yml)), with the build's
   commit, such as `4b491bd8724b`. This moves no owl yet.
2. Press **Update** on roost's dashboard. roost reads which build `:flock`
   points at, and each machine's updater moves its owls to it within about
   a minute.

To roll back, do the same with the older build. Owls started with
`docker run`, without Docker, or with `ROOST_UPDATES=0` keep the build they
have until you update them. roost's dashboard shows which build each owl
runs.

## Running owls without Docker

[deploy/owls.sh](../deploy/owls.sh) runs owls from the release binary (see
[Building](#building)). Each owl runs in its own directory under `run/`,
which holds its log, its message store and its instance ID.

```sh
deploy/owls.sh start 3       # named owls 1 to 3
deploy/owls.sh owlets 2      # ephemeral owls 1 and 2
deploy/owls.sh status
deploy/owls.sh stop owlets   # only the ephemeral owls
deploy/owls.sh stop          # every owl
```

These owls count towards the
[5 per public IP address](#at-most-5-delivery-nodes-per-public-ip-address)
too, named and ephemeral together.

owls.sh reads the same settings from your shell, with different defaults:

- `ROOST_URL` defaults to `http://127.0.0.1:30117`.
- `FLOCK_KEY` defaults to the contents of `run/flock.key`.
- `OWL_OPERATOR` defaults to your login name.

## Building

```
crates/flock-proto   the contract between owls and roost: reports, API types
crates/owl           one owl: a thin client on libchat's logos-chat crate
docker/              owl.Dockerfile
deploy/              compose.owls.yml (owls in Docker), owls.sh (without Docker)
.github/workflows/   owl-image.yml: publishes the owl image
                     libchat-bump.yml: moves the owl to libchat's main
                     flock-tag.yml: points :flock at a build
```

The owl links liblogosdelivery from libchat's Nix flake. Point the build at
a built copy:

```sh
LOGOS_DELIVERY_LIB_DIR=/path/to/libchat/result/lib cargo build --release -p owl
```

Without `LOGOS_DELIVERY_LIB_DIR`, `cargo check` and `cargo clippy` still
work, but linking fails.

To build the image on your own machine:

```sh
docker build -f docker/owl.Dockerfile --build-arg OWL_REV=$(git rev-parse --short=12 HEAD) -t flock-owl:local .
```

The build compiles liblogosdelivery inside Nix. It takes a long time and
needs a lot of free disk space. To run the result, use `flock-owl:local` in
place of the image name, in the `docker run` command or on the compose
file's `image:` line.
Don't push an image you built yourself. It would replace CI's `:latest`,
which works on amd64 and arm64, with an image for your machine's
architecture only.
