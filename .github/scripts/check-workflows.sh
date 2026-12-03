#!/bin/sh
set -eu

root=${1:?usage: check-workflows.sh <github-dir>}

violation=0
found=0

check_file() {
  if ! awk -v path="$1" '
    function indent(line) {
      match(line, /^ */)
      return RLENGTH
    }
    function is_blank(line) {
      return line ~ /^[ \t]*$/
    }
    function job_flush() {
      if (in_job == 1 && has_runson == 1 && timeout == "") {
        printf "%s:%d: job %s has no timeout-minutes\n", path, job_line, job_name
        bad = 1
      }
      if (in_job == 1 && timeout != "" && (timeout + 0) > 60) {
        printf "%s:%d: job %s timeout-minutes %s exceeds 60\n", path, job_line, job_name, timeout
        bad = 1
      }
      in_job = 0
      has_runson = 0
      timeout = ""
    }
    BEGIN {
      in_jobs = 0
      in_job = 0
      in_run = 0
      bad = 0
    }
    {
      line = $0
      if (in_run == 1) {
        if (is_blank(line)) {
          next
        }
        if (indent(line) > run_indent) {
          if (index(line, "${{") > 0) {
            printf "%s:%d: run block contains an expression\n", path, NR
            bad = 1
          }
          next
        }
        in_run = 0
      }
      if (line ~ /^[ ]*uses:/) {
        target = line
        sub(/^[ ]*uses:[ ]*/, "", target)
        sub(/[ ]+#.*$/, "", target)
        if (target !~ /^\.\//) {
          at = index(target, "@")
          ref = (at > 0) ? substr(target, at + 1) : ""
          if (ref !~ /^[0-9a-f]+$/ || length(ref) != 40) {
            printf "%s:%d: action is not pinned to a full commit SHA: %s\n", path, NR, target
            bad = 1
          }
        }
      }
      if (line ~ /^[ ]*run:/) {
        run_indent = indent(line)
        rest = line
        sub(/^[ ]*run:[ ]*/, "", rest)
        if (substr(rest, 1, 1) == "|" || substr(rest, 1, 1) == ">") {
          in_run = 1
        } else if (index(rest, "${{") > 0) {
          printf "%s:%d: run block contains an expression\n", path, NR
          bad = 1
        }
      }
      if (line ~ /^jobs:[ ]*$/) {
        job_flush()
        in_jobs = 1
        next
      }
      if (in_jobs == 1 && line ~ /^  [A-Za-z0-9._-]+:[ ]*$/) {
        job_flush()
        job_name = line
        sub(/^  /, "", job_name)
        sub(/:[ ]*$/, "", job_name)
        in_job = 1
        job_line = NR
      } else if (in_jobs == 1 && !is_blank(line) && indent(line) == 0) {
        job_flush()
        in_jobs = 0
      }
      if (in_job == 1) {
        if (line ~ /^    runs-on:/) {
          has_runson = 1
        }
        if (line ~ /^    timeout-minutes:/) {
          timeout = line
          sub(/^    timeout-minutes:[ ]*/, "", timeout)
        }
      }
    }
    END {
      job_flush()
      if (bad == 1) {
        exit 1
      }
    }
  ' "$1"; then
    violation=1
  fi
}

for workflow in "$root"/workflows/*.yml "$root"/workflows/*.yaml; do
  [ -f "$workflow" ] || continue
  found=1

  if grep -n 'apt-get' "$workflow" 1>&2; then
    printf '%s: apt-get is only allowed in a composite action\n' "$workflow" 1>&2
    violation=1
  fi

  check_file "$workflow"
done

for action in "$root"/actions/*/action.yml "$root"/actions/*/*/action.yml; do
  [ -f "$action" ] || continue
  check_file "$action"
done

if [ "$found" = 0 ]; then
  printf 'check-workflows: no workflow files under %s\n' "$root" 1>&2
  exit 1
fi

if [ "$violation" != 0 ]; then
  exit 1
fi
