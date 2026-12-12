/**
 * Tapeo - Public area JavaScript
 * Cart management and order submission
 */

import { escapeHtml, showError, showSuccess, formatCurrency } from './app.js';

// Cart state
let cart = new Map();

// Load cart from localStorage
function loadCart() {
    try {
        const saved = localStorage.getItem('tapeo-cart');
        if (saved) {
            const parsed = JSON.parse(saved);
            cart = new Map(Object.entries(parsed));
        }
    } catch (e) {
        console.warn('Failed to load cart from localStorage:', e);
    }
}

// Save cart to localStorage
function saveCart() {
    try {
        const obj = Object.fromEntries(cart);
        localStorage.setItem('tapeo-cart', JSON.stringify(obj));
    } catch (e) {
        console.warn('Failed to save cart to localStorage:', e);
    }
}

// Add item to cart
export function addToCart(productId, quantity = 1) {
    const current = cart.get(productId) || 0;
    cart.set(productId, current + quantity);
    saveCart();
    updateCartUI();
    showSuccess('Item added to cart');
}

// Remove item from cart
function removeFromCart(productId) {
    cart.delete(productId);
    saveCart();
    updateCartUI();
}

// Update cart quantity
function updateCartQuantity(productId, quantity) {
    if (quantity <= 0) {
        removeFromCart(productId);
    } else {
        cart.set(productId, quantity);
        saveCart();
    }
}

// Get cart total
function getCartTotal() {
    let total = 0;
    for (const [productId, quantity] of cart.entries()) {
        // We need to get product prices from the page
        const productElement = document.querySelector(`[data-product-id="${productId}"] .price`);
        if (productElement) {
            const price = parseFloat(productElement.textContent.replace('$', ''));
            total += price * quantity;
        }
    }
    return total;
}

// Get cart item count
function getCartCount() {
    let count = 0;
    for (const quantity of cart.values()) {
        count += quantity;
    }
    return count;
}

// Update cart UI
function updateCartUI() {
    // Update cart badge if it exists
    const cartBadge = document.getElementById('cart-count');
    if (cartBadge) {
        const count = getCartCount();
        cartBadge.textContent = count;
        cartBadge.style.display = count > 0 ? 'inline' : 'none';
    }
}

// Create order form
function showCheckoutForm() {
    const container = document.getElementById('cart-container');
    if (!container) return;

    // Build cart items HTML
    let itemsHtml = '<div class="cart-items">';
    for (const [productId, quantity] of cart.entries()) {
        const productElement = document.querySelector(`[data-product-id="${productId}"]`);
        if (productElement) {
            const name = productElement.querySelector('h3')?.textContent || 'Unknown product';
            const price = productElement.querySelector('.price')?.textContent || '$0';
            itemsHtml += `
                <div class="cart-item" data-product-id="${productId}">
                    <span class="item-name">${escapeHtml(name)}</span>
                    <span class="item-price">${price}</span>
                    <button type="button" class="btn-quantity-decrease">-</button>
                    <span class="item-quantity">${quantity}</span>
                    <button type="button" class="btn-quantity-increase">+</button>
                </div>
            `;
        }
    }
    itemsHtml += '</div>';
    itemsHtml += `<div class="cart-total">Total: ${formatCurrency(getCartTotal())}</div>`;

    // Replace container content
    container.innerHTML = `
        <h2>Your Cart (${getCartCount()} items)</h2>
        ${itemsHtml}
        <form id="order-form" class="order-form">
            <div class="form-group">
                <label for="customer_name">Name *</label>
                <input type="text" id="customer_name" name="customer_name" required>
            </div>
            <div class="form-group">
                <label for="customer_phone">Phone *</label>
                <input type="tel" id="customer_phone" name="customer_phone" required pattern="[0-9+() -]{7,20}">
            </div>
            <div class="form-group">
                <label for="pickup_time">Pickup Time *</label>
                <input type="datetime-local" id="pickup_time" name="pickup_time" required>
            </div>
            <div class="form-group">
                <label for="notes">Notes (optional)</label>
                <textarea id="notes" name="notes"></textarea>
            </div>
            <button type="submit" class="btn btn-primary">Place Order</button>
        </form>
    `;

    // Add quantity controls
    container.querySelectorAll('.btn-quantity-decrease').forEach(btn => {
        btn.addEventListener('click', () => {
            const item = btn.closest('.cart-item');
            const productId = item.dataset.productId;
            const qtyEl = item.querySelector('.item-quantity');
            const currentQty = parseInt(qtyEl.textContent);
            updateCartQuantity(productId, currentQty - 1);
        });
    });

    container.querySelectorAll('.btn-quantity-increase').forEach(btn => {
        btn.addEventListener('click', () => {
            const item = btn.closest('.cart-item');
            const productId = item.dataset.productId;
            const qtyEl = item.querySelector('.item-quantity');
            const currentQty = parseInt(qtyEl.textContent);
            updateCartQuantity(productId, currentQty + 1);
        });
    });

    // Attach form submission handler
    const form = container.querySelector('#order-form');
    if (form) {
        form.addEventListener('submit', handleOrderSubmit);
    }
}

// Handle order submission
async function handleOrderSubmit(event) {
    event.preventDefault();

    if (cart.size === 0) {
        showError('Your cart is empty');
        return;
    }

    const form = event.target;
    const items = [];
    for (const [productId, quantity] of cart.entries()) {
        items.push({ product_id: productId, quantity });
    }

    const orderData = {
        customer_name: form.customer_name.value,
        customer_phone: form.customer_phone.value,
        pickup_time: form.pickup_time.value,
        notes: form.notes.value || null,
        items
    };

    // Validate pickup time is in the future
    const pickupTime = new Date(orderData.pickup_time);
    if (pickupTime <= new Date()) {
        showError('Pickup time must be in the future');
        return;
    }

    try {
        const response = await fetch('/orders', {
            method: 'POST',
            headers: {
                'Content-Type': 'application/json'
            },
            body: JSON.stringify(orderData)
        });

        // Check if we need to redirect to confirmation page
        const contentType = response.headers.get('content-type');
        if (contentType && contentType.includes('text/html')) {
            // Server returned HTML page, just show it
            const html = await response.text();
            document.documentElement.innerHTML = html;
            return;
        }

        const result = await response.json();

        if (response.ok) {
            // Redirect to confirmation
            window.location.href = `/orders/${result.order_number}`;
        } else {
            showError(result.message || 'Failed to place order');
        }
    } catch (error) {
        console.error('Order submission error:', error);
        showError('Network error. Please try again.');
    }
}

// Initialize
document.addEventListener('DOMContentLoaded', () => {
    loadCart();
    updateCartUI();

    const cartBtn = document.querySelector('[data-action="open-cart"]');
    if (cartBtn) {
        cartBtn.addEventListener('click', showCheckoutForm);
    }

    // Set minimum pickup time to now + 15 minutes
    const pickupInput = document.getElementById('pickup_time');
    if (pickupInput) {
        const minTime = new Date(Date.now() + 15 * 60 * 1000);
        const offset = minTime.getTimezoneOffset();
        minTime.setMinutes(minTime.getMinutes() - offset);
        pickupInput.min = minTime.toISOString().slice(0, 16);
    }
});
