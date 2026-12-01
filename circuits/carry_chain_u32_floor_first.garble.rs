// The carry chain, 32-bit Bounds, floor-first variant.
//
// `carry_chain_u32.garble.rs` with the arguments swapped, for Soundings whose
// Initiator holds the Floor (see `compare_floor_first.garble.rs`). Proved equal
// to `compare_u32_floor_first.garble.rs` by
// `crates/core/examples/prove_carry_chain.sh`.
//
// Ties are deals: `ceiling == floor` yields `true`.
pub fn main(floor: u32, ceiling: u32) -> bool {
    let mut carry = true;
    for i in 0u8..32u8 {
        let x = ((ceiling >> i) & 1u32) == 1u32;
        let y = ((floor >> i) & 1u32) == 1u32;
        carry = carry ^ ((x ^ carry) & (!y ^ carry));
    }
    carry
}
