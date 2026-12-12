-- Migration 002: Seed data
-- Creates admin user and sample menu data

-- Insert sample categories
INSERT INTO categories (id, name, description, sort_order) VALUES
    ('a1b2c3d4-e5f6-7890-abcd-ef1234567890', 'Appetizers', 'Starters and small bites', 1),
    ('b2c3d4e5-f6a7-8901-bcde-f12345678901', 'Main Courses', 'Hearty main dishes', 2),
    ('c3d4e5f6-a7b8-9012-cdef-123456789012', 'Sides', 'Additional sides', 3),
    ('d4e5f6a7-b8c9-0123-def0-234567890123', 'Drinks', 'Beverages', 4),
    ('e5f6a7b8-c9d0-1234-ef01-345678901234', 'Desserts', 'Sweet treats', 5)
ON CONFLICT (id) DO NOTHING;

-- Insert sample products
INSERT INTO products (id, category_id, name, description, price, cost, available, sort_order) VALUES
    -- Appetizers
    ('f1a2b3c4-d5e6-7890-abcd-111111111111', 'a1b2c3d4-e5f6-7890-abcd-ef1234567890', 'Chicken Wings', 'Spicy buffalo wings with ranch dip', 8.99, 3.50, true, 1),
    ('f2b3c4d5-e6f7-8901-bcde-222222222222', 'a1b2c3d4-e5f6-7890-abcd-ef1234567890', 'Spring Rolls', 'Vegetable spring rolls with sweet chili sauce', 6.99, 2.20, true, 2),
    ('f3c4d5e6-f7a8-9012-cdef-333333333333', 'a1b2c3d4-e5f6-7890-abcd-ef1234567890', 'Garlic Bread', 'Toasted bread with garlic butter', 4.99, 1.50, true, 3),
    
    -- Main Courses
    ('e1a2b3c4-d5e6-7890-abcd-444444444444', 'b2c3d4e5-f6a7-8901-bcde-f12345678901', 'Classic Burger', 'Beef patty with lettuce, tomato, and cheese', 12.99, 5.00, true, 1),
    ('e2b3c4d5-e6f7-8901-bcde-555555555555', 'b2c3d4e5-f6a7-8901-bcde-f12345678901', 'Grilled Chicken Sandwich', 'Marinated chicken breast with avocado', 13.99, 5.50, true, 2),
    ('e3c4d5e6-f7a8-9012-cdef-666666666666', 'b2c3d4e5-f6a7-8901-bcde-f12345678901', 'Pasta Carbonara', 'Creamy pasta with bacon and parmesan', 14.99, 6.00, true, 3),
    ('e4d5e6f7-a8b9-0123-def0-777777777777', 'b2c3d4e5-f6a7-8901-bcde-f12345678901', 'Veggie Burrito', 'Black beans, rice, cheese, and guacamole', 11.99, 4.50, true, 4),
    
    -- Sides
    ('d1a2b3c4-d5e6-7890-abcd-888888888888', 'c3d4e5f6-a7b8-9012-cdef-123456789012', 'French Fries', 'Crispy golden fries with salt', 3.99, 1.00, true, 1),
    ('d2b3c4d5-e6f7-8901-bcde-999999999999', 'c3d4e5f6-a7b8-9012-cdef-123456789012', 'Onion Rings', 'Beer-battered onion rings', 4.99, 1.50, true, 2),
    ('d3c4d5e6-f7a8-9012-cdef-aaaaaaaaaaaa', 'c3d4e5f6-a7b8-9012-cdef-123456789012', 'Coleslaw', 'Creamy cabbage slaw', 2.99, 0.80, true, 3),
    
    -- Drinks
    ('c1a2b3c4-d5e6-7890-abcd-bbbbbbbbbbbb', 'd4e5f6a7-b8c9-0123-def0-234567890123', 'Soft Drink', 'Cola, lemon-lime, or orange', 2.49, 0.60, true, 1),
    ('c2b3c4d5-e6f7-8901-bcde-cccccccccccc', 'd4e5f6a7-b8c9-0123-def0-234567890123', 'Iced Tea', 'Freshly brewed iced tea', 2.99, 0.70, true, 2),
    ('c3c4d5e6-f7a8-9012-cdef-dddddddddddd', 'd4e5f6a7-b8c9-0123-def0-234567890123', 'Mineral Water', '500ml bottle', 1.99, 0.40, true, 3),
    
    -- Desserts
    ('b1a2b3c4-d5e6-7890-abcd-eeeeeeeeeeee', 'e5f6a7b8-c9d0-1234-ef01-345678901234', 'Chocolate Cake', 'Rich chocolate layer cake', 5.99, 2.00, true, 1),
    ('b2b3c4d5-e6f7-8901-bcde-ffffffffffff', 'e5f6a7b8-c9d0-1234-ef01-345678901234', 'Ice Cream', 'Vanilla, chocolate, or strawberry', 4.49, 1.20, true, 2)
ON CONFLICT (id) DO NOTHING;

-- Note: Admin user will be created by the application startup code
-- using the ADMIN_USERNAME and ADMIN_PASSWORD environment variables

INSERT INTO migrations (version, name) VALUES (2, '002_seed_data.sql');
