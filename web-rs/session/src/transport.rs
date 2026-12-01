//! The relay `Transport`: engine frames over the relay channel — the pipe every
//! attempt runs on, which the driver deliberately leaves out. The native
//! `WsTransport`'s twin, over `RelayChannel` instead of a socket lock: sends
//! are written straight through with no batching, so the evaluator's final
//! frame leaves before `mpc()` returns, and receives ride the per-peer
//! router's rules verbatim.
//!
//! Frames arrive only while the channel's pump runs: the orchestrator
//! keeps calling `next_control` while the engine pulls (the channel's
//! module doc) — [`recv`](sounding_core::Transport::recv) itself parks on
//! the router and never touches the socket.

use std::rc::Rc;

use sounding_core::Transport;
use sounding_protocol::Party;
use sounding_web_driver::socket::WsSocket;

use crate::channel::RelayChannel;
use sounding_web_run::ChannelError;

/// [`Transport`] over the Sounding's relay channel — the pipe every
/// attempt's frames ride.
///
/// `Rc` because the channel outlives any one attempt's transport (the
/// attempt discard: the retry rides the same socket) and the pump holds it
/// too — the browser is one thread, so shared ownership here needs no lock.
pub struct RelayTransport<S: WsSocket> {
    channel: Rc<RelayChannel<S>>,
}

impl<S: WsSocket> RelayTransport<S> {
    pub fn new(channel: Rc<RelayChannel<S>>) -> RelayTransport<S> {
        RelayTransport { channel }
    }
}

impl<S: WsSocket> Transport for RelayTransport<S> {
    type Error = ChannelError;

    async fn send(&self, _to: Party, frame: Vec<u8>) -> Result<(), ChannelError> {
        // Straight through: the channel assigns this connection's next
        // outgoing seq and the socket takes the bytes now.
        self.channel.send_frame(frame)
    }

    async fn recv(&self, from: Party) -> Result<Vec<u8>, ChannelError> {
        self.channel.recv_frame(from).await
    }
}

#[cfg(test)]
mod tests {
    use futures_util::future::join;
    use sounding_protocol::{Envelope, Opaque, ServerMsg, SoundingState};
    use sounding_web_driver::fakes::FakeSocket;
    use sounding_web_driver::socket::SocketEvent;

    use super::*;

    async fn welcomed(socket: &Rc<FakeSocket>) -> Rc<RelayChannel<Rc<FakeSocket>>> {
        socket.script(SocketEvent::Open);
        let channel = RelayChannel::bind(Rc::clone(socket), "token-1")
            .await
            .expect("an opened socket binds");
        socket.script(SocketEvent::Text(
            serde_json::to_string(&ServerMsg::Welcome {
                party: Party::Initiator,
                state: SoundingState::Running,
                peer_present: true,
                role: sounding_protocol::Role::Ceiling,
                attempt: 1,
                expires_in_seconds: 300,
            })
            .unwrap(),
        ));
        channel.next_control().await.expect("the welcome");
        Rc::new(channel)
    }

    /// Through the engine's own trait, sends leave immediately as
    /// envelopes from this party, numbered per connection from 0.
    #[tokio::test]
    async fn sends_leave_immediately_as_numbered_envelopes() {
        let socket = Rc::new(FakeSocket::new());
        let transport = RelayTransport::new(welcomed(&socket).await);

        transport
            .send(Party::Respondent, vec![1])
            .await
            .expect("frame 0 sends");
        transport
            .send(Party::Respondent, vec![2])
            .await
            .expect("frame 1 sends");

        let sent = socket.sent_bytes();
        assert_eq!(sent.len(), 2, "no batching: both frames on the wire");
        let first = Envelope::decode(&sent[0]).expect("frame 0 decodes");
        let second = Envelope::decode(&sent[1]).expect("frame 1 decodes");
        assert_eq!((first.seq, first.from), (0, Party::Initiator));
        assert_eq!(second.seq, 1);
        assert_eq!(second.payload.0, vec![2]);
    }

    /// The recv side rides the router while the pump runs — the engine
    /// pulls, the orchestrator pumps, one socket reader (the channel's
    /// contract).
    #[tokio::test]
    async fn recv_pulls_frames_the_pump_routes() {
        let socket = Rc::new(FakeSocket::new());
        let channel = welcomed(&socket).await;
        let transport = RelayTransport::new(Rc::clone(&channel));

        socket.script(SocketEvent::Binary(
            Envelope {
                seq: 0,
                from: Party::Respondent,
                payload: Opaque(vec![7]),
            }
            .encode(),
        ));
        socket.script(SocketEvent::Text(
            serde_json::to_string(&ServerMsg::PeerLeft).unwrap(),
        ));

        let (frame, control) =
            join(transport.recv(Party::Respondent), channel.next_control()).await;
        assert_eq!(frame, Ok(vec![7]));
        assert!(matches!(control, Ok(ServerMsg::PeerLeft)));
    }

    /// Through the engine's surface, a channel that ends rejects the
    /// parked recv, so the engine unwinds instead of hanging.
    #[tokio::test]
    async fn a_dead_channel_unwinds_the_recv() {
        let socket = Rc::new(FakeSocket::new());
        let channel = welcomed(&socket).await;
        let transport = RelayTransport::new(Rc::clone(&channel));

        socket.script(SocketEvent::Closed {
            code: 1006,
            reason: "gone".into(),
        });
        let (frame, control) =
            join(transport.recv(Party::Respondent), channel.next_control()).await;
        assert!(frame.unwrap_err().0.contains("closed"));
        assert!(control.unwrap_err().0.contains("closed"));
    }
}
