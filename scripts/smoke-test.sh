#!/usr/bin/env bash
# Tapeo end-to-end smoke test.
#
# Verifies a running deployment: public pages, order creation, admin login,
# orders management, cost reports and CSV export.
#
# Usage:
#   ./scripts/smoke-test.sh
#
# Environment overrides:
#   BASE_URL        Base URL of the deployment (default: http://localhost:3000)
#   ADMIN_USERNAME  Admin user to log in with (default: admin)
#   ADMIN_PASSWORD  Admin password to log in with (default: tapeo-admin-2024)

set -euo pipefail

BASE_URL="${BASE_URL:-http://localhost:3000}"
ADMIN_USERNAME="${ADMIN_USERNAME:-admin}"
ADMIN_PASSWORD="${ADMIN_PASSWORD:-tapeo-admin-2024}"

PASS=0
FAIL=0
COOKIE_JAR="$(mktemp)"
trap 'rm -f "$COOKIE_JAR"' EXIT

pass() { PASS=$((PASS + 1)); printf '  \033[32mPASS\033[0m %s\n' "$1"; }
fail() { FAIL=$((FAIL + 1)); printf '  \033[31mFAIL\033[0m %s\n' "$1"; }

# check <description> <expected-substring> <curl-args...>
check() {
    local desc="$1" expected="$2"; shift 2
    local body status
    body="$(curl -sS -w '\n%{http_code}' "$@" 2>/dev/null)" || { fail "$desc (connection error)"; return; }
    status="${body##*$'\n'}"
    body="${body%$'\n'*}"
    if printf '%s' "$body" | grep -q "$expected"; then
        pass "$desc"
    else
        fail "$desc (expected '$expected', got HTTP $status)"
    fi
}

# check_status <description> <expected-status> <curl-args...>
check_status() {
    local desc="$1" expected="$2"; shift 2
    local status
    status="$(curl -sS -o /dev/null -w '%{http_code}' "$@" 2>/dev/null)" || status="000"
    if [[ "$status" == "$expected" ]]; then
        pass "$desc"
    else
        fail "$desc (expected HTTP $expected, got $status)"
    fi
}

echo "Tapeo smoke test against ${BASE_URL}"
echo

# ---- public area ---------------------------------------------------------
check "health endpoint" '"status":"ok"' "${BASE_URL}/health"
check "home page" 'Tapeo' "${BASE_URL}/"
check "menu page" '/static/js/menu.js' "${BASE_URL}/menu"
check "menu API lists products" '"products"' "${BASE_URL}/api/menu"

PRODUCT_ID="$(curl -sS "${BASE_URL}/api/menu" | jq -r '.categories[0].products[0].id')"
if [[ -z "$PRODUCT_ID" || "$PRODUCT_ID" == "null" ]]; then
    fail "menu API exposes product ids"
else
    pass "menu API exposes product ids"
fi

PICKUP_TIME="$(date -d '+2 hours' +%Y-%m-%dT%H:%M 2>/dev/null || date -v+2H +%Y-%m-%dT%H:%M)"
ORDER_BODY="{\"customer_name\":\"Smoke Tester\",\"customer_phone\":\"600123456\",\"pickup_time\":\"${PICKUP_TIME}\",\"notes\":\"smoke test\",\"items\":[{\"product_id\":${PRODUCT_ID},\"quantity\":2}]}"
ORDER_RESPONSE="$(curl -sS -X POST -H 'Content-Type: application/json' -d "$ORDER_BODY" "${BASE_URL}/api/orders")"
ORDER_NUMBER="$(printf '%s' "$ORDER_RESPONSE" | jq -r '.order_number // empty')"
if [[ "$ORDER_NUMBER" =~ ^T-[A-Z0-9]{6}$ ]]; then
    pass "order created (${ORDER_NUMBER})"
else
    fail "order creation returned: $ORDER_RESPONSE"
fi

if [[ -n "${ORDER_NUMBER:-}" ]]; then
    check "confirmation page shows order number" "$ORDER_NUMBER" "${BASE_URL}/order/${ORDER_NUMBER}"
    check "confirmation page shows customer name" 'Smoke Tester' "${BASE_URL}/order/${ORDER_NUMBER}"
fi

check_status "invalid order rejected with 422" 422 \
    -X POST -H 'Content-Type: application/json' -d '{"customer_name":"","customer_phone":"1","items":[]}' \
    "${BASE_URL}/api/orders"
check_status "unknown page returns 404" 404 "${BASE_URL}/no-such-page"

# ---- private area ------------------------------------------------------------
check_status "anonymous admin page redirects to login" 303 "${BASE_URL}/admin/orders"

LOGIN_RESPONSE="$(curl -sS -c "$COOKIE_JAR" -o /dev/null -w '%{http_code} %{redirect_url}' \
    -X POST -d "username=${ADMIN_USERNAME}&password=${ADMIN_PASSWORD}" "${BASE_URL}/admin/login")"
LOGIN_STATUS="${LOGIN_RESPONSE%% *}"
LOGIN_REDIRECT="${LOGIN_RESPONSE##* }"
if [[ "$LOGIN_STATUS" == "303" && "$LOGIN_REDIRECT" == *"/admin"* ]]; then
    pass "admin login redirects to the private area"
else
    fail "admin login failed: $LOGIN_RESPONSE"
fi

check "dashboard renders" 'dashboard' "${BASE_URL}/admin/dashboard" -b "$COOKIE_JAR"
check "orders page shows the new order" "${ORDER_NUMBER:-T-XXXXXX}" "${BASE_URL}/admin/orders" -b "$COOKIE_JAR"

REPORT_TODAY="$(date +%Y-%m-%d)"
check "cost report JSON has totals" '"totals"' "${BASE_URL}/api/reports/cost?from=${REPORT_TODAY}&to=${REPORT_TODAY}" -b "$COOKIE_JAR"
CSV_RESPONSE="$(curl -sS -D - "${BASE_URL}/api/reports/cost/csv?from=${REPORT_TODAY}&to=${REPORT_TODAY}" -b "$COOKIE_JAR")"
if printf '%s' "$CSV_RESPONSE" | grep -qi 'text/csv'; then
    pass "CSV export served with text/csv content type"
else
    fail "CSV export content type unexpected"
fi
check_status "cost report JSON requires authentication" 401 "${BASE_URL}/api/reports/cost?from=2020-01-01&to=2020-01-02"

# ---- summary ------------------------------------------------------------------
echo
echo "Smoke test finished: ${PASS} passed, ${FAIL} failed."
[[ "$FAIL" -eq 0 ]] || exit 1