use super::*;
use std::ops::Range;

/// Recognized markup in the original input, in opening order. Offsets are bytes.
#[derive(Debug, PartialEq)]
pub struct SourceTag {
    pub name: String,
    pub open: Range<usize>,
    /// Empty at end of input for an unfinished pair, or empty right after `open` for self-closing tags like `[hr]`.
    pub close: Range<usize>,
    /// Parsed value for text-only and self-closing tags, including validated image names and link domains.
    pub leaf: Option<BBCodeNode>,
}

impl SourceTag {
    pub fn is_self_closing(&self) -> bool {
        matches!(self.leaf, Some(BBCodeNode::Hr))
    }

    pub fn is_unclosed(&self) -> bool {
        self.close.is_empty() && !self.is_self_closing()
    }
}

impl BBCodeParser {
    pub fn chat() -> Self {
        Self {
            mode: ParserMode::Chat,
            make_links_clickable: true,
            disallowed_tags: HashSet::new(),
        }
    }

    pub fn standard() -> Self {
        Self {
            mode: ParserMode::Standard,
            make_links_clickable: true,
            disallowed_tags: HashSet::new(),
        }
    }

    pub fn with_disallowed(mut self, tags: impl IntoIterator<Item = String>) -> Self {
        self.disallowed_tags = tags.into_iter().map(|t| t.to_lowercase()).collect();
        self
    }

    pub fn parse(&self, input: &str) -> Vec<BBCodeNode> {
        if input.is_empty() {
            return Vec::new();
        }
        let preprocessed = if self.make_links_clickable {
            autolink_urls(input)
        } else {
            input.to_string()
        };
        let (nodes, _, _) = self.parse_inner(&preprocessed, 0, None, None, 0, &mut None);
        coalesce_text(nodes)
    }

    /// Skip generated autolinks so every offset refers to the editable source.
    pub fn source_tags(&self, input: &str) -> Vec<SourceTag> {
        let mut tags = Some(Vec::new());
        self.parse_inner(input, 0, None, None, 0, &mut tags);
        tags.unwrap_or_default()
    }

    fn is_tag_supported(&self, tag: &str) -> bool {
        if self.disallowed_tags.contains(tag) {
            return false;
        }
        match tag {
            "b" | "i" | "u" | "s" | "sub" | "sup" | "color" | "noparse" | "spoiler" | "url"
            | "user" | "icon" | "eicon" | "channel" | "session" => true,
            "hr" | "quote" | "heading" | "big" | "small" | "collapse" | "left" | "right"
            | "center" | "justify" | "indent" | "img" => self.mode == ParserMode::Standard,
            _ => false,
        }
    }

    fn is_text_only_tag(tag: &str) -> bool {
        matches!(
            tag,
            "noparse" | "url" | "user" | "icon" | "eicon" | "channel" | "session" | "img"
        )
    }

    fn is_self_closing(tag: &str) -> bool {
        tag == "hr"
    }

    fn child_restriction(tag: &str) -> Option<&'static [&'static str]> {
        match tag {
            "sub" | "sup" => Some(&["b", "i", "u", "s", "color"]),
            "big" | "small" => Some(&[
                "url", "i", "u", "b", "color", "s", "hr", "eicon", "icon", "user", "sup", "sub",
            ]),
            _ => None,
        }
    }

    fn parse_inner(
        &self,
        input: &str,
        start: usize,
        closing_tag: Option<&str>,
        allowed_filter: Option<&[&str]>,
        depth: usize,
        tags: &mut Option<Vec<SourceTag>>,
    ) -> (Vec<BBCodeNode>, usize, usize) {
        let mut nodes = Vec::new();
        let mut pos = start;
        let bytes = input.as_bytes();
        let len = bytes.len();

        while pos < len {
            let Some(rel_open) = input[pos..].find('[') else {
                nodes.push(BBCodeNode::Text(input[pos..].to_string()));
                return (nodes, len, len);
            };
            let open_idx = pos + rel_open;
            if open_idx > pos {
                nodes.push(BBCodeNode::Text(input[pos..open_idx].to_string()));
            }

            // Find the matching ']' that closes this opening tag, balancing any nested
            // brackets inside parameters (e.g. `[collapse=[hr]Title[hr]]`).
            let Some(close_idx) = find_matching_close(input, open_idx) else {
                nodes.push(BBCodeNode::Text(input[open_idx..].to_string()));
                return (nodes, len, len);
            };
            let raw_tag = &input[open_idx + 1..close_idx];

            // Horizon ignores parameters on matching closing tags.
            if let Some(end_name) = raw_tag.strip_prefix('/') {
                let name = end_name.split_once('=').map_or(end_name, |(name, _)| name);
                if let Some(expected) = closing_tag {
                    if name.trim().eq_ignore_ascii_case(expected) {
                        return (nodes, open_idx, close_idx + 1);
                    }
                }
                nodes.push(BBCodeNode::Text(input[open_idx..=close_idx].to_string()));
                pos = close_idx + 1;
                continue;
            }

            // Opening tag `[name]` or `[name=param]`
            let (tag_name_raw, param) = match raw_tag.find('=') {
                Some(eq) => (&raw_tag[..eq], Some(&raw_tag[eq + 1..])),
                None => (raw_tag, None),
            };
            let tag_name = tag_name_raw.trim().to_lowercase();

            let allowed = self.is_tag_supported(&tag_name)
                && depth < 100
                && allowed_filter
                    .map(|list| list.contains(&tag_name.as_str()))
                    .unwrap_or(true);

            if !allowed {
                nodes.push(BBCodeNode::Text(input[open_idx..=close_idx].to_string()));
                pos = close_idx + 1;
                continue;
            }

            // Self-closing tag `[hr]`
            if Self::is_self_closing(&tag_name) {
                if let Some(tags) = tags.as_mut() {
                    tags.push(SourceTag {
                        name: tag_name,
                        open: open_idx..close_idx + 1,
                        close: close_idx + 1..close_idx + 1,
                        leaf: Some(BBCodeNode::Hr),
                    });
                } else {
                    nodes.push(BBCodeNode::Hr);
                }
                pos = close_idx + 1;
                continue;
            }

            let index = tags.as_mut().map(|tags| {
                tags.push(SourceTag {
                    name: tag_name.clone(),
                    open: open_idx..close_idx + 1,
                    close: len..len,
                    leaf: None,
                });
                tags.len() - 1
            });

            // Raw-text tags (`noparse`, `url`, `user`, `icon`, `eicon`, `channel`, `session`)
            if Self::is_text_only_tag(&tag_name) {
                let after_open = close_idx + 1;
                let (end, next_pos) =
                    find_closing_tag(input, after_open, &tag_name).unwrap_or((len, len));
                let inner_raw = &input[after_open..end];
                let value = build_text_tag(&tag_name, param, inner_raw);
                if let (Some(tags), Some(i)) = (tags.as_mut(), index) {
                    tags[i].close = end..next_pos;
                    tags[i].leaf = value;
                } else if let Some(node) = value {
                    nodes.push(node);
                } else if !inner_raw.is_empty() {
                    // Tag could not be rendered (e.g. invalid URL/image param): hide the tags and show inner text
                    nodes.push(BBCodeNode::Text(inner_raw.to_string()));
                }
                pos = next_pos;
                continue;
            }

            // Container tags
            let next_filter = Self::child_restriction(&tag_name).or(allowed_filter);
            let (children, end, next_pos) = self.parse_inner(
                input,
                close_idx + 1,
                Some(&tag_name),
                next_filter,
                depth + 1,
                tags,
            );
            if let (Some(tags), Some(i)) = (tags.as_mut(), index) {
                tags[i].close = end..next_pos;
            }

            let node = match tag_name.as_str() {
                "b" => BBCodeNode::Bold(children),
                "i" if param.is_some_and(|p| p.trim().eq_ignore_ascii_case("shaky")) => {
                    BBCodeNode::Shaky(children)
                }
                "i" => {
                    if let Some(p) = param.map(str::trim) {
                        if let Some(payload) = p
                            .strip_prefix("fvis1://")
                            .or_else(|| p.strip_prefix("FVIS1://"))
                        {
                            let payload_clean = payload.trim();
                            if !payload_clean.is_empty() && payload_clean.len() <= 3500 {
                                let summary = plain_text_from_nodes(&children).trim().to_string();
                                nodes.push(BBCodeNode::VisualiserCompare {
                                    payload: payload_clean.to_string(),
                                    summary: if summary.is_empty() {
                                        "See comparison".to_string()
                                    } else {
                                        summary
                                    },
                                });
                                pos = next_pos;
                                continue;
                            }
                        }
                    }
                    BBCodeNode::Italic(children)
                }
                "u" => BBCodeNode::Underline(children),
                "s" => BBCodeNode::Strikethrough(children),
                "sub" => BBCodeNode::Sub(children),
                "sup" => BBCodeNode::Sup(children),
                "big" => BBCodeNode::Big(children),
                "small" => BBCodeNode::Small(children),
                "heading" => BBCodeNode::Heading(children),
                "quote" => BBCodeNode::Quote(children),
                "spoiler" => BBCodeNode::Spoiler(children),
                "collapse" => BBCodeNode::Collapse {
                    title: strip_hr_tags(param.unwrap_or("Details")).trim().to_string(),
                    children,
                },
                "color" => {
                    if let Some(color) = param.and_then(|p| BBCodeColor::parse(p.trim())) {
                        BBCodeNode::Color { color, children }
                    } else {
                        // Unaccepted color (e.g. hex `#D6E4EF`): hide the BBCode tags and render children plainly
                        nodes.extend(children);
                        pos = next_pos;
                        continue;
                    }
                }
                "center" => BBCodeNode::Center(children),
                "right" => BBCodeNode::Right(children),
                "indent" => BBCodeNode::Indent(children),
                // Left/justify alignment tags in Standard mode render their children cleanly
                "left" | "justify" => {
                    nodes.extend(children);
                    pos = next_pos;
                    continue;
                }
                _ => {
                    nodes.extend(children);
                    pos = next_pos;
                    continue;
                }
            };
            nodes.push(node);
            pos = next_pos;
        }

        (nodes, len, len)
    }
}

fn find_ascii_case_insensitive(haystack: &str, needle_lower: &str) -> Option<usize> {
    let h = haystack.as_bytes();
    let n = needle_lower.as_bytes();
    if n.is_empty() || n.len() > h.len() {
        return None;
    }
    'outer: for i in 0..=h.len() - n.len() {
        for j in 0..n.len() {
            if h[i + j].to_ascii_lowercase() != n[j] {
                continue 'outer;
            }
        }
        return Some(i);
    }
    None
}

/// Find the index of the `]` that closes the tag whose opening `[` is at `open_idx`,
/// balancing any nested `[` / `]` pairs so parameters like `[collapse=[hr]Title[hr]]`
/// are captured in full instead of truncating at the first `]`.
pub(super) fn find_matching_close(input: &str, open_idx: usize) -> Option<usize> {
    let bytes = input.as_bytes();
    let mut depth = 1u32;
    let mut i = open_idx + 1;
    while i < bytes.len() {
        match bytes[i] {
            b'[' => depth += 1,
            b']' => {
                depth -= 1;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
        i += 1;
    }
    None
}

/// Pre-pass matching Horizon's `CoreBBCodeParser.parseEverything`: wraps bare URLs in `[url]...[/url]`
/// while skipping segments inside `[noparse]...[/noparse]`.
fn autolink_urls(input: &str) -> String {
    if !input.contains("://") {
        return input.to_string();
    }
    let mut result = String::with_capacity(input.len() + 16);
    let mut pos = 0;
    while pos < input.len() {
        if let Some(rel) = find_ascii_case_insensitive(&input[pos..], "[noparse]") {
            let segment = &input[pos..pos + rel];
            result.push_str(&autolink_segment(segment));
            let np_start = pos + rel;
            let after_open = np_start + "[noparse]".len();
            if let Some((_, np_end)) = find_closing_tag(input, after_open, "noparse") {
                result.push_str(&input[np_start..np_end]);
                pos = np_end;
            } else {
                result.push_str(&input[np_start..]);
                return result;
            }
        } else {
            result.push_str(&autolink_segment(&input[pos..]));
            break;
        }
    }
    result
}

fn autolink_segment(seg: &str) -> String {
    find_url_regex()
        .replace_all(seg, |caps: &regex::Captures| {
            if caps.get(1).is_some() {
                caps[0].to_string()
            } else {
                format!("[url]{}[/url]", &caps[2])
            }
        })
        .into_owned()
}

/// Return the byte range of a raw-text closing tag, including its optional parameter.
pub(super) fn find_closing_tag(input: &str, start: usize, tag: &str) -> Option<(usize, usize)> {
    for (offset, _) in input[start..].match_indices("[/") {
        let open = start + offset;
        let rest = input[open + 2..].trim_start();
        let Some(name) = rest.get(..tag.len()) else {
            continue;
        };
        if !name.eq_ignore_ascii_case(tag) {
            continue;
        }
        if rest[tag.len()..].trim_start().starts_with([']', '=']) {
            return find_matching_close(input, open).map(|end| (open, end + 1));
        }
    }
    None
}

fn coalesce_text(nodes: Vec<BBCodeNode>) -> Vec<BBCodeNode> {
    let mut out: Vec<BBCodeNode> = Vec::with_capacity(nodes.len());
    for node in nodes {
        let node = match node {
            BBCodeNode::Bold(c) => BBCodeNode::Bold(coalesce_text(c)),
            BBCodeNode::Italic(c) => BBCodeNode::Italic(coalesce_text(c)),
            BBCodeNode::Shaky(c) => BBCodeNode::Shaky(coalesce_text(c)),
            BBCodeNode::Underline(c) => BBCodeNode::Underline(coalesce_text(c)),
            BBCodeNode::Strikethrough(c) => BBCodeNode::Strikethrough(coalesce_text(c)),
            BBCodeNode::Sub(c) => BBCodeNode::Sub(coalesce_text(c)),
            BBCodeNode::Sup(c) => BBCodeNode::Sup(coalesce_text(c)),
            BBCodeNode::Big(c) => BBCodeNode::Big(coalesce_text(c)),
            BBCodeNode::Small(c) => BBCodeNode::Small(coalesce_text(c)),
            BBCodeNode::Heading(c) => BBCodeNode::Heading(coalesce_text(c)),
            BBCodeNode::Quote(c) => BBCodeNode::Quote(coalesce_text(c)),
            BBCodeNode::Center(c) => BBCodeNode::Center(coalesce_text(c)),
            BBCodeNode::Right(c) => BBCodeNode::Right(coalesce_text(c)),
            BBCodeNode::Indent(c) => BBCodeNode::Indent(coalesce_text(c)),
            BBCodeNode::Spoiler(c) => BBCodeNode::Spoiler(coalesce_text(c)),
            BBCodeNode::Color { color, children } => BBCodeNode::Color {
                color,
                children: coalesce_text(children),
            },
            BBCodeNode::Collapse { title, children } => BBCodeNode::Collapse {
                title,
                children: coalesce_text(children),
            },
            other => other,
        };
        match (out.last_mut(), node) {
            (Some(BBCodeNode::Text(prev)), BBCodeNode::Text(next)) => prev.push_str(&next),
            (_, n) => out.push(n),
        }
    }
    out
}
