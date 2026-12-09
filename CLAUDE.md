# Notes for agents

flock tests LogosChat group chats. Owls, the chat clients in `crates/owl`,
form groups and report what they see to roost, which lives in a separate,
private repository. This repository is public.

## Keep out of this repository

- roost's addresses and the tailnet's name, keys (the flock key, the admin
  key) and `.env` files.
- People: operators' names, and who runs which machine. Those go in roost's
  private docs.
- Anything about flock in a libchat issue: see rule 1 in
  [docs/fork-reports/README.md](docs/fork-reports/README.md).

## Where things are

| For | Read |
|---|---|
| Running owls | [README.md](README.md), [deploy/compose.owls.yml](deploy/compose.owls.yml) |
| How owls work: names, settings, updates, the image | [docs/owls.md](docs/owls.md) |
| Investigating a fork, and writing it up for libchat | [docs/fork-reports/README.md](docs/fork-reports/README.md) |
| The owl | `crates/owl` |
| The owl–roost protocol | `crates/flock-proto` |
| CI | `.github/workflows`: `owl-image.yml` builds the image, `libchat-bump.yml` moves the owl to libchat's main, `flock-tag.yml` points `:flock` at a build |

flock's data is in roost. roost's read-only MCP server serves it, with a
glossary and a schema: start there. roost's operator grants access.

## What isn't obvious

- **flock-proto is roost's contract too.** roost pins the crate at a commit
  of this repository. A change to it needs roost moved to that commit, and
  owls and roosts on either side of the change must keep working together:
  add fields with `#[serde(default)]`.
- **Don't build the owl image on your machine.** The build compiles
  liblogosdelivery in Nix and needs a lot of free disk space. CI builds it
  for amd64 and arm64 on every push to main that changes `crates/`,
  `Cargo.toml`, `Cargo.lock` or `docker/`. Pulling images is fine.
- **Owls update only when roost's admin presses Update owls.** They run
  `:flock`, which only `flock-tag.yml` moves. Never make owls follow
  `:latest` or move `:flock` by themselves: every update restarts the owls,
  and that ends every group they were in.
- **An owl keeps its groups only in memory.** A restart is a new run with a
  new group. Each group a named owl was in keeps listing it, as desynced.
- **At most 5 delivery nodes per public IP address**, counting owls,
  owlets and anything else that runs logos-delivery behind it. With more,
  nodes miss messages and store requests fail.
- **Owls on different builds may not read each other's messages.** Check
  `libchat_rev` and `owl_rev` in roost's `runs` before blaming libchat.
- **The MCP server only reads.** Ordering a re-add, pausing an owl and
  updating the owls go through roost's admin API, with the admin key.

## Writing

- Use the standard term for an action, not a paraphrase: roost *releases* a
  name and *assigns* an identity; data *expires*.
- Integer discriminants are named `...Tag` (`struct VersionTag(u8)`), enum
  discriminants `...Kind` (`enum PayloadKind`). Never mix the two.
- Commit messages start with a short scope, such as `owls:`, `docs:` or
  `ci:`, and say what changed.
