//! The contract between owls and roost.
//!
//! Owls report facts; roost computes values and judges correctness. Every
//! owl holds the same flock key. On start an owl names itself (its
//! *instance*) and the person running it (its *operator*), roost assigns it a
//! free identity and the settings, and the owl creates one group and runs
//! until it stops, reporting what it sends, receives and sees of its groups.
//! Each start is a new *run* of that owl.
//!
//! An identity is one of the named owls (`barn-01`), which an instance keeps
//! for good, or one of the *ephemeral owls* (`owlet-01`), whose names roost
//! passes from one ephemeral owl to the next. roost picks the names: an owl
//! learns its own from [`StartResp`].

use serde::{Deserialize, Serialize};

/// The longest operator roost keeps, in characters.
pub const MAX_OPERATOR: usize = 64;

pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("clock before 1970")
        .as_millis() as i64
}

/// The group name every flock group carries.
pub const GROUP_NAME: &str = "flock";

/// What an owl sends as chat message content. Content is assumed valid; the
/// body only gives messages a realistic size.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Payload {
    /// `{owl}/{run}/{n}`: unique for good.
    pub msg_id: String,
    pub body: String,
}

impl Payload {
    pub fn encode(&self) -> Vec<u8> {
        serde_json::to_vec(self).expect("payload serializes")
    }

    pub fn decode(bytes: &[u8]) -> Option<Self> {
        serde_json::from_slice(bytes).ok()
    }
}

// ── Reports ─────────────────────────────────────────────────────────────────

/// Where an [`Report::Anomaly`] came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    /// An operation failed.
    Send,
    AddMember,
    RemoveMember,
    CreateGroup,
    /// libchat could not process an inbound frame.
    Inbound,
    /// libchat logged a warning or an error.
    LibchatWarn,
    LibchatError,
    /// The owl panicked; it dies right after reporting this.
    Panic,
}

impl Source {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Send => "send",
            Self::AddMember => "add_member",
            Self::RemoveMember => "remove_member",
            Self::CreateGroup => "create_group",
            Self::Inbound => "inbound",
            Self::LibchatWarn => "libchat_warn",
            Self::LibchatError => "libchat_error",
            Self::Panic => "panic",
        }
    }
}

/// One fact an owl reports. Times are on roost's clock: the owl corrects
/// them by its measured offset.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Report {
    /// The owl sent a message while at `fingerprint`, which ties it to an
    /// epoch and so to who was owed it.
    Sent {
        msg_id: String,
        group: String,
        ts_ms: i64,
        fingerprint: String,
        /// The ID libchat's SDS layer gave the message, the same at every
        /// member. `None` from an owl too old to say.
        #[serde(default)]
        sds_id: Option<String>,
    },
    Received {
        msg_id: String,
        group: String,
        ts_ms: i64,
        /// As in [`Report::Sent`].
        #[serde(default)]
        sds_id: Option<String>,
    },
    /// The group's members as this owl now sees them, by owl name.
    Members {
        group: String,
        ts_ms: i64,
        members: Vec<String>,
    },
    /// The owl's view of the group moved: it applied a commit, or now sees
    /// members that failed auth before. `prev` is `None` when it first joins,
    /// and equals `next` when the epoch moved but the members did not.
    Commit {
        group: String,
        ts_ms: i64,
        prev: Option<String>,
        next: String,
        /// The MLS epoch it is at, which only goes up. `None` from an owl
        /// too old to say, or when libchat does not.
        #[serde(default)]
        epoch: Option<u64>,
        /// libchat's fingerprint of that epoch, the same for every member
        /// at it unless the group forked.
        #[serde(default)]
        epoch_fingerprint: Option<String>,
    },
    /// Another member removed this owl from the group: this run is no longer
    /// in it, and reports nothing more of it unless it is added again, which
    /// starts with a `Commit` whose `prev` is `None`. Messages sent at the
    /// fingerprint the run last reported were still owed to it.
    Removed { group: String, ts_ms: i64 },
    /// Something that should not happen, made visible for debugging.
    Anomaly {
        ts_ms: i64,
        source: Source,
        group: Option<String>,
        message: String,
        /// The log target, or the file and line a panic happened at.
        #[serde(default)]
        location: Option<String>,
    },
    /// The owl carried out a [`ReAddOrder`]. It reports each order once.
    #[serde(rename = "readd")]
    ReAdd {
        group: String,
        ts_ms: i64,
        /// The order's [`ReAddOrder::id`].
        order: i64,
        /// Whether the order asked the next member, as [`ReAddOrder::next`].
        next: bool,
        /// Where libchat said this owl stood in the group just before.
        sync: SyncState,
        /// The epoch `sync` names: for `lagging` the peer's, for `suspect`
        /// the one a commit would not apply at, for `forked` the epoch the
        /// fork is at or before. `None` for the other states.
        #[serde(default)]
        sync_epoch: Option<u64>,
        outcome: ReAddOutcome,
        /// libchat's error, when `outcome` is `failed`.
        #[serde(default)]
        error: Option<String>,
    },
    /// A step a message took through libchat's SDS layer at this owl.
    /// Together with `sent` and `received`, by `sds_id`, they tell a message
    /// that never arrived from one SDS ignored, held, released late or lost,
    /// and show the sender resending or giving up.
    Sds {
        group: String,
        ts_ms: i64,
        /// The message's ID, as in [`Report::Sent`]. `None` for
        /// `fetch_failed`, which names payloads, not messages.
        #[serde(default)]
        sds_id: Option<String>,
        #[serde(flatten)]
        step: SdsStep,
    },
}

/// What happened to a message in SDS, in a [`Report::Sds`]. Its fields sit
/// next to the report's, with `stage` naming the step. Each `received` is
/// followed by `ignored`, `released`, or `buffered` and then `released` or
/// `lost`. A message buffered with neither yet is stuck.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "stage", rename_all = "snake_case")]
pub enum SdsStep {
    /// The message reached the group from delivery, before SDS ordered it.
    /// Every copy is reported, so a duplicate, such as one fetched from the
    /// store again, shows.
    Received {
        /// The signer the message names as its sender. Self-asserted.
        #[serde(default)]
        sender_hint: Option<String>,
        /// The logos-delivery message hash, `0x` and hex, which a store
        /// query takes.
        #[serde(default)]
        delivery_id: Option<String>,
    },
    /// SDS took the message without buffering or releasing it.
    Ignored { reason: IgnoreReason },
    /// SDS holds the message until the messages it depends on are released.
    Buffered {
        /// Dependencies that never arrived.
        missing: Vec<SdsDependency>,
        /// Dependencies that arrived and are held too.
        buffered: Vec<SdsDependency>,
    },
    /// SDS released the message. It goes on to MLS, whatever MLS then does
    /// with it.
    Released {
        /// What it carries: `application`, `proposal` or `commit`, an
        /// `external` frame, or `undecodable`. libchat may name others.
        frame: String,
    },
    /// SDS dropped a held message without releasing it.
    Lost { reason: LossReason },
    /// libchat asked the store for missing dependencies, and the request
    /// failed. They are asked for again only when a message buffered later
    /// names them: match `delivery_ids` with the `delivery_id` of earlier
    /// `buffered` dependencies.
    FetchFailed { delivery_ids: Vec<String> },
    /// The owl published its own message again: no member had acknowledged
    /// it yet.
    Resent,
    /// SDS stopped resending the owl's own message: no member acknowledged
    /// it.
    SendFailed,
}

/// A message a buffered message depends on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SdsDependency {
    pub sds_id: String,
    /// The payload to fetch it from the store by, as in
    /// [`SdsStep::Received`]. `None` when the message depending on it gives
    /// none, so it is never fetched.
    #[serde(default)]
    pub delivery_id: Option<String>,
}

/// Why SDS took a message without buffering or releasing it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IgnoreReason {
    /// The owl sent it: its own message coming back.
    Own,
    /// SDS already holds it.
    Duplicate,
    /// It is from before the owl joined the group, so SDS keeps it as
    /// history.
    BeforeStart,
    /// It names another group's channel.
    WrongChannel,
    /// Its content is over the size SDS takes.
    TooLarge,
    /// A reason libchat gives that this owl doesn't know.
    Other,
}

/// Why SDS dropped a held message.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LossReason {
    /// Its dependencies didn't arrive in time: 10 minutes by default.
    Expired,
    /// It was the oldest held message when the buffer filled.
    BufferFull,
    /// A reason libchat gives that this owl doesn't know.
    Other,
}

/// Where libchat says a member stands in a GroupV3 group, judged from the
/// signed beacons other members send.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SyncState {
    /// No evidence yet, or a state this owl doesn't know.
    Unknown,
    /// A peer holds the same state at this member's epoch.
    Synced,
    /// A peer is at a later epoch: this member may be behind, on that
    /// branch or another.
    Lagging,
    /// A commit for this member's epoch would not apply. Only a hint.
    Suspect,
    /// Verified beacons name other states at epochs this member held.
    Forked,
}

/// What came of a [`ReAddOrder`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReAddOutcome {
    /// libchat sent the request to the other branch. One of its members
    /// removes and re-adds this owl, which then reports a `Commit` on that
    /// branch.
    Asked,
    /// libchat sent nothing: no branch outranks this owl's, no member of it
    /// can answer, or libchat no longer holds the state the fork is at. A
    /// member that isn't `forked` is never asked.
    NotAsked,
    /// The owl isn't in the group: it never was, or it was removed.
    NotInGroup,
    /// libchat returned an error; see `error`.
    Failed,
}

impl Report {
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Sent { .. } => "sent",
            Self::Received { .. } => "received",
            Self::Members { .. } => "members",
            Self::Commit { .. } => "commit",
            Self::Removed { .. } => "removed",
            Self::Anomaly { .. } => "anomaly",
            Self::ReAdd { .. } => "readd",
            Self::Sds { .. } => "sds",
        }
    }
}

// ── roost HTTP API ──────────────────────────────────────────────────────────
//
// `POST /start` carries `Authorization: Bearer <flock key>`; every later
// request of the run carries `Authorization: Bearer <run token>`, which says
// which owl and run it is. `GET /time` is open.

/// What every owl does, set once on roost for the whole flock.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    pub preset: String,
    pub registry_url: String,
    /// Mean messages an owl posts per minute, across all its groups.
    pub posts_per_min: f64,
    /// Members a group adds per hour, shared among its members.
    pub adds_per_hour: f64,
    /// Members a group removes per hour, shared among its members the same
    /// way. A member removes only others, and only from a group of three or
    /// more. Missing from an older roost, which means none.
    #[serde(default)]
    pub removes_per_hour: f64,
    pub min_body: usize,
    pub max_body: usize,
}

/// `GET /time`
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimeResp {
    pub now_ms: i64,
}

/// `POST /start`: the owl's first request. roost assigns the instance a free
/// identity, the same one it had if it had one. It answers `423 Locked` while
/// that owl is paused, no identity is free, or another process is using the
/// instance; the owl waits, without a client, and asks again.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartReq {
    /// Names this owl across restarts: an ID kept in its working directory,
    /// which in Docker is a volume that outlives the container.
    pub instance: String,
    /// Random for each owl process, and kept when an owl restarts itself to
    /// wait out a pause. Tells two processes with one instance apart.
    pub process: String,
    pub libchat_rev: String,
    /// flock's own git commit, with `-dirty` if built from local changes.
    pub owl_rev: String,
    /// The conversation type it creates, e.g. `GroupV3`.
    pub convo_type: String,
    /// Who runs this owl, as they put it: a name or handle, for following up
    /// on what it reports. Not checked; at most [`MAX_OPERATOR`] characters.
    #[serde(default)]
    pub operator: String,
    /// Asks for an owlet rather than a named owl.
    #[serde(default)]
    pub ephemeral: bool,
    /// The owl carries out [`Control::readds`]. An older owl doesn't say,
    /// and ignores them.
    #[serde(default)]
    pub readds: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartResp {
    pub owl: String,
    pub run: i64,
    /// Authenticates the run's later requests.
    pub token: String,
    /// Hex of the installation's 32-byte Ed25519 signing seed.
    pub seed: String,
    /// The account that endorses this installation.
    pub account: String,
    pub settings: Settings,
}

/// `GET /owls`: every owl, and whether it is connected.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Peer {
    pub owl: String,
    pub account: String,
    pub connected: bool,
}

/// `GET /control`: what roost wants of a running owl. Once `paused`, the owl
/// flushes its reports and shuts its client down, so it puts nothing on the
/// network and asks nothing of the registry, then waits to be resumed.
/// Resuming starts a new run: libchat's state was in memory.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Control {
    pub paused: bool,
    /// roost gave this owl's identity to another instance, after not
    /// hearing from this one for a while. The owl shuts down the same way and
    /// asks for an identity again.
    #[serde(default)]
    pub superseded: bool,
    /// Fork recoveries roost wants this run to start. roost lists an order
    /// until the owl's [`Report::ReAdd`] for it arrives. The owl carries out
    /// each order once, however often it is listed. Missing from an older
    /// roost, which means none.
    #[serde(default)]
    pub readds: Vec<ReAddOrder>,
}

/// roost asks a forked owl to be re-added to a group. libchat seals a
/// request to the branch that outranks the owl's and names one of that
/// branch's members, who removes the owl's stale leaf and adds it back with
/// a fresh one. Orders belong to the run whose token fetched them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReAddOrder {
    /// roost's ID for the order, unique for good.
    pub id: i64,
    pub group: String,
    /// Name the next member of that branch, not the one asked before. Ask
    /// again with this only once the first answer had time to land: two
    /// members answering at once fork the group again.
    #[serde(default)]
    pub next: bool,
}

/// `POST /reports`
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReportBatch {
    pub run: i64,
    pub reports: Vec<Report>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_are_tagged_by_kind() {
        let r = Report::Commit {
            group: "g".into(),
            ts_ms: 1,
            prev: None,
            next: "ab".into(),
            epoch: Some(3),
            epoch_fingerprint: Some("e3".into()),
        };
        let v = serde_json::to_value(&r).unwrap();
        assert_eq!(v["kind"], "commit");
        assert_eq!(r.kind(), "commit");
        let e: Report = serde_json::from_str(
            r#"{"kind":"anomaly","ts_ms":2,"source":"add_member","group":null,"message":"x"}"#,
        )
        .unwrap();
        assert!(matches!(
            e,
            Report::Anomaly {
                source: Source::AddMember,
                location: None,
                ..
            }
        ));
    }

    #[test]
    fn start_from_an_older_owl_has_no_operator() {
        let req: StartReq = serde_json::from_str(
            r#"{"instance":"i","process":"p","libchat_rev":"l","owl_rev":"o","convo_type":"GroupV3"}"#,
        )
        .unwrap();
        assert_eq!(req.operator, "");
        assert!(!req.ephemeral);
        assert!(!req.readds);
    }

    #[test]
    fn settings_from_an_older_roost_remove_no_one() {
        let s: Settings = serde_json::from_str(
            r#"{"preset":"p","registry_url":"r","posts_per_min":1.0,"adds_per_hour":1.0,"min_body":1,"max_body":2}"#,
        )
        .unwrap();
        assert_eq!(s.removes_per_hour, 0.0);
    }

    #[test]
    fn a_commit_from_an_older_owl_has_no_epoch() {
        let r: Report = serde_json::from_str(
            r#"{"kind":"commit","group":"g","ts_ms":1,"prev":null,"next":"ab"}"#,
        )
        .unwrap();
        assert!(matches!(
            r,
            Report::Commit {
                epoch: None,
                epoch_fingerprint: None,
                ..
            }
        ));
    }

    #[test]
    fn a_removal_is_reported_by_kind() {
        let r = Report::Removed {
            group: "g".into(),
            ts_ms: 1,
        };
        assert_eq!(serde_json::to_value(&r).unwrap()["kind"], "removed");
        assert_eq!(r.kind(), "removed");
        let v = serde_json::to_value(Source::RemoveMember).unwrap();
        assert_eq!(v, Source::RemoveMember.as_str());
    }

    #[test]
    fn an_sds_step_is_reported_flat_by_kind_and_stage() {
        let dep = SdsDependency {
            sds_id: "m1".into(),
            delivery_id: Some("0x01".into()),
        };
        let steps = [
            (
                SdsStep::Received {
                    sender_hint: Some("ab".into()),
                    delivery_id: Some("0x01".into()),
                },
                "received",
            ),
            (
                SdsStep::Ignored {
                    reason: IgnoreReason::BeforeStart,
                },
                "ignored",
            ),
            (
                SdsStep::Buffered {
                    missing: vec![dep.clone()],
                    buffered: vec![],
                },
                "buffered",
            ),
            (
                SdsStep::Released {
                    frame: "commit".into(),
                },
                "released",
            ),
            (
                SdsStep::Lost {
                    reason: LossReason::BufferFull,
                },
                "lost",
            ),
            (SdsStep::Resent, "resent"),
            (SdsStep::SendFailed, "send_failed"),
        ];
        for (step, stage) in steps {
            let r = Report::Sds {
                group: "g".into(),
                ts_ms: 1,
                sds_id: Some("m2".into()),
                step: step.clone(),
            };
            let v = serde_json::to_value(&r).unwrap();
            assert_eq!(r.kind(), "sds");
            assert_eq!(v["kind"], "sds");
            assert_eq!(v["stage"], stage);
            assert_eq!(v["sds_id"], "m2");
            assert_eq!(v["group"], "g");
            let back: Report = serde_json::from_value(v).unwrap();
            assert!(matches!(back, Report::Sds { step: s, .. } if s == step));
        }
        let v = serde_json::to_value(Report::Sds {
            group: "g".into(),
            ts_ms: 1,
            sds_id: Some("m2".into()),
            step: SdsStep::Buffered {
                missing: vec![dep],
                buffered: vec![],
            },
        })
        .unwrap();
        assert_eq!(v["missing"][0]["sds_id"], "m1");
        assert_eq!(v["missing"][0]["delivery_id"], "0x01");
        let v = serde_json::to_value(Report::Sds {
            group: "g".into(),
            ts_ms: 1,
            sds_id: None,
            step: SdsStep::FetchFailed {
                delivery_ids: vec!["0x01".into()],
            },
        })
        .unwrap();
        assert_eq!(v["stage"], "fetch_failed");
        assert!(v["sds_id"].is_null());
        assert_eq!(
            serde_json::to_value(IgnoreReason::BeforeStart).unwrap(),
            "before_start"
        );
    }

    #[test]
    fn traffic_from_an_older_owl_has_no_sds_id() {
        let r: Report =
            serde_json::from_str(r#"{"kind":"received","msg_id":"o/1/2","group":"g","ts_ms":1}"#)
                .unwrap();
        assert!(matches!(r, Report::Received { sds_id: None, .. }));
    }

    #[test]
    fn control_from_an_older_roost_orders_no_readds() {
        let c: Control = serde_json::from_str(r#"{"paused":false}"#).unwrap();
        assert!(c.readds.is_empty());
        let c: Control = serde_json::from_str(
            r#"{"paused":false,"readds":[{"id":7,"group":"g"},{"id":8,"group":"g","next":true}]}"#,
        )
        .unwrap();
        assert_eq!(
            c.readds,
            [
                ReAddOrder {
                    id: 7,
                    group: "g".into(),
                    next: false
                },
                ReAddOrder {
                    id: 8,
                    group: "g".into(),
                    next: true
                },
            ]
        );
    }

    #[test]
    fn a_readd_is_reported_flat_by_kind() {
        let r = Report::ReAdd {
            group: "g".into(),
            ts_ms: 1,
            order: 7,
            next: false,
            sync: SyncState::Forked,
            sync_epoch: Some(7),
            outcome: ReAddOutcome::NotInGroup,
            error: None,
        };
        let v = serde_json::to_value(&r).unwrap();
        assert_eq!(r.kind(), "readd");
        assert_eq!(v["kind"], "readd");
        assert_eq!(v["sync"], "forked");
        assert_eq!(v["outcome"], "not_in_group");
        let back: Report = serde_json::from_value(v).unwrap();
        assert!(matches!(
            back,
            Report::ReAdd {
                order: 7,
                outcome: ReAddOutcome::NotInGroup,
                ..
            }
        ));
    }
}
