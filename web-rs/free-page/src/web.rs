//! The browser half: the seams the free crate takes, the deployment config,
//! and the app that starts the driver.

use leptos::prelude::*;
use leptos::task::spawn_local;
use sounding_protocol_core::Party;
use sounding_web_driver::DriverError;
use sounding_web_driver::clock::WebClock;
use sounding_web_driver::peer::WebPeerFactory;
use sounding_web_driver::socket::WebWsSocket;
use sounding_web_free::derpmap::{self, DerpMap};
use sounding_web_free::pairing::{Deployment, SocketOpener, new_token};
use sounding_web_free::report::ConnectionReport;
use sounding_web_free::session::{
    FreeScreen, PairingScreen, Watch, free_inputs, run_initiator, run_joiner,
};
use sounding_web_free::signal::SignalEnv;
use sounding_web_run::trace::TraceBus;
use sounding_web_run_ui::drawer::TraceDrawerState;
use sounding_web_run_ui::screens::{LiveRegion, LiveRegionView};
use std::rc::Rc;
use tokio::sync::mpsc;

use crate::traffic::TrafficDrawer;
use crate::{
    BadLinkView, CreateChoice, CreateView, DisclosureView, Entry, PrivacyView, SecurityView,
    Servers, SessionView, Stun, compose_fragment, entry_for, stun_for,
};

struct WebOpener;

impl SocketOpener for WebOpener {
    type Socket = WebWsSocket;
    fn open(&self, url: &str, protocol: Option<&str>) -> Result<WebWsSocket, DriverError> {
        WebWsSocket::open_with_protocol(url, protocol)
    }
}

struct WebEnv;

impl SignalEnv for WebEnv {
    fn fill(&self, bytes: &mut [u8]) {
        window()
            .crypto()
            .expect("a browser page has crypto")
            .get_random_values_with_u8_array(bytes)
            .expect("getRandomValues fills the buffer");
    }
}

/// A DERP map, fetched from its URL when it is asked for: on the create
/// press, never at load, and never by a joiner.
struct WebMap(String);

impl DerpMap for WebMap {
    async fn hosts(&self) -> Option<Vec<String>> {
        use leptos::wasm_bindgen::JsCast;
        use wasm_bindgen_futures::JsFuture;

        let response = JsFuture::from(window().fetch_with_str(&self.0))
            .await
            .ok()?;
        let response: web_sys::Response = response.dyn_into().ok()?;
        if !response.ok() {
            return None;
        }
        let text = JsFuture::from(response.text().ok()?).await.ok()?;
        derpmap::hosts(&text.as_string()?)
    }
}

/// The initiator's candidate servers, as the create form chose them.
enum Source {
    Map(WebMap),
    Hosts(Vec<String>),
}

impl Source {
    fn of(servers: &Servers, deployment: &Deployment) -> Source {
        match servers {
            Servers::Public => Source::Map(WebMap(deployment.derpmap.clone())),
            Servers::Map(url) => Source::Map(WebMap(url.clone())),
            Servers::Host(host) => Source::Hosts(vec![host.clone()]),
        }
    }
}

impl DerpMap for Source {
    async fn hosts(&self) -> Option<Vec<String>> {
        match self {
            Source::Map(map) => map.hosts().await,
            Source::Hosts(hosts) => hosts.hosts().await,
        }
    }
}

/// Whether this page is HTTPS, so a DERP server must be `wss`.
fn secure() -> bool {
    window()
        .location()
        .protocol()
        .is_ok_and(|protocol| protocol == "https:")
}

fn deployment() -> Option<Deployment> {
    let text = document().get_element_by_id("deployment")?.text_content()?;
    Deployment::from_json(&text)
}

/// The initial pairing screen's placeholder, replaced by the driver's
/// first emit.
fn pairing_screen() -> RwSignal<FreeScreen> {
    RwSignal::new(FreeScreen::Pairing(PairingScreen::Connecting))
}

/// The drawer's feeds: the driver writes the bus and the report, and each
/// change lands in a signal the view reads.
struct Traffic {
    watch: Watch,
    records: RwSignal<Vec<sounding_web_run::trace::TraceRecord>>,
    report: RwSignal<sounding_web_free::report::ReportState>,
    state: TraceDrawerState,
    copied: RwSignal<bool>,
}

fn traffic(deployment: &Deployment) -> Traffic {
    let bus = Rc::new(TraceBus::new(|| {
        window().performance().map(|p| p.now()).unwrap_or(0.0)
    }));
    let records = RwSignal::new(Vec::new());
    {
        let weak = Rc::downgrade(&bus);
        bus.set_listener(move || {
            if let Some(bus) = weak.upgrade() {
                records.set(bus.snapshot());
            }
        });
    }
    let connection = Rc::new(ConnectionReport::for_deployment(deployment));
    let report = RwSignal::new(connection.snapshot());
    {
        let weak = Rc::downgrade(&connection);
        connection.set_listener(move || {
            if let Some(connection) = weak.upgrade() {
                report.set(connection.snapshot());
            }
        });
    }
    Traffic {
        watch: Watch {
            trace: Some(bus),
            report: Some(connection),
        },
        records,
        report,
        state: TraceDrawerState::new(),
        copied: RwSignal::new(false),
    }
}

/// Tell the drawer which STUN server this run asks: the one chosen, not
/// every one the deployment offers.
fn asking(watch: &Watch, run: &Deployment) {
    if let Some(report) = &watch.report {
        report.asking(&run.ice.stun_urls);
    }
}

/// The drawer over a page's feeds.
fn drawer_view(
    records: RwSignal<Vec<sounding_web_run::trace::TraceRecord>>,
    report: RwSignal<sounding_web_free::report::ReportState>,
    state: TraceDrawerState,
    copied: RwSignal<bool>,
) -> impl IntoView {
    let on_copy = Callback::new(move |text: String| {
        let write = window().navigator().clipboard().write_text(&text);
        spawn_local(async move {
            if wasm_bindgen_futures::JsFuture::from(write).await.is_ok() {
                copied.set(true);
            }
        });
    });
    view! {
        <TrafficDrawer
            records=records.into()
            report=report.into()
            state=state
            copied=copied
            on_copy=on_copy
        />
    }
}

/// The whole page.
#[component]
pub fn FreeApp() -> impl IntoView {
    LiveRegion::provide();
    let location = window().location();
    let entry = entry_for(
        &location.pathname().unwrap_or_default(),
        &location.hash().unwrap_or_default(),
    );
    let page = match (entry, deployment()) {
        (Entry::Privacy, deployment) => view! {
            <PrivacyView deployment=deployment />
        }
        .into_any(),
        (Entry::Security, _) => view! { <SecurityView /> }.into_any(),
        (Entry::Create, Some(deployment)) => {
            view! { <Creating deployment=deployment /> }.into_any()
        }
        (Entry::Join { host, fragment }, Some(deployment)) => view! {
            <Joining
                host=host
                token=fragment.join_secret
                code=fragment.code
                deployment=deployment
            />
        }
        .into_any(),
        _ => view! { <BadLinkView /> }.into_any(),
    };
    view! {
        <LiveRegionView />
        {page}
    }
}

/// The initiator: the form, then the Sounding. The link waits for the
/// server the probe chooses, so the session view appears once it is known
/// (without a link, when no server answered).
#[component]
fn Creating(deployment: Deployment) -> impl IntoView {
    let screen = pairing_screen();
    let started = RwSignal::new(None::<(Option<String>, String, bool)>);
    let Traffic {
        watch,
        records,
        report,
        state,
        copied,
    } = traffic(&deployment);
    let watch = StoredValue::new_local(watch);
    let (sender, queue) = free_inputs();
    let paid_url = deployment.paid_url.clone();
    let queue = StoredValue::new_local(Some(queue));
    let spawn_deployment = StoredValue::new_local(deployment);
    let on_create = Callback::new(move |choice: CreateChoice| {
        let Some(queue) = queue.try_update_value(Option::take).flatten() else {
            return;
        };
        sounding_web_prefs::hold_locale_switch(true);
        let token = new_token(&WebEnv);
        let deployment = stun_for(&spawn_deployment.get_value(), choice.stun);
        let watch = watch.get_value();
        asking(&watch, &deployment);
        spawn_local(async move {
            let emit = move |next: FreeScreen| screen.set(next);
            let on_server = |host: Option<&str>| {
                let Some(host) = host else {
                    started.set(Some((None, choice.code.clone(), false)));
                    return;
                };
                let (fragment, carries_code) =
                    compose_fragment(host, &token, &choice.code, choice.spoken_mode);
                let href = window().location().href().unwrap_or_default();
                let base = href.split('#').next().unwrap_or_default();
                started.set(Some((
                    Some(format!("{base}#{fragment}")),
                    choice.code.clone(),
                    carries_code,
                )));
            };
            run_initiator(
                &token,
                choice.role,
                &Source::of(&choice.servers, &deployment),
                secure(),
                &deployment,
                &WebOpener,
                &WebPeerFactory,
                WebClock,
                &WebEnv,
                &queue,
                &emit,
                &watch,
                &on_server,
            )
            .await;
        });
    });
    let form_paid_url = paid_url.clone();
    move || match started.get() {
        None => view! {
            <CreateView on_create=on_create paid_url=form_paid_url.clone() />
        }
        .into_any(),
        Some((link, code, carries_code)) => view! {
            <SessionView
                screen=screen
                initial_code=code
                party=Party::Initiator
                from_link=false
                inputs=sender.clone()
                link=link.map(|link| (link, carries_code))
                paid_url=paid_url.clone()
            />
            {drawer_view(records, report, state, copied)}
        }
        .into_any(),
    }
}

/// The joiner: the disclosure, then the Sounding. A task waits at load for
/// the press, which carries the joiner's STUN choice, and starts the driver
/// with it; nothing is opened before the press.
#[component]
fn Joining(
    host: String,
    token: String,
    code: Option<String>,
    deployment: Deployment,
) -> impl IntoView {
    let screen = pairing_screen();
    let consented = RwSignal::new(false);
    let Traffic {
        watch,
        records,
        report,
        state,
        copied,
    } = traffic(&deployment);
    let (sender, queue) = free_inputs();
    let (press, mut pressed) = mpsc::unbounded_channel::<Stun>();
    let paid_url = deployment.paid_url.clone();
    let spawned_token = token.clone();
    let spawned_host = host.clone();
    spawn_local(async move {
        let Some(stun) = pressed.recv().await else {
            return;
        };
        let deployment = stun_for(&deployment, stun);
        asking(&watch, &deployment);
        let emit = move |next: FreeScreen| screen.set(next);
        run_joiner(
            &spawned_token,
            &spawned_host,
            secure(),
            std::future::ready(()),
            &deployment,
            &WebOpener,
            &WebPeerFactory,
            WebClock,
            &WebEnv,
            &queue,
            &emit,
            &watch,
        )
        .await;
    });
    let on_consent = Callback::new(move |stun: Stun| {
        sounding_web_prefs::hold_locale_switch(true);
        consented.set(true);
        let _ = press.send(stun);
    });
    let from_link = code.is_some();
    let initial_code = code.unwrap_or_default();
    let gate_paid_url = paid_url.clone();
    move || {
        if consented.get() {
            view! {
                <SessionView
                    screen=screen
                    initial_code=initial_code.clone()
                    party=Party::Respondent
                    from_link=from_link
                    inputs=sender.clone()
                    paid_url=paid_url.clone()
                />
                {drawer_view(records, report, state, copied)}
            }
            .into_any()
        } else {
            view! {
                <DisclosureView
                    on_consent=on_consent
                    host=host.clone()
                    paid_url=gate_paid_url.clone()
                />
            }
            .into_any()
        }
    }
}
