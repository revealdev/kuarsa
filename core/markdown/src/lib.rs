//! One CommonMark/GFM parse for the native reader and the HTML view.
use comrak::{markdown_to_html, Options};
use ego_tree::NodeRef;
use scraper::{Html, Node};
use std::path::{Path, PathBuf};

#[derive(Debug)]
pub struct Document {
    pub blocks: Vec<Element>,
    pub html: String,
}

#[derive(Debug, Default)]
pub struct Element {
    pub tag: String,
    pub value: String,
    pub id: Option<String>,
    pub href: Option<String>,
    pub wiki: bool,
    pub checked: bool,
    pub align: String,
    pub start: usize,
    pub children: Vec<Element>,
}

impl Element {
    fn from_node(node: NodeRef<'_, Node>, depth: usize) -> Option<Self> {
        if let Some(t) = node.value().as_text() {
            return Some(Self {
                value: t.to_string(),
                ..Self::default()
            });
        }
        let el = node.value().as_element()?;
        if depth > 128 {
            // Keep text readable even for pathologically nested HTML.
            let value = node
                .descendants()
                .filter_map(|n| n.value().as_text().map(|s| s.to_string()))
                .collect();
            return Some(Self {
                value,
                ..Self::default()
            });
        }
        Some(Self {
            tag: el.name().into(),
            id: el.attr("id").map(str::to_owned),
            value: el.attr("alt").unwrap_or("").into(),
            href: el
                .attr("href")
                .or_else(|| el.attr("src"))
                .map(str::to_owned),
            wiki: el.attr("data-wikilink").is_some(),
            checked: el.attr("checked").is_some(),
            align: el.attr("align").unwrap_or("").into(),
            start: el.attr("start").and_then(|s| s.parse().ok()).unwrap_or(1),
            children: node
                .children()
                .filter_map(|n| Self::from_node(n, depth + 1))
                .collect(),
        })
    }

    pub fn contains_id(&self, id: &str) -> bool {
        self.id.as_deref() == Some(id) || self.children.iter().any(|c| c.contains_id(id))
    }

    pub fn text(&self) -> String {
        let mut text = self.value.clone();
        for child in &self.children {
            text.push_str(&child.text());
        }
        text
    }
}

impl Document {
    fn cleaner() -> ammonia::Builder<'static> {
        let mut cleaner = ammonia::Builder::default();
        cleaner
            .add_tags(&["input", "section", "details", "summary", "kbd", "mark"])
            .add_tag_attributes("input", &["disabled", "checked", "type"])
            .add_tag_attributes("a", &["data-wikilink"])
            .add_tag_attributes("ol", &["start"])
            .add_generic_attributes(&["id", "align"])
            .url_schemes(["http", "https", "mailto"].into_iter().collect());
        cleaner
    }

    /// When the user requests a browser preview, include vault images without
    /// granting the browser a file:// base URL or network access to local paths.
    pub fn browser_html(&self, root: PathBuf, note: String) -> String {
        use base64::{engine::general_purpose::STANDARD, Engine};
        use std::borrow::Cow;

        let mut cleaner = Self::cleaner();
        cleaner.attribute_filter(move |tag, key, value| {
            if tag != "img" || key != "src" || value.starts_with("https://") {
                return Some(Cow::Borrowed(value));
            }
            let path = local(&root, &note, value)?;
            let format = match path.extension()?.to_str()?.to_ascii_lowercase().as_str() {
                "jpg" | "jpeg" => "jpeg",
                "png" => "png",
                "gif" => "gif",
                "bmp" => "bmp",
                "webp" => "webp",
                "svg" => "svg+xml",
                _ => return None,
            };
            let data = STANDARD.encode(std::fs::read(path).ok()?);
            Some(Cow::Owned(format!("data:image/{format};base64,{data}")))
        });
        let header = include_str!("page.html");
        let body = cleaner.clean(self.html.strip_prefix(header).unwrap_or(&self.html));
        format!("{header}{body}")
    }

    pub fn parse(source: &str) -> Self {
        let mut options = Options::default();
        let ext = &mut options.extension;
        ext.strikethrough = true;
        ext.autolink = true;
        ext.table = true;
        ext.tagfilter = true;
        ext.tasklist = true;
        ext.footnotes = true;
        ext.alerts = true;
        ext.header_ids = Some(String::new());
        ext.wikilinks_title_after_pipe = true;
        // Parse raw HTML together with generated markup, then sanitize the entire
        // result. Never pass the intermediate HTML to a browser or URL handler.
        options.render.unsafe_ = true;
        let clean = Self::cleaner()
            .clean(&markdown_to_html(source, &options))
            .to_string();
        let fragment = Html::parse_fragment(&clean);
        let blocks = fragment
            .root_element()
            .children()
            .filter_map(|n| Element::from_node(n, 0))
            .filter(|e| !e.tag.is_empty() || !e.value.trim().is_empty())
            .collect();
        let html = format!("{}{}", include_str!("page.html"), clean);
        Self { blocks, html }
    }
}

pub fn decode(s: &str) -> String {
    percent_encoding::percent_decode_str(s)
        .decode_utf8_lossy()
        .into_owned()
}

/// Only read local resources below the vault, including after symlink resolution.
pub fn local(root: &Path, note: &str, link: &str) -> Option<PathBuf> {
    let path = decode(link.split(['#', '?']).next()?);
    if path.is_empty() || path.contains([':', '\\', '\0']) || path.starts_with("//") {
        return None;
    }
    let base = root.canonicalize().ok()?;
    let file = if let Some(absolute) = path.strip_prefix('/') {
        base.join(absolute)
    } else {
        base.join(note).parent()?.join(path)
    }
    .canonicalize()
    .ok()?;
    let relative = file.strip_prefix(&base).ok()?;
    if !file.is_file()
        || relative
            .iter()
            .any(|s| s.to_string_lossy().starts_with('.'))
    {
        return None;
    }
    Some(file)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commonmark_and_gfm() {
        let doc = Document::parse("Heading\n===\n\n> 3. **strong** *em*\n>    - nested\n\n[ref][id] and ~~gone~~  \nbreak\n\n[id]: https://example.org\n\n- [x] done\n\n| a | b |\n|:--|--:|\n| 1 | 2 |\n\n![sea](coast.png)\n\nwww.example.org\n\nnote[^a]\n\n[^a]: more\n\n---\n\n    indented\n");
        for tag in [
            "<h1",
            "<blockquote",
            "<ol",
            "<strong>",
            "<em>",
            "<ul",
            "<del>",
            "<br",
            "<input",
            "checked",
            "<table",
            "<td",
            "coast.png",
            "http://www.example.org",
            "#fn-a",
            "<hr",
            "<pre>",
            "https://example.org",
        ] {
            assert!(doc.html.contains(tag), "{tag} missing from {}", doc.html);
        }
        assert!(doc.blocks.iter().any(|n| n.contains_id("heading")));
    }

    #[test]
    fn wiki_syntax_respects_code_and_safe_html() {
        let doc = Document::parse("[[Tide pools|shore]] and `[[literal]]`\n\n~~~rust\n[[code]]\n~~~\n\n<kbd>F</kbd> <img onerror='bad()' src='javascript:bad()'><script>bad()</script>");
        assert_eq!(doc.html.matches("data-wikilink").count(), 1);
        assert!(doc.html.contains("shore</a>"));
        assert!(doc.html.contains("<kbd>F</kbd>"));
        assert!(doc.html.contains("[[literal]]"));
        // GFM tagfilter may preserve the script as escaped, inert text.
        for unsafe_markup in ["<script", "onerror=", "javascript:"] {
            assert!(
                !doc.html.contains(unsafe_markup),
                "{unsafe_markup} in {}",
                doc.html
            );
        }
    }
}
