#![recursion_limit = "256"]
//! The browser session layer: everything between "the human has a token and a
//! code" and "the result bit is acked", in Rust, with no UI. Its rules are
//! built test-first over the driver's frozen seams (`sounding-web-driver`) and
//! the engine's wasm-clean core (`sounding-core`'s handshake, engine and
//! `Transport`).
//!
//! What lives here: the relay channel layer — the per-peer frame [`router`],
//! the relay [`channel`] over the driver's socket seam, the pure
//! attempt/presence [`bookkeeping`], and the [`reconnect`] supervisor with the
//! shell's backoff schedule — and the frame-pipe layer: the relay
//! [`transport`], the one `Transport` every attempt runs on. The crate root
//! keeps the wiring proofs: the hello frame and the native tests that
//! exercise every dependency edge over the driver's fakes.
//!
//! The parts of the run that do not depend on the relay (the client-side
//! lockout and its store, the transcript recorder, the trace bus, the error
//! type) are `sounding-web-run`'s; this crate drives them over relayd's
//! channel.

pub mod attempt;
pub mod bookkeeping;
pub mod channel;
pub mod interactive;
pub mod reconnect;
pub mod router;
pub mod screen;
pub mod session;
pub mod trace;
pub mod transport;

use sounding_protocol::ClientMsg;

/// The relay channel's first frame: `Hello`, serialized
/// the way the wire wants it. It must be the first message on the socket,
/// sent the moment the socket opens — never before, because a browser
/// socket is constructed *connecting* (the driver's `SocketEvent::Open`
/// says when).
pub fn hello_json(token: &str) -> String {
    serde_json::to_string(&ClientMsg::Hello {
        token: token.to_string(),
    })
    .expect("a hello is one string field; serializing it cannot fail")
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::collections::VecDeque;

    use sounding_core::Transport;
    use sounding_protocol::Party;
    use sounding_web_driver::clock::Clock;
    use sounding_web_driver::fakes::{FakeClock, FakeSocket};
    use sounding_web_driver::socket::{SocketEvent, WsSocket};

    use super::*;

    /// The wiring proof, in the driver's style: the driver's socket seam and
    /// fake are usable from here, and the hello that rides them is the wire's
    /// exact JSON — the frame `relayd` parses.
    #[tokio::test]
    async fn the_hello_rides_the_drivers_socket_seam() {
        let socket = FakeSocket::new();
        socket.script(SocketEvent::Open);
        assert_eq!(socket.next_event().await, SocketEvent::Open);

        socket
            .send_text(&hello_json("creator-key-1"))
            .expect("an open fake accepts a frame");
        assert_eq!(
            socket.sent(),
            vec![r#"{"type":"hello","token":"creator-key-1"}"#.to_string()]
        );
    }

    /// The clock seam reaches this crate: the fake that will script every
    /// reconnect backoff and lobby deadline advances itself when slept on.
    #[tokio::test]
    async fn the_drivers_clock_seam_is_usable_here() {
        let clock = FakeClock::new();
        clock.sleep_ms(125.0).await;
        assert_eq!(clock.now_ms(), 125.0);
    }

    /// A loopback frame pipe: proof this crate can *satisfy* the engine's
    /// `Transport` bound natively, not merely name it — the driver's
    /// WebClock/Clone lesson was that `cargo check` proves a generic
    /// compiles, not that impls meet its bounds.
    struct Loopback(RefCell<VecDeque<Vec<u8>>>);

    impl Transport for Loopback {
        type Error = std::convert::Infallible;

        async fn send(&self, _to: Party, frame: Vec<u8>) -> Result<(), Self::Error> {
            self.0.borrow_mut().push_back(frame);
            Ok(())
        }

        async fn recv(&self, _from: Party) -> Result<Vec<u8>, Self::Error> {
            Ok(self
                .0
                .borrow_mut()
                .pop_front()
                .expect("the test queued a frame first"))
        }
    }

    #[tokio::test]
    async fn the_engines_transport_bound_is_satisfiable_here() {
        let pipe = Loopback(RefCell::new(VecDeque::new()));
        pipe.send(Party::Respondent, vec![7, 7])
            .await
            .expect("a loopback send cannot fail");
        assert_eq!(
            pipe.recv(Party::Respondent)
                .await
                .expect("a queued loopback recv cannot fail"),
            vec![7, 7]
        );
    }
}
