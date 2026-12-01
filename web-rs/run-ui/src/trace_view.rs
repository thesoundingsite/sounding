//! The trace drawer's display pipeline — its pairing, narration and
//! burst-coalescing rules: pair sealed wire frames with their engine events by
//! the per-direction index rule, insert the three local-narration lines at the
//! stream's own phase transitions (never from screen state — the drawer stays
//! orthogonal to the session), and coalesce same-group stretches with the
//! by-size standout pull-out. Pure and total: safe to recompute on every
//! version bump of the bus.

use sounding_protocol_core::FIRST_SEALED_SEQ;
use sounding_web_run::trace::{CIRCUIT_CHECK_PHASE, HANDSHAKE_PHASE, TraceDir, TraceRecord};

/// A same-group run this long or longer coalesces into one burst row.
pub const BURST_COALESCE_THRESHOLD: usize = 4;
/// Within a run, a frame at least this many times the rest's average
/// size is pulled out as its own row — the "preprocessed gates" beat,
/// found by size rather than position (a real run puts it second to
/// last in its stretch).
pub const BURST_STANDOUT_RATIO: f64 = 4.0;

/// The three local narration lines: this module derives *when* each
/// appears (the passes below); the words are the catalog's
/// `trace-narration-*` entries.
pub use sounding_web_copy::trace::{narration_input, narration_output, narration_sealed};

/// Polytune's 24 labels, grouped into the three sections the drawer
/// narrates, in order of first appearance. An unrecognized label is its
/// own group: the honest fallback, a heading with whatever the engine
/// called itself.
pub fn trace_phase_group(phase: &str) -> &str {
    match phase {
        "RNG comm" | "RNG ver" | "CO_OT_s" | "CO_OT_r" | "CO_OT_c0c1" | "ALSZ_OT_setup"
        | "KOS_OT_x_t0_t1" | "KOS_OT_corr" | "fabitn" | "fashare comm" | "fashare ver"
        | "fashare di_bi" | "haand" | "flaand" | "flaand comm" | "flaand hash" | "dvalue"
        | "faand" | "preprocessed gates" | "wire shares" => "fpre",
        "masked inputs" | "labels" => "input",
        "output wire shares" | "lambda" => "output",
        // The engine's own frame, before polytune's.
        CIRCUIT_CHECK_PHASE => "check",
        other => other,
    }
}

/// The engine's half of a paired wire row.
#[derive(Debug, Clone, PartialEq)]
pub struct EngineDetail {
    pub phase: String,
    pub plain_len: usize,
    pub prefix: Vec<u8>,
}

/// One wire frame as the drawer renders it, its engine event attached
/// when the pairing rule found one.
#[derive(Debug, Clone, PartialEq)]
pub struct WireRow {
    pub dir: TraceDir,
    pub t_ms: f64,
    pub seq: u64,
    pub bytes: usize,
    pub prefix: Vec<u8>,
    pub engine: Option<EngineDetail>,
}

/// One rendered row.
#[derive(Debug, Clone, PartialEq)]
pub enum DisplayRow {
    Wire(WireRow),
    Control {
        dir: TraceDir,
        t_ms: f64,
        kind: String,
    },
    Local {
        t_ms: f64,
        label: &'static str,
    },
    Burst {
        t_ms: f64,
        phase: String,
        count: usize,
        total_bytes: usize,
    },
}

impl DisplayRow {
    fn t_ms(&self) -> f64 {
        match self {
            DisplayRow::Wire(w) => w.t_ms,
            DisplayRow::Control { t_ms, .. }
            | DisplayRow::Local { t_ms, .. }
            | DisplayRow::Burst { t_ms, .. } => *t_ms,
        }
    }
}

/// Pairs sealed wire frames with their engine events by the frozen
/// rule: sealed envelope seq = inner frame index + `FIRST_SEALED_SEQ`,
/// per direction, no ids. The engine's own handshake events (the two
/// below `FIRST_SEALED_SEQ` each way, phase [`HANDSHAKE_PHASE`]) are
/// skipped — they travel whole and have no peel to show, and counting
/// them would shift every sealed frame's index by two. A pure
/// re-derivation over the whole buffer, so it self-heals whichever of
/// a pair the bus received first.
pub fn pair_trace_events(records: &[TraceRecord]) -> Vec<DisplayRow> {
    let engine_for = |wanted: TraceDir| -> Vec<EngineDetail> {
        records
            .iter()
            .filter_map(|r| match r {
                TraceRecord::Engine {
                    dir,
                    phase,
                    plain_len,
                    prefix,
                    ..
                } if *dir == wanted && phase != HANDSHAKE_PHASE => Some(EngineDetail {
                    phase: phase.clone(),
                    plain_len: *plain_len,
                    prefix: prefix.clone(),
                }),
                _ => None,
            })
            .collect()
    };
    let engine_send = engine_for(TraceDir::Send);
    let engine_recv = engine_for(TraceDir::Recv);

    let mut rows = Vec::new();
    for record in records {
        match record {
            TraceRecord::Engine { .. } => {} // attaches to its wire row; no row of its own
            TraceRecord::Control { dir, t_ms, kind } => rows.push(DisplayRow::Control {
                dir: *dir,
                t_ms: *t_ms,
                kind: kind.clone(),
            }),
            TraceRecord::Wire {
                dir,
                t_ms,
                seq,
                bytes,
                prefix,
            } => {
                let by_dir = match dir {
                    TraceDir::Send => &engine_send,
                    TraceDir::Recv => &engine_recv,
                };
                let engine = seq
                    .checked_sub(FIRST_SEALED_SEQ)
                    .and_then(|index| by_dir.get(index as usize).cloned());
                rows.push(DisplayRow::Wire(WireRow {
                    dir: *dir,
                    t_ms: *t_ms,
                    seq: *seq,
                    bytes: *bytes,
                    prefix: prefix.clone(),
                    engine,
                }));
            }
        }
    }
    rows
}

/// The narration pass: the sealed line at the handshake→sealed
/// transition, the input line at the first input-group frame, the
/// output line appended once any output-group frame was seen — derived
/// purely from the stream's own transitions.
fn insert_narration(rows: Vec<DisplayRow>) -> Vec<DisplayRow> {
    let mut out = Vec::with_capacity(rows.len());
    let mut saw_handshake_frame = false;
    let mut announced_sealed = false;
    let mut announced_input = false;
    let mut saw_output_frame = false;
    for row in rows {
        if let DisplayRow::Wire(wire) = &row {
            if wire.seq < FIRST_SEALED_SEQ {
                saw_handshake_frame = true;
            } else {
                if saw_handshake_frame && !announced_sealed {
                    out.push(DisplayRow::Local {
                        t_ms: wire.t_ms,
                        label: narration_sealed(),
                    });
                    announced_sealed = true;
                }
                let group = wire.engine.as_ref().map(|e| trace_phase_group(&e.phase));
                if group == Some("input") && !announced_input {
                    out.push(DisplayRow::Local {
                        t_ms: wire.t_ms,
                        label: narration_input(),
                    });
                    announced_input = true;
                }
                if group == Some("output") {
                    saw_output_frame = true;
                }
            }
        }
        out.push(row);
    }
    if saw_output_frame {
        out.push(DisplayRow::Local {
            t_ms: out.last().map(DisplayRow::t_ms).unwrap_or(0.0),
            label: narration_output(),
        });
    }
    out
}

/// The coalescing pass: consecutive paired wire rows of one group
/// gather into a run; a run at the threshold coalesces, with the
/// by-size standout pulled out as its own row when one frame dwarfs
/// the rest. A stretch of one renders as itself.
fn coalesce_bursts(rows: Vec<DisplayRow>, threshold: usize) -> Vec<DisplayRow> {
    let mut out: Vec<DisplayRow> = Vec::with_capacity(rows.len());
    let mut run: Vec<WireRow> = Vec::new();

    fn emit_segment(out: &mut Vec<DisplayRow>, segment: &[WireRow]) {
        match segment {
            [] => {}
            [one] => out.push(DisplayRow::Wire(one.clone())),
            _ => out.push(DisplayRow::Burst {
                t_ms: segment[0].t_ms,
                phase: trace_phase_group(
                    segment[0]
                        .engine
                        .as_ref()
                        .map(|e| e.phase.as_str())
                        .unwrap_or("unknown"),
                )
                .to_string(),
                count: segment.len(),
                total_bytes: segment.iter().map(|r| r.bytes).sum(),
            }),
        }
    }

    fn flush_run(out: &mut Vec<DisplayRow>, run: &mut Vec<WireRow>, threshold: usize) {
        if run.is_empty() {
            return;
        }
        if run.len() < threshold {
            out.extend(run.drain(..).map(DisplayRow::Wire));
            return;
        }
        let mut standout_at = 0;
        for (i, row) in run.iter().enumerate().skip(1) {
            if row.bytes > run[standout_at].bytes {
                standout_at = i;
            }
        }
        let rest_bytes: usize = run
            .iter()
            .enumerate()
            .filter(|(i, _)| *i != standout_at)
            .map(|(_, r)| r.bytes)
            .sum();
        let rest_avg = rest_bytes as f64 / (run.len() - 1) as f64;
        let stands_out =
            rest_avg > 0.0 && run[standout_at].bytes as f64 > rest_avg * BURST_STANDOUT_RATIO;
        if !stands_out {
            emit_segment(out, run);
        } else {
            emit_segment(out, &run[..standout_at]);
            out.push(DisplayRow::Wire(run[standout_at].clone()));
            emit_segment(out, &run[standout_at + 1..]);
        }
        run.clear();
    }

    for row in rows {
        match row {
            DisplayRow::Wire(wire) if wire.engine.is_some() => {
                let group = trace_phase_group(&wire.engine.as_ref().expect("just matched").phase);
                if let Some(first) = run.first() {
                    let running =
                        trace_phase_group(&first.engine.as_ref().expect("runs pair only").phase);
                    if running != group {
                        flush_run(&mut out, &mut run, threshold);
                    }
                }
                run.push(wire);
            }
            other => {
                flush_run(&mut out, &mut run, threshold);
                out.push(other);
            }
        }
    }
    flush_run(&mut out, &mut run, threshold);
    out
}

/// The whole pipeline over one snapshot: pair, narrate, coalesce.
pub fn derive_display_rows(records: &[TraceRecord]) -> Vec<DisplayRow> {
    coalesce_bursts(
        insert_narration(pair_trace_events(records)),
        BURST_COALESCE_THRESHOLD,
    )
}

/// Which drawer section a row heads, if it can head one: handshake below
/// `FIRST_SEALED_SEQ`, the phase group when paired, the honest `"engine"`
/// when a sealed frame has no engine event; local and control rows never
/// start a group.
pub fn row_group_key(row: &DisplayRow) -> Option<&str> {
    match row {
        DisplayRow::Wire(wire) => Some(if wire.seq < FIRST_SEALED_SEQ {
            "handshake"
        } else {
            wire.engine
                .as_ref()
                .map(|e| trace_phase_group(&e.phase))
                .unwrap_or("engine")
        }),
        DisplayRow::Burst { phase, .. } => Some(phase),
        DisplayRow::Local { .. } | DisplayRow::Control { .. } => None,
    }
}

/// Frames and bytes across wire and burst rows — the tally panels'
/// numbers.
pub fn tally_totals(rows: &[DisplayRow]) -> (usize, usize) {
    let mut frames = 0;
    let mut bytes = 0;
    for row in rows {
        match row {
            DisplayRow::Wire(wire) => {
                frames += 1;
                bytes += wire.bytes;
            }
            DisplayRow::Burst {
                count, total_bytes, ..
            } => {
                frames += count;
                bytes += total_bytes;
            }
            _ => {}
        }
    }
    (frames, bytes)
}

/// Seconds since the first record, three decimals,
/// clamped at zero.
pub fn fmt_t(t_ms: f64, origin_ms: f64) -> String {
    format!("t+{:.3}", ((t_ms - origin_ms) / 1000.0).max(0.0))
}

/// Lowercase two-digit hex, space-separated.
pub fn hex(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wire(dir: TraceDir, t_ms: f64, seq: u64, bytes: usize) -> TraceRecord {
        TraceRecord::Wire {
            dir,
            t_ms,
            seq,
            bytes,
            prefix: vec![0xAB; bytes.min(4)],
        }
    }

    fn engine(dir: TraceDir, phase: &str, plain_len: usize) -> TraceRecord {
        TraceRecord::Engine {
            dir,
            t_ms: 0.0,
            phase: phase.to_string(),
            plain_len,
            prefix: vec![0xCD; 4],
        }
    }

    fn control(dir: TraceDir, kind: &str) -> TraceRecord {
        TraceRecord::Control {
            dir,
            t_ms: 0.0,
            kind: kind.to_string(),
        }
    }

    /// The whole vocabulary maps to its three groups; an unknown label
    /// is its own group (the honest fallback).
    #[test]
    fn the_phase_groups_cover_the_vocabulary() {
        for label in ["RNG comm", "faand", "preprocessed gates", "wire shares"] {
            assert_eq!(trace_phase_group(label), "fpre", "{label}");
        }
        assert_eq!(trace_phase_group("masked inputs"), "input");
        assert_eq!(trace_phase_group("labels"), "input");
        assert_eq!(trace_phase_group("output wire shares"), "output");
        assert_eq!(trace_phase_group("lambda"), "output");
        assert_eq!(trace_phase_group(CIRCUIT_CHECK_PHASE), "check");
        assert_eq!(
            trace_phase_group("some future label"),
            "some future label",
            "unrecognized labels head their own section, never a story that may not be true"
        );
    }

    /// The pairing rule: sealed seq − FIRST_SEALED_SEQ indexes the
    /// direction's engine events with the handshake's own skipped, and
    /// it holds whichever side of a pair the bus received first.
    #[test]
    fn pairing_skips_the_handshake_and_indexes_per_direction() {
        // Send path: engine before wire. Recv path: wire before engine.
        let records = vec![
            engine(TraceDir::Send, HANDSHAKE_PHASE, 33),
            wire(TraceDir::Send, 1.0, 0, 33),
            engine(TraceDir::Recv, HANDSHAKE_PHASE, 33),
            wire(TraceDir::Recv, 2.0, 0, 33),
            engine(TraceDir::Send, "RNG comm", 100),
            wire(TraceDir::Send, 3.0, 2, 116),
            wire(TraceDir::Recv, 4.0, 2, 216),
            engine(TraceDir::Recv, "RNG ver", 200),
        ];
        let rows = pair_trace_events(&records);
        let wires: Vec<&WireRow> = rows
            .iter()
            .filter_map(|r| match r {
                DisplayRow::Wire(w) => Some(w),
                _ => None,
            })
            .collect();
        assert_eq!(wires.len(), 4);
        assert!(
            wires[0].engine.is_none() && wires[1].engine.is_none(),
            "handshake frames travel whole; no peel to show"
        );
        assert_eq!(
            wires[2].engine.as_ref().map(|e| e.phase.as_str()),
            Some("RNG comm"),
            "send seq 2 pairs with the first non-handshake send event"
        );
        assert_eq!(
            wires[3].engine.as_ref().map(|e| e.phase.as_str()),
            Some("RNG ver"),
            "recv seq 2 pairs per its own direction, later-arriving engine event included"
        );
    }

    /// A sealed frame with no engine event yet stays unpaired rather
    /// than borrowing a neighbour's.
    #[test]
    fn an_unmatched_sealed_frame_stays_unpaired() {
        let records = vec![wire(TraceDir::Send, 1.0, 5, 100)];
        let rows = pair_trace_events(&records);
        let DisplayRow::Wire(w) = &rows[0] else {
            panic!()
        };
        assert!(w.engine.is_none());
        assert_eq!(row_group_key(&rows[0]), Some("engine"));
    }

    /// Control records become their own rows, in stream position.
    #[test]
    fn control_rows_pass_through_in_order() {
        let records = vec![
            control(TraceDir::Send, "hello"),
            wire(TraceDir::Send, 1.0, 0, 33),
            control(TraceDir::Recv, "welcome"),
        ];
        let rows = pair_trace_events(&records);
        assert!(matches!(&rows[0], DisplayRow::Control { kind, .. } if kind == "hello"));
        assert!(matches!(&rows[1], DisplayRow::Wire(_)));
        assert!(matches!(&rows[2], DisplayRow::Control { kind, .. } if kind == "welcome"));
        assert_eq!(
            row_group_key(&rows[0]),
            None,
            "control rows head no section"
        );
    }

    /// A watched run's narration: the sealed line once at the
    /// handshake→sealed transition, the input line once at the first
    /// input-group frame, the output line once at the end.
    #[test]
    fn the_three_narration_lines_fire_once_each_in_place() {
        let records = vec![
            wire(TraceDir::Send, 1.0, 0, 33),
            wire(TraceDir::Recv, 2.0, 0, 33),
            engine(TraceDir::Send, "RNG comm", 100),
            wire(TraceDir::Send, 3.0, 2, 116),
            engine(TraceDir::Send, "masked inputs", 50),
            wire(TraceDir::Send, 4.0, 3, 66),
            engine(TraceDir::Send, "lambda", 20),
            wire(TraceDir::Send, 5.0, 4, 36),
        ];
        let rows = derive_display_rows(&records);
        let labels: Vec<&str> = rows
            .iter()
            .filter_map(|r| match r {
                DisplayRow::Local { label, .. } => Some(*label),
                _ => None,
            })
            .collect();
        assert_eq!(
            labels,
            vec![narration_sealed(), narration_input(), narration_output()],
            "once each, in order"
        );
        // The sealed line sits right before the first sealed frame.
        let sealed_at = rows
            .iter()
            .position(
                |r| matches!(r, DisplayRow::Local { label, .. } if *label == narration_sealed()),
            )
            .unwrap();
        assert!(
            matches!(&rows[sealed_at + 1], DisplayRow::Wire(w) if w.seq == 2),
            "narration lands at the transition, not the end"
        );
    }

    /// No output frame, no output line — a run cut short narrates only
    /// what happened.
    #[test]
    fn no_output_frame_no_output_line() {
        let records = vec![
            wire(TraceDir::Send, 1.0, 0, 33),
            engine(TraceDir::Send, "RNG comm", 100),
            wire(TraceDir::Send, 2.0, 2, 116),
        ];
        let rows = derive_display_rows(&records);
        assert!(
            !rows.iter().any(
                |r| matches!(r, DisplayRow::Local { label, .. } if *label == narration_output())
            )
        );
    }

    fn fpre_stretch(count: usize, bytes_each: usize) -> Vec<TraceRecord> {
        let mut records = Vec::new();
        for i in 0..count {
            let bytes = bytes_each;
            records.push(engine(TraceDir::Send, "fabitn", bytes - 16));
            records.push(wire(TraceDir::Send, i as f64, 2 + i as u64, bytes));
        }
        records
    }

    /// Four same-group frames coalesce into one burst row with the
    /// stretch's totals; three stay individual rows.
    #[test]
    fn a_run_coalesces_at_the_threshold_and_not_below() {
        let rows = derive_display_rows(&fpre_stretch(4, 1000));
        let bursts: Vec<_> = rows
            .iter()
            .filter_map(|r| match r {
                DisplayRow::Burst {
                    count, total_bytes, ..
                } => Some((*count, *total_bytes)),
                _ => None,
            })
            .collect();
        assert_eq!(bursts, vec![(4, 4000)]);

        let rows = derive_display_rows(&fpre_stretch(3, 1000));
        assert!(
            !rows.iter().any(|r| matches!(r, DisplayRow::Burst { .. })),
            "below the threshold every frame reads as itself"
        );
    }

    /// The standout rule: one frame dwarfing the stretch is pulled out
    /// as its own clickable row wherever it sits, the stretch either
    /// side coalescing — and a stretch of one renders as itself.
    #[test]
    fn the_standout_is_found_by_size_not_position() {
        // Six frames, the 142 KB one second to last — the real run's shape.
        let mut records = Vec::new();
        for i in 0..6usize {
            let bytes = if i == 4 { 142_908 } else { 1_000 };
            records.push(engine(TraceDir::Send, "fabitn", bytes - 16));
            records.push(wire(TraceDir::Send, i as f64, 2 + i as u64, bytes));
        }
        let rows = derive_display_rows(&records);
        let shape: Vec<String> = rows
            .iter()
            .filter_map(|r| match r {
                DisplayRow::Burst { count, .. } => Some(format!("burst:{count}")),
                DisplayRow::Wire(w) if w.seq >= 2 => Some(format!("wire:{}", w.bytes)),
                _ => None,
            })
            .collect();
        assert_eq!(
            shape,
            vec!["burst:4", "wire:142908", "wire:1000"],
            "the stretch before coalesces, the standout is its own row, the tail of one is itself"
        );
    }

    /// A uniform run has no standout — nothing sticks out fourfold.
    #[test]
    fn a_uniform_run_has_no_standout() {
        let rows = derive_display_rows(&fpre_stretch(6, 1000));
        let bursts: Vec<_> = rows
            .iter()
            .filter(|r| matches!(r, DisplayRow::Burst { .. }))
            .collect();
        assert_eq!(bursts.len(), 1, "one burst, nothing pulled out");
    }

    /// Group changes flush the run: an input-group frame after a burst
    /// starts its own story.
    #[test]
    fn a_group_change_flushes_the_run() {
        let mut records = fpre_stretch(4, 1000);
        records.push(engine(TraceDir::Send, "masked inputs", 50));
        records.push(wire(TraceDir::Send, 10.0, 6, 66));
        let rows = derive_display_rows(&records);
        let after_burst = rows
            .iter()
            .position(|r| matches!(r, DisplayRow::Burst { .. }))
            .unwrap();
        assert!(
            rows[after_burst..]
                .iter()
                .any(|r| matches!(r, DisplayRow::Wire(w)
                    if w.engine.as_ref().is_some_and(|e| e.phase == "masked inputs"))),
            "the input frame renders as its own row after the burst"
        );
    }

    /// The tally counts frames and bytes through bursts.
    #[test]
    fn the_tally_reads_through_bursts() {
        let mut records = fpre_stretch(4, 1000);
        records.push(control(TraceDir::Send, "confirmed"));
        records.insert(0, wire(TraceDir::Send, 0.5, 0, 33));
        let rows = derive_display_rows(&records);
        let (frames, bytes) = tally_totals(&rows);
        assert_eq!(
            frames, 5,
            "four coalesced + one handshake; control rows don't count"
        );
        assert_eq!(bytes, 4033);
    }

    /// The time and hex formatters (the byte bands
    /// live with the catalog-fed formatting in `format.rs`).
    #[test]
    fn the_formatters_match_their_bands() {
        assert_eq!(fmt_t(1234.5678, 1000.0), "t+0.235");
        assert_eq!(fmt_t(500.0, 1000.0), "t+0.000", "clamped at zero");
        assert_eq!(hex(&[0x00, 0xAB, 0x0F]), "00 ab 0f");
    }
}
