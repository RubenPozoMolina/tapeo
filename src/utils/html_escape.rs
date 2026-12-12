//! HTML escaping utilities to prevent XSS attacks.
//!
//! All user-supplied data that is rendered in HTML must be escaped using these functions.

/// Escape HTML special characters in a string.
/// 
/// This converts:
/// - `&` → `&amp;`
/// - `<` → `&lt;`
/// - `>` → `&gt;`
/// - `"` → `&quot;`
/// - `'` → `&#x27;`
/// 
/// # Examples
/// 
/// ```
/// let input = "<script>alert('xss')</script>";
/// let escaped = html_escape(input);
/// assert_eq!(escaped, "&lt;script&gt;alert(&#x27;xss&#x27;)&lt;/script&gt;");
/// ```
pub fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#x27;")
}

/// Escape a string for use in HTML attribute values.
///
/// Similar to `html_escape` but specifically intended for attribute values.
pub fn escape_attribute_value(s: &str) -> String {
    html_escape(s)
}

/// Escape a string for use in JavaScript string literals.
///
/// This escapes characters that could break out of a JavaScript string.
pub fn escape_js_string(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('\'', "\\'")
        .replace('\"', "\\\"")
        .replace('\n', "\\n")
        .replace('\r', "\\r")
        .replace('\t', "\\t")
}

/// Escape a string for use in a URL parameter value.
///
/// Uses percent-encoding for special characters.
pub fn escape_url_param(s: &str) -> String {
    urlencoding::encode(s).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_html_escape_xss_attack() {
        let input = "<script>alert('XSS')</script>";
        let escaped = html_escape(input);
        assert!(!escaped.contains("<script>"));
        assert!(escaped.contains("&lt;script&gt;"));
    }

    #[test]
    fn test_html_escape_special_chars() {
        let input = "Tom & Jerry <cats> \"funny\"";
        let escaped = html_escape(input);
        assert_eq!(escaped, "Tom &amp; Jerry &lt;cats&gt; &quot;funny&quot;");
    }

    #[test]
    fn test_js_string_escape() {
        let input = "It's a \"test\" with\nnewlines";
        let escaped = escape_js_string(input);
        assert_eq!(escaped, "It\\'s a \\\"test\\\" with\\nnewlines");
    }

    #[test]
    fn test_escape_url_param() {
        let input = "hello world!";
        let escaped = escape_url_param(input);
        assert!(escaped.contains("hello%20world"));
    }

    #[test]
    fn test_html_escape_no_panic_on_empty() {
        let result = html_escape("");
        assert_eq!(result, "");
    }
}

mod urlencoding {
    //! Simple URL encoding implementation to avoid adding a heavy dependency.

    pub fn encode(s: &str) -> String {
        // Simple percent-encoding implementation
        let mut result = String::new();
        for c in s.chars() {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '~') {
                result.push(c);
            } else {
                for byte in c.to_string().as_bytes() {
                    result.push('%');
                    result.push(HEX_CHARS[(byte >> 4) as usize] as char);
                    result.push(HEX_CHARS[(*byte & 0x0F) as usize] as char);
                }
            }
        }
        result
    }

    const HEX_CHARS: &[u8] = b"0123456789ABCDEF";
}
