//! Writes every comparison circuit compiled into the client as BLIF, so an
//! external equivalence checker (Berkeley ABC's `cec`, run by
//! `prove_carry_chain.sh`) can prove the carry chains compute the same
//! function as the obvious `ceiling >= floor` circuits, for every input. The
//! one-liners stay the spec; this is the machine check that the cheap
//! circuits match them.
//!
//! Models are named `<ComparisonCircuit>_<variant>`, both variants of each.
//! Inputs are named by role and bit (`ceil_0` … `floor_63`, in garble_lang's
//! literal order), so a ceiling-first and a floor-first circuit line up by
//! name. Each model has two outputs: `result` (the last output wire, what
//! `parse_output` reads as the bool) and `panicked` (the first, garble_lang's
//! has-panicked flag). `<name>.panic.blif` carries `panicked` alone, to be
//! checked against `zero.blif`: a circuit that could panic would not return
//! a bool at all.
//!
//! `<name>.rest.blif` carries every other opened output wire (`o0` to
//! `o160`; polytune opens all of them to both parties), `<name>.rest_constants.blif`
//! the value each takes on an all-zero input, and `<name>.rest_control.blif`
//! the rest with `o0` fed from `result`: the checker must prove the first
//! equal to the second for every input, and refute the third.
//!
//! A 32-bit circuit reads only the low 32 canonical bits (see [`Wiring`]), and
//! `Compare64_<variant>_below_2_32` is the 64-bit spec with the top 32 tied to
//! 0: what a 32-bit circuit must equal, and the unrestricted spec what it must
//! *not* equal.
//!
//! `strict_negative_control` is the 64-bit chain started at `false`, which
//! computes `>`: the checker must refute it, or a pass means nothing.
//!
//! ```text
//! cargo run -q -p sounding-core --example circuit_blif --locked -- <out dir>
//! ```

use std::collections::HashMap;
use std::fmt::Write as _;
use std::path::Path;

use polytune::garble_lang::register_circuit::{Circuit, Op};
use sounding_core::{
    CircuitVariant, ComparisonCircuit,
    engine::{compile_circuit, compile_source},
};

const CEILING_FIRST: [&str; 2] = ["ceil", "floor"];
const FLOOR_FIRST: [&str; 2] = ["floor", "ceil"];

/// Every model lists its inputs under the same names, in this one order
/// whatever its parties' order. `prove_carry_chain.sh` has ABC match them by
/// name (its default); the shared order means matching by position would
/// agree too, so neither can quietly pair the wrong bits.
fn inputs_line() -> String {
    let mut line = String::from(".inputs");
    for role in CEILING_FIRST {
        for bit in 0..64 {
            write!(line, " {role}_{bit}").unwrap();
        }
    }
    line.push('\n');
    line
}

/// How a circuit's input bits land on the canonical 64-bit names. A narrower
/// circuit (u32) takes the low bits — garble_lang's order is MSB first, so its
/// bit `i` is canonical bit `i + 64 - width`. Canonical bits below
/// `zero_high` are tied to 0 instead of read: that restricts a 64-bit circuit
/// to Bounds below 2^(64 - zero_high), the domain a narrower one covers.
#[derive(Clone, Copy)]
struct Wiring {
    roles: [&'static str; 2],
    zero_high: usize,
}

impl Wiring {
    /// The signal a circuit input reads, or `None` when it is tied to 0.
    fn input(&self, circuit: &Circuit, party: usize, input: usize) -> Option<String> {
        let canonical = input + 64 - circuit.input_regs[party];
        (canonical >= self.zero_high).then(|| format!("{}_{canonical}", self.roles[party]))
    }
}

/// One BLIF model of `circuit`; `outputs` picks what it exposes: `result`,
/// `panicked`, or `o<i>`, the i-th opened output wire.
fn blif(model: &str, circuit: &Circuit, wiring: Wiring, outputs: &[&str]) -> String {
    assert!(
        circuit.input_regs.len() == 2 && circuit.input_regs.iter().all(|&w| w <= 64),
        "two inputs of at most 64 bits"
    );
    let mut out = format!(".model {model}\n{}", inputs_line());
    let names: Vec<&str> = outputs
        .iter()
        .map(|o| o.split('=').next().unwrap_or(o))
        .collect();
    writeln!(out, ".outputs {}", names.join(" ")).unwrap();
    // A .names with no rows is the constant 0.
    out.push_str(".names const0\n");

    // Registers are reused; each instruction gets its own signal, and an
    // operand names whichever instruction last wrote that register.
    let mut signal = vec![String::new(); circuit.max_reg_count];
    for (id, inst) in circuit.insts.iter().enumerate() {
        let name = match inst.op {
            Op::Input(i) => wiring
                .input(circuit, i.party as usize, i.input as usize)
                .unwrap_or_else(|| "const0".to_string()),
            _ => format!("n{id}"),
        };
        match inst.op {
            Op::Input(_) => {}
            Op::And(a) => {
                let (x, y) = (&signal[a.0.0 as usize], &signal[a.1.0 as usize]);
                writeln!(out, ".names {x} {y} {name}\n11 1").unwrap();
            }
            Op::Xor(a) => {
                let (x, y) = (&signal[a.0.0 as usize], &signal[a.1.0 as usize]);
                writeln!(out, ".names {x} {y} {name}\n10 1\n01 1").unwrap();
            }
            Op::Not(a) => {
                writeln!(out, ".names {} {name}\n0 1", signal[a.0.0 as usize]).unwrap();
            }
        }
        signal[inst.out.0 as usize] = name;
    }
    let first = &signal[circuit.output_regs[0].0 as usize];
    let last = &signal[circuit.output_regs[circuit.output_regs.len() - 1].0 as usize];
    for &o in outputs {
        // `result` and `panicked` by name; `o<i>` is the i-th opened wire, and
        // `o<i>=result` that name fed from the result wire instead (the
        // negative control for the rest-is-zero check).
        let (o, src) = match o.split_once('=') {
            Some((name, "result")) => (name, last),
            _ if o == "result" => (o, last),
            _ if o == "panicked" => (o, first),
            _ => {
                let i: usize = o
                    .strip_prefix('o')
                    .and_then(|i| i.parse().ok())
                    .unwrap_or_else(|| panic!("unknown output name {o}"));
                (o, &signal[circuit.output_regs[i].0 as usize])
            }
        };
        writeln!(out, ".names {src} {o}\n1 1").unwrap();
    }
    out.push_str(".end\n");
    out
}

/// Evaluates BLIF text as written (each `.names` cover is a sum of products,
/// in file order), so the exporter is checked from its output back rather
/// than trusted: `inputs` maps input names to bits.
fn simulate(text: &str, inputs: &HashMap<String, bool>) -> HashMap<String, bool> {
    let mut values = inputs.clone();
    let mut lines = text.lines().peekable();
    while let Some(line) = lines.next() {
        let Some(names) = line.strip_prefix(".names ") else {
            continue;
        };
        let mut signals: Vec<&str> = names.split_whitespace().collect();
        let out = signals.pop().expect("a .names line names its output");
        let ins: Vec<bool> = signals.iter().map(|s| values[*s]).collect();
        let mut on = false;
        while let Some(row) = lines.next_if(|l| !l.starts_with('.')) {
            let pattern = row.split_whitespace().next().unwrap_or("");
            let pattern = if ins.is_empty() { "" } else { pattern };
            on |= pattern
                .chars()
                .zip(&ins)
                .all(|(c, &b)| c == '-' || (c == '1') == b);
        }
        values.insert(out.to_string(), on);
    }
    values
}

/// Checks the exported `text` against garble_lang's own evaluator of
/// `circuit` on random input bits: `result` must be the last output wire and
/// `panicked` the first, every time. Canonical inputs the circuit does not
/// read (or that `wiring` ties to 0) get random bits too, so ignoring them is
/// checked as well.
fn round_trip(text: &str, circuit: &Circuit, wiring: Wiring) {
    let mut s: u64 = 0x2545_f491_4f6c_dd1d;
    let mut bit = move || {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        s & 1 == 1
    };
    for _ in 0..2_000 {
        let mut inputs = HashMap::new();
        for role in CEILING_FIRST {
            for i in 0..64 {
                inputs.insert(format!("{role}_{i}"), bit());
            }
        }
        let bits: Vec<Vec<bool>> = (0..2)
            .map(|party| {
                (0..circuit.input_regs[party])
                    .map(|i| match wiring.input(circuit, party, i) {
                        Some(name) => inputs[&name],
                        None => false,
                    })
                    .collect()
            })
            .collect();
        let want = circuit.eval(&bits);
        let got = simulate(text, &inputs);
        assert_eq!(
            got["result"],
            want[want.len() - 1],
            "BLIF result disagrees with garble_lang"
        );
        assert_eq!(
            got["panicked"], want[0],
            "BLIF panic flag disagrees with garble_lang"
        );
    }
}

fn main() {
    let dir = std::env::args()
        .nth(1)
        .expect("usage: circuit_blif <out dir>");
    let dir = Path::new(&dir);
    std::fs::create_dir_all(dir).expect("create the out dir");

    let register =
        |prg: polytune::garble_lang::GarbleProgram| prg.circuit.unwrap_register_ref().clone();
    let full = |roles| Wiring {
        roles,
        zero_high: 0,
    };
    let roles_of = |variant| match variant {
        CircuitVariant::CeilingFirst => CEILING_FIRST,
        CircuitVariant::FloorFirst => FLOOR_FIRST,
    };
    let variant_name = |variant| match variant {
        CircuitVariant::CeilingFirst => "ceiling_first",
        CircuitVariant::FloorFirst => "floor_first",
    };

    // Every circuit compiled into the client, both variants, compiled by the
    // engine itself: `<Circuit>_<variant>.blif`.
    let mut models: Vec<(String, Circuit, Wiring)> = Vec::new();
    for comparison in ComparisonCircuit::ALL {
        for variant in [CircuitVariant::CeilingFirst, CircuitVariant::FloorFirst] {
            let prg = compile_circuit(comparison, variant).expect("a pinned circuit compiles");
            models.push((
                format!("{comparison:?}_{}", variant_name(variant)),
                register(prg),
                full(roles_of(variant)),
            ));
            // The 64-bit spec with both Bounds' top 32 bits tied to 0: what a
            // 32-bit circuit must match on its own domain.
            if comparison == ComparisonCircuit::Compare64 {
                let prg = compile_circuit(comparison, variant).expect("a pinned circuit compiles");
                models.push((
                    format!("Compare64_{}_below_2_32", variant_name(variant)),
                    register(prg),
                    Wiring {
                        roles: roles_of(variant),
                        zero_high: 32,
                    },
                ));
            }
        }
    }
    let chain = ComparisonCircuit::CarryChain64.source(CircuitVariant::CeilingFirst);
    let strict_source = chain.replace("let mut carry = true;", "let mut carry = false;");
    assert_ne!(
        strict_source, chain,
        "the negative control must differ from the chain"
    );
    let strict =
        compile_source(&strict_source, "negative control", 64).expect("the control compiles");
    models.push((
        "strict_negative_control".into(),
        register(strict),
        full(CEILING_FIRST),
    ));

    let write = |file: &str, text: String| {
        std::fs::write(dir.join(file), text).expect("write a BLIF file");
    };
    for (name, circuit, wiring) in &models {
        let text = blif(name, circuit, *wiring, &["result", "panicked"]);
        round_trip(&text, circuit, *wiring);
        write(&format!("{name}.blif"), text);
        write(
            &format!("{name}.panic.blif"),
            blif(name, circuit, *wiring, &["panicked"]),
        );
        // Every opened wire but the result: polytune opens all of them to
        // both parties, so each must be a constant, or the circuit would say
        // more than one bit. garble_lang's panic record is not all zeros (its
        // span and reason fields carry constants), so the expected value of
        // each wire is read off one evaluation, and ABC then proves the wires
        // equal those constants for every input: a wire that varied would
        // fail that whatever the sampled input was. The control feeds `o0`
        // from the result.
        let rest: Vec<String> = (0..circuit.output_regs.len() - 1)
            .map(|i| format!("o{i}"))
            .collect();
        let rest_names: Vec<&str> = rest.iter().map(String::as_str).collect();
        write(
            &format!("{name}.rest.blif"),
            blif(name, circuit, *wiring, &rest_names),
        );
        let mut control = rest_names.clone();
        control[0] = "o0=result";
        write(
            &format!("{name}.rest_control.blif"),
            blif(name, circuit, *wiring, &control),
        );
        let at_zero = circuit.eval(&[
            vec![false; circuit.input_regs[0]],
            vec![false; circuit.input_regs[1]],
        ]);
        let mut constants = format!(
            ".model {name}_rest_constants\n{}.outputs {}\n",
            inputs_line(),
            rest.join(" ")
        );
        // A .names with no rows is 0; with the single row `1` it is 1.
        for (o, value) in rest.iter().zip(&at_zero) {
            writeln!(constants, ".names {o}{}", if *value { "\n1" } else { "" }).unwrap();
        }
        constants.push_str(".end\n");
        write(&format!("{name}.rest_constants.blif"), constants);
        println!(
            "{name}: {} AND, {} outputs",
            circuit.and_ops,
            circuit.output_regs.len()
        );
    }
    // `panicked` constant 0 over the same inputs (a .names with no rows is 0).
    let zero = format!(
        ".model zero\n{}.outputs panicked\n.names panicked\n.end\n",
        inputs_line()
    );
    write("zero.blif", zero);
}
