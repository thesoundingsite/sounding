// The Sounding comparison circuit, floor-first variant.
//
// Same function as `compare.garble.rs` — `deal_possible = ceiling >= floor` —
// with the arguments swapped, for Soundings whose Initiator holds the Floor.
//
// polytune ties circuit input slot `i` to party `i`, and party indices never
// move (Initiator = 0 = evaluator, `docs/protocol.md` §4 and §7). Swapping
// the argument order is therefore how a seller-side Initiator supplies a Floor
// without giving up the evaluator seat.
//
// Ties are deals: `ceiling == floor` yields `true`.
pub fn main(floor: u64, ceiling: u64) -> bool {
    ceiling >= floor
}
