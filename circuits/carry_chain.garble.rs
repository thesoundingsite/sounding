// The Sounding comparison circuit as a carry chain, 64-bit Bounds.
//
// Party 0 (Initiator) and Party 1 (Respondent) each supply one Bound; the
// function returns exactly one bit, `deal_possible = ceiling >= floor` (the
// compiled circuit's other opened wires are proved constant), the
// same function as `compare.garble.rs` — proved equal to it for every input
// by `crates/core/examples/prove_carry_chain.sh`, which keeps that one-liner
// the spec.
//
// The carry out of ceiling + !floor + 1 is 1 exactly when ceiling >= floor.
// Each step is a majority, one AND gate per bit: 64 in all, against 441 for
// `ceiling >= floor` as garble_lang compiles it.
//
// Ties are deals: `ceiling == floor` yields `true`.
pub fn main(ceiling: u64, floor: u64) -> bool {
    let mut carry = true;
    for i in 0u8..64u8 {
        let x = ((ceiling >> i) & 1u64) == 1u64;
        let y = ((floor >> i) & 1u64) == 1u64;
        carry = carry ^ ((x ^ carry) & (!y ^ carry));
    }
    carry
}
