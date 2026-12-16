#!/usr/bin/env bash
# PreToolUse hook on Bash, optional: names the iris-agentic-dev tool for a command that reaches IRIS
# around it (`docker exec ... iris session|terminal`, `irissession`, `irispython`, or curl to
# `/api/atelier/`). Off unless IRIS_DEV_NUDGE is 1 or true, and off it exits before reading stdin.
#
# It encourages and never blocks: its only output is additionalContext, never a permission
# decision. It fails open: any error exits 0 with no output. A `# iad-gap: <why>` comment in the
# command silences it and logs the reason to
# ${XDG_STATE_HOME:-~/.local/state}/iris-agentic-dev/iad-gaps.jsonl, so what iad cannot do becomes
# a list. Same rules as productivity-framework's iad-nudge.py (spec 099). Tests:
# crates/iris-agentic-dev-bin/tests/unit/test_plugin_iad_nudge.rs.

case "${IRIS_DEV_NUDGE:-}" in
    1 | true) ;;
    *) exit 0 ;;
esac
command -v jq >/dev/null 2>&1 || exit 0

DOCS='https://github.com/intersystems-community/iris-agentic-dev/blob/master/docs/tools.md'
# shellcheck disable=SC2016 # literal backticks for the note
WHY='It reaches the IRIS that .iris-agentic-dev.toml names and returns structured errors. Run `check_config` first if unsure it connects. Tools: the iris-agentic-dev skill, or '"$DOCS"'. If iad cannot do this, add `# iad-gap: <why>` to the command. (From the iris-dev plugin; unset IRIS_DEV_NUDGE to stop it.)'

# One jq program reads the payload and decides. Whether a command goes around iad is read with
# heredoc bodies and quoted text removed, one piped or chained part at a time, skipping parts that
# start with a quiet command (grep, git, echo, ...); inside `exec ... sh -c` the quoted text is the
# command, so there the whole command is read. Which tool fits is read from the whole command.
# Prints nothing for a command that does not go around iad; otherwise six lines: kind, the gap
# reason (JSON, null when there is none), the log row, the full note, the short note, and a session
# name safe for a file name. A gap row masks credentials, since commands carry them: `-u`/`--user`
# values, `user:pass@` in a URL, an Authorization header, a password, secret, token or API key given
# with `=`, `:` or a space, and the arguments of a `...Password(` call.
# shellcheck disable=SC2016 # jq's own `$` variables
PROG='
def quiet: ["grep", "rg", "git", "echo", "cat", "sed", "awk"];
def first_word: sub("^\\s+"; "") | [splits("\\s+")][0];
def tool_for:
  . as $c
  | gsub("<<-?\\s*[\\x27\"]?(?<t>\\w+)[\\x27\"]?[^\\n]*\\n(?s:.*?)\\n\\s*\\k<t>\\s*(?=\\n|$)"; "<<HEREDOC")
  | gsub("\\x27[^\\x27]*\\x27|\"(?:[^\"\\\\]|\\\\(?s:.))*\""; "\\x27\\x27")
  | [splits("\\|\\|?|&&|;|\\n") | select(test("\\S")) | select((first_word | IN(quiet[])) | not)]
  | join("\n") as $live
  | if $live == "" then empty
    elif ($live | test("\\bcurl\\b")) and ($c | test("\\bcurl\\b[^\\n]*/api/atelier/")) then
      ["atelier", "iris_doc", "reads and saves documents (mode=get|put); `iris_compile` compiles"]
    else
      (if ($live | test("\\bexec\\b[^|;&\\n]*\\b(ba|z)?sh\\s+-l?c\\b")) then $c else $live end) as $inner
      | if ($inner | test("(?i)\\bexec\\b[^|;&\\n]*\\biris\\s+(session|terminal)\\b|\\birissession\\b"))
          or ($inner | test("\\bexec\\b[^|;&\\n]*\\birispython\\b")) then
          if ($c | test("(?i)%UnitTest")) then
            ["unittest", "iris_test", "runs %UnitTest and returns each assertion"]
          elif ($c | test("(?i)\\$system\\.obj\\.(load|compile)")) then
            ["load", "iris_doc", "saves source with mode=\"put\", compile=true"]
          elif ($c | test("(?i)iris\\.sql|dbapi|\\bselect\\s|\\binsert\\s+into\\b|\\bdelete\\s+from\\b|\\bupdate\\s+\\S+\\s+set\\b")) then
            ["sql", "iris_query", "runs SQL and returns rows"]
          else
            ["execute", "iris_execute", "runs ObjectScript in the project\u0027s namespace"]
          end
        else empty end
    end;
def redact:
  gsub("(?<f>(?:-u|--user)(?:\\s+|=))\\S+"; "\(.f)[REDACTED]")
  | gsub("://[^/@\\s]+@"; "://[REDACTED]@")
  | gsub("(?i)(?<h>authorization:\\s*)(?:[a-z]+\\s+)?[^\"\\x27\\s]+"; "\(.h)[REDACTED]")
  | gsub("(?i)(?<p>password\\()[^)]*"; "\(.p)[REDACTED]")
  | gsub("(?i)(?<k>(?:password|secret|token|api_?key)(?:[\"\\x27]?\\s*[=:]\\s*|\\s+))[^\\s&;\"\\x27)]+"; "\(.k)[REDACTED]");
(.tool_input.command | strings) as $c
| ($c | tool_for) as [$kind, $tool, $what]
| ([$c | capture("#\\s*iad-gap:\\s*(?<w>.+)").w | sub("\\s+$"; "")] | first) as $why
| def out(note): {hookSpecificOutput: {hookEventName: "PreToolUse", additionalContext: note}} | tojson;
  $kind,
  ($why | tojson),
  ({at: (now | strftime("%Y-%m-%dT%H:%M:%S+00:00")), cwd: $cwd, why: $why, command: ($c | redact | .[:500])} | tojson),
  out("This command goes around iris-agentic-dev. Use `\($tool)` instead: it \($what).\n\($note)"),
  out("iad: `\($tool)` does this (\($what))."),
  (.session_id // "none" | tostring | gsub("[^A-Za-z0-9_-]"; "_") | .[:80])
'

# True if this session already had the full note for this kind; marks it otherwise. The markers
# live in a directory of this user's own, mode 700. One that is a symlink or someone else's is
# refused (no marker, so the full note again), and a marker never opens an existing path.
seen() {
    local dir="${TMPDIR:-/tmp}"
    dir="${dir%/}/iad-nudge-$(id -u)"
    if [[ ! -e "$dir" && ! -L "$dir" ]]; then
        mkdir -m 700 "$dir" || return 1
    fi
    [[ -d "$dir" && ! -L "$dir" && -O "$dir" ]] || return 1
    [[ -e "$dir/$1" ]] && return 0
    (set -C && : >"$dir/$1")
    return 1
}

log_gap() {
    local state="${XDG_STATE_HOME:-$HOME/.local/state}/iris-agentic-dev"
    (
        umask 077
        mkdir -p "$state" && chmod 700 "$state" || exit
        printf '%s\n' "$1" >>"$state/iad-gaps.jsonl" && chmod 600 "$state/iad-gaps.jsonl"
    )
}

main() {
    local out
    out=$(jq -r --arg cwd "$PWD" --arg note "$WHY" "$PROG") || return
    local kind why row full short session
    {
        read -r kind
        read -r why
        read -r row
        read -r full
        read -r short
        read -r session
    } < <(printf '%s\n' "$out")
    [[ -n "$session" ]] || return
    if [[ "$why" != null ]]; then
        log_gap "$row"
    elif seen "$session.$kind"; then
        printf '%s\n' "$short"
    else
        printf '%s\n' "$full"
    fi
}

main 2>/dev/null
exit 0
