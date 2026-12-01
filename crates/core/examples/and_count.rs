//! Measurement only: how many AND gates do equivalent Garble sources for the
//! Sounding comparison compile to? AND gates are what polytune preprocesses
//! and garbles; XOR and NOT are free.
//!
//! Each candidate is compiled the way `engine::compile_circuit` compiles the
//! pinned source (register circuit), with garble_lang's duplicate-gate
//! optimization on (its default, what the engine runs) and off, and checked
//! against `>=` with garble_lang's own plaintext evaluator on edge cases plus
//! random pairs.
//!
//! ```text
//! cargo run -q -p sounding-core --example and_count --locked
//! ```

use polytune::garble_lang::{
    CircuitKind, CompileOptions, GarbleProgram, compile_with_options, literal::Literal,
    token::UnsignedNumType,
};
use sounding_core::{CircuitVariant, ComparisonCircuit};

const NOT_LESS: &str = "pub fn main(ceiling: u64, floor: u64) -> bool {
    !(ceiling < floor)
}";

const NOT_GREATER: &str = "pub fn main(ceiling: u64, floor: u64) -> bool {
    !(floor > ceiling)
}";

// (Getting the same carry from garble_lang's own adder would need a type wider
// than u64, and Garble has none; a u64 subtraction panics on underflow.)

/// Every circuit compiled into the client (ceiling-first), then the u64
/// rewrites that measured no better than the comparator.
fn candidates() -> Vec<(String, &'static str, usize)> {
    let mut all: Vec<_> = ComparisonCircuit::ALL
        .iter()
        .map(|&c| {
            (
                format!("{c:?}"),
                c.source(CircuitVariant::CeilingFirst),
                c.bound_bits(),
            )
        })
        .collect();
    all.push(("`!(ceiling < floor)`".into(), NOT_LESS, 64));
    all.push(("`!(floor > ceiling)`".into(), NOT_GREATER, 64));
    all
}

const EDGES: &[(u64, u64)] = &[
    (0, 0),
    (1, 0),
    (0, 1),
    (5, 5),
    (1_000, 999),
    (999, 1_000),
    (1, 1_000_000_000),
    (1_000_000_000, 1),
    (1_000_000_000, 1_000_000_000),
    (u64::MAX, u64::MAX),
    (u64::MAX, 0),
    (0, u64::MAX),
    (u64::MAX - 1, u64::MAX),
    (u64::MAX, u64::MAX - 1),
    (0x8000_0000_0000_0000, 0x7fff_ffff_ffff_ffff),
    (0x7fff_ffff_ffff_ffff, 0x8000_0000_0000_0000),
];
const RANDOM_PAIRS: usize = 5_000;

fn compile(source: &str, optimize_duplicate_gates: bool) -> Result<GarbleProgram, String> {
    compile_with_options(
        source,
        CompileOptions {
            circuit_kind: CircuitKind::Register,
            optimize_duplicate_gates,
            ..Default::default()
        },
    )
    .map_err(|e| e.prettify(source))
}

/// xorshift64*: deterministic pairs, nothing cryptographic.
fn pairs() -> impl Iterator<Item = (u64, u64)> {
    let mut s: u64 = 0x9e37_79b9_7f4a_7c15;
    let mut next = move || {
        s ^= s >> 12;
        s ^= s << 25;
        s ^= s >> 27;
        s.wrapping_mul(0x2545_f491_4f6c_dd1d)
    };
    let random = (0..RANDOM_PAIRS).map(move |i| {
        let (a, b) = (next(), next());
        // Every fourth pair shares a high prefix, so the low bits decide.
        if i % 4 == 0 {
            (a, (a & !0xffff) | (b & 0xffff))
        } else {
            (a, b)
        }
    });
    EDGES.iter().copied().chain(random)
}

/// The first disagreement with `>=`, if any, on `bits`-wide Bounds: an
/// edge near `u64::MAX` moves to the same distance below the width's own
/// maximum, and random pairs keep their low `bits`.
fn first_mismatch(prg: &GarbleProgram, bits: usize) -> Option<String> {
    let circuit = prg.circuit.unwrap_register_ref();
    let max = u64::MAX >> (64 - bits);
    let ty = if bits == 64 {
        UnsignedNumType::U64
    } else {
        UnsignedNumType::U32
    };
    let fit = |v: u64| {
        if v > max && v > u64::MAX - 16 {
            max - (u64::MAX - v)
        } else {
            v & max
        }
    };
    for (ceiling, floor) in pairs().map(|(c, f)| (fit(c), fit(f))) {
        let bits = |party, bound| {
            prg.literal_arg(party, Literal::NumUnsigned(bound, ty))
                .expect("the literal fits the input type")
                .as_bits()
        };
        let output = circuit.eval(&[bits(0, ceiling), bits(1, floor)]);
        let got = match prg.parse_output(&output) {
            Ok(Literal::True) => true,
            Ok(Literal::False) => false,
            other => return Some(format!("({ceiling}, {floor}) gave {other:?}")),
        };
        if got != (ceiling >= floor) {
            return Some(format!("({ceiling}, {floor}) gave {got}"));
        }
    }
    None
}

fn main() {
    println!("| source | dedup | AND | XOR | NOT | instructions | equivalent to >= |");
    println!("|---|---|---|---|---|---|---|");
    for (name, source, bits) in candidates() {
        for dedup in [true, false] {
            let prg = match compile(source, dedup) {
                Ok(prg) => prg,
                Err(e) => {
                    println!("| {name} | {dedup} | compile error | | | | |");
                    eprintln!("{name}: {e}");
                    continue;
                }
            };
            let circuit = prg.circuit.unwrap_register_ref();
            let (mut xor, mut not) = (0, 0);
            for inst in &circuit.insts {
                match inst.op {
                    polytune::garble_lang::register_circuit::Op::Xor(_) => xor += 1,
                    polytune::garble_lang::register_circuit::Op::Not(_) => not += 1,
                    _ => {}
                }
            }
            let verdict = match first_mismatch(&prg, bits) {
                None => format!("yes ({} pairs)", EDGES.len() + RANDOM_PAIRS),
                Some(m) => format!("NO: {m}"),
            };
            println!(
                "| {name} | {dedup} | {} | {xor} | {not} | {} | {verdict} |",
                circuit.and_ops,
                circuit.insts.len()
            );
        }
    }
}
