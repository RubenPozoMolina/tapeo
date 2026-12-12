/**
 * Tapeo - Private/Staff area JavaScript
 * Login, reports, and order management
 */

import { escapeHtml, showError } from './app.js';

// CSRF token management
let csrfToken = '';

// Extract CSRF token from form or meta tag
function extractCsrfToken() {
    const input = document.querySelector('input[name="csrf_token"]');
    if (input) {
        csrfToken = input.value;
    }
}

// Login form handling
function initLoginForm() {
    const form = document.getElementById('login-form');
    if (!form) return;

    form.addEventListener('submit', async (event) => {
        event.preventDefault();

        const username = form.username.value;
        const password = form.password.value;

        if (!username || !password) {
            showError('Please enter username and password');
            return;
        }

        const formData = new URLSearchParams();
        formData.append('csrf_token', csrfToken);
        formData.append('username', username);
        formData.append('password', password);

        try {
            const response = await fetch('/private/auth/login', {
                method: 'POST',
                headers: {
                    'Content-Type': 'application/x-www-form-urlencoded'
                },
                body: formData.toString(),
                credentials: 'same-origin'
            });

            if (response.ok) {
                // Redirect after successful login
                window.location.href = '/private/dashboard';
            } else {
                const text = await response.text();
                if (response.status === 401) {
                    showError('Invalid username or password');
                } else if (response.status === 403) {
                    showError(text.includes('CSRF') ? 'Security validation failed. Please try again.' : 'Access denied');
                } else {
                    showError(text || 'Login failed');
                }
            }
        } catch (error) {
            console.error('Login error:', error);
            showError('Network error. Please try again.');
        }
    });
}

// Log out handler
function initLogout() {
    const logoutLinks = document.querySelectorAll('[data-action="logout"]');
    
    logoutLinks.forEach(link => {
        link.addEventListener('click', async (event) => {
            event.preventDefault();

            try {
                const formData = new URLSearchParams();
                formData.append('session', csrfToken);

                await fetch('/private/auth/logout', {
                    method: 'POST',
                    headers: {
                        'Content-Type': 'application/x-www-form-urlencoded'
                    },
                    body: formData.toString()
                });

                // Redirect to login page
                window.location.href = '/private/login';
            } catch (error) {
                console.error('Logout error:', error);
               window.location.href = '/private/login';
            }
        });
    });
}

// Report generation
function initReports() {
    const dateForm = document.getElementById('date-range-form');
    if (!dateForm) return;

    dateForm.addEventListener('submit', async (event) => {
        event.preventDefault();

        const from = dateForm.from.value;
        const to = dateForm.to.value;

        if (!from || !to) {
            showError('Please select a date range');
            return;
        }

        // Navigate to report with date params
        window.location.href = `/private/reports?from=${encodeURIComponent(from)}&to=${encodeURIComponent(to)}`;
    });

    // Set default date range to current month
    const fromInput = dateForm.querySelector('input[name="from"]');
    const toInput = dateForm.querySelector('input[name="to"]');
    
    if (fromInput && toInput) {
        const now = new Date();
        const year = now.getFullYear();
        const month = String(now.getMonth() + 1).padStart(2, '0');
        
        toInput.value = now.toISOString().slice(0, 10);
        fromInput.value = `${year}-${month}-01`;
    }

    // CSV export
    const csvLink = document.getElementById('export-csv');
    if (csvLink) {
        csvLink.addEventListener('click', async (event) => {
            event.preventDefault();
            
            const from = dateForm.from.value;
            const to = dateForm.to.value;
            
            if (from && to) {
                window.location.href = `/private/reports.csv?from=${encodeURIComponent(from)}&to=${encodeURIComponent(to)}`;
            } else {
                showError('Please select a date range first');
            }
        });
    }
}

// Order status update
function initOrderStatusUpdate() {
    const statusSelects = document.querySelectorAll('.order-status-select');
    
    statusSelects.forEach(select => {
        select.addEventListener('change', async () => {
            const orderId = select.dataset.orderId;
            const newStatus = select.value;

            try {
                const formData = new URLSearchParams();
                formData.append('csrf_token', csrfToken);
                formData.append('status', newStatus);

                const response = await fetch(`/private/orders/${orderId}/status`, {
                    method: 'POST',
                    headers: {
                        'Content-Type': 'application/x-www-form-urlencoded'
                    },
                    body: formData.toString()
                });

                if (response.ok) {
                    // Update status badge
                    const badge = select.closest('tr').querySelector('.status-badge');
                    if (badge) {
                        badge.className = 'status-badge status-' + newStatus;
                        badge.textContent = newStatus.charAt(0).toUpperCase() + newStatus.slice(1);
                    }
                } else {
                    showError('Failed to update order status');
                    // Reset select to original value
                    select.value = select.dataset.originalStatus;
                }
            } catch (error) {
                console.error('Status update error:', error);
                showError('Network error. Please try again.');
            }
        });
    });
}

// Dashboard
function initDashboard() {
    // Add any dashboard-specific initialization
    console.log('Dashboard initialized');
}

// Initialize when DOM is ready
document.addEventListener('DOMContentLoaded', () => {
    extractCsrfToken();

    // Login page
    if (document.getElementById('login-form')) {
        initLoginForm();
    }

    // Logout
    initLogout();

    // Reports
    if (document.getElementById('date-range-form')) {
        initReports();
    }

    // Order status updates
    initOrderStatusUpdate();

    // Dashboard
    if (window.location.pathname === '/private/dashboard') {
        initDashboard();
    }
});
