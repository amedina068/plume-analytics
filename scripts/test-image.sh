#!/usr/bin/env bash
# Tests an image with install.sh: a new install, the setup page, the script, one event, an update that keeps the data, and
# the restore of a backup.
# Usage: scripts/test-image.sh <image>
set -euo pipefail
cd "$(dirname "$0")/.."

image="${1:-plume:ci}"
name="plume-test-$$"
port="${TEST_PORT:-18080}"
base="http://localhost:$port"
# The test does not need the location database (60 MB) or the newest version.
settings="$(mktemp)"
printf 'GEOIP_DOWNLOAD=\nUPDATE_CHECK=false\n' >"$settings"
trap 'docker rm --force "$name" >/dev/null 2>&1 || true; docker volume rm "$name" >/dev/null 2>&1 || true; rm -f "$settings"' EXIT

install() {
    PLUME_IMAGE="${image%:*}" PLUME_VERSION="${image##*:}" PLUME_SKIP_PULL=1 PLUME_PORT="$port" \
        PLUME_CONTAINER="$name" PLUME_VOLUME="$name" PLUME_ENV_FILE="$settings" ./install.sh --non-interactive
}
expect() {
    if [[ "$2" != "$3" ]]; then
        echo "FAILED: $1. Expected $3, got $2." >&2
        docker logs --tail 30 "$name" >&2
        exit 1
    fi
    echo "ok: $1"
}
status() {
    curl -s -o /dev/null -w '%{http_code}' "$@"
}

output="$(install)"
setup="$(sed -n 's/^Create your account: //p' <<<"$output")"
expect "the setup page answers" "$(status "$setup")" 200
expect "the setup page needs its token" "$(status "$base/setup?token=wrong")" 404
expect "the script answers" "$(status "$base/js/plume.js")" 200

docker exec "$name" plume user:create --email=ada@example.com --password=correct-horse
expect "the setup page closes" "$(status "$setup")" 404
docker exec "$name" plume site:add example.com >/dev/null
key="$(docker exec "$name" plume key:create test)"
expect "an event is stored" "$(status -A 'Mozilla/5.0 (X11; Linux x86_64) Chrome/140.0.0.0 Safari/537.36' \
    -d '{"name":"pageview","url":"https://example.com/","site":"example.com"}' "$base/api/v1/events")" 202
visitors() {
    curl -s -H "Authorization: Bearer $key" "$base/api/v1/sites/example.com/current"
}
expect "the visitor counts" "$(visitors)" '{"visitors":1}'
expect "the MCP server needs a key" "$(status -X POST -d '{}' "$base/mcp")" 401

install >/dev/null
expect "an update keeps the data and the key" "$(visitors)" '{"visitors":1}'
started="$(docker inspect --format '{{.State.StartedAt}}' "$name")"
if settings=/missing.env install >/dev/null 2>&1; then
    expect "a missing PLUME_ENV_FILE stops the update" success failure
fi
expect "a missing PLUME_ENV_FILE does not stop the server" \
    "$(docker inspect --format '{{.State.StartedAt}}' "$name")" "$started"
expect "the old container is gone" "$(docker ps -aq --filter "name=$name-old" | wc -l)" 0

sites() {
    docker exec "$name" plume site:list | cut -f1 | paste -sd ' '
}
docker exec "$name" plume backup:run >/dev/null
backup="$(docker exec "$name" plume backup:restore | sed -n 's/\tserver$//p')"
docker exec "$name" plume site:add later.example >/dev/null
docker exec "$name" plume backup:restore "$backup" >/dev/null
expect "a prepared backup does not change the database" "$(sites)" "example.com later.example"
docker restart "$name" >/dev/null
for _ in $(seq 60); do
    [[ "$(status "$base/up")" == 200 ]] && break
    sleep 1
done
expect "the restart uses the backup" "$(sites)" "example.com"
expect "the restored visit is there" "$(visitors)" '{"visitors":1}'
expect "the old database stays" "$(docker exec "$name" sh -c 'ls /data | grep -c "before-.*[0-9]$"')" 1
expect "the prepared file is gone" "$(docker exec "$name" sh -c 'ls /data | grep -c "restore" || true')" 0
