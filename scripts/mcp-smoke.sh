#!/usr/bin/env bash
# End-to-end smoke test of the PXStudio MCP server (spec task 8.1).
#
# Start the app first (`nsh run`); this script talks to it over HTTP and changes the
# live session: it opens the demo device, captures, adds a UART decoder and exports
# files to a temp directory. It stops at the first failed step and exits non-zero.
#
# Usage: scripts/mcp-smoke.sh [url]      (default http://127.0.0.1:10110/mcp)
# Needs: curl, node (JSON handling only).
set -u

URL="${1:-http://127.0.0.1:10110/mcp}"
OUT="$(mktemp -d "${TMPDIR:-/tmp}/pxstudio-smoke.XXXXXX")"
STEP=""
ID=0
RESP=""

fail() {
  echo "FAIL [$STEP]: $*" >&2
  [ -n "$RESP" ] && echo "  response: $(printf '%s' "$RESP" | head -c 600)" >&2
  exit 1
}

step() { STEP="$1"; echo "== $STEP"; }

# rpc METHOD PARAMS_JSON -> RESP (the JSON-RPC response); fails on transport or JSON-RPC errors.
rpc() {
  ID=$((ID + 1))
  local body
  body="$(node -e 'console.log(JSON.stringify({jsonrpc:"2.0",id:+process.argv[1],method:process.argv[2],params:JSON.parse(process.argv[3])}))' "$ID" "$1" "$2")" || fail "bad request JSON"
  RESP="$(curl -sS --max-time 330 -H 'Content-Type: application/json' -H 'Accept: application/json' -d "$body" "$URL")" \
    || fail "cannot reach $URL (is the app running?)"
  js 'if (r.error) process.exit(2)' || fail "JSON-RPC error"
}

# js CODE: run CODE with `r` = the last response; exit status is node's.
js() { printf '%s' "$RESP" | node -e 'let buf="";process.stdin.on("data",d=>buf+=d).on("end",()=>{const r=JSON.parse(buf);'"$1"'})'; }

# val CODE: print the value of an expression over `r`.
val() { js "const v=($1); console.log(typeof v==='string'?v:JSON.stringify(v))"; }

# call TOOL ARGS_JSON -> RESP; fails when the tool answers isError.
call() {
  rpc tools/call "$(node -e 'console.log(JSON.stringify({name:process.argv[1],arguments:JSON.parse(process.argv[2])}))' "$1" "$2")"
  js 'if (r.result.isError) process.exit(3)' || fail "tool $1 failed: $(val 'r.result.structuredContent')"
}

# sc EXPR: value of an expression over r, where `s` is result.structuredContent.
sc() { val "(s=>$1)(r.result.structuredContent)"; }

# tx EXPR: value of an expression over the JSON in the result's text content, as `t` (PXTOOL tools that
# answer with an array put it there; structuredContent has only the count).
tx() { val "(t=>$1)(JSON.parse(r.result.content[0].text))"; }

# check DESCRIPTION EXPR: EXPR over r and s must be truthy.
check() {
  js "const s=r.result&&r.result.structuredContent;if(!($2))process.exit(4)" || fail "check failed: $1"
}

step "initialize"
rpc initialize '{"protocolVersion":"2025-03-26","capabilities":{},"clientInfo":{"name":"mcp-smoke","version":"1"}}'
check "protocolVersion" 'r.result.protocolVersion && r.result.serverInfo'
echo "   server: $(val 'r.result.serverInfo.name + " " + (r.result.serverInfo.version||"")')"

step "tools/list"
rpc tools/list '{}'
check "at least 90 tools with the key ones" 'r.result.tools.length>=90 && ["get_devices","start_capture","wait_capture","add_analyzer","analyze_signal","find_glitches","export_raw_data_csv","query_log","group_log_errors"].every(n=>r.result.tools.some(t=>t.name===n))'
echo "   tools: $(val 'r.result.tools.length')"

step "get_devices"
call get_devices '{}'
DEMO="$(tx 't.find(d=>/demo/i.test(d.display_name)&&d.driver_name!==undefined||d.is_demo)?.id || t.find(d=>/demo/i.test(d.display_name))?.id || ""')"
[ -n "$DEMO" ] || fail "no demo device in the list"
echo "   demo device: $DEMO"

step "open_device (demo)"
call open_device "$(node -e 'console.log(JSON.stringify({device_id:process.argv[1]}))' "$DEMO")"

step "start_capture"
call start_capture '{}'
check "started" 's.started===true'
echo "   capture_id: $(sc 's.capture_id')"

step "wait_capture"
call wait_capture '{"timeoutSeconds":120}'
echo "   state: $(sc 's.state_name')  samples: $(sc 's.samples')"
check "capture finished with data" 's.have_data===true && s.samples>0'

step "add_analyzer (UART)"
call add_analyzer '{"analyzerName":"uart","settings":{"channelMap":{"rx":0}}}'
AID="$(sc 's.analyzerId')"
[ -n "$AID" ] && [ "$AID" != "undefined" ] || fail "no analyzerId in the result"
echo "   analyzerId: $AID"

step "wait_analyzers"
call wait_analyzers '{}'

step "get_analyzer_results"
call get_analyzer_results "$(node -e 'console.log(JSON.stringify({analyzerId:process.argv[1],maxCount:20}))' "$AID")"
check "annotations are listed" 'typeof s.total==="number" && s.returned>0'
echo "   annotations: returned $(sc 's.returned') of $(sc 's.total')"
js 'const t=JSON.parse(r.result.content[0].text);if(t.some(a=>a.texts.some(x=>/^color:#/.test(x))))process.exit(5)' || fail "a color marker is in the annotation texts"

step "analyze_signal"
call analyze_signal '{"channels":[0,1]}'
echo "   $(sc 'JSON.stringify(s).slice(0,160)')"

step "find_glitches"
call find_glitches '{"channel":0,"max_width_ns":100000}'
check "has a total" 'typeof s.total==="number"'
echo "   glitches: $(sc 's.total')"

step "export_raw_data_csv"
call export_raw_data_csv "$(node -e 'console.log(JSON.stringify({directory:process.argv[1]+"/csv",channels:[0]}))' "$OUT")"
ls "$OUT"/csv/*.csv >/dev/null 2>&1 || fail "no CSV file written in $OUT/csv"
[ -s "$(ls "$OUT"/csv/*.csv | head -1)" ] || fail "the CSV file is empty"
echo "   files: $(ls "$OUT/csv" | tr '\n' ' ')"

step "query_log"
call query_log '{"limit":20}'
check "records is an array" 'Array.isArray(s.records)'
echo "   records: $(sc 's.records.length')"

step "group_log_errors"
call group_log_errors '{"min_level":"warning","limit":10}'
check "groups is an array" 'Array.isArray(s.groups)'
echo "   groups: $(sc 's.groups.length')"

step "prompts/list"
rpc prompts/list '{}'
check "the 3 prompts" '["check_signal_quality","check_protocol_errors","analyze_last_run_errors"].every(n=>r.result.prompts.some(p=>p.name===n))'

STEP="done"
echo "OK: all steps passed (exports in $OUT)"
