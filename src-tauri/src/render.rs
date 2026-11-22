//! Markdown to HTML, with the style extensions.
//!
//! The style extensions use the Pandoc attribute syntax:
//!
//! - `[text]{.red}` gives a class to a span of text.
//! - `[text]{color=#e63 bg=yellow}` gives a color to a span of text.
//! - `# Heading {.blue}` gives a class to a heading.
//!
//! Raw HTML in the source stays off. The only HTML that this module adds is a
//! `<span>` that has a `class` attribute and a `style` attribute. `span_tag`
//! makes the two values from an allowlist, because the document is not trusted.

use comrak::nodes::{Attributes, NodeValue};
use comrak::{Arena, Node, Options, format_html, parse_document};

/// Convert Markdown source to an HTML fragment.
pub fn render(markdown: &str) -> String {
    render_with(markdown, options())
}

/// Convert Markdown source to an HTML fragment for the preview of the editor.
///
/// Each element has a `data-sourcepos` attribute with its lines in the
/// source. The front end uses the lines to scroll the editor and the
/// preview together.
pub fn render_with_source_lines(markdown: &str) -> String {
    let mut options = options();
    options.render.sourcepos = true;
    render_with(markdown, options)
}

fn render_with(markdown: &str, options: Options) -> String {
    let arena = Arena::new();
    let root = parse_document(&arena, markdown, &options);

    style_nodes_with_attributes(&arena, root);
    style_bracketed_spans(&arena, root);

    let mut html = String::new();
    format_html(root, &options, &mut html).expect("a write to a String cannot fail");
    html
}

fn options() -> Options<'static> {
    let mut options = Options::default();
    let extension = &mut options.extension;
    extension.strikethrough = true;
    extension.table = true;
    extension.autolink = true;
    extension.tasklist = true;
    extension.footnotes = true;
    extension.alerts = true;
    extension.highlight = true;
    extension.header_attributes = true;
    extension.link_attributes = true;
    extension.front_matter_delimiter = Some("---".to_string());
    // An empty prefix gives each heading an anchor. The outline uses the anchors.
    extension.header_id_prefix = Some(String::new());
    options
}

/// Apply the attributes that comrak found on headings and links.
///
/// comrak writes attributes only in its unsafe mode. This function puts a
/// safe `<span>` around the children of the node.
fn style_nodes_with_attributes<'a>(arena: &'a Arena<'a>, root: Node<'a>) {
    for node in root.descendants() {
        let data = node.data();
        if !matches!(data.value, NodeValue::Heading(_) | NodeValue::Link(_)) {
            continue;
        }
        let Some(tag) = data.attrs.as_deref().and_then(span_tag) else {
            continue;
        };
        drop(data);
        node.prepend(raw(arena, tag));
        node.append(raw(arena, "</span>".to_string()));
    }
}

/// Find each `[text]{attributes}` and put a `<span>` around the text.
///
/// comrak keeps a `[text]` that is not a link as literal text. The `[` and
/// the `]{attributes}` can be in different text nodes when the text contains
/// other inline elements, such as emphasis.
fn style_bracketed_spans<'a>(arena: &'a Arena<'a>, root: Node<'a>) {
    let text_nodes: Vec<Node<'a>> = root
        .descendants()
        .filter(|node| matches!(node.data().value, NodeValue::Text(_)))
        .collect();

    for node in text_nodes {
        let mut node = node;
        let mut search_from = 0;
        loop {
            let text = node_text(node);
            let Some(offset) = text[search_from..].find("]{") else {
                break;
            };
            let close = search_from + offset;
            let span = parse_attributes(&text[close + 1..])
                .and_then(|(attrs, length)| Some((span_tag(&attrs)?, length)));
            let opener = find_opener(node, &text[..close]);
            let (Some((tag, length)), Some((opener, open))) = (span, opener) else {
                search_from = close + 1;
                continue;
            };

            // Divide the node that closes the span: text, `</span>`, remainder.
            let remainder = text_node(arena, &text[close + 1 + length..]);
            let end_tag = raw(arena, "</span>".to_string());
            set_node_text(node, &text[..close]);
            node.insert_after(end_tag);
            end_tag.insert_after(remainder);

            // Divide the node that opens the span: text, `<span>`, text.
            let opener_text = node_text(opener);
            let inner = text_node(arena, &opener_text[open + 1..]);
            let start_tag = raw(arena, tag);
            set_node_text(opener, &opener_text[..open]);
            opener.insert_after(start_tag);
            start_tag.insert_after(inner);

            node = remainder;
            search_from = 0;
        }
    }
}

/// Find the `[` that opens a span. Look in `before` first, which is the text
/// of `node` before the `]`. Then look in the text nodes before `node`.
fn find_opener<'a>(node: Node<'a>, before: &str) -> Option<(Node<'a>, usize)> {
    if let Some(open) = before.rfind('[') {
        return Some((node, open));
    }
    node.preceding_siblings().skip(1).find_map(|sibling| {
        let data = sibling.data();
        let open = data.value.text()?.rfind('[')?;
        Some((sibling, open))
    })
}

/// Parse `{.class key=value}` at the start of `input`.
///
/// Return the attributes and the number of bytes that the braces contain,
/// braces included. Return `None` if the braces do not contain an attribute.
fn parse_attributes(input: &str) -> Option<(Attributes, usize)> {
    let inner = input.strip_prefix('{')?;
    let end = inner.find('}')?;
    let mut attrs = Attributes::default();
    for token in inner[..end].split_whitespace() {
        if let Some(class) = token.strip_prefix('.') {
            attrs.classes.push(class.to_string());
        } else if let Some((key, value)) = token.split_once('=') {
            attrs.pairs.push((key.to_string(), value.to_string()));
        } else {
            return None;
        }
    }
    if attrs.classes.is_empty() && attrs.pairs.is_empty() {
        return None;
    }
    Some((attrs, end + 2))
}

/// Make the `<span>` start tag for the attributes.
///
/// Return `None` if no attribute is permitted. The permitted attributes are:
/// class names, `color=<color>`, and `bg=<color>`.
fn span_tag(attrs: &Attributes) -> Option<String> {
    let classes: Vec<&str> = attrs
        .classes
        .iter()
        .map(String::as_str)
        .filter(|class| is_class_name(class))
        .collect();
    let styles: Vec<String> = attrs
        .pairs
        .iter()
        .filter(|(_, value)| is_color(value))
        .filter_map(|(key, value)| match key.as_str() {
            "color" => Some(format!("color:{value}")),
            "bg" => Some(format!("background-color:{value}")),
            _ => None,
        })
        .collect();
    if classes.is_empty() && styles.is_empty() {
        return None;
    }

    let mut tag = String::from("<span");
    if !classes.is_empty() {
        tag.push_str(&format!(" class=\"{}\"", classes.join(" ")));
    }
    if !styles.is_empty() {
        tag.push_str(&format!(" style=\"{}\"", styles.join(";")));
    }
    tag.push('>');
    Some(tag)
}

fn is_class_name(class: &str) -> bool {
    !class.is_empty()
        && class
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// A color is a CSS color name or a hexadecimal color, for example `#e63`.
fn is_color(value: &str) -> bool {
    match value.strip_prefix('#') {
        Some(hex) => {
            matches!(hex.len(), 3 | 4 | 6 | 8) && hex.chars().all(|c| c.is_ascii_hexdigit())
        }
        None => !value.is_empty() && value.chars().all(|c| c.is_ascii_alphabetic()),
    }
}

fn raw<'a>(arena: &'a Arena<'a>, html: String) -> Node<'a> {
    arena.alloc(NodeValue::Raw(html).into())
}

fn text_node<'a>(arena: &'a Arena<'a>, text: &str) -> Node<'a> {
    arena.alloc(NodeValue::Text(text.to_string().into()).into())
}

fn node_text(node: Node) -> String {
    node.data().value.text().unwrap_or_default().to_string()
}

fn set_node_text(node: Node, text: &str) {
    if let Some(current) = node.data_mut().value.text_mut() {
        *current = text.to_string().into();
    }
}

#[cfg(test)]
mod tests {
    use super::render;

    #[test]
    fn span_with_class() {
        assert_eq!(
            render("This is [important]{.red} text."),
            "<p>This is <span class=\"red\">important</span> text.</p>\n"
        );
    }

    #[test]
    fn span_with_colors() {
        assert_eq!(
            render("[note]{color=#e63 bg=yellow}"),
            "<p><span style=\"color:#e63;background-color:yellow\">note</span></p>\n"
        );
    }

    #[test]
    fn span_that_contains_emphasis() {
        assert_eq!(
            render("[very **bold** text]{.blue}"),
            "<p><span class=\"blue\">very <strong>bold</strong> text</span></p>\n"
        );
    }

    #[test]
    fn span_that_contains_code() {
        assert_eq!(
            render("[**3 failures** in `auth`]{.red}"),
            "<p><span class=\"red\"><strong>3 failures</strong> in <code>auth</code></span></p>\n"
        );
    }

    #[test]
    fn two_spans_in_one_paragraph() {
        assert_eq!(
            render("[a]{.red} and [b]{.green}"),
            "<p><span class=\"red\">a</span> and <span class=\"green\">b</span></p>\n"
        );
    }

    #[test]
    fn heading_with_class() {
        let html = render("# Title {.blue}");
        assert!(
            html.starts_with("<h1 id=\"title\"><span class=\"blue\">Title</span>"),
            "{html}"
        );
    }

    #[test]
    fn brackets_without_attributes_stay_literal() {
        assert_eq!(render("An [aside] and {braces}."), "<p>An [aside] and {braces}.</p>\n");
    }

    #[test]
    fn link_is_not_a_span() {
        assert_eq!(
            render("[site](https://example.com)"),
            "<p><a href=\"https://example.com\">site</a></p>\n"
        );
    }

    #[test]
    fn attributes_that_are_not_permitted_do_not_reach_the_html() {
        let html = render("[x]{onclick=alert(1) color=red;position:fixed .a\"b}");
        assert!(!html.contains("<span"), "{html}");
        let html = render("[x]{color=url(evil) .ok}");
        assert_eq!(html, "<p><span class=\"ok\">x</span></p>\n");
    }

    #[test]
    fn raw_html_is_removed() {
        let html = render("<script>alert(1)</script>\n\nText <b onclick=\"x()\">b</b>");
        assert!(!html.contains("<script"), "{html}");
        assert!(!html.contains("<b onclick"), "{html}");
    }

    #[test]
    fn source_lines_are_on_each_block() {
        let html = super::render_with_source_lines("one\n\n- two\n- three");
        assert!(html.contains("<p data-sourcepos=\"1:1-1:3\">one</p>"), "{html}");
        assert!(html.contains("<li data-sourcepos=\"4:1-4:7\">"), "{html}");
        assert!(!render("one").contains("data-sourcepos"));
    }

    #[test]
    fn highlight_and_alert() {
        assert!(render("==mark==").contains("<mark>mark</mark>"));
        let html = render("> [!WARNING]\n> Take care.");
        assert!(html.contains("markdown-alert-warning"), "{html}");
    }
}
