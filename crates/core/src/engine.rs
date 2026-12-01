//! The engine: one Sounding, one party, one bit out.
//!
//! The Bound enters at [`run_sounding`] and leaves as the circuit's input
//! wires (32 for [`DEFAULT_CIRCUIT`]). It is never logged, never formatted,
//! and never appears in an error — see the note on `literal_arg` below for
//! the one place that had to be guarded.

use polytune::{
    garble_lang::{
        CircuitKind, CompileOptions, GarbleProgram, compile_with_options, literal::Literal,
        token::UnsignedNumType,
    },
    mpc,
};
use sounding_protocol_core::{CircuitVariant, Party, Role, circuit_check_frame};

use crate::{
    error::CoreError,
    handshake,
    trace::TraceObserver,
    transport::{PolytuneChannel, ReleaseObserver, Transport, release_phase},
};

/// The comparison circuit for a Sounding whose Initiator holds the Ceiling:
/// `main(ceiling, floor)`.
///
/// Compiled into the bundle by `include_str!` so the audited source and the
/// executed function cannot drift (`docs/protocol.md` §4 — the source
/// string is what we pin).
pub const CIRCUIT_SOURCE_CEILING_FIRST: &str = include_str!("../../../circuits/compare.garble.rs");

/// The comparison circuit for a Sounding whose Initiator holds the Floor:
/// `main(floor, ceiling)`. Same function, arguments swapped — party indices
/// never move, so the circuit is what moves instead (`docs/protocol.md` §5).
pub const CIRCUIT_SOURCE_FLOOR_FIRST: &str =
    include_str!("../../../circuits/compare_floor_first.garble.rs");

/// The comparison circuits compiled into every client. All four compute
/// `deal_possible = ceiling >= floor`; they differ in Bound width and in cost.
///
/// The two `Compare*` circuits are the spec: their source is the one-liner a
/// reader can check by eye. The two `CarryChain*` circuits are the same
/// function in one AND gate per bit (441 → 64 for u64), proved equal to
/// their `Compare*` twin for every input by `examples/prove_carry_chain.sh`
/// (`docs/measurements/and-count.md`). Every source is compiled in, so moving to a
/// different circuit — say, back to an obvious one if an auditor faults a
/// chain — is a constant, not a release of new code paths.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ComparisonCircuit {
    /// `circuits/compare.garble.rs`: `ceiling >= floor` over u64, 441 AND gates.
    Compare64,
    /// `circuits/carry_chain.garble.rs`: the u64 carry chain, 64 AND gates.
    CarryChain64,
    /// `circuits/compare_u32.garble.rs`: `ceiling >= floor` over u32.
    Compare32,
    /// `circuits/carry_chain_u32.garble.rs`: the u32 carry chain, 32 AND gates.
    CarryChain32,
}

/// The circuit every Sounding runs. Not a user choice and not on the wire:
/// both clients of one build compile the same constant.
pub const DEFAULT_CIRCUIT: ComparisonCircuit = ComparisonCircuit::CarryChain32;

impl ComparisonCircuit {
    pub const ALL: [ComparisonCircuit; 4] = [
        ComparisonCircuit::Compare64,
        ComparisonCircuit::CarryChain64,
        ComparisonCircuit::Compare32,
        ComparisonCircuit::CarryChain32,
    ];

    /// The pinned source this circuit runs for `variant`.
    pub fn source(self, variant: CircuitVariant) -> &'static str {
        use CircuitVariant::{CeilingFirst, FloorFirst};
        match (self, variant) {
            (ComparisonCircuit::Compare64, CeilingFirst) => CIRCUIT_SOURCE_CEILING_FIRST,
            (ComparisonCircuit::Compare64, FloorFirst) => CIRCUIT_SOURCE_FLOOR_FIRST,
            (ComparisonCircuit::CarryChain64, CeilingFirst) => {
                include_str!("../../../circuits/carry_chain.garble.rs")
            }
            (ComparisonCircuit::CarryChain64, FloorFirst) => {
                include_str!("../../../circuits/carry_chain_floor_first.garble.rs")
            }
            (ComparisonCircuit::Compare32, CeilingFirst) => {
                include_str!("../../../circuits/compare_u32.garble.rs")
            }
            (ComparisonCircuit::Compare32, FloorFirst) => {
                include_str!("../../../circuits/compare_u32_floor_first.garble.rs")
            }
            (ComparisonCircuit::CarryChain32, CeilingFirst) => {
                include_str!("../../../circuits/carry_chain_u32.garble.rs")
            }
            (ComparisonCircuit::CarryChain32, FloorFirst) => {
                include_str!("../../../circuits/carry_chain_u32_floor_first.garble.rs")
            }
        }
    }

    /// Bit width of each Bound, and therefore of each party's input register.
    pub fn bound_bits(self) -> usize {
        match self {
            ComparisonCircuit::Compare64 | ComparisonCircuit::CarryChain64 => 64,
            ComparisonCircuit::Compare32 | ComparisonCircuit::CarryChain32 => 32,
        }
    }

    /// The largest Bound this circuit's inputs hold.
    pub fn max_bound(self) -> u64 {
        u64::MAX >> (64 - self.bound_bits())
    }

    fn input_type(self) -> UnsignedNumType {
        match self {
            ComparisonCircuit::Compare64 | ComparisonCircuit::CarryChain64 => UnsignedNumType::U64,
            ComparisonCircuit::Compare32 | ComparisonCircuit::CarryChain32 => UnsignedNumType::U32,
        }
    }
}

/// The circuit variant this client must run, given the [`Role`] its `Welcome`
/// named.
///
/// A client takes its Role from `Welcome` and infers it from nothing else
/// (`docs/protocol.md` §5), but the variant is keyed on the *Initiator's*
/// Role — so a Respondent inverts before selecting. Getting this wrong is not a
/// cosmetic error: running `main(ceiling, floor)` for a floor-holding Initiator
/// would compute `floor >= ceiling` and quietly return the opposite bit.
pub fn circuit_variant(party: Party, own_role: Role) -> CircuitVariant {
    let initiator_role = match party {
        Party::Initiator => own_role,
        Party::Respondent => own_role.opposite(),
    };
    CircuitVariant::for_initiator_role(initiator_role)
}

/// The Initiator is always the evaluator (`docs/protocol.md` §5).
const P_EVAL: usize = 0;
/// Both parties learn the bit.
const P_OUT: [usize; 2] = [0, 1];

/// Runs one Sounding on [`DEFAULT_CIRCUIT`] to completion and returns
/// `deal_possible`.
///
/// `bound` is this party's Bound as whole currency units. The engine accepts
/// every Bound the circuit's inputs hold ([`ComparisonCircuit::max_bound`]) —
/// the product's `1..=10^9` domain is enforced at the user-facing boundary by
/// [`crate::validate_bound`], not here, so that boundary tests can drive the
/// circuit's own maximum through the real protocol. A wider Bound is refused
/// as [`CoreError::Internal`] before anything is sent.
///
/// `variant` says which of the circuit's two pinned sources to compile, and therefore
/// which Role each party's Bound is. Party indices never move — the Initiator
/// is party 0, input slot 0 and the evaluator — so slot `party.index()` always
/// belongs to this client, and the variant decides whether that slot is the
/// Ceiling or the Floor (`docs/protocol.md` §5). Use [`circuit_variant`] to
/// derive it from the Role `Welcome` named; never guess.
///
/// Deliberately not an `async fn`: it hands back
/// [`run_sounding_traced`]'s own future rather than wrapping it in a second
/// one. polytune's future is already so deep that one more layer overflows
/// rustc's layout-query depth limit in the callers that compose it.
pub fn run_sounding(
    party: Party,
    variant: CircuitVariant,
    bound: u64,
    transport: &impl Transport,
) -> impl Future<Output = Result<bool, CoreError>> {
    run_sounding_with(DEFAULT_CIRCUIT, party, variant, bound, transport, None)
}

/// [`run_sounding`], with a local human watching the frames go by.
///
/// `trace` is the display observer ([`crate::trace`]): it is
/// shown each polytune frame's direction, phase label, plaintext length and
/// first [`TRACE_PREFIX_LIMIT`](crate::trace::TRACE_PREFIX_LIMIT) bytes, once
/// the frame has gone or arrived. It is never shown a Bound — by the time any
/// frame exists the Bound is input bits, and what the frames carry is masked
/// labels and preprocessing randomness — and it cannot change what crosses the
/// wire. `None` is exactly [`run_sounding`].
///
/// Not an `async fn`, for the reason [`run_sounding`] gives.
pub fn run_sounding_traced(
    party: Party,
    variant: CircuitVariant,
    bound: u64,
    transport: &impl Transport,
    trace: Option<&dyn TraceObserver>,
) -> impl Future<Output = Result<bool, CoreError>> {
    run_sounding_with(DEFAULT_CIRCUIT, party, variant, bound, transport, trace)
}

/// [`run_sounding_traced`], with this side's release observed.
///
/// `release` is told once, just before this side sends the frame that lets
/// the other side open the result ([`ReleaseObserver`]): the Respondent's
/// output-wire shares, which let the evaluator compute it, or the
/// Initiator's `lambda`, which lets the Respondent. `None` is exactly
/// [`run_sounding_traced`].
///
/// Not an `async fn`, for the reason [`run_sounding`] gives.
pub fn run_sounding_guarded(
    party: Party,
    variant: CircuitVariant,
    bound: u64,
    transport: &impl Transport,
    trace: Option<&dyn TraceObserver>,
    release: Option<&dyn ReleaseObserver>,
) -> impl Future<Output = Result<bool, CoreError>> {
    run_engine(
        DEFAULT_CIRCUIT,
        party,
        variant,
        bound,
        transport,
        trace,
        release,
    )
}

/// [`run_sounding_traced`] on a named [`ComparisonCircuit`] rather than the
/// default: for the tests and measurements that run every circuit. Both
/// parties must pass the same one; nothing on the wire checks that.
///
/// Not an `async fn`, for the reason [`run_sounding`] gives.
pub fn run_sounding_with(
    comparison: ComparisonCircuit,
    party: Party,
    variant: CircuitVariant,
    bound: u64,
    transport: &impl Transport,
    trace: Option<&dyn TraceObserver>,
) -> impl Future<Output = Result<bool, CoreError>> {
    run_engine(comparison, party, variant, bound, transport, trace, None)
}

/// The one engine run every entry point above hands back.
async fn run_engine(
    comparison: ComparisonCircuit,
    party: Party,
    variant: CircuitVariant,
    bound: u64,
    transport: &impl Transport,
    trace: Option<&dyn TraceObserver>,
    release: Option<&dyn ReleaseObserver>,
) -> Result<bool, CoreError> {
    if bound > comparison.max_bound() {
        // Before anything is sent, and without the Bound in the text.
        return Err(CoreError::internal(
            "this Bound is wider than the circuit's input",
        ));
    }
    let prg = compile_circuit(comparison, variant)?;
    let circuit = prg.circuit.unwrap_register_ref();

    let input = prg
        .literal_arg(
            party.index(),
            Literal::NumUnsigned(bound, comparison.input_type()),
        )
        // The source error boxes the rejected literal — i.e. the Bound — so it
        // is dropped rather than rendered. The literal is statically the right
        // type for the circuit, so reaching this arm means our bug.
        .map_err(|_| CoreError::internal("the circuit rejected this party's input literal"))?
        .as_bits();

    // The circuit check (`sounding_protocol_core::circuit_check`): both sides
    // must have compiled the same gates, or polytune would wait forever for
    // frames the other circuit never sends. Sent before reading, as polytune
    // does, so neither side waits on the other to go first.
    let check = circuit_check_frame(&circuit_bytes(circuit)).to_vec();
    handshake::send(transport, party, check.clone(), CIRCUIT_CHECK_PHASE, trace).await?;
    let peer_check = handshake::recv(transport, party, CIRCUIT_CHECK_PHASE, trace).await?;
    if peer_check != check {
        return Err(CoreError::CircuitMismatch);
    }

    // Each side's release is the frame that lets the other open the result.
    let channel = PolytuneChannel::new(transport, trace).guarding(release, release_phase(party));
    let output = mpc(
        &channel,
        circuit,
        &input,
        P_EVAL,
        party.index(),
        &P_OUT,
        // Always `None`: keeps preprocessing in memory, and `tempfile_in` does
        // not exist on wasm32.
        None,
    )
    .await
    .map_err(CoreError::from_polytune)?;

    match prg
        .parse_output(&output)
        .map_err(|e| CoreError::internal(format!("output bits did not parse: {e}")))?
    {
        Literal::True => Ok(true),
        Literal::False => Ok(false),
        other => Err(CoreError::internal(format!(
            "circuit produced a {} instead of the result bit",
            literal_kind(&other)
        ))),
    }
}

/// Compiles the circuit and asserts it still has the shape the engine assumes.
///
/// 0.5 ms, so it is not worth caching. Public so the examples
/// (the circuit explainer's exporter, the proof's BLIF export, the
/// measurements) use the very circuits the engine runs, not copies of its
/// compile options.
pub fn compile_circuit(
    comparison: ComparisonCircuit,
    variant: CircuitVariant,
) -> Result<GarbleProgram, CoreError> {
    compile_source(
        comparison.source(variant),
        &format!("{comparison:?} {variant:?}"),
        comparison.bound_bits(),
    )
}

/// [`compile_circuit`] for any comparison source with `bound_bits`-wide
/// inputs: the engine's compile options and shape checks, so an experimental
/// source is compiled exactly as a pinned one would be. `name` only labels
/// the error.
pub fn compile_source(
    source: &str,
    name: &str,
    bound_bits: usize,
) -> Result<GarbleProgram, CoreError> {
    let prg = compile_register(source, name)?;
    let parties = prg.circuit.parties();
    if parties != 2 {
        return Err(CoreError::internal(format!(
            "a Sounding has exactly 2 parties, the circuit declares {parties}"
        )));
    }
    let input_regs = &prg.circuit.unwrap_register_ref().input_regs;
    if input_regs.as_slice() != [bound_bits, bound_bits] {
        return Err(CoreError::internal(format!(
            "expected input registers [{bound_bits}, {bound_bits}], found {input_regs:?}"
        )));
    }
    Ok(prg)
}

/// The engine's compile options without its shape checks: for experiments
/// whose shape the engine does not run yet (a narrower Bound, say).
pub fn compile_register(source: &str, name: &str) -> Result<GarbleProgram, CoreError> {
    compile_with_options(
        source,
        CompileOptions {
            // REQUIRED. `CircuitKind::Ssa` is the default and `mpc()` takes a
            // register circuit, so the default panics at runtime.
            circuit_kind: CircuitKind::Register,
            ..Default::default()
        },
    )
    .map_err(|e| {
        CoreError::internal(format!(
            "the {name} comparison circuit failed to compile: {}",
            e.prettify(source)
        ))
    })
}

/// What the trace observer is told the circuit check's frames are. Not one of
/// polytune's labels: the engine sends this frame itself, before polytune's
/// channel takes over.
pub const CIRCUIT_CHECK_PHASE: &str = "circuit check";

/// The compiled circuit as the bytes its circuit check hashes: input and
/// output registers, then every instruction, each number little-endian. A
/// fixed layout of our own rather than a serde format, so the hash cannot
/// move with a serializer's version.
fn circuit_bytes(circuit: &polytune::garble_lang::register_circuit::Circuit) -> Vec<u8> {
    use polytune::garble_lang::register_circuit::Op;
    let mut out = Vec::new();
    let num = |out: &mut Vec<u8>, n: u64| out.extend_from_slice(&n.to_le_bytes());
    num(&mut out, circuit.input_regs.len() as u64);
    for &n in &circuit.input_regs {
        num(&mut out, n as u64);
    }
    num(&mut out, circuit.output_regs.len() as u64);
    for reg in &circuit.output_regs {
        num(&mut out, reg.0 as u64);
    }
    num(&mut out, circuit.insts.len() as u64);
    for inst in &circuit.insts {
        let (tag, a, b) = match inst.op {
            Op::Input(i) => (0, i.party, i.input),
            Op::Xor(x) => (1, x.0.0, x.1.0),
            Op::And(x) => (2, x.0.0, x.1.0),
            Op::Not(x) => (3, x.0.0, 0),
        };
        out.push(tag);
        for n in [a, b, inst.out.0] {
            num(&mut out, n as u64);
        }
    }
    out
}

/// Names a literal's shape without rendering its value — the value could be a
/// Bound.
fn literal_kind(literal: &Literal) -> &'static str {
    match literal {
        Literal::True | Literal::False => "bool",
        Literal::NumUnsigned(..) => "unsigned number",
        Literal::NumSigned(..) => "signed number",
        Literal::ArrayRepeat(..) | Literal::Array(_) => "array",
        Literal::Tuple(_) => "tuple",
        Literal::Struct(..) => "struct",
        Literal::Enum(..) => "enum",
        Literal::Range(..) => "range",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VARIANTS: [CircuitVariant; 2] =
        [CircuitVariant::CeilingFirst, CircuitVariant::FloorFirst];

    #[test]
    fn every_circuit_has_the_shape_the_engine_assumes() {
        for circuit in ComparisonCircuit::ALL {
            for variant in VARIANTS {
                let prg = compile_circuit(circuit, variant)
                    .unwrap_or_else(|e| panic!("{circuit:?} {variant:?} must compile: {e}"));
                assert_eq!(prg.circuit.parties(), 2, "{circuit:?} {variant:?}");
                let bits = circuit.bound_bits();
                assert_eq!(
                    prg.circuit.unwrap_register_ref().input_regs,
                    vec![bits, bits],
                    "{circuit:?} {variant:?}"
                );
            }
        }
    }

    #[test]
    fn soundings_run_the_32_bit_carry_chain_by_default() {
        assert_eq!(DEFAULT_CIRCUIT, ComparisonCircuit::CarryChain32);
    }

    #[test]
    fn every_circuit_holds_the_whole_product_domain() {
        // A circuit that could not take a Bound the UI accepts would fail at
        // run time on a real Sounding; this fails the build instead.
        for circuit in ComparisonCircuit::ALL {
            assert!(
                circuit.max_bound() >= crate::MAX_BOUND,
                "{circuit:?} cannot hold the product's largest Bound"
            );
            assert_eq!(
                circuit.max_bound(),
                u64::MAX >> (64 - circuit.bound_bits()),
                "{circuit:?}"
            );
        }
    }

    #[test]
    fn each_circuits_two_variants_differ_only_in_argument_order() {
        // Every source is a published artifact: the swap is in the signature,
        // not in the comparison.
        for circuit in ComparisonCircuit::ALL {
            let ty = format!("u{}", circuit.bound_bits());
            let ceiling_first = circuit.source(CircuitVariant::CeilingFirst);
            let floor_first = circuit.source(CircuitVariant::FloorFirst);
            assert!(
                ceiling_first.contains(&format!("pub fn main(ceiling: {ty}, floor: {ty})")),
                "{circuit:?}"
            );
            assert!(
                floor_first.contains(&format!("pub fn main(floor: {ty}, ceiling: {ty})")),
                "{circuit:?}"
            );
            let body = |s: &'static str| {
                s.split_once("pub fn main")
                    .map(|(_, b)| b.split_once('{').unwrap().1)
            };
            assert_eq!(body(ceiling_first), body(floor_first), "{circuit:?}");
        }
    }

    #[test]
    fn the_obvious_circuits_read_as_the_spec() {
        // These are the spec the carry chains are proved against
        // (`examples/prove_carry_chain.sh`): they must stay the one-liner.
        for circuit in [ComparisonCircuit::Compare64, ComparisonCircuit::Compare32] {
            for variant in VARIANTS {
                assert!(
                    circuit.source(variant).contains("    ceiling >= floor\n}"),
                    "{circuit:?} {variant:?}"
                );
            }
        }
        assert_eq!(
            ComparisonCircuit::Compare64.source(CircuitVariant::CeilingFirst),
            CIRCUIT_SOURCE_CEILING_FIRST
        );
        assert_eq!(
            ComparisonCircuit::Compare64.source(CircuitVariant::FloorFirst),
            CIRCUIT_SOURCE_FLOOR_FIRST
        );
    }

    #[test]
    fn a_carry_chain_costs_one_and_gate_per_bit() {
        // The reason the chains exist (`docs/measurements/and-count.md`); a compiler
        // upgrade that changed it would change every Sounding's traffic.
        for circuit in [
            ComparisonCircuit::CarryChain64,
            ComparisonCircuit::CarryChain32,
        ] {
            for variant in VARIANTS {
                let prg = compile_circuit(circuit, variant).unwrap();
                assert_eq!(
                    prg.circuit.unwrap_register_ref().and_ops,
                    circuit.bound_bits(),
                    "{circuit:?} {variant:?}"
                );
            }
        }
    }

    #[test]
    fn the_variant_puts_each_partys_role_in_its_own_input_slot() {
        // The property the role variants rest on: whichever Role `Welcome` names,
        // the slot this party feeds (its own party index) is the slot the
        // circuit reads that Role from.
        for initiator_role in [Role::Ceiling, Role::Floor] {
            for party in [Party::Initiator, Party::Respondent] {
                let own_role = Role::of(party, initiator_role);
                let variant = circuit_variant(party, own_role);
                assert_eq!(
                    variant,
                    CircuitVariant::for_initiator_role(initiator_role),
                    "{party:?} holding the {own_role:?} picked the wrong circuit"
                );
                assert_eq!(
                    variant.role_at(party.index()),
                    own_role,
                    "{party:?}'s input slot does not hold the {own_role:?}"
                );
            }
        }
    }

    #[test]
    fn literal_kind_never_renders_a_value() {
        let bound = Literal::NumUnsigned(424_242, UnsignedNumType::U64);
        assert_eq!(literal_kind(&bound), "unsigned number");
    }
}
