set shell := ["nu", "-c"]

check-rust:
    nu scripts/check.nu rust

check-blood:
    nu scripts/check.nu blood

fuzz-blood:
    nu scripts/check.nu blood-fuzz

asan-blood:
    nu scripts/check.nu blood-asan

# Opt-in: coverage-guided fuzzing; needs nightly and cargo-fuzz.
fuzz-rust:
    nu scripts/check.nu rust-fuzz

# Opt-in: dependency advisories and license/source bans; needs cargo-audit and cargo-deny.
audit-rust:
    nu scripts/check.nu rust-security

# Opt-in: bounded Kani proofs; needs cargo-kani.
kani-rust:
    nu scripts/check.nu rust-kani

verus-rust:
    nu scripts/check.nu rust-verus

model-blood:
    nu scripts/check.nu blood-model

# Opt-in: verify the same independently authored fixtures in both languages.
parity:
    nu scripts/check.nu parity

coverage-rust:
    nu scripts/coverage.nu

[parallel]
check-all: check-rust check-blood
