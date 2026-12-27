#!/usr/bin/env bash
set -euo pipefail

usage() {
    printf 'Usage: %s [--sudo-perf] [output.svg]\n' "${0##*/}"
    printf 'Profile circle-launcher for 30 seconds. Default: target/profiles/wheel-active.svg\n'
    printf 'Use --sudo-perf if perf cannot sample as your desktop user.\n'
}

fail() {
    printf 'profile-wheel: %s\n' "$*" >&2
    exit 1
}

sudo_perf=false
case ${1:-} in
    --help|-h) usage; exit 0 ;;
    --sudo-perf) sudo_perf=true; shift ;;
esac
if (( $# > 1 )) || [[ ${1:-} == -* ]]; then
    usage >&2
    exit 2
fi
(( EUID != 0 )) || fail 'run as your desktop user, not as root'

command -v cargo >/dev/null || fail 'cargo is required'
command -v perf >/dev/null || fail 'install perf (Arch: sudo pacman -S --needed perf)'
command -v flamegraph >/dev/null || fail 'install flamegraph (cargo install flamegraph --locked)'

project=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
output=${1:-"$project/target/profiles/wheel-active.svg"}
CARGO_PROFILE_RELEASE_DEBUG=1 RUSTFLAGS="${RUSTFLAGS:+$RUSTFLAGS }-C force-frame-pointers=yes" \
    cargo build --manifest-path "$project/Cargo.toml" --target-dir "$project/target" --release --locked

recorder=(perf)
if "$sudo_perf"; then
    sudo -v || fail 'could not authenticate for perf'
    recorder=(sudo -n -- perf)
fi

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

"$project/target/release/circle-launcher" --test-mode &
launcher_pid=$!
printf 'Recording for 30 seconds. Open and use the wheel now.\n' >&2
# perf stops when its foreground sleep finishes, without waiting for the launcher.
if ! "${recorder[@]}" record -e cpu-clock:u -F 199 --call-graph fp -o "$work/perf.data" -p "$launcher_pid" -- sleep 30; then
    if ! "$sudo_perf"; then
        printf 'If perf was denied permission, retry with --sudo-perf.\n' >&2
    fi
    fail 'perf could not complete the capture; check the error above'
fi
kill -0 "$launcher_pid" 2>/dev/null || fail 'the launcher exited during recording; check the error above'
stop_launcher

if "$sudo_perf"; then
    sudo -n -- chown -- "$(id -u):$(id -g)" "$work/perf.data"
fi
mkdir -p -- "$(dirname -- "$output")"
flamegraph --perfdata "$work/perf.data" -o "$output"
printf 'Flamegraph: %s\n' "$output"
