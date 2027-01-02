// Verus specification of the piece-layout arithmetic used by both libraries.
//
// These functions model, not call, `blood/model.blood::piece_count` and the
// `rust`/`blood` piece-length helpers. The relation is stated in each `spec
// fn` doc-comment and re-checked by executable tests in both implementations
// (see `blood/model_proof_tests.blood` and `rust/tests/piece_layout.rs`).
//
// Verification: `just verify-rust-verus` (requires the Verus toolchain).
// This file is not part of the Cargo build.

use vstd::prelude::*;

verus! {

spec fn piece_count(total: nat, piece_len: nat) -> nat
    recommends piece_len > 0
{
    (total + piece_len - 1) / piece_len
}

// Renders the implementation's branch `whole + (total % len != 0)` as the
// ceiling division above; the equality is the proof obligation.
proof fn ceiling_matches_remainder(total: nat, piece_len: nat)
    requires
        piece_len > 0,
    ensures
        (total / piece_len) + (if total % piece_len == 0 { 0 } else { 1 }) == piece_count(total, piece_len),
{
    let whole = total / piece_len;
    let rem = total % piece_len;
    if rem == 0 {
        assert(total == whole * piece_len) by (nonlinear_arith)
            requires piece_len > 0, whole == total / piece_len, rem == 0;
    } else {
        assert(total == whole * piece_len + rem) by (nonlinear_arith)
            requires piece_len > 0, whole == total / piece_len, rem == total % piece_len, rem != 0;
        assert(rem < piece_len) by (nonlinear_arith)
            requires rem == total % piece_len, piece_len > 0;
    }
}

// The last piece is the remainder unless it is zero, in which case the payload
// divides evenly and the last piece is a full one.
spec fn last_piece_len(total: nat, piece_len: nat) -> nat
    recommends piece_len > 0
{
    if total % piece_len == 0 { piece_len } else { total % piece_len }
}

proof fn last_piece_is_positive_and_bounded(total: nat, piece_len: nat)
    requires
        piece_len > 0,
        total > 0,
    ensures
        last_piece_len(total, piece_len) > 0,
        last_piece_len(total, piece_len) <= piece_len,
{
    let rem = total % piece_len;
    if rem == 0 {
        assert(last_piece_len(total, piece_len) == piece_len);
    } else {
        assert(rem > 0 && rem < piece_len) by (nonlinear_arith)
            requires rem == total % piece_len, piece_len > 0, rem != 0;
    }
}

// Byte spans cover the payload exactly: the last byte offset is total - 1.
proof fn piece_offsets_cover_payload(total: nat, piece_len: nat)
    requires
        piece_len > 0,
        total > 0,
    ensures
        (piece_count(total, piece_len) - 1) * piece_len < total < piece_count(total, piece_len) * piece_len,
{
    let count = piece_count(total, piece_len);
    let whole = total / piece_len;
    assert(1 <= count) by (nonlinear_arith)
        requires count == (total + piece_len - 1) / piece_len, total > 0, piece_len > 0;
    assert(whole < count) by (nonlinear_arith)
        requires count == (total + piece_len - 1) / piece_len, whole == total / piece_len, total > 0, piece_len > 0;
    assert(count * piece_len >= total) by (nonlinear_arith)
        requires count == (total + piece_len - 1) / piece_len, total > 0, piece_len > 0;
    assert((count - 1) * piece_len < total) by (nonlinear_arith)
        requires count == (total + piece_len - 1) / piece_len, total > 0, piece_len > 0, 1 <= count;
}

fn main() {}

}
