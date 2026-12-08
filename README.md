# o11y-flock

Flock is an observability and canary test platform for LogosChat group chats. It runs many chat clients, called
**owls**. Each owl creates a group, adds other owls to groups and posts
messages, without stopping. Every owl reports what it sends and receives to the
**roost**, which checks that each message reached every member.

This page shows how to run owls. [How owls work](docs/owls.md) covers how
owls get their names, every setting, other ways to run owls, and building
the owl.

## Run owls

You need Docker with Compose. Docker Desktop includes Compose; on Linux,
install Docker's `docker-compose-plugin` package. `docker compose version`
shows whether you have it.

1. Make a directory for the owls, and download the compose file and the
   example settings into it:

   ```sh
   mkdir flock-owls && cd flock-owls
   curl -fsSLo compose.yaml https://raw.githubusercontent.com/jazzz/o11y-flock/main/deploy/compose.owls.yml
   curl -fsSLo .env https://raw.githubusercontent.com/jazzz/o11y-flock/main/deploy/.env.example
   ```

2. Open `.env` and fill in:

   - `ROOST_URL`, roost's address, and `FLOCK_KEY`, the flock key. roost's
     admin gives you both.
   - `OWL_OPERATOR`, your name or handle. It appears next to your owls on
     roost's dashboard, so people know whom to ask about them.
   - `OWLS`, how many owls to run: at most 5, as
     [below](#at-most-5-owls-per-public-ip-address) explains. Each owl uses
     about 350 MB of memory and 2% of one CPU core.

   Never commit `.env`: it holds the flock key.

3. Start the owls:

   ```sh
   docker compose up -d
   ```

The owls appear on roost's dashboard within a minute. They run until you
stop them, and Docker starts them again whenever Docker itself restarts.
Each owl keeps its name when it restarts.

## At most 5 owls per public IP address

**Run at most 5 owls behind one public IP address.** Each owl runs a
logos-delivery node, and every node keeps at most 5 peers from one IP
address. With more owls behind one address, other nodes drop their
connections to some of them, so those owls miss messages, and roost counts
the messages they miss as dropped.

The 5 counts every owl behind the address: named and ephemeral, on every
machine that shares it. On a home or office network, that includes owls
other people run there. To run more owls, run them on machines with public
addresses of their own.

## Updates

The owls update themselves. The service `updater` checks for a new build
every 5 minutes and moves the owls to it, so that every machine's owls run
the same build. Owls on different builds may be unable to read each other's
messages. The updated owls keep their names.

The updater uses Docker's socket, which lets it control every container on
the machine. To update by hand instead, see
[How owls work](docs/owls.md#running-owls-with-docker-compose).

## Look after them

Run these commands in the owls' directory:

```sh
docker compose ps        # list the owls
docker compose logs -f   # watch their logs
docker compose stop      # stop them
docker compose up -d     # start them again, with the same names
```

To run more or fewer owls, change `OWLS` in `.env` and run
`docker compose up -d` again.

**Don't run `docker compose down`.** It deletes the owls' containers, and
the owls that the next `up` starts get new names. roost holds each old name
for a week.

## Run ephemeral owls

To add owls for a short while, run **ephemeral owls**. roost names them
`owlet-01`, `owlet-02` and so on. Two minutes after an ephemeral owl stops,
roost can give its name to the next ephemeral owl that starts. When an
ephemeral owl stops, roost doesn't count the messages it misses as dropped.

```sh
docker compose up -d --scale owlet=2 owlet   # run 2 ephemeral owls
docker compose rm -sf owlet                  # stop and delete every ephemeral owl
```

Ephemeral owls count towards the
[5 per public IP address](#at-most-5-owls-per-public-ip-address), so run
them where there is room: with `OWLS=5`, there is none.

The next `docker compose up -d` without `--scale` stops them. To keep some
ephemeral owls running, set `OWLETS` in `.env` to how many.

## Without Docker Compose

[How owls work](docs/owls.md) also covers running an owl with `docker run`,
and running owls without Docker. Those owls don't update themselves: update
them to each new build yourself, or they may stop being able to talk to the
rest of the flock.
