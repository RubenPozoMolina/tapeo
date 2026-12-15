-- Migration 003: Seed menu data

-- Insert categories
INSERT INTO categories (id, name, sort_order) VALUES
    (1, 'Burgers', 1),
    (2, 'Pizzas', 2),
    (3, 'Salads', 3),
    (4, 'Asian', 4),
    (5, 'Desserts', 5),
    (6, 'Beverages', 6)
ON CONFLICT (id) DO NOTHING;

-- Insert products
INSERT INTO products (id, category_id, name, description, price, cost, available, sort_order) VALUES
    (1, 1, 'Classic Burger', 'Juicy beef patty with lettuce, tomato and special sauce', 8.99, 3.50, true, 1),
    (2, 1, 'Cheese Burger', 'Classic burger with extra cheddar cheese', 9.99, 3.80, true, 2),
    (3, 1, 'Chicken Burger', 'Grilled chicken breast with avocado and mayo', 9.49, 3.60, true, 3),
    (4, 2, 'Cheese Pizza', 'Classic mozzarella and tomato sauce', 12.99, 4.50, true, 1),
    (5, 2, 'Pepperoni Pizza', 'Loaded with pepperoni and extra cheese', 14.99, 5.00, true, 2),
    (6, 2, 'Veggie Pizza', 'Fresh vegetables with goat cheese', 13.99, 4.80, true, 3),
    (7, 3, 'Caesar Salad', 'Crisp romaine, parmesan, croutons, caesar dressing', 9.99, 3.50, true, 1),
    (8, 3, 'Greek Salad', 'Olives, feta, cucumber, tomato, oregano', 10.99, 3.80, true, 2),
    (9, 3, 'Caesar Chicken Salad', 'Caesar salad topped with grilled chicken', 12.99, 4.20, true, 3),
    (10, 4, 'Pad Thai', 'Rice noodles with shrimp, peanuts and tamarind sauce', 11.99, 4.00, true, 1),
    (11, 4, 'Thai Green Curry', 'Coconut curry with vegetables and jasmine rice', 12.99, 4.50, true, 2),
    (12, 4, 'Sushi Combo', 'Assorted nigiri and maki rolls', 15.99, 6.00, true, 3),
    (13, 5, 'Chocolate Cake', 'Rich chocolate layer cake with ganache', 6.99, 2.50, true, 1),
    (14, 5, 'Tiramisu', 'Coffee-flavored Italian dessert with mascarpone', 7.99, 2.80, true, 2),
    (15, 5, 'Cheesecake', 'New York style with berry compote', 7.49, 2.60, true, 3),
    (16, 6, 'Cola', 'Classic soft drink', 2.99, 1.00, true, 1),
    (17, 6, 'Orange Juice', 'Fresh squeezed orange juice', 3.99, 1.50, true, 2),
    (18, 6, 'Sparkling Water', 'Premium sparkling mineral water', 2.49, 0.80, true, 3)
ON CONFLICT (id) DO UPDATE SET
    name = EXCLUDED.name,
    description = EXCLUDED.description,
    price = EXCLUDED.price,
    cost = EXCLUDED.cost,
    available = EXCLUDED.available;
