# Rust source coverage. Use LLVM tools compatible with the selected rustc.
def main [] {
    cd ($env.FILE_PWD | path dirname)
    let output = ($env.PWD | path join rust target coverage)
    mkdir $output
    let run = (^mktemp -d ($output | path join 'run.XXXXXXXX') | str trim)
    with-env {
        CARGO_TARGET_DIR: ($output | path join 'build')
        RUSTFLAGS: '-C instrument-coverage'
        LLVM_PROFILE_FILE: ($run | path join '%m-%p.profraw')
    } {
        let build = (^cargo test --manifest-path rust/Cargo.toml --locked --no-run --message-format=json | complete)
        if $build.exit_code != 0 { error make {msg: $build.stderr} }
        let binaries = ($build.stdout | lines | each {|line| $line | from json } | where {|msg| $msg.reason == 'compiler-artifact' and ($msg.executable? != null) } | get executable | uniq)
        ^cargo test --manifest-path rust/Cargo.toml --locked --workspace
        let raw = (glob ($run | path join '*.profraw'))
        let profile = ($run | path join 'coverage.profdata')
        ^llvm-profdata merge -sparse ...$raw -o $profile
        let objects = ($binaries | skip 1 | each {|path| ['-object' $path] } | flatten)
        ^llvm-cov report ($binaries | first) ...$objects $'-instr-profile=($profile)' '-ignore-filename-regex=(/.cargo/|/rust/tests/)'
    }
}
