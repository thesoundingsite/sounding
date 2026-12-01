//! The peer link's seam: what one attempt's `RTCPeerConnection` and its
//! data channel offer the driver. The shape is the engine driver's —
//! `rtc.rs`'s `PeerLink` surface and `PeerEvent`, with the data channel
//! behind the same whole-messages cut its `Messages` trait proved — so the
//! browser and native drivers describe their events in the same
//! vocabulary.
//!
//! The trait carries browser facts; it carries no policy. SDP munging,
//! `MAX_FRAME_BYTES` framing parity, and the commit/void bookkeeping are
//! written above this seam, so a fake can script every ICE outcome natively.

use sounding_peer::{SignalPayload, TransportPath};

/// The ICE servers a peer connection starts from, exactly as the engine's
/// `rtc::IceServers` holds them: the minted TURN pair, and the deployment's
/// credential-less STUN URIs beside it (`docs/signaling.md` §6). A driver
/// *input* — the caller fetches TURN credentials; this crate never does.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct IceServers {
    pub turn_urls: Vec<String>,
    pub username: String,
    pub credential: String,
    pub stun_urls: Vec<String>,
}

/// Something that happened to this attempt's peer connection, in the order
/// it happened — the engine's `PeerEvent`, generic over the channel the
/// browser hands over when its leg opens.
#[derive(Debug)]
pub enum PeerEvent<C> {
    /// One trickled local candidate, or the end of them, ready for the
    /// wire. Already a [`SignalPayload`] because the browser's dictionary
    /// and the wire shape are the same three fields.
    Local(SignalPayload),
    /// This side's data channel is open, with what the peer said it will
    /// accept in one message.
    ChannelOpen {
        channel: C,
        peer_max_message_bytes: usize,
    },
    /// ICE found no path at all. Nothing is gained by holding the window
    /// open for the rest of its run.
    IceFailed,
}

/// Whole messages in and out — all a transport needs of an open data
/// channel, and the seam a unit test stands a queue in. The engine's
/// `rtc::Messages` verbatim; it is redefined here only because that trait
/// lives behind the engine's `native` fence.
#[allow(async_fn_in_trait)]
pub trait Messages {
    /// Hands one whole message to the peer.
    async fn write(&self, message: Vec<u8>) -> Result<(), crate::DriverError>;
    /// Reads one whole message into `buffer` and returns its length.
    /// `Ok(0)` and every error alike mean the channel is gone.
    async fn read(&self, buffer: &mut [u8]) -> Result<usize, crate::DriverError>;
}

/// One attempt's peer connection: fresh per attempt, like the negotiation
/// it belongs to (`docs/signaling.md` §5 rule 7).
#[allow(async_fn_in_trait)]
pub trait PeerLink {
    /// The open data channel [`PeerEvent::ChannelOpen`] delivers.
    type Channel: Messages;

    /// This side's session description offer (the Initiator's move, always).
    async fn offer(&self) -> Result<String, crate::DriverError>;

    /// The Respondent's answer to the peer's offer.
    async fn answer(&self, offer: &str) -> Result<String, crate::DriverError>;

    /// The Initiator taking the peer's answer.
    async fn accept_answer(&self, answer: &str) -> Result<(), crate::DriverError>;

    /// One of the peer's trickled candidates, in the wire's three fields.
    /// No result: a candidate the connection refuses is a path not taken,
    /// never an error — the engine driver swallows these the same way.
    async fn add_candidate(
        &self,
        candidate: String,
        sdp_mid: Option<String>,
        sdp_m_line_index: Option<u16>,
    );

    /// The next thing that happened to this connection.
    async fn next_event(&self) -> PeerEvent<Self::Channel>;

    /// Which path the agreed channel actually took, read off the selected
    /// candidate pair — the volunteered `TransportReport`'s substance.
    /// `None` when there is no selected pair to read.
    async fn selected_path(&self) -> Option<TransportPath>;

    /// What the browser's stats say about the connection in use, for a
    /// page that shows it. `None` where nothing is reported.
    async fn path_detail(&self) -> Option<crate::path::PathDetail> {
        None
    }

    /// Tear the connection down. Idempotent.
    fn close(&self);
}

/// Builds one [`PeerLink`] per attempt. A seam of its own because the
/// orchestration constructs connections as negotiations demand them, and a fake
/// factory is how a native test scripts "no WebRTC in this browser" — a failure
/// here is an ordinary `ws_relay` verdict, not an error anyone reports.
#[allow(async_fn_in_trait)]
pub trait PeerFactory {
    type Link: PeerLink;

    /// A fresh connection for one attempt. `force_turn` forces every
    /// candidate through TURN — the forced-TURN acceptance leg.
    async fn open(
        &self,
        ice: &IceServers,
        force_turn: bool,
    ) -> Result<Self::Link, crate::DriverError>;
}

#[cfg(target_arch = "wasm32")]
mod web {
    use std::cell::{Cell, RefCell};
    use std::rc::{Rc, Weak};

    use sounding_peer::{SignalPayload, TransportPath};
    use tokio::sync::mpsc;
    use wasm_bindgen::JsCast;
    use wasm_bindgen::JsValue;
    use wasm_bindgen::closure::Closure;
    use wasm_bindgen_futures::JsFuture;
    use web_sys::js_sys;

    /// One trickled candidate as the platform hands it over: the candidate
    /// line, its `sdpMid`, its `sdpMLineIndex`.
    type HeldCandidate = (String, Option<String>, Option<u16>);
    use web_sys::{
        MessageEvent, RtcConfiguration, RtcDataChannel, RtcDataChannelEvent, RtcDataChannelInit,
        RtcDataChannelType, RtcIceCandidateInit, RtcIceConnectionState, RtcIceServer,
        RtcIceTransportPolicy, RtcPeerConnection, RtcPeerConnectionIceEvent,
        RtcPeerConnectionState, RtcSdpType, RtcSessionDescriptionInit, RtcStatsReport,
    };

    use super::{IceServers, Messages, PeerEvent, PeerFactory, PeerLink};
    use crate::DriverError;
    use crate::transport::{
        UNANNOUNCED_MAX_MESSAGE_BYTES, advertised_max_message_bytes, advertising_max_message_size,
        path_of_candidate_types,
    };

    // The one data channel a Sounding uses: the shared rule set's label, so
    // the two clients meet on the same channel by construction.
    use sounding_peer::DATA_CHANNEL_LABEL;

    /// A driver failure named after what a JS exception can say for itself:
    /// an `Error`'s message, a thrown string, or the debug rendering of
    /// whatever else the platform threw.
    fn described(context: &str, error: JsValue) -> DriverError {
        let what = error
            .dyn_ref::<js_sys::Error>()
            .map(|e| String::from(e.message()))
            .or_else(|| error.as_string())
            .unwrap_or_else(|| format!("{error:?}"));
        DriverError::of(context, what)
    }

    /// The `sdp` field of whatever `createOffer`/`createAnswer` resolved
    /// with — read reflectively because the resolution is a plain dictionary
    /// in some browsers and an `RTCSessionDescription` in others.
    fn sdp_of(description: &JsValue) -> Option<String> {
        string_field(description, "sdp")
    }

    fn string_field(object: &JsValue, field: &str) -> Option<String> {
        js_sys::Reflect::get(object, &JsValue::from_str(field))
            .ok()?
            .as_string()
    }

    fn bool_field(object: &JsValue, field: &str) -> bool {
        js_sys::Reflect::get(object, &JsValue::from_str(field))
            .ok()
            .and_then(|value| value.as_bool())
            .unwrap_or(false)
    }

    fn urls_of(urls: &[String]) -> JsValue {
        let array = js_sys::Array::new();
        for url in urls {
            array.push(&JsValue::from_str(url));
        }
        array.into()
    }

    /// What arrived on the data channel, in arrival order. `Gone` is the
    /// browser's close event; `Broken` is everything the [`Messages`]
    /// contract folds into "the channel is gone", kept apart only so the
    /// failure can say what it saw.
    enum Inbound {
        Message(Vec<u8>),
        Broken(&'static str),
        Gone,
    }

    /// One data channel with its handlers registered and their closures
    /// owned, together, from construction (convention rule 1) — whether the
    /// Initiator created the channel or the Respondent received it.
    struct ChannelState {
        channel: RtcDataChannel,
        /// The connection the channel belongs to, kept so the open
        /// announcement can read the remote description it judges the peer
        /// by.
        connection: RtcPeerConnection,
        inbound: tokio::sync::Mutex<mpsc::UnboundedReceiver<Inbound>>,
        _on_open: Closure<dyn FnMut()>,
        _on_message: Closure<dyn FnMut(MessageEvent)>,
        _on_close: Closure<dyn FnMut()>,
        _on_error: Closure<dyn FnMut()>,
    }

    impl ChannelState {
        /// Front `channel`: arraybuffer binary type (so a message arrives as
        /// one `ArrayBuffer` rather than a `Blob` and its async hop), and
        /// every event queued
        /// for the one reader. The open announcement carries what the peer
        /// said it will accept, read off the remote description exactly as
        /// the native driver's `detach_on_open` reads it.
        fn adopt(
            channel: RtcDataChannel,
            connection: RtcPeerConnection,
            announce: mpsc::UnboundedSender<PeerEvent<WebChannel>>,
        ) -> Rc<ChannelState> {
            channel.set_binary_type(RtcDataChannelType::Arraybuffer);
            let (feed, inbound) = mpsc::unbounded_channel();

            Rc::new_cyclic(|state: &Weak<ChannelState>| {
                let on_open: Closure<dyn FnMut()> = {
                    let state = state.clone();
                    Closure::new(move || {
                        // Weak, so the closure this state owns cannot keep
                        // the state alive in return.
                        let Some(state) = state.upgrade() else { return };
                        let peer_max_message_bytes = match state.connection.remote_description() {
                            Some(description) => advertised_max_message_bytes(&description.sdp()),
                            None => UNANNOUNCED_MAX_MESSAGE_BYTES,
                        };
                        let _ = announce.send(PeerEvent::ChannelOpen {
                            channel: WebChannel(state),
                            peer_max_message_bytes,
                        });
                    })
                };
                channel.set_onopen(Some(on_open.as_ref().unchecked_ref()));

                let on_message: Closure<dyn FnMut(MessageEvent)> = {
                    let feed = feed.clone();
                    Closure::new(move |event: MessageEvent| {
                        let data = event.data();
                        let item = if let Some(buffer) = data.dyn_ref::<js_sys::ArrayBuffer>() {
                            Inbound::Message(js_sys::Uint8Array::new(buffer).to_vec())
                        } else {
                            // With binaryType set, nothing the peer's own
                            // transport writes arrives any other way — the
                            // pipe is not what this side thinks it is.
                            Inbound::Broken("the data channel carried a non-binary message")
                        };
                        let _ = feed.send(item);
                    })
                };
                channel.set_onmessage(Some(on_message.as_ref().unchecked_ref()));

                let on_close: Closure<dyn FnMut()> = {
                    let feed = feed.clone();
                    Closure::new(move || {
                        let _ = feed.send(Inbound::Gone);
                    })
                };
                channel.set_onclose(Some(on_close.as_ref().unchecked_ref()));

                let on_error: Closure<dyn FnMut()> = {
                    Closure::new(move || {
                        let _ = feed.send(Inbound::Broken("the data channel errored"));
                    })
                };
                channel.set_onerror(Some(on_error.as_ref().unchecked_ref()));

                ChannelState {
                    channel: channel.clone(),
                    connection,
                    inbound: tokio::sync::Mutex::new(inbound),
                    _on_open: on_open,
                    _on_message: on_message,
                    _on_close: on_close,
                    _on_error: on_error,
                }
            })
        }
    }

    impl Drop for ChannelState {
        fn drop(&mut self) {
            // Convention rule 3: every handler slot cleared before the
            // closures fall, so the browser can never call into a freed one.
            self.channel.set_onopen(None);
            self.channel.set_onmessage(None);
            self.channel.set_onclose(None);
            self.channel.set_onerror(None);
        }
    }

    /// The open data channel [`PeerEvent::ChannelOpen`] hands over: whole
    /// messages in and out, nothing else. Shares the state the link's
    /// channel slot holds, so the channel outlives neither its handlers nor
    /// their owner.
    pub struct WebChannel(Rc<ChannelState>);

    impl Messages for WebChannel {
        async fn write(&self, message: Vec<u8>) -> Result<(), DriverError> {
            self.0
                .channel
                .send_with_u8_array(&message)
                .map_err(|e| described("the data channel refused a frame", e))
        }

        async fn read(&self, buffer: &mut [u8]) -> Result<usize, DriverError> {
            match self.0.inbound.lock().await.recv().await {
                Some(Inbound::Message(message)) => {
                    if message.len() > buffer.len() {
                        return Err(DriverError(format!(
                            "a {} B message outgrew the read buffer",
                            message.len()
                        )));
                    }
                    buffer[..message.len()].copy_from_slice(&message);
                    Ok(message.len())
                }
                Some(Inbound::Broken(what)) => Err(DriverError(what.into())),
                // The browser's close event, or every feeder gone: either
                // way the channel is gone, which is what `Ok(0)` says.
                Some(Inbound::Gone) | None => Ok(0),
            }
        }
    }

    /// One attempt's `RTCPeerConnection`, fronted for the driver. Every
    /// browser callback queues an owned event and nothing else; every await
    /// happens on this side of the seam (the Closure convention, crate docs).
    pub struct WebPeerLink {
        connection: RtcPeerConnection,
        events: tokio::sync::Mutex<mpsc::UnboundedReceiver<PeerEvent<WebChannel>>>,
        /// The sender the callbacks push onto — held so the Initiator's own
        /// data channel, created in [`offer`](PeerLink::offer), announces
        /// itself the same way the Respondent's arriving one does.
        announce: mpsc::UnboundedSender<PeerEvent<WebChannel>>,
        /// The attempt's one channel wrapper, owned here so its handlers
        /// outlive every event the browser can still deliver. Shared with
        /// the `ondatachannel` closure, which fills it on the Respondent's
        /// side.
        channel: Rc<RefCell<Option<Rc<ChannelState>>>>,
        /// Candidates that outran the description they belong to. The
        /// platform refuses one before a remote description exists — the
        /// same hold the native reference keeps (`rtc.rs`'s `held`).
        held: RefCell<Vec<HeldCandidate>>,
        remote_set: Cell<bool>,
        closed: Cell<bool>,
        _on_ice_candidate: Closure<dyn FnMut(RtcPeerConnectionIceEvent)>,
        _on_ice_state_change: Closure<dyn FnMut()>,
        _on_connection_state_change: Closure<dyn FnMut()>,
        _on_data_channel: Closure<dyn FnMut(RtcDataChannelEvent)>,
    }

    impl WebPeerLink {
        /// Build this attempt's peer connection, or fail — and a failure
        /// here is an ordinary `ws_relay` verdict, not an error the caller
        /// reports anywhere: it is the shape of "no WebRTC in this browser".
        fn open(ice: &IceServers, force_turn: bool) -> Result<WebPeerLink, DriverError> {
            let config = RtcConfiguration::new();
            // The two entries the engine's `IceServers::entries` builds: TURN
            // with the minted pair, STUN with no credentials at all — STUN
            // needs no secret, which is why the spec keeps the two lists apart
            // (`docs/signaling.md` §6).
            let entries = js_sys::Array::new();
            if !ice.turn_urls.is_empty() {
                let entry = RtcIceServer::new();
                entry.set_urls(&urls_of(&ice.turn_urls));
                entry.set_username(&ice.username);
                entry.set_credential(&ice.credential);
                entries.push(entry.as_ref());
            }
            if !ice.stun_urls.is_empty() {
                let entry = RtcIceServer::new();
                entry.set_urls(&urls_of(&ice.stun_urls));
                entries.push(entry.as_ref());
            }
            config.set_ice_servers(entries.as_ref());
            // The forced-TURN acceptance leg rides this switch.
            config.set_ice_transport_policy(if force_turn {
                RtcIceTransportPolicy::Relay
            } else {
                RtcIceTransportPolicy::All
            });

            let connection = RtcPeerConnection::new_with_configuration(&config)
                .map_err(|e| described("no peer connection", e))?;

            let (announce, events) = mpsc::unbounded_channel();

            let on_ice_candidate: Closure<dyn FnMut(RtcPeerConnectionIceEvent)> = {
                let announce = announce.clone();
                Closure::new(move |event: RtcPeerConnectionIceEvent| {
                    let payload = match event.candidate() {
                        Some(candidate) => SignalPayload::Candidate {
                            candidate: candidate.candidate(),
                            // Present-as-null, never absent: one wire shape.
                            sdp_mid: candidate.sdp_mid(),
                            sdp_m_line_index: candidate.sdp_m_line_index(),
                        },
                        // The null candidate: gathering finished, said
                        // explicitly so the peer need not infer it
                        // (`docs/signaling.md` §4).
                        None => SignalPayload::EndOfCandidates,
                    };
                    let _ = announce.send(PeerEvent::Local(payload));
                })
            };
            connection.set_onicecandidate(Some(on_ice_candidate.as_ref().unchecked_ref()));

            // Announced once, whichever of the two states says it first.
            let failed: Rc<dyn Fn()> = {
                let announce = announce.clone();
                let said = Cell::new(false);
                Rc::new(move || {
                    if !said.replace(true) {
                        let _ = announce.send(PeerEvent::IceFailed);
                    }
                })
            };

            let on_ice_state_change: Closure<dyn FnMut()> = {
                let failed = Rc::clone(&failed);
                let connection = connection.clone();
                Closure::new(move || {
                    // `failed` and nothing else: `disconnected` can recover,
                    // and a verdict is the negotiation window's to give.
                    if connection.ice_connection_state() == RtcIceConnectionState::Failed {
                        failed();
                    }
                })
            };
            connection
                .set_oniceconnectionstatechange(Some(on_ice_state_change.as_ref().unchecked_ref()));

            // Chromium leaves `iceConnectionState` at `disconnected` and says
            // `failed` only here (measured 2026-11-08). The listener above
            // stays for the engines nobody has measured.
            let on_connection_state_change: Closure<dyn FnMut()> = {
                let connection = connection.clone();
                Closure::new(move || {
                    if connection.connection_state() == RtcPeerConnectionState::Failed {
                        failed();
                    }
                })
            };
            connection.set_onconnectionstatechange(Some(
                on_connection_state_change.as_ref().unchecked_ref(),
            ));

            let channel = Rc::new(RefCell::new(None));
            let on_data_channel: Closure<dyn FnMut(RtcDataChannelEvent)> = {
                let announce = announce.clone();
                let connection = connection.clone();
                let slot = Rc::clone(&channel);
                Closure::new(move |event: RtcDataChannelEvent| {
                    // The Respondent's side: the Initiator creates the
                    // channel, this end receives it. Adoption happens here
                    // in the callback rather than through the queue, because
                    // the open event fires as soon as the browser regains
                    // the loop — an unregistered handler would lose it. The
                    // slot borrow is transient; a callback cannot await.
                    let arrived = event.channel();
                    if arrived.label() != DATA_CHANNEL_LABEL {
                        return;
                    }
                    *slot.borrow_mut() = Some(ChannelState::adopt(
                        arrived,
                        connection.clone(),
                        announce.clone(),
                    ));
                })
            };
            connection.set_ondatachannel(Some(on_data_channel.as_ref().unchecked_ref()));

            Ok(WebPeerLink {
                connection,
                events: tokio::sync::Mutex::new(events),
                announce,
                channel,
                held: RefCell::new(Vec::new()),
                remote_set: Cell::new(false),
                closed: Cell::new(false),
                _on_ice_candidate: on_ice_candidate,
                _on_ice_state_change: on_ice_state_change,
                _on_connection_state_change: on_connection_state_change,
                _on_data_channel: on_data_channel,
            })
        }

        async fn add_now(
            &self,
            candidate: String,
            sdp_mid: Option<String>,
            sdp_m_line_index: Option<u16>,
        ) {
            let init = RtcIceCandidateInit::new(&candidate);
            init.set_sdp_mid(sdp_mid.as_deref());
            init.set_sdp_m_line_index(sdp_m_line_index);
            let _ = JsFuture::from(
                self.connection
                    .add_ice_candidate_with_opt_rtc_ice_candidate_init(Some(&init)),
            )
            .await;
        }

        async fn drain_held(&self) {
            self.remote_set.set(true);
            let held = std::mem::take(&mut *self.held.borrow_mut());
            for (candidate, sdp_mid, sdp_m_line_index) in held {
                self.add_now(candidate, sdp_mid, sdp_m_line_index).await;
            }
        }
    }

    impl Drop for WebPeerLink {
        fn drop(&mut self) {
            // Convention rule 3, connection half; the channel slot's state
            // clears its own four on its way down.
            self.connection.set_onicecandidate(None);
            self.connection.set_oniceconnectionstatechange(None);
            self.connection.set_onconnectionstatechange(None);
            self.connection.set_ondatachannel(None);
        }
    }

    impl PeerLink for WebPeerLink {
        type Channel = WebChannel;

        /// The Initiator's opening move (`docs/signaling.md` §4: the Initiator
        /// is always the offerer): create the one data channel — ordered and
        /// reliable, like the relay channel it replaces — and the offer that
        /// announces it. What comes back is the description **for the wire**,
        /// passed through [`advertising_max_message_size`]; a browser writes
        /// the attribute itself, so the idempotent arm is the one that runs.
        async fn offer(&self) -> Result<String, DriverError> {
            let init = RtcDataChannelInit::new();
            init.set_ordered(true);
            let created = self
                .connection
                .create_data_channel_with_data_channel_dict(DATA_CHANNEL_LABEL, &init);
            *self.channel.borrow_mut() = Some(ChannelState::adopt(
                created,
                self.connection.clone(),
                self.announce.clone(),
            ));

            let offer = JsFuture::from(self.connection.create_offer())
                .await
                .map_err(|e| described("no offer", e))?;
            let sdp = sdp_of(&offer)
                .ok_or_else(|| DriverError("no offer: the description carries no sdp".into()))?;
            let description = RtcSessionDescriptionInit::new(RtcSdpType::Offer);
            description.set_sdp(&sdp);
            JsFuture::from(self.connection.set_local_description(&description))
                .await
                .map_err(|e| described("the offer would not set", e))?;
            Ok(advertising_max_message_size(&sdp))
        }

        async fn answer(&self, offer: &str) -> Result<String, DriverError> {
            let remote = RtcSessionDescriptionInit::new(RtcSdpType::Offer);
            remote.set_sdp(offer);
            JsFuture::from(self.connection.set_remote_description(&remote))
                .await
                .map_err(|e| described("the offer would not set", e))?;
            self.drain_held().await;

            let answer = JsFuture::from(self.connection.create_answer())
                .await
                .map_err(|e| described("no answer", e))?;
            let sdp = sdp_of(&answer)
                .ok_or_else(|| DriverError("no answer: the description carries no sdp".into()))?;
            let description = RtcSessionDescriptionInit::new(RtcSdpType::Answer);
            description.set_sdp(&sdp);
            JsFuture::from(self.connection.set_local_description(&description))
                .await
                .map_err(|e| described("the answer would not set", e))?;
            Ok(advertising_max_message_size(&sdp))
        }

        async fn accept_answer(&self, answer: &str) -> Result<(), DriverError> {
            let remote = RtcSessionDescriptionInit::new(RtcSdpType::Answer);
            remote.set_sdp(answer);
            JsFuture::from(self.connection.set_remote_description(&remote))
                .await
                .map_err(|e| described("the answer would not set", e))?;
            self.drain_held().await;
            Ok(())
        }

        async fn add_candidate(
            &self,
            candidate: String,
            sdp_mid: Option<String>,
            sdp_m_line_index: Option<u16>,
        ) {
            if !self.remote_set.get() {
                // A trickled candidate routinely arrives before the
                // description it belongs to; held, exactly as the trait
                // promises and the native reference does.
                self.held
                    .borrow_mut()
                    .push((candidate, sdp_mid, sdp_m_line_index));
                return;
            }
            self.add_now(candidate, sdp_mid, sdp_m_line_index).await;
        }

        async fn next_event(&self) -> PeerEvent<WebChannel> {
            match self.events.lock().await.recv().await {
                Some(event) => event,
                // Parks forever once nothing more can arrive: this
                // connection having gone quiet is not a verdict — the
                // negotiation window is what decides.
                None => std::future::pending().await,
            }
        }

        /// The stats walk: the first nominated candidate-pair in
        /// `getStats`, its two ends looked up by id, classified by
        /// [`path_of_candidate_types`] — which volunteers nothing for a
        /// pair it cannot read, because the report itself is volunteered.
        async fn selected_path(&self) -> Option<TransportPath> {
            let stats = JsFuture::from(self.connection.get_stats()).await.ok()?;
            let report: RtcStatsReport = stats.dyn_into().ok()?;
            let entries = report.values();
            loop {
                let next = entries.next().ok()?;
                if next.done() {
                    return None;
                }
                let entry = next.value();
                if string_field(&entry, "type").as_deref() != Some("candidate-pair")
                    || !bool_field(&entry, "nominated")
                {
                    continue;
                }
                let side = |id_field: &str| -> Option<String> {
                    let id = string_field(&entry, id_field)?;
                    string_field(report.get(&id)?.as_ref(), "candidateType")
                };
                return path_of_candidate_types(
                    &side("localCandidateId")?,
                    &side("remoteCandidateId")?,
                );
            }
        }

        async fn path_detail(&self) -> Option<crate::path::PathDetail> {
            let stats = JsFuture::from(self.connection.get_stats()).await.ok()?;
            let report: RtcStatsReport = stats.dyn_into().ok()?;
            let entries = report.values();
            let mut rows = Vec::new();
            loop {
                let next = entries.next().ok()?;
                if next.done() {
                    break;
                }
                let entry = next.value();
                let fields = crate::path::STAT_FIELDS
                    .iter()
                    .filter_map(|field| {
                        let value = string_field(&entry, field)
                            .or_else(|| bool_field(&entry, field).then(|| "true".to_string()))?;
                        Some((field.to_string(), value))
                    })
                    .collect();
                rows.push(crate::path::StatRow {
                    id: string_field(&entry, "id").unwrap_or_default(),
                    kind: string_field(&entry, "type").unwrap_or_default(),
                    fields,
                });
            }
            crate::path::path_detail_of(&rows)
        }

        fn close(&self) {
            if !self.closed.replace(true) {
                self.connection.close();
            }
        }
    }

    /// Builds one [`WebPeerLink`] per attempt. Carrying no state, it exists
    /// so "no WebRTC in this browser" surfaces from `open` as an ordinary
    /// error — the constructor throwing is exactly that case.
    pub struct WebPeerFactory;

    impl PeerFactory for WebPeerFactory {
        type Link = WebPeerLink;

        async fn open(
            &self,
            ice: &IceServers,
            force_turn: bool,
        ) -> Result<WebPeerLink, DriverError> {
            WebPeerLink::open(ice, force_turn)
        }
    }
}
#[cfg(target_arch = "wasm32")]
pub use web::{WebChannel, WebPeerFactory, WebPeerLink};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fakes::{FakePeer, FakePeerFactory};

    /// The wiring proof: the fakes implement the traits, a scripted event
    /// comes out, and the factory hands over the link it was given.
    #[tokio::test]
    async fn fake_peer_replays_events_through_the_factory() {
        let peer = FakePeer::new();
        peer.script(PeerEvent::Local(SignalPayload::EndOfCandidates));

        let factory = FakePeerFactory::handing_over(peer);
        let link = factory
            .open(&IceServers::default(), false)
            .await
            .expect("the scripted factory opens");

        assert!(matches!(
            link.next_event().await,
            PeerEvent::Local(SignalPayload::EndOfCandidates)
        ));
    }

    #[tokio::test]
    async fn fake_channel_hands_back_written_messages() {
        use crate::fakes::FakeChannel;

        let channel = FakeChannel::default();
        channel
            .write(vec![7, 8, 9])
            .await
            .expect("the fake accepts a message");
        channel.loop_back();

        let mut buffer = [0u8; 8];
        let read = channel.read(&mut buffer).await.expect("one message back");
        assert_eq!(&buffer[..read], &[7, 8, 9]);
    }
}
