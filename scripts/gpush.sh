#!/usr/bin/env bash
# Push komp_ac (and its dual-origin submodules) to Gitea, with per-push CI/CD control:
#   ./scripts/gpush.sh                        # push only (runs nothing)
#   ./scripts/gpush.sh none                   # push only (runs nothing)
#   ./scripts/gpush.sh ci                     # push + run full workspace CI only
#   ./scripts/gpush.sh cd                     # push + run full workspace CI then CD
#   ./scripts/gpush.sh android [abi]          # push + run client-gui2 tests & Android release APK (abi: aarch64|all|x86_64)
#
# Configuration via env vars (optional):
#   GITEA_REMOTE   Git remote name (default: gitea)
#   GITEA_URL      Gitea base URL  (default: https://git.farmeris.sk)
#   GITEA_REPO     owner/repo      (default: filipriec/komp_ac)
#   GITEA_TOKEN    Personal access token (fallback: ~/.config/gitea-ci/token)
set -euo pipefail

MODE="${1:-none}"
ANDROID_TARGET="${2:-aarch64}"
case "$MODE" in
  none|ci|cd) ;;
  android)
    case "$ANDROID_TARGET" in
      aarch64|all|x86_64) ;;
      *)
        echo "Error: invalid Android target '$ANDROID_TARGET' (expected: aarch64, all, or x86_64)" >&2
        exit 1
        ;;
    esac
    ;;
  -h|--help)
    sed -n '2,13p' "$0"
    exit 0
    ;;
  *)
    echo "Usage: $0 [none|ci|cd|android [aarch64|all|x86_64]]" >&2
    exit 1
    ;;
esac

cd "$(dirname "$0")/.."

REMOTE="${GITEA_REMOTE:-gitea}"
GITEA_URL="${GITEA_URL:-https://git.farmeris.sk}"
GITEA_REPO="${GITEA_REPO:-filipriec/komp_ac}"
WORKFLOW="pipeline.yml"

if ! git remote get-url "$REMOTE" >/dev/null 2>&1; then
  echo "Error: Git remote '$REMOTE' is not configured in $(pwd)." >&2
  echo "Add it with: git remote add $REMOTE ssh://git@git.farmeris.sk:2222/${GITEA_REPO}.git" >&2
  exit 1
fi

BRANCH="$(git symbolic-ref --short -q HEAD || true)"
if [ -z "$BRANCH" ]; then
  echo "Error: repository is in detached HEAD state; check out a branch first." >&2
  exit 1
fi

# Push each submodule to its Gitea remote first (never touches GitLab 'origin').
export REMOTE
git submodule foreach --quiet '
  if git remote get-url "$REMOTE" >/dev/null 2>&1; then
    sub_branch="$(git symbolic-ref --short -q HEAD || true)"
    if [ -n "$sub_branch" ]; then
      echo "Pushing submodule $sm_path ($sub_branch) -> $REMOTE..."
      git push "$REMOTE" "$sub_branch"
    else
      sub_sha="$(git rev-parse --short HEAD)"
      echo "Pushing detached submodule $sm_path ($sub_sha) -> $REMOTE..."
      if git push "$REMOTE" "HEAD:refs/heads/main" 2>/dev/null; then
        :
      else
        git fetch "$REMOTE" --quiet || true
        if git branch -r --contains HEAD | grep -q "^[[:space:]]*${REMOTE}/"; then
          echo "  ($sub_sha is already reachable on $REMOTE)"
        else
          git push --force "$REMOTE" "HEAD:refs/heads/ci-detached"
        fi
      fi
    fi
  else
    echo "Warning: submodule $sm_path has no \"$REMOTE\" remote; skipping." >&2
  fi
'

echo "Pushing root komp_ac ($BRANCH) -> $REMOTE..."
git push "$REMOTE" "$BRANCH"

if [ "$MODE" = "none" ]; then
  echo "Done (pushed only; no CI/CD triggered)."
  exit 0
fi

TOKEN="${GITEA_TOKEN:-}"
TOKEN_FILE="${HOME}/.config/gitea-ci/token"
if [ -z "$TOKEN" ] && [ -f "$TOKEN_FILE" ]; then
  TOKEN="$(tr -d '[:space:]' < "$TOKEN_FILE")"
fi

if [ -z "$TOKEN" ]; then
  echo "Error: Gitea API token not found." >&2
  echo "Create a token in Gitea (Settings -> Applications) with repo/actions write scope and save it to:" >&2
  echo "  mkdir -p ~/.config/gitea-ci && printf '%s' '<token>' > ~/.config/gitea-ci/token && chmod 600 ~/.config/gitea-ci/token" >&2
  exit 1
fi

if [ "$MODE" = "android" ]; then
  WORKFLOW="client-gui2-android.yml"
  PAYLOAD="{\"ref\":\"${BRANCH}\",\"inputs\":{\"target\":\"${ANDROID_TARGET}\"}}"
  echo "Triggering Gitea workflow '$WORKFLOW' on ref '$BRANCH' (target=$ANDROID_TARGET)..."
else
  DISPATCH_MODE="ci"
  if [ "$MODE" = "cd" ]; then
    DISPATCH_MODE="ci-cd"
  fi
  PAYLOAD="{\"ref\":\"${BRANCH}\",\"inputs\":{\"mode\":\"${DISPATCH_MODE}\"}}"
  echo "Triggering Gitea workflow '$WORKFLOW' on ref '$BRANCH' (mode=$DISPATCH_MODE)..."
fi

RESPONSE="$(curl -sS -w '\n%{http_code}' \
  -X POST \
  -H "Authorization: token ${TOKEN}" \
  -H "Content-Type: application/json" \
  -d "$PAYLOAD" \
  "${GITEA_URL%/}/api/v1/repos/${GITEA_REPO}/actions/workflows/${WORKFLOW}/dispatches")"
HTTP_CODE="${RESPONSE##*$'\n'}"
BODY="${RESPONSE%$'\n'*}"

if [ "$HTTP_CODE" -ge 200 ] && [ "$HTTP_CODE" -lt 300 ]; then
  echo "Triggered! Watch it at: ${GITEA_URL%/}/${GITEA_REPO}/actions"
else
  echo "Error: Gitea dispatch failed (HTTP $HTTP_CODE):" >&2
  printf '%s\n' "$BODY" >&2
  exit 1
fi
