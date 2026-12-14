// Tapeo Cart Management Script

let cart = {
    items: [],
    total: 0
};

// Load cart from localStorage
function loadCart() {
    const saved = localStorage.getItem('tapeo_cart');
    if (saved) {
        try {
            cart = JSON.parse(saved);
            updateCartDisplay();
        } catch (e) {
            console.error('Failed to load cart:', e);
            cart = { items: [], total: 0 };
        }
    }
}

// Save cart to localStorage
function saveCart() {
    localStorage.setItem('tapeo_cart', JSON.stringify(cart));
    updateCartDisplay();
}

// Calculate cart total
function calculateTotal() {
    cart.total = cart.items.reduce((sum, item) => sum + (item.price * item.quantity), 0);
}

// Add item to cart
function addItem(productId, productName, price) {
    const existingItem = cart.items.find(item => item.id === productId);
    if (existingItem) {
        existingItem.quantity += 1;
    } else {
        cart.items.push({
            id: parseInt(productId),
            name: productName,
            price: parseFloat(price),
            quantity: 1
        });
    }
    calculateTotal();
    saveCart();
    showToast('Item added to cart!');
}

// Remove item from cart
function removeItem(productId) {
    cart.items = cart.items.filter(item => item.id !== productId);
    calculateTotal();
    saveCart();
    showToast('Item removed from cart');
}

// Update item quantity
function updateQuantity(productId, delta) {
    const item = cart.items.find(item => item.id === productId);
    if (item) {
        item.quantity += delta;
        if (item.quantity <= 0) {
            removeItem(productId);
        } else {
            calculateTotal();
            saveCart();
        }
    }
}

// Clear entire cart
function clearCart() {
    cart = { items: [], total: 0 };
    saveCart();
    location.reload();
}

// Update cart display
function updateCartDisplay() {
    const cartItemsEl = document.getElementById('cart-items');
    const cartTotalEl = document.getElementById('cart-total');
    
    if (!cartItemsEl) return;
    
    if (cart.items.length === 0) {
        cartItemsEl.innerHTML = '<p class="cart-empty">Your cart is empty. <a href="/menu">Browse menu</a></p>';
        if (cartTotalEl) cartTotalEl.textContent = '$0.00';
        return;
    }
    
    let html = '<ul class="cart-list">';
    for (const item of cart.items) {
        html += `
            <li class="cart-item">
                <div class="item-info">
                    <strong>${escapeHtml(item.name)}</strong>
                    <span class="item-price">$${item.price.toFixed(2)}</span>
                </div>
                <div class="item-controls">
                    <button class="btn btn-sm" onclick="updateQuantity(${item.id}, -1)">-</button>
                    <span class="item-quantity">${item.quantity}</span>
                    <button class="btn btn-sm" onclick="updateQuantity(${item.id}, 1)">+</button>
                    <button class="btn btn-sm btn-remove" onclick="removeItem(${item.id})">Remove</button>
                </div>
            </li>
        `;
    }
    html += '</ul>';
    
    cartItemsEl.innerHTML = html;
    if (cartTotalEl) cartTotalEl.textContent = '$' + cart.total.toFixed(2);
    
    // Update hidden items field
    const hiddenItems = document.getElementById('hidden-items');
    if (hiddenItems) {
        hiddenItems.value = JSON.stringify(cart.items.reduce((acc, item) => {
            acc[item.id] = item.quantity;
            return acc;
        }, {}));
    }
}

// Show toast notification
function showToast(message) {
    let toast = document.getElementById('toast');
    if (!toast) {
        toast = document.createElement('div');
        toast.id = 'toast';
        toast.className = 'toast';
        document.body.appendChild(toast);
    }
    toast.textContent = message;
    toast.classList.add('show');
    setTimeout(() => toast.classList.remove('show'), 3000);
}

// Escape HTML
function escapeHtml(text) {
    const div = document.createElement('div');
    div.textContent = text;
    return div.innerHTML;
}

// Initialize
document.addEventListener('DOMContentLoaded', function() {
    loadCart();
    
    // Add click handlers to "Add to Cart" buttons
    document.addEventListener('click', function(e) {
        if (e.target.classList.contains('btn-add-cart')) {
            e.preventDefault();
            const productId = e.target.dataset.productId;
            const productName = e.target.dataset.productName;
            const price = e.target.dataset.price;
            addItem(productId, productName, price);
        }
    });
    
    // Form submission handlers
    const orderForm = document.getElementById('order-form');
    if (orderForm) {
        orderForm.addEventListener('submit', function(e) {
            if (cart.items.length === 0) {
                e.preventDefault();
                showToast('Please add items to your cart first');
                return false;
            }
        });
    }
    
    // Status update handlers
    document.addEventListener('change', function(e) {
        if (e.target.classList.contains('status-select')) {
            const orderCard = e.target.closest('.order-card');
            if (orderCard) {
                const form = orderCard.querySelector('.status-form');
                if (form) {
                    form.submit();
                }
            }
        }
    });
});
