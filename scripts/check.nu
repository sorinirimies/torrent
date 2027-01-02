# Run at the checkout root, regardless of the invoking directory.
def main [lane: string] {
    cd ($env.FILE_PWD | path dirname)
    match $lane {
        rust => {
            ^cargo fmt --manifest-path rust/Cargo.toml --all -- --check
            ^cargo clippy --manifest-path rust/Cargo.toml --locked --workspace --all-targets --all-features -- -D warnings
            ^cargo test --manifest-path rust/Cargo.toml --locked --workspace
            with-env {RUSTDOCFLAGS: '-D warnings'} { ^cargo doc --manifest-path rust/Cargo.toml --locked --no-deps }
        }
        blood => {
            ^blood --version
            ^blood check
            ^blood lint
            ^blood test
            ^blood test --release
            ^blood test --guard
        }
        parity => {
            if $nu.os-info.name != 'linux' { error make {msg: 'Native handshake parity is currently verified on Linux only'} }
            ^cargo test --manifest-path rust/Cargo.toml --locked --test handshake
            with-env {BLOOD_NO_VERDICT_CACHE: '1'} { ^blood test handshake_parity_tests.blood }
        }
        _ => { error make {msg: 'Expected rust, blood, or parity'} }
    }
}
