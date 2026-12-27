#!/usr/bin/env bash
# One snapshot of local metadata. Never open graphics or input device streams.
export LC_ALL=C
shopt -s nullglob
unset GLOBIGNORE DBUS_SYSTEM_BUS_ADDRESS SYSTEMD_BUS_ADDRESS
export SYSTEMD_COLORS=0 SYSTEMD_PAGER=cat

fatal() {
    printf 'error: %s\n' "$1" >&2
    exit 1
}

if (( $# == 1 )) && [[ $1 == -h || $1 == --help ]]; then
    printf '%s\n' 'Usage: audit-environment.sh [-h|--help]' \
        'Run a read-only Linux environment audit, or display this help.' || exit 1
    exit 0
elif (( $# )); then
    printf 'error: unsupported arguments. Try audit-environment.sh --help.\n' >&2
    exit 2
fi

[[ $OSTYPE == linux* ]] || fatal 'This audit requires Linux.'

section() {
    printf '\n[%s]\n' "$1" || fatal 'Cannot write report.'
}

row() {
    local value=$3
    printf '  %-22s %-11s %s\n' "${1//[^[:print:]]/?}" "$2" "${value//[^[:print:]]/?}" ||
        fatal 'Cannot write report.'
}

have() { command -v "$1" >/dev/null 2>&1; }

# Require a deadline for bus and optional hardware queries. Keep raw errors private.
query() {
    have "$1" && have timeout || return 127
    timeout -k 1s 3s "$@" 2>/dev/null
}

failed() {
    case $2 in
        127) row "$1" UNAVAILABLE 'Tool or timeout unavailable' ;;
        126) row "$1" DENIED 'Query denied' ;;
        124|137) row "$1" UNAVAILABLE 'Query timed out' ;;
        *) row "$1" UNKNOWN 'Query unsuccessful' ;;
    esac
}

# Only report absence under a searchable parent.
accessible() {
    local path=$1 label=$2
    if [[ -e $path ]]; then
        if [[ -r $path && ( ! -d $path || -x $path ) ]]; then return 0; fi
        row "$label" DENIED 'Insufficient access'
    elif [[ -x ${path%/*} ]]; then
        row "$label" MISSING 'Absent'
    else
        row "$label" UNKNOWN 'Parent unavailable or restricted'
    fi
    return 1
}

system_info() {
    section System
    local key value distro= version= arch= kernel= virt result boot_target manager
    local release=/etc/os-release
    [[ -r $release ]] || release=/usr/lib/os-release
    if accessible "$release" Distribution; then
        while IFS='=' read -r key value; do
            value=${value#\"}
            value=${value%\"}
            case $key in
                ID) distro=$value ;;
                VERSION_ID) version=$value ;;
            esac
        done < "$release"
        row Distribution INFO "${distro:-unknown} ${version:-unknown}"
    fi
    if have uname; then
        kernel=$(uname -r 2>/dev/null)
        arch=$(uname -m 2>/dev/null)
    fi
    if [[ -z $kernel && -r /proc/sys/kernel/osrelease ]]; then
        read -r kernel < /proc/sys/kernel/osrelease
    fi
    if [[ -n $kernel ]]; then row Kernel INFO "$kernel"; else row Kernel UNKNOWN 'No release data'; fi
    if [[ -n $arch ]]; then row Architecture INFO "$arch"; else row Architecture UNKNOWN 'No uname data'; fi
    if [[ -z $distro || -z $version || -z $arch ]]; then
        row 'Target comparison' UNKNOWN 'Incomplete OS or architecture data'
    elif [[ $distro == ubuntu && $version == 24.04 && $arch == x86_64 ]]; then
        row 'Release and CPU' PASS 'Ubuntu 24.04 x86_64 (server role unverified)'
    else
        row 'Target comparison' WARN 'Differs from Ubuntu 24.04 x86_64'
    fi
    virt=$(query systemd-detect-virt)
    result=$?
    if [[ ${kernel,,} == *microsoft* || $virt == wsl ]]; then
        row Virtualization INFO 'WSL (guest console and hardware evidence limited)'
    elif (( result == 0 )) && [[ -n $virt ]]; then
        row Virtualization INFO "$virt (guest-visible resources only)"
    elif (( result == 1 )) && [[ $virt == none ]]; then
        row Virtualization INFO 'None detected'
    else
        failed Virtualization "$result"
    fi
    if manager=$(query systemctl --no-ask-password show -p SystemState --value) && [[ -n $manager ]]; then
        row 'Systemd manager' INFO "$manager"
    else
        failed 'Systemd manager' "$?"
    fi
    if boot_target=$(query systemctl --no-ask-password get-default) && [[ $boot_target == *.target ]]; then
        if [[ $boot_target == multi-user.target ]]; then
            row 'Default target' PASS "$boot_target"
        else
            row 'Default target' WARN "$boot_target (verify CLI boot)"
        fi
    else
        failed 'Default target' "$?"
    fi
}

memory_row() {
    if [[ -n $2 ]]; then
        row "$1" INFO "$(( $2 / 1024 )) MiB"
    else
        row "$1" UNKNOWN 'Counter unavailable'
    fi
}

hardware() {
    section Hardware
    local count= key value unit total= free= swap= type data
    if have getconf; then count=$(getconf _NPROCESSORS_ONLN 2>/dev/null); fi
    if [[ ! $count =~ ^[0-9]+$ ]] && have nproc; then count=$(nproc --all 2>/dev/null); fi
    if [[ $count =~ ^[0-9]+$ ]]; then row 'Logical CPUs' INFO "$count"; else row 'Logical CPUs' UNKNOWN 'No count'; fi
    if accessible /proc/meminfo Memory; then
        while read -r key value unit; do
            [[ $unit == kB && $value =~ ^[0-9]+$ ]] || continue
            case $key in
                MemTotal:) total=$value ;;
                MemAvailable:) free=$value ;;
                SwapTotal:) swap=$value ;;
            esac
        done < /proc/meminfo
        memory_row 'Visible RAM' "$total"
        memory_row 'Available RAM' "$free"
        memory_row 'Configured swap' "$swap"
    fi
    if data=$(query df -BM --output=fstype,size,avail /); then
        read -r type total free <<< "${data##*$'\n'}"
        if [[ $total =~ ^[0-9]+M$ && $free =~ ^-?[0-9]+M$ ]]; then
            row 'Root filesystem' INFO "$type, ${total%M} MiB total, ${free%M} MiB available"
        else
            row 'Root filesystem' UNKNOWN 'Unexpected counters'
        fi
    else
        failed 'Root filesystem' "$?"
    fi
}

driver() {
    local path=$1 link
    if [[ -L $path/driver ]]; then
        if have readlink && link=$(readlink "$path/driver" 2>/dev/null); then
            row 'Kernel driver' INFO "${link##*/}"
        else
            row 'Kernel driver' UNAVAILABLE 'Cannot resolve driver link'
        fi
    elif [[ -x $path ]]; then
        row 'Kernel driver' UNKNOWN 'No binding visible'
    else
        row 'Kernel driver' UNKNOWN 'Device metadata inaccessible'
    fi
}

controllers() {
    local path class model count=0 incomplete=0
    local bus=/sys/bus/pci/devices
    have lspci || row lspci UNAVAILABLE 'Using sysfs only'
    accessible "$bus" 'PCI inventory' || return
    for path in "$bus"/*; do
        if ! { read -r class < "$path/class"; } 2>/dev/null; then
            incomplete=1
            continue
        fi
        [[ $class == 0x03* ]] || continue
        ((count+=1))
        if model=$(query lspci -s "${path##*/}") && [[ -n $model ]]; then
            row 'PCI display' INFO "${model#* }"
        else
            row 'PCI display' INFO 'Display class visible, model unavailable'
        fi
        driver "$path"
    done
    if (( incomplete )); then row 'PCI inventory' UNKNOWN 'Some class fields inaccessible'; fi
    if (( ! count )); then row 'PCI display' INFO 'None observed (non-PCI devices possible)'; fi
}

connector() {
    local path=$1 state mode modes= seen=0
    local name=${path##*/}
    if accessible "$path/status" "$name"; then
        if read -r state < "$path/status" && [[ $state == connected || $state == disconnected ]]; then
            row "$name" INFO "$state"
        else
            row "$name" UNKNOWN 'Connection state unclear'
        fi
    fi
    accessible "$path/modes" 'Display modes' || return
    while read -r mode; do
        [[ -n $mode ]] || continue
        ((seen+=1))
        if (( seen <= 5 )); then modes+=" $mode"; fi
    done < "$path/modes"
    if (( seen )); then
        if (( seen > 5 )); then modes+=' ...'; fi
        row 'Display modes' INFO "$seen listed,${modes}"
    else
        row 'Display modes' UNKNOWN 'No modes listed'
    fi
}

graphics() {
    section Graphics
    controllers
    local path name read_access write_access cards=0 renders=0 connectors=0
    if accessible /sys/class/drm 'DRM metadata'; then
        for path in /sys/class/drm/*; do
            name=${path##*/}
            if [[ $name =~ ^(card|renderD)[0-9]+$ ]]; then
                row 'DRM metadata' INFO "$name"
                driver "$path/device"
            elif [[ $name =~ ^card[0-9]+-.+ ]]; then
                ((connectors+=1))
                connector "$path"
            fi
        done
        if (( ! connectors )); then row Connectors INFO 'None visible'; fi
    fi
    if accessible /dev/dri 'DRM directory'; then
        for path in /dev/dri/*; do
            name=${path##*/}
            [[ $name =~ ^(card|renderD)[0-9]+$ && -c $path ]] || continue
            if [[ $name == card* ]]; then ((cards+=1)); else ((renders+=1)); fi
            read_access=no
            write_access=no
            [[ -r $path ]] && read_access=yes
            [[ -w $path ]] && write_access=yes
            row "$name" INFO "Process access read=$read_access write=$write_access"
        done
        if (( cards )); then row 'Primary nodes' INFO "$cards"; else row 'Primary nodes' MISSING 'None visible'; fi
        row 'Render nodes' INFO "$renders (backend dependent)"
    fi
    row 'Managed access' UNKNOWN 'Direct permissions do not predict logind grants'
}

# Return success only for an active unit so we can avoid activating idle logind.
unit_state() {
    local data key value load= active=
    if data=$(query systemctl --no-ask-password show -p LoadState -p ActiveState "$1"); then
        while IFS='=' read -r key value; do
            case $key in
                LoadState) load=$value ;;
                ActiveState) active=$value ;;
            esac
        done <<< "$data"
        case $load in
            not-found) row "$1" MISSING 'Unit not found' ;;
            '') row "$1" UNKNOWN 'No unit metadata' ;;
            *) row "$1" INFO "$load, ${active:-unknown}" ;;
        esac
    else
        failed "$1" "$?"
    fi
    [[ $active == active ]]
}

console_check='Run from the local VM console'
session() {
    section Session
    local path data key value seat= active= remote= session_tty= foreground= terminal ssh_hint=no
    if [[ ! -t 0 ]]; then
        terminal=non-interactive
    elif have tty && path=$(tty 2>/dev/null); then
        if [[ $path =~ ^/dev/tty[1-9][0-9]*$ ]]; then
            terminal=${path#/dev/}
        elif [[ $path == /dev/pts/* ]]; then
            terminal=pseudo-terminal
        else
            terminal='other terminal'
        fi
    else
        terminal='terminal (unclassified)'
    fi
    row 'Standard input' INFO "$terminal"
    if [[ -n ${SSH_CONNECTION:-} || -n ${SSH_TTY:-} || -n ${SSH_CLIENT:-} ]]; then
        ssh_hint=yes
    fi
    row 'SSH indicators' INFO "$ssh_hint (environment only)"
    if [[ $ssh_hint == yes ]]; then
        row 'SSH context' INFO 'Possible SSH session. Repeat on local console'
    fi
    if [[ -r /sys/class/tty/tty0/active ]] && read -r foreground < /sys/class/tty/tty0/active; then
        row 'Foreground VT' INFO "$foreground"
    else
        row 'Foreground VT' UNKNOWN 'No active console data'
    fi
    if ! unit_state systemd-logind.service; then
        row 'Session and seat' UNAVAILABLE 'Active logind not confirmed'
        return
    fi
    # "self" targets the caller even if XDG_SESSION_ID is stale or forged.
    if data=$(query loginctl --no-ask-password show-session self \
        -p Active -p Remote -p Seat -p State -p Class -p Type -p TTY); then
        while IFS='=' read -r key value; do
            case $key in
                Seat) seat=$value ;;
                TTY) session_tty=$value ;;
                Remote) remote=$value ;;
                Active) active=$value ;;
                State|Class|Type) row "Session $key" INFO "$value" ;;
            esac
        done <<< "$data"
        row 'Remote / active' INFO "${remote:-unknown} / ${active:-unknown}"
        if [[ -n $seat ]]; then
            row 'Current seat' INFO "$seat"
        elif [[ $remote == yes ]]; then
            row 'Current seat' N/A 'No seat reported for remote session'
        else
            row 'Current seat' UNKNOWN 'No seat reported'
        fi
        if [[ $ssh_hint == yes && $remote == no ]] || [[ $terminal == tty* && $remote == yes ]]; then
            row Context WARN 'Conflicting remote and local evidence'
        elif [[ $terminal == tty* && $terminal == "$session_tty" && $terminal == "$foreground" &&
                $remote == no && $active == yes && -n $seat ]]; then
            console_check='Active local VT and seat observed'
        elif [[ $remote == yes ]]; then
            row Context INFO 'Remote session. Check local console separately'
        else
            row Context UNKNOWN 'Active local VT and seat unconfirmed'
        fi
    else
        failed 'Current session' "$?"
        row 'Current seat' UNKNOWN 'No current-session data'
    fi
}

input_devices() {
    section Input
    local path events=0 readable=0 handlers=0 keyboard=no pointer=no line
    if accessible /dev/input 'Input directory'; then
        for path in /dev/input/event*; do
            [[ ${path##*/} =~ ^event[0-9]+$ && -c $path ]] || continue
            ((events+=1))
            [[ -r $path ]] && ((readable+=1))
        done
        if (( events )); then
            row 'Event nodes' INFO "$events visible, $readable readable by this process"
        else
            row 'Event nodes' MISSING 'None visible'
        fi
    fi
    if accessible /proc/bus/input/devices 'Input metadata'; then
        while IFS= read -r line; do
            [[ $line == 'H: Handlers='* ]] || continue
            ((handlers+=1))
            [[ $line == *kbd* ]] && keyboard=yes
            [[ $line == *mouse* ]] && pointer=yes
        done < /proc/bus/input/devices
        row 'Handler records' INFO "$handlers"
        if (( handlers )); then
            row 'Keyboard / pointer' INFO "$keyboard / $pointer (kbd and mouse hints only)"
        else
            row 'Keyboard / pointer' UNKNOWN 'No handler information'
        fi
    fi
}

runtime() {
    section Runtime
    local key dir=${XDG_RUNTIME_DIR:-} mode
    for key in XDG_SESSION_ID WAYLAND_DISPLAY DISPLAY; do
        if [[ -n ${!key} ]]; then row "$key" INFO set; else row "$key" INFO unset; fi
    done
    case ${XDG_SESSION_TYPE:-} in
        tty|wayland|x11|mir|web|unspecified) row XDG_SESSION_TYPE INFO "$XDG_SESSION_TYPE" ;;
        '') row XDG_SESSION_TYPE INFO unset ;;
        *) row XDG_SESSION_TYPE UNKNOWN 'Unrecognized value' ;;
    esac
    if [[ -z $dir ]]; then
        row XDG_RUNTIME_DIR MISSING 'Unset or empty'
    elif [[ $dir != /* || -L $dir ]]; then
        row XDG_RUNTIME_DIR WARN 'Relative path or symbolic link'
    elif [[ ! -d $dir ]]; then
        if [[ -e $dir ]]; then
            row XDG_RUNTIME_DIR WARN 'Not a directory'
        elif [[ -x ${dir%/*}/ ]]; then
            row XDG_RUNTIME_DIR MISSING 'Directory absent'
        else
            row XDG_RUNTIME_DIR UNKNOWN 'Parent absent or inaccessible'
        fi
    else
        if [[ -r $dir && -w $dir && -x $dir ]]; then
            row XDG_RUNTIME_DIR PASS 'Directory accessible'
        else
            row XDG_RUNTIME_DIR DENIED 'Incomplete process access'
        fi
        if [[ -O $dir ]]; then
            row 'Runtime owner' PASS 'Matches effective user'
        else
            row 'Runtime owner' WARN 'Different owner'
        fi
        if mode=$(query stat -Lc %a -- "$dir"); then
            if [[ $mode == 700 ]]; then
                row 'Runtime mode' PASS '0700'
            else
                row 'Runtime mode' WARN "Mode $mode (expected 700)"
            fi
        else
            failed 'Runtime mode' "$?"
        fi
    fi
}

recovery() {
    section Recovery
    local path count=0
    unit_state ssh.service || :
    unit_state ssh.socket || :
    row 'New SSH connection' UNKNOWN 'Untested. Preserve existing access'
    for path in /dev/tty[1-9]*; do
        [[ $path =~ ^/dev/tty[1-9][0-9]*$ && -c $path ]] && ((count+=1))
    done
    row 'Virtual consoles' INFO "$count numbered nodes visible"
    row 'Alternate TTY' UNKNOWN 'Verify login and return manually'
}

printf 'Ubuntu Server Workspace\nEnvironment Audit\n' || fatal 'Cannot write report.'
system_info
hardware
graphics
session
input_devices
runtime
recovery
section Summary
row 'Audit execution' PASS 'Completed'
row 'Local console' INFO "$console_check"
row 'Recovery' UNKNOWN 'Check alternate VT and existing SSH manually'
row 'Graphics readiness' UNKNOWN 'KMS and compositor validation pending (T05)'
exit 0
