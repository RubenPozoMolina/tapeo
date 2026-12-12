-- Sample menu data for Tapeo
-- This provides initial categories and products for demonstration

-- Insert product categories
INSERT INTO categories (name, description, display_order) VALUES
    ('Burgers', 'Delicious handmade burgers', 1),
    ('Sides', 'Perfect accompaniments', 2),
    ('Salads', 'Fresh and healthy options', 3),
    ('Beverages', 'Cold drinks to wash it all down', 4),
    ('Desserts', 'Sweet endings', 5);

-- Insert burgers
INSERT INTO products (category_id, name, description, unit_cost, sale_price, available, display_order) VALUES
    (1, 'Classic Burger', '100% beef patty with lettuce, tomato, onion, and house sauce', 350, 799, TRUE, 1),
    (1, 'Cheeseburger', 'Classic burger with melted cheddar cheese', 380, 849, TRUE, 2),
    (1, 'Bacon Burger', 'Classic burger topped with crispy bacon', 420, 949, TRUE, 3),
    (1, 'Chicken Burger', 'Grilled chicken breast with mayo and lettuce', 400, 899, TRUE, 4),
    (1, 'Veggie Burger', 'Plant-based patty with all the fixings', 380, 849, TRUE, 5);

-- Insert sides
INSERT INTO products (category_id, name, description, unit_cost, sale_price, available, display_order) VALUES
    (2, 'French Fries', 'Crispy golden fries with salt', 150, 349, TRUE, 1),
    (2, 'Onion Rings', 'Beer-battered crispy onion rings', 180, 399, TRUE, 2),
    (2, 'Mozzarella Sticks', 'Breaded mozzarella with marinara sauce', 200, 449, TRUE, 3);

-- Insert salads
INSERT INTO products (category_id, name, description, unit_cost, sale_price, available, display_order) VALUES
    (3, 'Caesar Salad', 'Romaine lettuce, parmesan, croutons, Caesar dressing', 250, 549, TRUE, 1),
    (3, 'Greek Salad', 'Fresh vegetables with feta and olives', 280, 599, TRUE, 2),
    (3, 'Cobb Salad', 'Chicken, bacon, egg, avocado, blue cheese', 350, 749, TRUE, 3);

-- Insert beverages
INSERT INTO products (category_id, name, description, unit_cost, sale_price, available, display_order) VALUES
    (4, 'Cola', 'Classic cola soft drink', 30, 149, TRUE, 1),
    (4, 'Diet Cola', 'Sugar-free cola', 30, 149, TRUE, 2),
    (4, 'Lemonade', 'Freshly squeezed lemonade', 50, 199, TRUE, 3),
    (4, 'Iced Tea', 'Unsweetened iced tea', 35, 149, TRUE, 4);

-- Insert desserts
INSERT INTO products (category_id, name, description, unit_cost, sale_price, available, display_order) VALUES
    (5, 'Chocolate Brownie', 'Rich chocolate brownie with vanilla ice cream', 180, 449, TRUE, 1),
    (5, 'Cheesecake', 'New York style cheesecake', 200, 499, TRUE, 2),
    (5, 'Apple Pie', 'Warm apple pie with cinnamon ice cream', 220, 549, TRUE, 3);

-- Mark a product as unavailable (for demonstration)
UPDATE products SET available = FALSE WHERE name = 'Mozzarella Sticks';
