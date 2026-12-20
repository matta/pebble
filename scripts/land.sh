#!/usr/bin/env bash
# Land a branch on main, or push the unpushed commits on main.
#
# Rules to keep when changing this script:
#
# 1. Local main moves only after the push succeeds. A branch is merged and
#    tested on a detached checkout of origin/main instead. If main moved first, a
#    failed landing would leave the merge on it, and the next run would see the
#    branch as already merged although origin/main doesn't have it.
# 2. What is pushed is exactly the commit that the gauntlet tested.
# 3. Any failure before the push returns to the starting branch, so that the
#    same command can be run again.
# 4. Main's first parent is always the previous main, so that
#    `git log --first-parent main` lists landings.
# 5. Nothing is forced. If someone else pushes during the gauntlet, our push is
#    rejected, and the next run starts from the new origin/main.
#
# Branches are written as refs/heads/<name> where git accepts it, because git
# resolves a bare name to a tag first. `git switch` is the exception: it takes
# only a bare name, and always means the branch.
#
# This must run on Bash 3.2, the version that macOS ships. That rules out
# mapfile, associative arrays and ${var,,}. Expanding an empty array as
# "${array[@]}" also fails there under `set -u`.
set -euo pipefail

# This exits only the current shell, so don't call functions that use it inside
# $(...): the script could carry on.
die() {
    echo "error: $*" >&2
    exit 1
}

# Stop unless everything in the given worktree is committed.
require_clean() {
    local dir="$1"
    # Check this separately: git status prints nothing for an unfinished merge
    # whose conflicts were all resolved to our side.
    if git -C "$dir" rev-parse --quiet --verify MERGE_HEAD >/dev/null; then
        die "unfinished merge in $dir; commit it first"
    fi
    # Untracked files count too: they may be files that someone forgot to add.
    if [ -n "$(git -C "$dir" status --porcelain)" ]; then
        git -C "$dir" status --short >&2
        die "uncommitted changes in $dir; commit or discard them first"
    fi
}

# Print the path of the worktree that has the given branch checked out, if any.
# Paths can contain spaces, so take the whole line after "worktree ".
worktree_of() {
    git worktree list --porcelain | awk -v ref="branch refs/heads/$1" '
        /^worktree / { path = substr($0, 10) }
        $0 == ref { print path }'
}

run_gauntlet() {
    just gauntlet || die "gauntlet failed; nothing was pushed"
    # The gauntlet tests the files on disk, but the push sends the commit. Cargo
    # can make them differ by rewriting an outdated Cargo.lock.
    if [ -n "$(git status --porcelain)" ]; then
        git status --short >&2
        die "the gauntlet changed files; nothing was pushed. Commit the changes, then land again"
    fi
}

# Go back to the starting branch after a failure. Changes made by the gauntlet
# come along, such as an updated Cargo.lock or a new proptest regression file.
# If they would be overwritten, git refuses to switch. Don't force it with
# --discard-changes: someone may have been editing here in the meantime.
return_to() {
    git switch --quiet "$1" ||
        echo "hint: you are on a detached HEAD; deal with the changes above, then run 'git switch $1'" >&2
}

# Push the commits made directly on main, which is checked out here. There is
# nothing to merge, so main doesn't move and no cleanup is needed.
land_main() {
    if git merge-base --is-ancestor refs/heads/main origin/main; then
        die "nothing to land: origin/main already contains main"
    fi
    # Don't merge origin/main into main here: the first parent would then be our
    # commits, not the previous main.
    if ! git merge-base --is-ancestor origin/main refs/heads/main; then
        die "local main has diverged from origin/main; move local commits to a branch (git branch <name> && git reset --hard origin/main) and run 'just land <name>'"
    fi
    run_gauntlet
    git push origin refs/heads/main:refs/heads/main
}

land_branch() {
    local start="$1" target="$2" worktree main_worktree

    git show-ref --verify --quiet "refs/heads/$target" ||
        die "local branch '$target' does not exist"
    # The branch may be checked out in another worktree, with work that isn't
    # committed yet and so would be left out.
    worktree="$(worktree_of "$target")"
    if [ -n "$worktree" ]; then
        require_clean "$worktree"
    fi
    # Compare with origin/main, not local main: only origin/main shows what has
    # landed.
    if git merge-base --is-ancestor "refs/heads/$target" origin/main; then
        die "nothing to land: origin/main already contains '$target'"
    fi
    # With unpushed commits, local main couldn't fast-forward to the result.
    # Don't include them in the landing: nobody asked to land them.
    if ! git merge-base --is-ancestor refs/heads/main origin/main; then
        git log --oneline origin/main..refs/heads/main >&2
        die "local main has the unpushed commits above; land them first with 'just land' on main, or move them to a branch"
    fi

    # Set the trap before leaving the branch, so that every exit from here on
    # goes back, including `set -e` and Ctrl-C.
    return_branch="$start" # global, because the trap runs outside this function
    trap 'return_to "$return_branch"' EXIT

    # --detach keeps local main where it is, and also works while main is
    # checked out in another worktree.
    git switch --quiet --detach origin/main

    # --no-ff matters most for a branch that has merged main into itself. Git
    # could fast-forward to it, and main's first parent would be the branch.
    # -m keeps "refs/heads/" out of the message and stops git opening an editor.
    if ! git merge --no-ff -m "Merge branch '$target'" "refs/heads/$target"; then
        # Conflicts are resolved on the branch, not here, where the resolution
        # would be on no branch. The abort fails if the merge never started.
        git merge --abort || true
        die "could not merge '$target'; on that branch, run 'git merge origin/main', resolve and commit, then land again"
    fi
    run_gauntlet
    # HEAD is the merge commit. This also updates origin/main in this clone.
    git push origin HEAD:refs/heads/main

    # The branch has landed. What's left is updating local main, which git won't
    # check out here if another worktree has it. Leave that worktree alone, since
    # someone may be working there. The trap goes back to the starting branch.
    main_worktree="$(worktree_of main)"
    if [ -n "$main_worktree" ]; then
        echo "Landed '$target'. Local main is checked out in $main_worktree; run 'git pull --ff-only' there"
        return
    fi
    # End on main, so that the landed branch can be deleted.
    trap - EXIT
    git switch --quiet main
    git merge --quiet --ff-only origin/main
    echo "Landed '$target'. Delete the branch when ready: git branch -d $target"
}

main() {
    [ "$#" -le 1 ] || die "usage: just land [branch]"

    local current target
    # Empty on a detached HEAD, which would leave no branch to return to.
    current="$(git branch --show-current)"
    [ -n "$current" ] || die "HEAD is detached; switch to main or a branch first"
    # `just land` without a branch passes an empty argument, hence :- and not -.
    target="${1:-$current}"

    # Needed even when landing another branch, because this worktree is used for
    # the merge and the gauntlet.
    require_clean "$(git rev-parse --show-toplevel)"
    # Every check below relies on origin/main being up to date.
    git fetch origin main

    if [ "$target" != main ]; then
        land_branch "$current" "$target"
    elif [ "$current" = main ]; then
        land_main
    else
        # The gauntlet would test the files of the current branch, not main's.
        die "switch to main to land its commits"
    fi
}

# Bash reads a script as it runs, and the checkouts above can replace or delete
# this file. Keep all code in functions, and the exit on the same line as the
# call, so that bash never reads the file again after main starts.
main "$@"; exit
