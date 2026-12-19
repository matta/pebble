check *args:
    cargo fmt -- --check
    cargo clippy --workspace --all-targets -- -D warnings
    cargo xtask check {{args}}
    cargo pebble check

gauntlet: check test

test:
    cargo test --workspace

fix:
    cargo fmt
    cargo clippy --fix --workspace --all-targets --allow-dirty --allow-staged
    cargo pebble check --fix

# Install the pebble binary to the Cargo bin directory
install:
    cargo install --path crates/pebble --force

# Fuzz each target in turn for this many seconds (10 minutes in all by default); see fuzz/README.md
fuzz seconds="300": (fuzz-target "parse_file" seconds) (fuzz-target "round_trip" seconds)

# Fuzz one target; extra args go to libFuzzer
fuzz-target target seconds="300" *args: _fuzz-lock
    mkdir -p fuzz/corpus/{{target}}
    cargo +nightly fuzz run --sanitizer none {{target}} fuzz/corpus/{{target}} $(ls -d fuzz/seeds/{{target}} 2>/dev/null) -- \
        -max_total_time={{seconds}} -max_len=512 -timeout=10 -dict=fuzz/yaml.dict {{args}}

# Run one saved input, such as a crash file
fuzz-replay target file: _fuzz-lock
    cargo +nightly fuzz run --sanitizer none {{target}} {{file}}

# Shrink a crash file
fuzz-min target file: _fuzz-lock
    cargo +nightly fuzz tmin --sanitizer none --runs 100000 {{target}} {{file}}

# Fuzz the dependency versions that Pebble ships with; Cargo adds the fuzz-only ones
_fuzz-lock:
    test fuzz/Cargo.lock -nt Cargo.lock || cp Cargo.lock fuzz/Cargo.lock
