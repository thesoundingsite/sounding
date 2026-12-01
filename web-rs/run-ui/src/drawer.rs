//! The "behind the curtain" trace drawer (the shipped CSS is the spec for
//! its markup and class names): collapsed by default behind the "show me
//! what's happening" disclosure, wire-frame rows with phase headers, the
//! coalesced preprocessing burst, italic local-narration lines,
//! click-to-expand hex detail with the two-layer peel and its byte
//! arithmetic, and the tally panels. Presentation only: it reads nothing
//! but the trace records, so it stays orthogonal to the session.
//!
//! Hard constraint this file must never violate: nothing rendered here
//! may show more than the bounded 32-byte prefix the bus already
//! enforces, and a prefix is only ever decoded as hex.

use std::collections::HashSet;

use leptos::prelude::*;
use sounding_protocol_core::{ENVELOPE_HEADER_BYTES, FIRST_SEALED_SEQ, SEAL_OVERHEAD_BYTES};
use sounding_web_run::trace::{TraceDir, TraceRecord};

use crate::format::{fmt_bytes, format_grouped};
use crate::trace_view::{
    DisplayRow, WireRow, derive_display_rows, fmt_t, hex, row_group_key, tally_totals,
};

/// The drawer's disclosure state, owned by the shell rather than the
/// component: the one instance outside the screen switch keeps
/// its expanded state — and its open rows — across screen transitions,
/// however Leptos rebuilds the view between them.
#[derive(Clone, Copy)]
pub struct TraceDrawerState {
    expanded: RwSignal<bool>,
    open_rows: RwSignal<HashSet<usize>>,
}

impl TraceDrawerState {
    /// Collapsed, nothing open — the product's only starting state.
    pub fn new() -> TraceDrawerState {
        TraceDrawerState {
            expanded: RwSignal::new(false),
            open_rows: RwSignal::new(HashSet::new()),
        }
    }

    /// The render tests' escape hatch;
    /// the product always starts collapsed.
    pub fn expanded_for_tests() -> TraceDrawerState {
        let state = TraceDrawerState::new();
        state.expanded.set(true);
        state
    }

    /// The render tests' other escape hatch: rows already clicked open,
    /// so the ssr pass can pin the peel's static rendering.
    pub fn with_open_rows_for_tests(self, indexes: impl IntoIterator<Item = usize>) -> Self {
        self.open_rows.set(indexes.into_iter().collect());
        self
    }
}

impl Default for TraceDrawerState {
    fn default() -> TraceDrawerState {
        TraceDrawerState::new()
    }
}

/// The words that say who carried the frames: the only part of the drawer
/// that differs by pipe. Paid's are [`PipeWords::relay`].
#[derive(Clone, Copy)]
pub struct PipeWords {
    pub transport: fn() -> &'static str,
    pub dir_ctl_send: fn() -> &'static str,
    pub dir_ctl_recv: fn() -> &'static str,
    pub control_note: fn() -> &'static str,
    pub layer0: fn(u64, u64, u64) -> String,
    pub layer1_tag: fn() -> &'static str,
    pub layer1: fn(&str) -> String,
    pub tally_seen_title: fn() -> &'static str,
    /// The seen box's lines, from the frame count and the formatted size.
    pub tally_seen: fn(u64, &str) -> Vec<String>,
    pub tally_never_title: fn() -> &'static str,
}

impl PipeWords {
    /// The paid run's words: every frame crossed our relay.
    pub fn relay() -> PipeWords {
        use sounding_web_copy::trace as copy;
        PipeWords {
            transport: copy::transport_relay,
            dir_ctl_send: copy::dir_ctl_send,
            dir_ctl_recv: copy::dir_ctl_recv,
            control_note: copy::control_note,
            layer0: copy::layer0,
            layer1_tag: copy::layer1_tag,
            layer1: copy::layer1,
            tally_seen_title: copy::tally_seen_title,
            tally_seen: |frames, bytes| {
                vec![
                    copy::tally_seen_frames(frames, bytes),
                    copy::tally_seen_meta().to_string(),
                    copy::tally_seen_tokens().to_string(),
                ]
            },
            tally_never_title: copy::tally_never_title,
        }
    }
}

/// Header text for a phase group; an unknown key falls back to itself
/// (`phaseHeaderLabel`).
fn phase_header_label(key: &str) -> String {
    match key {
        "handshake" => sounding_web_copy::trace::phase_handshake().to_string(),
        "check" => sounding_web_copy::trace::phase_check().to_string(),
        "fpre" => sounding_web_copy::trace::phase_fpre().to_string(),
        "input" => sounding_web_copy::trace::phase_input().to_string(),
        "output" => sounding_web_copy::trace::phase_output().to_string(),
        "engine" => sounding_web_copy::trace::phase_engine().to_string(),
        other => other.to_string(),
    }
}

fn dir_glyph(dir: TraceDir) -> String {
    match dir {
        TraceDir::Send => sounding_web_copy::trace::dir_send().to_string(),
        TraceDir::Recv => sounding_web_copy::trace::dir_recv().to_string(),
    }
}

/// The click-open detail under a wire row (`WireDetail`): the one-layer
/// handshake story below `FIRST_SEALED_SEQ`, the two-layer peel with
/// its byte arithmetic above it.
fn wire_detail(row: &WireRow, words: PipeWords) -> AnyView {
    if row.seq < FIRST_SEALED_SEQ {
        let ellipsis = if row.bytes > row.prefix.len() {
            " …"
        } else {
            ""
        };
        return view! {
            <div class="trace-detail">
                <div class="trace-k">
                    {sounding_web_copy::trace::handshake_detail(row.seq, &fmt_bytes(row.bytes), FIRST_SEALED_SEQ)}
                </div>
                <div class="trace-hex">{hex(&row.prefix)}{ellipsis}</div>
            </div>
        }
        .into_any();
    }
    let plain_len = row
        .engine
        .as_ref()
        .map(|e| e.plain_len)
        .unwrap_or_else(|| row.bytes.saturating_sub(SEAL_OVERHEAD_BYTES));
    let from = match row.dir {
        TraceDir::Send => 0,
        TraceDir::Recv => 1,
    };
    let ellipsis = if row.bytes > row.prefix.len() {
        " …"
    } else {
        ""
    };
    let engine = row.engine.as_ref().map(|engine| {
        let inner_ellipsis = if engine.plain_len > engine.prefix.len() {
            " …"
        } else {
            ""
        };
        view! {
            <div class="trace-layer trace-layer-innermost">
                <span class="trace-tag">{sounding_web_copy::trace::layer2_tag()}</span>
                " "
                {sounding_web_copy::trace::layer2(&engine.phase, &format_grouped(plain_len as u64), SEAL_OVERHEAD_BYTES as u64)}
            </div>
            <div class="trace-hex">{hex(&engine.prefix)}{inner_ellipsis}</div>
        }
    });
    view! {
        <div class="trace-detail">
            <div class="trace-layer">
                <span class="trace-tag">{sounding_web_copy::trace::layer0_tag()}</span>
                " "
                {(words.layer0)(row.seq, from, ENVELOPE_HEADER_BYTES as u64)}
            </div>
            <div class="trace-layer">
                <span class="trace-tag">{(words.layer1_tag)()}</span>
                " "
                {(words.layer1)(&sounding_web_copy::format::bytes(&format_grouped(row.bytes as u64)))}
            </div>
            <div class="trace-hex">{hex(&row.prefix)}{ellipsis}</div>
            {engine}
        </div>
    }
    .into_any()
}

/// One display row plus, when it changed, its phase header — the log's
/// per-row rendering, with open state keyed by row index. A row that
/// opens is a `<button>` carrying its open state (`aria-expanded`), so
/// the keyboard and the screen reader reach it; the local-narration and
/// control rows have nothing to open and stay plain rows.
fn row_view(
    index: usize,
    row: &DisplayRow,
    origin_ms: f64,
    open_rows: RwSignal<HashSet<usize>>,
    words: PipeWords,
) -> AnyView {
    let open = open_rows.get_untracked().contains(&index);
    let toggle = move |_| {
        open_rows.update(|open| {
            if !open.insert(index) {
                open.remove(&index);
            }
        });
    };
    match row {
        DisplayRow::Wire(wire) => {
            let label = wire
                .engine
                .as_ref()
                .map(|e| e.phase.clone())
                .unwrap_or_else(|| {
                    if wire.seq < FIRST_SEALED_SEQ {
                        sounding_web_copy::trace::handshake_frame().to_string()
                    } else {
                        sounding_web_copy::trace::sealed_frame().to_string()
                    }
                });
            let dir_class = match wire.dir {
                TraceDir::Send => "trace-dir trace-dir-send",
                TraceDir::Recv => "trace-dir trace-dir-recv",
            };
            let detail = open.then(|| wire_detail(wire, words));
            view! {
                <button
                    type="button"
                    class="trace-row trace-row-clickable"
                    aria-expanded=if open { "true" } else { "false" }
                    on:click=toggle
                >
                    <span class="trace-t">{fmt_t(wire.t_ms, origin_ms)}</span>
                    <span class=dir_class>{dir_glyph(wire.dir)}</span>
                    <span class="trace-label">{label}</span>
                    <span class="trace-size">{fmt_bytes(wire.bytes)}</span>
                </button>
                {detail}
            }
            .into_any()
        }
        DisplayRow::Burst {
            t_ms,
            phase,
            count,
            total_bytes,
        } => {
            let cells = (*count).min(10);
            let detail = open.then(|| {
                view! {
                    <div class="trace-detail">
                        <div class="trace-k">
                            {sounding_web_copy::trace::burst_detail(*count as u64, &fmt_bytes(*total_bytes))}
                        </div>
                        <div class="trace-prose">{sounding_web_copy::trace::burst_prose()}</div>
                    </div>
                }
            });
            view! {
                <button
                    type="button"
                    class="trace-row trace-row-clickable"
                    aria-expanded=if open { "true" } else { "false" }
                    on:click=toggle
                >
                    <span class="trace-t">{fmt_t(*t_ms, origin_ms)}</span>
                    <span class="trace-dir trace-dir-ctl">{sounding_web_copy::trace::dir_both()}</span>
                    <span class="trace-label">
                        {sounding_web_copy::trace::burst_row_label(phase)}
                        " "
                        <span class="trace-bar">{"▰".repeat(cells)}</span>
                        " "
                        <span class="trace-note">
                            {sounding_web_copy::trace::burst_label(*count as u64, &fmt_bytes(*total_bytes))}
                        </span>
                    </span>
                    <span class="trace-size">{fmt_bytes(*total_bytes)}</span>
                </button>
                {detail}
            }
            .into_any()
        }
        DisplayRow::Local { label, .. } => view! {
            <div class="trace-row trace-row-local">
                <span class="trace-t"></span>
                <span class="trace-dir"></span>
                <span class="trace-label">{*label}</span>
                <span class="trace-size"></span>
            </div>
        }
        .into_any(),
        DisplayRow::Control { dir, t_ms, kind } => {
            let glyph = match dir {
                TraceDir::Send => (words.dir_ctl_send)(),
                TraceDir::Recv => (words.dir_ctl_recv)(),
            };
            view! {
                <div class="trace-row">
                    <span class="trace-t">{fmt_t(*t_ms, origin_ms)}</span>
                    <span class="trace-dir trace-dir-ctl">{glyph}</span>
                    <span class="trace-label">
                        {kind.clone()}
                        <span class="trace-note">{(words.control_note)()}</span>
                    </span>
                    <span class="trace-size"></span>
                </div>
            }
            .into_any()
        }
    }
}

/// The log (`TraceLog`): every display row, a `trace-phase` header wherever the
/// group key changes. A `role="log"` kept quiet (`aria-live="off"`): Computing
/// pushes hundreds of rows, and a screen reader must not read each one; the
/// rows that open are buttons, so the log is walked on request instead.
fn trace_log(
    rows: &[DisplayRow],
    origin_ms: f64,
    open_rows: RwSignal<HashSet<usize>>,
    words: PipeWords,
) -> AnyView {
    let mut last_group_key: Option<String> = None;
    let entries: Vec<AnyView> = rows
        .iter()
        .enumerate()
        .map(|(index, row)| {
            let group_key = row_group_key(row).map(str::to_string);
            let header = match &group_key {
                Some(key) if last_group_key.as_ref() != Some(key) => Some(view! {
                    <div class="trace-phase">{phase_header_label(key)}</div>
                }),
                _ => None,
            };
            if group_key.is_some() {
                last_group_key = group_key;
            }
            view! {
                <div>
                    {header}
                    {row_view(index, row, origin_ms, open_rows, words)}
                </div>
            }
            .into_any()
        })
        .collect();
    view! { <div class="trace-log" role="log" aria-live="off">{entries}</div> }.into_any()
}

/// The tally panels (`Tally`): every frame crossed the pipe, so the seen
/// box counts them all — the honest-copy rule.
fn tally(rows: &[DisplayRow], words: PipeWords) -> AnyView {
    let (frames, bytes) = tally_totals(rows);
    view! {
        <div class="trace-tally">
            <div class="trace-tally-box">
                <h3>{(words.tally_seen_title)()}</h3>
                <ul>
                    {(words.tally_seen)(frames as u64, &fmt_bytes(bytes))
                        .into_iter()
                        .map(|line| view! { <li>{line}</li> })
                        .collect::<Vec<_>>()}
                </ul>
            </div>
            <div class="trace-tally-box">
                <h3>{(words.tally_never_title)()}</h3>
                <ul>
                    <li class="trace-never">{sounding_web_copy::trace::tally_never_bound()}</li>
                    <li class="trace-never">{sounding_web_copy::trace::tally_never_code()}</li>
                    <li class="trace-never">{sounding_web_copy::trace::tally_never_result()}</li>
                </ul>
            </div>
        </div>
    }
    .into_any()
}

/// The "show me what's happening" disclosure (`ProtocolTrace`).
/// Collapsed by default and never auto-expanding — arriving records
/// change nothing until a human opens it; expanding renders whatever
/// the records already hold, nothing replayed, nothing fetched.
#[component]
pub fn ProtocolTrace(
    /// The bus's current contents — in the app a derived signal over
    /// the version counter; in the render tests a stored snapshot.
    records: Signal<Vec<TraceRecord>>,
    state: TraceDrawerState,
    words: PipeWords,
    /// Anything the pipe adds above the log: the free page's connection
    /// report.
    #[prop(optional)]
    above_log: Option<ViewFn>,
) -> impl IntoView {
    let expanded = state.expanded;
    let open_rows = state.open_rows;
    view! {
        <div class="trace-drawer">
            <button
                type="button"
                class="trace-toggle"
                aria-expanded=move || if expanded.get() { "true" } else { "false" }
                on:click=move |_| expanded.update(|v| *v = !*v)
            >
                <span class="trace-caret" aria-hidden="true">
                    {move || if expanded.get() { "▾" } else { "▸" }}
                </span>
                {move || if expanded.get() {
                    sounding_web_copy::trace::hide()
                } else {
                    sounding_web_copy::trace::show()
                }}
            </button>
            {move || {
                expanded.get().then(|| {
                    let records = records.get();
                    let origin_ms = records.first().map(TraceRecord::t_ms).unwrap_or(0.0);
                    let rows = derive_display_rows(&records);
                    // open_rows read here so a row toggle re-renders the log.
                    open_rows.track();
                    view! {
                        <p class="hint trace-hint">{sounding_web_copy::trace::hint()}</p>
                        <p class="hint trace-hint">{(words.transport)()}</p>
                        {above_log.as_ref().map(ViewFn::run)}
                        {trace_log(&rows, origin_ms, open_rows, words)}
                        {tally(&rows, words)}
                    }
                })
            }}
        </div>
    }
}
