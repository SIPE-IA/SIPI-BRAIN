#!/usr/bin/env bash
# Delegate hook behavior to the shared Python implementation.
set -eu
script_dir="$(CDPATH= cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
if [[ "$OSTYPE" == msys* ]] && command -v python >/dev/null 2>&1; then
    exec python -B "$script_dir/../python/auto_commit.py" "$@"
fi
if command -v python3 >/dev/null 2>&1; then
    exec python3 -B "$script_dir/../python/auto_commit.py" "$@"
fi
if command -v python >/dev/null 2>&1; then
    exec python -B "$script_dir/../python/auto_commit.py" "$@"
fi
echo "Python 3.9+ is required to run the scoped Spec Kit auto-commit hook." >&2
exit 1
