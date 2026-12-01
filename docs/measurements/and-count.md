# AND count of the comparison circuit

What a Sounding's comparison costs depends on its AND gates: those are what
polytune preprocesses and garbles, while XOR and NOT are free. This page
measures the AND count of every circuit compiled into the client, what one
run through polytune costs with each, and the proof that the cheap circuits
compute the same function as the obvious one.

The four circuits are in `circuits/`, each with a `*_floor_first` twin
(arguments swapped; `protocol.md` §5):

| circuit | source | what it is |
|---|---|---|
| `Compare64` | `compare.garble.rs` | the spec: `ceiling >= floor` over `u64` |
| `CarryChain64` | `carry_chain.garble.rs` | a hand-written carry chain over `u64` |
| `Compare32` | `compare_u32.garble.rs` | the spec over `u32` |
| `CarryChain32` | `carry_chain_u32.garble.rs` | the carry chain over `u32`; what Soundings run (`DEFAULT_CIRCUIT`, `crates/core/src/engine.rs`) |

## Reproduce

Inside `nix develop`, from this tree's root:

    cargo run -q -p sounding-core --example and_count --locked
    cargo run -q --release -p sounding-core --example mpc_cost --locked

`and_count` compiles each source as the engine does (register circuit,
garble_lang 0.7.0-alpha.1) with duplicate-gate optimization on (the
engine's setting) and off, and checks each against `>=` with garble_lang's
own evaluator on 5,016 pairs: 16 edge cases (ties, 0, 1, 10^9, the type's
maximum, high-bit cases) and 5,000 deterministic pseudo-random pairs, every
fourth sharing its top 48 bits so the low bits decide. `mpc_cost` runs
`polytune::mpc` for both parties in one process (release build,
current-thread tokio, in-memory channel), party 0 evaluating and both
learning the bit, over 8 pairs per circuit: ties, both orders, 0, 10^9 and
the type's maximum.

## Results: gates

With duplicate-gate optimization on:

| source | AND | XOR | NOT | instructions |
|---|---|---|---|---|
| `Compare64` | 441 | 317 | 190 | 1076 |
| `!(ceiling < floor)`, `u64` | 377 | 315 | 127 | 947 |
| `!(floor > ceiling)`, `u64` | 377 | 315 | 127 | 947 |
| `CarryChain64` | 64 | 190 | 65 | 447 |
| `Compare32` | 217 | 157 | 94 | 532 |
| `CarryChain32` | 32 | 94 | 33 | 223 |

Every source agrees with `>=` on all 5,016 pairs. With the optimization off
the AND counts are identical; only the comparators gain XORs (`Compare64`
381, `Compare32` 189).

**Why the spec costs 441.** garble_lang desugars `a >= b` to
`(a > b) | (a == b)`. Its comparator spends 4 ANDs per bit plus 2 inside two
ORs (`x | y` is `x ^ y ^ (x & y)`); constant-folding the first bit leaves
377. `==` is a 63-AND chain and the final `|` adds one: 377 + 63 + 1 = 441.
So the `<`, `>` and `!` rewrites all land on the comparator's 377. Negating
outside the circuit saves nothing, since NOT is free in garbling.

**The carry chain** computes the carry out of `ceiling + !floor + 1`, which
is 1 exactly when `ceiling >= floor`:

```rust
pub fn main(ceiling: u64, floor: u64) -> bool {
    let mut carry = true;
    for i in 0u8..64u8 {
        let x = ((ceiling >> i) & 1u64) == 1u64;
        let y = ((floor >> i) & 1u64) == 1u64;
        carry = carry ^ ((x ^ carry) & (!y ^ carry));
    }
    carry
}
```

Each step is a majority, one AND per bit. The shifts are by loop constants,
so they compile to wiring, not a shifter.

## Results: one run through polytune

All 8 runs of every circuit return the correct bit to both parties, and
traffic is identical across the 8 pairs, as it must be: it cannot depend on
the inputs.

| | `Compare64` | `CarryChain64` | `Compare32` | `CarryChain32` |
|---|---|---|---|---|
| AND gates | 441 | 64 | 217 | 32 |
| engine bytes, both directions | 1,111,431 | 261,393 | 599,751 | 182,481 |
| frames | 69 | 69 | 69 | 69 |
| time per run, median | 54.0 ms | 41.5 ms | 59.3 ms | 41.3 ms |

Bytes are polytune's plaintext frames; `SealedTransport` adds a fixed
16-byte tag per frame, and the handshake is excluded. The AND-dependent
phases (`ALSZ_OT_setup`, `KOS_OT_corr`, the preprocessed gates,
`flaand comm`) scale with the gate count; about 70 KB per run (the base
OTs, `fabitn`, `fashare`, the input and output phases) is fixed overhead no
circuit change touches. Narrowing to 32 bits also halves the input-side
phases. `mpc_cost` prints the per-phase table.

**What it means.** `CarryChain32` moves 6.1× fewer bytes than `Compare64`
with the same number of frames, so the same number of round trips. Time is
one machine, native code, no network, and varies by several milliseconds
between runs; over a relay, latency is dominated by round trips, so the
practical gain is the bytes not moved on a slow or metered link.

The width is a product limit as well as a cost: the Bound domain is
`1..=MAX_BOUND` with `MAX_BOUND = 10^9` (`crates/protocol-core/src/lib.rs`),
which fits in 30 bits. A `u32` circuit caps Bounds at 2^32 − 1, about
4.3 × 10^9; raising the cap past that, or moving to minor units, is a
circuit change, not a constant.

## Proof: the chains equal the spec for every input

Sampling checks some inputs; this checks all 2^128 of them, so the spec
stays the one-liner and a reader never has to trust the chain's cleverness.

1. **Export.** `crates/core/examples/circuit_blif.rs` compiles each circuit,
   both variants, exactly as the engine does and writes it as BLIF, with
   outputs `result` and `panicked` (garble_lang's has-panicked flag) and
   inputs named by role and bit; and, per circuit, a model of every other
   opened output wire (polytune opens all 162 to both parties) beside one
   holding the constant each wire takes on an all-zero input.
2. **Check the export.** Before writing, it parses each BLIF back, simulates
   it and compares against garble_lang's `circuit.eval` on 2,000 random
   inputs, so the proof covers the circuit garble_lang built.
3. **Prove.** Berkeley ABC's combinational equivalence checker (`cec`)
   compares each pair. A verdict needs ABC's own words ("Networks are
   equivalent" or "NOT EQUIVALENT"); anything else fails.

`crates/core/examples/prove_carry_chain.sh` runs all three steps and the
35 checks, getting ABC from the flake's pinned nixpkgs
(`nix shell --inputs-from`). For each
variant: each chain equals its spec; `Compare64` with its top 32 bits tied
to 0 equals `Compare32`, and unrestricted it does **not**; every
`panicked` output is constant 0, and every opened wire but `result`
equals its constant for every input (garble_lang's panic record carries
constant ones in its span and reason fields, so the constants are not all
zero; a wire that depended on an input would fail whatever the sampled
value), with a control that feeds `result` into one of those wires and
must **not** be equivalent. Once each: each spec's two variants are
equal by role, and a negative control (the 64-bit chain started at `false`,
computing `>`) is **not** equivalent to `Compare64`; the two differ only
on a tie. The script exits non-zero on any unexpected verdict.

**What the proof rests on:** ABC's `cec` is sound; the exporter's simulator
reads BLIF as ABC does; garble_lang's `circuit.eval` matches what polytune
evaluates (the trust the spec circuit needs anyway).

**What it does not establish:** which party feeds which role. The exporter
names inputs through the same mapping the engine uses, so a consistent
party swap would pass. The boundary sweep in `crates/core/tests/sounding.rs`
catches that: it runs real Soundings with asymmetric cases on all four
circuits and both Initiator roles.

**What it does not cover:** the proof is not part of the test suite; it
runs by hand.

## Not measured

- A Sounding over a relay or in a browser: wasm time, phone-network time
  and relay load.
- The floor-first variants' traffic (proved equivalent above; the same
  chain with inputs swapped).
- AND depth. Every circuit here is a serial ripple; depth matters for
  latency only if polytune exploits parallelism, which is not checked.
