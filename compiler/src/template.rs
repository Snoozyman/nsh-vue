//! The template's markup: elements, attributes, text and `{{ }}`.
//!
//! The template is HTML in Vue's syntax, read as Vue reads it in a
//! component (not a browser's HTML): every element is closed or
//! self-closing, tag names keep their case, and text is condensed (runs of
//! whitespace become one space; whitespace between elements with a line
//! break goes).

use crate::Diagnostic;

#[derive(Debug, Clone)]
pub(crate) enum Node {
    Element(Element),
    Text {
        text: String,
        offset: usize,
    },
    /// `{{ expr }}`: the expression and where it starts.
    Interpolation {
        expr: String,
        offset: usize,
    },
}

#[derive(Debug, Clone)]
pub(crate) struct Element {
    pub tag: String,
    /// Where `<` is.
    pub offset: usize,
    pub attrs: Vec<Attr>,
    pub children: Vec<Node>,
}

impl Element {
    pub(crate) fn attr(&self, name: &str) -> Option<&Attr> {
        self.attrs.iter().find(|a| a.name == name)
    }

    /// The attribute that is the directive `v-<name>` (`v-if`).
    pub(crate) fn directive(&self, name: &str) -> Option<&Attr> {
        self.attrs.iter().find(|a| a.directive() == Some(name))
    }
}

#[derive(Debug, Clone)]
pub(crate) struct Attr {
    pub name: String,
    pub name_offset: usize,
    /// The value with its entities decoded, `None` for a bare attribute.
    pub value: Option<String>,
    /// Where the value starts (inside its quotes).
    pub value_offset: usize,
}

impl Attr {
    /// `if` for `v-if`, `for` for `v-for` (not `v-bind`, `v-on`, `v-model`
    /// and `v-slot`, which have arguments; [`Attr::split`]).
    pub(crate) fn directive(&self) -> Option<&str> {
        let name = self.name.strip_prefix("v-")?;
        (!name.contains([':', '.'])).then_some(name)
    }

    /// The attribute as a directive, its argument and its modifiers:
    /// `:title` is (`bind`, `title`), `@press.stop` is (`on`, `press`,
    /// [`stop`]), `v-model:checked` is (`model`, `checked`), `#header` is
    /// (`slot`, `header`). A plain attribute is `None`.
    /// The offset in the `.vue` file of the prop or event the attribute
    /// names: `title` of `:title`, `press` of `@press.stop`.
    pub(crate) fn prop_offset(&self) -> usize {
        let skip = match self.split() {
            // The argument is a slice of `name`.
            Some((_, Some(arg), _)) => arg.as_ptr() as usize - self.name.as_ptr() as usize,
            _ => 0,
        };
        self.name_offset + skip
    }

    pub(crate) fn split(&self) -> Option<(&str, Option<&str>, Vec<&str>)> {
        let (kind, rest) = if let Some(rest) = self.name.strip_prefix(':') {
            ("bind", rest)
        } else if let Some(rest) = self.name.strip_prefix('@') {
            ("on", rest)
        } else if let Some(rest) = self.name.strip_prefix('#') {
            ("slot", rest)
        } else {
            let rest = self.name.strip_prefix("v-")?;
            match rest.find(':') {
                Some(i) => (&rest[..i], &rest[i + 1..]),
                None => {
                    let mut parts = rest.split('.');
                    let kind = parts.next().unwrap_or_default();
                    return Some((kind, None, parts.collect()));
                }
            }
        };
        let mut parts = rest.split('.');
        let arg = parts.next().filter(|a| !a.is_empty());
        Some((kind, arg, parts.collect()))
    }
}

/// Parses `source[start..end]`, the template block's content.
pub(crate) fn parse(source: &str, start: usize, end: usize) -> Result<Vec<Node>, Vec<Diagnostic>> {
    let mut p = Parser {
        source,
        pos: start,
        end,
    };
    let nodes = p.children(None).map_err(|e| vec![e])?;
    Ok(condense(nodes, false))
}

struct Parser<'a> {
    source: &'a str,
    pos: usize,
    end: usize,
}

impl Parser<'_> {
    fn rest(&self) -> &str {
        &self.source[self.pos..self.end]
    }

    /// The nodes up to the closing tag of `parent` (consumed), or to the end.
    fn children(&mut self, parent: Option<(&str, usize)>) -> Result<Vec<Node>, Diagnostic> {
        let mut nodes = Vec::new();
        let mut text = String::new();
        let mut text_start = self.pos;
        let flush = |text: &mut String, text_start: usize, nodes: &mut Vec<Node>| {
            if !text.is_empty() {
                nodes.push(Node::Text {
                    text: decode(text),
                    offset: text_start,
                });
                text.clear();
            }
        };
        while self.pos < self.end {
            let rest = self.rest();
            if rest.starts_with("<!--") {
                // A comment is dropped and the text around it stays one run, so
                // the whitespace between two elements is still dropped as a whole.
                let close = rest
                    .find("-->")
                    .ok_or_else(|| Diagnostic::new(self.pos, "this comment is not closed"))?;
                self.pos += close + 3;
            } else if rest.starts_with("</") {
                flush(&mut text, text_start, &mut nodes);
                let name_end = rest
                    .find('>')
                    .ok_or_else(|| Diagnostic::new(self.pos, "this closing tag has no `>`"))?;
                let name = rest[2..name_end].trim();
                return match parent {
                    Some((open, _)) if open == name => {
                        self.pos += name_end + 1;
                        Ok(nodes)
                    }
                    Some((open, at)) => Err(Diagnostic::new(
                        self.pos,
                        format!(
                            "</{name}> closes <{open}> (at offset {at}): close it with </{open}>"
                        ),
                    )),
                    None => Err(Diagnostic::new(
                        self.pos,
                        format!("</{name}> closes nothing"),
                    )),
                };
            } else if rest.starts_with('<')
                && rest[1..].starts_with(|c: char| c.is_ascii_alphabetic())
            {
                flush(&mut text, text_start, &mut nodes);
                nodes.push(Node::Element(self.element()?));
                text_start = self.pos;
            } else if rest.starts_with("{{") {
                flush(&mut text, text_start, &mut nodes);
                let close = rest.find("}}").ok_or_else(|| {
                    Diagnostic::new(self.pos, "this `{{` is not closed with `}}`")
                })?;
                nodes.push(Node::Interpolation {
                    expr: rest[2..close].to_owned(),
                    offset: self.pos + 2,
                });
                self.pos += close + 2;
                text_start = self.pos;
            } else {
                let c = rest.chars().next().expect("not at the end");
                if text.is_empty() {
                    text_start = self.pos;
                }
                text.push(c);
                self.pos += c.len_utf8();
            }
        }
        flush(&mut text, text_start, &mut nodes);
        match parent {
            Some((open, at)) => Err(Diagnostic::new(at, format!("<{open}> is not closed"))),
            None => Ok(nodes),
        }
    }

    fn element(&mut self) -> Result<Element, Diagnostic> {
        let offset = self.pos;
        let rest = self.rest();
        let name_len = rest[1..]
            .find(|c: char| c.is_ascii_whitespace() || c == '>' || c == '/')
            .unwrap_or(rest.len() - 1);
        let tag = rest[1..1 + name_len].to_owned();
        let (attrs, after, self_closing) = parse_attrs(self.source, offset + 1 + name_len)?;
        self.pos = after;
        // HTML's void elements (`<input>`, `<br>`) end at their `>`, as Vue
        // reads them, so the codegen can name what NSH has instead.
        let children = if self_closing || VOID_ELEMENTS.contains(&tag.as_str()) {
            Vec::new()
        } else {
            self.children(Some((&tag, offset)))?
        };
        Ok(Element {
            tag,
            offset,
            attrs,
            children,
        })
    }
}

/// HTML's elements that have no content and no end tag.
const VOID_ELEMENTS: &[&str] = &[
    "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "source", "track",
    "wbr",
];

/// The attributes of a tag whose name ends at `pos`: them, the offset past
/// its `>`, and whether it is self-closing (`/>`).
pub(crate) fn parse_attrs(
    source: &str,
    mut pos: usize,
) -> Result<(Vec<Attr>, usize, bool), Diagnostic> {
    let bytes = source.as_bytes();
    let mut attrs = Vec::new();
    loop {
        while pos < bytes.len() && bytes[pos].is_ascii_whitespace() {
            pos += 1;
        }
        if pos >= bytes.len() {
            return Err(Diagnostic::new(pos, "this tag has no `>`"));
        }
        if bytes[pos] == b'>' {
            return Ok((attrs, pos + 1, false));
        }
        if source[pos..].starts_with("/>") {
            return Ok((attrs, pos + 2, true));
        }
        let name_offset = pos;
        while pos < bytes.len()
            && !bytes[pos].is_ascii_whitespace()
            && !matches!(bytes[pos], b'=' | b'>')
        {
            if source[pos..].starts_with("/>") {
                break;
            }
            pos += 1;
        }
        let name = source[name_offset..pos].to_owned();
        if name.is_empty() {
            return Err(Diagnostic::new(pos, "an attribute without a name"));
        }
        let mut probe = pos;
        while probe < bytes.len() && bytes[probe].is_ascii_whitespace() {
            probe += 1;
        }
        let (value, value_offset) = if probe < bytes.len() && bytes[probe] == b'=' {
            pos = probe + 1;
            while pos < bytes.len() && bytes[pos].is_ascii_whitespace() {
                pos += 1;
            }
            match bytes.get(pos) {
                Some(&q @ (b'"' | b'\'')) => {
                    let start = pos + 1;
                    let close = source[start..].find(q as char).ok_or_else(|| {
                        Diagnostic::new(name_offset, format!("the value of `{name}` is not closed"))
                    })?;
                    pos = start + close + 1;
                    (Some(decode(&source[start..start + close])), start)
                }
                Some(_) => {
                    let start = pos;
                    while pos < bytes.len()
                        && !bytes[pos].is_ascii_whitespace()
                        && bytes[pos] != b'>'
                    {
                        pos += 1;
                    }
                    (Some(decode(&source[start..pos])), start)
                }
                None => return Err(Diagnostic::new(pos, "this tag has no `>`")),
            }
        } else {
            (None, pos)
        };
        attrs.push(Attr {
            name,
            name_offset,
            value,
            value_offset,
        });
    }
}

/// `text` with HTML's common entities decoded.
fn decode(text: &str) -> String {
    if !text.contains('&') {
        return text.to_owned();
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let Some(end) = rest[..rest.len().min(12)].find(';') else {
            out.push('&');
            rest = &rest[1..];
            continue;
        };
        let entity = &rest[1..end];
        let decoded = match entity {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            "nbsp" => Some('\u{a0}'),
            _ => entity
                .strip_prefix("#x")
                .or_else(|| entity.strip_prefix("#X"))
                .and_then(|h| u32::from_str_radix(h, 16).ok())
                .or_else(|| entity.strip_prefix('#').and_then(|d| d.parse().ok()))
                .and_then(char::from_u32),
        };
        match decoded {
            Some(c) => {
                out.push(c);
                rest = &rest[end + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// Vue's whitespace condensing: whitespace-only text goes at the start and
/// end of an element and between elements when it holds a line break, else
/// it is one space; other text has its runs of whitespace made one space.
/// `in_text`: the nodes are a `<Text>`'s, where a space between two elements
/// is text (`<Text>a <Text>b</Text></Text>`); elsewhere NSH lays children out
/// in a stack, and whitespace between them is nothing.
fn condense(nodes: Vec<Node>, in_text: bool) -> Vec<Node> {
    let count = nodes.len();
    let kinds: Vec<bool> = nodes
        .iter()
        .map(|n| matches!(n, Node::Element(_)))
        .collect();
    let mut out = Vec::with_capacity(count);
    for (i, node) in nodes.into_iter().enumerate() {
        match node {
            Node::Text { text, offset } => {
                let blank = text.chars().all(|c| c.is_ascii_whitespace());
                if blank {
                    let first = i == 0;
                    let last = i + 1 == count;
                    let between_elements = i > 0
                        && kinds[i - 1]
                        && i + 1 < count
                        && kinds[i + 1]
                        && text.contains('\n');
                    if first || last || between_elements || !in_text {
                        continue;
                    }
                    out.push(Node::Text {
                        text: " ".into(),
                        offset,
                    });
                } else {
                    let mut condensed = String::with_capacity(text.len());
                    let mut space = false;
                    for c in text.chars() {
                        if c.is_ascii_whitespace() {
                            space = true;
                        } else {
                            if space {
                                condensed.push(' ');
                            }
                            space = false;
                            condensed.push(c);
                        }
                    }
                    if space {
                        condensed.push(' ');
                    }
                    // Text at the edges of its element loses that edge's space when
                    // it is a line break (formatting); a space on the tag's line is
                    // the author's (`<Text> [{{ n }}]</Text>`).
                    let lead = &text[..text.len() - text.trim_start().len()];
                    let trail = &text[text.trim_end().len()..];
                    if i == 0 && (lead.contains('\n') || count == 1 && trail.contains('\n')) {
                        condensed = condensed.trim_start().to_owned();
                    }
                    if i + 1 == count && (trail.contains('\n') || count == 1 && lead.contains('\n'))
                    {
                        condensed = condensed.trim_end().to_owned();
                    }
                    out.push(Node::Text {
                        text: condensed,
                        offset,
                    });
                }
            }
            Node::Element(mut e) => {
                let text = e.tag == "Text";
                e.children = condense(e.children, text);
                out.push(Node::Element(e));
            }
            other => out.push(other),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parsed(src: &str) -> Vec<Node> {
        parse(src, 0, src.len()).unwrap()
    }

    #[test]
    fn elements_text_and_interpolations() {
        let nodes = parsed(
            "<View class=\"a\">\n  <Text>Count: {{ count }}</Text>\n  <Input disabled />\n</View>",
        );
        let Node::Element(view) = &nodes[0] else {
            panic!()
        };
        assert_eq!(view.tag, "View");
        assert_eq!(view.attr("class").unwrap().value.as_deref(), Some("a"));
        assert_eq!(view.children.len(), 2);
        let Node::Element(text) = &view.children[0] else {
            panic!()
        };
        assert!(matches!(&text.children[0], Node::Text { text, .. } if text == "Count: "));
        assert!(matches!(&text.children[1], Node::Interpolation { expr, .. } if expr == " count "));
        let Node::Element(input) = &view.children[1] else {
            panic!()
        };
        assert!(input.attr("disabled").unwrap().value.is_none());
    }

    #[test]
    fn directives_split() {
        let nodes =
            parsed("<A :title=\"t\" @press.stop=\"f\" v-model:checked=\"c\" #header v-if=\"x\" />");
        let Node::Element(a) = &nodes[0] else {
            panic!()
        };
        let split: Vec<_> = a.attrs.iter().map(|a| a.split()).collect();
        assert_eq!(split[0], Some(("bind", Some("title"), vec![])));
        assert_eq!(split[1], Some(("on", Some("press"), vec!["stop"])));
        assert_eq!(split[2], Some(("model", Some("checked"), vec![])));
        assert_eq!(split[3], Some(("slot", Some("header"), vec![])));
        assert_eq!(a.attrs[4].directive(), Some("if"));
    }

    #[test]
    fn mismatched_close_is_an_error() {
        let src = "<View><Text></View>";
        assert!(parse(src, 0, src.len()).is_err());
    }

    #[test]
    fn entities_decode() {
        assert_eq!(decode("a &lt; b &amp;&amp; c &#65;&#x42;"), "a < b && c AB");
    }
}
