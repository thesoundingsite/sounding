//! The WebSocket seam: what the browser `WebSocket` offers the
//! driver, and nothing more.
//!
//! The trait carries frames; it carries no policy. Hello-first, the Welcome,
//! the per-peer frame router and peer presence are the relay *channel*'s
//! job (`RelayChannel`, in the session crate), written against this seam
//! so a fake can script every delivery-order race natively.

/// What one socket said, in the order it said it. The browser API is
/// push-shaped (callbacks); this seam is pull-shaped, because the driver is
/// one task reading one event at a time — the wasm impl's callbacks do
/// nothing but queue these (the Closure convention, crate docs).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SocketEvent {
    /// The connection is up. A browser socket is constructed *connecting*,
    /// and the channel's hello may not be sent before this arrives — the
    /// native `connect_async` resolves already-open, so this event is the
    /// browser-only phase the fake must be able to script.
    Open,
    /// One text frame: the relay channel's control messages.
    Text(String),
    /// One binary frame, bytes included. The relay channel above this seam
    /// carries the 2PC's `Envelope` frames in them, so the seam hands the bytes
    /// over. Synchronous to read: every impl sets the socket to arraybuffer, so
    /// no `Blob` hop is ever involved.
    Binary(Vec<u8>),
    /// The browser fired an error event. It carries nothing actionable —
    /// the close that follows says what there is to say — but the driver
    /// hears it so a channel can stop trusting a socket the moment the
    /// browser does.
    Error,
    /// The socket is gone, however it went (clean close, refusal, network).
    /// Terminal: nothing arrives after this, and the fake enforces it.
    Closed { code: u16, reason: String },
}

/// One WebSocket, already constructed against its URL: the relay channel
/// runs on it. All the driver may do with it: send text, close it, hear what happened.
///
/// `&self` throughout, like every seam in this crate: the wasm impl and the
/// fake both queue internally, and the channel above holds one socket
/// without threading `&mut` through its own borrows.
#[allow(async_fn_in_trait)]
pub trait WsSocket {
    /// Hand one text frame to the wire. Failing is ordinary — a socket
    /// still connecting or already closed refuses — and never fatal: what it ends is the attempt, not the session.
    fn send_text(&self, text: &str) -> Result<(), crate::DriverError>;

    /// Hand one binary frame to the wire — the relay channel's `Envelope`
    /// path. Same failure terms as [`send_text`](Self::send_text): a
    /// refusal is ordinary, and what it ends is the attempt, not the
    /// session.
    fn send_bytes(&self, bytes: &[u8]) -> Result<(), crate::DriverError>;

    /// Close the socket. Idempotent; the [`SocketEvent::Closed`] still
    /// arrives through [`next_event`](Self::next_event).
    fn close(&self);

    /// The next thing the socket said. After [`SocketEvent::Closed`], this
    /// is never called again — the channel above treats closed as closed.
    async fn next_event(&self) -> SocketEvent;
}

#[cfg(target_arch = "wasm32")]
mod web {
    use std::cell::RefCell;

    use tokio::sync::mpsc;
    use wasm_bindgen::JsCast;
    use wasm_bindgen::closure::Closure;

    use super::{SocketEvent, WsSocket};
    use crate::DriverError;

    /// The browser's `WebSocket` behind the seam, constructed *connecting* —
    /// [`SocketEvent::Open`] says when the channel's hello may go. Callbacks
    /// queue, the driver pulls: the Closure convention (crate docs), to the
    /// letter. Deliberately thin — nothing here decides anything, so the
    /// fakes prove the channel and a real browser proves this.
    pub struct WebWsSocket {
        socket: web_sys::WebSocket,
        /// The pull end of the callbacks' queue. `RefCell` because the seam
        /// is `&self`: the channel above is one task reading one event at a
        /// time, so the borrow is never contended.
        events: RefCell<mpsc::UnboundedReceiver<SocketEvent>>,
        /// The owned callbacks, alive exactly as long as their handlers are
        /// registered (convention rules 1–3). Held, never read — the
        /// browser calls them, this struct only keeps them from falling.
        _on_open: Closure<dyn FnMut()>,
        _on_message: Closure<dyn FnMut(web_sys::MessageEvent)>,
        _on_error: Closure<dyn FnMut()>,
        _on_close: Closure<dyn FnMut(web_sys::CloseEvent)>,
    }

    impl WebWsSocket {
        /// Open a socket against `url`. Failing here is the browser refusing
        /// the URL outright; a reachable-but-hostile network shows up later,
        /// as events.
        pub fn open(url: &str) -> Result<WebWsSocket, DriverError> {
            Self::open_with_protocol(url, None)
        }

        /// [`open`](Self::open), offering one subprotocol
        /// (`Sec-WebSocket-Protocol`) when `protocol` names one: a DERP
        /// server answers only a socket that offers `derp`.
        pub fn open_with_protocol(
            url: &str,
            protocol: Option<&str>,
        ) -> Result<WebWsSocket, DriverError> {
            let socket = match protocol {
                Some(protocol) => web_sys::WebSocket::new_with_str(url, protocol),
                None => web_sys::WebSocket::new(url),
            }
            .map_err(|e| DriverError(format!("no WebSocket: {e:?}")))?;
            // Binary frames carry the relay channel's envelopes, and
            // arraybuffer keeps `data` synchronous — a Blob would cost an
            // async hop per frame, in a callback that may only queue.
            socket.set_binary_type(web_sys::BinaryType::Arraybuffer);
            let (sender, receiver) = mpsc::unbounded_channel();
            // Every body does exactly one thing: build the owned event, push
            // it down the sender (convention rule 4). A send onto a dropped
            // receiver means the driver is gone; nothing to do about it.
            let queue = sender.clone();
            let on_open: Closure<dyn FnMut()> = Closure::new(move || {
                let _ = queue.send(SocketEvent::Open);
            });
            socket.set_onopen(Some(on_open.as_ref().unchecked_ref()));
            let queue = sender.clone();
            let on_message: Closure<dyn FnMut(web_sys::MessageEvent)> =
                Closure::new(move |event: web_sys::MessageEvent| {
                    let data = event.data();
                    let event = match data.as_string() {
                        Some(text) => SocketEvent::Text(text),
                        // arraybuffer above keeps this synchronous: the
                        // view copies the frame's bytes out, no Blob hop.
                        None => SocketEvent::Binary(js_sys::Uint8Array::new(&data).to_vec()),
                    };
                    let _ = queue.send(event);
                });
            socket.set_onmessage(Some(on_message.as_ref().unchecked_ref()));
            let queue = sender.clone();
            let on_error: Closure<dyn FnMut()> = Closure::new(move || {
                let _ = queue.send(SocketEvent::Error);
            });
            socket.set_onerror(Some(on_error.as_ref().unchecked_ref()));
            let on_close: Closure<dyn FnMut(web_sys::CloseEvent)> =
                Closure::new(move |event: web_sys::CloseEvent| {
                    let _ = sender.send(SocketEvent::Closed {
                        code: event.code(),
                        reason: event.reason(),
                    });
                });
            socket.set_onclose(Some(on_close.as_ref().unchecked_ref()));
            Ok(WebWsSocket {
                socket,
                events: RefCell::new(receiver),
                _on_open: on_open,
                _on_message: on_message,
                _on_error: on_error,
                _on_close: on_close,
            })
        }
    }

    impl WsSocket for WebWsSocket {
        fn send_text(&self, text: &str) -> Result<(), DriverError> {
            self.socket
                .send_with_str(text)
                .map_err(|e| DriverError(format!("the WebSocket refused a frame: {e:?}")))
        }

        fn send_bytes(&self, bytes: &[u8]) -> Result<(), DriverError> {
            self.socket
                .send_with_u8_array(bytes)
                .map_err(|e| DriverError(format!("the socket refused a binary frame: {e:?}")))
        }

        fn close(&self) {
            let _ = self.socket.close();
        }

        // The borrow spans the wait by design: one task reads one event at a
        // time (the `events` field says why), so a second borrow is a broken
        // caller, and a panic says so louder than a lock would.
        #[allow(clippy::await_holding_refcell_ref)]
        async fn next_event(&self) -> SocketEvent {
            self.events
                .borrow_mut()
                .recv()
                .await
                .expect("this socket's own callbacks hold the sender")
        }
    }

    impl Drop for WebWsSocket {
        fn drop(&mut self) {
            // Convention rule 3: every handler slot cleared before the
            // closures fall, so the browser can never call into a freed one —
            // and a socket nobody can hear anymore has no business staying
            // open.
            self.socket.set_onopen(None);
            self.socket.set_onmessage(None);
            self.socket.set_onerror(None);
            self.socket.set_onclose(None);
            let _ = self.socket.close();
        }
    }
}
#[cfg(target_arch = "wasm32")]
pub use web::WebWsSocket;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fakes::FakeSocket;

    /// The wiring proof for the fake pattern: the fake implements the trait,
    /// scripted events come out in script order, and sent frames are captured
    /// for assertion.
    #[tokio::test]
    async fn fake_socket_replays_its_script_and_captures_sends() {
        let socket = FakeSocket::new();
        socket.script(SocketEvent::Open);
        socket.script(SocketEvent::Text("welcome".into()));

        socket
            .send_text("hello")
            .expect("an open fake accepts a frame");
        assert_eq!(socket.sent(), vec!["hello".to_string()]);

        assert_eq!(socket.next_event().await, SocketEvent::Open);
        assert_eq!(
            socket.next_event().await,
            SocketEvent::Text("welcome".into())
        );
    }

    /// The binary path, both ways: scripted frames arrive with their
    /// bytes, and sent bytes are captured — the envelope pipe the relay
    /// channel rides over this same seam.
    #[tokio::test]
    async fn fake_socket_carries_binary_frames_both_ways() {
        let socket = FakeSocket::new();
        socket.script(SocketEvent::Binary(vec![9, 9, 9]));

        socket
            .send_bytes(&[1, 2, 3])
            .expect("an open fake accepts a binary frame");
        assert_eq!(socket.sent_bytes(), vec![vec![1, 2, 3]]);

        assert_eq!(
            socket.next_event().await,
            SocketEvent::Binary(vec![9, 9, 9])
        );
    }

    #[tokio::test]
    async fn fake_socket_close_is_heard_as_an_event() {
        let socket = FakeSocket::new();
        socket.close();
        assert!(matches!(
            socket.next_event().await,
            SocketEvent::Closed { .. }
        ));
        assert!(socket.send_text("late").is_err());
    }
}
