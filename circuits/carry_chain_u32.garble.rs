// The Sounding comparison circuit as a carry chain, 32-bit Bounds — the
// circuit Soundings run by default.
//
// The chain of `carry_chain.garble.rs` over u32: 32 AND gates. Proved equal to
// `compare_u32.garble.rs` for every input by
// `crates/core/examples/prove_carry_chain.sh`, which keeps that one-liner the
// spec.
//
// Ties are deals: `ceiling == floor` yields `true`.
pub fn main(ceiling: u32, floor: u32) -> bool {
    let mut carry = true;
    for i in 0u8..32u8 {
        let x = ((ceiling >> i) & 1u32) == 1u32;
        let y = ((floor >> i) & 1u32) == 1u32;
        carry = carry ^ ((x ^ carry) & (!y ^ carry));
    }
    carry
}
