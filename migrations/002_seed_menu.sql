-- Sample menu data. Idempotent: only inserts when the menu is empty.

INSERT INTO categories (name, description, display_order)
SELECT v.name, v.description, v.ord
FROM (VALUES
    ('Starters', 'Small plates to share while you wait.', 1),
    ('Tapas', 'Classic Spanish small plates, made fresh daily.', 2),
    ('Mains', 'Hearty plates for a proper meal.', 3),
    ('Desserts', 'Sweet endings.', 4),
    ('Drinks', 'Cold and hot drinks.', 5)
) AS v(name, description, ord)
WHERE NOT EXISTS (SELECT 1 FROM categories);

INSERT INTO products (category_id, name, description, unit_cost, sale_price, available, display_order)
SELECT c.id, v.name, v.description, v.unit_cost, v.sale_price, v.available, v.ord
FROM (VALUES
    ('Starters', 'Croquetas de jamón', 'Six crispy croquettes of creamy Ibérico ham.', 1.10, 4.50, TRUE, 1),
    ('Starters', 'Pan con tomate', 'Grilled country bread rubbed with tomato and olive oil.', 0.40, 2.50, TRUE, 2),
    ('Starters', 'Ensaladilla rusa', 'Classic Russian salad with homemade mayonnaise.', 1.30, 4.80, TRUE, 3),
    ('Tapas', 'Patatas bravas', 'Potato cubes with spicy bravas sauce and alioli.', 0.70, 3.90, TRUE, 1),
    ('Tapas', 'Gambas al ajillo', 'Sautéed garlic prawns sizzling in olive oil.', 3.20, 8.50, TRUE, 2),
    ('Tapas', 'Tortilla española', 'Fluffy Spanish omelette with caramelised onion.', 0.80, 3.50, TRUE, 3),
    ('Mains', 'Boquerones en vinagre', 'White anchovies marinated in vinegar and parsley.', 1.60, 5.50, TRUE, 1),
    ('Mains', 'Chop suey tapeo', 'Our signature mixta plate: chorizo, prawn and potato.', 2.90, 9.90, TRUE, 2),
    ('Mains', 'Bonduela tapeeña', 'House specialty of the day, ask the counter.', 2.10, 7.50, FALSE, 3),
    ('Desserts', 'Flan de huevo', 'Traditional egg custard with caramel.', 0.60, 3.20, TRUE, 1),
    ('Desserts', 'Churros con chocolate', 'Freshly fried churros with thick hot chocolate.', 0.90, 4.20, TRUE, 2),
    ('Drinks', 'Sangría (glass)', 'House red wine sangría with fresh fruit.', 1.20, 3.80, TRUE, 1),
    ('Drinks', 'Coca-Cola', 'Cold 33cl can.', 0.45, 2.00, TRUE, 2),
    ('Drinks', 'Agua mineral', 'Mineral water 50cl.', 0.20, 1.50, TRUE, 3),
    ('Drinks', 'Café con leche', 'Barista-style milk coffee.', 0.30, 1.80, TRUE, 4)
) AS v(category, name, description, unit_cost, sale_price, available, ord)
JOIN categories c ON c.name = v.category
WHERE NOT EXISTS (SELECT 1 FROM products);