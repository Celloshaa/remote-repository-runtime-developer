#!/bin/sh
set -eu

cred=/var/lib/developer/instance/credentials/github.owner
[ -r "$cred" ] || { echo "GitHub credential unavailable" >&2; exit 1; }

GITHUB_PERSONAL_ACCESS_TOKEN=$(cat "$cred")
[ -n "$GITHUB_PERSONAL_ACCESS_TOKEN" ] || { echo "GitHub credential empty" >&2; exit 1; }
export GITHUB_PERSONAL_ACCESS_TOKEN

exec /opt/developer/current/components/runtime/github-mcp-server/github-mcp-server stdio --toolsets=all
