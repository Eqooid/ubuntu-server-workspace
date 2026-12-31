# Source from interactive Bash so it really regains the foreground between trials.
if [[ $- != *i* || $- != *m* || ! -t 0 || $BASHPID != $$ || $# -lt 1 || $# -gt 2 ||
      ! -f $1/environment.json || -e $1/SHA256SUMS || -e $1/cycle-B ||
      ( $# == 1 && -e $1/cycle-CLI ) ||
      ( $# == 2 && ( ! -f $1/CLI/results.json || ! -f $1/cycle-CLI/after.json ||
        ( $2 != A && $2 != B ) || ( $2 == A && -e $1/cycle-A ) ||
        ( $2 == B && ( ! -f $1/A/results.json || ! -f $1/cycle-A/later.json ) ) ) ) ]]; then
    printf '%s\n' 'Source this driver with a new prepared series from interactive Bash.' >&2
    return 1 2>/dev/null || exit 1
fi

_t11_console_series() {
    local base=$1 stage stamp pid group foreground rest result=0
    local -a coordinator=(/usr/bin/python3 -I -B "${BASH_SOURCE[0]%/*}/console.py")
    local -a stages=(B D1 D2 D3 D4 D5)
    if [[ $# == 1 ]]; then
        stages=(CLI A "${stages[@]}")
    elif [[ $2 == A ]]; then
        stages=(A "${stages[@]}")
    fi
    for stage in "${stages[@]}"; do
        printf 'T11 %s\n' "$stage"
        "${coordinator[@]}" run "$base" "$stage" "$$" 0 || { result=1; break; }
        # Builtins run before another child can take the terminal.
        read -r stamp rest </proc/uptime || { result=1; break; }
        read -r pid _ _ _ group _ _ foreground rest <"/proc/$$/stat" || { result=1; break; }
        if [[ $pid != "$$" || $group != "$foreground" ]]; then
            printf '%s\n' 'Shell foreground check failed.' >&2
            result=1
            break
        fi
        if [[ $stage != CLI ]]; then
            "${coordinator[@]}" after "$base" "$stage" "$$" "$stamp" || { result=1; break; }
        fi
    done
    if (( result == 0 )); then
        "${coordinator[@]}" finish "$base" D5 "$$" 0 || result=1
    fi
    "${coordinator[@]}" seal "$base" CLI "$$" 0 || result=1
    if (( result == 0 )); then
        printf '%s\n' 'T11 collection finished. Review coverage and cleanup before qualification.'
    else
        printf '%s\n' 'T11 stopped. Inspect the private evidence before any further launch.' >&2
    fi
    return "$result"
}

if _t11_console_series "$@"; then
    unset -f _t11_console_series
else
    unset -f _t11_console_series
    return 1
fi
