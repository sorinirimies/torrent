# Run at the checkout root, regardless of the invoking directory.
def main [lane: string] {
    cd ($env.FILE_PWD | path dirname)
    match $lane {
        rust => {
            ^cargo fmt --manifest-path rust/Cargo.toml --all -- --check
            ^cargo clippy --manifest-path rust/Cargo.toml --locked --workspace --all-targets --all-features -- -D warnings
            ^cargo build --manifest-path rust/Cargo.toml --locked --workspace
            ^cargo test --manifest-path rust/Cargo.toml --locked --workspace
            with-env {RUSTDOCFLAGS: '-D warnings'} { ^cargo doc --manifest-path rust/Cargo.toml --locked --no-deps }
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
        _ => { error make {msg: 'Expected rust, blood, parity, blood-fuzz, or blood-asan'} }
    }
}
