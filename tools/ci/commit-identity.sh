#!/usr/bin/env bash
# Fails when a commit in the given range is authored or committed under an
# identity the maintainers have said must not be used for new commits, such
# as a personal address used by mistake instead of the project's own.
#
#   tools/ci/commit-identity.sh <range>      e.g. origin/main..HEAD
#
# The addresses come from BLOCKED_COMMIT_EMAILS, comma separated, set as a
# repository variable rather than written here: listing them in the
# repository would publish exactly what this keeps out of it. Contributors'
# own identities are never on the list, so their commits merge as they are.
set -euo pipefail

range="${1:?usage: commit-identity.sh <range>}"
list="${BLOCKED_COMMIT_EMAILS:-}"
if [ -z "${list//[[:space:],]/}" ]; then
  echo "BLOCKED_COMMIT_EMAILS is not set; nothing to check."
  exit 0
fi

blocked=$(printf '%s' "$list" | tr ',' '\n' | tr -d ' \t\r' | tr '[:upper:]' '[:lower:]' | grep -v '^$' || true)
bad=0
while IFS=$'\t' read -r sha author committer; do
  for who in "$author" "$committer"; do
    if printf '%s\n' "$blocked" | grep -qxF "$(printf '%s' "$who" | tr '[:upper:]' '[:lower:]')"; then
      # The address itself is not printed: the log of a public repository is public.
      echo "::error::commit ${sha:0:12} uses an identity that is not to be used for new commits"
      bad=1
      break
    fi
  done
done < <(git log --format='%H%x09%ae%x09%ce' "$range")

if [ "$bad" -ne 0 ]; then
  cat <<'MSG'
Set the project identity on the machine that made these commits:
  git config --global user.name  "Kairos Technologies"
  git config --global user.email "kairos.tech.oh@gmail.com"
then rewrite them, for example with: git rebase -r <base> --exec 'git commit --amend --no-edit --reset-author'
MSG
  exit 1
fi
echo "Every commit in $range uses an allowed identity."
