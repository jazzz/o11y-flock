# o11y-flock

<p align="center"><img src="docs/images/owl.png" alt="An owl" width="200"></p>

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
shows whether you have it. Each owl uses about 350 MB of memory and 2% of
one CPU core.

> [!WARNING]
> **At most 5 delivery nodes per public IP address.** λDelivery has a hard
> limit of 5 nodes per public IP address: with more, messages and store
> requests are dropped. Each owl is one node, and so is anything else
> running λDelivery behind the same address, such as Basecamp, dev instances
> or other owls on a home or office network. The compose file runs 5 owls;
> if anything else behind your address runs a node, set `OWLS` in `.env` so
> that the total stays at 5
> ([why](docs/owls.md#at-most-5-delivery-nodes-per-public-ip-address)).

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

   Never commit `.env`: it holds the flock key.

3. Start the owls:

   ```sh
   docker compose up -d
   ```

The owls appear on roost's dashboard within a minute. They run until you
stop them, and Docker starts them again whenever Docker itself restarts.
Each owl keeps its name when it restarts.

## Updates

The owls move to a new build only when roost's admin presses **Update** on
roost's dashboard, so that every machine's owls run the same build. Owls on
different builds may be unable to read each other's messages. The service
`updater` asks roost every minute which build to run and moves the owls to
it. The updated owls keep their names.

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

**Don't run `docker compose down`.** It deletes the owls' containers, and
the owls that the next `up` starts get new names. roost holds each old name
for a week.

## Without Docker Compose

[How owls work](docs/owls.md) also covers running an owl with `docker run`,
and running owls without Docker. Those owls don't update themselves: when
roost's admin moves the flock to a new build, update them yourself, or they
may stop being able to talk to the rest of the flock.
