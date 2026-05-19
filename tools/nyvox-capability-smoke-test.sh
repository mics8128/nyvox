#!/usr/bin/env bash
set -euo pipefail

# Nyvox OpenAI-compatible endpoint capability smoke test.
#
# Dependencies: curl. Optional: websocat for Realtime WebSocket probing.
# Secrets: never prints the API key. Do not run with shell tracing enabled.
#
# Required:
#   NYVOX_API_KEY=...
#   NYVOX_AUDIO=/path/to/short.wav
# Optional:
#   NYVOX_BASE_URL=https://api.openai.com
#   NYVOX_MODEL=gpt-4o-mini-transcribe
#   NYVOX_TIMEOUT_SECONDS=30
#   NYVOX_REALTIME_PROBE=0|1
#   NYVOX_REALTIME_MODEL=gpt-4o-mini-transcribe
#   NYVOX_REALTIME_URL=wss://api.openai.com/v1/realtime?intent=transcription

BASE_URL="${NYVOX_BASE_URL:-https://api.openai.com}"
MODEL="${NYVOX_MODEL:-gpt-4o-mini-transcribe}"
REALTIME_MODEL="${NYVOX_REALTIME_MODEL:-$MODEL}"
AUDIO="${NYVOX_AUDIO:-}"
TIMEOUT="${NYVOX_TIMEOUT_SECONDS:-30}"
TRANSCRIPTIONS_URL="${BASE_URL%/}/v1/audio/transcriptions"
REALTIME_URL="${NYVOX_REALTIME_URL:-wss://api.openai.com/v1/realtime?intent=transcription}"

if [[ -z "${NYVOX_API_KEY:-}" ]]; then
  echo "NYVOX_API_KEY is required" >&2
  exit 2
fi

if [[ -z "$AUDIO" || ! -f "$AUDIO" ]]; then
  echo "NYVOX_AUDIO must point to a short provider-safe audio file (WAV recommended)" >&2
  exit 2
fi

TMPDIR="$(mktemp -d)"
trap 'rm -rf "$TMPDIR"' EXIT

host_for_json() {
  python3 - "$BASE_URL" <<'PY'
import sys, urllib.parse
print(urllib.parse.urlparse(sys.argv[1]).netloc or sys.argv[1])
PY
}

json_string() {
  python3 - "$1" <<'PY'
import json, sys
print(json.dumps(sys.argv[1]))
PY
}

probe_batch() {
  local body="$TMPDIR/batch.json"
  local status
  status="$(
    curl --silent --show-error --max-time "$TIMEOUT" \
      --output "$body" --write-out "%{http_code}" \
      --request POST "$TRANSCRIPTIONS_URL" \
      --header "Authorization: Bearer ${NYVOX_API_KEY}" \
      --form "model=${MODEL}" \
      --form "file=@${AUDIO}" \
      --form "response_format=json" \
      || true
  )"
  printf '%s' "$status" > "$TMPDIR/batch.status"
  [[ "$status" =~ ^2[0-9][0-9]$ ]]
}

probe_sse() {
  local body="$TMPDIR/sse.txt"
  local status
  status="$(
    curl --silent --show-error --no-buffer --max-time "$TIMEOUT" \
      --output "$body" --write-out "%{http_code}" \
      --request POST "$TRANSCRIPTIONS_URL" \
      --header "Authorization: Bearer ${NYVOX_API_KEY}" \
      --form "model=${MODEL}" \
      --form "file=@${AUDIO}" \
      --form "response_format=json" \
      --form "stream=true" \
      || true
  )"
  printf '%s' "$status" > "$TMPDIR/sse.status"
  [[ "$status" =~ ^2[0-9][0-9]$ ]] && grep -Eq 'transcript\.text\.(delta|done)' "$body"
}

probe_realtime() {
  local body="$TMPDIR/realtime.txt"
  local input="$TMPDIR/realtime-input.jsonl"

  if ! command -v websocat >/dev/null 2>&1; then
    printf '%s' "missing-websocat" > "$TMPDIR/realtime.status"
    return 1
  fi

  cat > "$input" <<JSONL
{"type":"transcription_session.update","session":{"input_audio_format":"pcm16","input_audio_transcription":{"model":"${REALTIME_MODEL}"},"turn_detection":{"type":"server_vad"}}}
JSONL

  # `websocat -1` exits after stdin EOF. A successful connection usually emits a
  # session created/updated event before close. Some providers may require a
  # full audio append/commit probe; those should be handled by task 4.8.
  if websocat -1 \
      -H="Authorization: Bearer ${NYVOX_API_KEY}" \
      -H="OpenAI-Beta: realtime=v1" \
      "$REALTIME_URL" < "$input" > "$body" 2>&1; then
    printf '%s' "websocket-ok" > "$TMPDIR/realtime.status"
  else
    printf '%s' "websocket-failed" > "$TMPDIR/realtime.status"
  fi

  grep -Eq 'session\.(created|updated)|transcription_session\.(created|updated)' "$body"
}

batch_ok=false
sse_ok=false
realtime_ok=false
warnings=()

if probe_batch; then
  batch_ok=true
else
  warnings+=("batch_probe_failed_http_$(cat "$TMPDIR/batch.status")")
fi

if [[ "$batch_ok" == true ]]; then
  if probe_sse; then
    sse_ok=true
  else
    warnings+=("sse_probe_failed_or_incompatible_http_$(cat "$TMPDIR/sse.status" 2>/dev/null || echo unknown)")
  fi
fi

if [[ "${NYVOX_REALTIME_PROBE:-0}" == "1" ]]; then
  if probe_realtime; then
    realtime_ok=true
  else
    warnings+=("realtime_probe_failed_or_skipped_$(cat "$TMPDIR/realtime.status" 2>/dev/null || echo unknown)")
  fi
else
  warnings+=("realtime_probe_skipped")
fi

classification="incompatible"
if [[ "$batch_ok" == true && "$realtime_ok" == true ]]; then
  classification="realtime"
elif [[ "$batch_ok" == true && "$sse_ok" == true ]]; then
  classification="batch+sse"
elif [[ "$batch_ok" == true ]]; then
  classification="batch-only"
fi

host="$(host_for_json)"
warning_json="$(printf '%s\n' "${warnings[@]}" | python3 -c 'import json,sys; print(json.dumps([l.strip() for l in sys.stdin if l.strip()]))')"

cat <<JSON
{
  "tool": "nyvox-capability-smoke-test",
  "checked_at": "$(date -u +%Y-%m-%dT%H:%M:%SZ)",
  "endpoint_host": $(json_string "$host"),
  "model": $(json_string "$MODEL"),
  "classification": $(json_string "$classification"),
  "batch": {
    "ok": $batch_ok,
    "http_status": $(json_string "$(cat "$TMPDIR/batch.status" 2>/dev/null || echo unknown)")
  },
  "sse": {
    "ok": $sse_ok,
    "http_status": $(json_string "$(cat "$TMPDIR/sse.status" 2>/dev/null || echo skipped)"),
    "expected_events": ["transcript.text.delta", "transcript.text.done"]
  },
  "realtime": {
    "ok": $realtime_ok,
    "status": $(json_string "$(cat "$TMPDIR/realtime.status" 2>/dev/null || echo skipped)"),
    "url": $(json_string "$REALTIME_URL"),
    "expected_events": [
      "conversation.item.input_audio_transcription.delta",
      "conversation.item.input_audio_transcription.completed"
    ]
  },
  "accepted_upload": {
    "mvp_safe": ["wav-pcm16"],
    "future_probe": ["webm-opus", "m4a-aac", "mp3", "provider-specific"]
  },
  "warnings": $warning_json
}
JSON
