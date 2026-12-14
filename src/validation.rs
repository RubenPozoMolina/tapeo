//! Input validation and HTML escaping

pub fn escape_html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

pub fn escape_csv(s: &str) -> String {
    if s.contains(',') || s.contains('"') || s.contains('\n') {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

#[derive(Debug)]
pub struct ValidationResult {
    pub valid: bool,
    pub errors: Vec<String>,
}

impl ValidationResult {
    pub fn is_ok(&self) -> bool {
        self.valid
    }

    pub fn is_err(&self) -> bool {
        !self.valid
    }
}

pub fn validate_order_input(customer_name: &str, phone: &str, pickup_time: &str, items: &str) -> ValidationResult {
    let mut errors = Vec::new();

    if customer_name.trim().is_empty() {
        errors.push("Customer name is required".to_string());
    }

    if phone.trim().is_empty() {
        errors.push("Phone number is required".to_string());
    }

    if pickup_time.trim().is_empty() {
        errors.push("Pickup time is required".to_string());
    }

    // Validate items JSON
    if items.trim() == "{}" || items.trim().is_empty() {
        errors.push("Please add items to your cart".to_string());
    }

    ValidationResult {
        valid: errors.is_empty(),
        errors,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_escape_html() {
        assert_eq!(escape_html("hello & welcome"), "hello &amp; welcome");
        assert_eq!(escape_html("<script>"), "&lt;script&gt;");
    }

    #[test]
    fn test_escape_csv() {
        assert_eq!(escape_csv("hello"), "hello");
        assert_eq!(escape_csv("hello, world"), "\"hello, world\"");
    }
}
