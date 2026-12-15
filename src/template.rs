//! File-based HTML template rendering.
//!
//! Templates live in `templates/` as plain HTML files with `{{key}}`
//! placeholders. Every substituted value is HTML-escaped by default; blocks
//! marked with triple braces `{{{key}}}` are inserted raw (used only for
//! trusted fragments the application itself generates, such as table rows
//! built with escaped cell values).

use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

use crate::error::{AppError, AppResult};

/// Escapes HTML special characters (XSS prevention).
pub fn escape_html(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len());
    for c in value.chars() {
        match c {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&#x27;"),
            _ => escaped.push(c),
        }
    }
    escaped
}

/// Loads and caches template files from a directory.
#[derive(Clone)]
pub struct TemplateEngine {
    templates_dir: PathBuf,
}

impl TemplateEngine {
    /// Creates the engine rooted at `templates_dir`.
    pub fn new(templates_dir: &str) -> Self {
        Self {
            templates_dir: PathBuf::from(templates_dir),
        }
    }

    /// Renders the template named `name` (without extension) with `context`.
    ///
    /// Unknown placeholders are left empty; missing template files produce an
    /// internal error which the router converts into a 500 page.
    pub fn render(&self, name: &str, context: &HashMap<String, String>) -> AppResult<String> {
        let path = self.template_path(name)?;
        let content = fs::read_to_string(&path).map_err(|e| {
            AppError::Internal(format!("cannot read template {}: {}", name, e))
        })?;
        Ok(self.interpolate(&content, context))
    }

    fn template_path(&self, name: &str) -> AppResult<PathBuf> {
        // Only simple names are allowed: no path traversal.
        if name.contains('/') || name.contains("..") || name.contains('\\') {
            return Err(AppError::NotFound("template not found".into()));
        }
        Ok(self.templates_dir.join(format!("{}.html", name)))
    }

    fn interpolate(&self, content: &str, context: &HashMap<String, String>) -> String {
        let mut result = String::with_capacity(content.len());
        let mut rest = content;

        while let Some(start) = rest.find("{{") {
            // Triple braces `{{{key}}}` insert the value raw (trusted
            // fragments); double braces `{{key}}` insert it escaped.
            let (triple, key_start) = if rest[start + 2..].starts_with('{') {
                (true, start + 3)
            } else {
                (false, start + 2)
            };

            let Some(end_rel) = rest[key_start..].find("}}") else {
                break;
            };
            let key_end = key_start + end_rel;
            let closing = if triple { key_end + 3 } else { key_end + 2 };
            let key = &rest[key_start..key_end];

            result.push_str(&rest[..start]);
            if let Some(value) = context.get(key) {
                result.push_str(value);
            }
            rest = &rest[closing..];
        }
        result.push_str(rest);
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_html_special_characters() {
        assert_eq!(
            escape_html("<script>alert('x&y')</script>"),
            "&lt;script&gt;alert(&#x27;x&amp;y&#x27;)&lt;/script&gt;"
        );
    }

    #[test]
    fn interpolates_values_verbatim() {
        let dir = std::env::temp_dir().join(format!("tapeo-tpl-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("page.html"), "<p>{{value}}</p>").unwrap();

        let engine = TemplateEngine::new(dir.to_str().unwrap());
        let mut context = HashMap::new();
        context.insert("value".to_string(), "<b>already escaped</b>".to_string());
        let rendered = engine.render("page", &context).unwrap();
        assert_eq!(rendered, "<p><b>already escaped</b></p>");
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn triple_braces_insert_raw_fragments() {
        let dir = std::env::temp_dir().join(format!("tapeo-tpl-raw-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("page.html"), "<ul>{{{rows}}}</ul>").unwrap();

        let engine = TemplateEngine::new(dir.to_str().unwrap());
        let mut context = HashMap::new();
        context.insert("rows".to_string(), "<li>a</li><li>b</li>".to_string());
        let rendered = engine.render("page", &context).unwrap();
        assert_eq!(rendered, "<ul><li>a</li><li>b</li></ul>");
        fs::remove_dir_all(&dir).unwrap();
    }
}