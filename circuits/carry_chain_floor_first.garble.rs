// The carry chain, 64-bit Bounds, floor-first variant.
//
// Same function as `carry_chain.garble.rs` with the arguments swapped, for
// Soundings whose Initiator holds the Floor (see `compare_floor_first.garble.rs`
// for why the circuit moves rather than the party indices). Proved equal to
// `compare_floor_first.garble.rs` by `crates/core/examples/prove_carry_chain.sh`.
//
// Ties are deals: `ceiling == floor` yields `true`.
pub fn main(floor: u64, ceiling: u64) -> bool {
    let mut carry = true;
    for i in 0u8..64u8 {
        let x = ((ceiling >> i) & 1u64) == 1u64;
        let y = ((floor >> i) & 1u64) == 1u64;
        carry = carry ^ ((x ^ carry) & (!y ^ carry));
    }
    carry
}
