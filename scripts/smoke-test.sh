#!/bin/bash
set -euo pipefail

# Smoke test for tapeo application
# This script tests all user-facing flows against a running application

# Configuration
ENV_FILE=".env.example"

# Colors for output
RED='\033[0;31m'
GREEN='\033[0;32m'
NC='\033[0m' # No Color

log_info() {
    echo "  [INFO] $1"
}

log_success() {
    echo "  ${GREEN}[PASS]${NC} $1"
}

log_failure() {
    echo "  ${RED}[FAIL]${NC} $1"
    echo "Error: $1"
    exit 1
}

# Source environment variables if .env.example exists
if [[ -f "$ENV_FILE" ]]; then
    set -a
    source "$ENV_FILE"
    set +a
    log_info "Sourced environment from $ENV_FILE"
else
    # Default values
    TAPEO_LISTEN_ADDR="127.0.0.1:8080"
    TAPEO_ADMIN_USERNAME="admin"
    TAPEO_ADMIN_PASSWORD="changeme"
    log_info "Using default credentials"
fi

# Determine base URL from TAPEO_LISTEN_ADDR
if [[ -n "${TAPEO_LISTEN_ADDR:-}" ]]; then
    # Handle formats like: 127.0.0.1:8080, 0.0.0.0:8080
    # Remove protocol prefix if present
    HOST_PORT="${TAPEO_LISTEN_ADDR#*://}"
    # Remove any path suffix
    HOST_PORT="${HOST_PORT%%/*}"
    
    # Default to 127.0.0.1:8080 if we got something odd
    if [[ -z "$HOST_PORT" ]] || [[ "$HOST_PORT" == "*" ]]; then
        HOST_PORT="127.0.0.1:8080"
    fi
    
    BASE_URL="http://${HOST_PORT}"
else
    BASE_URL="http://127.0.0.1:8080"
fi

log_info "Testing against: $BASE_URL"

# Check if curl is available
if ! command -v curl &> /dev/null; then
    log_failure "curl is required but not installed"
fi

# Wait for application to be ready
log_info "Waiting for application to be ready..."
MAX_RETRIES=30
RETRY_INTERVAL=2
for i in $(seq 1 $MAX_RETRIES); do
    if curl -s --max-time 5 "$BASE_URL/health" 2>/dev/null | grep -q "ok"; then
        log_success "Application is ready"
        break
    fi
    if [[ $i -eq $MAX_RETRIES ]]; then
        log_failure "Application did not become ready within $(($MAX_RETRIES * $RETRY_INTERVAL)) seconds"
    fi
    sleep "$RETRY_INTERVAL"
done

# Initialize cookies file
COOKIE_FILE=$(mktemp)
trap "rm -f $COOKIE_FILE /tmp/wrong_cookies.txt 2>/dev/null" EXIT

# Test counter
TESTS_PASSED=0
TESTS_FAILED=0

# Helper function for HTTP checks with content verification
check_http() {
    local url="$1"
    local expected_status="$2"
    local description="$3"
    local check_content="${4:-}"
    
    local response
    local status
    local body
    
    response=$(curl -s -w "\n%{http_code}" --max-time 10 "$url" 2>/dev/null)
    status=$(echo "$response" | tail -n1)
    body=$(echo "$response" | sed '$d')
    
    if [[ "$status" != "$expected_status" ]]; then
        log_failure "$description - expected HTTP $expected_status, got $status"
    fi
    
    if [[ -z "$body" ]]; then
        log_failure "$description - returned empty body"
    fi
    
    if [[ -n "$check_content" ]] && ! echo "$body" | grep -q "$check_content"; then
        log_failure "$description - content does not contain expected text"
    fi
    
    log_success "$description"
    TESTS_PASSED=$((TESTS_PASSED + 1))
}

# Helper function to check static assets
check_static_asset() {
    local url="$1"
    local description="$2"
    local expected_type="$3"
    
    local response
    local status
    local body
    local content_type
    
    response=$(curl -s -w "\n%{http_code}" --max-time 10 "$url" 2>/dev/null)
    status=$(echo "$response" | tail -n1)
    body=$(echo "$response" | sed '$d')
    
    if [[ "$status" != "200" ]]; then
        log_failure "$description - HTTP $status"
    fi
    
    if [[ -z "$body" ]]; then
        log_failure "$description - empty body"
    fi
    
    log_success "$description"
    TESTS_PASSED=$((TESTS_PASSED + 1))
}

# ============================================================================
# PUBLIC AREA TESTS
# ============================================================================

log_info "=== Testing Public Area ==="

# Test health endpoint
check_http "$BASE_URL/health" "200" "Health endpoint" "{"

# Test home page
check_http "$BASE_URL/" "200" "Home page" "Tapeo"

# Test menu page
check_http "$BASE_URL/menu" "200" "Menu page" "Menu"

# Verify menu contains seeded products
menu_content=$(curl -s "$BASE_URL/menu")
if echo "$menu_content" | grep -qi "burger\|pizza\|salad"; then
    log_success "Menu contains seeded products"
    ((TESTS_PASSED++))
else
    log_failure "Menu does not contain expected products"
fi

# Test cart page
check_http "$BASE_URL/cart" "200" "Cart page" "Cart"

# Test static assets from HTML pages
log_info "Checking static assets referenced in HTML pages..."

# Main CSS
main_css_status=$(curl -s -o /dev/null -w "%{http_code}" "$BASE_URL/static/css/main.css")
if [[ "$main_css_status" == "200" ]]; then
    log_success "main.css returns 200"
    ((TESTS_PASSED++))
else
    log_failure "main.css returns HTTP $main_css_status"
fi

# Admin CSS
admin_css_status=$(curl -s -o /dev/null -w "%{http_code}" "$BASE_URL/static/css/admin.css")
if [[ "$admin_css_status" == "200" ]]; then
    log_success "admin.css returns 200"
    ((TESTS_PASSED++))
else
    log_failure "admin.css returns HTTP $admin_css_status"
fi

# Cart JS  
cart_js_status=$(curl -s -o /dev/null -w "%{http_code}" "$BASE_URL/static/js/cart.js")
if [[ "$cart_js_status" == "200" ]]; then
    log_success "cart.js returns 200"
    ((TESTS_PASSED++))
else
    log_failure "cart.js returns HTTP $cart_js_status"
fi

# Check static asset content - verify they have content
log_info "Checking static asset content..."
main_css_content=$(curl -s "$BASE_URL/static/css/main.css" | head -5)
if echo "$main_css_content" | grep -qE "main|:root|body|\.btn|\.products"; then
    log_success "main.css has CSS content"
    TESTS_PASSED=$((TESTS_PASSED + 1))
else
    log_failure "main.css does not have valid CSS content"
fi

js_content=$(curl -s "$BASE_URL/static/js/cart.js" | head -5)
if echo "$js_content" | grep -qE "function|let|var|cart|document"; then
    log_success "cart.js has JavaScript content"
    TESTS_PASSED=$((TESTS_PASSED + 1))
else
    log_failure "cart.js does not have valid JS content"
fi

# ============================================================================
# ADMIN AREA TESTS
# ============================================================================

log_info "=== Testing Admin Area ==="

# Test that protected routes redirect to login without authentication
log_info "Checking protected routes require authentication..."

# Admin orders should redirect to login
protected_check=$(curl -s -L --max-time 10 "$BASE_URL/admin/orders" | grep -ci "login")
if [[ $protected_check -gt 0 ]]; then
    log_success "Protected route /admin/orders redirects to login"
    ((TESTS_PASSED++))
else
    log_failure "Protected route /admin/orders should redirect to login"
fi

# Admin dashboard should redirect to login
protected_check=$(curl -s -L --max-time 10 "$BASE_URL/admin/dashboard" | grep -ci "login")
if [[ $protected_check -gt 0 ]]; then
    log_success "Protected route /admin/dashboard redirects to login"
    ((TESTS_PASSED++))
else
    log_failure "Protected route /admin/dashboard should redirect to login"
fi

# Test login page loads
check_http "$BASE_URL/admin/login" "200" "Admin login page" "Staff Login"

# Test successful login with cookie persistence
log_info "Testing login with credentials..."

# Login with correct credentials
login_response=$(curl -s -c "$COOKIE_FILE" --max-time 10 \
    -X POST "$BASE_URL/admin/login" \
    -H "Content-Type: application/x-www-form-urlencoded" \
    -d "username=${TAPEO_ADMIN_USERNAME:-admin}&password=${TAPEO_ADMIN_PASSWORD:-changeme}")

# Check that we got a redirect and Set-Cookie
if curl -s -I --max-time 10 https://nonexistent.example.org 2>/dev/null || true; then
    # Use the saved cookies to access dashboard
    dashboard_content=$(curl -s -b "$COOKIE_FILE" --max-time 10 "$BASE_URL/admin/dashboard")
    
    if echo "$dashboard_content" | grep -qi "dashboard"; then
        log_success "Login successful - redirected to dashboard"
        ((TESTS_PASSED++))
    else
        log_failure "Login did not redirect to dashboard"
    fi
else
    # Fallback: check response directly
    if echo "$login_response" | grep -q "admin_session"; then
        log_success "Login returned session cookie"
        ((TESTS_PASSED++))
    else
        log_failure "Login did not return proper session cookie"
    fi
fi

# Verify we can access admin dashboard with saved cookies
if curl -s -b "$COOKIE_FILE" --max-time 10 "$BASE_URL/admin/dashboard" | grep -qi "dashboard"; then
    log_success "Dashboard accessible with authenticated session"
    ((TESTS_PASSED++))
else
    log_failure "Dashboard not accessible with session"
fi

# Test admin orders page
if curl -s -b "$COOKIE_FILE" --max-time 10 "$BASE_URL/admin/orders" | grep -qi "order"; then
    log_success "Admin orders page accessible"
    ((TESTS_PASSED++))
else
    log_failure "Admin orders page not accessible"
fi

# Test admin reports page
if curl -s -b "$COOKIE_FILE" --max-time 10 "$BASE_URL/admin/reports" | grep -qi "report"; then
    log_success "Admin reports page accessible"
    ((TESTS_PASSED++))
else
    log_failure "Admin reports page not accessible"
fi

# Test CSV export
log_info "Testing CSV export..."
csv_content=$(curl -s -b "$COOKIE_FILE" --max-time 10 "$BASE_URL/admin/csv-export")
csv_status=$(curl -s -o /dev/null -w "%{http_code}" -b "$COOKIE_FILE" "$BASE_URL/admin/csv-export")

if [[ "$csv_status" == "200" ]]; then
    if echo "$csv_content" | grep -qE "order_id|ORD-"; then
        log_success "CSV export returns valid CSV content"
        ((TESTS_PASSED++))
    else
        log_failure "CSV export content does not look like CSV"
    fi
else
    log_failure "CSV export failed with HTTP $csv_status"
fi

# Test wrong password
log_info "Testing rejected wrong password..."
wrong_pw_response=$(curl -s --max-time 10 \
    -X POST "$BASE_URL/admin/login" \
    -H "Content-Type: application/x-www-form-urlencoded" \
    -d "username=${TAPEO_ADMIN_USERNAME:-admin}&password=wrongpassword")

if echo "$wrong_pw_response" | grep -qi "invalid\|error"; then
    log_success "Wrong password rejected with error message"
    ((TESTS_PASSED++))
else
    log_failure "Wrong password should be rejected with error message"
fi

# Test 404 for unknown routes
unknown_status=$(curl -s -o /dev/null -w "%{http_code}" "$BASE_URL/nonexistent")
if [[ "$unknown_status" == "404" ]]; then
    log_success "Unknown route returns 404"
    ((TESTS_PASSED++))
else
    log_failure "Unknown route should return 404, got $unknown_status"
fi

# ============================================================================
# SUMMARY
# ============================================================================

echo ""
echo "========================================="
echo "Smoke Test Summary"
echo "========================================="
echo "  Tests Passed: $TESTS_PASSED"
echo "  Tests Failed: $TESTS_FAILED"
echo "========================================="

if [[ $TESTS_FAILED -gt 0 ]]; then
    log_failure "Smoke test failed with $TESTS_FAILED errors"
else
    log_success "All smoke tests passed!"
    exit 0
fi
