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

# Land the current branch on main (or push unpushed commits on main)
land:
    uv run --no-project scripts/land.py

# Test scripts/land.py against temporary Git repositories
test-land:
    uv run --no-project scripts/test_land.py -v

# Install the pebble binary to the Cargo bin directory
install:
    cargo install --path crates/pebble --locked --force

# Fuzz each target in turn for this many seconds (10 minutes in all by default); see fuzz/README.md
fuzz seconds="300": (fuzz-target "parse_file" seconds) (fuzz-target "round_trip" seconds)

# Fuzz one target; extra args go to libFuzzer
fuzz-target target seconds="300" *args: _fuzz-lock
    mkdir -p fuzz/corpus/{{target}}
    cargo +nightly fuzz run --sanitizer none {{target}} fuzz/corpus/{{target}} $(ls -d fuzz/seeds/{{target}} 2>/dev/null) -- \
        -max_total_time={{seconds}} -max_len=512 -timeout=10 -dict=fuzz/yaml.dict {{args}}

# Run one saved input, such as a crash file, with the dependencies of the last fuzz run
fuzz-replay target file:
    cargo +nightly fuzz run --sanitizer none {{target}} {{file}}

# Shrink a crash file
fuzz-min target file:
    cargo +nightly fuzz tmin --sanitizer none --runs 100000 {{target}} {{file}}

# Fuzz the dependency versions that Pebble ships with; Cargo adds the fuzz-only ones.
# Compares with the last copy, not file times, which a fresh checkout makes meaningless.
_fuzz-lock:
    mkdir -p fuzz/target
    cmp -s Cargo.lock fuzz/target/main-Cargo.lock || cp Cargo.lock fuzz/Cargo.lock
    cp Cargo.lock fuzz/target/main-Cargo.lock
