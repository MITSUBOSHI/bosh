# Source this helper explicitly from an allowed .envrc.
export BOSH_DIRENV_TRACE=
_BOSH_TRACE_PARENT="${DIRENV_FILE:-$PWD/.envrc}"

_bosh_trace_file() {
    local parent child
    parent=$(printf '%s' "$1" | od -An -v -tx1 | tr -d ' \n') || return
    child=$(printf '%s' "$2" | od -An -v -tx1 | tr -d ' \n') || return
    BOSH_DIRENV_TRACE+="${parent}:${child}"$'\n'
    export BOSH_DIRENV_TRACE
}

bosh_dotenv() {
    local path
    path=$(realpath -- "${1:-.env}") || return
    dotenv "$path" || return
    _bosh_trace_file "$_BOSH_TRACE_PARENT" "$path"
}

bosh_source_env() {
    local path parent="$_BOSH_TRACE_PARENT"
    path=$(realpath -- "$1") || return
    local _BOSH_TRACE_PARENT="$path"
    source_env "$path" || return
    _bosh_trace_file "$parent" "$path"
}
