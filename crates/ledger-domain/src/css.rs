//! A sponsor style's own stylesheet, checked so it can only restyle the app while it is worn.
//! Plain rules and @media only; nothing that loads, imports or escapes its scope.

pub const CSS_MAX: usize = 64 * 1024;
const RULES_MAX: usize = 3000;

/// The selector every stored rule of a style starts with.
pub fn scope_of(id: &str) -> String {
    format!(":root[data-theme=\"{id}\"]")
}

fn strip_comments(css: &str) -> Option<String> {
    let mut out = String::with_capacity(css.len());
    let mut rest = css;
    while let Some(at) = rest.find("/*") {
        out.push_str(&rest[..at]);
        let end = rest[at + 2..].find("*/")?;
        rest = &rest[at + 2 + end + 2..];
    }
    out.push_str(rest);
    Some(out)
}

/// Only an inline SVG may be named by url(), and nothing may be fetched or imported.
fn safe_text(css: &str) -> bool {
    let lower = css.to_ascii_lowercase();
    let banned = [
        "\\",
        "<",
        "@import",
        "@font-face",
        "@namespace",
        "@charset",
        "expression(",
        "javascript:",
        "-moz-binding",
        "behavior",
        "image-set(",
        "src(",
        "@layer",
        "@property",
    ];
    if banned.iter().any(|b| lower.contains(b)) {
        return false;
    }
    if lower
        .match_indices('@')
        .any(|(at, _)| !lower[at..].starts_with("@media"))
    {
        return false;
    }
    lower.match_indices("url(").all(|(at, _)| {
        let rest = lower[at + 4..].trim_start();
        rest.starts_with("\"data:image/svg+xml,") || rest.starts_with("'data:image/svg+xml,")
    })
}

/// Top-level `prelude { body }` blocks. A brace inside a quoted string is refused.
fn blocks(css: &str) -> Option<Vec<(String, String)>> {
    let mut out = Vec::new();
    let mut depth = 0usize;
    let mut quote: Option<char> = None;
    let mut start = 0usize;
    let mut open = 0usize;
    for (i, c) in css.char_indices() {
        if let Some(q) = quote {
            if c == q {
                quote = None;
            } else if matches!(c, '{' | '}' | '\n') {
                return None;
            }
            continue;
        }
        match c {
            '"' | '\'' => quote = Some(c),
            '{' => {
                if depth == 0 {
                    open = i;
                }
                depth += 1;
                if depth > 2 {
                    return None;
                }
            }
            '}' => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    out.push((
                        css[start..open].trim().to_string(),
                        css[open + 1..i].to_string(),
                    ));
                    start = i + 1;
                }
            }
            _ => {}
        }
    }
    (depth == 0 && quote.is_none() && css[start..].trim().is_empty()).then_some(out)
}

/// Splits on commas outside brackets, so `:not(a, b)` stays one selector.
fn selectors(list: &str) -> Vec<&str> {
    let (mut out, mut depth, mut start) = (Vec::new(), 0i32, 0usize);
    for (i, c) in list.char_indices() {
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth -= 1,
            ',' if depth == 0 => {
                out.push(list[start..i].trim());
                start = i + 1;
            }
            _ => {}
        }
    }
    out.push(list[start..].trim());
    out
}

fn rescope(list: &str, from: &str, to: &str) -> Option<String> {
    let mut out = Vec::new();
    for selector in selectors(list) {
        let rest = selector.strip_prefix(from)?;
        // `:stylish` is not `:style`: the prefix has to end where a selector part can.
        if rest.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
            return None;
        }
        out.push(format!("{to}{rest}"));
    }
    Some(out.join(", "))
}

fn rules(css: &str, from: &str, to: &str, nested: bool, count: &mut usize) -> Option<String> {
    let mut out = String::new();
    for (prelude, body) in blocks(css)? {
        *count += 1;
        if *count > RULES_MAX {
            return None;
        }
        if let Some(query) = prelude.strip_prefix("@media") {
            if nested || query.contains(['{', '}', ';']) {
                return None;
            }
            let inner = rules(&body, from, to, true, count)?;
            out.push_str(&format!("@media{query} {{\n{inner}}}\n"));
        } else {
            if prelude.is_empty() || body.contains(['{', '}']) {
                return None;
            }
            let list = rescope(&prelude, from, to)?;
            out.push_str(&format!("{list} {{{body}}}\n"));
        }
    }
    Some(out)
}

/// The stylesheet with every selector moved from the `from` prefix to `to`, or `None` if any rule
/// is not plain, starts elsewhere, or could load anything.
pub fn scope_css(css: &str, from: &str, to: &str) -> Option<String> {
    if css.len() > CSS_MAX {
        return None;
    }
    let css = strip_comments(css)?;
    if !safe_text(&css) {
        return None;
    }
    let out = rules(&css, from, to, false, &mut 0)?;
    (out.len() <= CSS_MAX * 2).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const TO: &str = ":root[data-theme=\"abc\"]";

    #[test]
    fn rules_are_moved_to_the_styles_own_scope() {
        let css = "/* hi */ :style { --text: #111; }\n:style[data-mode=\"dark\"] .panel, :style nav:not(.a, .b) { color: red }\n@media (max-width: 600px) { :style .page { padding: 0 } }";
        let out = scope_css(css, ":style", TO).unwrap();
        assert!(out.contains(":root[data-theme=\"abc\"] { --text: #111; }"));
        assert!(out.contains(":root[data-theme=\"abc\"][data-mode=\"dark\"] .panel, :root[data-theme=\"abc\"] nav:not(.a, .b)"));
        assert!(out.contains("@media (max-width: 600px) {\n:root[data-theme=\"abc\"] .page"));
        assert!(!out.contains("hi"));
        // A stored sheet checks again against its own scope and comes back unchanged.
        assert_eq!(scope_css(&out, TO, TO).unwrap(), out);
    }

    #[test]
    fn a_rule_that_could_reach_beyond_the_style_is_refused() {
        for bad in [
            "body { color: red }",
            ":style, body { color: red }",
            ":stylish { color: red }",
            ":style { background: url(https://evil.example/x.png) }",
            ":style { background: url( \"http://x\") }",
            "@import url(x.css); :style { }",
            "@font-face { font-family: x } :style { }",
            ":style { content: \"\\7d\" }",
            ":style { color: red } }",
            ":style { color: red",
            ":style { a { b: c } }",
            "@media (x) { @media (y) { :style { } } }",
            ":style { content: \"}\" }",
            "/* open comment :style { }",
        ] {
            assert!(scope_css(bad, ":style", TO).is_none(), "{bad} passed");
        }
        let svg = ":style { --chevron: url(\"data:image/svg+xml,%3Csvg%3E\"); }";
        assert!(scope_css(svg, ":style", TO).is_some());
    }
}
