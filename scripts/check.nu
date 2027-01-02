# Run at the checkout root, regardless of the invoking directory.
def require-tool [name: string, hint: string] {
    if (which $name | is-empty) {
        error make {msg: $'($name) is not installed; install it with: ($hint)'}
    }
}

def main [lane: string] {
    cd ($env.FILE_PWD | path dirname)
    match $lane {
        rust => {
            ^cargo fmt --manifest-path rust/Cargo.toml --all -- --check
            ^cargo clippy --manifest-path rust/Cargo.toml --locked --workspace --all-targets --all-features -- -D warnings
            ^cargo build --manifest-path rust/Cargo.toml --locked --workspace
            ^cargo test --manifest-path rust/Cargo.toml --locked --workspace
            with-env {RUSTDOCFLAGS: '-D warnings'} { ^cargo doc --manifest-path rust/Cargo.toml --locked --no-deps }
            # Fuzz targets must keep compiling; running them needs nightly and cargo-fuzz.
            ^cargo check --manifest-path rust/fuzz/Cargo.toml --locked
        }
        rust-fuzz => {
            cd rust
            # cargo-fuzz wraps these binaries; without it, build with nightly and
            # drive libFuzzer directly so the targets still execute.
            let has_cargo_fuzz = (not (which cargo-fuzz | is-empty))
            if $has_cargo_fuzz {
                ^cargo +nightly fuzz build
                for target in [bencode metainfo peer_wire handshake] {
                    ^cargo +nightly fuzz run $target -- -max_total_time=60
                    if $env.LAST_EXIT_CODE != 0 { exit $env.LAST_EXIT_CODE }
                }
            } else {
                with-env {RUSTUP_TOOLCHAIN: 'nightly-2026-12-01'} { ^cargo build --manifest-path fuzz/Cargo.toml --offline -q }
                let build = ($env.PWD | path join fuzz target debug)
                for target in [bencode metainfo peer_wire handshake] {
                    print -e $'libFuzzer: ($target) 20000 inputs'
                    let bin = ($build | path join $target)
                    ^$bin ($'fuzz/corpus/($target)') -runs=20000 -max_len=512
                    if $env.LAST_EXIT_CODE != 0 { exit $env.LAST_EXIT_CODE }
                }
            }
        }
        rust-security => {
            require-tool cargo-audit 'cargo install cargo-audit --locked'
            require-tool cargo-deny 'cargo install cargo-deny --locked'
            cd rust
            ^cargo audit --file Cargo.lock
            ^cargo audit --file fuzz/Cargo.lock
            ^cargo deny --manifest-path Cargo.toml check --config deny.toml
            ^cargo deny --manifest-path fuzz/Cargo.toml check --config deny.toml
        }
        rust-kani => {
            require-tool cargo-kani 'cargo install --locked kani-verifier and cargo kani setup'
            cd rust
            ^cargo kani
        }
        rust-verus => {
            require-tool verus 'see rust/verification/README.md'
            ^verus rust/verification/verus/piece_layout.rs
        }
        blood-model => {
            cd blood
            with-env {BLOOD_NO_VERDICT_CACHE: '1'} {
                ^blood test model_proof_tests.blood --engine native
                ^blood test model_proof_tests.blood --engine native --seeds 4096
            }
        }
        blood => {
            cd blood
            ^blood --version
            ^blood check
            ^blood lint
            ^blood test
            ^blood test --release
            ^blood test --guard
        }
        parity => {
            if $nu.os-info.name != 'linux' { error make {msg: 'Native fixture parity is currently verified on Linux only'} }
            ^cargo test --manifest-path rust/Cargo.toml --locked --test handshake --test peer_wire --test bencode --test metainfo
            cd blood
            with-env {BLOOD_NO_VERDICT_CACHE: '1'} {
                for suite in [handshake_parity_tests.blood frame_parity_tests.blood bencode_parity_tests.blood metainfo_fixture_tests.blood] {
                    ^blood test $suite
                    if $env.LAST_EXIT_CODE != 0 { exit $env.LAST_EXIT_CODE }
                }
            }
        }
        blood-fuzz => {
            cd blood
            with-env {BLOOD_NO_VERDICT_CACHE: '1'} {
                ^blood test parser_fuzz_tests.blood -k 'seeded parsers' --engine native --seeds 4096
                ^blood test parser_fuzz_tests.blood -k 'tape fuzz' --engine vm --fuzz 4096
            }
        }
        blood-asan => {
            if $nu.os-info.name != 'linux' { error make {msg: 'Blood ASan is currently verified on Linux only'} }
            cd blood
            with-env {BLOOD_NO_VERDICT_CACHE: '1'} { ^blood test --asan }
        }
        _ => { error make {msg: $'Unknown check lane: ($lane). Run just --list.'} }
    }
}
