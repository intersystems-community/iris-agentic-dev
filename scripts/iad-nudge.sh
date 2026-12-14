#!/usr/bin/env bash
# PreToolUse hook on Bash, optional: names the iris-agentic-dev tool for a command that reaches IRIS
# around it (`docker exec ... iris session|terminal`, `irissession`, `irispython`, or curl to
# `/api/atelier/`). Off unless IRIS_DEV_NUDGE is 1 or true, and off it exits before reading stdin.
#
# It encourages and never blocks: its only output is additionalContext, never a permission
# decision. It fails open: any error exits 0 with no output. A `# iad-gap: <why>` comment in the
# command silences it and logs the reason to
# ${XDG_STATE_HOME:-~/.local/state}/iris-agentic-dev/iad-gaps.jsonl, so what iad cannot do becomes
# a list. Tests: crates/iris-agentic-dev-bin/tests/unit/test_plugin_iad_nudge.rs.

case "${IRIS_DEV_NUDGE:-}" in
    1 | true) ;;
    *) exit 0 ;;
esac
command -v jq >/dev/null 2>&1 || exit 0

# Word boundaries spelled out: BSD grep (macOS) and GNU grep agree on these, not on `\b`.
L='(^|[^[:alnum:]_])'
R='([^[:alnum:]_]|$)'
SESSION="${L}exec[[:space:]]([^|;&]*[^[:alnum:]_])?iris[[:space:]]+(session|terminal)${R}|${L}irissession${R}"
PYTHON="${L}exec[[:space:]]([^|;&]*[^[:alnum:]_])?irispython${R}"
ATELIER="${L}curl${R}.*/api/atelier/"
# shellcheck disable=SC2016 # a literal $, not an expansion
LOAD='\$system\.obj\.(load|compile)'
UNITTEST='%UnitTest'
SQL="iris\.sql|dbapi|${L}select[[:space:]]|${L}insert[[:space:]]+into${R}|${L}delete[[:space:]]+from${R}|${L}update[[:space:]]+[^[:space:]]+[[:space:]]+set${R}"

DOCS='https://github.com/intersystems-community/iris-agentic-dev/blob/master/docs/tools.md'
WHY="It reaches the IRIS that .iris-agentic-dev.toml names and returns structured errors. Run \`check_config\` first if unsure it connects. Tools: the iris-agentic-dev skill, or ${DOCS}. If iad cannot do this, add \`# iad-gap: <why>\` to the command. (From the iris-dev plugin; unset IRIS_DEV_NUDGE to stop it.)"

has() { printf '%s\n' "$CMD" | grep -Eq "$@"; }

# Prints `kind|tool|what` for a command that goes around iad; prints nothing otherwise.
tool_for() {
    local trimmed="${CMD#"${CMD%%[![:space:]]*}"}"
    case "${trimmed%% *}" in
        grep | rg | git | echo | cat | sed | awk) return ;;
    esac
    if has "$ATELIER"; then
        # shellcheck disable=SC2016 # literal backticks for the note
        echo 'atelier|iris_doc|reads and saves documents (mode=get|put); `iris_compile` compiles'
        return
    fi
    has -i "$SESSION" || has "$PYTHON" || return
    if has -i "$UNITTEST"; then
        echo 'unittest|iris_test|runs %UnitTest and returns each assertion'
    elif has -i "$LOAD"; then
        echo 'load|iris_doc|saves source with mode="put", compile=true'
    elif has -i "$SQL"; then
        echo 'sql|iris_query|runs SQL and returns rows'
    else
        echo "execute|iris_execute|runs ObjectScript in the project's namespace"
    fi
}

log_gap() {
    local state="${XDG_STATE_HOME:-$HOME/.local/state}/iris-agentic-dev"
    mkdir -p "$state" || return
    jq -nc --arg at "$(date -u +%Y-%m-%dT%H:%M:%S+00:00)" --arg cwd "$PWD" --arg why "$1" \
        --arg command "${CMD:0:500}" '{at: $at, cwd: $cwd, why: $why, command: $command}' \
        >>"$state/iad-gaps.jsonl"
}

# True if this session already had the full note for this kind; marks it otherwise.
seen() {
    local dir="${TMPDIR:-/tmp}"
    dir="${dir%/}/iad-nudge"
    local safe
    safe=$(printf '%s' "$SESSION_ID" | tr -c 'A-Za-z0-9_-' '_' | cut -c1-80)
    [[ -e "$dir/$safe.$1" ]] && return 0
    mkdir -p "$dir" && : >"$dir/$safe.$1"
    return 1
}

main() {
    local input
    input=$(cat)
    # No here-strings: bash 3.2 (macOS) writes them to a temp file, which fails when TMPDIR does.
    CMD=$(printf '%s' "$input" | jq -er '.tool_input.command | strings') || return
    SESSION_ID=$(printf '%s' "$input" | jq -r '.session_id // "none" | tostring')

    local found
    found=$(tool_for)
    [[ -n "$found" ]] || return

    local why
    why=$(printf '%s\n' "$CMD" | sed -nE 's/.*#[[:space:]]*iad-gap:[[:space:]]*(.+)$/\1/p' | head -n1)
    if [[ -n "$why" ]]; then
        log_gap "$(printf '%s' "$why" | sed -E 's/[[:space:]]+$//')"
        return
    fi

    local kind="${found%%|*}" rest="${found#*|}"
    local tool="${rest%%|*}" what="${rest#*|}" note
    if seen "$kind"; then
        note="iad: \`$tool\` does this ($what)."
    else
        note="This command goes around iris-agentic-dev. Use \`$tool\` instead: it $what."$'\n'"$WHY"
    fi
    jq -nc --arg note "$note" '{hookSpecificOutput: {hookEventName: "PreToolUse", additionalContext: $note}}'
}

main 2>/dev/null
exit 0
