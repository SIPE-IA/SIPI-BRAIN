#!/usr/bin/env python3
"""Git extension: auto_commit.py

Automatically commit changes after a Spec Kit command completes.
Python port of ``auto-commit.sh`` / ``auto-commit.ps1``.
Checks per-command config keys in git-config.yml before committing.

Usage: auto_commit.py <event_name>
  e.g.: auto_commit.py after_specify
"""

from __future__ import annotations

import argparse
import json
import os
import re
import shutil
import subprocess
import sys
from pathlib import Path


def _find_project_root(start: Path) -> Path | None:
    current = start
    while True:
        if (current / ".specify").is_dir() or (current / ".git").exists():
            return current
        if current.parent == current:
            return None
        current = current.parent


def _value_after_colon(line: str) -> str:
    return re.sub(r"^[^:]*:\s*", "", line)


def _strip_quotes(value: str) -> str:
    """Strip surrounding whitespace, then one leading quote and all trailing quotes.

    Trimming first matters when the YAML value has trailing whitespace after a
    closing quote (``message: "Done"  ``): stripping quotes anchored to the end
    of string would leave the closing quote dangling (``Done"  ``) because the
    quote is no longer at the end. The PowerShell twin ``.Trim()``s before
    stripping, so trim here too to keep all three script variants in parity.
    """
    value = value.strip()
    value = re.sub(r"^[\"']", "", value)
    return re.sub(r"[\"']*$", "", value)


def _parse_auto_commit_config(
    config_file: Path, event_name: str
) -> tuple[bool, str]:
    """Parse the auto_commit section for this event, mirroring the bash line parser.

    Returns (enabled, commit_msg). Looks for auto_commit.<event_name>.enabled
    and .message, with auto_commit.default as fallback.
    """
    enabled = False
    commit_msg = ""
    default_enabled = False
    in_auto_commit = False
    in_event = False

    try:
        content = config_file.read_text(encoding="utf-8")
    except (OSError, UnicodeDecodeError):
        # Unreadable or non-UTF-8 config is treated like a missing one:
        # auto-commit stays disabled instead of crashing with a traceback.
        return False, ""
    for record in content.splitlines(keepends=True):
        if not record.endswith("\n"):
            break
        line = record[:-1]
        if line.startswith("auto_commit:"):
            in_auto_commit = True
            in_event = False
            continue

        # Exit auto_commit section on next top-level key
        if in_auto_commit and re.match(r"^[a-z]", line):
            break

        if not in_auto_commit:
            continue

        if re.match(r"^\s+default:\s", line):
            value = re.sub(r"\s", "", _value_after_colon(line)).lower()
            if value == "true":
                default_enabled = True

        if re.match(rf"^\s+{re.escape(event_name)}:", line):
            in_event = True
            continue

        if in_event:
            # Exit on next sibling key (same indent level as event name)
            if re.match(r"^\s{2}[a-z]", line) and not re.match(r"^\s{4}", line):
                in_event = False
                continue
            if re.search(r"\s+enabled:", line):
                value = re.sub(r"\s", "", _value_after_colon(line)).lower()
                if value == "true":
                    enabled = True
                elif value == "false":
                    enabled = False
            if re.search(r"\s+message:", line):
                commit_msg = _strip_quotes(_value_after_colon(line))

    # If event-specific key not found, use default — but only if the event
    # section didn't exist at all (an explicit false must win).
    if not enabled and default_enabled:
        if not re.search(rf"^\s*{re.escape(event_name)}:", content, re.MULTILINE):
            enabled = True

    return enabled, commit_msg


def _active_scope(root: Path) -> str | None:
    override = os.environ.get("SPECIFY_FEATURE_DIRECTORY")
    if override:
        selected = override
    else:
        selection = root / ".specify" / "feature.json"
        if not selection.is_file():
            return None
        data = json.loads(selection.read_text(encoding="utf-8-sig"))
        selected = data.get("feature_directory") if isinstance(data, dict) else None
        if selected is None:
            return None

    if not isinstance(selected, str) or not selected.strip():
        raise ValueError("Invalid active spec directory.")
    raw = Path(selected)
    candidate = raw if raw.is_absolute() else root / raw
    specs = root / "specs"
    scope = candidate.resolve()
    if (candidate.parent != specs or scope != candidate or scope.parent != specs
            or not scope.is_dir() or not (scope / "spec.md").is_file()
            or (scope / "spec.md").is_symlink()):
        raise ValueError("Active spec must be a direct, non-linked specs/<feature> directory with spec.md.")
    return scope.relative_to(root).as_posix()


def _message(config: Path, event: str, scope: str, args, fixed: str, root: Path) -> str:
    if args.message_file and args.generated_message:
        raise ValueError("Supply either a message file or a positional message.")
    style = re.search(r"^commit_style:[ \t]*(.+)$", config.read_text(encoding="utf-8"), re.M)
    style_name = _strip_quotes(style[1].split(" #", 1)[0]).lower() if style else "fixed"
    phase, _, action = event.partition("_")
    label = action.replace("_", " ")
    if style_name != "conventional":
        return fixed or f"[Spec Kit] Auto-commit {phase} {label}"
    if args.message_file:
        path = args.message_file.resolve(strict=True)
        if path.is_relative_to(root) or not path.is_file():
            raise ValueError("Store the commit message in a temporary file outside the repository.")
        message = path.read_text(encoding="utf-8-sig").strip()
    else:
        message = (args.generated_message.strip() if args.generated_message is not None
                   else f"docs(spec): save {Path(scope).name} {phase} {label}")
    if not re.fullmatch(r"[a-z][a-z0-9-]*(?:\([^()\r\n]+\))?!?: [^\r\n]+", message):
        raise ValueError("Expected a single-line Conventional Commit message.")
    return message


def _say(message: str) -> None:
    print(f"[specify] {message}", file=sys.stderr)


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description="Commit only the active Spec Kit feature artifacts.")
    parser.add_argument("event")
    parser.add_argument("generated_message", nargs="?")
    parser.add_argument("--message-file", type=Path)
    args = parser.parse_args(argv)
    event = args.event
    if not re.fullmatch(r"(?:before|after)_[a-z][a-z0-9_]*", event):
        parser.error("Expected a Spec Kit hook event (before_... or after_...).")
    if event.endswith("_constitution"):
        _say("Constitution is repository-wide; skipped spec-only auto-commit.")
        return 0

    root = _find_project_root(Path(__file__).resolve().parent)
    program = shutil.which("git")
    if root is None or program is None:
        _say("Git repository or executable not found; skipped auto-commit.")
        return 0
    if any(os.environ.get(name) for name in ("GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE", "GIT_COMMON_DIR")):
        _say("Git path override is present; refusing to change the index.")
        return 1

    def git(*args: str, data: bytes | None = None, check: bool = True):
        return subprocess.run([program, "--literal-pathspecs", *args], cwd=root, input=data,
                              capture_output=True, check=check)

    try:
        probe = git("rev-parse", "--show-toplevel", check=False)
        if probe.returncode or Path(os.fsdecode(probe.stdout).strip()).resolve() != root:
            _say("Not the root of a Git repository; skipped auto-commit.")
            return 0
        config = root / ".specify" / "extensions" / "git" / "git-config.yml"
        enabled, fixed = _parse_auto_commit_config(config, event)
        if not enabled:
            return 0
        scope = _active_scope(root)
        if not scope:
            _say("No active spec directory; skipped auto-commit.")
            return 0

        git("rev-parse", "--verify", "HEAD")
        if git("diff", "--cached", "--ita-visible-in-index", "--name-only", "-z", "HEAD", "--", scope).stdout:
            raise ValueError("Active spec has staged changes; commit them manually or unstage them first.")
        fresh = git("ls-files", "-z", "--others", "--exclude-standard", "--", scope).stdout
        tracked = git("diff", "--name-only", "-z", "HEAD", "--", scope).stdout
        if not (tracked or fresh):
            _say(f"No changes in {scope}; skipped auto-commit.")
            return 0
        message = _message(config, event, scope, args, fixed, root)
        # Git hooks may stage paths into the temporary commit index created
        # by --only. Refuse rather than bypass the repository's Git hooks.
        hooks = Path(os.fsdecode(git(
            "rev-parse", "--path-format=absolute", "--git-path", "hooks",
        ).stdout).rstrip("\r\n"))
        active_hooks = (
            "pre-commit", "prepare-commit-msg", "commit-msg", "post-commit",
            "post-index-change", "reference-transaction",
        )
        if any((hooks / name).is_file() for name in active_hooks):
            raise ValueError("Repository Git hooks are present; use the project's manual commit workflow.")
        # --only preserves staged changes elsewhere. Intent-to-add makes only
        # the selected new files visible to Git's path-limited commit.
        pathspec = ("--pathspec-from-file=-", "--pathspec-file-nul")
        try:
            if fresh:
                git("add", "--intent-to-add", *pathspec, data=fresh)
            git("commit", "--only", "-q", "-m", message, "--", scope)
        except (OSError, subprocess.CalledProcessError):
            if fresh:
                git("reset", "-q", "HEAD", *pathspec, data=fresh)
            raise
        _say(f"Committed changes in {scope} for {event}.")
        return 0
    except subprocess.CalledProcessError as exc:
        _say(f"Git failed (exit {exc.returncode}): {os.fsdecode(exc.stderr).strip()}")
        return 1
    except (OSError, ValueError, RuntimeError) as exc:
        _say(str(exc))
        return 1


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
