// Tapeo - Public Page Scripts
// Handles menu display, order submission, and public functionality

(function() {
    'use strict';
    
    // =========================================
    // API Endpoints
    // =========================================
    
    const API = {
        menu: '/api/menu',
        categories: '/api/categories',
        products: '/api/products',
        createOrder: '/submit-order',
        health: '/api/health'
    };
    
    // =========================================
    // Menu Loading
    // =========================================
    
    function loadMenu() {
        const container = document.getElementById('products-container');
        if (!container) return;
        
        const state = { loading: true };
        container.innerHTML = getLoadingState();
        
        fetch(API.products)
            .then(response => {
                if (!response.ok) throw new Error('Failed to load menu');
                return response.json();
            })
            .then(products => {
                renderProducts(products);
            })
            .catch(error => {
                console.error('Error loading menu:', error);
                showError();
            })
            .finally(() => {
                state.loading = false;
            });
    }
    
    function renderProducts(products) {
        const container = document.getElementById('products-container');
        if (!container) return;
        
        if (products && products.length > 0) {
            container.innerHTML = products.map(product => `
                <div class="product-card" data-product-id="${product.id}" data-category="${product.categoryId || ''}">
                    <div class="product-image">
                        <span class="product-initial">${product.name.charAt(0).toUpperCase()}</span>
                    </div>
                    <div class="product-info">
                        <h3 class="product-name">${escapeHtml(product.name)}</h3>
                        ${product.description ? `<p class="product-description">${escapeHtml(product.description)}</p>` : ''}
                        <div class="product-footer">
                            <span class="product-price">${formatMoney(product.price)}</span>
                            ${product.available !== false ? `
                                <button class="btn btn-add" 
                                    data-product-id="${product.id}" 
                                    data-product-name="${escapeHtml(product.name)}" 
                                    data-product-price="${product.price}">
                                    Add
                                </button>
                            ` : `
                                <span class="badge badge-unavailable">Unavailable</span>
                            `}
                        </div>
                    </div>
                </div>
            `).join('');
            
            // Rebind event listeners
            document.querySelectorAll('.product-card').forEach(card => {
                card.addEventListener('click', function(e) {
                    if (e.target.classList.contains('btn-add')) {
                        updateAddButton(e.target);
                    }
                });
            });
        } else {
            showEmptyState();
        }
    }
    
    function updateAddButton(button) {
        button.textContent = 'Added!';
        button.style.opacity = '0.7';
        
        setTimeout(() => {
            button.textContent = 'Add';
            button.style.opacity = '1';
        }, 2000);
    }
    
    function getLoadingState() {
        return `
            <div class="skeleton-grid">
                <div class="product-card skeleton">
                    <div class="product-image skeleton-box"></div>
                    <div class="product-info">
                        <div class="skeleton-title skeleton-box"></div>
                        <div class="skeleton-desc skeleton-box skeleton-box-sm"></div>
                        <div class="skeleton-price skeleton-box skeleton-box-sm"></div>
                    </div>
                </div>
                <div class="product-card skeleton">
                    <div class="product-image skeleton-box"></div>
                    <div class="product-info">
                        <div class="skeleton-title skeleton-box"></div>
                        <div class="skeleton-desc skeleton-box skeleton-box-sm"></div>
                        <div class="skeleton-price skeleton-box skeleton-box-sm"></div>
                    </div>
                </div>
                <div class="product-card skeleton">
                    <div class="product-image skeleton-box"></div>
                    <div class="product-info">
                        <div class="skeleton-title skeleton-box"></div>
                        <div class="skeleton-desc skeleton-box skeleton-box-sm"></div>
                        <div class="skeleton-price skeleton-box skeleton-box-sm"></div>
                    </div>
                </div>
            </div>
        `;
    }
    
    function showEmptyState() {
        const container = document.getElementById('products-container');
        const emptyState = document.getElementById('empty-state');
        
        if (!emptyState) {
            container.innerHTML = `
                <div class="empty-state">
                    <svg width="64" height="64" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5">
                        <path d="M9.172 16.172a4 4 0 015.656 0M9 10h.01M15 10h.01M21 12a9 9 0 11-18 0 9 9 0 0118 0z"/>
                    </svg>
                    <h3>No products available</h3>
                    <p>Please check back later.</p>
                </div>
            `;
        } else {
            emptyState.classList.remove('hidden');
        }
    }
    
    function showError() {
        const container = document.getElementById('products-container');
        const errorState = document.getElementById('error-state');
        
        if (!errorState) {
            container.innerHTML = `
                <div class="error-state">
                    <h3>Unable to load menu</h3>
                    <p>Something went wrong. Please try again.</p>
                    <button class="btn btn-primary" onclick="location.reload()">Retry</button>
                </div>
            `;
        } else {
            errorState.classList.remove('hidden');
        }
    }
    
    // =========================================
    // Order Submission
    // =========================================
    
    function submitOrder(formData) {
        const submitBtn = document.querySelector('form button[type="submit"]');
        
        if (submitBtn) {
            submitBtn.disabled = true;
            submitBtn.innerHTML = '<span class="btn-loading">Processing...</span>';
        }
        
        fetch(API.createOrder, {
            method: 'POST',
            headers: {
                'Content-Type': 'application/json'
            },
            body: JSON.stringify(formData)
        })
        .then(response => {
            if (!response.ok) {
                return response.json().then(err => { throw new Error(err.message || 'Order failed'); });
            }
            return response.json();
        })
        .then(data => {
            // Clear cart and redirect
            if (window.Cart) {
                window.Cart.clearCart();
            }
            
            // Show confirmation
            showConfirmation(data.orderNumber);
        })
        .catch(error => {
            console.error('Order error:', error);
            showErrorNotification(error.message);
        })
        .finally(() => {
            if (submitBtn) {
                submitBtn.disabled = false;
                submitBtn.innerHTML = '<span class="btn-text">Place Order</span>';
            }
        });
    }
    
    function showConfirmation(orderNumber) {
        // Redirect to confirmation page
        const url = new URL(window.location.href);
        url.pathname = '/confirmation';
        if (orderNumber) {
            url.searchParams.set('order', orderNumber);
        }
        window.location.href = url.toString();
    }
    
    function showErrorNotification(message) {
        const notification = document.createElement('div');
        notification.className = 'toast toast-error';
        notification.textContent = message;
        notification.style.cssText = `
            position: fixed;
            top: 20px;
            right: 20px;
            background: var(--color-error);
            color: white;
            padding: 16px 24px;
            border-radius: 8px;
            font-weight: 500;
            z-index: 10000;
            box-shadow: var(--shadow-lg);
            max-width: 320px;
        `;
        
        document.body.appendChild(notification);
        
        setTimeout(() => {
            notification.remove();
        }, 5000);
    }
    
    // =========================================
    // Date/Time Utilities
    // =========================================
    
    function setupTimePicker() {
        const pickupInput = document.getElementById('pickup-time');
        if (!pickupInput) return;
        
        // Set minimum time to 30 minutes from now
        const now = new Date();
        now.setMinutes(now.getMinutes() + 30);
        now.setSeconds(0);
        now.setMilliseconds(0);
        
        const minTime = now.toISOString().slice(0, 16);
        pickupInput.min = minTime;
        
        // Default to 1 hour from now
        const defaultTime = new Date(now.getTime() + 60 * 60 * 1000);
        pickupInput.value = defaultTime.toISOString().slice(0, 16);
    }
    
    // =========================================
    // Validation
    // =========================================
    
    function validateOrderForm(form) {
        const errors = [];
        
        const name = form.querySelector('[name="customer_name"]')?.value.trim();
        if (!name) errors.push('Please enter your name');
        
        const phone = form.querySelector('[name="phone"]')?.value.trim();
        if (!phone) errors.push('Please enter your phone number');
        
        const pickupTime = form.querySelector('[name="pickup_time"]')?.value;
        if (!pickupTime) errors.push('Please select a pickup time');
        
        if (errors.length > 0) {
            showValidationErrors(errors);
            return false;
        }
        
        return true;
    }
    
    function showValidationErrors(errors) {
        let errorHtml = '<div class="validation-errors">';
        errors.forEach(error => {
            errorHtml += `<p>• ${escapeHtml(error)}</p>`;
        });
        errorHtml += '</div>';
        
        const container = document.querySelector('.validation-container');
        if (container) {
            container.innerHTML = errorHtml;
            container.classList.remove('hidden');
        }
    }
    
    // =========================================
    // Utilities
    // =========================================
    
    function formatMoney(amount) {
        return '$' + parseFloat(amount).toFixed(2);
    }
    
    function escapeHtml(text) {
        if (!text) return '';
        const div = document.createElement('div');
        div.textContent = text;
        return div.innerHTML;
    }
    
    // =========================================
    // Initialize
    // =========================================
    
    document.addEventListener('DOMContentLoaded', function() {
        // Setup time picker for checkout forms
        setupTimePicker();
        
        // Setup form validation
        const forms = document.querySelectorAll('form[data-validate]');
        forms.forEach(form => {
            form.addEventListener('submit', function(e) {
                if (!form.classList.contains('no-validate')) {
                    if (!validateOrderForm(this)) {
                        e.preventDefault();
                    }
                }
            });
        });
        
        // Load menu if on menu page
        if (document.getElementById('products-container')) {
            loadMenu();
        }
    });
    
    // =========================================
    // Expose to global scope
    // =========================================
    
    window.Tapeo = {
        submitOrder: submitOrder,
        loadMenu: loadMenu
    };
    
})();
