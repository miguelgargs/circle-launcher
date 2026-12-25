#!/usr/bin/env bash
set -euo pipefail

usage() {
    printf 'Usage: %s [--list | /dev/input/eventN | /dev/input/by-path/...-event-kbd]\n' "${0##*/}"
    printf 'List keyboards, or grant your user read access to one device and run evtest.\n'
}

fail() {
    printf 'setup-keyboard: %s\n' "$*" >&2
    exit 1
}

(( $# <= 1 )) || { usage >&2; exit 2; }
case "${1:---list}" in
    -h|--help)
        usage
        exit 0
        ;;
    --list)
        [[ -r /proc/bus/input/devices ]] || fail 'cannot read /proc/bus/input/devices'
        # VirtualBox's virtual PS/2 keyboard may not have a by-id symlink.
        awk -v RS='' -F '\n' '
            {
                name = "(unnamed)"
                handlers = ""
                for (i = 1; i <= NF; i++) {
                    if ($i ~ /^N: Name=/) name = substr($i, 9)
                    if ($i ~ /^H: Handlers=/) handlers = " " substr($i, 13) " "
                }
                if (handlers ~ / kbd /) {
                    n = split(handlers, parts, / +/)
                    for (i = 1; i <= n; i++)
                        if (parts[i] ~ /^event[0-9]+$/) {
                            printf "/dev/input/%s\t%s\n", parts[i], name
                            found = 1
                        }
                }
            }
            END { if (!found) print "No keyboard event devices found." > "/dev/stderr" }
        ' /proc/bus/input/devices
        exit 0
        ;;
    -*) usage >&2; exit 2 ;;
esac

(( EUID != 0 )) || fail 'run this script as your desktop user, not as root'
device=$(realpath -e -- "$1") || fail "cannot resolve device: $1"
[[ "$device" =~ ^/dev/input/event[0-9]+$ && -c "$device" ]] || fail "not an evdev event device: $1"
command -v evtest >/dev/null || fail 'install evtest (Arch: sudo pacman -S evtest)'

if [[ ! -r "$device" ]]; then
    command -v setfacl >/dev/null || fail 'install setfacl (Arch: sudo pacman -S acl)'
    user=$(id -un)
    printf 'Granting %s read access to %s. This grants access to its keystrokes.\n' "$user" "$device" >&2
    sudo setfacl -m "u:$user:r" -- "$device"
    printf 'To revoke this grant: sudo setfacl -x %q -- %q\n' "u:$user" "$device" >&2
fi

[[ -r "$device" ]] || fail "still cannot read $device"
printf 'Watching %s as %s (Ctrl+C to stop; device is not grabbed).\n' "$device" "$(id -un)" >&2
exec evtest "$device"
