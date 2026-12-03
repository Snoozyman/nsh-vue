//! A `.vue` file's blocks: `<template>`, `<script setup>` and `<script>`.

use crate::{Diagnostic, template};

/// A block: its attributes and its content, by byte offset in the file.
#[derive(Debug, Clone)]
pub(crate) struct Block {
    pub attrs: Vec<template::Attr>,
    /// Where its content starts.
    pub start: usize,
    /// Where its content ends (its closing tag).
    pub end: usize,
}

impl Block {
    pub(crate) fn content<'a>(&self, source: &'a str) -> &'a str {
        &source[self.start..self.end]
    }
}

#[derive(Debug, Default)]
pub(crate) struct Sfc {
    pub template: Option<Block>,
    pub script: Option<Block>,
    pub script_setup: Option<Block>,
}

pub(crate) fn parse(source: &str) -> Result<Sfc, Vec<Diagnostic>> {
    let mut sfc = Sfc::default();
    let mut errors = Vec::new();
    let mut pos = 0;
    let bytes = source.as_bytes();
    while pos < source.len() {
        if bytes[pos].is_ascii_whitespace() {
            pos += 1;
            continue;
        }
        if source[pos..].starts_with("<!--") {
            match source[pos..].find("-->") {
                Some(end) => pos += end + 3,
                None => {
                    errors.push(Diagnostic::new(pos, "this comment is not closed"));
                    break;
                }
            }
            continue;
        }
        if bytes[pos] != b'<' {
            errors.push(Diagnostic::new(
                pos,
                "text outside the blocks: a .vue file holds <template> and <script> blocks",
            ));
            break;
        }
        let tag_start = pos;
        let name_end = source[pos + 1..]
            .find(|c: char| c.is_ascii_whitespace() || c == '>' || c == '/')
            .map_or(source.len(), |i| pos + 1 + i);
        let name = &source[pos + 1..name_end];
        let (attrs, open_end, self_closing) = match template::parse_attrs(source, name_end) {
            Ok(found) => found,
            Err(e) => {
                errors.push(e);
                break;
            }
        };
        let close = format!("</{name}>");
        let (start, end, after) = if self_closing {
            (open_end, open_end, open_end)
        } else if name == "template" {
            match matching_template_close(source, open_end) {
                Some(end) => (open_end, end, end + close.len()),
                None => {
                    errors.push(Diagnostic::new(tag_start, "<template> is not closed"));
                    break;
                }
            }
        } else {
            match source[open_end..].find(&close) {
                Some(i) => (open_end, open_end + i, open_end + i + close.len()),
                None => {
                    errors.push(Diagnostic::new(
                        tag_start,
                        format!("<{name}> is not closed"),
                    ));
                    break;
                }
            }
        };
        let block = Block { attrs, start, end };
        let setup = block.attrs.iter().any(|a| a.name == "setup");
        let slot = match name {
            "template" => Some(&mut sfc.template),
            "script" if setup => Some(&mut sfc.script_setup),
            "script" => Some(&mut sfc.script),
            "style" => {
                errors.push(Diagnostic::new(
                    tag_start,
                    "<style> is not supported: style with `class` (Tailwind and the theme's tokens, \
                     such as bg-primary) or a `:style` object",
                ));
                None
            }
            other => {
                errors.push(Diagnostic::new(
                    tag_start,
                    format!("<{other}> is not a block nsh-vue knows: <template>, <script setup> or <script>"),
                ));
                None
            }
        };
        if let Some(slot) = slot {
            if slot.is_some() {
                errors.push(Diagnostic::new(
                    tag_start,
                    format!("a second <{name}> block"),
                ));
            }
            *slot = Some(block.clone());
        }
        if name == "script" {
            check_lang(&block, &mut errors);
            if let Some(src) = block.attrs.iter().find(|a| a.name == "src") {
                errors.push(Diagnostic::new(
                    src.name_offset,
                    "`src` blocks are not supported",
                ));
            }
        }
        if name == "template"
            && let Some(lang) = block.attrs.iter().find(|a| a.name == "lang")
            && lang.value.as_deref() != Some("html")
        {
            errors.push(Diagnostic::new(
                lang.name_offset,
                "templates are HTML: other template languages are not supported",
            ));
        }
        pos = after;
    }
    if errors.is_empty() {
        Ok(sfc)
    } else {
        Err(errors)
    }
}

fn check_lang(block: &Block, errors: &mut Vec<Diagnostic>) {
    if let Some(lang) = block.attrs.iter().find(|a| a.name == "lang") {
        match lang.value.as_deref() {
            Some("ts" | "tsx" | "js" | "jsx") => {}
            other => errors.push(Diagnostic::new(
                lang.name_offset,
                format!(
                    "lang={:?}: scripts are TypeScript or JavaScript",
                    other.unwrap_or_default()
                ),
            )),
        }
    }
}

/// The offset of the `</template>` that closes the block whose content
/// starts at `from`, past the `<template>` elements nested in it.
fn matching_template_close(source: &str, from: usize) -> Option<usize> {
    let mut depth = 0usize;
    let mut pos = from;
    loop {
        let rest = &source[pos..];
        let open = find_open_template(rest);
        let close = rest.find("</template>")?;
        match open {
            Some(o) if o < close => {
                depth += 1;
                pos += o + "<template".len();
            }
            _ => {
                if depth == 0 {
                    return Some(pos + close);
                }
                depth -= 1;
                pos += close + "</template>".len();
            }
        }
    }
}

/// The first `<template` that opens an element (not `<templates`).
fn find_open_template(text: &str) -> Option<usize> {
    let mut from = 0;
    while let Some(i) = text[from..].find("<template") {
        let at = from + i;
        let next = text[at + "<template".len()..].chars().next();
        if matches!(next, Some(c) if c.is_ascii_whitespace() || c == '>' || c == '/') {
            return Some(at);
        }
        from = at + 1;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_are_found() {
        let src = "<script setup lang=\"ts\">\nconst a = 1;\n</script>\n\n<template>\n  <template v-if=\"a\"><Text /></template>\n</template>\n";
        let sfc = parse(src).unwrap();
        assert_eq!(sfc.script_setup.unwrap().content(src), "\nconst a = 1;\n");
        let t = sfc.template.unwrap();
        assert_eq!(
            t.content(src),
            "\n  <template v-if=\"a\"><Text /></template>\n"
        );
    }

    #[test]
    fn style_is_refused() {
        let errors = parse("<template><View /></template><style>.a{}</style>").unwrap_err();
        assert!(errors[0].message.contains("<style> is not supported"));
    }
}
