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

# Land a branch (or local main commits) onto main with --no-ff, gauntlet, and push
land branch="":
    #!/usr/bin/env bash
    set -euo pipefail

    if [ -n "$(git status --porcelain)" ]; then
        echo "error: working tree is not clean; commit or discard changes first" >&2
        exit 1
    fi

    current="$(git branch --show-current)"
    if [ -z "$current" ]; then
        echo "error: HEAD is detached; switch to main or a branch first" >&2
        exit 1
    fi

    target="{{branch}}"
    if [ -z "$target" ] && [ "$current" != "main" ]; then
        target="$current"
    fi

    if [ -n "$target" ]; then
        case "$target" in
            -*)
                echo "error: invalid branch name '$target'" >&2
                exit 1
                ;;
            main)
                echo "error: cannot merge main into main; run 'just land' without arguments on main" >&2
                exit 1
                ;;
        esac
        if ! git show-ref --verify --quiet "refs/heads/$target"; then
            echo "error: local branch '$target' does not exist" >&2
            exit 1
        fi
        if [ "$current" != "main" ]; then
            if ! git switch main; then
                echo "hint: if main is checked out in another worktree, run 'just land $target' there" >&2
                exit 1
            fi
        fi
    fi

    git fetch origin main

    if git merge-base --is-ancestor main origin/main; then
        git merge --ff-only origin/main
    elif ! git merge-base --is-ancestor origin/main main; then
        echo "error: local main has diverged from origin/main; move local commits to a branch (git branch <name> && git reset --hard origin/main) and run 'just land <name>'" >&2
        exit 1
    fi

    if [ -n "$target" ]; then
        if git merge-base --is-ancestor "$target" main; then
            echo "nothing to land: '$target' is already merged into main" >&2
            exit 1
        fi
        git merge --no-ff --no-edit "$target"
    elif [ "$(git rev-parse main)" = "$(git rev-parse origin/main)" ]; then
        echo "nothing to land: main is already up to date with origin/main" >&2
        exit 1
    fi

    if ! just gauntlet; then
        if [ -n "$target" ]; then
            echo "error: gauntlet failed after merging '$target' into main (not pushed); fix here and re-run 'just land', or undo the merge with 'git reset --hard ORIG_HEAD'" >&2
        fi
        exit 1
    fi

    git push origin main

    if [ -n "$target" ]; then
        echo "Landed '$target' onto main. Delete the branch when ready: git branch -d $target"
    fi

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
