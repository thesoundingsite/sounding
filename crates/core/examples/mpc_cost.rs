//! Measurement only: what one Sounding's polytune run costs with the pinned
//! comparison circuit versus the hand-written carry chain (`and_count.rs`),
//! in bytes on the wire per phase and wall-clock time, both parties in one
//! process over an in-memory channel.
//!
//! The bytes are polytune's own frames, before `SealedTransport`'s fixed
//! per-frame overhead; the handshake is not included (it does not depend on
//! the circuit). Each run's output is also checked against `>=`, so this is
//! the alternative circuit's first end-to-end run through the real protocol.
//!
//! ```text
//! cargo run -q --release -p sounding-core --example mpc_cost --locked
//! ```

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use polytune::{
    channel::Channel,
    garble_lang::{GarbleProgram, literal::Literal, token::UnsignedNumType},
    mpc,
};
use sounding_core::{CircuitVariant, ComparisonCircuit, engine::compile_circuit};
use tokio::sync::{
    Mutex,
    mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel},
};

/// Made-up (ceiling, floor) pairs: ties, both orders, the domain edges.
const PAIRS: &[(u64, u64)] = &[
    (120_000, 95_000),
    (95_000, 120_000),
    (5, 5),
    (1, 1_000_000_000),
    (1_000_000_000, 1),
    (u64::MAX, 0),
    (0, u64::MAX),
    (u64::MAX, u64::MAX),
];
/// The same, with the u32 circuit's own edges in place of u64's.
const PAIRS_U32: &[(u64, u64)] = &[
    (120_000, 95_000),
    (95_000, 120_000),
    (5, 5),
    (1, 1_000_000_000),
    (1_000_000_000, 1),
    (u32::MAX as u64, 0),
    (0, u32::MAX as u64),
    (u32::MAX as u64, u32::MAX as u64),
];

/// One party's end of an in-memory pipe, counting what it sends per phase.
struct CountingChannel {
    to_peer: UnboundedSender<Vec<u8>>,
    from_peer: Mutex<UnboundedReceiver<Vec<u8>>>,
    sent: RefCell<BTreeMap<String, (usize, usize)>>,
}

impl Channel for CountingChannel {
    type SendError = String;
    type RecvError = String;

    async fn send_bytes_to(&self, _: usize, data: Vec<u8>, phase: &str) -> Result<(), String> {
        let mut sent = self.sent.borrow_mut();
        let entry = sent.entry(phase.to_string()).or_default();
        entry.0 += 1;
        entry.1 += data.len();
        self.to_peer.send(data).map_err(|_| "peer gone".to_string())
    }

    async fn recv_bytes_from(&self, _: usize, _: &str) -> Result<Vec<u8>, String> {
        self.from_peer
            .lock()
            .await
            .recv()
            .await
            .ok_or_else(|| "peer gone".to_string())
    }
}

fn pair() -> (CountingChannel, CountingChannel) {
    let (a_tx, a_rx) = unbounded_channel();
    let (b_tx, b_rx) = unbounded_channel();
    let end = |to_peer, from_peer| CountingChannel {
        to_peer,
        from_peer: Mutex::new(from_peer),
        sent: RefCell::default(),
    };
    (end(a_tx, b_rx), end(b_tx, a_rx))
}

struct Run {
    elapsed: Duration,
    /// Per phase: (frames, bytes), both parties' sends summed.
    sent: BTreeMap<String, (usize, usize)>,
}

/// One full run, the engine's shape: party 0 evaluates, both learn the bit.
async fn run(prg: &GarbleProgram, ty: UnsignedNumType, ceiling: u64, floor: u64) -> Run {
    let circuit = prg.circuit.unwrap_register_ref();
    let bits = |party, bound| {
        prg.literal_arg(party, Literal::NumUnsigned(bound, ty))
            .expect("the literal fits the input type")
            .as_bits()
    };
    let (in0, in1) = (bits(0, ceiling), bits(1, floor));
    let (ch0, ch1) = pair();
    let start = Instant::now();
    let (out0, out1) = tokio::join!(
        mpc(&ch0, circuit, &in0, 0, 0, &[0, 1], None),
        mpc(&ch1, circuit, &in1, 0, 1, &[0, 1], None),
    );
    let elapsed = start.elapsed();
    for out in [out0, out1] {
        let out = out.expect("the run completes");
        let got = matches!(prg.parse_output(&out), Ok(Literal::True));
        assert_eq!(got, ceiling >= floor, "wrong bit on ({ceiling}, {floor})");
    }
    let mut sent = ch0.sent.into_inner();
    for (phase, (frames, bytes)) in ch1.sent.into_inner() {
        let entry = sent.entry(phase).or_default();
        entry.0 += frames;
        entry.1 += bytes;
    }
    Run { elapsed, sent }
}

#[tokio::main(flavor = "current_thread")]
async fn main() {
    // Every circuit compiled into the client, ceiling-first, compiled by the
    // engine itself.
    let candidates: Vec<_> = ComparisonCircuit::ALL
        .iter()
        .map(|&c| {
            let prg = compile_circuit(c, CircuitVariant::CeilingFirst)
                .expect("a pinned circuit compiles");
            let (ty, pairs) = if c.bound_bits() == 64 {
                (UnsignedNumType::U64, PAIRS)
            } else {
                (UnsignedNumType::U32, PAIRS_U32)
            };
            (format!("{c:?}"), prg, ty, pairs)
        })
        .collect();
    for (name, prg, ty, pairs) in &candidates {
        let circuit = prg.circuit.unwrap_register_ref();
        let mut times = Vec::new();
        let mut first: Option<BTreeMap<String, (usize, usize)>> = None;
        for (case, &(ceiling, floor)) in pairs.iter().enumerate() {
            let r = run(prg, *ty, ceiling, floor).await;
            times.push(r.elapsed);
            match &first {
                None => first = Some(r.sent),
                // Traffic must not depend on the inputs; say so if it does.
                Some(f) if *f != r.sent => {
                    println!("  NOTE: traffic differs on case {case}")
                }
                Some(_) => {}
            }
        }
        times.sort();
        let sent = first.expect("at least one pair");
        let (frames, bytes) = sent
            .values()
            .fold((0, 0), |(f, b), &(fr, by)| (f + fr, b + by));
        println!(
            "\n## {name}: {} AND, {} instructions, {} correct runs",
            circuit.and_ops,
            circuit.insts.len(),
            pairs.len()
        );
        println!(
            "time per run: median {:.1} ms, min {:.1} ms, max {:.1} ms",
            times[times.len() / 2].as_secs_f64() * 1e3,
            times[0].as_secs_f64() * 1e3,
            times[times.len() - 1].as_secs_f64() * 1e3
        );
        println!("total: {frames} frames, {bytes} bytes (both directions)");
        println!("| phase | frames | bytes |\n|---|---|---|");
        for (phase, (f, b)) in &sent {
            println!("| {phase} | {f} | {b} |");
        }
    }
}
