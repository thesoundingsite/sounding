//! Writes every comparison circuit compiled into the client, ceiling-first, in
//! Bristol Fashion: `<out dir>/<ComparisonCircuit>.txt`, ready to paste into
//! an off-the-shelf Bristol viewer.
//!
//! garble_lang's own writer does the formatting. Bristol has no panic
//! support, so it drops the 161-bit panic record and keeps the one result bit
//! (constant here: `>=` cannot panic, which `prove_carry_chain.sh` checks).
//! Bristol needs garble_lang's SSA circuit, not the register circuit the
//! engine runs, so this compiles the same pinned source with garble_lang's
//! default circuit kind. The two forms are checked against each other: each
//! file is read back with garble_lang's Bristol reader and evaluated against
//! the engine's register circuit and against `>=`, on edge cases and random
//! pairs.
//!
//! Input order is the two parties' in turn — 0 the Ceiling, 1 the Floor —
//! each most significant bit first, garble_lang's literal order.
//!
//! ```text
//! cargo run -q -p sounding-core --example export_bristol --locked -- <out dir>
//! ```

use std::path::Path;

use polytune::garble_lang::{
    compile, compile_bristol_to_circuit, literal::Literal, token::UnsignedNumType,
};
use sounding_core::{CircuitVariant, ComparisonCircuit, engine::compile_circuit};

/// xorshift64*: deterministic pairs, nothing cryptographic.
fn pairs(max: u64) -> impl Iterator<Item = (u64, u64)> {
    let edges = [
        (0, 0),
        (1, 0),
        (0, 1),
        (7, 7),
        (1_000_000_000, 999_999_999),
        (999_999_999, 1_000_000_000),
        (max, max),
        (max, 0),
        (0, max),
        (max - 1, max),
    ];
    let mut s: u64 = 0x9e37_79b9_7f4a_7c15;
    let mut next = move || {
        s ^= s >> 12;
        s ^= s << 25;
        s ^= s >> 27;
        s.wrapping_mul(0x2545_f491_4f6c_dd1d) & max
    };
    edges
        .into_iter()
        .chain((0..2_000).map(move |_| (next(), next())))
}

fn main() {
    let dir = std::env::args()
        .nth(1)
        .expect("usage: export_bristol <out dir>");
    let dir = Path::new(&dir);
    std::fs::create_dir_all(dir).expect("create the out dir");
    let variant = CircuitVariant::CeilingFirst;

    for comparison in ComparisonCircuit::ALL {
        let source = comparison.source(variant);
        let path = dir.join(format!("{comparison:?}.txt"));
        let ssa = compile(source).unwrap_or_else(|e| panic!("{}", e.prettify(source)));
        ssa.circuit
            .unwrap_ssa_ref()
            .format_as_bristol(&path)
            .unwrap_or_else(|e| panic!("{comparison:?}: Bristol export failed: {e:?}"));

        // Read it back and hold it to the engine's own circuit and to `>=`.
        let bristol = compile_bristol_to_circuit(&path)
            .unwrap_or_else(|e| panic!("{comparison:?}: the export does not read back: {e:?}"));
        let engine = compile_circuit(comparison, variant).expect("a pinned circuit compiles");
        let ty = if comparison.bound_bits() == 64 {
            UnsignedNumType::U64
        } else {
            UnsignedNumType::U32
        };
        let mut checked = 0;
        for (ceiling, floor) in pairs(comparison.max_bound()) {
            let bits = |party, bound| {
                engine
                    .literal_arg(party, Literal::NumUnsigned(bound, ty))
                    .expect("the literal fits the input type")
                    .as_bits()
            };
            let inputs = [bits(0, ceiling), bits(1, floor)];
            let from_file = bristol.eval(&inputs);
            assert_eq!(
                from_file,
                [ceiling >= floor],
                "{comparison:?}: the Bristol file is wrong on ({ceiling}, {floor})"
            );
            let from_engine = engine.circuit.unwrap_register_ref().eval(&inputs);
            assert_eq!(
                from_engine.last(),
                Some(&(ceiling >= floor)),
                "{comparison:?}: the engine's circuit disagrees on ({ceiling}, {floor})"
            );
            checked += 1;
        }
        let text = std::fs::read_to_string(&path).expect("read the export back");
        let header: Vec<&str> = text.lines().take(3).collect();
        println!(
            "{comparison:?}: {} — header {header:?}, {checked} pairs agree with >=",
            path.display()
        );
    }
}
