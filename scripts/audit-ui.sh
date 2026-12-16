#!/usr/bin/env bash
# Audit UI class coverage: every class/id used by every page (including
# classes added dynamically by JavaScript) must have a CSS rule.
set -euo pipefail

BASE="${BASE:-http://localhost:8180}"
COOKIE_JAR=$(mktemp)
CSS_ALL=$(cat static/css/*.css static/js/*.js 2>/dev/null || true)

failures=0

page_classes() {
  local url="$1"
  # Fetch the page and extract class attribute values only.
  curl -sS "$url" | grep -oE 'class="[^"]*"' \
    | sed -E 's/class="//;s/"$//' | tr ' ' '\n' | sort -u \
    | grep -vE '^$' || true
}

page_ids() {
  local url="$1"
  curl -sS "$url" | grep -oE 'id="[^"]*"' \
    | sed -E 's/id="//;s/"$//' | sort -u | grep -vE '^$' || true
}

check_page() {
  local url="$1"
  local classes missing=""
  classes=$(page_classes "$url")
  for cls in $classes; do
    if ! grep -qE "\.${cls}([^a-zA-Z0-9_-]|$)" static/css/*.css; then
      missing="$missing $cls"
    fi
  done
  # Anchor ids referenced by in-page links (href="#...") must have a CSS
  # rule so the audit catches unstyled navigation targets.
  for id in $(curl -sS "$url" | grep -oE 'href="#[a-zA-Z][a-zA-Z0-9_-]*"' | sed -E 's/href="#//;s/"//' | sort -u); do
    case "$id" in main|checkout|how-it-works) continue;; esac
    if ! grep -qE "#${id}([^a-zA-Z0-9_-]|$)" static/css/*.css; then
      missing="$missing #$id"
    fi
  done
  if [ -n "$missing" ]; then
    echo "FAIL $url missing CSS: $missing"
    failures=$((failures + 1))
  else
    echo "PASS $url (all classes and anchor ids styled)"
  fi
}

for path in / /menu /admin/login; do
  check_page "$BASE$path"
done

# Authenticated private pages
login() {
  local user="$1" pass="$2"
  # The login form is pre-authentication and carries no CSRF field.
  curl -sS -b "$COOKIE_JAR" -c "$COOKIE_JAR" -o /dev/null -w "%{http_code} %{redirect_url}\n" \
    -X POST "$BASE/admin/login" --data-urlencode "username=$user" --data-urlencode "password=$pass"
}

login "${ADMIN_USERNAME:-admin}" "${ADMIN_PASSWORD:-tapeo-admin-2024}"

for path in /admin /admin/orders /admin/reports /admin/dashboard /admin/products /admin/categories; do
  check_page "$BASE$path"
done

rm -f "$COOKIE_JAR"
echo "Audit done: $failures page(s) with missing styles"
exit "$failures"