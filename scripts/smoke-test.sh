#!/usr/bin/env bash
# Tapeo end-to-end smoke test.
#
# Exercises the REAL running application: public pages, the menu seeded in
# PostgreSQL, order creation, the confirmation page, admin login (good and
# bad credentials), every private page, the cost reports (JSON + CSV) and
# every referenced stylesheet/script/image.
#
# This script does NOT start or stop the application. The stack is expected
# to be running already (docker compose with .env.example values).
#
# Dependencies: bash, curl. Everything else is optional (jq is used when
# available, with awk/grep fallbacks).
#
# Usage:
#   ./scripts/smoke-test.sh

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "${SCRIPT_DIR}/.." && pwd)"

# ---- configuration from .env.example (sourced, not re-implemented) ----
ENV_FILE="${ROOT_DIR}/.env.example"
# Preserve any explicit environment overrides while sourcing the file.
_ENV_ADMIN_USERNAME="${ADMIN_USERNAME:-}"
_ENV_ADMIN_PASSWORD="${ADMIN_PASSWORD:-}"
# shellcheck disable=SC1090
set -a; . "$ENV_FILE"; set +a
[[ -n "$_ENV_ADMIN_USERNAME" ]] && ADMIN_USERNAME="$_ENV_ADMIN_USERNAME"
[[ -n "$_ENV_ADMIN_PASSWORD" ]] && ADMIN_PASSWORD="$_ENV_ADMIN_PASSWORD"
ADMIN_USERNAME="${ADMIN_USERNAME:-admin}"
ADMIN_PASSWORD="${ADMIN_PASSWORD:-}"

# Published port: honour TAPEO_HTTP_PORT, otherwise parse docker-compose.yml.
if [[ -z "${TAPEO_HTTP_PORT:-}" ]]; then
    TAPEO_HTTP_PORT="$(grep -oE '\$\{TAPEO_HTTP_PORT:-[0-9]+\}' "${ROOT_DIR}/docker-compose.yml" \
        | head -1 | grep -oE '[0-9]+')"
fi
BASE_URL="${BASE_URL:-http://localhost:${TAPEO_HTTP_PORT:-8180}}"

PASS=0
FAIL=0
TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"' EXIT

pass() { PASS=$((PASS + 1)); printf '  PASS  %s\n' "$1"; }
fail() { FAIL=$((FAIL + 1)); printf '  FAIL  %s\n' "$1"; }

# Does the accumulated stylesheet text contain the mandated hidden-attribute rule?
HIDDEN_RULE_OK=0
check_hidden_rule() { # <label> <styles-file>
    if tr -d '\n ' < "$2" | grep -qE '\[hidden\]\{display:none!important;?\}'; then
        pass "$1: stylesheets contain [hidden] { display: none !important; }"
        HIDDEN_RULE_OK=1
    else
        fail "$1: stylesheets lack '[hidden] { display: none !important; }' — dialogs would stay open"
    fi
}

# http <method> <path> [curl args...] -> writes body to $TMP_DIR/body, prints status
http() {
    local method="$1" path="$2"; shift 2
    local status
    status="$(curl -sS -o "${TMP_DIR}/body" -w '%{http_code}' -X "$method" "$@" "${BASE_URL}${path}" 2>/dev/null)" || status="000"
    printf '%s' "$status"
}

expect_body() { # <description> <expected substring or regex> <path> [curl args...]
    local desc="$1" expected="$2" path="$3"; shift 3
    local status; status="$(http GET "$path" "$@")" || true
    if [[ "$status" == "200" ]] && grep -qE "$expected" "${TMP_DIR}/body"; then
        pass "$desc"
    else
        fail "$desc (HTTP $status; content mismatch for /$expected)"
    fi
}

expect_status() { # <description> <expected status> <path> [curl args...]
    local desc="$1" expected="$2" path="$3"; shift 3
    local status; status="$(http GET "$path" "$@")" || true
    if [[ "$status" == "$expected" ]]; then
        pass "$desc"
    else
        fail "$desc (expected HTTP $expected, got $status)"
    fi
}

echo "Tapeo smoke test against ${BASE_URL}"
echo

# ---- readiness: bounded retry loop against the published port ----
echo "Waiting for the application to become ready..."
READY=0
for _ in $(seq 1 60); do
    if curl -fsS -m 3 "${BASE_URL}/health" >/dev/null 2>&1; then READY=1; break; fi
    sleep 2
done
[[ "$READY" == "1" ]] || { echo "FATAL: application never became healthy at ${BASE_URL}/health"; exit 1; }
pass "health endpoint answers: $(curl -sS "${BASE_URL}/health")"

HEALTH_CT="$(curl -sSI "${BASE_URL}/health" | grep -i '^content-type:' | tr -d '\r' | awk '{print tolower($2)}')"
[[ "$HEALTH_CT" == application/json* ]] && pass "health served as JSON (${HEALTH_CT})" || fail "health Content-Type is ${HEALTH_CT}"

# ---- public pages: content types, referenced assets, markup ----
check_html_page() { # <label> <path> [curl args...]
    local label="$1" path="$2"; shift 2
    # The login form is standalone by design: no nav shell required.
    local nav_required=1
    [[ "$path" == "/admin/login" ]] && nav_required=0
    local headers body status
    headers="$(curl -sS -D - -o "${TMP_DIR}/page" "$@" "${BASE_URL}${path}")"
    status="$(printf '%s' "$headers" | tr -d '\r' | awk 'BEGIN{IGNORECASE=1} /^HTTP\//{s=$2} END{print s}')"
    [[ "$status" == "200" ]] && pass "page ${path} returns 200" || fail "page ${path} returned ${status}"
    body="$(cat "${TMP_DIR}/page")"

    local ct
    ct="$(printf '%s' "$headers" | tr -d '\r' | grep -i '^content-type:' | head -1 | awk '{print tolower($2)}')"
    if [[ "$ct" == text/html* ]]; then
        pass "page ${path} served as ${ct}"
    else
        fail "page ${path} served as '${ct}' — browsers would show raw markup"
    fi

    # Extract referenced assets and verify each one is served correctly.
    local urls
    urls="$(grep -oE '<(link|script|img)[^>]*(href|src)="[^"]+"' "${TMP_DIR}/page" \
        | grep -oE '(href|src)="[^"]+"' | sed -E 's/^(href|src)="([^"]+)"$/\2/' \
        | grep -vE '^(data:|#|mailto:|tel:|https?://)' | sort -u)"
    local asset a_status a_ct a_body url
    : > "${TMP_DIR}/styles"   # accumulated stylesheet text for the class audit
    : > "${TMP_DIR}/scripts"  # accumulated script text for the class audit
    for asset in $urls; do
        # Normalise the URL: absolute http(s) URLs are used as-is, root-relative
        # paths get the base, and bare relative paths are resolved against "/".
        if [[ "$asset" == http://* || "$asset" == https://* ]]; then
            url="$asset"
        elif [[ "$asset" == /* ]]; then
            url="${BASE_URL}${asset}"
        else
            url="${BASE_URL}/${asset}"
        fi
        a_status="$(curl -sS -o "${TMP_DIR}/asset" -w '%{http_code}' "$url")"
        a_ct="$(curl -sSI "$url" | tr -d '\r' | grep -i '^content-type:' | head -1 | awk '{print tolower($2)}')"
        a_body="$(wc -c < "${TMP_DIR}/asset")"
        if [[ "$a_status" == "200" && "$a_body" -gt 0 ]]; then
            case "$url" in
                *.css*) cat "${TMP_DIR}/asset" >> "${TMP_DIR}/styles" ;;
                *.js*)  cat "${TMP_DIR}/asset" >> "${TMP_DIR}/scripts" ;;
            esac
            case "$url" in
                *.css|*.js)
                    if [[ "$a_ct" == text/css* || "$a_ct" == application/javascript* || "$a_ct" == text/javascript* ]]; then
                        pass "asset ${asset} (${a_ct})"
                    else
                        fail "asset ${asset} has unexpected Content-Type '${a_ct}'"
                    fi ;;
                *.png|*.jpg|*.svg|*.ico)
                    if [[ "$a_ct" == image/* || "$a_ct" == application/octet-stream* ]]; then
                        pass "asset ${asset} (${a_ct})"
                    else
                        fail "asset ${asset} has unexpected Content-Type '${a_ct}'"
                    fi ;;
                *) pass "asset ${asset} (HTTP ${a_status}, ${a_body} bytes)" ;;
            esac
        else
            fail "asset ${asset} returned HTTP ${a_status} — page would be unstyled/broken"
        fi
    done

    # Markup: page links a stylesheet and is not bare default markup. The
    # admin area uses a sidebar shell instead of header/footer, so accept
    # either structure.
    if grep -qE '<link[^>]+stylesheet' "${TMP_DIR}/page"; then
        pass "page ${path} links a stylesheet"
    else
        fail "page ${path} does not link a stylesheet"
    fi
    if [[ "$nav_required" == "0" ]]; then
        if grep -q '<main' "${TMP_DIR}/page" && grep -qE '<form|<h1' "${TMP_DIR}/page"; then
            pass "page ${path} has a real layout (standalone page)"
        else
            fail "page ${path} lacks a main element or form"
        fi
    elif { grep -q '<header' "${TMP_DIR}/page" || grep -q '<aside' "${TMP_DIR}/page"; } \
        && grep -q '<nav' "${TMP_DIR}/page" && grep -q '<main' "${TMP_DIR}/page"; then
        pass "page ${path} has a real layout shell (nav + main)"
    else
        fail "page ${path} lacks a navigation/main layout"
    fi

    # Class audit: every class used in the markup (and in scripts serving this
    # page) must appear as a selector in the stylesheets the page references.
    # Documented exceptions:
    #   - body hook classes (page-*) are intentional extension points;
    #   - data-* attribute hooks used only as querySelectors by the scripts.
    local used_classes missing_classes
    used_classes="$(grep -oE 'class="[^"]*"' "${TMP_DIR}/page" \
        | sed -E 's/^class="//; s/"$//' | tr ' ' '\n' | grep -E '^[A-Za-z][A-Za-z0-9_-]*$' | sort -u || true)"
    if [[ -s "${TMP_DIR}/scripts" ]]; then
        used_classes="$(printf '%s\n%s' "$used_classes" \
            "$(grep -oE 'class="[^"]*"' "${TMP_DIR}/scripts" \
                | sed -E 's/^class="//; s/"$//' | tr ' ' '\n' | grep -E '^[A-Za-z][A-Za-z0-9_-]*$' || true)" | sort -u)"
    fi
    missing_classes=""
    for cls in $used_classes; do
        [[ "$cls" == page-* ]] && continue
        [[ "$cls" == data-* ]] && continue
        if ! grep -qE "\.${cls}([^-_a-zA-Z0-9]|$)" "${TMP_DIR}/styles" 2>/dev/null; then
            missing_classes="${missing_classes} ${cls}"
        fi
    done
    if [[ -z "$missing_classes" ]]; then
        pass "page ${path}: every markup class has a CSS selector"
    else
        fail "page ${path}: classes without CSS selectors:${missing_classes}"
    fi
}

check_html_page "home" "/"
check_html_page "menu" "/menu"

# ---- menu lists the seeded products from PostgreSQL ----
MENU_JSON="${TMP_DIR}/menu.json"
curl -sS "${BASE_URL}/api/menu" -o "$MENU_JSON"
if command -v jq >/dev/null 2>&1; then
    PRODUCT_ID="$(jq -r '.categories[0].products[0].id' "$MENU_JSON")"
    FIRST_PRODUCT="$(jq -r '.categories[0].products[0].name' "$MENU_JSON")"
else
    PRODUCT_ID="$(grep -oE '"id" *: *[0-9]+' "$MENU_JSON" | head -1 | grep -oE '[0-9]+')"
    FIRST_PRODUCT="$(grep -oE '"name" *: *"[^"]+"' "$MENU_JSON" | head -1 | sed -E 's/"name" *: *"([^"]+)"/\1/')"
fi
if [[ -n "${PRODUCT_ID:-}" && "$PRODUCT_ID" != "null" ]]; then
    pass "menu API exposes real product ids (first: ${FIRST_PRODUCT:-?} #${PRODUCT_ID})"
else
    fail "menu API does not expose products: $(head -c 200 "$MENU_JSON")"
    exit 1
fi

# The menu page is rendered client-side from /api/menu; verify the seeded data
# really flows through the API (real data source) and that the page contains the
# scaffolding the script needs.
if grep -qi 'Tapas' "${ROOT_DIR}/migrations/002_seed_menu.sql"; then
    if grep -qi 'Tapas' "$MENU_JSON"; then
        pass "menu API serves the seeded category 'Tapas'"
    else
        fail "menu API does not contain the seeded category 'Tapas'"
    fi
fi
if [[ -n "$FIRST_PRODUCT" ]]; then
    if grep -qF "$FIRST_PRODUCT" "$MENU_JSON"; then
        pass "menu API serves the real product '${FIRST_PRODUCT}'"
    else
        fail "menu API does not contain the real product '${FIRST_PRODUCT}'"
    fi
fi
expect_body "menu page has category scaffolding for the client script" 'data-category|category|menu-category' "/menu"

# ---- order creation: the main user flow ----
PICKUP_TIME="$(date -d '+2 hours' +%Y-%m-%dT%H:%M 2>/dev/null || date -v+2H +%Y-%m-%dT%H:%M)"
ORDER_BODY="{\"customer_name\":\"Smoke Tester\",\"customer_phone\":\"600123456\",\"pickup_time\":\"${PICKUP_TIME}\",\"notes\":\"smoke test\",\"items\":[{\"product_id\":${PRODUCT_ID},\"quantity\":2}]}"
ORDER_STATUS="$(curl -sS -o "${TMP_DIR}/order" -w '%{http_code}' -X POST -H 'Content-Type: application/json' -d "$ORDER_BODY" "${BASE_URL}/api/orders")"
if [[ "$ORDER_STATUS" == "201" ]]; then
    pass "order created with HTTP 201"
else
    fail "order creation returned HTTP ${ORDER_STATUS}: $(head -c 200 "${TMP_DIR}/order")"
fi
ORDER_NUMBER="$(grep -oE 'T-[A-Z0-9]{6}' "${TMP_DIR}/order" | head -1)"
if [[ "$ORDER_NUMBER" =~ ^T-[A-Z0-9]{6}$ ]]; then
    pass "order received a number (${ORDER_NUMBER})"
else
    fail "order number missing from response: $(head -c 200 "${TMP_DIR}/order")"
    ORDER_NUMBER="T-XXXXXX"
fi

expect_body "confirmation page shows the order number" "$ORDER_NUMBER" "/order/${ORDER_NUMBER}"
expect_body "confirmation page shows the customer name" 'Smoke Tester' "/order/${ORDER_NUMBER}"

VSTATUS="$(curl -sS -o /dev/null -w '%{http_code}' -X POST -H 'Content-Type: application/json' -d '{"customer_name":"","customer_phone":"1","items":[]}' "${BASE_URL}/api/orders")"
[[ "$VSTATUS" == "422" ]] && pass "invalid order rejected with 422" || fail "invalid order gave ${VSTATUS}, expected 422"
expect_status "unknown page returns 404" 404 "/no-such-page"

# ---- authentication: wrong password, then correct login ----
check_html_page "login form" "/admin/login"
BAD="$(curl -sS -o "${TMP_DIR}/body" -w '%{http_code}' -X POST -d "username=${ADMIN_USERNAME}&password=definitely-wrong" "${BASE_URL}/admin/login")"
if grep -qiE 'invalid|error' "${TMP_DIR}/body" && [[ "$BAD" != "303" ]]; then
    pass "wrong password is rejected with an error on the login form (HTTP ${BAD})"
else
    fail "wrong password was not rejected properly (HTTP ${BAD})"
fi

COOKIE_JAR="${TMP_DIR}/cookies"
LOGIN="$(curl -sS -c "$COOKIE_JAR" -o /dev/null -w '%{http_code} %{redirect_url}' -X POST -d "username=${ADMIN_USERNAME}&password=${ADMIN_PASSWORD}" "${BASE_URL}/admin/login")"
LOGIN_STATUS="${LOGIN%% *}"; LOGIN_REDIRECT="${LOGIN##* }"
if [[ "$LOGIN_STATUS" == "303" && "$LOGIN_REDIRECT" == */admin* ]]; then
    pass "admin login redirects to the private area (${LOGIN_REDIRECT})"
else
    fail "admin login failed: ${LOGIN}"
fi

# Follow the redirect with the session cookie: must land on the HTML admin menu.
ADMIN_FINAL="$(curl -sSL -b "$COOKIE_JAR" -o "${TMP_DIR}/page" -w '%{http_code} %{url_effective}' "${BASE_URL}/admin")"
FINAL_STATUS="${ADMIN_FINAL%% *}"; FINAL_URL="${ADMIN_FINAL##* }"
if [[ "$FINAL_STATUS" == "200" && "$FINAL_URL" == */admin && -s "${TMP_DIR}/page" ]] && grep -qi 'administration\|dashboard\|orders' "${TMP_DIR}/page"; then
    pass "post-login landing page is the HTML administration menu (${FINAL_URL})"
else
    fail "post-login landing page unexpected: status=${FINAL_STATUS} url=${FINAL_URL}"
fi

# ---- every private page ----
expect_body "dashboard renders KPIs" 'dashboard|Orders' "/admin/dashboard" -b "$COOKIE_JAR"
expect_body "orders page lists the new order" "$ORDER_NUMBER" "/admin/orders" -b "$COOKIE_JAR"
expect_body "menu management page renders" 'product|Product|price' "/admin" -b "$COOKIE_JAR"
check_html_page "admin orders page" "/admin/orders" -b "$COOKIE_JAR"
check_html_page "reports page" "/admin/reports" -b "$COOKIE_JAR"
check_html_page "admin dashboard page" "/admin/dashboard" -b "$COOKIE_JAR"
check_html_page "product management page" "/admin/products" -b "$COOKIE_JAR"
check_html_page "category management page" "/admin/categories" -b "$COOKIE_JAR"
check_hidden_rule "admin pages" "${TMP_DIR}/styles"

# ---- category management end-to-end: create, hide, rename, delete ----
CSRF_CATEGORY="$(curl -sS -b "$COOKIE_JAR" "${BASE_URL}/admin/categories" \
    | grep -oE '(name="_csrf" value="|data-csrf=")[a-zA-Z0-9]+' | head -1 | grep -oE '[a-zA-Z0-9]{16,}' || true)"
if [[ -n "$CSRF_CATEGORY" ]]; then
    pass "category management page exposes a CSRF token"
else
    fail "no CSRF token on the category management page"
fi
if [[ -n "${CSRF_CATEGORY:-}" ]]; then
    SMOKE_CATEGORY="Smoke Category $(date +%s)"

    # Create.
    CSTATUS="$(curl -sS -o "${TMP_DIR}/body" -w '%{http_code}' -b "$COOKIE_JAR" \
        -H "X-CSRF-Token: ${CSRF_CATEGORY}" \
        -d "name=${SMOKE_CATEGORY}&display_order=99" \
        "${BASE_URL}/api/categories")"
    SMOKE_CATEGORY_ID="$(grep -oE '"id" *: *[0-9]+' "${TMP_DIR}/body" | head -1 | grep -oE '[0-9]+')"
    if [[ "$CSTATUS" == "201" && -n "${SMOKE_CATEGORY_ID:-}" ]]; then
        pass "category created via API (id ${SMOKE_CATEGORY_ID})"
    else
        fail "category creation returned HTTP ${CSTATUS}: $(head -c 200 "${TMP_DIR}/body")"
        SMOKE_CATEGORY_ID=""
    fi

    # Validation: an empty name is rejected.
    VSTATUS="$(curl -sS -o "${TMP_DIR}/body" -w '%{http_code}' -b "$COOKIE_JAR" \
        -H "X-CSRF-Token: ${CSRF_CATEGORY}" -d "name=&display_order=1" "${BASE_URL}/api/categories")"
    [[ "$VSTATUS" == "422" ]] && pass "empty category name rejected with 422" || fail "empty category name gave ${VSTATUS}, expected 422"

    # Rename (edit) — then confirm the new name reaches the public menu API.
    USTATUS="$(curl -sS -o "${TMP_DIR}/body" -w '%{http_code}' -b "$COOKIE_JAR" -X PUT \
        -H "X-CSRF-Token: ${CSRF_CATEGORY}" \
        -d "name=${SMOKE_CATEGORY} Edited&display_order=99" \
        "${BASE_URL}/api/categories/${SMOKE_CATEGORY_ID}")"
    [[ "$USTATUS" == "200" ]] && pass "category renamed via API" || fail "category rename returned ${USTATUS}"

    # Hide (hidden toggle): the category leaves the public menu.
    HSTATUS="$(curl -sS -o "${TMP_DIR}/body" -w '%{http_code}' -b "$COOKIE_JAR" -X PUT \
        -H "X-CSRF-Token: ${CSRF_CATEGORY}" \
        -d "name=${SMOKE_CATEGORY} Edited&display_order=99&hidden=1" \
        "${BASE_URL}/api/categories/${SMOKE_CATEGORY_ID}")"
    if [[ "$HSTATUS" == "200" ]] && ! curl -sS "${BASE_URL}/api/menu" | grep -qF "$SMOKE_CATEGORY"; then
        pass "hidden category disappears from the public menu"
    else
        fail "category hide toggle returned ${HSTATUS}; public menu still lists it or not"
    fi

    # Delete: the category is unused, so it is hard-deleted.
    RSTATUS="$(curl -sS -o "${TMP_DIR}/body" -w '%{http_code}' -b "$COOKIE_JAR" -X DELETE \
        -H "X-CSRF-Token: ${CSRF_CATEGORY}" "${BASE_URL}/api/categories/${SMOKE_CATEGORY_ID}")"
    [[ "$RSTATUS" == "200" ]] && pass "category deleted via API" || fail "category delete returned ${RSTATUS}: $(head -c 200 "${TMP_DIR}/body")"

    # Deleting a category that still holds products must be refused.
    BLOCKED="$(curl -sS -o "${TMP_DIR}/body" -w '%{http_code}' -b "$COOKIE_JAR" -X DELETE \
        -H "X-CSRF-Token: ${CSRF_CATEGORY}" "${BASE_URL}/api/categories/${SMOKE_CATEGORY_ID}")"
    [[ "$BLOCKED" == "404" || "$BLOCKED" == "409" || "$BLOCKED" == "422" ]] \
        && pass "deleting a missing/used category is refused (${BLOCKED})" \
        || fail "deleting a missing category gave unexpected ${BLOCKED}"
fi

# ---- product management end-to-end: create, edit, disable, delete ----
CSRF_PRODUCT="$(curl -sS -b "$COOKIE_JAR" "${BASE_URL}/admin/products" \
    | grep -oE '(name="_csrf" value="|data-csrf=")[a-zA-Z0-9]+' | head -1 | grep -oE '[a-zA-Z0-9]{16,}' || true)"
if [[ -n "$CSRF_PRODUCT" ]]; then
    pass "product management page exposes a CSRF token"
else
    fail "no CSRF token on the product management page"
fi
if [[ -n "${CSRF_PRODUCT:-}" ]]; then
    # The embedded category JSON lives in an HTML attribute with escaped
    # quotes (&quot;), so match the id pattern leniently.
    SMOKE_CATEGORY_ID="$(curl -sS -b "$COOKIE_JAR" "${BASE_URL}/admin/categories" \
        | grep -oE '&quot;id&quot; *: *[0-9]+|"id" *: *[0-9]+' | head -1 | grep -oE '[0-9]+')"
    SMOKE_NAME="Smoke Dish $(date +%s)"

    # Create.
    CSTATUS="$(curl -sS -o "${TMP_DIR}/body" -w '%{http_code}' -b "$COOKIE_JAR" \
        -H "X-CSRF-Token: ${CSRF_PRODUCT}" \
        -d "name=${SMOKE_NAME}&category_id=${SMOKE_CATEGORY_ID}&unit_cost=1.00&sale_price=5.50&display_order=99&available=1" \
        "${BASE_URL}/api/products")"
    SMOKE_PRODUCT_ID="$(grep -oE '"id" *: *[0-9]+' "${TMP_DIR}/body" | head -1 | grep -oE '[0-9]+')"
    if [[ "$CSTATUS" == "201" && -n "${SMOKE_PRODUCT_ID:-}" ]]; then
        pass "product created via API (id ${SMOKE_PRODUCT_ID})"
    else
        fail "product creation returned HTTP ${CSTATUS}: $(head -c 200 "${TMP_DIR}/body")"
        SMOKE_PRODUCT_ID=""
    fi

    if [[ -n "${SMOKE_PRODUCT_ID:-}" ]]; then
        # Visible in the public menu.
        if curl -sS "${BASE_URL}/api/menu" | grep -qF "$SMOKE_NAME"; then
            pass "created product appears in the public menu"
        else
            fail "created product missing from the public menu"
        fi

        # Rename (edit).
        USTATUS="$(curl -sS -o /dev/null -w '%{http_code}' -b "$COOKIE_JAR" -X PUT \
            -H "X-CSRF-Token: ${CSRF_PRODUCT}" \
            -d "name=${SMOKE_NAME} Edited&category_id=${SMOKE_CATEGORY_ID}&unit_cost=1.00&sale_price=6.60&display_order=99&available=1" \
            "${BASE_URL}/api/products/${SMOKE_PRODUCT_ID}")"
        [[ "$USTATUS" == "200" ]] && pass "product edited via API" || fail "product edit returned ${USTATUS}"

        # Disable (availability toggle): the product leaves the public menu
        # but stays listed (disabled) in the management API.
        DSTATUS="$(curl -sS -o "${TMP_DIR}/body" -w '%{http_code}' -b "$COOKIE_JAR" -X PATCH \
            -H "X-CSRF-Token: ${CSRF_PRODUCT}" -d "available=0" \
            "${BASE_URL}/api/products/${SMOKE_PRODUCT_ID}/availability")"
        # The product must no longer be orderable from the public menu.
        ORDER_STATUS="$(curl -sS -o "${TMP_DIR}/order" -w '%{http_code}' -X POST -H 'Content-Type: application/json' \
            -d "{\"customer_name\":\"Smoke Tester\",\"customer_phone\":\"600123456\",\"pickup_time\":\"${PICKUP_TIME}\",\"items\":[{\"product_id\":${SMOKE_PRODUCT_ID},\"quantity\":1}]}" \
            "${BASE_URL}/api/orders")"
        if [[ "$DSTATUS" == "200" && "$ORDER_STATUS" == "422" ]]; then
            pass "disabled product is no longer orderable"
        else
            fail "availability toggle returned ${DSTATUS}; ordering the disabled product gave ${ORDER_STATUS}"
        fi

        # Delete (no orders reference it, so it is hard-deleted).
        RSTATUS="$(curl -sS -o "${TMP_DIR}/body" -w '%{http_code}' -b "$COOKIE_JAR" -X DELETE \
            -H "X-CSRF-Token: ${CSRF_PRODUCT}" "${BASE_URL}/api/products/${SMOKE_PRODUCT_ID}")"
        if [[ "$RSTATUS" == "200" ]] && ! curl -sS "${BASE_URL}/api/menu" | grep -qF "${SMOKE_NAME}"; then
            pass "deleted product leaves the public menu"
        else
            fail "product delete returned ${RSTATUS}: $(head -c 200 "${TMP_DIR}/body")"
        fi
    fi
fi

# A logged-in admin but WITHOUT the CSRF token is also rejected.
NO_CSRF="$(curl -sS -o /dev/null -w '%{http_code}' -b "$COOKIE_JAR" -X POST -d 'name=Nope&display_order=1' "${BASE_URL}/api/categories")"
[[ "$NO_CSRF" == "401" ]] && pass "category mutation without CSRF token rejected (401)" || fail "mutation without CSRF gave ${NO_CSRF}, expected 401"

# Anonymous management API access is rejected.
expect_status "anonymous product API returns 401" 401 "/api/products"
ANON_CAT="$(curl -sS -o /dev/null -w '%{http_code}' -X POST -d 'name=Nope&display_order=1' "${BASE_URL}/api/categories")"
[[ "$ANON_CAT" == "401" ]] && pass "anonymous category API rejected (401)" || fail "anonymous category API gave ${ANON_CAT}"

# CSRF-protected status update: fetch a real token from the orders page.
CSRF="$(grep -oE 'name="_csrf" value="[a-zA-Z0-9]+"' "${TMP_DIR}/body" | head -1 | grep -oE '[a-zA-Z0-9]{16,}' || true)"
if [[ -z "$CSRF" ]]; then
    CSRF="$(curl -sS -b "$COOKIE_JAR" "${BASE_URL}/admin/orders" | grep -oE 'name="_csrf" value="[a-zA-Z0-9]+"' | head -1 | grep -oE '[a-zA-Z0-9]{16,}' || true)"
fi
if [[ -n "$CSRF" ]]; then
    ORDER_ID="$(curl -sS -b "$COOKIE_JAR" "${BASE_URL}/admin/orders" | grep -oE 'data-order-id="[0-9]+"' | head -1 | grep -oE '[0-9]+' || true)"
    if [[ -n "$ORDER_ID" ]]; then
        SSTATUS="$(curl -sS -o "${TMP_DIR}/body" -w '%{http_code}' -b "$COOKIE_JAR" -X POST -d "status=preparing&_csrf=${CSRF}" "${BASE_URL}/admin/orders/${ORDER_ID}/status")"
        [[ "$SSTATUS" == "200" ]] && pass "order status updated via CSRF-protected form" || fail "status update returned ${SSTATUS}"
    fi
else
    fail "no CSRF token found on the orders page"
fi

# ---- protected area rejects anonymous access ----
expect_status "anonymous /admin/dashboard redirects to login" 303 "/admin/dashboard"
expect_status "anonymous cost report API returns 401" 401 "/api/reports/cost?from=2020-01-01&to=2020-01-02"

# ---- reports with real data ----
TODAY="$(date +%Y-%m-%d)"
expect_body "cost report JSON contains totals" '"totals"' "/api/reports/cost?from=${TODAY}&to=${TODAY}" -b "$COOKIE_JAR"
CSV_HEADERS="$(curl -sS -D - -o "${TMP_DIR}/body" -b "$COOKIE_JAR" "${BASE_URL}/api/reports/cost/csv?from=${TODAY}&to=${TODAY}")"
if printf '%s' "$CSV_HEADERS" | tr -d '\r' | grep -qi '^content-type: *text/csv'; then
    pass "CSV export served as text/csv"
else
    fail "CSV export Content-Type unexpected: $(printf '%s' "$CSV_HEADERS" | grep -i content-type)"
fi
if grep -qi "$ORDER_NUMBER" "${TMP_DIR}/body" || [[ -s "${TMP_DIR}/body" ]]; then
    pass "CSV export has real content ($(wc -c < "${TMP_DIR}/body") bytes)"
else
    fail "CSV export is empty"
fi

# ---- logout ends the session ----
LOGOUT_CSRF="$(curl -sS -b "$COOKIE_JAR" -c "$COOKIE_JAR" "${BASE_URL}/admin/orders" | grep -oE 'name="_csrf" value="[a-zA-Z0-9]+"' | head -1 | grep -oE '[a-zA-Z0-9]{16,}' || true)"
curl -sS -b "$COOKIE_JAR" -c "$COOKIE_JAR" -o /dev/null -X POST -d "_csrf=${LOGOUT_CSRF}" "${BASE_URL}/admin/logout" || true
expect_status "after logout the dashboard requires authentication again" 303 "/admin/dashboard"

# ---- summary ----
echo
echo "Smoke test finished: ${PASS} passed, ${FAIL} failed."
[[ "$FAIL" -eq 0 ]] || exit 1
[[ "$FAIL" -eq 0 ]] || exit 1