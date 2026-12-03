//! End-to-end tests for one Sounding over an in-process transport pair.
//!
//! Failures are reported by **case index**, never by Bound: the sweep table is
//! the only place either number appears, and it must stay that way.

use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;
use std::fmt;
use std::time::Duration;

use sounding_core::{
    CIRCUIT_CHECK_PHASE, CircuitVariant, Code, ComparisonCircuit, CoreError, DEFAULT_CIRCUIT,
    Party, ReleaseObserver, Role, Sas, SealedTransport, SessionKeys, Transport, circuit_variant,
    handshake::HANDSHAKE_PHASE,
    run_handshake, run_handshake_traced, run_sounding, run_sounding_guarded, run_sounding_traced,
    run_sounding_with,
    trace::{TRACE_PREFIX_LIMIT, TraceDir, TraceEvent, TraceObserver},
    validate_bound,
};
use sounding_protocol_core::{
    CIRCUIT_CHECK_BYTES, FIRST_SEALED_SEQ, SEAL_OVERHEAD_BYTES, TranscriptHash, TranscriptHasher,
};
use tokio::sync::{
    Mutex,
    mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel},
};

/// The in-process stand-in for the relay: strict FIFO per direction, and it
/// fails a pending receive rather than hanging when the far end goes away.
struct DuplexTransport {
    to_peer: Mutex<Option<UnboundedSender<Vec<u8>>>>,
    from_peer: Mutex<UnboundedReceiver<Vec<u8>>>,
    /// Frames this side carries before the session dies. `None` stays healthy.
    die_after: Option<usize>,
    frames: Cell<usize>,
    /// Every frame this side put on the wire, in order — the bytes a relay
    /// would have seen. Only a test reads them.
    carried: RefCell<Vec<Vec<u8>>>,
    /// Next sequence number this side will assign, per direction, and the
    /// transcript that follows from them.
    ///
    /// The real transports keep exactly this bookkeeping — `WsTransport` and
    /// the wasm `JsTransportAdapter` both — and it is the thing one attempt's
    /// two calls must share: a `ConfirmedSession` that re-created any of it at
    /// the seam would renumber the engine's frames and hash half a transcript.
    send_seq: Cell<u64>,
    recv_seq: Cell<u64>,
    transcript: RefCell<TranscriptHasher>,
    /// A deviating party: rewrites the first outgoing frame it returns
    /// `Some` for, and only that one. `None` is an honest side.
    tamper: Option<Tamper>,
    tampered: Cell<bool>,
}

/// One frame's rewrite: `None` leaves the frame as it was.
type Tamper = Box<dyn Fn(&[u8]) -> Option<Vec<u8>>>;

/// The only way this transport can fail. Carries no payload and no Bound.
#[derive(Debug)]
struct SessionDied;

impl fmt::Display for SessionDied {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the in-process session is gone")
    }
}

impl DuplexTransport {
    /// Counts one frame and reports whether the session has just died. Closing
    /// our sender is what makes the peer's pending receive fail instead of
    /// hanging — the same guarantee a WebSocket transport owes the engine.
    async fn survives_one_frame(&self) -> bool {
        let frames = self.frames.get() + 1;
        self.frames.set(frames);
        match self.die_after {
            Some(limit) if frames > limit => {
                self.to_peer.lock().await.take();
                false
            }
            _ => true,
        }
    }

    /// The transcript of everything this side has carried, in either
    /// direction — the same 32 bytes the peer's own transport arrives at.
    fn transcript_hash(&self, sounding_id: &str, attempt: u32) -> TranscriptHash {
        self.transcript.borrow().finish(sounding_id, attempt)
    }
}

impl Transport for DuplexTransport {
    type Error = SessionDied;

    async fn send(&self, to: Party, mut frame: Vec<u8>) -> Result<(), SessionDied> {
        if !self.survives_one_frame().await {
            return Err(SessionDied);
        }
        if !self.tampered.get()
            && let Some(rewrite) = self.tamper.as_ref().and_then(|tamper| tamper(&frame))
        {
            frame = rewrite;
            self.tampered.set(true);
        }
        let seq = self.send_seq.get();
        self.send_seq.set(seq + 1);
        // The sender is whoever is not the addressee: this transport is one
        // side of one pair, so `to.peer()` is us.
        self.transcript.borrow_mut().record(to.peer(), seq, &frame);
        self.carried.borrow_mut().push(frame.clone());
        let guard = self.to_peer.lock().await;
        let sender = guard.as_ref().ok_or(SessionDied)?;
        sender.send(frame).map_err(|_| SessionDied)
    }

    async fn recv(&self, from: Party) -> Result<Vec<u8>, SessionDied> {
        if !self.survives_one_frame().await {
            return Err(SessionDied);
        }
        let frame = self
            .from_peer
            .lock()
            .await
            .recv()
            .await
            .ok_or(SessionDied)?;
        let seq = self.recv_seq.get();
        self.recv_seq.set(seq + 1);
        self.transcript.borrow_mut().record(from, seq, &frame);
        Ok(frame)
    }
}

/// A connected pair. `die_after` is per side, in frames carried.
fn duplex_pair(die_after: (Option<usize>, Option<usize>)) -> (DuplexTransport, DuplexTransport) {
    let (tx_a, rx_b) = unbounded_channel();
    let (tx_b, rx_a) = unbounded_channel();
    let side = |tx, rx, die_after| DuplexTransport {
        to_peer: Mutex::new(Some(tx)),
        from_peer: Mutex::new(rx),
        die_after,
        frames: Cell::new(0),
        carried: RefCell::new(Vec::new()),
        send_seq: Cell::new(0),
        recv_seq: Cell::new(0),
        transcript: RefCell::new(TranscriptHasher::new()),
        tamper: None,
        tampered: Cell::new(false),
    };
    (side(tx_a, rx_a, die_after.0), side(tx_b, rx_b, die_after.1))
}

/// Runs both parties of one Sounding on `circuit` to completion, with the
/// Initiator holding `initiator_role`'s Bound.
///
/// The two Bounds are named by Role, never by party: which party supplies which
/// is exactly what the variant decides, and writing it the other way round
/// would bake the bug this test exists to catch.
async fn sounding_as(
    circuit: ComparisonCircuit,
    initiator_role: Role,
    ceiling: u64,
    floor: u64,
) -> (Result<bool, CoreError>, Result<bool, CoreError>) {
    let (initiator, respondent) = duplex_pair((None, None));
    let bound_of = |party| match Role::of(party, initiator_role) {
        Role::Ceiling => ceiling,
        Role::Floor => floor,
    };
    let variant = |party| circuit_variant(party, Role::of(party, initiator_role));
    tokio::join!(
        run_sounding_with(
            circuit,
            Party::Initiator,
            variant(Party::Initiator),
            bound_of(Party::Initiator),
            &initiator,
            None,
        ),
        run_sounding_with(
            circuit,
            Party::Respondent,
            variant(Party::Respondent),
            bound_of(Party::Respondent),
            &respondent,
            None,
        ),
    )
}

const B: u64 = 1_000_000_000;

/// The boundary sweep, written for u64 Bounds.
/// Ties are deals. [`cases_for`] moves the top-of-range cases to a narrower
/// circuit's own maximum.
const CASES: &[(u64, u64)] = &[
    (0, 0),
    (0, 1),
    (1, 0),
    (1, 1),
    (7, 7),
    (B, B),
    (B, B - 1),
    (B - 1, B),
    (0, u64::MAX),
    (u64::MAX, 0),
    (u64::MAX, u64::MAX),
    (u64::MAX, u64::MAX - 1),
    (u64::MAX - 1, u64::MAX),
    (250_000, 100_000),
    (100_000, 250_000),
];

/// [`CASES`] for `circuit`: a case near `u64::MAX` becomes the same distance
/// below the circuit's own maximum, so a u32 circuit's edge is swept too.
fn cases_for(circuit: ComparisonCircuit) -> Vec<(u64, u64)> {
    let top = |v: u64| {
        if v > B {
            circuit.max_bound() - (u64::MAX - v)
        } else {
            v
        }
    };
    CASES.iter().map(|&(c, f)| (top(c), top(f))).collect()
}

/// The boundary sweep on one circuit with the Initiator in one role.
///
/// The property: `deal_possible` is `ceiling >= floor` regardless of which
/// party holds which Bound, on every circuit compiled into the client. A
/// floor-holding Initiator runs the other pinned source and must reach the
/// same answer — if the variants were swapped, every asymmetric case below
/// would come out inverted.
async fn boundary_sweep(circuit: ComparisonCircuit, initiator_role: Role) {
    for (case, &(ceiling, floor)) in cases_for(circuit).iter().enumerate() {
        let expected = ceiling >= floor;
        let who = format!("{circuit:?} {}", initiator_role.as_str());
        let (initiator, respondent) = sounding_as(circuit, initiator_role, ceiling, floor).await;
        let initiator =
            initiator.unwrap_or_else(|e| panic!("{who} case {case}: Initiator failed: {e}"));
        let respondent =
            respondent.unwrap_or_else(|e| panic!("{who} case {case}: Respondent failed: {e}"));

        assert_eq!(
            initiator, respondent,
            "{who} case {case}: the two parties obtained different result bits"
        );
        assert_eq!(
            initiator, expected,
            "{who} case {case}: wrong deal_possible bit"
        );
    }
}

/// One test per circuit and Initiator role, so the sweep's 120 Soundings run
/// across cores instead of one after another (a single test took 34 s, the
/// whole engine line's floor), and [`SWEPT`] listing exactly the pairs those
/// tests cover.
macro_rules! boundary_sweeps {
    ($($name:ident: $circuit:ident, $role:ident;)*) => {
        $(
            #[tokio::test]
            async fn $name() {
                boundary_sweep(ComparisonCircuit::$circuit, Role::$role).await;
            }
        )*
        const SWEPT: &[(ComparisonCircuit, Role)] =
            &[$((ComparisonCircuit::$circuit, Role::$role)),*];
    };
}

boundary_sweeps! {
    boundary_sweep_compare64_ceiling_initiator: Compare64, Ceiling;
    boundary_sweep_compare64_floor_initiator: Compare64, Floor;
    boundary_sweep_carry_chain64_ceiling_initiator: CarryChain64, Ceiling;
    boundary_sweep_carry_chain64_floor_initiator: CarryChain64, Floor;
    boundary_sweep_compare32_ceiling_initiator: Compare32, Ceiling;
    boundary_sweep_compare32_floor_initiator: Compare32, Floor;
    boundary_sweep_carry_chain32_ceiling_initiator: CarryChain32, Ceiling;
    boundary_sweep_carry_chain32_floor_initiator: CarryChain32, Floor;
}

#[test]
fn the_boundary_sweep_covers_every_circuit_for_both_roles() {
    // Splitting the sweep must not let a circuit go unswept: one compiled into
    // the client without a sweep test of its own fails here.
    let mut expected: Vec<_> = ComparisonCircuit::ALL
        .into_iter()
        .flat_map(|circuit| [(circuit, Role::Ceiling), (circuit, Role::Floor)])
        .collect();
    let mut swept = SWEPT.to_vec();
    let key = |&(circuit, role): &(ComparisonCircuit, Role)| format!("{circuit:?} {role:?}");
    expected.sort_by_key(key);
    swept.sort_by_key(key);
    assert_eq!(swept, expected);
}

#[tokio::test]
async fn a_bound_wider_than_the_circuit_is_refused_before_anything_is_sent() {
    // The default circuit holds u32 Bounds; one past its maximum must fail
    // here, as our bug and without the Bound in the text, not as a garbled
    // run the peer would see. Nothing reaches the wire: the far side of the
    // pair is never even run.
    let too_wide = DEFAULT_CIRCUIT.max_bound() + 1;
    let (initiator, _respondent) = duplex_pair((None, None));
    let err = run_sounding(
        Party::Initiator,
        CircuitVariant::CeilingFirst,
        too_wide,
        &initiator,
    )
    .await
    .expect_err("a Bound wider than the circuit must be refused");
    assert!(matches!(err, CoreError::Internal { .. }), "{err:?}");
    assert!(!err.to_string().contains(&too_wide.to_string()), "{err}");
    assert!(initiator.carried.borrow().is_empty(), "a frame was sent");
}

#[tokio::test]
async fn two_sides_on_different_circuits_both_fail_fast_instead_of_hanging() {
    // Without the circuit check this pairing hangs forever: polytune on each
    // side waits for frames the other circuit never sends.
    // With it, both sides see the mismatch at the first sealed frame and say
    // so, as its own error, before any engine frame.
    for (mine, theirs) in [
        (
            ComparisonCircuit::CarryChain32,
            ComparisonCircuit::Compare32,
        ),
        (
            ComparisonCircuit::CarryChain32,
            ComparisonCircuit::Compare64,
        ),
        (
            ComparisonCircuit::CarryChain32,
            ComparisonCircuit::CarryChain64,
        ),
    ] {
        let (initiator, respondent) = duplex_pair((None, None));
        let variant = CircuitVariant::CeilingFirst;
        let run = async {
            tokio::join!(
                run_sounding_with(mine, Party::Initiator, variant, 250_000, &initiator, None),
                run_sounding_with(
                    theirs,
                    Party::Respondent,
                    variant,
                    100_000,
                    &respondent,
                    None
                ),
            )
        };
        let (i, r) = tokio::time::timeout(Duration::from_secs(20), run)
            .await
            .unwrap_or_else(|_| panic!("{mine:?} vs {theirs:?}: still hanging after 20 s"));
        for (who, result) in [("Initiator", i), ("Respondent", r)] {
            assert_eq!(
                result,
                Err(CoreError::CircuitMismatch),
                "{mine:?} vs {theirs:?}: the {who} did not report the mismatch"
            );
        }
        // One check frame each way and nothing after it.
        assert_eq!(
            initiator.carried.borrow().len(),
            1,
            "{mine:?} vs {theirs:?}"
        );
        assert_eq!(
            respondent.carried.borrow().len(),
            1,
            "{mine:?} vs {theirs:?}"
        );
    }
}

#[tokio::test]
async fn ties_are_deals_whichever_bound_the_initiator_holds() {
    // The product rule, called out on its own: ceiling == floor means a deal is
    // possible. Case index 4 of the sweep, run in isolation for both variants.
    for initiator_role in [Role::Ceiling, Role::Floor] {
        let (initiator, respondent) = sounding_as(DEFAULT_CIRCUIT, initiator_role, 7, 7).await;
        let who = initiator_role.as_str();
        assert!(initiator.expect("Initiator"), "{who}: a tie is a deal");
        assert!(respondent.expect("Respondent"), "{who}: a tie is a deal");
    }
}

#[tokio::test]
async fn the_circuit_variant_follows_the_initiators_role_not_the_partys() {
    // The selection rule on its own, without spending a 2PC on it: both parties
    // of a Sounding must pick the *same* circuit, keyed on the Initiator's Role.
    for (initiator_role, expected) in [
        (Role::Ceiling, CircuitVariant::CeilingFirst),
        (Role::Floor, CircuitVariant::FloorFirst),
    ] {
        for party in [Party::Initiator, Party::Respondent] {
            assert_eq!(
                circuit_variant(party, Role::of(party, initiator_role)),
                expected,
                "{party:?} in a {} Sounding picked the wrong circuit",
                initiator_role.as_str()
            );
        }
    }
}

/// The register shape of a compiled circuit, as far as its output frames show
/// it: the register count, the result register, and every output register.
struct OutputShape {
    reg_count: usize,
    result_reg: usize,
    output_regs: BTreeSet<usize>,
}

/// `frame` with the result register's entry blanked, if it is an "output
/// wire shares" frame for `shape`; `None` for any other frame.
///
/// polytune sends that frame as a bincode (legacy: fixed-width, little-endian)
/// `Vec<Option<(bool, Mac)>>` with one slot per register: a u64 length, then
/// per slot a tag byte, 0 for `None` or 1 followed by the share bit and a
/// 16-byte MAC. Exactly the output registers are `Some`. The masked-input
/// frame has the same layout but is `Some` at the input registers, and a
/// register circuit reuses registers, so the result register's index alone
/// does not tell the two apart: the whole set of `Some` slots does.
fn blank_result_share(frame: &[u8], shape: &OutputShape) -> Option<Vec<u8>> {
    let len = u64::from_le_bytes(frame.get(..8)?.try_into().ok()?);
    if len != shape.reg_count as u64 {
        return None;
    }
    let mut at = 8;
    let mut present = BTreeSet::new();
    let mut result_slot = None;
    for reg in 0..shape.reg_count {
        let width = match *frame.get(at)? {
            0 => 1,
            1 => 18,
            _ => return None,
        };
        if width == 18 {
            present.insert(reg);
            if reg == shape.result_reg {
                result_slot = Some(at);
            }
        }
        at += width;
    }
    if at != frame.len() || present != shape.output_regs {
        return None;
    }
    let slot = result_slot?;
    let mut blanked = frame[..slot].to_vec();
    blanked.push(0);
    blanked.extend_from_slice(&frame[slot + 18..]);
    Some(blanked)
}

/// The Initiator's Role in every deviation test.
const DEVIATION_INITIATOR_ROLE: Role = Role::Ceiling;

/// The register shape of the circuit `party` compiles in a deviation test.
fn output_shape_of(party: Party) -> OutputShape {
    let variant = circuit_variant(party, Role::of(party, DEVIATION_INITIATOR_ROLE));
    let program = sounding_core::engine::compile_circuit(DEFAULT_CIRCUIT, variant)
        .expect("the default circuit compiles");
    let register = program.circuit.unwrap_register_ref();
    OutputShape {
        reg_count: register.max_reg_count,
        result_reg: register.output_regs.last().expect("an output").0 as usize,
        output_regs: register.output_regs.iter().map(|r| r.0 as usize).collect(),
    }
}

/// A Sounding in which `deviant` sends its share of the result as `None`
/// instead of its authenticated share. Returns the honest side's outcome, and
/// whether the rewrite actually happened.
async fn result_share_withheld_by(deviant: Party) -> (Result<bool, CoreError>, bool) {
    let shape = output_shape_of(deviant);
    deviating_run(
        deviant,
        Box::new(move |frame| blank_result_share(frame, &shape)),
    )
    .await
}

/// A Sounding in which `deviant` rewrites the first outgoing frame `tamper`
/// returns `Some` for. Returns the honest side's outcome, and whether the
/// rewrite actually happened.
async fn deviating_run(deviant: Party, tamper: Tamper) -> (Result<bool, CoreError>, bool) {
    let initiator_role = DEVIATION_INITIATOR_ROLE;
    let (ceiling, floor) = (250_000, 100_000);
    let variant = |party| circuit_variant(party, Role::of(party, initiator_role));

    let (mut initiator, mut respondent) = duplex_pair((None, None));
    match deviant {
        Party::Initiator => initiator.tamper = Some(tamper),
        Party::Respondent => respondent.tamper = Some(tamper),
    }
    let (honest, dishonest) = match deviant {
        Party::Initiator => (&respondent, &initiator),
        Party::Respondent => (&initiator, &respondent),
    };
    let bound_of = |party| match Role::of(party, initiator_role) {
        Role::Ceiling => ceiling,
        Role::Floor => floor,
    };
    let honest_party = deviant.peer();
    let honest_run = async {
        let outcome = run_sounding_with(
            DEFAULT_CIRCUIT,
            honest_party,
            variant(honest_party),
            bound_of(honest_party),
            honest,
            None,
        )
        .await;
        // Hang up, as a client does when its run ends, so the deviant is not
        // left waiting for a frame that will never come.
        honest.to_peer.lock().await.take();
        outcome
    };
    let dishonest_run = run_sounding_with(
        DEFAULT_CIRCUIT,
        deviant,
        variant(deviant),
        bound_of(deviant),
        dishonest,
        None,
    );
    let (outcome, _) = tokio::time::timeout(Duration::from_secs(60), async {
        tokio::join!(honest_run, dishonest_run)
    })
    .await
    .expect("the run ends");
    (outcome, dishonest.tampered.get())
}

#[tokio::test]
async fn a_withheld_result_share_is_a_deviation_not_a_flipped_answer() {
    // An authenticated share sent as `None` must not be skipped: skipping it
    // leaves the honest side holding its own share alone, which is the true
    // answer XOR the deviant's share bit — a bit the deviant knows. The
    // deviant learns the true answer and chooses whether the honest side sees
    // it negated, while both acks and the check words still agree.
    for deviant in [Party::Respondent, Party::Initiator] {
        let (outcome, tampered) = result_share_withheld_by(deviant).await;
        assert!(
            tampered,
            "{deviant:?}: no output-shares frame was rewritten"
        );
        match outcome {
            Err(e) => assert_eq!(
                e.kind(),
                "counterparty_deviation",
                "{deviant:?} withheld its result share: {e}"
            ),
            Ok(_) => panic!(
                "{deviant:?} withheld its result share and the other side \
                 still reported an answer"
            ),
        }
    }
}

/// Bytes in one encrypted garbled row with two parties: the bincode (legacy)
/// plaintext `(bool, Vec<Mac>, Label)` is 1 + 8 + 2 * 16 + 16 = 57 bytes, and
/// ChaCha20-Poly1305 adds a 16-byte tag.
const GARBLED_ROW_BYTES: usize = 57 + 16;

/// `frame` with every row of its first garbled gate made undecryptable, if it
/// is a "preprocessed gates" frame; `None` for any other frame.
///
/// polytune sends that frame as a bincode (legacy: fixed-width, little-endian)
/// `Vec<GarbledGate>`, a gate being four `Vec<u8>` rows: a u64 gate count,
/// then per row a u64 length and the ciphertext. The whole frame has to parse
/// as exactly that, every row [`GARBLED_ROW_BYTES`] long. The evaluator
/// decrypts one row of each gate and we cannot know which, so all four of the
/// first gate's rows lose their tag.
fn corrupt_first_garbled_gate(frame: &[u8]) -> Option<Vec<u8>> {
    let gates = u64::from_le_bytes(frame.get(..8)?.try_into().ok()?);
    if gates == 0 {
        return None;
    }
    let row_slot = 8 + GARBLED_ROW_BYTES;
    let expected = (gates as usize).checked_mul(4 * row_slot)?.checked_add(8)?;
    if frame.len() != expected {
        return None;
    }
    for row in 0..4 * gates as usize {
        let at = 8 + row * row_slot;
        let len = u64::from_le_bytes(frame[at..at + 8].try_into().ok()?);
        if len != GARBLED_ROW_BYTES as u64 {
            return None;
        }
    }
    let mut corrupted = frame.to_vec();
    for row in 0..4 {
        corrupted[8 + row * row_slot + row_slot - 1] ^= 1;
    }
    Some(corrupted)
}

#[tokio::test]
async fn an_undecryptable_garbled_row_is_a_deviation_not_a_crash() {
    // The garbler (the Respondent, polytune's party 1; the evaluator is party
    // 0) sends the garbled gates; the evaluator decrypts one row of each. A row
    // that does not decrypt is the garbler's doing, and must come back as an
    // error the evaluator can report, not a panic: in the browser a panic
    // traps the wasm page.
    let deviant = Party::Respondent;
    let (outcome, tampered) = deviating_run(deviant, Box::new(corrupt_first_garbled_gate)).await;
    assert!(tampered, "no garbled-gates frame was rewritten");
    match outcome {
        Err(e) => assert_eq!(
            e.kind(),
            "counterparty_deviation",
            "the garbler sent an undecryptable row: {e}"
        ),
        Ok(_) => panic!("the garbler sent an undecryptable row and the evaluator still answered"),
    }
}

/// `frame` with a mask claimed for the last register, if it is a "masked
/// inputs" frame for `shape` whose last register has none; `None` for any
/// other frame.
///
/// polytune sends that frame as a bincode (legacy: fixed-width, little-endian)
/// `Vec<Option<bool>>` with one slot per register: a u64 length, then per slot
/// a tag byte, 0 for `None` or 1 followed by the bit. A register circuit puts
/// its inputs in the first registers, so the last one is never an input.
fn claim_mask_for_last_register(frame: &[u8], shape: &OutputShape) -> Option<Vec<u8>> {
    let len = u64::from_le_bytes(frame.get(..8)?.try_into().ok()?);
    if len != shape.reg_count as u64 {
        return None;
    }
    let mut at = 8;
    let mut last_slot = 0;
    let mut any = false;
    for _ in 0..shape.reg_count {
        last_slot = at;
        at += match *frame.get(at)? {
            0 => 1,
            1 if matches!(frame.get(at + 1)?, 0 | 1) => {
                any = true;
                2
            }
            _ => return None,
        };
    }
    if at != frame.len() || !any || frame[last_slot] != 0 {
        return None;
    }
    let mut claimed = frame[..last_slot].to_vec();
    claimed.extend_from_slice(&[1, 0]);
    Some(claimed)
}

#[tokio::test]
async fn a_mask_for_a_register_that_is_no_input_is_a_deviation_not_a_crash() {
    // The evaluator (the Initiator, polytune's party 0) broadcasts a mask per
    // input register it owns; the garbler answers each mask with that input's
    // label. A mask for a register that is no input has no label to answer
    // with, and must come back as an error, not an out-of-bounds panic.
    let deviant = Party::Initiator;
    let shape = output_shape_of(deviant);
    let (outcome, tampered) = deviating_run(
        deviant,
        Box::new(move |frame| claim_mask_for_last_register(frame, &shape)),
    )
    .await;
    assert!(tampered, "no masked-inputs frame was rewritten");
    match outcome {
        Err(e) => assert_eq!(
            e.kind(),
            "counterparty_deviation",
            "the evaluator masked a register that is no input: {e}"
        ),
        Ok(_) => {
            panic!("the evaluator masked a register that is no input and the garbler answered")
        }
    }
}

fn code(text: &str) -> Code {
    Code::new(text).expect("a non-empty code")
}

/// Frames one side of the handshake costs: two sends and two receives. The
/// transport counts both directions, which is what makes it a usable "did any
/// engine traffic happen" assertion.
const HANDSHAKE_FRAMES: usize = 4;

/// Runs the handshake on both sides of a healthy pair, returning each side's
/// result and how many frames it moved.
async fn handshake_pair(
    sounding_id: &str,
    attempt: u32,
    initiator_code: &str,
    respondent_code: &str,
) -> (
    (Result<SessionKeys, CoreError>, usize),
    (Result<SessionKeys, CoreError>, usize),
) {
    let (initiator, respondent) = duplex_pair((None, None));
    let (initiator_code, respondent_code) = (code(initiator_code), code(respondent_code));
    let (a, b) = tokio::join!(
        run_handshake(
            Party::Initiator,
            sounding_id,
            attempt,
            &initiator_code,
            &initiator,
        ),
        run_handshake(
            Party::Respondent,
            sounding_id,
            attempt,
            &respondent_code,
            &respondent,
        ),
    );
    ((a, initiator.frames.get()), (b, respondent.frames.get()))
}

#[tokio::test]
async fn a_matching_code_confirms_a_channel_over_the_transport() {
    let ((initiator, sent), (respondent, received)) =
        handshake_pair("snd_handshake", 1, "anchor bagel", "anchor bagel").await;
    let initiator = initiator.expect("the Initiator confirms");
    let respondent = respondent.expect("the Respondent confirms");
    assert_eq!((sent, received), (HANDSHAKE_FRAMES, HANDSHAKE_FRAMES));

    // The two sides really did agree on one channel, not merely on "no error".
    let sealed = initiator.seal(2, b"an engine frame");
    assert_eq!(
        respondent.open(2, &sealed).expect("the peer opens it"),
        b"an engine frame"
    );
}

#[tokio::test]
async fn a_mismatched_code_aborts_before_any_engine_frame() {
    // The PAKE's central claim, at this layer: both sides
    // must stop, both must say *why* in the one way the shell renders
    // differently, and no frame beyond the handshake may have been sent.
    let ((initiator, sent), (respondent, received)) =
        handshake_pair("snd_handshake", 1, "anchor bagel", "anchor cactus").await;
    for side in [initiator, respondent] {
        assert_eq!(
            side.expect_err("a wrong code cannot confirm"),
            CoreError::CodeMismatch
        );
    }
    assert_eq!(
        (sent, received),
        (HANDSHAKE_FRAMES, HANDSHAKE_FRAMES),
        "a failed handshake must not put a single engine frame on the wire"
    );
}

#[tokio::test]
async fn presentation_does_not_decide_whether_two_humans_agree() {
    let ((initiator, _), (respondent, _)) =
        handshake_pair("snd_handshake", 1, "anchor bagel", " Anchor   BAGEL ").await;
    assert!(initiator.is_ok() && respondent.is_ok());
}

#[tokio::test]
async fn every_attempt_runs_a_fresh_handshake() {
    // Fresh ephemerals each time is what makes an attempt's channel its own: a
    // relay that replays one party's handshake into another attempt gets keys
    // that open nothing.
    let ((first, _), _) = handshake_pair("snd_handshake", 1, "anchor bagel", "anchor bagel").await;
    let (_, (later, _)) = handshake_pair("snd_handshake", 2, "anchor bagel", "anchor bagel").await;
    let sealed = first.expect("attempt 1").seal(2, b"an engine frame");
    assert!(
        later.expect("attempt 2").open(2, &sealed).is_err(),
        "a frame from one attempt must not open in another"
    );
}

#[tokio::test]
async fn a_garbled_handshake_frame_is_a_transport_failure_not_a_code_mismatch() {
    // A relay that mangles bytes must not be able to spend an honest client's
    // guessing budget: only a failed key confirmation accuses the code.
    let (initiator, respondent) = duplex_pair((None, None));
    let garbage = async {
        respondent
            .send(Party::Initiator, vec![0u8; 8])
            .await
            .expect("send garbage");
    };
    let mine_code = code("anchor bagel");
    let (_, mine) = tokio::join!(
        garbage,
        run_handshake(Party::Initiator, "snd_handshake", 1, &mine_code, &initiator,),
    );
    let error = mine.expect_err("garbage is not a handshake");
    assert!(
        matches!(error, CoreError::Transport { .. }),
        "expected a transport failure, got {error}"
    );
}

#[tokio::test]
async fn a_dying_transport_fails_fast_as_transport() {
    // The Respondent's session dies ten frames in — deep inside preprocessing.
    // Both parties must surface a retryable transport failure, and neither may
    // hang: `mpc()` has to unwind when a receive can no longer be satisfied.
    let (initiator, respondent) = duplex_pair((None, Some(10)));
    let ceiling_first = CircuitVariant::CeilingFirst;
    let both = tokio::time::timeout(Duration::from_secs(120), async {
        tokio::join!(
            run_sounding(Party::Initiator, ceiling_first, 250_000, &initiator),
            run_sounding(Party::Respondent, ceiling_first, 100_000, &respondent),
        )
    })
    .await
    .expect("a dead transport must fail the protocol, not stall it");

    for (who, result) in [("Initiator", both.0), ("Respondent", both.1)] {
        let error = result.expect_err(&format!("{who} should not have obtained a result bit"));
        assert!(
            matches!(error, CoreError::Transport { .. }),
            "{who}: a dead session is a transport failure, got {error}"
        );
        assert!(
            error.is_retryable(),
            "{who}: transport failures are retryable"
        );
    }
}

/// Both sides of a confirmed handshake, wrapped in the AEAD layer the engine
/// actually runs over.
async fn sealed_pair(
    sounding_id: &str,
    attempt: u32,
) -> (DuplexTransport, DuplexTransport, SessionKeys, SessionKeys) {
    let (initiator, respondent) = duplex_pair((None, None));
    let shared = code("anchor bagel cactus dagger");
    let (i, r) = tokio::join!(
        run_handshake(Party::Initiator, sounding_id, attempt, &shared, &initiator),
        run_handshake(
            Party::Respondent,
            sounding_id,
            attempt,
            &shared,
            &respondent
        ),
    );
    (
        initiator,
        respondent,
        i.expect("the Initiator confirms"),
        r.expect("the Respondent confirms"),
    )
}

const ENGINE_FRAME: &[u8] = b"a polytune frame";

#[tokio::test]
async fn every_frame_after_the_handshake_crosses_the_wire_sealed() {
    let (initiator, respondent, i_keys, r_keys) = sealed_pair("snd_sealed", 1).await;
    let sealed_initiator = SealedTransport::new(&initiator, i_keys);
    let sealed_respondent = SealedTransport::new(&respondent, r_keys);

    sealed_initiator
        .send(Party::Respondent, ENGINE_FRAME.to_vec())
        .await
        .expect("the frame is sent");
    assert_eq!(
        sealed_respondent
            .recv(Party::Initiator)
            .await
            .expect("the peer opens it"),
        ENGINE_FRAME
    );

    // What the relay would have seen is the ciphertext, not the frame: this is
    // the PAKE's central claim at the layer that makes it true.
    let carried = initiator
        .carried
        .borrow()
        .last()
        .cloned()
        .expect("a frame went out");
    assert_ne!(carried, ENGINE_FRAME);
    assert_eq!(carried.len(), ENGINE_FRAME.len() + SEAL_OVERHEAD_BYTES);
    assert!(
        !carried
            .windows(ENGINE_FRAME.len())
            .any(|window| window == ENGINE_FRAME)
    );
}

#[tokio::test]
async fn the_first_sealed_frame_is_sealed_under_seq_two() {
    // The number the two calls of one attempt have to agree on. The handshake
    // spends frames 0 and 1 in each direction, so the first frame after it (in
    // a real run, the circuit check) is the third one this side puts on the wire, and it is sealed under
    // `FIRST_SEALED_SEQ` — not under 0, which is what a wrapper built over a
    // freshly numbered transport at the seam would have used. A frame sealed
    // under the wrong number does not open, so this is the difference between
    // a working split and one that fails on the first engine frame.
    // `_respondent` is the far end of the pair, held only so the wire stays up.
    let (initiator, _respondent, i_keys, r_keys) = sealed_pair("snd_sealed", 1).await;
    let sealed_initiator = SealedTransport::new(&initiator, i_keys);
    sealed_initiator
        .send(Party::Respondent, ENGINE_FRAME.to_vec())
        .await
        .expect("the frame is sent");

    let carried = initiator.carried.borrow();
    assert_eq!(
        carried.len() as u64,
        FIRST_SEALED_SEQ + 1,
        "the handshake spends the frames before FIRST_SEALED_SEQ"
    );
    let first_engine_frame = &carried[FIRST_SEALED_SEQ as usize];
    assert_eq!(
        r_keys
            .open(FIRST_SEALED_SEQ, first_engine_frame)
            .expect("the peer opens the first engine frame at FIRST_SEALED_SEQ"),
        ENGINE_FRAME
    );
    for seq in [0, 1, FIRST_SEALED_SEQ + 1] {
        assert!(
            r_keys.open(seq, first_engine_frame).is_err(),
            "the first engine frame must not open at seq {seq}"
        );
    }
}

#[tokio::test]
async fn a_tampered_frame_accuses_the_counterparty_and_is_never_retried() {
    // A frame that will not open after key confirmation succeeded is not a
    // network flake: whoever is on the other end — the peer or the relay
    // between us — deviated. Retrying it would spend a metered attempt on an
    // adversary.
    let (initiator, respondent, _i_keys, r_keys) = sealed_pair("snd_sealed", 1).await;
    let sealed_respondent = SealedTransport::new(&respondent, r_keys);
    initiator
        .send(Party::Respondent, vec![0u8; 32])
        .await
        .expect("the wire carries anything");

    assert!(sealed_respondent.recv(Party::Initiator).await.is_err());
    assert!(sealed_respondent.saw_a_corrupt_frame());
    let attributed = sealed_respondent.attribute(CoreError::transport("receive failed"));
    assert_eq!(attributed.kind(), "counterparty_deviation");
    assert!(!attributed.is_retryable());
}

#[tokio::test]
async fn a_replayed_frame_does_not_open_at_the_next_sequence_number() {
    let (initiator, respondent, i_keys, r_keys) = sealed_pair("snd_sealed", 1).await;
    let sealed_initiator = SealedTransport::new(&initiator, i_keys);
    let sealed_respondent = SealedTransport::new(&respondent, r_keys);

    sealed_initiator
        .send(Party::Respondent, ENGINE_FRAME.to_vec())
        .await
        .expect("the frame is sent");
    sealed_respondent
        .recv(Party::Initiator)
        .await
        .expect("the first frame opens");

    // The relay sends the very same bytes again. They opened once; they must
    // not open twice, because the sequence number they were sealed under has
    // gone by.
    let replayed = initiator
        .carried
        .borrow()
        .last()
        .cloned()
        .expect("a frame went out");
    initiator
        .send(Party::Respondent, replayed)
        .await
        .expect("the wire carries anything");
    assert!(sealed_respondent.recv(Party::Initiator).await.is_err());
    assert!(sealed_respondent.saw_a_corrupt_frame());
}

#[tokio::test]
async fn a_frame_from_one_attempt_does_not_open_in_the_next() {
    // Fresh keys per attempt, all the way out to the transport: a relay that
    // saves an attempt's frames and replays them into the retry gets nothing.
    let (first, _peer, i_keys, _r_keys) = sealed_pair("snd_sealed", 1).await;
    let stale = SealedTransport::new(&first, i_keys);
    stale
        .send(Party::Respondent, ENGINE_FRAME.to_vec())
        .await
        .expect("the frame is sent");
    let from_attempt_one = first
        .carried
        .borrow()
        .last()
        .cloned()
        .expect("a frame went out");

    let (initiator, respondent, _i_keys, r_keys) = sealed_pair("snd_sealed", 2).await;
    let sealed_respondent = SealedTransport::new(&respondent, r_keys);
    initiator
        .send(Party::Respondent, from_attempt_one)
        .await
        .expect("the wire carries anything");
    assert!(sealed_respondent.recv(Party::Initiator).await.is_err());
    assert!(sealed_respondent.saw_a_corrupt_frame());
}

#[tokio::test]
async fn a_sealed_channel_carries_a_whole_sounding() {
    // The composition, end to end: handshake, then the real engine over the
    // AEAD layer on both sides. polytune never learns it is being sealed.
    let (initiator, respondent, i_keys, r_keys) = sealed_pair("snd_sealed", 1).await;
    let sealed_initiator = SealedTransport::new(&initiator, i_keys);
    let sealed_respondent = SealedTransport::new(&respondent, r_keys);
    let variant = CircuitVariant::CeilingFirst;
    let (i, r) = tokio::join!(
        run_sounding(Party::Initiator, variant, 250_000, &sealed_initiator),
        run_sounding(Party::Respondent, variant, 100_000, &sealed_respondent),
    );
    assert!(i.expect("Initiator"), "250_000 >= 100_000 is a deal");
    assert!(r.expect("Respondent"), "250_000 >= 100_000 is a deal");

    // The handshake's two frames went out in the clear; everything after them
    // carries the AEAD tag.
    let carried = initiator.carried.borrow();
    assert!(carried.len() > 2, "the engine sent no frames at all");
    assert!(
        carried[2..]
            .iter()
            .all(|frame| frame.len() > SEAL_OVERHEAD_BYTES)
    );
    assert!(
        !sealed_initiator.saw_a_corrupt_frame() && !sealed_respondent.saw_a_corrupt_frame(),
        "a healthy Sounding must open every frame it is sent"
    );
}

/// Everything one side's observer was shown, in order.
#[derive(Default)]
struct Watcher {
    seen: RefCell<Vec<Seen>>,
}

/// One event, kept as a test can compare it. The prefix is a copy of a copy —
/// the observer is handed bytes it does not share with the frame.
struct Seen {
    dir: TraceDir,
    phase: String,
    plain_len: usize,
    prefix: Vec<u8>,
}

impl TraceObserver for Watcher {
    fn on_frame(&self, event: TraceEvent<'_>) {
        self.seen.borrow_mut().push(Seen {
            dir: event.dir(),
            phase: event.phase().to_string(),
            plain_len: event.plain_len(),
            prefix: event.prefix().to_vec(),
        });
    }
}

impl Watcher {
    /// The events for one direction, in order — which is the order the shell's
    /// outer events for the same frames arrive in.
    fn going(&self, dir: TraceDir) -> Vec<(String, usize, Vec<u8>)> {
        self.seen
            .borrow()
            .iter()
            .filter(|seen| seen.dir == dir)
            .map(|seen| (seen.phase.clone(), seen.plain_len, seen.prefix.clone()))
            .collect()
    }
}

/// The phase labels polytune really passes, observed from a whole run. Pinned
/// here because the trace panel renders them as headings and calls them
/// "polytune's label" — if a polytune bump renames one, this is where we
/// find out rather than in a browser.
const POLYTUNE_PHASES: &[&str] = &[
    "RNG comm",
    "RNG ver",
    "CO_OT_s",
    "CO_OT_r",
    "CO_OT_c0c1",
    "ALSZ_OT_setup",
    "KOS_OT_x_t0_t1",
    "KOS_OT_corr",
    "fabitn",
    "fashare comm",
    "fashare ver",
    "fashare di_bi",
    "haand",
    "flaand",
    "flaand comm",
    "flaand hash",
    "dvalue",
    "faand",
    "preprocessed gates",
    "wire shares",
    "masked inputs",
    "labels",
    "output wire shares",
    "lambda",
];

/// The distinct labels one side was shown, in the order they first appeared.
fn distinct(watching: &Watcher) -> Vec<String> {
    let mut labels: Vec<String> = Vec::new();
    for seen in watching.seen.borrow().iter() {
        if !labels.contains(&seen.phase) {
            labels.push(seen.phase.clone());
        }
    }
    labels
}

#[tokio::test]
async fn a_watching_human_is_shown_every_plaintext_frame_and_no_more_of_it() {
    // The display observer, over a real run: the phase labels are polytune's
    // own, the lengths are the plaintext's, and the bytes stop at 32 whatever
    // the frame's size. Run on the default circuit, which Soundings ship with,
    // and on the 64-bit spec, whose preprocessing is the one bulky enough to
    // dwarf the 32-byte window.
    for circuit in [DEFAULT_CIRCUIT, ComparisonCircuit::Compare64] {
        let (initiator, respondent, i_keys, r_keys) = sealed_pair("snd_trace", 1).await;
        let sealed_initiator = SealedTransport::new(&initiator, i_keys);
        let sealed_respondent = SealedTransport::new(&respondent, r_keys);
        let (watching, peer_watching) = (Watcher::default(), Watcher::default());
        let variant = CircuitVariant::CeilingFirst;
        let (i, r) = tokio::join!(
            run_sounding_with(
                circuit,
                Party::Initiator,
                variant,
                250_000,
                &sealed_initiator,
                Some(&watching),
            ),
            run_sounding_with(
                circuit,
                Party::Respondent,
                variant,
                100_000,
                &sealed_respondent,
                Some(&peer_watching),
            ),
        );
        assert!(i.expect("Initiator") && r.expect("Respondent"));

        let sent = watching.going(TraceDir::Send);
        assert!(!sent.is_empty(), "the engine sent nothing at all");
        // The first sealed frame each way is the circuit check, and only it.
        for side in [&watching, &peer_watching] {
            for dir in [TraceDir::Send, TraceDir::Recv] {
                let frames = side.going(dir);
                assert_eq!(frames[0].0, CIRCUIT_CHECK_PHASE, "{circuit:?} {dir:?}");
                assert_eq!(frames[0].1, CIRCUIT_CHECK_BYTES, "{circuit:?} {dir:?}");
                assert!(frames[1..].iter().all(|f| f.0 != CIRCUIT_CHECK_PHASE));
            }
        }
        for side in [&watching, &peer_watching] {
            for (phase, plain_len, prefix) in side
                .going(TraceDir::Send)
                .iter()
                .chain(side.going(TraceDir::Recv).iter())
            {
                assert!(
                    POLYTUNE_PHASES.contains(&phase.as_str()) || phase == CIRCUIT_CHECK_PHASE,
                    "polytune labelled a frame {phase:?}, which this test has never seen: {:?}",
                    distinct(side)
                );
                assert!(
                    prefix.len() <= TRACE_PREFIX_LIMIT,
                    "a {plain_len}-byte frame was shown {} bytes wide",
                    prefix.len()
                );
                assert_eq!(prefix.len(), (*plain_len).min(TRACE_PREFIX_LIMIT));
            }
        }
        // The beats the drawer groups the run into, in the order a human sees them:
        // preprocessing's bulk, this party's input, and the evaluator's last frame.
        for landmark in ["preprocessed gates", "masked inputs", "lambda"] {
            assert!(
                distinct(&watching).iter().any(|seen| seen == landmark),
                "no frame was labelled {landmark:?}"
            );
        }
        // The 64-bit spec's `preprocessed gates` frame is ~143 KB; the 32-bit
        // chain's whole run has no frame over ~11 KB
        // (`docs/measurements/and-count.md`).
        if circuit == ComparisonCircuit::Compare64 {
            assert!(
                sent.iter().any(|(_, plain_len, _)| *plain_len > 100_000),
                "the bulky preprocessing frame is missing from the trace"
            );
        }

        // The pairing rule the two layers are read with: the nth engine frame
        // this side sent is the envelope at `FIRST_SEALED_SEQ + n`, and its
        // sealed size is the plaintext length the observer reported plus the
        // AEAD tag. This is the byte arithmetic the drawer displays, and it is
        // computed from real numbers on both ends of the seam.
        let carried = initiator.carried.borrow();
        assert_eq!(
            carried.len() - FIRST_SEALED_SEQ as usize,
            sent.len(),
            "the observer saw a different number of frames than the wire carried"
        );
        for (index, (_, plain_len, prefix)) in sent.iter().enumerate() {
            let on_the_wire = &carried[FIRST_SEALED_SEQ as usize + index];
            assert_eq!(
                on_the_wire.len(),
                plain_len + SEAL_OVERHEAD_BYTES,
                "frame {index} does not pair with the envelope at seq {}",
                FIRST_SEALED_SEQ as usize + index
            );
            // And the two layers really do look nothing alike: what the human is
            // shown of the plaintext is not in the ciphertext the relay carried.
            assert!(
                prefix.len() < TRACE_PREFIX_LIMIT
                    || !on_the_wire.windows(prefix.len()).any(|w| w == prefix),
                "frame {index}'s plaintext head survived into the sealed frame"
            );
        }

        // Both sides watch their own halves of the same conversation, so what one
        // sent is what the other received — the same lengths, in the same order.
        assert_eq!(
            sent.iter()
                .map(|(_, plain_len, _)| *plain_len)
                .collect::<Vec<_>>(),
            peer_watching
                .going(TraceDir::Recv)
                .iter()
                .map(|(_, plain_len, _)| *plain_len)
                .collect::<Vec<_>>(),
        );
    }
}

#[tokio::test]
async fn the_handshake_frames_are_shown_whole_because_they_travel_whole() {
    // Where the two layers have not diverged yet: seq 0 and 1 are the PAKE and
    // travel unsealed by construction, so the plaintext the observer is shown
    // *is* the ciphertext the relay carried, byte for byte. That is the exhibit
    // — sealing starts the moment the key exists, and the drawer can show it.
    let (initiator, respondent) = duplex_pair((None, None));
    let shared = code("anchor bagel cactus dagger");
    let watching = Watcher::default();
    let (i, r) = tokio::join!(
        run_handshake_traced(
            Party::Initiator,
            "snd_trace",
            1,
            &shared,
            &initiator,
            Some(&watching),
        ),
        run_handshake(Party::Respondent, "snd_trace", 1, &shared, &respondent),
    );
    i.expect("the Initiator confirms");
    r.expect("the Respondent confirms");

    let sent = watching.going(TraceDir::Send);
    let received = watching.going(TraceDir::Recv);
    assert_eq!((sent.len(), received.len()), (2, 2));
    let carried = initiator.carried.borrow();
    assert_eq!(carried.len(), FIRST_SEALED_SEQ as usize);
    for (seq, (phase, plain_len, prefix)) in sent.iter().enumerate() {
        // The label is ours, not polytune's: no engine has started.
        assert_eq!(phase, HANDSHAKE_PHASE);
        assert!(!POLYTUNE_PHASES.contains(&phase.as_str()));
        assert_eq!(*plain_len, carried[seq].len());
        assert_eq!(prefix.as_slice(), &carried[seq][..prefix.len()]);
        assert!(prefix.len() <= TRACE_PREFIX_LIMIT);
    }
    assert!(
        received
            .iter()
            .all(|(phase, plain_len, _)| phase == HANDSHAKE_PHASE && *plain_len > 0)
    );
}

#[tokio::test]
async fn a_failed_confirmation_still_shows_what_crossed() {
    // A mismatched code is the moment the panel exists for: two frames each
    // way, then nothing. What the observer saw must not depend on the answer.
    let (initiator, respondent) = duplex_pair((None, None));
    let watching = Watcher::default();
    let (mine, theirs) = (code("anchor bagel"), code("anchor cactus"));
    let (i, r) = tokio::join!(
        run_handshake_traced(
            Party::Initiator,
            "snd_trace",
            1,
            &mine,
            &initiator,
            Some(&watching),
        ),
        run_handshake(Party::Respondent, "snd_trace", 1, &theirs, &respondent),
    );
    assert_eq!(i.expect_err("the codes differ"), CoreError::CodeMismatch);
    assert!(r.is_err());
    assert_eq!(watching.seen.borrow().len(), HANDSHAKE_FRAMES);
}

#[tokio::test]
async fn a_run_nobody_watches_is_the_run_we_had() {
    // The observer is not allowed to be a thing the protocol notices. An
    // unwatched run must put the same frames on the wire, in the same order and
    // at the same sizes, as a watched one — the bytes themselves differ between
    // any two runs, because every attempt draws fresh keys and polytune its own
    // randomness, so the wire's shape is what can be compared.
    let watched = {
        let (initiator, respondent, i_keys, r_keys) = sealed_pair("snd_trace", 1).await;
        let sealed_initiator = SealedTransport::new(&initiator, i_keys);
        let sealed_respondent = SealedTransport::new(&respondent, r_keys);
        let watching = Watcher::default();
        let (i, r) = tokio::join!(
            run_sounding_traced(
                Party::Initiator,
                CircuitVariant::CeilingFirst,
                250_000,
                &sealed_initiator,
                Some(&watching),
            ),
            run_sounding(
                Party::Respondent,
                CircuitVariant::CeilingFirst,
                100_000,
                &sealed_respondent,
            ),
        );
        assert!(i.expect("Initiator") && r.expect("Respondent"));
        let sizes: Vec<usize> = initiator.carried.borrow().iter().map(Vec::len).collect();
        sizes
    };
    let unwatched = {
        let (initiator, respondent, i_keys, r_keys) = sealed_pair("snd_trace", 1).await;
        let sealed_initiator = SealedTransport::new(&initiator, i_keys);
        let sealed_respondent = SealedTransport::new(&respondent, r_keys);
        let (i, r) = tokio::join!(
            run_sounding(
                Party::Initiator,
                CircuitVariant::CeilingFirst,
                250_000,
                &sealed_initiator,
            ),
            run_sounding(
                Party::Respondent,
                CircuitVariant::CeilingFirst,
                100_000,
                &sealed_respondent,
            ),
        );
        assert!(i.expect("Initiator") && r.expect("Respondent"));
        let sizes: Vec<usize> = initiator.carried.borrow().iter().map(Vec::len).collect();
        sizes
    };
    assert_eq!(watched, unwatched);
}

/// The fused path: both halves of an attempt run as one call — handshake, the
/// AEAD wrapper over the *same* transport, the engine, then the hash of
/// everything that crossed. Nothing stands between the handshake and the
/// wrapper, and nothing is re-created.
async fn fused_attempt(
    party: Party,
    role: Role,
    sounding_id: &str,
    attempt: u32,
    bound: u64,
    transport: DuplexTransport,
) -> (bool, TranscriptHash) {
    let shared = code("anchor bagel cactus dagger");
    let keys = run_handshake(party, sounding_id, attempt, &shared, &transport)
        .await
        .expect("the codes match");
    let sealed = SealedTransport::new(&transport, keys);
    let deal_possible = run_sounding(party, circuit_variant(party, role), bound, &sealed)
        .await
        .expect("a healthy pair completes");
    (
        deal_possible,
        transport.transcript_hash(sounding_id, attempt),
    )
}

/// What step 1 hands back: the transport the handshake ran over and the keys it
/// produced, held together while a human reads four words. `ConfirmedSession`
/// is this value, on both sides of the wasm boundary.
struct Confirmed {
    transport: DuplexTransport,
    keys: SessionKeys,
}

/// Step 1 of the split path, in the shape the boundary now has: it returns, and
/// what it returns owns the transport rather than handing it on.
async fn confirm_step(
    party: Party,
    sounding_id: &str,
    attempt: u32,
    transport: DuplexTransport,
) -> Confirmed {
    let shared = code("anchor bagel cactus dagger");
    let keys = run_handshake(party, sounding_id, attempt, &shared, &transport)
        .await
        .expect("the codes match");
    Confirmed { transport, keys }
}

/// Step 2 of the split path. It consumes the confirmed channel, seals over the
/// transport step 1 left it, and hashes what that transport carried — both
/// calls' worth.
async fn run_step(
    confirmed: Confirmed,
    party: Party,
    role: Role,
    sounding_id: &str,
    attempt: u32,
    bound: u64,
) -> (bool, TranscriptHash) {
    let Confirmed { transport, keys } = confirmed;
    let sealed = SealedTransport::new(&transport, keys);
    let deal_possible = run_sounding(party, circuit_variant(party, role), bound, &sealed)
        .await
        .expect("a healthy pair completes");
    (
        deal_possible,
        transport.transcript_hash(sounding_id, attempt),
    )
}

#[tokio::test]
async fn the_split_path_hashes_what_the_fused_path_hashed() {
    // The equivalence the two-step product rests on: an attempt driven as two
    // calls is the same attempt on the wire as one fused call, so the
    // transcript hash — and with it the result SAS both humans read out —
    // is unchanged for the same run.
    //
    // It cannot be pinned with a golden hash taken from fused code: every
    // attempt draws fresh PAKE ephemerals and polytune's own randomness, so no
    // two runs of anything hash alike. What is pinned instead is stronger for
    // being about a live run — the fused sequence above, the same steps in
    // one call, plays one party against the split sequence as the
    // other, over one wire. A seam that reset a counter or a hasher, or that
    // put anything of its own between the two calls, would leave the two ends
    // acking different transcripts.
    let (fused_side, split_side) = duplex_pair((None, None));
    let (fused, split) = tokio::join!(
        fused_attempt(
            Party::Initiator,
            Role::Ceiling,
            "snd_split",
            1,
            250_000,
            fused_side,
        ),
        async {
            let confirmed = confirm_step(Party::Respondent, "snd_split", 1, split_side).await;
            run_step(
                confirmed,
                Party::Respondent,
                Role::Floor,
                "snd_split",
                1,
                100_000,
            )
            .await
        },
    );

    let (fused_bit, fused_hash) = fused;
    let (split_bit, split_hash) = split;
    assert!(fused_bit && split_bit, "250_000 >= 100_000 is a deal");
    assert_eq!(
        fused_hash, split_hash,
        "the split path hashed a different transcript than its fused peer"
    );
    assert_eq!(
        Sas::for_result(&fused_hash),
        Sas::for_result(&split_hash),
        "the two parties would read out different result words"
    );
}

#[tokio::test]
async fn the_product_bound_domain_is_enforced_at_the_api_boundary() {
    // The engine itself takes any u64 (the sweep above drives `u64::MAX`); the
    // `1..=10^9` cap belongs to the user-facing boundary.
    assert!(validate_bound(0).is_err());
    assert!(validate_bound(1).is_ok());
    assert!(validate_bound(1_000_000_000).is_ok());
    assert!(validate_bound(1_000_000_001).is_err());
}

/// Records when the release hook fired: how many frames its own side had
/// already put on the wire at that moment.
struct ReleaseRecorder<'a> {
    side: &'a DuplexTransport,
    fired_after: RefCell<Vec<usize>>,
}

impl ReleaseObserver for ReleaseRecorder<'_> {
    fn on_output_release(&self) {
        self.fired_after
            .borrow_mut()
            .push(self.side.carried.borrow().len());
    }
}

#[tokio::test]
async fn each_side_hears_its_release_just_before_the_frame_that_lets_the_other_open_the_result() {
    // The Respondent's last frame is its output-wire shares: once the
    // evaluator has it, the evaluator can compute the bit. The Initiator's
    // last frame is its `lambda`: once the Respondent has it, the Respondent
    // can. Either way nothing the sender does afterwards takes that back, so
    // a client that sent one must never run a second comparison. The hook
    // fires exactly once per side, before that side's last frame reaches the
    // transport.
    let (initiator, respondent, i_keys, r_keys) = sealed_pair("snd_release", 1).await;
    let sealed_initiator = SealedTransport::new(&initiator, i_keys);
    let sealed_respondent = SealedTransport::new(&respondent, r_keys);
    let initiator_hears = ReleaseRecorder {
        side: &initiator,
        fired_after: RefCell::new(Vec::new()),
    };
    let respondent_hears = ReleaseRecorder {
        side: &respondent,
        fired_after: RefCell::new(Vec::new()),
    };
    let (i, r) = tokio::join!(
        run_sounding_guarded(
            Party::Initiator,
            CircuitVariant::CeilingFirst,
            250_000,
            &sealed_initiator,
            None,
            Some(&initiator_hears),
        ),
        run_sounding_guarded(
            Party::Respondent,
            CircuitVariant::CeilingFirst,
            100_000,
            &sealed_respondent,
            None,
            Some(&respondent_hears),
        ),
    );
    assert!(i.expect("Initiator") && r.expect("Respondent"));

    assert_eq!(
        *initiator_hears.fired_after.borrow(),
        vec![initiator.carried.borrow().len() - 1],
        "the evaluator's hook fires once, before its `lambda`, its last frame"
    );
    let total = respondent.carried.borrow().len();
    assert_eq!(
        *respondent_hears.fired_after.borrow(),
        vec![total - 1],
        "the hook fires once, with every Respondent frame but the last already sent"
    );
}
