#!/bin/sh
set -eu
cd "$(dirname "$0")/.."

export GOTHAM_DATA
GOTHAM_DATA=$(mktemp -d)
printf 'Gotham test data: %s\n' "$GOTHAM_DATA"
exec sh scripts/macos.sh
