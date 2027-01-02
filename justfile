set shell := ["nu", "-c"]

check-rust:
    nu scripts/check.nu rust

check-blood:
    nu scripts/check.nu blood

# Opt-in: verify the same independently authored fixture in both languages.
parity:
    nu scripts/check.nu parity

check-all: check-rust check-blood
