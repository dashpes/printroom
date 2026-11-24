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
use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};

/// The scheme of the addresses that `show_local_images` writes. lib.rs has
/// the handler for this scheme, which reads the image file.
pub const IMAGE_SCHEME: &str = "docimage";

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
    show_local_images(root);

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
    // Each heading gets an id, which the outline uses. The prefix keeps the
    // id apart from the ids of the app: without it, the heading "Notice" has
    // the id of the element where the app shows its messages. main.js has
    // the same prefix.
    extension.header_id_prefix = Some("h-".to_string());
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
///
/// The function reads the text of each parent one time, from the start to
/// the end. Each `[` becomes a node of its own. A `]{attributes}` changes
/// the last open `[` into the `<span>` start tag. The time is in proportion
/// to the length of the text, which matters because the document is not
/// trusted: a search back for the `[` at each `]` takes minutes on a large
/// hostile file.
fn style_bracketed_spans<'a>(arena: &'a Arena<'a>, root: Node<'a>) {
    let parents: Vec<Node<'a>> = root
        .descendants()
        .filter(|node| node.children().any(is_text))
        .collect();

    for parent in parents {
        // The `[` nodes that have no `]` yet. The last one is the nearest.
        let mut open_brackets: Vec<Node<'a>> = Vec::new();
        let text_nodes: Vec<Node<'a>> = parent.children().filter(|&node| is_text(node)).collect();

        for node in text_nodes {
            let text = node_text(node);
            let mut copied_to = 0;
            let mut position = 0;
            // Put the text from `copied_to` to `end` before `node`, as a new node.
            let copy_text = |copied_to: usize, end: usize| {
                if end > copied_to {
                    node.insert_before(text_node(arena, &text[copied_to..end]));
                }
            };

            while let Some(offset) = text[position..].find(['[', ']']) {
                let bracket = position + offset;
                position = bracket + 1;

                if text[bracket..].starts_with('[') {
                    copy_text(copied_to, bracket);
                    let open_bracket = text_node(arena, "[");
                    node.insert_before(open_bracket);
                    open_brackets.push(open_bracket);
                    copied_to = position;
                    continue;
                }

                // A `]` closes the last `[`. The two are a span only when
                // permitted attributes follow the `]`.
                let Some(open_bracket) = open_brackets.pop() else {
                    continue;
                };
                let span = parse_attributes(&text[position..])
                    .and_then(|(attrs, length)| Some((span_tag(&attrs)?, length)));
                let Some((tag, length)) = span else {
                    continue;
                };
                copy_text(copied_to, bracket);
                open_bracket.data_mut().value = NodeValue::Raw(tag);
                node.insert_before(raw(arena, "</span>".to_string()));
                position += length;
                copied_to = position;
            }

            if copied_to > 0 {
                copy_text(copied_to, text.len());
                node.detach();
            }
        }
    }
}

fn is_text(node: Node) -> bool {
    matches!(node.data().value, NodeValue::Text(_))
}

/// Parse `{.class key=value}` at the start of `input`.
///
/// Return the attributes and the number of bytes that the braces contain,
/// braces included. Return `None` if the braces do not contain an attribute.
fn parse_attributes(input: &str) -> Option<(Attributes, usize)> {
    let inner = input.strip_prefix('{')?;
    // Attributes do not contain a `{`. To stop there keeps the search short
    // in a hostile text that has many `{` and no `}`.
    let end = inner.find(['}', '{'])?;
    if !inner[end..].starts_with('}') {
        return None;
    }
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
/// the style classes, `color=<color>`, and `bg=<color>`.
fn span_tag(attrs: &Attributes) -> Option<String> {
    let classes: Vec<&str> = attrs
        .classes
        .iter()
        .map(String::as_str)
        .filter(|class| is_style_class(class))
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

const THEME_COLORS: [&str; 7] = ["red", "orange", "yellow", "green", "blue", "purple", "gray"];

/// The classes that a document can use: a theme color, the tint of a theme
/// color, and a size. A document cannot use other classes, because the
/// stylesheet of the app has classes for its own parts, such as the menus.
fn is_style_class(class: &str) -> bool {
    let is_color = |name: &str| THEME_COLORS.contains(&name);
    matches!(class, "small" | "large") || is_color(class) || class.strip_prefix("bg-").is_some_and(is_color)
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

/// Send each image that has a relative path to the image handler.
///
/// The page of the app is not in the directory of the document, so the
/// webview cannot find a relative path. The new address has the full path
/// as one encoded segment. Without the encoding, the webview removes each
/// `../` before the handler sees it, and a different file can then show.
///
/// An image with a web address or an absolute path does not change. The
/// content security policy of the window then stops it.
fn show_local_images(root: Node) {
    for node in root.descendants() {
        if let NodeValue::Image(image) = &mut node.data_mut().value {
            if is_relative_path(&image.url) {
                let path = utf8_percent_encode(&image.url, NON_ALPHANUMERIC);
                image.url = format!("{IMAGE_SCHEME}://localhost/{path}");
            }
        }
    }
}

/// A colon is the mark of a scheme, such as `https:` or `file:`.
fn is_relative_path(url: &str) -> bool {
    !url.is_empty() && !url.starts_with('/') && !url.contains(':')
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
    fn span_inside_a_span() {
        assert_eq!(
            render("[outer [inner]{.red} text]{.large}"),
            "<p><span class=\"large\">outer <span class=\"red\">inner</span> text</span></p>\n"
        );
    }

    #[test]
    fn brackets_inside_a_span_stay_literal() {
        assert_eq!(
            render("[see [1] and [2]]{.gray}"),
            "<p><span class=\"gray\">see [1] and [2]</span></p>\n"
        );
    }

    #[test]
    fn attributes_with_no_open_bracket_stay_literal() {
        assert_eq!(render("a]{.red} b"), "<p>a]{.red} b</p>\n");
    }

    #[test]
    fn only_the_style_classes_are_permitted() {
        // "popover" is a class of the app. A document must not get its style.
        assert_eq!(render("[x]{.popover}"), "<p>[x]{.popover}</p>\n");
        assert_eq!(
            render("[x]{.popover .bg-green .small}"),
            "<p><span class=\"bg-green small\">x</span></p>\n"
        );
    }

    #[test]
    fn heading_ids_are_apart_from_the_ids_of_the_app() {
        assert!(render("# Notice").starts_with("<h1 id=\"h-notice\">"));
    }

    #[test]
    fn hostile_text_does_not_take_a_long_time() {
        let size = 100_000;
        let inputs = [
            "]{".repeat(size),
            "]{.red}".repeat(size),
            "[".repeat(size) + &"]{.red}".repeat(size),
            "[a]{.red}".repeat(size),
            "[".repeat(size),
        ];
        for input in inputs {
            let start = std::time::Instant::now();
            render(&input);
            let seconds = start.elapsed().as_secs_f32();
            assert!(seconds < 5.0, "{seconds} s for {:?}...", &input[..12]);
        }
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
            html.starts_with("<h1 id=\"h-title\"><span class=\"blue\">Title</span>"),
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
        let html = render("[x]{color=url(evil) .green}");
        assert_eq!(html, "<p><span class=\"green\">x</span></p>\n");
    }

    #[test]
    fn local_image_goes_to_the_image_handler() {
        let html = render("![Chart](images/chart%201.png)\n\n![Up](<../up.png>)");
        assert!(html.contains(r#"src="docimage://localhost/images%2Fchart%25201%2Epng""#), "{html}");
        assert!(html.contains(r#"src="docimage://localhost/%2E%2E%2Fup%2Epng""#), "{html}");
    }

    #[test]
    fn other_image_addresses_do_not_change() {
        for url in ["https://example.com/a.png", "/etc/a.png", "file:///etc/a.png", "//example.com/a.png"] {
            let html = render(&format!("![a]({url})"));
            assert!(!html.contains(super::IMAGE_SCHEME), "{html}");
        }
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
