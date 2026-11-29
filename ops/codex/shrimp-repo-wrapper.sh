#!/bin/sh
set -eu

RUNTIME=/opt/developer/current/components/runtime
export DATA_DIR="$PWD/.developer/planner"
export ENABLE_GUI=false
export TEMPLATES_USE=en

exec "$RUNTIME/node/bin/node"   "$RUNTIME/tooling/node_modules/mcp-shrimp-task-manager/dist/index.js"
