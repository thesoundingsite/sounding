// The Sounding comparison circuit, 32-bit Bounds.
//
// `compare.garble.rs` over u32: the product's Bound domain (1..=10^9) fits in
// 30 bits. On every pair of Bounds below 2^32 it gives the same bit as the
// 64-bit circuit, proved by `crates/core/examples/prove_carry_chain.sh`.
//
// Ties are deals: `ceiling == floor` yields `true`.
pub fn main(ceiling: u32, floor: u32) -> bool {
    ceiling >= floor
}
