// The Sounding comparison circuit.
//
// Party 0 (Initiator) and Party 1 (Respondent) each supply one Bound.
// The function returns exactly one bit: `deal_possible`. Of the compiled
// circuit's other opened wires (garble_lang's panic record), every one is
// proved constant by `crates/core/examples/prove_carry_chain.sh`.
//
// Ties are deals: `ceiling == floor` yields `true`.
pub fn main(ceiling: u64, floor: u64) -> bool {
    ceiling >= floor
}
