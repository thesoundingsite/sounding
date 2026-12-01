//! The free tier's page (`docs/free-tier.md`): thin rendering over the free
//! driver's [`FreeScreen`] stream. The components stay I/O-free and render
//! under `ssr` for the tests; `web` holds the browser seams and starts the
//! driver.
//!
//! The joiner's page waits at load for the press of the disclosure's button,
//! which carries the joiner's STUN choice, and only then starts its driver;
//! the driver's own consent gate (`sounding_web_free::pairing::join`) still
//! guards every socket and peer connection.

#![recursion_limit = "512"]

use leptos::prelude::*;
use sounding_protocol_core::{Fragment, Party, Role};
use sounding_web_copy::free as copy;
use sounding_web_free::pairing::{Deployment, is_server_host, link_fragment, parse_link};
use sounding_web_free::session::{Failure, FreeInputs, FreeScreen, PairingScreen};
use sounding_web_run_ui::create::{RoleChoice, WordsOptions, is_code_linkable, words_state};
use sounding_web_run_ui::echo::hold_for_echo;
use sounding_web_run_ui::invite_link::InviteLinkBox;
use sounding_web_run_ui::screens::{RunContext, ScreenHeading, StatusLine, announce, run_view};

pub mod traffic;
#[cfg(target_arch = "wasm32")]
pub mod web;

/// Where a restart goes: this page, with no fragment.
const RESTART: &str = "./";
/// The about pages, each a directory beside this page (nix/free-dist.nix).
/// With the trailing slash, so the pages' own relative paths resolve.
const HOW: &str = "./about/how/";
const SECURITY: &str = "./about/security/";
const PRIVACY: &str = "./about/privacy/";
/// The create form, from an about page two directories down.
const FROM_ABOUT: &str = "../../";

/// Which page this load is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Entry {
    Create,
    /// A link: the DERP server it names, and the rest of it.
    Join {
        host: String,
        fragment: Fragment,
    },
    BadLink,
    Privacy,
    Security,
}

/// The page, from the location's pathname and hash.
pub fn entry_for(pathname: &str, hash: &str) -> Entry {
    if about_page(pathname, "privacy") {
        return Entry::Privacy;
    }
    if about_page(pathname, "security") {
        return Entry::Security;
    }
    let fragment = hash.strip_prefix('#').unwrap_or(hash);
    if fragment.is_empty() {
        return Entry::Create;
    }
    match parse_link(fragment) {
        Some((host, fragment)) => Entry::Join {
            host: host.to_string(),
            fragment,
        },
        None => Entry::BadLink,
    }
}

/// Whether `pathname` is the about page `name`: its directory, with or
/// without the `index.html` a static host may show.
fn about_page(pathname: &str, name: &str) -> bool {
    let pathname = pathname.strip_suffix("index.html").unwrap_or(pathname);
    pathname.ends_with(&format!("/about/{name}/"))
}

/// Whether this load is an about page, two directories below the create
/// form: where the shell's header and footer find their way back.
pub fn is_about_page(pathname: &str) -> bool {
    about_page(pathname, "privacy") || about_page(pathname, "security")
}

/// The fragment for a new link to the server at `host`, and whether it
/// carries the check words: spoken mode, an empty box, or words that cannot
/// ride a link leave them out.
pub fn compose_fragment(host: &str, token: &str, code: &str, spoken_mode: bool) -> (String, bool) {
    if !spoken_mode
        && is_code_linkable(code)
        && let Ok(fragment) = link_fragment(host, token, Some(code))
    {
        return (fragment, true);
    }
    (format!("{host}/{token}"), false)
}

/// Where the initiator's candidate DERP servers come from. Only
/// [`Servers::Public`] and [`Servers::Map`] fetch anything before the
/// probe; a host is opened as it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Servers {
    /// The deployment's map: tailcat's public servers.
    Public,
    /// A DERP map at this URL.
    Map(String),
    /// One DERP server at this host.
    Host(String),
}

/// Which STUN server this browser asks for its public address. Each names
/// one entry of the deployment's `stun` list, by position; each person
/// chooses their own, since STUN only ever sees the address of the browser
/// that asks.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Stun {
    /// The default: the one public STUN server documented as free for
    /// anyone's use.
    #[default]
    Cloudflare,
    Nextcloud,
    Stunprotocol,
}

impl Stun {
    fn position(self) -> usize {
        match self {
            Stun::Cloudflare => 0,
            Stun::Nextcloud => 1,
            Stun::Stunprotocol => 2,
        }
    }
}

/// The deployment one run uses: its chosen STUN server alone, or none when
/// the deployment lists no server at that position.
pub fn stun_for(deployment: &Deployment, stun: Stun) -> Deployment {
    let mut run = deployment.clone();
    run.ice.stun_urls = deployment
        .ice
        .stun_urls
        .get(stun.position())
        .cloned()
        .into_iter()
        .collect();
    run
}

/// What the create form hands over.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreateChoice {
    pub role: Role,
    pub code: String,
    pub spoken_mode: bool,
    pub servers: Servers,
    pub stun: Stun,
}

/// A paid call to action: the approved sentence, linked when this
/// deployment has somewhere to send it.
#[component]
pub fn PaidLine(text: &'static str, paid_url: Option<String>) -> impl IntoView {
    match paid_url {
        Some(url) => view! { <p class="hint"><a href=url>{text}</a></p> }.into_any(),
        None => view! { <p class="hint">{text}</p> }.into_any(),
    }
}

/// Which kind of server source the create form has selected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ServerKind {
    Public,
    Map,
    Host,
}

/// The create form's server choice: the public servers by default, or a
/// DERP map or one DERP server of the initiator's own. The address box of
/// the selected option is required, and a host must look like one; the
/// browser's own validation says so. Type-erased, like `WordsOptions`.
#[component]
fn ServerOptions(
    kind: RwSignal<ServerKind>,
    map_url: RwSignal<String>,
    host: RwSignal<String>,
) -> impl IntoView {
    let option = move |value: ServerKind, name: &'static str, label: &'static str| {
        view! {
            <label>
                <input
                    type="radio"
                    name="servers"
                    value=name
                    prop:checked=move || kind.get() == value
                    on:change=move |_| kind.set(value)
                />
                {label}
            </label>
        }
    };
    view! {
        <fieldset>
            <legend>{copy::create_servers_legend()}</legend>
            {option(ServerKind::Public, "public", copy::create_servers_public())}
            {option(ServerKind::Map, "map", copy::create_servers_map())}
            <input
                type="url"
                aria-label=copy::create_servers_map()
                placeholder="https://"
                prop:required=move || kind.get() == ServerKind::Map
                prop:disabled=move || kind.get() != ServerKind::Map
                prop:value=move || map_url.get()
                on:input=move |ev| map_url.set(event_target_value(&ev))
            />
            {option(ServerKind::Host, "host", copy::create_servers_host())}
            <input
                type="text"
                aria-label=copy::create_servers_host()
                placeholder="derp.example.org"
                pattern="[A-Za-z0-9.\\-]+(:[0-9]{1,5})?"
                prop:required=move || kind.get() == ServerKind::Host
                prop:disabled=move || kind.get() != ServerKind::Host
                prop:value=move || host.get()
                on:input=move |ev| host.set(event_target_value(&ev))
            />
        </fieldset>
    }
    .into_any()
}

/// The STUN choice, the same on the create form and the joiner's screen.
#[component]
fn StunOptions(stun: RwSignal<Stun>) -> impl IntoView {
    let option = move |value: Stun, name: &'static str, label: &'static str| {
        view! {
            <label>
                <input
                    type="radio"
                    name="stun"
                    value=name
                    prop:checked=move || stun.get() == value
                    on:change=move |_| stun.set(value)
                />
                {label}
            </label>
        }
    };
    view! {
        <fieldset>
            <legend>{copy::create_stun_legend()}</legend>
            {option(Stun::Cloudflare, "cloudflare", copy::create_stun_cloudflare())}
            {option(Stun::Nextcloud, "nextcloud", copy::create_stun_nextcloud())}
            {option(Stun::Stunprotocol, "stunprotocol", copy::create_stun_stunprotocol())}
        </fieldset>
    }
    .into_any()
}

/// The servers the form describes, or `None` when the selected option's
/// address is missing or is no host.
fn servers_of(kind: ServerKind, map_url: &str, host: &str) -> Option<Servers> {
    match kind {
        ServerKind::Public => Some(Servers::Public),
        ServerKind::Map => {
            (!map_url.trim().is_empty()).then(|| Servers::Map(map_url.trim().to_string()))
        }
        ServerKind::Host => {
            is_server_host(host.trim()).then(|| Servers::Host(host.trim().to_string()))
        }
    }
}

/// The create screen: the choices, what pressing will share, and the press.
#[component]
pub fn CreateView(on_create: Callback<CreateChoice>, paid_url: Option<String>) -> impl IntoView {
    let role = RwSignal::new(Role::Ceiling);
    let words = words_state();
    let kind = RwSignal::new(ServerKind::Public);
    let map_url = RwSignal::new(String::new());
    let host = RwSignal::new(String::new());
    let stun = RwSignal::new(Stun::default());
    view! {
        <ScreenHeading>{copy::create_title()}</ScreenHeading>
        <form
            class="create-form"
            on:submit=move |ev| {
                ev.prevent_default();
                let Some(servers) = servers_of(
                    kind.get_untracked(),
                    &map_url.get_untracked(),
                    &host.get_untracked(),
                ) else {
                    return;
                };
                on_create.run(CreateChoice {
                    role: role.get_untracked(),
                    code: words.code.get_untracked(),
                    spoken_mode: words.spoken_mode.get_untracked(),
                    servers,
                    stun: stun.get_untracked(),
                });
            }
        >
            <RoleChoice role=role />
            <details>
                <summary>{sounding_web_copy::create_form::more_options()}</summary>
                <div class="more-options">
                    <WordsOptions
                        code=words.code
                        spoken_mode=words.spoken_mode
                        on_toggle=words.on_toggle
                    />
                    <ServerOptions kind=kind map_url=map_url host=host />
                    <StunOptions stun=stun />
                </div>
            </details>
            <p class="warning">{copy::create_disclosure()}</p>
            <button type="submit">{copy::create_submit()}</button>
        </form>
        <PaidLine text=copy::create_paid() paid_url=paid_url />
        <AboutLinks />
    }
    .into_any()
}

/// The about pages, from the create form: the walk first, then the two that
/// say it in words, as on the hosted landing.
#[component]
fn AboutLinks() -> impl IntoView {
    view! {
        <p class="hint">
            <a href=HOW>{sounding_web_copy::how_page::title()}</a>
            {sounding_web_copy::format::list_separator()}
            <a href=SECURITY>{copy::security_title()}</a>
            {sounding_web_copy::format::list_separator()}
            <a href=PRIVACY>{copy::privacy_title()}</a>
        </p>
    }
}

/// The joiner's gate: what pressing will share, and with which server
/// (`host`, from the link), with the joiner's own STUN choice under More
/// options; the press hands it over. Nothing has left this browser when
/// this renders.
#[component]
pub fn DisclosureView(
    on_consent: Callback<Stun>,
    host: String,
    paid_url: Option<String>,
) -> impl IntoView {
    let stun = RwSignal::new(Stun::default());
    view! {
        <ScreenHeading>{copy::disclosure_title()}</ScreenHeading>
        <p class="warning">{copy::disclosure_body()}</p>
        <p class="hint">{copy::disclosure_server(&host)}</p>
        <details class="joiner-options">
            <summary>{sounding_web_copy::create_form::more_options()}</summary>
            <div class="more-options">
                <StunOptions stun=stun />
            </div>
        </details>
        <button type="button" on:click=move |_| on_consent.run(stun.get_untracked())>
            {copy::disclosure_submit()}
        </button>
        <PaidLine text=copy::disclosure_paid() paid_url=paid_url />
    }
}

/// The link, while the initiator waits for someone to open it.
#[component]
pub fn LinkView(link: String, carries_code: bool) -> impl IntoView {
    announce(copy::waiting_for_joiner());
    view! {
        <ScreenHeading>{copy::link_title()}</ScreenHeading>
        <InviteLinkBox invite_url=link />
        <p class="hint">{copy::link_hint()}</p>
        {(!carries_code).then(|| view! {
            <p class="hint">{sounding_web_copy::link_page::link_omits_code()}</p>
        })}
        <p class="status">{copy::waiting_for_joiner()}</p>
    }
}

/// The receipt under a free result: there is no server to keep anything.
fn free_receipt() -> AnyView {
    view! {
        {copy::result_retention()} " " <a href=PRIVACY>{copy::privacy_title()}</a>
    }
    .into_any()
}

/// One failure: a heading, the approved hint, and the way back. The hints
/// that say a paid Sounding would have worked link there. A comparison that
/// ended mid-way reads differently for each side: only the joiner can be
/// the one who did not get an answer the other may have.
#[component]
pub fn FailureView(failure: Failure, party: Party, paid_url: Option<String>) -> impl IntoView {
    let (title, hint, paid) = match failure {
        Failure::NoPath => (copy::no_path_title(), copy::no_path_hint(), true),
        Failure::NoRelay => (copy::no_relay_title(), copy::no_relay_hint(), true),
        Failure::Left => (copy::left_title(), copy::left_hint(), false),
        Failure::Dropped => (copy::dropped_title(), copy::dropped_hint(), false),
        Failure::EndedComparing => (
            copy::ended_comparing_title(),
            if party == Party::Initiator {
                copy::ended_comparing_hint_creator()
            } else {
                sounding_web_copy::outcomes::partial_hint()
            },
            false,
        ),
        // After this side released, the other side may hold the answer:
        // the creator is told so too, never that no answer was produced.
        Failure::EndedAfterRelease => (
            copy::ended_comparing_title(),
            if party == Party::Initiator {
                sounding_web_copy::outcomes::ended_after_release_hint()
            } else {
                sounding_web_copy::outcomes::partial_hint()
            },
            false,
        ),
        Failure::Fatal => (
            sounding_web_copy::outcomes::fatal_title(),
            sounding_web_copy::outcomes::fatal_hint(),
            false,
        ),
    };
    view! {
        <ScreenHeading>{title}</ScreenHeading>
        <PaidLine text=hint paid_url=paid.then_some(paid_url).flatten() />
        <a href=RESTART class="restart">{sounding_web_copy::outcomes::restart()}</a>
    }
}

/// The running Sounding: pairing, the run's screens, or how it failed.
#[component]
pub fn SessionView(
    screen: RwSignal<FreeScreen>,
    initial_code: String,
    party: Party,
    from_link: bool,
    inputs: FreeInputs,
    /// The initiator's link, and whether it carries the words.
    #[prop(optional_no_strip)]
    link: Option<(String, bool)>,
    paid_url: Option<String>,
) -> impl IntoView {
    let code = RwSignal::new(initial_code);
    // A result arriving on the Computing screen waits for the logo's echo.
    let (shown, echo) = hold_for_echo(screen, |screen| match screen {
        FreeScreen::Run(run) => Some(run),
        _ => None,
    });
    let context = RunContext {
        code,
        from_link,
        party,
        on_confirm: Callback::new({
            let inputs = inputs.clone();
            move |contents: String| inputs.confirm_code(&contents)
        }),
        on_retry: Callback::new({
            let inputs = inputs.clone();
            move |contents: String| inputs.retry_code(&contents)
        }),
        on_submit: Callback::new(move |bound: u64| inputs.submit_bound(bound)),
        restart_href: RESTART,
        receipt: free_receipt,
        echo,
    };
    move || match shown.get() {
        FreeScreen::Pairing(PairingScreen::WaitingForJoiner) => {
            let (url, carries_code) = link.clone().unwrap_or_default();
            view! { <LinkView link=url carries_code=carries_code /> }.into_any()
        }
        FreeScreen::Pairing(PairingScreen::JoinerArrived) => {
            view! { <StatusLine text=copy::joiner_arrived() /> }.into_any()
        }
        FreeScreen::Pairing(PairingScreen::Connecting) => {
            view! { <StatusLine text=copy::connecting() /> }.into_any()
        }
        FreeScreen::Pairing(PairingScreen::StillWaiting) => {
            view! { <StatusLine text=copy::still_waiting() /> }.into_any()
        }
        FreeScreen::Run(run) => run_view(run, context),
        FreeScreen::Failed(failure) => {
            view! { <FailureView failure=failure party=party paid_url=paid_url.clone() /> }
                .into_any()
        }
    }
}

/// What a free Sounding shares (the free about/privacy/).
#[component]
pub fn PrivacyView(deployment: Option<Deployment>) -> impl IntoView {
    let (derpmap, stun, paid_url) = deployment.map_or_else(Default::default, |deployment| {
        (
            vec![deployment.derpmap],
            deployment.ice.stun_urls,
            deployment.paid_url,
        )
    });
    let list = |urls: Vec<String>| {
        urls.into_iter()
            .map(|url| view! { <li>{url}</li> })
            .collect::<Vec<_>>()
    };
    view! {
        <ScreenHeading>{copy::privacy_title()}</ScreenHeading>
        <p>{copy::privacy_one_liner()}</p>
        <ul>
            <li>{copy::privacy_other_party()}</li>
            <li>{copy::privacy_relays()}</li>
            <li>{copy::privacy_stun()}</li>
            <li>{copy::privacy_host()}</li>
            <li>{copy::privacy_forwarded()}</li>
            <li>{copy::privacy_no_server()}</li>
            <li>{copy::privacy_repeat()}</li>
        </ul>
        <h2>{sounding_web_copy::free_trace::privacy_servers()}</h2>
        <h3>{sounding_web_copy::free_trace::privacy_derpmap()}</h3>
        <ul>{list(derpmap)}</ul>
        <h3>{sounding_web_copy::free_trace::stun_heading()}</h3>
        <ul>{list(stun)}</ul>
        <PaidLine text=copy::create_paid() paid_url=paid_url />
        <a href=FROM_ABOUT class="restart">{copy::create_title()}</a>
    }
}

/// The free security model (the free about/security/): the hosted page's
/// entries where they hold for free too, free's own where it differs.
#[component]
pub fn SecurityView() -> impl IntoView {
    use sounding_web_copy::security as hosted;
    view! {
        <ScreenHeading>{copy::security_title()}</ScreenHeading>
        <p>{copy::security_intro()}</p>
        <h2>{hosted::threat_title()}</h2>
        <ul>
            <li>{hosted::threat_counterparty()}</li>
            <li>{copy::security_threat_introducers()}</li>
            <li>{copy::security_threat_network()}</li>
            <li>{hosted::threat_address()}</li>
            <li>{hosted::threat_repeat()}</li>
        </ul>
        <h2>{copy::security_words_title()}</h2>
        <p>{hosted::words_explainer()}</p>
        <p>{copy::security_honest_limitation()}</p>
        <h2>{hosted::fairness_title()}</h2>
        <p>{copy::security_fairness_explainer()}</p>
        <h2>{hosted::claims_title()}</h2>
        <ul>
            <li>{copy::security_claims_no_interception()}</li>
            <li>{hosted::claims_no_simultaneous()}</li>
            <li>{copy::security_claims_fingerprint()}</li>
        </ul>
        <a href=FROM_ABOUT class="restart">{copy::create_title()}</a>
    }
}

/// The bad-link screen: paid's words for it.
#[component]
pub fn BadLinkView() -> impl IntoView {
    view! {
        <ScreenHeading>{sounding_web_copy::respondent_app::incomplete_title()}</ScreenHeading>
        <p class="hint">{sounding_web_copy::respondent_app::incomplete_hint()}</p>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The form hands over what was chosen, and nothing when the chosen
    /// option's address is missing or is no host.
    #[test]
    fn the_server_choice_needs_its_address() {
        assert_eq!(
            servers_of(ServerKind::Public, "", ""),
            Some(Servers::Public)
        );
        assert_eq!(
            servers_of(ServerKind::Map, " https://m.example/map.json ", ""),
            Some(Servers::Map("https://m.example/map.json".into()))
        );
        assert_eq!(servers_of(ServerKind::Map, "  ", "h.example"), None);
        assert_eq!(
            servers_of(ServerKind::Host, "", " derp.example.org:8443 "),
            Some(Servers::Host("derp.example.org:8443".into()))
        );
        assert_eq!(servers_of(ServerKind::Host, "https://m", ""), None);
        assert_eq!(
            servers_of(ServerKind::Host, "", "wss://h.example/derp"),
            None
        );
    }

    fn deployment(stun: &[&str]) -> Deployment {
        let stun = stun
            .iter()
            .map(|url| format!("\"{url}\""))
            .collect::<Vec<_>>()
            .join(",");
        Deployment::from_json(&format!(
            r#"{{"derpmap": "https://m/derpmap.json", "stun": [{stun}]}}"#
        ))
        .expect("a deployment")
    }

    /// Each STUN choice is exactly one of the deployment's servers, by
    /// position, and Cloudflare's (the first) is the default; nothing else
    /// about the deployment changes.
    #[test]
    fn each_stun_choice_is_one_server_from_the_deployment() {
        assert_eq!(Stun::default(), Stun::Cloudflare);
        let listed = deployment(&["stun:c", "stun:n", "stun:s"]);
        for (stun, url) in [
            (Stun::Cloudflare, "stun:c"),
            (Stun::Nextcloud, "stun:n"),
            (Stun::Stunprotocol, "stun:s"),
        ] {
            let run = stun_for(&listed, stun);
            assert_eq!(run.ice.stun_urls, vec![url.to_string()], "{stun:?}");
            assert_eq!(run.derpmap, listed.derpmap);
        }
        // A deployment that lists fewer servers asks none for a missing one,
        // rather than one the person did not choose.
        let short = deployment(&["stun:c"]);
        assert!(
            stun_for(&short, Stun::Stunprotocol)
                .ice
                .stun_urls
                .is_empty()
        );
    }

    /// The page's own config lists the servers in the order the choices
    /// name them, so a label never sends the address to another company.
    #[test]
    fn the_page_lists_its_stun_servers_in_the_choices_order() {
        let html = include_str!("../index.html");
        let open = r#"<script type="application/json" id="deployment">"#;
        let start = html.find(open).expect("the deployment config") + open.len();
        let end = start + html[start..].find("</script>").expect("its end");
        let listed = Deployment::from_json(&html[start..end]).expect("a deployment");
        assert_eq!(
            listed.ice.stun_urls,
            vec![
                "stun:stun.cloudflare.com:3478",
                "stun:stun.nextcloud.com:443",
                "stun:stunserver2025.stunprotocol.org:3478",
            ]
        );
        for (stun, url) in [
            (Stun::Cloudflare, "stun:stun.cloudflare.com:3478"),
            (Stun::Nextcloud, "stun:stun.nextcloud.com:443"),
            (
                Stun::Stunprotocol,
                "stun:stunserver2025.stunprotocol.org:3478",
            ),
        ] {
            assert_eq!(stun_for(&listed, stun).ice.stun_urls, vec![url]);
        }
    }
}
