#!/usr/bin/env bash
set -euo pipefail

usage() {
    printf 'Usage: %s [output.svg]\n' "${0##*/}"
    printf 'Profile circle-launcher for 30 seconds. Default: target/profiles/wheel-active.svg\n'
}

fail() {
    printf 'profile-wheel: %s\n' "$*" >&2
    exit 1
}

if [[ ${1:-} == --help || ${1:-} == -h ]]; then
    usage
    exit 0
fi
(( $# <= 1 )) || { usage >&2; exit 2; }
(( EUID != 0 )) || fail 'run as your desktop user, not as root'

command -v cargo >/dev/null || fail 'cargo is required'
command -v perf >/dev/null || fail 'install perf (Arch: sudo pacman -S --needed perf)'
command -v flamegraph >/dev/null || fail 'install flamegraph (cargo install flamegraph --locked)'

project=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
output=${1:-"$project/target/profiles/wheel-active.svg"}
CARGO_PROFILE_RELEASE_DEBUG=1 RUSTFLAGS="${RUSTFLAGS:+$RUSTFLAGS }-C force-frame-pointers=yes" \
    cargo build --manifest-path "$project/Cargo.toml" --target-dir "$project/target" --release --locked

work=$(mktemp -d)
launcher_pid=
stop_launcher() {
    if [[ -n "$launcher_pid" ]]; then
        kill "$launcher_pid" 2>/dev/null || true
        wait "$launcher_pid" 2>/dev/null || true
        launcher_pid=
    fi
}
cleanup() {
    stop_launcher
    rm -rf -- "$work"
}
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

"$project/target/release/circle-launcher" &
launcher_pid=$!
printf 'Recording for 30 seconds. Open and use the wheel now.\n' >&2
# perf stops when its foreground sleep finishes, without waiting for the launcher.
if ! perf record -e cpu-clock:u -F 199 --call-graph fp -o "$work/perf.data" -p "$launcher_pid" -- sleep 30; then
    fail 'perf could not complete the capture; check the error above'
fi
kill -0 "$launcher_pid" 2>/dev/null || fail 'the launcher exited during recording; check the error above'
stop_launcher

mkdir -p -- "$(dirname -- "$output")"
flamegraph --perfdata "$work/perf.data" -o "$output"
printf 'Flamegraph: %s\n' "$output"
