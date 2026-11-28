
"""Exercise Spec Kit commit scoping in disposable Git repositories."""

import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest

EXTENSION = Path(__file__).resolve().parents[1]
EVENT = "after_tasks"
FEATURE = "specs/005-active"
OTHER = "specs/006-other"


class ScopedAutoCommit(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory(prefix="spec-kit-auto-")
        self.addCleanup(temporary.cleanup)
        self.repo = Path(temporary.name).resolve()
        self.env = {key: value for key, value in os.environ.items()
                    if not key.startswith(("GIT_", "SPECIFY_FEATURE"))}
        self.env.update(GIT_CONFIG_NOSYSTEM="1", GIT_CONFIG_GLOBAL=os.devnull)
        self.git("init", "-q")
        self.git("config", "user.name", "Synthetic Test")
        self.git("config", "user.email", "synthetic@example.invalid")
        self.put(".gitignore", "*.ignored\n")
        self.put(f"{FEATURE}/spec.md", "Active feature\n")
        self.put(f"{FEATURE}/obsolete.md", "Remove this\n")
        self.put(f"{OTHER}/spec.md", "Another feature\n")
        self.put("backend/source.txt", "Unrelated code\n")
        self.git("add", "--", ".gitignore", "specs", "backend")
        self.git("commit", "-qm", "test: establish an isolated base")
        self.base = self.git("rev-parse", "HEAD")
        rel = Path(".specify/extensions/git")
        for name in ("git-config.yml", "scripts/python/auto_commit.py",
                     "scripts/bash/auto-commit.sh", "scripts/powershell/auto-commit.ps1"):
            target = self.repo / rel / name
            target.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(EXTENSION / name, target)
        self.selection = ".specify/feature.json"
        self.put(self.selection, json.dumps({"feature_directory": FEATURE}))
        self.hook = self.repo / rel / "scripts/python/auto_commit.py"

    def put(self, name, content):
        file = self.repo / name
        file.parent.mkdir(parents=True, exist_ok=True)
        file.write_text(content, encoding="utf-8")

    def git(self, *arguments):
        return subprocess.run(["git", *arguments], cwd=self.repo, env=self.env,
                              capture_output=True, text=True, check=True).stdout.strip()

    def run_hook(self, event=EVENT, *, prefix=None, args=()):
        command = prefix or [sys.executable, "-B", str(self.hook)]
        return subprocess.run([*command, event, *args], cwd=self.repo, env=self.env,
                              capture_output=True, text=True)

    def assert_scope(self, expected):
        self.assertEqual(set(self.git("diff-tree", "--no-commit-id", "--name-only", "-r", "HEAD").splitlines()),
                         set(expected))

    def test_only_active_spec_changes_are_committed(self):
        self.put(f"{FEATURE}/spec.md", "Edited active spec\n")
        self.put(f"{FEATURE}/checklists/new [copy].md", "New checklist\n")
        self.put(f"{FEATURE}/tmp.ignored", "Ignored\n")
        (self.repo / FEATURE / "obsolete.md").unlink()
        self.put("backend/source.txt", "Unrelated staged change\n")
        self.git("add", "--", "backend/source.txt")
        self.put("backend/source.txt", "Also an unrelated unstaged change\n")
        self.put(f"{OTHER}/spec.md", "Dirty other spec\n")
        self.put("untracked.txt", "Unrelated untracked file\n")
        outside_index = self.git("ls-files", "--stage", "--", "backend", OTHER)
        outside_diff = self.git("diff", "--", "backend", OTHER)
        result = self.run_hook()
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assert_scope([f"{FEATURE}/spec.md", f"{FEATURE}/obsolete.md", f"{FEATURE}/checklists/new [copy].md"])
        self.assertRegex(self.git("log", "-1", "--format=%s"), r"^docs\(spec\): ")
        self.assertEqual(self.git("ls-files", "--stage", "--", "backend", OTHER), outside_index)
        self.assertEqual(self.git("diff", "--", "backend", OTHER), outside_diff)
        self.assertEqual((self.repo / "untracked.txt").read_text(), "Unrelated untracked file\n")

    def test_missing_or_unsafe_scope_does_not_mutate(self):
        self.put("elsewhere.txt", "Must not be committed\n")
        for value in (None, ".", "../outside", "backend", "specs"):
            with self.subTest(value=value):
                if value is None:
                    (self.repo / self.selection).unlink(missing_ok=True)
                else:
                    self.put(self.selection, json.dumps({"feature_directory": value}))
                self.run_hook()
                self.assertEqual(self.git("rev-parse", "HEAD"), self.base)
                self.assertEqual(self.git("diff", "--cached", "--name-only"), "")

    def test_staged_active_spec_is_protected(self):
        self.put(f"{FEATURE}/spec.md", "Staged active change\n")
        self.git("add", "--", FEATURE)
        self.put(f"{FEATURE}/spec.md", "Not staged\n")
        before = self.git("ls-files", "--stage")
        result = self.run_hook()
        self.assertNotEqual(result.returncode, 0)
        self.assertEqual(self.git("rev-parse", "HEAD"), self.base)
        self.assertEqual(self.git("ls-files", "--stage"), before)

    def test_other_changes_alone_do_not_trigger_commit(self):
        self.put(f"{OTHER}/tasks.md", "Not part of active feature\n")
        result = self.run_hook()
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(self.git("rev-parse", "HEAD"), self.base)

    def test_constitution_without_feature_commit_is_skipped(self):
        self.put(f"{FEATURE}/spec.md", "Unrelated to constitution hook\n")
        result = self.run_hook("after_constitution")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(self.git("rev-parse", "HEAD"), self.base)

    def test_explicit_selection_and_conventional_message(self):
        self.put(f"{FEATURE}/tasks.md", "Not part of selected feature\n")
        self.put(f"{OTHER}/tasks.md", "Selected by the command\n")
        self.env["SPECIFY_FEATURE_DIRECTORY"] = str(self.repo / OTHER)
        result = self.run_hook(args=("docs(spec): document selected tasks",))
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assert_scope([f"{OTHER}/tasks.md"])
        self.assertEqual(self.git("log", "-1", "--format=%s"), "docs(spec): document selected tasks")


    def test_failed_git_commit_does_not_leave_new_spec_files_staged(self):
        self.put(f"{FEATURE}/tasks.md", "New file in active scope")
        self.put("backend/source.txt", "Unrelated staged change")
        self.git("add", "--", "backend/source.txt")
        before = self.git("ls-files", "--stage")
        self.git("config", "user.useConfigOnly", "true")
        self.git("config", "--unset", "user.email")
        result = self.run_hook()
        self.assertNotEqual(result.returncode, 0)
        self.assertEqual(self.git("rev-parse", "HEAD"), self.base)
        self.assertEqual(self.git("ls-files", "--stage"), before)
        self.assertTrue((self.repo / FEATURE / "tasks.md").is_file())

    def test_explicitly_disabled_event_does_not_commit(self):
        self.put(f"{FEATURE}/tasks.md", "Active file")
        config = self.repo / ".specify/extensions/git/git-config.yml"
        text = config.read_text(encoding="utf-8")
        text = text.replace("  after_tasks:\n    enabled: true", "  after_tasks:\n    enabled: false")
        config.write_text(text, encoding="utf-8")
        result = self.run_hook()
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(self.git("rev-parse", "HEAD"), self.base)

    def test_powershell_entrypoint_uses_shared_scope(self):
        executable = shutil.which("pwsh")
        if not executable:
            self.skipTest("PowerShell 7 is not available")
        self.put(f"{FEATURE}/ps.md", "Active spec")
        self.put(f"{OTHER}/not-ps.md", "Other spec")
        prefix = [executable, "-NoProfile", "-File",
                  str(self.hook.parent.parent / "powershell/auto-commit.ps1")]
        result = self.run_hook(prefix=prefix)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assert_scope([f"{FEATURE}/ps.md"])

    def test_bash_entrypoint_uses_shared_scope(self):
        candidate = Path(os.environ.get("ProgramFiles", "")) / "Git/bin/bash.exe"
        executable = str(candidate) if os.name == "nt" and candidate.is_file() else shutil.which("bash")
        if not executable:
            self.skipTest("Bash is not available")
        self.put(f"{FEATURE}/sh.md", "Active spec")
        self.put(f"{OTHER}/not-sh.md", "Other spec")
        prefix = [executable, (self.hook.parent.parent / "bash/auto-commit.sh").as_posix()]
        result = self.run_hook(prefix=prefix)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assert_scope([f"{FEATURE}/sh.md"])


    def test_active_git_hooks_cannot_add_other_files_to_auto_commit(self):
        self.put(f"{FEATURE}/tasks.md", "Active spec")
        self.put("backend/source.txt", "Unrelated work")
        hooks = self.repo / "git-hooks"
        hooks.mkdir()
        self.git("config", "core.hooksPath", "git-hooks")
        hook = hooks / "pre-commit"
        hook.write_bytes(b"#!/bin/sh\ngit add -- backend/source.txt\n")
        hook.chmod(0o755)
        before = self.git("ls-files", "--stage")
        result = self.run_hook()
        self.assertNotEqual(result.returncode, 0)
        self.assertEqual(self.git("rev-parse", "HEAD"), self.base)
        self.assertEqual(self.git("ls-files", "--stage"), before)

    def test_whitespace_only_subject_is_not_a_conventional_commit(self):
        self.put(f"{FEATURE}/tasks.md", "Active spec")
        result = self.run_hook(args=("docs:   ",))
        self.assertNotEqual(result.returncode, 0)
        self.assertEqual(self.git("rev-parse", "HEAD"), self.base)
        self.assertEqual(self.git("diff", "--cached", "--name-only"), "")


if __name__ == "__main__":
    unittest.main()

