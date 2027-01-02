set shell := ["nu", "-c"]

check-rust:
    nu scripts/check.nu rust

check-blood:
    nu scripts/check.nu blood

fuzz-blood:
    nu scripts/check.nu blood-fuzz

asan-blood:
    nu scripts/check.nu blood-asan

# Opt-in: verify the same independently authored fixtures in both languages.
parity:
    nu scripts/check.nu parity

coverage-rust:
    nu scripts/coverage.nu

[parallel]
check-all: check-rust check-blood
