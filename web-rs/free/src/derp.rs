//! Signaling over one DERP server (`docs/free-tier.md`, "Signaling: DERP"): the
//! [`Signaler`] room, carried by Tailscale's relay protocol. Only the framing
//! and the login are spoken; nothing of WireGuard.
//!
//! DERP routes by curve25519 key, not by topic, and keeps nothing: a
//! packet to a key that is not connected is dropped. So the initiator's
//! key is derived from the link's token ([`crate::pairing::Derived`]), the
//! joiner sends there, and the joiner speaks first, as pairing already
//! has it (a hello repeated until an offer arrives). The joiner's key is a
//! throwaway: the initiator learns it as the source of the first packet
//! and replies there, and hears no one else afterwards. A derived joiner
//! key would let a forwarded link put two connections on one key, which a
//! DERP server may answer by disabling both.
//!
//! What the server sees: both addresses, both keys, the sizes and times
//! of the packets, and this client's app name. The packets are sealed by
//! pairing under the token; DERP's own box covers only the login.
//!
//! The server's frames arrive as a byte stream inside binary WebSocket
//! messages, not one frame per message, so they are reassembled here.
//! This side sends one frame per message, which the server reads the same
//! way.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use crypto_box::aead::Aead;
use crypto_box::{PublicKey, SalsaBox, SecretKey};
use sounding_web_driver::socket::{SocketEvent, WsSocket};

use crate::report::ConnectionReport;
use crate::signal::{SignalEnv, SignalError, Signaler};

/// The WebSocket subprotocol a DERP server answers on.
pub const SUBPROTOCOL: &str = "derp";

/// The name this client gives the server (`ClientInfo.AppName`), so an
/// operator can see us and refuse us by name.
pub const APP_NAME: &str = "sounding-free";

/// The protocol version that puts the source key on received packets.
const PROTOCOL_VERSION: u32 = 2;

/// The first bytes of the server's key frame.
const MAGIC: &[u8; 8] = b"DERP\xf0\x9f\x94\x91";

const KEY_LEN: usize = 32;
const NONCE_LEN: usize = 24;
const HEADER_LEN: usize = 5;

/// The largest packet DERP carries, plus room for a key in front: no
/// frame a server sends this client is longer. A longer length is a
/// broken or hostile stream, refused before anything is buffered for it.
pub const MAX_FRAME_BODY: usize = 64 * 1024 + 2 * KEY_LEN;

/// The frame types this client speaks or reads (`derp/derp.go`).
pub mod frame {
    pub const SERVER_KEY: u8 = 0x01;
    pub const CLIENT_INFO: u8 = 0x02;
    pub const SERVER_INFO: u8 = 0x03;
    pub const SEND_PACKET: u8 = 0x04;
    pub const RECV_PACKET: u8 = 0x05;
    pub const KEEP_ALIVE: u8 = 0x06;
    pub const PEER_GONE: u8 = 0x08;
    pub const PING: u8 = 0x12;
    pub const PONG: u8 = 0x13;
    pub const HEALTH: u8 = 0x14;
}

/// One frame: its type byte and a big-endian length, then the body.
pub fn encode(kind: u8, body: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(HEADER_LEN + body.len());
    out.push(kind);
    out.extend_from_slice(&(body.len() as u32).to_be_bytes());
    out.extend_from_slice(body);
    out
}

/// A frame longer than [`MAX_FRAME_BODY`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Oversized(pub usize);

/// Reassembles frames from a byte stream that arrives in arbitrary pieces.
#[derive(Default)]
pub struct Frames {
    buffer: Vec<u8>,
}

impl Frames {
    pub fn push(&mut self, bytes: &[u8]) {
        self.buffer.extend_from_slice(bytes);
    }

    /// The next whole frame, `None` until one has arrived.
    pub fn next_frame(&mut self) -> Result<Option<(u8, Vec<u8>)>, Oversized> {
        if self.buffer.len() < HEADER_LEN {
            return Ok(None);
        }
        let length = u32::from_be_bytes(
            self.buffer[1..HEADER_LEN]
                .try_into()
                .expect("four header bytes"),
        ) as usize;
        if length > MAX_FRAME_BODY {
            return Err(Oversized(length));
        }
        if self.buffer.len() < HEADER_LEN + length {
            return Ok(None);
        }
        let kind = self.buffer[0];
        let body = self.buffer[HEADER_LEN..HEADER_LEN + length].to_vec();
        self.buffer.drain(..HEADER_LEN + length);
        Ok(Some((kind, body)))
    }
}

/// The public half of a DERP key.
pub fn public_of(secret: &[u8; KEY_LEN]) -> [u8; KEY_LEN] {
    SecretKey::from_bytes(*secret).public_key().to_bytes()
}

/// The login frame's body: this client's key, then a NaCl box of its
/// ClientInfo, sealed from this key to the server's under `nonce`, laid
/// out as Go's `NodePrivate.SealTo` does (nonce, tag, ciphertext).
fn client_info(secret: &SecretKey, server: &[u8; KEY_LEN], nonce: [u8; NONCE_LEN]) -> Vec<u8> {
    let info = serde_json::json!({
        "version": PROTOCOL_VERSION,
        "CanAckPings": true,
        "AppName": APP_NAME,
    });
    let sealed = SalsaBox::new(&PublicKey::from_bytes(*server), secret)
        .encrypt(&nonce.into(), info.to_string().as_bytes())
        .expect("a NaCl box seals any message this size");
    let mut body = secret.public_key().to_bytes().to_vec();
    body.extend_from_slice(&nonce);
    body.extend_from_slice(&sealed);
    body
}

/// The room: one socket to one DERP server.
pub struct DerpRoom<S: WsSocket, E: SignalEnv> {
    socket: S,
    env: E,
    secret: SecretKey,
    /// Where publishes go: the initiator's derived key for the joiner from
    /// the start; for the initiator, the first source it hears whose packet
    /// passes `admit`.
    peer: Cell<Option<[u8; KEY_LEN]>>,
    frames: RefCell<Frames>,
    /// The login has been sent; packets may follow it.
    logged_in: Cell<bool>,
    closed: Cell<bool>,
    /// Publishes not yet sent: before the login, or (the initiator) before
    /// anyone has been heard.
    held: RefCell<Vec<Vec<u8>>>,
    /// The connection report and this server's row in it, if the page
    /// keeps one.
    report: Option<(Rc<ConnectionReport>, usize)>,
    /// What a packet must pass to pin its source as the initiator's peer.
    /// `None` pins the first speaker.
    admit: Option<Admit>,
}

/// A check on a packet's contents, before its source may become the peer.
pub type Admit = Box<dyn Fn(&[u8]) -> bool>;

impl<S: WsSocket, E: SignalEnv> DerpRoom<S, E> {
    /// The initiator's room: logged in under the key derived from the
    /// token, replying to whoever speaks first.
    pub fn initiating(socket: S, secret: [u8; KEY_LEN], env: E) -> DerpRoom<S, E> {
        Self::new(socket, SecretKey::from_bytes(secret), None, env)
    }

    /// The joiner's room: logged in under a throwaway key, speaking to the
    /// initiator's derived key and hearing no one else.
    pub fn joining(socket: S, initiator: [u8; KEY_LEN], env: E) -> DerpRoom<S, E> {
        let mut secret = [0u8; KEY_LEN];
        env.fill(&mut secret);
        Self::new(socket, SecretKey::from_bytes(secret), Some(initiator), env)
    }

    fn new(socket: S, secret: SecretKey, peer: Option<[u8; KEY_LEN]>, env: E) -> DerpRoom<S, E> {
        DerpRoom {
            socket,
            env,
            secret,
            peer: Cell::new(peer),
            frames: RefCell::new(Frames::default()),
            logged_in: Cell::new(false),
            closed: Cell::new(false),
            held: RefCell::new(Vec::new()),
            report: None,
            admit: None,
        }
    }

    /// The room, pinning as its peer only a source whose packet passes
    /// `admit`; any other packet before that is dropped. Only meaningful
    /// for the initiator, whose peer is not known up front.
    pub fn admitting(mut self, admit: Admit) -> DerpRoom<S, E> {
        self.admit = Some(admit);
        self
    }

    /// The room, telling `report` when its socket opens and closes, as row
    /// `index`.
    pub fn reporting(mut self, report: Rc<ConnectionReport>, index: usize) -> DerpRoom<S, E> {
        self.report = Some((report, index));
        self
    }

    /// This side's public key.
    pub fn public_key(&self) -> [u8; KEY_LEN] {
        self.secret.public_key().to_bytes()
    }

    fn send(&self, kind: u8, body: &[u8]) {
        // A refusal is the socket going away; its close says so.
        let _ = self.socket.send_bytes(&encode(kind, body));
    }

    fn send_packet(&self, to: &[u8; KEY_LEN], message: &[u8]) {
        let mut body = to.to_vec();
        body.extend_from_slice(message);
        self.send(frame::SEND_PACKET, &body);
    }

    /// Sends everything held, once there is somewhere to send it.
    fn flush(&self) {
        let (true, Some(peer)) = (self.logged_in.get(), self.peer.get()) else {
            return;
        };
        for message in self.held.borrow_mut().drain(..) {
            self.send_packet(&peer, &message);
        }
    }

    fn fail(&self) {
        self.closed.set(true);
        self.socket.close();
    }

    /// One frame from the server: a message for the room, or nothing.
    fn hear(&self, kind: u8, body: Vec<u8>) -> Option<Vec<u8>> {
        match kind {
            frame::SERVER_KEY if !self.logged_in.get() => {
                let server: Option<[u8; KEY_LEN]> = body
                    .strip_prefix(MAGIC)
                    .and_then(|rest| rest.get(..KEY_LEN))
                    .and_then(|key| key.try_into().ok());
                let Some(server) = server else {
                    self.fail();
                    return None;
                };
                let mut nonce = [0u8; NONCE_LEN];
                self.env.fill(&mut nonce);
                self.send(
                    frame::CLIENT_INFO,
                    &client_info(&self.secret, &server, nonce),
                );
                self.logged_in.set(true);
                self.flush();
                None
            }
            frame::RECV_PACKET => {
                let source: [u8; KEY_LEN] = body.get(..KEY_LEN)?.try_into().ok()?;
                match self.peer.get() {
                    Some(peer) if peer != source => return None,
                    Some(_) => {}
                    None => {
                        if let Some(admit) = &self.admit
                            && !admit(&body[KEY_LEN..])
                        {
                            return None;
                        }
                        self.peer.set(Some(source));
                        self.flush();
                    }
                }
                Some(body[KEY_LEN..].to_vec())
            }
            frame::PING => {
                self.send(frame::PONG, &body);
                None
            }
            // The server's info, keepalives, a peer leaving or not being
            // here yet (the joiner's hellos before the initiator logs in),
            // health notes: nothing for the room. Unknown types likewise.
            _ => None,
        }
    }
}

impl<S: WsSocket, E: SignalEnv> Signaler for DerpRoom<S, E> {
    fn publish(&self, message: Vec<u8>) {
        match (self.logged_in.get(), self.peer.get()) {
            (true, Some(peer)) => self.send_packet(&peer, &message),
            _ => self.held.borrow_mut().push(message),
        }
    }

    async fn next(&self) -> Result<Vec<u8>, SignalError> {
        loop {
            loop {
                let next = self.frames.borrow_mut().next_frame();
                match next {
                    Ok(Some((kind, body))) => {
                        if let Some(message) = self.hear(kind, body) {
                            return Ok(message);
                        }
                    }
                    Ok(None) => break,
                    Err(Oversized(_)) => {
                        self.fail();
                        break;
                    }
                }
            }
            if self.closed.get() {
                return Err(SignalError::Unreachable);
            }
            match self.socket.next_event().await {
                SocketEvent::Binary(bytes) => self.frames.borrow_mut().push(&bytes),
                SocketEvent::Closed { .. } => {
                    self.closed.set(true);
                    if let Some((report, index)) = &self.report {
                        report.relay_gone(*index);
                    }
                }
                // The server speaks first, so an open is news only for the
                // report.
                SocketEvent::Open => {
                    if let Some((report, index)) = &self.report {
                        report.relay_opened(*index);
                    }
                }
                // An error's close follows. Nothing in DERP is text.
                SocketEvent::Error | SocketEvent::Text(_) => {}
            }
        }
    }

    fn close(&self) {
        self.closed.set(true);
        self.socket.close();
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use futures_util::FutureExt;
    use sounding_web_driver::fakes::FakeSocket;

    use super::*;

    /// A counter for randomness: deterministic keys and nonces.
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

    const SERVER_SECRET: [u8; KEY_LEN] = [0x5e; KEY_LEN];
    const INITIATOR_SECRET: [u8; KEY_LEN] = [0x17; KEY_LEN];

    fn server_key_frame() -> Vec<u8> {
        let mut body = MAGIC.to_vec();
        body.extend_from_slice(&public_of(&SERVER_SECRET));
        encode(frame::SERVER_KEY, &body)
    }

    fn recv_packet(from: &[u8; KEY_LEN], message: &[u8]) -> Vec<u8> {
        let mut body = from.to_vec();
        body.extend_from_slice(message);
        encode(frame::RECV_PACKET, &body)
    }

    /// Every frame the room sent, parsed back.
    fn sent_frames(socket: &FakeSocket) -> Vec<(u8, Vec<u8>)> {
        let mut frames = Frames::default();
        let mut out = Vec::new();
        for message in socket.sent_bytes() {
            frames.push(&message);
            while let Some(frame) = frames.next_frame().unwrap() {
                out.push(frame);
            }
        }
        out
    }

    /// The packets the room sent: destination and message.
    fn sent_packets(socket: &FakeSocket) -> Vec<([u8; KEY_LEN], Vec<u8>)> {
        sent_frames(socket)
            .into_iter()
            .filter(|(kind, _)| *kind == frame::SEND_PACKET)
            .map(|(_, body)| {
                (
                    body[..KEY_LEN].try_into().unwrap(),
                    body[KEY_LEN..].to_vec(),
                )
            })
            .collect()
    }

    /// Lets the room read everything scripted so far.
    async fn settle(room: &DerpRoom<Rc<FakeSocket>, TestEnv>) {
        let _ =
            futures_util::future::select(Box::pin(room.next()), Box::pin(tokio::task::yield_now()))
                .await;
    }

    #[test]
    fn frames_reassemble_across_and_within_messages() {
        let one = encode(frame::RECV_PACKET, b"first");
        let two = encode(frame::PING, b"12345678");
        let mut frames = Frames::default();
        frames.push(&one[..3]);
        assert_eq!(frames.next_frame(), Ok(None), "half a header");
        frames.push(&one[3..7]);
        assert_eq!(frames.next_frame(), Ok(None), "half a body");
        let mut rest = one[7..].to_vec();
        rest.extend_from_slice(&two);
        frames.push(&rest);
        assert_eq!(
            frames.next_frame(),
            Ok(Some((frame::RECV_PACKET, b"first".to_vec())))
        );
        assert_eq!(
            frames.next_frame(),
            Ok(Some((frame::PING, b"12345678".to_vec())))
        );
        assert_eq!(frames.next_frame(), Ok(None));
    }

    #[test]
    fn an_oversized_length_is_refused_before_its_body_arrives() {
        let mut frames = Frames::default();
        let mut header = vec![frame::RECV_PACKET];
        header.extend_from_slice(&((MAX_FRAME_BODY + 1) as u32).to_be_bytes());
        frames.push(&header);
        assert_eq!(frames.next_frame(), Err(Oversized(MAX_FRAME_BODY + 1)));

        let mut frames = Frames::default();
        let mut header = vec![frame::RECV_PACKET];
        header.extend_from_slice(&(MAX_FRAME_BODY as u32).to_be_bytes());
        frames.push(&header);
        assert_eq!(frames.next_frame(), Ok(None), "the limit itself is allowed");
    }

    /// The login a server can open: this client's key, a nonce, and a box
    /// from that key to the server's carrying version 2 and the app name.
    #[tokio::test]
    async fn the_login_opens_under_the_servers_key() {
        let socket = Rc::new(FakeSocket::new());
        let room = DerpRoom::initiating(socket.clone(), INITIATOR_SECRET, env(0));
        socket.script(SocketEvent::Open);
        socket.script(SocketEvent::Binary(server_key_frame()));
        settle(&room).await;

        let frames = sent_frames(&socket);
        assert_eq!(frames.len(), 1, "{frames:?}");
        let (kind, body) = &frames[0];
        assert_eq!(*kind, frame::CLIENT_INFO);
        let client: [u8; KEY_LEN] = body[..KEY_LEN].try_into().unwrap();
        assert_eq!(client, public_of(&INITIATOR_SECRET));
        let nonce: [u8; NONCE_LEN] = body[KEY_LEN..KEY_LEN + NONCE_LEN].try_into().unwrap();
        let opened = SalsaBox::new(
            &PublicKey::from_bytes(client),
            &SecretKey::from_bytes(SERVER_SECRET),
        )
        .decrypt(&nonce.into(), &body[KEY_LEN + NONCE_LEN..])
        .expect("the server opens it");
        let info: serde_json::Value = serde_json::from_slice(&opened).unwrap();
        assert_eq!(info["version"], 2);
        assert_eq!(info["AppName"], APP_NAME);
        assert_eq!(info["CanAckPings"], true);
    }

    /// A server key frame without the magic is not a DERP server.
    #[tokio::test]
    async fn a_server_key_without_the_magic_ends_the_room() {
        let socket = Rc::new(FakeSocket::new());
        let room = DerpRoom::initiating(socket.clone(), INITIATOR_SECRET, env(0));
        let mut body = b"NOTDERP!".to_vec();
        body.extend_from_slice(&[1; KEY_LEN]);
        socket.script(SocketEvent::Binary(encode(frame::SERVER_KEY, &body)));
        // A close behind it, so a room that wrongly logged in still ends.
        socket.script(SocketEvent::Closed {
            code: 1000,
            reason: String::new(),
        });
        assert_eq!(room.next().await, Err(SignalError::Unreachable));
        assert!(sent_frames(&socket).is_empty(), "no login sent");
    }

    /// The joiner holds what it publishes until it has logged in, then
    /// sends it to the initiator's key; it hears only that key.
    #[tokio::test]
    async fn the_joiner_speaks_to_the_initiators_key_and_hears_only_it() {
        let socket = Rc::new(FakeSocket::new());
        let initiator = public_of(&INITIATOR_SECRET);
        let room = DerpRoom::joining(socket.clone(), initiator, env(0));
        room.publish(b"hello".to_vec());
        assert!(sent_frames(&socket).is_empty(), "nothing before the login");
        socket.script(SocketEvent::Open);
        socket.script(SocketEvent::Binary(server_key_frame()));
        socket.script(SocketEvent::Binary(recv_packet(
            &[0x99; KEY_LEN],
            b"a stranger",
        )));
        socket.script(SocketEvent::Binary(recv_packet(&initiator, b"the offer")));
        assert_eq!(room.next().await.unwrap(), b"the offer");
        room.publish(b"the answer".to_vec());

        assert_eq!(
            sent_packets(&socket),
            vec![
                (initiator, b"hello".to_vec()),
                (initiator, b"the answer".to_vec())
            ]
        );
        assert_ne!(room.public_key(), initiator, "the joiner's key is its own");
    }

    /// The initiator replies to whoever spoke first, and hears no one else
    /// afterwards.
    #[tokio::test]
    async fn the_initiator_replies_to_the_first_speaker_only() {
        let socket = Rc::new(FakeSocket::new());
        let room = DerpRoom::initiating(socket.clone(), INITIATOR_SECRET, env(0));
        let (joiner, second) = ([0x21; KEY_LEN], [0x22; KEY_LEN]);
        socket.script(SocketEvent::Open);
        socket.script(SocketEvent::Binary(server_key_frame()));
        socket.script(SocketEvent::Binary(recv_packet(&joiner, b"hello")));
        assert_eq!(room.next().await.unwrap(), b"hello");
        room.publish(b"the offer".to_vec());
        socket.script(SocketEvent::Binary(recv_packet(&second, b"another hello")));
        socket.script(SocketEvent::Binary(recv_packet(&joiner, b"the answer")));
        assert_eq!(room.next().await.unwrap(), b"the answer");

        assert_eq!(sent_packets(&socket), vec![(joiner, b"the offer".to_vec())]);
    }

    /// Speaking first is not enough to take the initiator's room: a packet
    /// pins its source only if it passes the room's check (in the page, that
    /// it opens under the link's key). Anyone who knows the initiator's
    /// derived key, the DERP operator or a link holder, could otherwise send
    /// one junk packet and shut the real joiner out for good.
    #[tokio::test]
    async fn only_a_packet_that_passes_the_check_pins_the_initiators_peer() {
        let socket = Rc::new(FakeSocket::new());
        let room = DerpRoom::initiating(socket.clone(), INITIATOR_SECRET, env(0))
            .admitting(Box::new(|message| message.starts_with(b"sealed")));
        let (stranger, joiner) = ([0x23; KEY_LEN], [0x21; KEY_LEN]);
        socket.script(SocketEvent::Open);
        socket.script(SocketEvent::Binary(server_key_frame()));
        socket.script(SocketEvent::Binary(recv_packet(&stranger, b"junk")));
        socket.script(SocketEvent::Binary(recv_packet(&joiner, b"sealed hello")));
        assert_eq!(room.next().await.unwrap(), b"sealed hello");
        room.publish(b"the offer".to_vec());

        assert_eq!(sent_packets(&socket), vec![(joiner, b"the offer".to_vec())]);
    }

    /// Messages are bytes both ways, carried as they are: nothing in them
    /// has to be text.
    #[tokio::test]
    async fn messages_are_raw_bytes_both_ways() {
        let socket = Rc::new(FakeSocket::new());
        let initiator = public_of(&INITIATOR_SECRET);
        let room = DerpRoom::joining(socket.clone(), initiator, env(0));
        let sealed = vec![0x00, 0xff, 0xfe, 0x80, b'{'];
        room.publish(sealed.clone());
        socket.script(SocketEvent::Open);
        socket.script(SocketEvent::Binary(server_key_frame()));
        socket.script(SocketEvent::Binary(recv_packet(&initiator, &[0xc3, 0x28])));
        assert_eq!(room.next().await.unwrap(), vec![0xc3, 0x28]);
        assert_eq!(sent_packets(&socket), vec![(initiator, sealed)]);
    }

    /// A server's ping is answered with its payload; keepalives, peer-gone
    /// notes, server info and health notes carry nothing for the room.
    #[tokio::test]
    async fn pings_are_answered_and_housekeeping_is_ignored() {
        let socket = Rc::new(FakeSocket::new());
        let room = DerpRoom::joining(socket.clone(), [0x31; KEY_LEN], env(0));
        socket.script(SocketEvent::Binary(server_key_frame()));
        let mut gone = vec![0x31; KEY_LEN];
        gone.push(1);
        // All housekeeping, then the packet, in one message.
        let mut stream = Vec::new();
        stream.extend(encode(frame::SERVER_INFO, b"boxed"));
        stream.extend(encode(frame::PING, b"pingpong"));
        stream.extend(encode(frame::KEEP_ALIVE, &[]));
        stream.extend(encode(frame::PEER_GONE, &gone));
        stream.extend(encode(frame::HEALTH, b"degraded"));
        stream.extend(encode(0x7f, b"a type from the future"));
        stream.extend(recv_packet(&[0x31; KEY_LEN], b"the offer"));
        socket.script(SocketEvent::Binary(stream));
        assert_eq!(room.next().await.unwrap(), b"the offer");

        let pongs: Vec<_> = sent_frames(&socket)
            .into_iter()
            .filter(|(kind, _)| *kind == frame::PONG)
            .collect();
        assert_eq!(pongs, vec![(frame::PONG, b"pingpong".to_vec())]);
    }

    /// An oversized frame from the server ends the room and closes the
    /// socket; so does the socket closing.
    #[tokio::test]
    async fn a_broken_stream_or_a_closed_socket_is_unreachable() {
        let socket = Rc::new(FakeSocket::new());
        let room = DerpRoom::joining(socket.clone(), [0x31; KEY_LEN], env(0));
        let mut header = vec![frame::RECV_PACKET];
        header.extend_from_slice(&u32::MAX.to_be_bytes());
        socket.script(SocketEvent::Binary(header));
        // The server's close behind it, so a room that kept waiting for
        // the body still ends; only the room's own close is asserted.
        socket.script(SocketEvent::Closed {
            code: 1006,
            reason: String::new(),
        });
        assert_eq!(room.next().await, Err(SignalError::Unreachable));
        let left: Vec<SocketEvent> =
            std::iter::from_fn(|| socket.next_event().now_or_never()).collect();
        assert!(
            left.contains(&SocketEvent::Closed {
                code: 1000,
                reason: "closed by this side".into()
            }),
            "the room closed the socket itself: {left:?}"
        );

        let socket = Rc::new(FakeSocket::new());
        let room = DerpRoom::joining(socket.clone(), [0x31; KEY_LEN], env(0));
        socket.script(SocketEvent::Open);
        socket.script(SocketEvent::Error);
        socket.script(SocketEvent::Closed {
            code: 1006,
            reason: String::new(),
        });
        assert_eq!(room.next().await, Err(SignalError::Unreachable));
    }
}
