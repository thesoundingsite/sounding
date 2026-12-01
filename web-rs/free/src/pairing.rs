//! Pairing (`docs/free-tier.md`, "The pairing flow"): from a link to an open
//! data channel, with nothing of ours in between.
//!
//! **The link** is `#<host>/<token>.<check words>`: the DERP server the
//! initiator chose ([`choose_server`]), a random token (16 bytes, base36)
//! and the code, under [`Fragment`]'s rules. From the token both
//! sides derive, domain-separated: the initiator's DERP key (its public
//! half is the address the joiner sends to), the sealing key (never leaves
//! the browsers) and the Sounding id the PAKE, the
//! transcript and the lockout bind.
//!
//! **The exchange**: the joiner repeats a sealed `hello` until an offer
//! arrives; the initiator builds its connection on the first hello, gathers its
//! candidates, and publishes one sealed `offer` (description, candidates, its
//! Role, the version); the joiner answers once with its description and
//! candidates, and again if the offer repeats. Each side carries a random
//! session id, so a second joiner (a forwarded link) is ignored rather than
//! paired.
//!
//! **Nothing leaves the joiner's browser before the joiner acts.**
//! [`join`] awaits its `consent` before it opens a single socket (the link
//! names the server, so it fetches no map), and it
//! builds the peer connection (whose candidate gathering contacts the STUN
//! servers) only once an offer arrives. The initiator builds its own on
//! the first hello, so its address goes to no one who merely opened the
//! link either.

use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;

use chacha20poly1305::aead::{Aead, KeyInit};
use chacha20poly1305::{ChaCha20Poly1305, Key, Nonce};
use futures_util::future::{Either, select, select_all};
use hkdf::Hkdf;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sounding_peer::{SignalPayload, channel_is_usable};
use sounding_protocol_core::{Fragment, Role};
use sounding_web_driver::DriverError;
use sounding_web_driver::clock::Clock;
use sounding_web_driver::peer::{IceServers, PeerEvent, PeerFactory, PeerLink};
use sounding_web_driver::socket::{SocketEvent, WsSocket};
use sounding_web_driver::transport::ADVERTISED_MAX_MESSAGE_BYTES;

use crate::derp::{DerpRoom, SUBPROTOCOL};
use crate::derpmap::DerpMap;
use crate::hex::hex;
use crate::report::{ConnectionReport, ExchangeKind, Flow};
use crate::signal::{SignalEnv, SignalError, Signaler};

/// The free tier's signaling and control formats. A joiner refuses an
/// offer of another version: the two pages are different builds.
pub const FREE_PROTOCOL_VERSION: u32 = 1;

/// How often the joiner repeats its hello until an offer arrives.
const HELLO_REPEAT_MS: f64 = 3_000.0;

/// How long a side waits for its candidate gathering to finish before it
/// sends what it has. A healthy browser finishes in well under a second
/// on most networks; a STUN server that never answers can hold the
/// gathering open far longer, and a candidate that late is not worth the
/// wait.
const GATHER_BOUND_MS: f64 = 8_000.0;

/// How long a side waits for the connection once its offer or answer is
/// published. An estimate: Chromium gives up at 15 s and webrtc-rs at 30 s,
/// and this also has to cover the other side's gathering and the relays.
const CONNECT_BOUND_MS: f64 = 45_000.0;

/// How long a joiner waits for an offer before the page says the link may
/// be dead: the initiator's tab closed, or someone else opened it first.
const STILL_WAITING_MS: f64 = 60_000.0;

/// What the deployment config (inline JSON in the page) gives pairing: where
/// the DERP map is, and the ICE servers.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Deployment {
    /// The DERP map's URL ([`crate::derpmap`]), fetched when someone acts.
    pub derpmap: String,
    pub ice: IceServers,
    /// Where the paid calls to action point, if this deployment has one.
    pub paid_url: Option<String>,
}

/// The inline config's shape: `{"derpmap": "…", "stun": […], "paid_url": …}`.
#[derive(Deserialize)]
struct DeploymentJson {
    derpmap: String,
    stun: Vec<String>,
    #[serde(default)]
    paid_url: Option<String>,
}

impl Deployment {
    /// The page's inline JSON. `None` for anything else: a page whose
    /// config will not parse has nothing to connect with.
    pub fn from_json(text: &str) -> Option<Deployment> {
        let parsed: DeploymentJson = serde_json::from_str(text).ok()?;
        Some(Deployment {
            derpmap: parsed.derpmap,
            ice: IceServers {
                stun_urls: parsed.stun,
                ..IceServers::default()
            },
            paid_url: parsed.paid_url,
        })
    }
}

/// Opens a WebSocket against a URL: the browser's constructor in the page,
/// a scripted fake in tests. `protocol` is the one subprotocol to offer
/// (`Sec-WebSocket-Protocol`), if the server needs one: a DERP server
/// does.
pub trait SocketOpener {
    type Socket: WsSocket;
    fn open(&self, url: &str, protocol: Option<&str>) -> Result<Self::Socket, DriverError>;
}

/// Why pairing ended without a channel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PairError {
    /// No DERP server could be reached.
    Signal(SignalError),
    /// The browser would not build a peer connection or a description.
    Peer(String),
    /// ICE found no path between the two browsers.
    IceFailed,
    /// The other page is a different build.
    OutOfDate { theirs: u32 },
}

impl From<SignalError> for PairError {
    fn from(error: SignalError) -> PairError {
        PairError::Signal(error)
    }
}

impl From<DriverError> for PairError {
    fn from(error: DriverError) -> PairError {
        PairError::Peer(error.0)
    }
}

/// What pairing has to say while it waits, for the page's status line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Progress {
    /// Initiator: the joiner's first hello arrived.
    JoinerArrived,
    /// Joiner: a minute has passed with no offer.
    StillWaiting,
    /// One sealed message went or came: its kind and size, never content.
    Exchanged {
        kind: ExchangeKind,
        flow: Flow,
        sealed_bytes: usize,
    },
    /// This side's candidates are about to be handed over.
    Shared(Vec<SignalPayload>),
    /// The other side's candidates arrived.
    Received(Vec<SignalPayload>),
}

fn exchanged(progress: &dyn Fn(Progress), kind: ExchangeKind, flow: Flow, sealed_bytes: usize) {
    progress(Progress::Exchanged {
        kind,
        flow,
        sealed_bytes,
    });
}

/// A paired side: the connection (kept, since dropping it closes the
/// channel), its open channel, the peer's message limit, and this side's
/// Role.
pub struct Paired<L: PeerLink> {
    pub link: L,
    pub channel: L::Channel,
    pub peer_max_message_bytes: usize,
    pub role: Role,
}

/// A fresh token: 16 random bytes, base36.
pub fn new_token(env: &impl SignalEnv) -> String {
    let mut bytes = [0u8; 16];
    env.fill(&mut bytes);
    let mut n = u128::from_be_bytes(bytes);
    let mut digits = Vec::new();
    loop {
        let digit = (n % 36) as u32;
        digits.push(char::from_digit(digit, 36).expect("below the radix"));
        n /= 36;
        if n == 0 {
            break;
        }
    }
    digits.iter().rev().collect()
}

/// The link's fragment: the DERP server's host, `/`, then the token and,
/// if it can ride along, the code, under [`Fragment`]'s rules. The host
/// cannot go inside the join secret, which must stay alphanumeric, so it
/// goes in front.
pub fn link_fragment(
    host: &str,
    token: &str,
    code: Option<&str>,
) -> Result<String, sounding_protocol_core::FragmentError> {
    Ok(format!("{host}/{}", Fragment::encode(token, code)?))
}

/// A fragment's server host and the rest of it, or `None` for one this
/// page did not make.
pub fn parse_link(fragment: &str) -> Option<(&str, Fragment)> {
    let (host, rest) = fragment.split_once('/')?;
    if !is_server_host(host) {
        return None;
    }
    Some((host, Fragment::parse(rest).ok()?))
}

/// Whether `host` can name a DERP server: a name of letters, digits, dots
/// and hyphens, then optionally `:` and a port.
pub fn is_server_host(host: &str) -> bool {
    let (name, port) = match host.rsplit_once(':') {
        Some((name, port)) => (name, Some(port)),
        None => (host, None),
    };
    let name_ok = !name.is_empty()
        && name.len() <= 253
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-');
    let port_ok = port.is_none_or(|port| port.parse::<u16>().is_ok_and(|port| port > 0));
    name_ok && port_ok
}

/// A DERP server's WebSocket URL: `wss` from an HTTPS page, which may open
/// nothing else; `ws` from a plain-HTTP one (a local walk).
pub fn server_url(host: &str, secure: bool) -> String {
    let scheme = if secure { "wss" } else { "ws" };
    format!("{scheme}://{host}/derp")
}

/// What both sides derive from the token.
#[derive(Clone, PartialEq, Eq)]
pub struct Derived {
    /// The sealing key.
    key: [u8; 32],
    /// The initiator's DERP key: its public half is the address the joiner
    /// sends to on the DERP server.
    derp_initiator: [u8; 32],
    /// The Sounding id the PAKE, the transcript and the lockout bind.
    pub sounding_id: String,
}

impl std::fmt::Debug for Derived {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Never a key.
        write!(f, "Derived {{ sounding_id: {:?} }}", self.sounding_id)
    }
}

impl Derived {
    pub fn from_token(token: &str) -> Derived {
        let labelled = |label: &str| {
            let mut hash = Sha256::new();
            hash.update(label.as_bytes());
            hash.update(token.as_bytes());
            hex(&hash.finalize())
        };
        let expanded = |label: &[u8]| {
            let mut out = [0u8; 32];
            Hkdf::<Sha256>::new(None, token.as_bytes())
                .expand(label, &mut out)
                .expect("32 bytes is a valid HKDF-SHA256 length");
            out
        };
        Derived {
            key: expanded(b"sounding-free/seal/v1"),
            derp_initiator: expanded(b"sounding-free/derp-initiator/v1"),
            sounding_id: format!("free_{}", &labelled("sounding-free/sounding-id/v1")[..32]),
        }
    }

    /// The initiator's DERP secret key: only the initiator logs in with it.
    pub fn derp_initiator_secret(&self) -> [u8; 32] {
        self.derp_initiator
    }

    /// The initiator's DERP public key, where the joiner sends.
    pub fn derp_initiator(&self) -> [u8; 32] {
        crate::derp::public_of(&self.derp_initiator)
    }

    /// `signal`, sealed: a random nonce, then the ciphertext and its tag,
    /// as raw bytes.
    pub fn seal(&self, signal: &Signal, env: &impl SignalEnv) -> Vec<u8> {
        let mut nonce = [0u8; 12];
        env.fill(&mut nonce);
        let plaintext = serde_json::to_vec(signal).expect("a signal serializes");
        let sealed = ChaCha20Poly1305::new(Key::from_slice(&self.key))
            .encrypt(Nonce::from_slice(&nonce), plaintext.as_slice())
            .expect("ChaCha20-Poly1305 seals any message this size");
        let mut out = nonce.to_vec();
        out.extend_from_slice(&sealed);
        out
    }

    /// A sealed signal opened, or `None` for anything that does not open
    /// under this key: authenticity comes from the key only the link's
    /// holders have.
    pub fn open(&self, sealed: &[u8]) -> Option<Signal> {
        if sealed.len() < 12 {
            return None;
        }
        let (nonce, ciphertext) = sealed.split_at(12);
        let plaintext = ChaCha20Poly1305::new(Key::from_slice(&self.key))
            .decrypt(Nonce::from_slice(nonce), ciphertext)
            .ok()?;
        serde_json::from_slice(&plaintext).ok()
    }
}

/// One sealed signaling message.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Signal {
    Hello {
        session: String,
    },
    Offer {
        session: String,
        to: String,
        version: u32,
        role: Role,
        sdp: String,
        candidates: Vec<SignalPayload>,
    },
    Answer {
        session: String,
        to: String,
        sdp: String,
        candidates: Vec<SignalPayload>,
    },
}

/// How long the initiator's probe waits for any server to answer, the
/// map's fetch included.
const PROBE_BOUND_MS: f64 = 10_000.0;

/// The most servers the probe opens. Each one learns this side's address,
/// so a map listing thousands is not obeyed: the first ones listed are
/// opened. tailcat's map listed four regions on 2026-11-30.
const MAX_PROBED_SERVERS: usize = 16;

/// The server the initiator chose, its socket already open: the room is
/// built on the socket the probe raced, not a second one.
pub struct Chosen<S> {
    /// The server's host, for the link ([`link_fragment`]).
    pub host: String,
    socket: S,
    /// The socket's row in the connection report, if the page keeps one.
    row: Option<usize>,
}

impl<S> Chosen<S> {
    /// The open socket, for a caller that builds its own room on it (the
    /// native test peer, which wraps the room to tamper with it).
    pub fn into_socket(self) -> S {
        self.socket
    }
}

/// The initiator's server: every server the map lists, up to the first
/// 16 (`MAX_PROBED_SERVERS`), is opened at once, and the first whose
/// WebSocket opens is kept, so the link names the one that answered this
/// browser fastest. The others are closed. Each one sees this side's
/// address. A list of one is simply opened. No map, an empty one, or none answering
/// within the bound leaves nothing to signal over; the bound starts before
/// the map is fetched. `secure`: whether the page is HTTPS ([`server_url`]).
pub async fn choose_server<M: DerpMap, O: SocketOpener, C: Clock>(
    map: &M,
    secure: bool,
    opener: &O,
    clock: &C,
    report: Option<&Rc<ConnectionReport>>,
) -> Result<Chosen<O::Socket>, SignalError> {
    let mut bound = std::pin::pin!(clock.sleep_ms(PROBE_BOUND_MS));
    let hosts = {
        let fetching = std::pin::pin!(map.hosts());
        match select(fetching, bound.as_mut()).await {
            Either::Left((hosts, _)) => hosts.ok_or(SignalError::Unreachable)?,
            Either::Right(((), _)) => return Err(SignalError::Unreachable),
        }
    };
    let mut opened = Vec::new();
    for host in hosts.into_iter().take(MAX_PROBED_SERVERS) {
        let url = server_url(&host, secure);
        let row = report.map(|report| report.relay_opening(&url));
        match opener.open(&url, Some(SUBPROTOCOL)) {
            Ok(socket) => opened.push((host, socket, row)),
            Err(_) => gone(report, row),
        }
    }
    let winner = first_open(&opened, report, bound.as_mut()).await;
    let mut chosen = None;
    for (index, (host, socket, row)) in opened.into_iter().enumerate() {
        if Some(index) == winner {
            chosen = Some(Chosen { host, socket, row });
        } else {
            socket.close();
            if let (Some(report), Some(row)) = (report, row) {
                report.relay_abandoned(row);
            }
        }
    }
    chosen.ok_or(SignalError::Unreachable)
}

/// The index of the first socket to open, unless every one closes or the
/// bound passes first.
async fn first_open<S: WsSocket, D: Future<Output = ()>>(
    sockets: &[(String, S, Option<usize>)],
    report: Option<&Rc<ConnectionReport>>,
    mut bound: Pin<&mut D>,
) -> Option<usize> {
    let mut racing: Vec<_> = sockets
        .iter()
        .enumerate()
        .map(|(index, (_, socket, _))| {
            Box::pin(async move {
                loop {
                    match socket.next_event().await {
                        SocketEvent::Open => return (index, true),
                        SocketEvent::Closed { .. } => return (index, false),
                        // An error's close follows; a server speaks only
                        // after the open.
                        _ => {}
                    }
                }
            })
        })
        .collect();
    while !racing.is_empty() {
        match select(select_all(racing), bound.as_mut()).await {
            Either::Left((((index, true), _, _), _)) => {
                if let (Some(report), Some(row)) = (report, sockets[index].2) {
                    report.relay_opened(row);
                }
                return Some(index);
            }
            Either::Left((((index, false), _, rest), _)) => {
                gone(report, sockets[index].2);
                racing = rest;
            }
            Either::Right(((), _)) => return None,
        }
    }
    None
}

fn gone(report: Option<&Rc<ConnectionReport>>, row: Option<usize>) {
    if let (Some(report), Some(row)) = (report, row) {
        report.relay_gone(row);
    }
}

fn reporting<S: WsSocket, E: SignalEnv>(
    room: DerpRoom<S, E>,
    report: Option<&Rc<ConnectionReport>>,
    row: Option<usize>,
) -> DerpRoom<S, E> {
    match (report, row) {
        (Some(report), Some(row)) => room.reporting(Rc::clone(report), row),
        _ => room,
    }
}

/// The initiator's whole pairing, over the server [`choose_server`] chose:
/// log in under the token's key, then [`initiate_over`] the room.
#[allow(clippy::too_many_arguments)]
pub async fn initiate<S: WsSocket, P: PeerFactory, C: Clock, E: SignalEnv>(
    token: &str,
    role: Role,
    chosen: Chosen<S>,
    deployment: &Deployment,
    peers: &P,
    clock: &C,
    env: &E,
    report: Option<&Rc<ConnectionReport>>,
    progress: &dyn Fn(Progress),
) -> Result<Paired<P::Link>, PairError> {
    let derived = Derived::from_token(token);
    let room = reporting(
        DerpRoom::initiating(chosen.socket, derived.derp_initiator_secret(), env).admitting({
            // Only a packet sealed under the link's key may take the room.
            let derived = derived.clone();
            Box::new(move |message| derived.open(message).is_some())
        }),
        report,
        chosen.row,
    );
    let paired = initiate_over(
        &room, &derived, role, deployment, peers, clock, env, progress,
    )
    .await;
    room.close();
    paired
}

/// The joiner's whole pairing: wait for `consent`, then open the server
/// the link names (`host`) and [`join_over`] the room. Nothing is opened
/// before `consent` resolves, and no map is ever fetched: the link says
/// where to meet.
#[allow(clippy::too_many_arguments)]
pub async fn join<O: SocketOpener, P: PeerFactory, C: Clock, E: SignalEnv>(
    token: &str,
    host: &str,
    secure: bool,
    consent: impl Future<Output = ()>,
    deployment: &Deployment,
    opener: &O,
    peers: &P,
    clock: &C,
    env: &E,
    report: Option<&Rc<ConnectionReport>>,
    progress: &dyn Fn(Progress),
) -> Result<Paired<P::Link>, PairError> {
    consent.await;
    let derived = Derived::from_token(token);
    let url = server_url(host, secure);
    let row = report.map(|report| report.relay_opening(&url));
    let Ok(socket) = opener.open(&url, Some(SUBPROTOCOL)) else {
        gone(report, row);
        return Err(SignalError::Unreachable.into());
    };
    let room = reporting(
        DerpRoom::joining(socket, derived.derp_initiator(), env),
        report,
        row,
    );
    let paired = join_over(&room, &derived, deployment, peers, clock, env, progress).await;
    room.close();
    paired
}

/// One attempt's peer connection while pairing, closed when this goes out
/// of scope unless [`keep`](Closing::keep) hands it on: every way out of
/// pairing but a usable channel closes it, so ICE stops probing and the
/// other side stops seeing this side's address as live. Nothing is in
/// flight on a connection that never opened a usable channel, so closing
/// at once loses nothing.
struct Closing<L: PeerLink>(Option<L>);

impl<L: PeerLink> Closing<L> {
    fn link(&self) -> &L {
        self.0.as_ref().expect("held until kept")
    }

    fn keep(mut self) -> L {
        self.0.take().expect("kept once")
    }
}

impl<L: PeerLink> Drop for Closing<L> {
    fn drop(&mut self) {
        if let Some(link) = &self.0 {
            link.close();
        }
    }
}

/// The initiator's exchange over an open room.
#[allow(clippy::too_many_arguments)]
pub async fn initiate_over<R: Signaler, P: PeerFactory, C: Clock, E: SignalEnv>(
    room: &R,
    derived: &Derived,
    role: Role,
    deployment: &Deployment,
    peers: &P,
    clock: &C,
    env: &E,
    progress: &dyn Fn(Progress),
) -> Result<Paired<P::Link>, PairError> {
    let session = new_token(env);
    // The first hello: the joiner this Sounding is for.
    let joiner = loop {
        let message = room.next().await?;
        if let Some(Signal::Hello { session: joiner }) = derived.open(&message) {
            exchanged(progress, ExchangeKind::Hello, Flow::Received, message.len());
            break joiner;
        }
    };
    progress(Progress::JoinerArrived);
    let opened = Closing(Some(peers.open(&deployment.ice, false).await?));
    let link = opened.link();
    let sdp = link.offer().await?;
    let candidates = gather(link, clock).await?;
    progress(Progress::Shared(candidates.clone()));
    let offer = derived.seal(
        &Signal::Offer {
            session: session.clone(),
            to: joiner.clone(),
            version: FREE_PROTOCOL_VERSION,
            role,
            sdp,
            candidates,
        },
        env,
    );
    room.publish(offer.clone());
    exchanged(progress, ExchangeKind::Offer, Flow::Sent, offer.len());
    let mut answered = false;
    let mut deadline = std::pin::pin!(clock.sleep_ms(CONNECT_BOUND_MS));
    loop {
        match heard_before(room, link, deadline.as_mut()).await? {
            Either::Left(message) => match derived.open(&message) {
                // The joiner may have missed the offer: send it again.
                Some(Signal::Hello { session: from }) if from == joiner && !answered => {
                    exchanged(progress, ExchangeKind::Hello, Flow::Received, message.len());
                    room.publish(offer.clone());
                    exchanged(progress, ExchangeKind::Offer, Flow::Sent, offer.len());
                }
                Some(Signal::Answer {
                    session: from,
                    to,
                    sdp,
                    candidates,
                }) if from == joiner && to == session && !answered => {
                    answered = true;
                    exchanged(
                        progress,
                        ExchangeKind::Answer,
                        Flow::Received,
                        message.len(),
                    );
                    progress(Progress::Received(candidates.clone()));
                    link.accept_answer(&sdp).await?;
                    add_candidates(link, candidates).await;
                }
                _ => {}
            },
            Either::Right(PeerEvent::ChannelOpen {
                channel,
                peer_max_message_bytes,
            }) => {
                refuse_unusable(link, peer_max_message_bytes)?;
                return Ok(Paired {
                    link: opened.keep(),
                    channel,
                    peer_max_message_bytes,
                    role,
                });
            }
            Either::Right(PeerEvent::IceFailed) => return Err(PairError::IceFailed),
            // Gathering is over; a late candidate has nowhere to go.
            Either::Right(PeerEvent::Local(_)) => {}
        }
    }
}

/// The joiner's exchange over an open room.
#[allow(clippy::too_many_arguments)]
pub async fn join_over<R: Signaler, P: PeerFactory, C: Clock, E: SignalEnv>(
    room: &R,
    derived: &Derived,
    deployment: &Deployment,
    peers: &P,
    clock: &C,
    env: &E,
    progress: &dyn Fn(Progress),
) -> Result<Paired<P::Link>, PairError> {
    let session = new_token(env);
    let hello = derived.seal(
        &Signal::Hello {
            session: session.clone(),
        },
        env,
    );
    let started = clock.now_ms();
    let mut said_still_waiting = false;
    room.publish(hello.clone());
    exchanged(progress, ExchangeKind::Hello, Flow::Sent, hello.len());
    // Hello, repeated, until an offer addressed to this joiner arrives.
    let (initiator, role, offer_sdp, offer_candidates) = loop {
        let heard = {
            let hearing = std::pin::pin!(room.next());
            let waiting = std::pin::pin!(clock.sleep_ms(HELLO_REPEAT_MS));
            match select(hearing, waiting).await {
                Either::Left((message, _)) => Some(message?),
                Either::Right(((), _)) => None,
            }
        };
        let heard_bytes = heard.as_ref().map_or(0, Vec::len);
        match heard.and_then(|message| derived.open(&message)) {
            None => {
                room.publish(hello.clone());
                exchanged(progress, ExchangeKind::Hello, Flow::Sent, hello.len());
                if !said_still_waiting && clock.now_ms() - started >= STILL_WAITING_MS {
                    said_still_waiting = true;
                    progress(Progress::StillWaiting);
                }
            }
            Some(Signal::Offer {
                session: from,
                to,
                version,
                role,
                sdp,
                candidates,
            }) if to == session => {
                if version != FREE_PROTOCOL_VERSION {
                    return Err(PairError::OutOfDate { theirs: version });
                }
                exchanged(progress, ExchangeKind::Offer, Flow::Received, heard_bytes);
                progress(Progress::Received(candidates.clone()));
                break (from, role.opposite(), sdp, candidates);
            }
            Some(_) => {}
        }
    };
    let opened = Closing(Some(peers.open(&deployment.ice, false).await?));
    let link = opened.link();
    let sdp = link.answer(&offer_sdp).await?;
    // Gather first: given the other side's candidates before its own
    // gathering is done, Chromium reports it complete at once with host
    // candidates only, and this side's public address would never be sent
    // (measured 2026-11-08).
    let candidates = gather(link, clock).await?;
    add_candidates(link, offer_candidates).await;
    progress(Progress::Shared(candidates.clone()));
    let answer = derived.seal(
        &Signal::Answer {
            session: session.clone(),
            to: initiator.clone(),
            sdp,
            candidates,
        },
        env,
    );
    room.publish(answer.clone());
    exchanged(progress, ExchangeKind::Answer, Flow::Sent, answer.len());
    let mut deadline = std::pin::pin!(clock.sleep_ms(CONNECT_BOUND_MS));
    loop {
        match heard_before(room, link, deadline.as_mut()).await? {
            // A repeated offer means the answer may have been lost.
            Either::Left(message) => {
                if let Some(Signal::Offer { session: from, .. }) = derived.open(&message)
                    && from == initiator
                {
                    exchanged(progress, ExchangeKind::Offer, Flow::Received, message.len());
                    room.publish(answer.clone());
                    exchanged(progress, ExchangeKind::Answer, Flow::Sent, answer.len());
                }
            }
            Either::Right(PeerEvent::ChannelOpen {
                channel,
                peer_max_message_bytes,
            }) => {
                refuse_unusable(link, peer_max_message_bytes)?;
                return Ok(Paired {
                    link: opened.keep(),
                    channel,
                    peer_max_message_bytes,
                    role,
                });
            }
            Either::Right(PeerEvent::IceFailed) => return Err(PairError::IceFailed),
            Either::Right(PeerEvent::Local(_)) => {}
        }
    }
}

/// Refuses a channel the peer will not take a whole frame on: nothing can
/// be compared over it, and better said now than once both people have
/// typed their numbers. Closes the connection so the other side finds out.
/// Compares the advertised number untouched: the mux's five bytes ride
/// inside the frame budget, as its doc says.
fn refuse_unusable<L: PeerLink>(link: &L, peer_max_message_bytes: usize) -> Result<(), PairError> {
    if channel_is_usable(peer_max_message_bytes, ADVERTISED_MAX_MESSAGE_BYTES) {
        return Ok(());
    }
    link.close();
    Err(PairError::Peer(format!(
        "the other side accepts messages of {peer_max_message_bytes} B, and a Sounding needs {ADVERTISED_MAX_MESSAGE_BYTES} B"
    )))
}

/// The next thing either the room or the connection says, unless the
/// deadline passes first: a browser may never report a failure, and a
/// connection with no candidates never has one to report. The deadline is
/// polled last, so a channel already open wins.
async fn heard_before<R: Signaler, L: PeerLink, D: Future<Output = ()>>(
    room: &R,
    link: &L,
    deadline: Pin<&mut D>,
) -> Result<Either<Vec<u8>, PeerEvent<L::Channel>>, PairError> {
    let hearing = std::pin::pin!(room.next());
    let connecting = std::pin::pin!(link.next_event());
    match select(select(hearing, connecting), deadline).await {
        Either::Left((Either::Left((message, _)), _)) => Ok(Either::Left(message?)),
        Either::Left((Either::Right((event, _)), _)) => Ok(Either::Right(event)),
        Either::Right(((), _)) => Err(PairError::IceFailed),
    }
}

/// This side's candidates, until the browser says gathering is over or the
/// bound passes. They travel together, in the one offer or answer: one
/// message each way through a server that rate-limits.
async fn gather<L: PeerLink, C: Clock>(
    link: &L,
    clock: &C,
) -> Result<Vec<SignalPayload>, PairError> {
    let mut candidates = Vec::new();
    let bound = std::pin::pin!(clock.sleep_ms(GATHER_BOUND_MS));
    let mut bound = bound;
    loop {
        let event = {
            let next = std::pin::pin!(link.next_event());
            match select(next, bound.as_mut()).await {
                Either::Left((event, _)) => event,
                Either::Right(((), _)) => return Ok(candidates),
            }
        };
        match event {
            PeerEvent::Local(SignalPayload::EndOfCandidates) => return Ok(candidates),
            PeerEvent::Local(candidate @ SignalPayload::Candidate { .. }) => {
                candidates.push(candidate)
            }
            PeerEvent::IceFailed => return Err(PairError::IceFailed),
            // Neither a description nor an open channel can arrive before
            // the other side has answered.
            PeerEvent::Local(_) | PeerEvent::ChannelOpen { .. } => {}
        }
    }
}

async fn add_candidates<L: PeerLink>(link: &L, candidates: Vec<SignalPayload>) {
    for candidate in candidates {
        if let SignalPayload::Candidate {
            candidate,
            sdp_mid,
            sdp_m_line_index,
        } = candidate
        {
            link.add_candidate(candidate, sdp_mid, sdp_m_line_index)
                .await;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    use futures_util::future::join;
    use sounding_web_driver::fakes::{
        FakeChannel, FakeClock, FakePeer, FakePeerFactory, FakeSocket, PatientClock,
    };

    use tokio::sync::mpsc;

    use super::*;

    /// A fixed clock and a counter for randomness.
    struct TestEnv(Cell<u8>);

    impl SignalEnv for TestEnv {
        fn fill(&self, bytes: &mut [u8]) {
            for b in bytes {
                self.0.set(self.0.get().wrapping_add(1));
                *b = self.0.get();
            }
        }
    }

    fn env(seed: u8) -> TestEnv {
        TestEnv(Cell::new(seed))
    }

    /// One end of an in-memory room: what it publishes the other end
    /// hears, and it keeps what it published.
    struct RoomEnd {
        out: mpsc::UnboundedSender<Vec<u8>>,
        inbound: RefCell<mpsc::UnboundedReceiver<Vec<u8>>>,
        published: RefCell<Vec<Vec<u8>>>,
    }

    fn room_pair() -> (RoomEnd, RoomEnd) {
        let (a_out, b_in) = mpsc::unbounded_channel();
        let (b_out, a_in) = mpsc::unbounded_channel();
        let end = |out, inbound| RoomEnd {
            out,
            inbound: RefCell::new(inbound),
            published: RefCell::new(Vec::new()),
        };
        (end(a_out, a_in), end(b_out, b_in))
    }

    impl Signaler for RoomEnd {
        fn publish(&self, message: Vec<u8>) {
            self.published.borrow_mut().push(message.clone());
            let _ = self.out.send(message);
        }

        // One reader per room, so the borrow held across the await is
        // never contended.
        #[allow(clippy::await_holding_refcell_ref)]
        async fn next(&self) -> Result<Vec<u8>, SignalError> {
            self.inbound
                .borrow_mut()
                .recv()
                .await
                .ok_or(SignalError::Unreachable)
        }

        fn close(&self) {}
    }

    fn candidate(line: &str) -> PeerEvent<FakeChannel> {
        PeerEvent::Local(SignalPayload::Candidate {
            candidate: line.into(),
            sdp_mid: Some("0".into()),
            sdp_m_line_index: Some(0),
        })
    }

    /// A peer that gathers one candidate, then opens its channel.
    fn scripted_peer(line: &str) -> FakePeer {
        let peer = FakePeer::new();
        peer.script(candidate(line));
        peer.script(PeerEvent::Local(SignalPayload::EndOfCandidates));
        peer.script(PeerEvent::ChannelOpen {
            channel: FakeChannel::default(),
            peer_max_message_bytes: 262_144,
        });
        peer
    }

    /// The offering side as a browser behaves: its channel opens only once
    /// the answer is applied, which a scripted FakePeer cannot express.
    struct Offerer(FakePeer);

    impl Offerer {
        fn new(line: &str) -> Offerer {
            let peer = FakePeer::new();
            peer.script(candidate(line));
            peer.script(PeerEvent::Local(SignalPayload::EndOfCandidates));
            Offerer(peer)
        }
    }

    impl PeerLink for Offerer {
        type Channel = FakeChannel;
        async fn offer(&self) -> Result<String, DriverError> {
            self.0.offer().await
        }
        async fn answer(&self, offer: &str) -> Result<String, DriverError> {
            self.0.answer(offer).await
        }
        async fn accept_answer(&self, answer: &str) -> Result<(), DriverError> {
            self.0.accept_answer(answer).await?;
            self.0.script(PeerEvent::ChannelOpen {
                channel: FakeChannel::default(),
                peer_max_message_bytes: 262_144,
            });
            Ok(())
        }
        async fn add_candidate(&self, c: String, mid: Option<String>, index: Option<u16>) {
            self.0.add_candidate(c, mid, index).await
        }
        async fn next_event(&self) -> PeerEvent<FakeChannel> {
            self.0.next_event().await
        }
        async fn selected_path(&self) -> Option<sounding_peer::TransportPath> {
            None
        }
        fn close(&self) {}
    }

    fn added(link: &FakePeer) -> Vec<String> {
        link.candidates().into_iter().map(|(c, _, _)| c).collect()
    }

    #[test]
    fn the_derivations_are_deterministic_and_separated() {
        let a = Derived::from_token("abc123");
        assert_eq!(a, Derived::from_token("abc123"));
        let b = Derived::from_token("abc124");
        assert_ne!(a.key, b.key);
        assert_ne!(a.sounding_id, b.sounding_id);
        assert!(a.sounding_id.starts_with("free_") && a.sounding_id.len() == 37);
        assert!(
            !format!("{a:?}").contains(&hex(&a.key)),
            "Debug never shows the key"
        );
    }

    #[test]
    fn a_sealed_signal_opens_only_under_its_own_key_and_untouched() {
        let derived = Derived::from_token("abc123");
        let hello = Signal::Hello {
            session: "s1".into(),
        };
        let sealed = derived.seal(&hello, &env(0));
        let plaintext = serde_json::to_vec(&hello).unwrap();
        assert_eq!(
            sealed.len(),
            12 + plaintext.len() + 16,
            "raw: the nonce, the ciphertext, the tag, and nothing else"
        );
        assert_eq!(derived.open(&sealed), Some(hello));
        assert_eq!(Derived::from_token("other").open(&sealed), None);
        let mut tampered = sealed.clone();
        *tampered.last_mut().unwrap() ^= 1;
        assert_eq!(derived.open(&tampered), None);
        assert_eq!(derived.open(&sealed[..11]), None);
        assert_eq!(derived.open(&[]), None);
    }

    /// The initiator's DERP key: the same on both sides of one link,
    /// different for another link, and its own HKDF output, apart from the
    /// sealing key.
    #[test]
    fn the_initiators_derp_key_comes_from_the_token_alone() {
        let derived = Derived::from_token("abc123");
        assert_eq!(
            derived.derp_initiator(),
            Derived::from_token("abc123").derp_initiator()
        );
        assert_ne!(
            derived.derp_initiator(),
            Derived::from_token("abc124").derp_initiator()
        );
        assert_eq!(
            derived.derp_initiator(),
            crate::derp::public_of(&derived.derp_initiator_secret())
        );
        let mut expected = [0u8; 32];
        Hkdf::<Sha256>::new(None, b"abc123")
            .expand(b"sounding-free/derp-initiator/v1", &mut expected)
            .unwrap();
        assert_eq!(derived.derp_initiator_secret(), expected);
        assert_ne!(derived.derp_initiator_secret(), derived.key);
    }

    #[test]
    fn a_token_is_base36_and_rides_a_link_with_its_code() {
        let token = new_token(&env(0));
        assert!(
            token
                .chars()
                .all(|c| c.is_ascii_digit() || c.is_ascii_lowercase())
        );
        assert!(token.len() <= 25, "16 bytes in base36: {token}");
        assert_ne!(token, new_token(&env(99)));
        let fragment = Fragment::encode(&token, Some("amber canyon")).unwrap();
        let parsed = Fragment::parse(&fragment).unwrap();
        assert_eq!(parsed.join_secret, token);
        assert_eq!(parsed.code.as_deref(), Some("amber canyon"));
    }

    /// The whole exchange between two sides: each gets its channel, the
    /// joiner the opposite Role, and each connection the other's
    /// candidates.
    #[tokio::test]
    async fn the_two_sides_pair_over_one_room() {
        let (ours, theirs) = room_pair();
        let derived = Derived::from_token("abc123");
        let deployment = Deployment::default();
        let (ienv, jenv) = (env(0), env(100));
        let initiator_peers = FakePeerFactory::handing_over(Offerer::new("cand-i"));
        let joiner_peers = FakePeerFactory::handing_over(scripted_peer("cand-j"));
        let (initiator, joiner) = join(
            initiate_over(
                &ours,
                &derived,
                Role::Ceiling,
                &deployment,
                &initiator_peers,
                &PatientClock,
                &ienv,
                &|_| {},
            ),
            join_over(
                &theirs,
                &derived,
                &deployment,
                &joiner_peers,
                &PatientClock,
                &jenv,
                &|_| {},
            ),
        )
        .await;
        let (initiator, joiner) = (initiator.unwrap(), joiner.unwrap());
        assert_eq!(initiator.role, Role::Ceiling);
        assert_eq!(joiner.role, Role::Floor);
        assert_eq!(added(&initiator.link.0), vec!["cand-j"]);
        assert_eq!(added(&joiner.link), vec!["cand-i"]);
        assert_eq!(joiner.peer_max_message_bytes, 262_144);
        // One offer and one answer: candidates travel together.
        assert_eq!(ours.published.borrow().len(), 1);
        assert_eq!(
            theirs.published.borrow().len(),
            2,
            "a hello, then the answer"
        );
    }

    /// The initiator answers the first joiner only: a second hello (a
    /// forwarded link) gets nothing, and its answer is not applied.
    #[tokio::test]
    async fn a_second_joiner_is_ignored() {
        let (deployment, env0) = (Deployment::default(), env(0));
        let (ours, theirs) = room_pair();
        let derived = Derived::from_token("abc123");
        let peer = FakePeer::new();
        peer.script(PeerEvent::Local(SignalPayload::EndOfCandidates));
        let peers = FakePeerFactory::handing_over(peer);
        let seal = |signal: Signal| derived.seal(&signal, &env(200));
        theirs.publish(seal(Signal::Hello {
            session: "first".into(),
        }));
        theirs.publish(seal(Signal::Hello {
            session: "second".into(),
        }));
        let driving = async {
            // The offer, addressed to the first joiner.
            let offer = derived.open(&theirs.next().await.unwrap()).unwrap();
            let Signal::Offer { session, to, .. } = offer else {
                panic!("an offer");
            };
            assert_eq!(to, "first");
            theirs.publish(seal(Signal::Answer {
                session: "second".into(),
                to: session.clone(),
                sdp: "wrong".into(),
                candidates: vec![],
            }));
            theirs.publish(seal(Signal::Answer {
                session: "first".into(),
                to: session,
                sdp: "right".into(),
                candidates: vec![SignalPayload::Candidate {
                    candidate: "cand-first".into(),
                    sdp_mid: None,
                    sdp_m_line_index: None,
                }],
            }));
        };
        let pairing = initiate_over(
            &ours,
            &derived,
            Role::Floor,
            &deployment,
            &peers,
            &PatientClock,
            &env0,
            &|_| {},
        );
        // The pairing never finishes (no channel opens); the driver does.
        let pairing = std::pin::pin!(pairing);
        let driving = std::pin::pin!(async {
            driving.await;
            for _ in 0..10 {
                tokio::task::yield_now().await;
            }
        });
        let Either::Right(((), _)) = select(pairing, driving).await else {
            panic!("the pairing ended without a channel");
        };
        assert_eq!(
            ours.published.borrow().len(),
            1,
            "no offer for the second hello"
        );
    }

    /// Chromium, as measured 2026-11-08: an answerer given the other side's
    /// candidates before its own gathering is done reports gathering
    /// complete at once with host candidates only, never contacting STUN.
    struct LikeChromium {
        added_remote: Cell<bool>,
        step: Cell<u8>,
    }

    impl PeerLink for LikeChromium {
        type Channel = FakeChannel;
        async fn offer(&self) -> Result<String, DriverError> {
            Ok("offer".into())
        }
        async fn answer(&self, _offer: &str) -> Result<String, DriverError> {
            Ok("answer".into())
        }
        async fn accept_answer(&self, _answer: &str) -> Result<(), DriverError> {
            Ok(())
        }
        async fn add_candidate(&self, _c: String, _m: Option<String>, _i: Option<u16>) {
            self.added_remote.set(true);
        }
        async fn next_event(&self) -> PeerEvent<FakeChannel> {
            let step = self.step.get();
            self.step.set(step + 1);
            match (step, self.added_remote.get()) {
                (0, _) => candidate("candidate:1 1 udp 1 a.local 5 typ host"),
                (1, false) => candidate("candidate:2 1 udp 1 203.0.113.5 6 typ srflx"),
                (1, true) | (2, false) => PeerEvent::Local(SignalPayload::EndOfCandidates),
                _ => PeerEvent::ChannelOpen {
                    channel: FakeChannel::default(),
                    peer_max_message_bytes: 262_144,
                },
            }
        }
        async fn selected_path(&self) -> Option<sounding_peer::TransportPath> {
            None
        }
        fn close(&self) {}
    }

    /// The joiner finishes gathering before it takes the offer's candidates,
    /// or its public address never reaches the initiator.
    #[tokio::test]
    async fn the_joiner_gathers_before_taking_the_offers_candidates() {
        let (ours, theirs) = room_pair();
        let derived = Derived::from_token("abc123");
        let deployment = Deployment::default();
        let env1 = env(50);
        let peers = FakePeerFactory::handing_over(LikeChromium {
            added_remote: Cell::new(false),
            step: Cell::new(0),
        });
        let shared = RefCell::new(Vec::new());
        let report = |progress: Progress| {
            if let Progress::Shared(candidates) = progress {
                shared.borrow_mut().extend(candidates);
            }
        };
        let joining = join_over(
            &theirs,
            &derived,
            &deployment,
            &peers,
            &PatientClock,
            &env1,
            &report,
        );
        let offering = async {
            let Some(Signal::Hello { session }) = derived.open(&ours.next().await.unwrap()) else {
                panic!("a hello first");
            };
            ours.publish(derived.seal(
                &Signal::Offer {
                    session: "i".into(),
                    to: session,
                    version: FREE_PROTOCOL_VERSION,
                    role: Role::Floor,
                    sdp: "sdp".into(),
                    candidates: vec![SignalPayload::Candidate {
                        candidate: "candidate:9 1 udp 1 b.local 5 typ host".into(),
                        sdp_mid: None,
                        sdp_m_line_index: None,
                    }],
                },
                &env(60),
            ));
        };
        let (joined, ()) = join(joining, offering).await;
        assert!(joined.is_ok());
        let lines: Vec<String> = shared
            .borrow()
            .iter()
            .filter_map(|c| match c {
                SignalPayload::Candidate { candidate, .. } => Some(candidate.clone()),
                _ => None,
            })
            .collect();
        assert!(
            lines.iter().any(|line| line.contains("typ srflx")),
            "the public address must be in the answer: {lines:?}"
        );
    }

    /// A joiner refuses an offer from another build.
    #[tokio::test]
    async fn the_joiner_refuses_another_version() {
        let (deployment, env0) = (Deployment::default(), env(0));
        let (ours, theirs) = room_pair();
        let derived = Derived::from_token("abc123");
        let peers = FakePeerFactory::<FakePeer>::refusing();
        let joining = join_over(
            &theirs,
            &derived,
            &deployment,
            &peers,
            &PatientClock,
            &env0,
            &|_| {},
        );
        let offering = async {
            let Some(Signal::Hello { session }) = derived.open(&ours.next().await.unwrap()) else {
                panic!("a hello first");
            };
            ours.publish(derived.seal(
                &Signal::Offer {
                    session: "i".into(),
                    to: session,
                    version: FREE_PROTOCOL_VERSION + 1,
                    role: Role::Floor,
                    sdp: "sdp".into(),
                    candidates: vec![],
                },
                &env(50),
            ));
        };
        let (joined, ()) = join(joining, offering).await;
        assert_eq!(
            joined.err(),
            Some(PairError::OutOfDate {
                theirs: FREE_PROTOCOL_VERSION + 1
            })
        );
    }

    /// A clock each of whose sleeps yields, then advances 3 s.
    struct Ticking(Cell<f64>);

    impl Clock for Ticking {
        fn now_ms(&self) -> f64 {
            self.0.get()
        }
        async fn sleep_ms(&self, ms: f64) {
            tokio::task::yield_now().await;
            self.0.set(self.0.get() + ms);
        }
    }

    /// The advertised number is compared as it stands: Chrome's exactly
    /// 262,144 is enough, one byte less is not, and a refusal closes.
    #[test]
    fn a_channel_is_refused_only_below_a_whole_frame() {
        let enough = FakePeer::new();
        assert!(refuse_unusable(&enough, 262_144).is_ok());
        assert!(!enough.is_closed());
        let short = FakePeer::new();
        assert!(matches!(
            refuse_unusable(&short, 262_143),
            Err(PairError::Peer(_))
        ));
        assert!(short.is_closed());
    }

    /// A clock that writes down every sleep and ends only those of `ends`
    /// milliseconds.
    struct Deadlines {
        slept: RefCell<Vec<f64>>,
        ends: f64,
    }

    impl Deadlines {
        fn ending_at(ends: f64) -> Deadlines {
            Deadlines {
                slept: RefCell::new(Vec::new()),
                ends,
            }
        }
    }

    impl Clock for Deadlines {
        fn now_ms(&self) -> f64 {
            0.0
        }
        async fn sleep_ms(&self, ms: f64) {
            self.slept.borrow_mut().push(ms);
            if ms != self.ends {
                std::future::pending::<()>().await
            }
        }
    }

    const CONNECT_DEADLINE: f64 = 45_000.0;
    const SETTLED: std::time::Duration = std::time::Duration::from_secs(5);

    /// A peer that gathers and then never connects: the browser that
    /// reports nothing at all.
    fn never_connects(line: &str) -> FakePeer {
        let peer = FakePeer::new();
        peer.script(candidate(line));
        peer.script(PeerEvent::Local(SignalPayload::EndOfCandidates));
        peer
    }

    #[tokio::test]
    async fn an_initiator_stops_waiting_to_connect_at_the_deadline() {
        let (deployment, env0) = (Deployment::default(), env(0));
        let (ours, theirs) = room_pair();
        let derived = Derived::from_token("abc123");
        let peers = FakePeerFactory::handing_over(never_connects("cand-i"));
        theirs.publish(derived.seal(
            &Signal::Hello {
                session: "joiner".into(),
            },
            &env(200),
        ));
        let clock = Deadlines::ending_at(CONNECT_DEADLINE);
        let paired = tokio::time::timeout(
            SETTLED,
            initiate_over(
                &ours,
                &derived,
                Role::Floor,
                &deployment,
                &peers,
                &clock,
                &env0,
                &|_| {},
            ),
        )
        .await
        .expect("the deadline ends the wait");
        assert!(matches!(paired, Err(PairError::IceFailed)));
        assert_eq!(ours.published.borrow().len(), 1, "the offer went first");
        assert_eq!(*clock.slept.borrow(), vec![CONNECT_DEADLINE]);
    }

    #[tokio::test]
    async fn a_joiner_stops_waiting_to_connect_at_the_deadline() {
        let (deployment, env0) = (Deployment::default(), env(0));
        let (ours, theirs) = room_pair();
        let derived = Derived::from_token("abc123");
        let peers = FakePeerFactory::handing_over(never_connects("cand-j"));
        let offering = async {
            let Some(Signal::Hello { session }) = derived.open(&ours.next().await.unwrap()) else {
                panic!("a hello");
            };
            ours.publish(derived.seal(
                &Signal::Offer {
                    session: "initiator".into(),
                    to: session,
                    version: FREE_PROTOCOL_VERSION,
                    role: Role::Ceiling,
                    sdp: "offer".into(),
                    candidates: vec![],
                },
                &env(200),
            ));
        };
        let clock = Deadlines::ending_at(CONNECT_DEADLINE);
        let joining = join_over(
            &theirs,
            &derived,
            &deployment,
            &peers,
            &clock,
            &env0,
            &|_| {},
        );
        let (paired, ()) = tokio::time::timeout(SETTLED, join(joining, offering))
            .await
            .expect("the deadline ends the wait");
        assert!(matches!(paired, Err(PairError::IceFailed)));
        assert_eq!(
            theirs.published.borrow().len(),
            2,
            "a hello, then the answer"
        );
        assert_eq!(clock.slept.borrow().last(), Some(&CONNECT_DEADLINE));
    }

    /// Runs the initiator's exchange over `peer` to its end, against a
    /// joiner that says hello and nothing more; with `room_stays` false the
    /// room goes away after the hello.
    async fn initiator_ends(
        peer: &Rc<FakePeer>,
        clock: &impl Clock,
        room_stays: bool,
    ) -> Result<Paired<Rc<FakePeer>>, PairError> {
        let (deployment, env0) = (Deployment::default(), env(0));
        let (ours, theirs) = room_pair();
        let derived = Derived::from_token("abc123");
        theirs.publish(derived.seal(
            &Signal::Hello {
                session: "joiner".into(),
            },
            &env(200),
        ));
        let _theirs = room_stays.then_some(theirs);
        let peers = FakePeerFactory::handing_over(Rc::clone(peer));
        tokio::time::timeout(
            SETTLED,
            initiate_over(
                &ours,
                &derived,
                Role::Floor,
                &deployment,
                &peers,
                clock,
                &env0,
                &|_| {},
            ),
        )
        .await
        .expect("the exchange ends")
    }

    /// Every way the initiator's pairing fails once its connection exists
    /// closes that connection: ICE stops, and the other side stops seeing
    /// this side's address as live.
    #[tokio::test]
    async fn an_initiator_closes_its_connection_on_every_failure() {
        let deadline = Rc::new(never_connects("cand-i"));
        let ended = initiator_ends(&deadline, &Deadlines::ending_at(CONNECT_DEADLINE), true).await;
        assert!(matches!(ended, Err(PairError::IceFailed)));
        assert!(deadline.is_closed(), "the 45 s deadline closes");

        let failed = Rc::new(never_connects("cand-i"));
        failed.script(PeerEvent::IceFailed);
        let ended = initiator_ends(&failed, &PatientClock, true).await;
        assert!(matches!(ended, Err(PairError::IceFailed)));
        assert!(failed.is_closed(), "ICE failing closes");

        let unheard = Rc::new(never_connects("cand-i"));
        let ended = initiator_ends(&unheard, &PatientClock, false).await;
        assert!(matches!(ended, Err(PairError::Signal(_))));
        assert!(unheard.is_closed(), "the room going away closes");

        let refusing = Rc::new(FakePeer::new());
        refusing.fail_offer();
        let ended = initiator_ends(&refusing, &PatientClock, true).await;
        assert!(matches!(ended, Err(PairError::Peer(_))));
        assert!(refusing.is_closed(), "a description that fails closes");
    }

    /// Runs the joiner's exchange over `peer` to its end, against an
    /// initiator that sends one offer and nothing more.
    async fn joiner_ends(
        peer: &Rc<FakePeer>,
        clock: &impl Clock,
    ) -> Result<Paired<Rc<FakePeer>>, PairError> {
        let (deployment, env0) = (Deployment::default(), env(0));
        let (ours, theirs) = room_pair();
        let derived = Derived::from_token("abc123");
        let peers = FakePeerFactory::handing_over(Rc::clone(peer));
        let offering = async {
            let Some(Signal::Hello { session }) = derived.open(&ours.next().await.unwrap()) else {
                panic!("a hello");
            };
            ours.publish(derived.seal(
                &Signal::Offer {
                    session: "initiator".into(),
                    to: session,
                    version: FREE_PROTOCOL_VERSION,
                    role: Role::Ceiling,
                    sdp: "offer".into(),
                    candidates: vec![],
                },
                &env(200),
            ));
        };
        let joining = join_over(
            &theirs,
            &derived,
            &deployment,
            &peers,
            clock,
            &env0,
            &|_| {},
        );
        let (paired, ()) = tokio::time::timeout(SETTLED, join(joining, offering))
            .await
            .expect("the exchange ends");
        paired
    }

    #[tokio::test]
    async fn a_joiner_closes_its_connection_on_every_failure() {
        let deadline = Rc::new(never_connects("cand-j"));
        let ended = joiner_ends(&deadline, &Deadlines::ending_at(CONNECT_DEADLINE)).await;
        assert!(matches!(ended, Err(PairError::IceFailed)));
        assert!(deadline.is_closed(), "the 45 s deadline closes");

        let failed = Rc::new(never_connects("cand-j"));
        failed.script(PeerEvent::IceFailed);
        let ended = joiner_ends(&failed, &PatientClock).await;
        assert!(matches!(ended, Err(PairError::IceFailed)));
        assert!(failed.is_closed(), "ICE failing closes");

        let refusing = Rc::new(FakePeer::new());
        refusing.fail_answer();
        let ended = joiner_ends(&refusing, &PatientClock).await;
        assert!(matches!(ended, Err(PairError::Peer(_))));
        assert!(refusing.is_closed(), "a description that fails closes");
    }

    /// A usable channel is handed on open: the run needs its connection.
    #[tokio::test]
    async fn a_usable_channel_keeps_its_connection_open() {
        let peer = Rc::new(scripted_peer("cand-i"));
        let paired = initiator_ends(&peer, &PatientClock, true).await;
        assert!(paired.is_ok());
        assert!(!peer.is_closed());
        drop(paired);
        let peer = Rc::new(scripted_peer("cand-j"));
        let paired = joiner_ends(&peer, &PatientClock).await;
        assert!(paired.is_ok());
        assert!(!peer.is_closed());
    }

    /// The deadline loses to a channel that has opened: a fake clock's
    /// sleep is over at once, and the channel is still the answer.
    #[tokio::test]
    async fn a_channel_already_open_beats_the_deadline() {
        let (deployment, env0) = (Deployment::default(), env(0));
        let (ours, theirs) = room_pair();
        let derived = Derived::from_token("abc123");
        let peers = FakePeerFactory::handing_over(scripted_peer("cand-i"));
        theirs.publish(derived.seal(
            &Signal::Hello {
                session: "joiner".into(),
            },
            &env(200),
        ));
        let paired = initiate_over(
            &ours,
            &derived,
            Role::Floor,
            &deployment,
            &peers,
            &sounding_web_driver::fakes::FakeClock::new(),
            &env0,
            &|_| {},
        )
        .await;
        assert!(paired.is_ok());
    }

    /// After a minute with no offer the joiner says so, once, and keeps
    /// saying hello.
    #[tokio::test]
    async fn a_joiner_with_no_offer_after_a_minute_is_told_once() {
        let (deployment, env0) = (Deployment::default(), env(0));
        let (_ours, theirs) = room_pair();
        let derived = Derived::from_token("abc123");
        let peers = FakePeerFactory::<FakePeer>::refusing();
        let said = RefCell::new(Vec::new());
        let clock = Ticking(Cell::new(0.0));
        let report = |p: Progress| said.borrow_mut().push((p, clock.now_ms()));
        let joining = std::pin::pin!(join_over(
            &theirs,
            &derived,
            &deployment,
            &peers,
            &clock,
            &env0,
            &report,
        ));
        let waiting = std::pin::pin!(async {
            for _ in 0..200 {
                tokio::task::yield_now().await;
            }
        });
        assert!(matches!(select(joining, waiting).await, Either::Right(_)));
        let still: Vec<_> = said
            .borrow()
            .iter()
            .filter(|(p, _)| *p == Progress::StillWaiting)
            .cloned()
            .collect();
        assert_eq!(still, vec![(Progress::StillWaiting, 60_000.0)]);
        assert!(
            theirs.published.borrow().len() > 21,
            "hello keeps repeating"
        );
    }

    /// The inline config: the fields the page's script tag carries.
    #[test]
    fn the_deployment_config_parses_and_refuses_what_it_cannot_read() {
        let parsed = Deployment::from_json(
            r#"{"derpmap":"https://m/derpmap.json","stun":["stun:b:3478"],"paid_url":"https://c/"}"#,
        )
        .unwrap();
        assert_eq!(parsed.derpmap, "https://m/derpmap.json");
        assert_eq!(parsed.ice.stun_urls, vec!["stun:b:3478"]);
        assert_eq!(parsed.paid_url.as_deref(), Some("https://c/"));
        assert!(Deployment::from_json(r#"{"stun":[]}"#).is_none());
        assert!(Deployment::from_json("not json").is_none());
    }

    /// The link carries the server's host in front of the token and the
    /// words, and only what this page makes reads back.
    #[test]
    fn the_link_carries_the_host_and_reads_back() {
        let token = new_token(&env(0));
        let fragment = link_fragment("tc301a.ipn.dev", &token, Some("amber canyon")).unwrap();
        assert_eq!(fragment, format!("tc301a.ipn.dev/{token}.amber-canyon"));
        let (host, parsed) = parse_link(&fragment).unwrap();
        assert_eq!(host, "tc301a.ipn.dev");
        assert_eq!(parsed.join_secret, token);
        assert_eq!(parsed.code.as_deref(), Some("amber canyon"));
        let bare = link_fragment("127.0.0.1:7782", &token, None).unwrap();
        let (host, parsed) = parse_link(&bare).unwrap();
        assert_eq!((host, parsed.code), ("127.0.0.1:7782", None));
        for refused in [
            "",
            "abc123.amber-canyon",
            "/abc123",
            "host:0/abc123",
            "host:99999/abc123",
            "ho st/abc123",
            "host/",
            "host/!!!",
            "evil.example/path/abc123",
        ] {
            assert!(parse_link(refused).is_none(), "{refused}");
        }
    }

    #[test]
    fn a_server_url_follows_the_page() {
        assert_eq!(
            server_url("tc301a.ipn.dev", true),
            "wss://tc301a.ipn.dev/derp"
        );
        assert_eq!(
            server_url("127.0.0.1:7782", false),
            "ws://127.0.0.1:7782/derp"
        );
        assert!(is_server_host("derp.example.org"));
        assert!(is_server_host("derp.example.org:8443"));
        assert!(!is_server_host("derp.example.org:"));
        assert!(!is_server_host("user@derp.example.org"));
    }

    fn hosts(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| name.to_string()).collect()
    }

    /// Yields long enough for every ready task to run.
    async fn settle() {
        for _ in 0..20 {
            tokio::task::yield_now().await;
        }
    }

    /// The probe opens every listed server, offering `derp`, keeps the
    /// first to open, and closes the rest; the report shows each.
    #[tokio::test]
    async fn the_probe_keeps_the_first_server_to_open_and_closes_the_rest() {
        let opener = counting();
        let map = hosts(&["a", "b", "c:8443"]);
        let report = Rc::new(ConnectionReport::default());
        let probing = choose_server(&map, true, &opener, &PatientClock, Some(&report));
        let scripting = async {
            settle().await;
            let sockets = opener.sockets.borrow().clone();
            sockets[0].script(SocketEvent::Error);
            sockets[0].script(SocketEvent::Closed {
                code: 1006,
                reason: String::new(),
            });
            settle().await;
            sockets[2].script(SocketEvent::Open);
            settle().await;
            sockets[1].script(SocketEvent::Open);
        };
        let (chosen, ()) = join(probing, scripting).await;
        let chosen = chosen.expect("a server opened");
        assert_eq!(
            chosen.host, "c:8443",
            "the first to open, not the first listed"
        );
        assert_eq!(
            *opener.opened.borrow(),
            vec![
                ("wss://a/derp".to_string(), Some("derp".to_string())),
                ("wss://b/derp".to_string(), Some("derp".to_string())),
                ("wss://c:8443/derp".to_string(), Some("derp".to_string())),
            ]
        );
        let sockets = opener.sockets.borrow().clone();
        assert!(sockets[1].send_text("late").is_err(), "the loser is closed");
        assert!(sockets[2].send_text("kept").is_ok(), "the winner is kept");
        let states: Vec<_> = report.snapshot().relays.iter().map(|r| r.state).collect();
        assert_eq!(
            states,
            vec![
                crate::report::RelayState::Refused,
                crate::report::RelayState::Closed,
                crate::report::RelayState::Connected,
            ]
        );
    }

    /// No server opening within the bound, every one closing, an empty map
    /// or none at all: nothing to signal over.
    #[tokio::test]
    async fn a_probe_with_nothing_open_is_unreachable() {
        let opener = counting();
        let map = hosts(&["a"]);
        let bounded = choose_server(&map, true, &opener, &FakeClock::new(), None).await;
        assert!(matches!(bounded, Err(SignalError::Unreachable)));

        let closing = counting();
        let probing = choose_server(&map, true, &closing, &PatientClock, None);
        let scripting = async {
            settle().await;
            closing.sockets.borrow()[0].close();
        };
        let (closed, ()) = join(probing, scripting).await;
        assert!(matches!(closed, Err(SignalError::Unreachable)));

        let empty = choose_server(&Vec::new(), true, &opener, &PatientClock, None).await;
        assert!(matches!(empty, Err(SignalError::Unreachable)));
        let none = choose_server(&NoMap, true, &opener, &PatientClock, None).await;
        assert!(matches!(none, Err(SignalError::Unreachable)));
    }

    /// A map that could not be had.
    struct NoMap;

    impl DerpMap for NoMap {
        async fn hosts(&self) -> Option<Vec<String>> {
            None
        }
    }

    /// A map whose fetch never answers.
    struct SlowMap;

    impl DerpMap for SlowMap {
        async fn hosts(&self) -> Option<Vec<String>> {
            std::future::pending().await
        }
    }

    /// The probe's one bound covers fetching the map: a map host that never
    /// answers ends in no server reachable at 10 s, with nothing opened,
    /// rather than a create press that never comes back.
    #[tokio::test]
    async fn a_map_that_never_arrives_ends_at_the_probes_bound() {
        let opener = counting();
        let clock = Deadlines::ending_at(PROBE_BOUND_MS);
        let probed = tokio::time::timeout(
            SETTLED,
            choose_server(&SlowMap, true, &opener, &clock, None),
        )
        .await
        .expect("the bound covers the map's fetch");
        assert!(matches!(probed, Err(SignalError::Unreachable)));
        assert!(opener.opened.borrow().is_empty());
        assert_eq!(
            *clock.slept.borrow(),
            vec![PROBE_BOUND_MS],
            "one bound for the whole probe"
        );
    }

    /// The fetch and the race share the one 10 s bound: a map that arrives
    /// does not start a second one.
    #[tokio::test]
    async fn the_map_and_the_race_share_one_bound() {
        let opener = counting();
        let clock = Deadlines::ending_at(PROBE_BOUND_MS);
        let probed = tokio::time::timeout(
            SETTLED,
            choose_server(&hosts(&["a", "b"]), true, &opener, &clock, None),
        )
        .await
        .expect("the bound ends the race");
        assert!(matches!(probed, Err(SignalError::Unreachable)));
        assert_eq!(opener.opened.borrow().len(), 2);
        assert_eq!(*clock.slept.borrow(), vec![PROBE_BOUND_MS]);
    }

    /// Every server opened learns this side's address, so a map listing
    /// thousands is not obeyed: the first 16 are opened, in map order.
    #[tokio::test]
    async fn the_probe_opens_at_most_sixteen_servers() {
        let opener = counting();
        let names: Vec<String> = (0..1000).map(|i| format!("h{i}")).collect();
        let probed = choose_server(&names, true, &opener, &FakeClock::new(), None).await;
        assert!(matches!(probed, Err(SignalError::Unreachable)));
        let opened: Vec<String> = opener
            .opened
            .borrow()
            .iter()
            .map(|(url, _)| url.clone())
            .collect();
        assert_eq!(opened.len(), 16);
        let expected: Vec<String> = (0..16).map(|i| format!("wss://h{i}/derp")).collect();
        assert_eq!(opened, expected);
    }

    /// The initiator's room is built on the probe's own socket: no second
    /// socket, and the login goes over the one that opened.
    #[tokio::test]
    async fn the_initiator_logs_in_over_the_probes_socket() {
        let opener = counting();
        let map = hosts(&["e"]);
        let probing = choose_server(&map, false, &opener, &PatientClock, None);
        let scripting = async {
            settle().await;
            opener.sockets.borrow()[0].script(SocketEvent::Open);
        };
        let (chosen, ()) = join(probing, scripting).await;
        let socket = Rc::clone(&opener.sockets.borrow()[0]);
        let (deployment, env0) = (Deployment::default(), env(0));
        let mut body = b"DERP\xf0\x9f\x94\x91".to_vec();
        body.extend_from_slice(&crate::derp::public_of(&[0x5e; 32]));
        socket.script(SocketEvent::Binary(crate::derp::encode(
            crate::derp::frame::SERVER_KEY,
            &body,
        )));
        let initiating = super::initiate(
            "abc123",
            Role::Ceiling,
            chosen.unwrap(),
            &deployment,
            &opener,
            &PatientClock,
            &env0,
            None,
            &|_| {},
        );
        let checking = async {
            settle().await;
            assert_eq!(opener.opened.borrow().len(), 1, "no second socket");
            assert_eq!(
                socket.sent_bytes().first().map(|frame| frame[0]),
                Some(crate::derp::frame::CLIENT_INFO),
                "the login went over the probe's socket"
            );
        };
        assert!(matches!(
            select(std::pin::pin!(initiating), std::pin::pin!(checking)).await,
            Either::Right(_)
        ));
    }

    /// The joiner opens the server its link names, offering `derp`, and
    /// nothing else: no map, no other server.
    #[tokio::test]
    async fn the_joiner_opens_the_host_its_link_names() {
        let opener = counting();
        let (deployment, env0) = (Deployment::default(), env(0));
        let joining = super::join(
            "abc123",
            "derp.example.org:8443",
            true,
            async {},
            &deployment,
            &opener,
            &opener,
            &PatientClock,
            &env0,
            None,
            &|_| {},
        );
        let checking = async {
            settle().await;
            assert_eq!(
                *opener.opened.borrow(),
                vec![(
                    "wss://derp.example.org:8443/derp".to_string(),
                    Some("derp".to_string())
                )]
            );
        };
        assert!(matches!(
            select(std::pin::pin!(joining), std::pin::pin!(checking)).await,
            Either::Right(_)
        ));
    }

    /// Gathering stops at the bound and sends what it has.
    #[tokio::test]
    async fn gathering_stops_at_the_bound() {
        let peer = FakePeer::new();
        peer.script(candidate("early"));
        // No end of candidates: the fake clock's sleep ends at once, after
        // the scripted candidate is read.
        let gathered = gather(&peer, &sounding_web_driver::fakes::FakeClock::new())
            .await
            .unwrap();
        assert_eq!(gathered.len(), 1);
    }

    /// The opener and the peer factory, counting what they were asked to
    /// open.
    struct Counting {
        /// Each socket asked for: its URL and subprotocol.
        opened: RefCell<Vec<(String, Option<String>)>>,
        /// The sockets handed out, for the test to script.
        sockets: RefCell<Vec<Rc<FakeSocket>>>,
        peers: Cell<usize>,
    }

    fn counting() -> Counting {
        Counting {
            opened: RefCell::new(Vec::new()),
            sockets: RefCell::new(Vec::new()),
            peers: Cell::new(0),
        }
    }

    impl SocketOpener for Counting {
        type Socket = Rc<FakeSocket>;
        fn open(&self, url: &str, protocol: Option<&str>) -> Result<Rc<FakeSocket>, DriverError> {
            self.opened
                .borrow_mut()
                .push((url.to_string(), protocol.map(str::to_string)));
            let socket = Rc::new(FakeSocket::new());
            self.sockets.borrow_mut().push(Rc::clone(&socket));
            Ok(socket)
        }
    }

    impl PeerFactory for Counting {
        type Link = FakePeer;
        async fn open(
            &self,
            _ice: &IceServers,
            _force_turn: bool,
        ) -> Result<FakePeer, DriverError> {
            self.peers.set(self.peers.get() + 1);
            Ok(FakePeer::new())
        }
    }

    /// The rule (`docs/free-tier.md`, "What each party learns"): the joiner's
    /// page opens no socket and no peer connection until the joiner consents,
    /// and no peer connection until an offer arrives.
    #[tokio::test]
    async fn nothing_is_opened_before_the_joiner_consents() {
        let env0 = env(0);
        let counting = counting();
        let deployment = Deployment::default();
        let (consent_tx, consent_rx) = tokio::sync::oneshot::channel::<()>();
        let consent = async {
            consent_rx.await.ok();
        };
        let joining = super::join(
            "abc123",
            "a",
            true,
            consent,
            &deployment,
            &counting,
            &counting,
            &PatientClock,
            &env0,
            None,
            &|_| {},
        );
        let checking = async {
            for _ in 0..20 {
                tokio::task::yield_now().await;
            }
            assert!(
                counting.opened.borrow().is_empty(),
                "no server before consent"
            );
            assert_eq!(counting.peers.get(), 0, "no peer connection before consent");
            consent_tx.send(()).unwrap();
            for _ in 0..20 {
                tokio::task::yield_now().await;
            }
            assert_eq!(
                counting.opened.borrow().len(),
                1,
                "the server opens on consent"
            );
            assert_eq!(
                counting.peers.get(),
                0,
                "no peer connection before an offer"
            );
        };
        let joining = std::pin::pin!(joining);
        let checking = std::pin::pin!(checking);
        assert!(
            matches!(select(joining, checking).await, Either::Right(_)),
            "the joiner waits for an offer that never comes"
        );
    }
}
