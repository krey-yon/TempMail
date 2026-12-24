#!/bin/bash
set -u

/app/smtp &
smtp_pid=$!
/app/http &
http_pid=$!

set +e
wait -n "$smtp_pid" "$http_pid"
status=$?
kill "$smtp_pid" "$http_pid" 2>/dev/null
wait "$smtp_pid" 2>/dev/null
wait "$http_pid" 2>/dev/null
exit "$status"
