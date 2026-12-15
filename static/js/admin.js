// Tapeo - Admin Scripts
// Handles admin dashboard, orders, and reports

(function() {
    'use strict';
    
    // =========================================
    // API Endpoints
    // =========================================
    
    const API = {
        orders: '/api/orders',
        ordersStatus: '/admin/update-status',
        reports: '/api/reports',
        products: '/api/products',
        categories: '/api/categories'
    };
    
    // =========================================
    // Sidebar Toggle (Mobile)
    // =========================================
    
    function setupSidebar() {
        const sidebar = document.getElementById('admin-sidebar');
        const sidebarTrigger = document.getElementById('sidebar-trigger');
        const sidebarToggle = document.getElementById('sidebar-toggle');
        
        if (sidebarTrigger && sidebar) {
            sidebarTrigger.addEventListener('click', function() {
                sidebar.classList.toggle('open');
            });
        }
        
        // Close sidebar when clicking overlay on mobile
        document.addEventListener('click', function(e) {
            if (window.innerWidth <= 1024) {
                if (sidebar && sidebar.classList.contains('open') && 
                    !sidebar.contains(e.target) && !sidebarTrigger.contains(e.target)) {
                    sidebar.classList.remove('open');
                }
            }
        });
    }
    
    // =========================================
    // Dashboard Data Loading
    // =========================================
    
    function loadDashboardData() {
        // This would fetch real data from API
        // For now, use placeholder functionality
        
        const today = loadDashboardForPeriod('today');
        updateKPICards(today);
        loadRecentOrders();
    }
    
    function loadDashboardForPeriod(period) {
        // Placeholder - would fetch from API
        return {
            orders: 0,
            revenue: 0,
            cost: 0,
            margin: 0
        };
    }
    
    function updateKPICards(data) {
        const fields = [
            { id: 'kpi-orders', value: data.orders },
            { id: 'kpi-revenue', value: formatMoney(data.revenue), isMoney: true },
            { id: 'kpi-cost', value: formatMoney(data.cost), isMoney: true },
            { id: 'kpi-margin', value: formatMoney(data.margin), isMoney: true }
        ];
        
        fields.forEach(field => {
            const element = document.getElementById(field.id);
            if (element) {
                element.textContent = field.value;
            }
        });
        
        // Set current date
        const dateElement = document.getElementById('current-date');
        if (dateElement) {
            const now = new Date();
            dateElement.textContent = now.toLocaleDateString('en-US', { 
                weekday: 'long', 
                year: 'numeric', 
                month: 'long', 
                day: 'numeric' 
            });
        }
    }
    
    // =========================================
    // Orders Management
    // =========================================
    
    function loadRecentOrders() {
        const container = document.getElementById('recent-orders');
        if (!container) return;
        
        // Placeholder orders data
        const orders = [
            {
                number: 'TAPEO-20240115-0001',
                customer: 'John Doe',
                phone: '555-1234',
                pickupTime: '12:30 PM',
                status: 'preparing',
                total: 25.99
            },
            {
                number: 'TAPEO-20240115-0002',
                customer: 'Jane Smith',
                phone: '555-5678',
                pickupTime: '1:00 PM',
                status: 'ready',
                total: 32.50
            }
        ];
        
        container.innerHTML = renderOrdersTable(orders);
    }
    
    function renderOrdersTable(orders) {
        if (!orders || orders.length === 0) {
            return `<div class="empty-state"><p>No recent orders</p></div>`;
        }
        
        let html = `
            <table class="data-table">
                <thead>
                    <tr>
                        <th>Order #</th>
                        <th>Customer</th>
                        <th>Phone</th>
                        <th>Pickup Time</th>
                        <th>Total</th>
                        <th>Status</th>
                        <th>Actions</th>
                    </tr>
                </thead>
                <tbody>
        `;
        
        orders.forEach(order => {
            html += `
                <tr>
                    <td>${order.number}</td>
                    <td>${escapeHtml(order.customer)}</td>
                    <td>${order.phone}</td>
                    <td>${order.pickupTime}</td>
                    <td>${formatMoney(order.total)}</td>
                    <td><span class="badge-status badge-status-${order.status}">${formatCap(order.status)}</span></td>
                    <td>
                        <select class="status-select" onchange="updateOrderStatus('${order.number}', this.value)">
                            <option value="received" ${order.status === 'received' ? 'selected' : ''}>Received</option>
                            <option value="preparing" ${order.status === 'preparing' ? 'selected' : ''}>Preparing</option>
                            <option value="ready" ${order.status === 'ready' ? 'selected' : ''}>Ready</option>
                            <option value="delivered" ${order.status === 'delivered' ? 'selected' : ''}>Delivered</option>
                            <option value="cancelled" ${order.status === 'cancelled' ? 'selected' : ''}>Cancelled</option>
                        </select>
                    </td>
                </tr>
            `;
        });
        
        html += '</tbody></table>';
        return html;
    }
    
    function updateOrderStatus(orderNumber, newStatus) {
        // Placeholder - would make actual API call
        console.log('Updating order', orderNumber, 'to', newStatus);
        
        showNotification('Order status updated', 'success');
    }
    
    // =========================================
    // Full Orders List
    // =========================================
    
    function loadOrdersList() {
        const container = document.getElementById('orders-table-body');
        if (!container) return;
        
        // Placeholder orders data
        const orders = [
            {
                number: 'TAPEO-20240115-0001',
                customer: 'John Doe',
                phone: '555-1234',
                pickupTime: '2024-01-15 12:30',
                total: 25.99,
                status: 'preparing'
            },
            {
                number: 'TAPEO-20240115-0002',
                customer: 'Jane Smith',
                phone: '555-5678',
                pickupTime: '2024-01-15 13:00',
                total: 32.50,
                status: 'ready'
            },
            {
                number: 'TAPEO-20240115-0003',
                customer: 'Bob Johnson',
                phone: '555-9999',
                pickupTime: '2024-01-15 13:30',
                total: 18.75,
                status: 'received'
            }
        ];
        
        let html = '';
        orders.forEach(order => {
            html += `
                <tr>
                    <td>${order.number}</td>
                    <td>${escapeHtml(order.customer)}</td>
                    <td>${order.phone}</td>
                    <td>${formatPickupTime(order.pickupTime)}</td>
                    <td>${formatMoney(order.total)}</td>
                    <td><span class="badge-status badge-status-${order.status}">${formatCap(order.status)}</span></td>
                    <td>
                        <select class="status-select" onchange="updateOrderStatusFromList('${order.number}', this.value)">
                            <option value="received" ${order.status === 'received' ? 'selected' : ''}>Received</option>
                            <option value="preparing" ${order.status === 'preparing' ? 'selected' : ''}>Preparing</option>
                            <option value="ready" ${order.status === 'ready' ? 'selected' : ''}>Ready</option>
                            <option value="delivered" ${order.status === 'delivered' ? 'selected' : ''}>Delivered</option>
                            <option value="cancelled" ${order.status === 'cancelled' ? 'selected' : ''}>Cancelled</option>
                        </select>
                    </td>
                </tr>
            `;
        });
        
        container.innerHTML = html;
    }
    
    function updateOrderStatusFromList(orderNumber, newStatus) {
        console.log('Updating order', orderNumber, 'to', newStatus);
        showNotification('Order status updated', 'success');
    }
    
    // =========================================
    // Reports
    // =========================================
    
    function setupReports() {
        const startDate = document.getElementById('start-date');
        const endDate = document.getElementById('end-date');
        
        if (startDate && endDate) {
            const now = new Date();
            const today = now.toISOString().split('T')[0];
            const sevenDaysAgo = new Date(now.getTime() - 7 * 24 * 60 * 60 * 1000);
            const thirtyDaysAgo = new Date(now.getTime() - 30 * 24 * 60 * 60 * 1000);
            
            startDate.value = today;
            endDate.value = today;
            
            // Set maximum date to today
            endDate.max = today;
            startDate.max = today;
        }
        
        // Quick range buttons
        document.querySelectorAll('.quick-range').forEach(btn => {
            btn.addEventListener('click', function() {
                const days = parseInt(this.getAttribute('data-days'));
                applyQuickRange(days);
            });
        });
        
        // Generate report button
        const generateBtn = document.getElementById('generate-report');
        if (generateBtn) {
            generateBtn.addEventListener('click', loadReport);
        }
    }
    
    function applyQuickRange(days) {
        const startDate = document.getElementById('start-date');
        const endDate = document.getElementById('end-date');
        
        if (startDate && endDate) {
            const now = new Date();
            const pastDate = new Date(now.getTime() - days * 24 * 60 * 60 * 1000);
            
            startDate.value = pastDate.toISOString().split('T')[0];
            endDate.value = now.toISOString().split('T')[0];
            
            loadReport();
        }
    }
    
    function loadReport() {
        const startDate = document.getElementById('start-date');
        const endDate = document.getElementById('end-date');
        
        if (!startDate || !endDate) return;
        
        const range = `${startDate.value} to ${endDate.value}`;
        console.log('Loading report for range:', range);
        
        // Placeholder - would fetch from API
        updateReportUI(getSampleReportData());
    }
    
    function getSampleReportData() {
        return {
            summary: {
                orders: 142,
                revenue: 1234.56,
                cost: 567.89,
                margin: 666.67,
                avgOrder: 8.69,
                marginPct: 54.0
            },
            daily: [
                { date: '2024-01-15', revenue: 456.78 },
                { date: '2024-01-14', revenue: 389.45 },
                { date: '2024-01-13', revenue: 388.33 }
            ],
            products: [
                { name: 'Pepperoni Pizza', qty: 25, revenue: 374.75, cost: 125.00, margin: 249.75 },
                { name: 'Classic Burger', qty: 40, revenue: 359.60, cost: 140.00, margin: 219.60 },
                { name: 'Caesar Salad', qty: 18, revenue: 179.82, cost: 63.00, margin: 116.82 }
            ]
        };
    }
    
    function updateReportUI(data) {
        // Update summary cards
        const summaryFields = [
            { id: 'report-orders', value: data.summary.orders },
            { id: 'report-revenue', value: formatMoney(data.summary.revenue), isMoney: true },
            { id: 'report-cost', value: formatMoney(data.summary.cost), isMoney: true },
            { id: 'report-margin', value: formatMoney(data.summary.margin), isMoney: true },
            { id: 'report-avg-order', value: formatMoney(data.summary.avgOrder), isMoney: true },
            { id: 'report-margin-pct', value: data.summary.marginPct.toFixed(1) + '%' }
        ];
        
        summaryFields.forEach(field => {
            const el = document.getElementById(field.id);
            if (el) el.textContent = field.value;
        });
        
        // Update product report table
        const tbody = document.getElementById('product-report-body');
        if (tbody && data.products) {
            tbody.innerHTML = data.products.map(p => `
                <tr>
                    <td>${escapeHtml(p.name)}</td>
                    <td>${p.qty}</td>
                    <td>${formatMoney(p.revenue)}</td>
                    <td>${formatMoney(p.cost)}</td>
                    <td class="margin-value">${formatMoney(p.margin)}</td>
                </tr>
            `).join('');
        }
        
        // Update chart
        updateDailyChart(data.daily);
    }
    
    function updateDailyChart(dailyData) {
        const chart = document.getElementById('daily-chart');
        if (!chart || !dailyData || dailyData.length === 0) return;
        
        const width = chart.clientWidth || 400;
        const height = 200;
        const barWidth = (width - 60) / dailyData.length - 10;
        const maxRevenue = Math.max(...dailyData.map(d => d.revenue));
        
        let svg = '';
        dailyData.forEach((day, i) => {
            const barHeight = (day.revenue / maxRevenue) * (height - 40);
            const x = 50 + i * (barWidth + 10);
            const y = height - barHeight - 30;
            
            svg += `<rect x="${x}" y="${y}" width="${barWidth}" height="${barHeight}" 
                    fill="var(--color-brand)" rx="4"/>`;
            svg += `<text x="${x + barWidth/2}" y="${y - 5}" text-anchor="middle" 
                     font-size="10" fill="var(--color-text-muted)">
                    ${day.revenue.toFixed(0)}</text>`;
            svg += `<text x="${x + barWidth/2}" y="${height - 10}" text-anchor="middle" 
                     font-size="9" fill="var(--color-text-muted)">
                    ${day.date.slice(5)}${day.date.slice(8)}/${day.date.slice(8)}</text>`;
        });
        
        chart.innerHTML = svg;
    }
    
    function setupProductReports() {
        const tbody = document.getElementById('product-table-body');
        if (!tbody) return;
        
        const products = [
            { name: 'Classic Burger', category: 'Burgers', qty: 45, revenue: 404.55, cost: 157.50, margin: 247.05 },
            { name: 'Cheese Burger', category: 'Burgers', qty: 30, revenue: 299.70, cost: 114.00, margin: 185.70 },
            { name: 'Pepperoni Pizza', category: 'Pizzas', qty: 50, revenue: 749.50, cost: 250.00, margin: 499.50 }
        ];
        
        tbody.innerHTML = products.map(p => {
            const marginPct = ((p.margin / p.revenue) * 100).toFixed(1);
            return `
                <tr>
                    <td>${escapeHtml(p.name)}</td>
                    <td>${escapeHtml(p.category)}</td>
                    <td>${p.qty}</td>
                    <td>${formatMoney(p.revenue)}</td>
                    <td>${formatMoney(p.cost)}</td>
                    <td>${formatMoney(p.margin)}</td>
                    <td>${marginPct}%</td>
                </tr>
            `;
        }).join('');
    }
    
    // =========================================
    // Utilities
    // =========================================
    
    function formatMoney(amount) {
        return '$' + parseFloat(amount).toFixed(2);
    }
    
    function formatPickupTime(isoString) {
        try {
            const date = new Date(isoString);
            return date.toLocaleTimeString('en-US', { 
                hour: 'numeric', 
                minute: '2-digit',
                hour12: true 
            });
        } catch (e) {
            return isoString;
        }
    }
    
    function formatCap(str) {
        if (!str) return '';
        return str.charAt(0).toUpperCase() + str.slice(1);
    }
    
    function escapeHtml(text) {
        if (!text) return '';
        const div = document.createElement('div');
        div.textContent = text;
        return div.innerHTML;
    }
    
    function showNotification(message, type = 'success') {
        const notification = document.createElement('div');
        notification.className = `toast toast-${type}`;
        notification.textContent = message;
        notification.style.cssText = `
            position: fixed;
            top: 20px;
            right: 20px;
            background: ${type === 'success' ? 'var(--color-success)' : 'var(--color-error)'};
            color: white;
            padding: 16px 24px;
            border-radius: 8px;
            font-weight: 500;
            z-index: 10000;
            box-shadow: var(--shadow-lg);
        `;
        
        document.body.appendChild(notification);
        
        setTimeout(() => {
            notification.remove();
        }, 3000);
    }
    
    // =========================================
    // Initialize
    // =========================================
    
    document.addEventListener('DOMContentLoaded', function() {
        setupSidebar();
        
        // Load dashboard data if on dashboard
        if (document.getElementById('kpi-orders')) {
            loadDashboardData();
        }
        
        // Load orders if on orders page
        if (document.getElementById('orders-table-body')) {
            loadOrdersList();
        }
        
        // Setup reports if on reports page
        if (document.getElementById('start-date')) {
            setupReports();
            loadReport();
        }
        
        // Setup product reports if on product reports page
        if (document.getElementById('product-table-body')) {
            setupProductReports();
        }
    });
    
    // =========================================
    // Expose to global scope
    // =========================================
    
    window.Admin = {
        loadDashboardData: loadDashboardData,
        loadOrdersList: loadOrdersList,
        loadReport: loadReport,
        updateOrderStatus: updateOrderStatus
    };
    
})();
