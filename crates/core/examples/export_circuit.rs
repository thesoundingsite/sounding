//! Writes one comparison circuit, ceiling-first and exactly as the engine
//! compiles it, as JSON for a circuit visualizer.
//!
//! The circuit is public — both parties compile the same pinned source — so
//! nothing here is secret. The test vectors carry *made-up* Bounds: each one's
//! input bits come from garble_lang's own literal encoding and its expected
//! output from garble_lang's own plaintext evaluator, so the page's evaluator
//! is checked against the compiler rather than against itself.
//!
//! The argument names a [`ComparisonCircuit`] (`Compare64`, `CarryChain64`,
//! `Compare32`, `CarryChain32`); without one it writes [`DEFAULT_CIRCUIT`].
//!
//! ```text
//! cargo run -p sounding-core --example export_circuit --locked [-- CarryChain64] > CarryChain64.json
//! ```

use polytune::garble_lang::{
    literal::Literal,
    register_circuit::{Op, Reg},
    token::UnsignedNumType,
};
use sounding_core::{CircuitVariant, ComparisonCircuit, DEFAULT_CIRCUIT, engine::compile_circuit};

/// Made-up (ceiling, floor) pairs: ties, both orders, the product's domain
/// edges and the full u64 edges.
const VECTORS: &[(u64, u64)] = &[
    (0, 0),
    (1, 0),
    (0, 1),
    (5, 5),
    (1_000, 999),
    (999, 1_000),
    (1, 1_000_000_000),
    (1_000_000_000, 1),
    (u64::MAX, u64::MAX),
    (u64::MAX, 0),
    (0, u64::MAX),
    (0x8000_0000_0000_0000, 0x7fff_ffff_ffff_ffff),
];
/// The same for the u32 circuit, with its own edges in place of u64's.
const VECTORS_U32: &[(u64, u64)] = &[
    (0, 0),
    (1, 0),
    (0, 1),
    (5, 5),
    (1_000, 999),
    (999, 1_000),
    (1, 1_000_000_000),
    (1_000_000_000, 1),
    (u32::MAX as u64, u32::MAX as u64),
    (u32::MAX as u64, 0),
    (0, u32::MAX as u64),
    (0x8000_0000, 0x7fff_ffff),
];

fn bits(bits: &[bool]) -> String {
    bits.iter().map(|&b| if b { '1' } else { '0' }).collect()
}

fn json_str(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn main() {
    let comparison = match std::env::args().nth(1) {
        None => DEFAULT_CIRCUIT,
        Some(arg) => *ComparisonCircuit::ALL
            .iter()
            .find(|c| format!("{c:?}") == arg)
            .unwrap_or_else(|| {
                panic!("unknown circuit {arg}; one of {:?}", ComparisonCircuit::ALL)
            }),
    };
    let name = format!("{comparison:?}");
    let source = comparison.source(CircuitVariant::CeilingFirst);
    let (ty, vectors) = if comparison.bound_bits() == 64 {
        (UnsignedNumType::U64, VECTORS)
    } else {
        (UnsignedNumType::U32, VECTORS_U32)
    };
    let prg =
        compile_circuit(comparison, CircuitVariant::CeilingFirst).expect("the circuit compiles");
    let circuit = prg.circuit.unwrap_register_ref();
    let r = |reg: Reg| reg.0;

    let insts: Vec<String> = circuit
        .insts
        .iter()
        .map(|inst| match inst.op {
            Op::Input(i) => format!("[\"in\",{},{},{}]", i.party, i.input, r(inst.out)),
            Op::Xor(x) => format!("[\"xor\",{},{},{}]", r(x.0), r(x.1), r(inst.out)),
            Op::And(a) => format!("[\"and\",{},{},{}]", r(a.0), r(a.1), r(inst.out)),
            Op::Not(n) => format!("[\"not\",{},{}]", r(n.0), r(inst.out)),
        })
        .collect();

    let vectors: Vec<String> = vectors
        .iter()
        .map(|&(ceiling, floor)| {
            let encode = |party: usize, bound: u64| {
                prg.literal_arg(party, Literal::NumUnsigned(bound, ty))
                    .expect("the literal fits the input type")
                    .as_bits()
            };
            let inputs = [encode(0, ceiling), encode(1, floor)];
            let output = circuit.eval(&inputs);
            // The output wires are garble_lang's panic record (a has-panicked
            // flag, then 5 × 32 bits of reason and source span — constant
            // here, since `>=` cannot panic) followed by the one result bit.
            let deal_possible = match prg.parse_output(&output) {
                Ok(Literal::True) => true,
                Ok(Literal::False) => false,
                other => panic!("unexpected output on ({ceiling}, {floor}): {other:?}"),
            };
            assert_eq!(
                deal_possible,
                ceiling >= floor,
                "garble_lang disagrees with >= on ({ceiling}, {floor})"
            );
            format!(
                "{{\"ceiling\":\"{ceiling}\",\"floor\":\"{floor}\",\"inputs\":[\"{}\",\"{}\"],\"output\":\"{}\"}}",
                bits(&inputs[0]),
                bits(&inputs[1]),
                bits(&output)
            )
        })
        .collect();

    let outputs: Vec<String> = circuit
        .output_regs
        .iter()
        .map(|&o| r(o).to_string())
        .collect();
    let input_regs: Vec<String> = circuit.input_regs.iter().map(usize::to_string).collect();

    println!("{{");
    println!("  \"name\": \"{name}\",");
    println!("  \"source\": {},", json_str(source));
    println!("  \"input_regs\": [{}],", input_regs.join(","));
    println!("  \"max_reg_count\": {},", circuit.max_reg_count);
    println!("  \"and_ops\": {},", circuit.and_ops);
    println!("  \"output_regs\": [{}],", outputs.join(","));
    println!("  \"insts\": [\n    {}\n  ],", insts.join(",\n    "));
    println!("  \"vectors\": [\n    {}\n  ]", vectors.join(",\n    "));
    println!("}}");
}
