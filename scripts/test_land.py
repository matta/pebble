#!/usr/bin/env -S uv run --script
# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""Integration tests for scripts/land.py against real temporary Git repositories."""

from __future__ import annotations

import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parent.parent
LAND_SCRIPT = REPO_ROOT / "scripts" / "land.py"


def run(
    *args: str,
    cwd: Path,
    check: bool = True,
    env: dict[str, str] | None = None,
) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        args,
        cwd=cwd,
        check=check,
        text=True,
        capture_output=True,
        env=env,
    )


def git(*args: str, cwd: Path, check: bool = True) -> subprocess.CompletedProcess[str]:
    return run("git", *args, cwd=cwd, check=check)


class TempRepo:
    """A temporary bare origin remote paired with a working clone."""

    def __init__(self, tmp: Path, *, include_land_script: bool = True) -> None:
        self.tmp = tmp
        self.origin = tmp / "origin.git"
        self.work = tmp / "work"

        run("git", "init", "--bare", "-b", "main", str(self.origin), cwd=tmp)
        run("git", "clone", str(self.origin), str(self.work), cwd=tmp)
        self.configure_identity(self.work)

        self.set_gauntlet("@echo GAUNTLET_OK")
        if include_land_script:
            self.install_land_script(self.work)
        git("add", "-A", cwd=self.work)
        git("commit", "-m", "init", cwd=self.work)
        git("push", "-u", "origin", "main", cwd=self.work)

    @staticmethod
    def configure_identity(repo: Path) -> None:
        git("config", "user.name", "Test User", cwd=repo)
        git("config", "user.email", "test@example.com", cwd=repo)

    def install_land_script(self, repo: Path) -> None:
        scripts_dir = repo / "scripts"
        scripts_dir.mkdir(exist_ok=True)
        dest = scripts_dir / "land.py"
        shutil.copy2(LAND_SCRIPT, dest)
        dest.chmod(0o755)

    def set_gauntlet(self, body: str, repo: Path | None = None) -> None:
        target_repo = repo or self.work
        content = (
            "gauntlet:\n"
            + "\n".join(f"    {line}" for line in body.splitlines())
            + "\n\n"
            + "land:\n"
            + "    uv run --offline --no-project scripts/land.py\n"
        )
        (target_repo / "justfile").write_text(content, encoding="utf-8")

    def commit_file(
        self,
        rel_path: str,
        content: str,
        message: str,
        repo: Path | None = None,
    ) -> str:
        target_repo = repo or self.work
        path = target_repo / rel_path
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(content, encoding="utf-8")
        git("add", rel_path, cwd=target_repo)
        git("commit", "-m", message, cwd=target_repo)
        return self.rev_parse("HEAD", repo=target_repo)

    def rev_parse(self, ref: str, repo: Path | None = None) -> str:
        return git("rev-parse", ref, cwd=repo or self.work).stdout.strip()

    def current_branch(self, repo: Path | None = None) -> str:
        return git("branch", "--show-current", cwd=repo or self.work).stdout.strip()

    def push_from_other_clone(self, rel_path: str, content: str, message: str) -> str:
        other = self.tmp / f"other-{len(list(self.tmp.glob('other-*')))}"
        run("git", "clone", str(self.origin), str(other), cwd=self.tmp)
        self.configure_identity(other)
        sha = self.commit_file(rel_path, content, message, repo=other)
        git("push", "origin", "main", cwd=other)
        return sha

    def run_land(
        self,
        *extra_args: str,
        cwd: Path | None = None,
        script: Path | None = None,
    ) -> subprocess.CompletedProcess[str]:
        work_cwd = cwd or self.work
        land_py = script or (work_cwd / "scripts" / "land.py")
        return run(
            sys.executable,
            str(land_py),
            *extra_args,
            cwd=work_cwd,
            check=False,
        )


class LandTest(unittest.TestCase):
    def setUp(self) -> None:
        self._tmpdir = tempfile.TemporaryDirectory()
        self.tmp = Path(self._tmpdir.name)

    def tearDown(self) -> None:
        self._tmpdir.cleanup()

    def test_rejects_extra_arguments(self) -> None:
        repo = TempRepo(self.tmp)
        res = repo.run_land("some-branch")
        self.assertNotEqual(res.returncode, 0)
        self.assertIn("unrecognized arguments", res.stderr)

    def test_rejects_detached_head(self) -> None:
        repo = TempRepo(self.tmp)
        git("switch", "--detach", "HEAD", cwd=repo.work)
        res = repo.run_land()
        self.assertNotEqual(res.returncode, 0)
        self.assertIn("detached", res.stderr.lower())

    def test_rejects_uncommitted_tracked_change(self) -> None:
        repo = TempRepo(self.tmp)
        (repo.work / "justfile").write_text("# dirty\n", encoding="utf-8")
        res = repo.run_land()
        self.assertNotEqual(res.returncode, 0)
        self.assertIn("uncommitted changes", res.stderr)

    def test_rejects_untracked_file_even_with_show_untracked_files_no(self) -> None:
        repo = TempRepo(self.tmp)
        git("config", "status.showUntrackedFiles", "no", cwd=repo.work)
        (repo.work / "untracked.txt").write_text("hi\n", encoding="utf-8")
        res = repo.run_land()
        self.assertNotEqual(res.returncode, 0)
        self.assertIn("uncommitted changes", res.stderr)

    def test_rejects_unfinished_merge_resolved_to_ours(self) -> None:
        repo = TempRepo(self.tmp)
        git("switch", "-c", "other", cwd=repo.work)
        repo.commit_file("conflict.txt", "other\n", "other")
        git("switch", "main", cwd=repo.work)
        repo.commit_file("conflict.txt", "ours\n", "ours")
        git("merge", "other", cwd=repo.work, check=False)
        git("checkout", "--ours", "conflict.txt", cwd=repo.work)
        git("add", "conflict.txt", cwd=repo.work)
        self.assertEqual(git("status", "--porcelain", cwd=repo.work).stdout, "")

        res = repo.run_land()
        self.assertNotEqual(res.returncode, 0)
        self.assertIn("unfinished merge", res.stderr)

    def test_rejects_unfinished_cherry_pick_resolved_to_ours(self) -> None:
        repo = TempRepo(self.tmp)
        git("switch", "-c", "other", cwd=repo.work)
        other_sha = repo.commit_file("conflict.txt", "other\n", "other")
        git("switch", "main", cwd=repo.work)
        repo.commit_file("conflict.txt", "ours\n", "ours")
        git("cherry-pick", other_sha, cwd=repo.work, check=False)
        git("checkout", "--ours", "conflict.txt", cwd=repo.work)
        git("add", "conflict.txt", cwd=repo.work)
        self.assertEqual(git("status", "--porcelain", cwd=repo.work).stdout, "")

        res = repo.run_land()
        self.assertNotEqual(res.returncode, 0)
        self.assertIn("unfinished cherry-pick", res.stderr)

    def test_rejects_unfinished_revert_resolved_to_ours(self) -> None:
        repo = TempRepo(self.tmp)
        first = repo.commit_file("conflict.txt", "v1\n", "v1")
        repo.commit_file("conflict.txt", "v2\n", "v2")
        git("revert", first, cwd=repo.work, check=False)
        git("checkout", "--ours", "conflict.txt", cwd=repo.work)
        git("add", "conflict.txt", cwd=repo.work)
        self.assertEqual(git("status", "--porcelain", cwd=repo.work).stdout, "")

        res = repo.run_land()
        self.assertNotEqual(res.returncode, 0)
        self.assertIn("unfinished revert", res.stderr)

    def test_main_up_to_date_rejected(self) -> None:
        repo = TempRepo(self.tmp)
        res = repo.run_land()
        self.assertNotEqual(res.returncode, 0)
        self.assertIn("already up to date", res.stderr)

    def test_main_behind_origin_suggests_pull(self) -> None:
        repo = TempRepo(self.tmp)
        before = repo.rev_parse("refs/heads/main")
        repo.push_from_other_clone("remote.txt", "r\n", "remote commit")

        res = repo.run_land()
        self.assertNotEqual(res.returncode, 0)
        self.assertIn("behind origin/main", res.stderr)
        self.assertEqual(repo.rev_parse("refs/heads/main"), before)

    def test_main_diverged_rejected(self) -> None:
        repo = TempRepo(self.tmp)
        repo.commit_file("local.txt", "l\n", "local commit")
        repo.push_from_other_clone("remote.txt", "r\n", "remote commit")

        res = repo.run_land()
        self.assertNotEqual(res.returncode, 0)
        self.assertIn("diverged", res.stderr)

    def test_land_main_direct_commit(self) -> None:
        repo = TempRepo(self.tmp)
        sha = repo.commit_file("a.txt", "a\n", "direct commit")

        res = repo.run_land()
        self.assertEqual(res.returncode, 0, res.stderr)
        self.assertEqual(repo.rev_parse("refs/heads/main"), sha)
        self.assertEqual(repo.rev_parse("refs/remotes/origin/main"), sha)

    def test_land_branch_with_backmerge_preserves_first_parent(self) -> None:
        repo = TempRepo(self.tmp)
        git("switch", "-c", "feat", cwd=repo.work)
        repo.commit_file("feat.txt", "feat1\n", "feat 1")
        repo.push_from_other_clone("main1.txt", "m1\n", "main 1")
        git("fetch", "origin", "main", cwd=repo.work)
        git("merge", "--no-edit", "refs/remotes/origin/main", cwd=repo.work)
        repo.commit_file("feat.txt", "feat1\nfeat2\n", "feat 2")

        res = repo.run_land()
        self.assertEqual(res.returncode, 0, res.stderr)
        self.assertEqual(repo.current_branch(), "main")
        self.assertEqual(
            repo.rev_parse("refs/heads/main"),
            repo.rev_parse("refs/remotes/origin/main"),
        )
        first_parents = git(
            "log", "--first-parent", "--format=%s", "refs/heads/main", cwd=repo.work
        ).stdout.splitlines()
        self.assertEqual(first_parents[0], "Merge branch 'feat'")
        self.assertIn("main 1", first_parents)
        self.assertNotIn("feat 1", first_parents)

    def test_land_branch_bootstrap_when_main_lacks_land_script(self) -> None:
        repo = TempRepo(self.tmp, include_land_script=False)
        git("switch", "-c", "add-land", cwd=repo.work)
        repo.install_land_script(repo.work)
        git("add", "scripts/land.py", cwd=repo.work)
        git("commit", "-m", "add land script", cwd=repo.work)

        # Exercise the real `just land` -> `uv run` entry point end to end.
        res = run("just", "land", cwd=repo.work, check=False)
        self.assertEqual(res.returncode, 0, res.stderr)
        self.assertEqual(repo.current_branch(), "main")
        self.assertTrue((repo.work / "scripts" / "land.py").exists())
        self.assertEqual(
            repo.rev_parse("refs/heads/main"),
            repo.rev_parse("refs/remotes/origin/main"),
        )

    def test_land_branch_from_branch_only_subdirectory(self) -> None:
        repo = TempRepo(self.tmp)
        git("switch", "-c", "subdir-feat", cwd=repo.work)
        repo.commit_file("newdir/file.txt", "hello\n", "add newdir")

        res = repo.run_land(
            cwd=repo.work / "newdir",
            script=repo.work / "scripts" / "land.py",
        )
        self.assertEqual(res.returncode, 0, res.stderr)
        self.assertEqual(repo.current_branch(), "main")
        self.assertTrue((repo.work / "newdir" / "file.txt").exists())

    def test_land_branch_single_branch_clone_fetches_origin_main(self) -> None:
        repo = TempRepo(self.tmp)
        git("switch", "-c", "feat", cwd=repo.work)
        repo.commit_file("feat.txt", "f\n", "feat commit")
        git("push", "-u", "origin", "feat", cwd=repo.work)
        remote_main = repo.push_from_other_clone("main2.txt", "m2\n", "main 2")

        single = self.tmp / "single"
        run(
            "git",
            "clone",
            "--single-branch",
            "--branch",
            "feat",
            str(repo.origin),
            str(single),
            cwd=self.tmp,
        )
        repo.configure_identity(single)
        git("branch", "main", remote_main, cwd=single)
        # Ensure origin/main does not exist prior to landing.
        self.assertNotEqual(
            git("show-ref", "--verify", "--quiet", "refs/remotes/origin/main", cwd=single, check=False).returncode,
            0,
        )

        res = repo.run_land(cwd=single, script=single / "scripts" / "land.py")
        self.assertEqual(res.returncode, 0, res.stderr)
        self.assertEqual(repo.current_branch(single), "main")
        origin_head = run("git", "rev-parse", "refs/heads/main", cwd=repo.origin).stdout.strip()
        self.assertEqual(repo.rev_parse("refs/heads/main", repo=single), origin_head)

    def test_land_branch_rejects_missing_local_main(self) -> None:
        repo = TempRepo(self.tmp)
        git("switch", "-c", "feat", cwd=repo.work)
        repo.commit_file("feat.txt", "f\n", "feat")
        git("branch", "-D", "main", cwd=repo.work)

        res = repo.run_land()
        self.assertNotEqual(res.returncode, 0)
        self.assertIn("local branch 'main' does not exist", res.stderr)
        self.assertEqual(repo.current_branch(), "feat")

    def test_land_branch_rejects_unpushed_commits_on_local_main(self) -> None:
        repo = TempRepo(self.tmp)
        repo.commit_file("unpushed.txt", "u\n", "unpushed on main")
        git("switch", "-c", "feat", "refs/remotes/origin/main", cwd=repo.work)
        repo.commit_file("feat.txt", "f\n", "feat")

        res = repo.run_land()
        self.assertNotEqual(res.returncode, 0)
        self.assertIn("unpushed commits", res.stderr)
        self.assertIn("unpushed on main", res.stderr)
        self.assertEqual(repo.current_branch(), "feat")

    def test_land_branch_rejects_already_merged(self) -> None:
        repo = TempRepo(self.tmp)
        git("switch", "-c", "feat", cwd=repo.work)
        res = repo.run_land()
        self.assertNotEqual(res.returncode, 0)
        self.assertIn("already contains 'feat'", res.stderr)

    def test_land_branch_conflict_aborts_and_returns_to_branch(self) -> None:
        repo = TempRepo(self.tmp)
        git("switch", "-c", "feat", cwd=repo.work)
        repo.commit_file("shared.txt", "branch version\n", "branch edit")
        origin_before = repo.push_from_other_clone("shared.txt", "main version\n", "main edit")

        res = repo.run_land()
        self.assertNotEqual(res.returncode, 0)
        self.assertIn("could not merge 'feat'", res.stderr)
        self.assertEqual(repo.current_branch(), "feat")
        self.assertNotEqual(
            git("rev-parse", "--quiet", "--verify", "MERGE_HEAD", cwd=repo.work, check=False).returncode,
            0,
        )
        self.assertEqual(
            run("git", "rev-parse", "refs/heads/main", cwd=repo.origin).stdout.strip(),
            origin_before,
        )

    def test_land_branch_gauntlet_failure_returns_and_leaves_main_unmoved(self) -> None:
        repo = TempRepo(self.tmp)
        main_before = repo.rev_parse("refs/heads/main")
        git("switch", "-c", "feat", cwd=repo.work)
        repo.set_gauntlet("exit 1")
        git("add", "justfile", cwd=repo.work)
        git("commit", "-m", "break gauntlet", cwd=repo.work)

        res = repo.run_land()
        self.assertNotEqual(res.returncode, 0)
        self.assertIn("gauntlet failed", res.stderr)
        self.assertEqual(repo.current_branch(), "feat")
        self.assertEqual(repo.rev_parse("refs/heads/main"), main_before)
        self.assertEqual(repo.rev_parse("refs/remotes/origin/main"), main_before)

    def test_land_branch_gauntlet_dirty_file_carried_back_to_branch(self) -> None:
        repo = TempRepo(self.tmp)
        main_before = repo.rev_parse("refs/heads/main")
        git("switch", "-c", "feat", cwd=repo.work)
        repo.set_gauntlet("echo generated > generated.lock")
        git("add", "justfile", cwd=repo.work)
        git("commit", "-m", "gauntlet writes untracked file", cwd=repo.work)

        res = repo.run_land()
        self.assertNotEqual(res.returncode, 0)
        self.assertIn("Commit the changes on 'feat'", res.stderr)
        self.assertEqual(repo.current_branch(), "feat")
        self.assertTrue((repo.work / "generated.lock").exists())
        self.assertEqual(repo.rev_parse("refs/remotes/origin/main"), main_before)

    def test_land_branch_gauntlet_dirty_file_conflicting_with_branch_warns_detached(self) -> None:
        repo = TempRepo(self.tmp)
        repo.commit_file("Cargo.lock", "v1\n", "v1 lock")
        git("push", "origin", "main", cwd=repo.work)

        git("switch", "-c", "feat", cwd=repo.work)
        repo.set_gauntlet("echo v3 > Cargo.lock")
        git("add", "justfile", cwd=repo.work)
        git("commit", "-m", "gauntlet rewrites lock", cwd=repo.work)

        # origin/main also modifies Cargo.lock so git switch feat refuses to overwrite it.
        repo.push_from_other_clone("Cargo.lock", "v2\n", "v2 lock")

        res = repo.run_land()
        self.assertNotEqual(res.returncode, 0)
        self.assertIn("could not carry them back to 'feat'", res.stderr)
        self.assertNotIn("Commit the changes on 'feat'", res.stderr)
        self.assertEqual(repo.current_branch(), "")

    def test_land_branch_from_secondary_worktree_leaves_main_worktree_alone(self) -> None:
        repo = TempRepo(self.tmp)
        main_before = repo.rev_parse("refs/heads/main")
        wt = self.tmp / "wt-feat"
        git("worktree", "add", "-b", "wt-feat", str(wt), "main", cwd=repo.work)
        repo.commit_file("wt.txt", "wt\n", "wt commit", repo=wt)

        res = repo.run_land(cwd=wt, script=wt / "scripts" / "land.py")
        self.assertEqual(res.returncode, 0, res.stderr)
        # Secondary worktree returned to wt-feat; primary main worktree untouched.
        self.assertEqual(repo.current_branch(wt), "wt-feat")
        self.assertEqual(repo.rev_parse("refs/heads/main", repo=repo.work), main_before)
        self.assertIn("git pull --ff-only", res.stdout)
        origin_head = run("git", "rev-parse", "refs/heads/main", cwd=repo.origin).stdout.strip()
        self.assertNotEqual(origin_head, main_before)

    def test_land_branch_handles_prunable_main_worktree(self) -> None:
        repo = TempRepo(self.tmp)
        git("switch", "-c", "feat", cwd=repo.work)
        repo.commit_file("feat.txt", "f\n", "feat")

        # Check out main in a secondary worktree and delete its directory without pruning.
        gone = self.tmp / "gone-main-wt"
        git("worktree", "add", str(gone), "main", cwd=repo.work)
        shutil.rmtree(gone)

        res = repo.run_land()
        self.assertEqual(res.returncode, 0, res.stderr)
        self.assertEqual(repo.current_branch(), "feat")
        self.assertIn("git worktree prune", res.stdout)
        origin_head = run("git", "rev-parse", "refs/heads/main", cwd=repo.origin).stdout.strip()
        self.assertEqual(
            run("git", "log", "-n", "1", "--format=%s", origin_head, cwd=repo.origin).stdout.strip(),
            "Merge branch 'feat'",
        )

    def test_land_branch_push_rejected_by_concurrent_push_returns_to_branch(self) -> None:
        repo = TempRepo(self.tmp)
        main_before = repo.rev_parse("refs/heads/main")
        other = self.tmp / "racer"
        run("git", "clone", str(repo.origin), str(other), cwd=self.tmp)
        repo.configure_identity(other)
        racer_sha = repo.commit_file("race.txt", "race\n", "concurrent push", repo=other)

        git("switch", "-c", "feat", cwd=repo.work)
        # During the gauntlet, simulate someone else pushing to origin/main.
        repo.set_gauntlet(f"git -C {other} push origin main")
        git("add", "justfile", cwd=repo.work)
        git("commit", "-m", "feat racing with origin", cwd=repo.work)

        res = repo.run_land()
        self.assertNotEqual(res.returncode, 0)
        self.assertEqual(repo.current_branch(), "feat")
        self.assertEqual(repo.rev_parse("refs/heads/main"), main_before)
        self.assertEqual(
            run("git", "rev-parse", "refs/heads/main", cwd=repo.origin).stdout.strip(),
            racer_sha,
        )


if __name__ == "__main__":
    unittest.main()
