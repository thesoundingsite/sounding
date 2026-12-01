// The Sounding comparison circuit, 32-bit Bounds, floor-first variant.
//
// `compare_u32.garble.rs` with the arguments swapped, for Soundings whose
// Initiator holds the Floor (see `compare_floor_first.garble.rs`).
//
// Ties are deals: `ceiling == floor` yields `true`.
pub fn main(floor: u32, ceiling: u32) -> bool {
    ceiling >= floor
}
