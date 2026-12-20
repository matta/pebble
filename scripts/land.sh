#!/usr/bin/env bash
set -euo pipefail

# Wrapped in main() so bash parses the whole script into memory before
# running git switch/merge, which may replace or remove this file on disk.
main() {
    if [ "$#" -gt 1 ]; then
        echo "usage: $0 [branch]" >&2
        exit 1
    fi

    if [ -n "$(git status --porcelain)" ]; then
        echo "error: working tree is not clean; commit or discard changes first" >&2
        exit 1
    fi

    local current
    current="$(git branch --show-current)"
    if [ -z "$current" ]; then
        echo "error: HEAD is detached; switch to main or a branch first" >&2
        exit 1
    fi

    local target="${1:-}"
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
}

main "$@"
