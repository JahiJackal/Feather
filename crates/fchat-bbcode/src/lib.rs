pub mod mosaic;
mod parser;
pub use parser::SourceTag;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::sync::OnceLock;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BBCodeColor {
    Red,
    Blue,
    White,
    Yellow,
    Pink,
    Gray,
    Green,
    Orange,
    Purple,
    Black,
    Brown,
    Cyan,
}

impl BBCodeColor {
    pub const ALL: [BBCodeColor; 12] = [
        BBCodeColor::Red,
        BBCodeColor::Orange,
        BBCodeColor::Yellow,
        BBCodeColor::Green,
        BBCodeColor::Cyan,
        BBCodeColor::Blue,
        BBCodeColor::Purple,
        BBCodeColor::Pink,
        BBCodeColor::Brown,
        BBCodeColor::White,
        BBCodeColor::Gray,
        BBCodeColor::Black,
    ];

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "red" => Some(Self::Red),
            "blue" => Some(Self::Blue),
            "white" => Some(Self::White),
            "yellow" => Some(Self::Yellow),
            "pink" => Some(Self::Pink),
            "gray" => Some(Self::Gray),
            "green" => Some(Self::Green),
            "orange" => Some(Self::Orange),
            "purple" => Some(Self::Purple),
            "black" => Some(Self::Black),
            "brown" => Some(Self::Brown),
            "cyan" => Some(Self::Cyan),
            _ => None,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Red => "red",
            Self::Blue => "blue",
            Self::White => "white",
            Self::Yellow => "yellow",
            Self::Pink => "pink",
            Self::Gray => "gray",
            Self::Green => "green",
            Self::Orange => "orange",
            Self::Purple => "purple",
            Self::Black => "black",
            Self::Brown => "brown",
            Self::Cyan => "cyan",
        }
    }

    /// RGB colors matching Horizon's `_flist_derived.scss` & `_default_derived.scss`.
    pub fn rgb(&self, dark_theme: bool) -> (u8, u8, u8) {
        match self {
            Self::Red => (0xff, 0x33, 0x33),
            Self::Blue => (0x33, 0x88, 0xff),
            Self::White => {
                if dark_theme {
                    (0xff, 0xff, 0xff)
                } else {
                    (0x44, 0x44, 0x44)
                }
            }
            Self::Yellow => (0xff, 0xe8, 0x33),
            Self::Pink => (0xff, 0x99, 0xcc),
            Self::Gray => (0x9e, 0x9e, 0xbe),
            Self::Green => (0x33, 0xdd, 0x55),
            Self::Orange => (0xff, 0x77, 0x22),
            Self::Purple => (0xaa, 0x55, 0xff),
            Self::Black => {
                if dark_theme {
                    (0x78, 0x78, 0x96)
                } else {
                    (0x11, 0x11, 0x11)
                }
            }
            Self::Brown => (0xb5, 0x88, 0x52),
            Self::Cyan => (0x33, 0xee, 0xff),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BBCodeNode {
    Text(String),
    Bold(Vec<BBCodeNode>),
    Italic(Vec<BBCodeNode>),
    Shaky(Vec<BBCodeNode>),
    Underline(Vec<BBCodeNode>),
    Strikethrough(Vec<BBCodeNode>),
    Sub(Vec<BBCodeNode>),
    Sup(Vec<BBCodeNode>),
    Big(Vec<BBCodeNode>),
    Small(Vec<BBCodeNode>),
    Heading(Vec<BBCodeNode>),
    Quote(Vec<BBCodeNode>),
    Center(Vec<BBCodeNode>),
    Right(Vec<BBCodeNode>),
    Indent(Vec<BBCodeNode>),
    Hr,
    Collapse {
        title: String,
        children: Vec<BBCodeNode>,
    },
    Color {
        color: BBCodeColor,
        children: Vec<BBCodeNode>,
    },
    Spoiler(Vec<BBCodeNode>),
    Url {
        href: String,
        label: String,
        domain: String,
    },
    User(String),
    Icon(String),
    EIcon(String),
    InlineImage {
        id: String,
        alt: String,
    },
    Channel {
        id: String,
        title: String,
    },
    /// Feather-only shareable Visualiser comparison snapshot embedded inside `[i=fvis1://...]<summary>[/i]`.
    /// Other F-Chat clients ignore the parameter and render `<summary>` as plain italic text.
    VisualiserCompare {
        payload: String,
        summary: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParserMode {
    Chat,
    Standard,
}

#[derive(Debug, Clone)]
pub struct BBCodeParser {
    pub mode: ParserMode,
    pub make_links_clickable: bool,
    pub disallowed_tags: HashSet<String>,
}

impl Default for BBCodeParser {
    fn default() -> Self {
        Self::chat()
    }
}

/// Strip decorative `[hr]` tags (case-insensitive) from a collapse title.
fn strip_hr_tags(s: &str) -> String {
    const NEEDLE: &[u8] = b"[hr]";
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if i + NEEDLE.len() <= bytes.len()
            && bytes[i..i + NEEDLE.len()].eq_ignore_ascii_case(NEEDLE)
        {
            i += NEEDLE.len();
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn is_valid_name(s: &str) -> bool {
    !s.is_empty()
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == ' ')
}

fn url_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r#"^((?:https?|ftps?|irc)://[^\s/$.?#"']+\.[^\s"]+)$"#).expect("valid url regex")
    })
}

fn find_url_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r#"(?i)(\[url[=\]]\s*)?((?:https?|ftps?|irc)://[^\s/$.?#"']+\.[^\s"\[\]]+)"#)
            .expect("valid find url regex")
    })
}

fn build_text_tag(tag: &str, param: Option<&str>, content: &str) -> Option<BBCodeNode> {
    match tag {
        "noparse" => Some(BBCodeNode::Text(content.to_string())),
        "user" => {
            let clean = content.replace(['\r', '\n'], "").trim().to_string();
            if is_valid_name(&clean) {
                Some(BBCodeNode::User(clean))
            } else {
                None
            }
        }
        "icon" => {
            let clean = content.replace(['\r', '\n'], "").trim().to_string();
            if is_valid_name(&clean) {
                Some(BBCodeNode::Icon(clean))
            } else {
                None
            }
        }
        "eicon" => {
            let clean = content.replace(['\r', '\n'], "").trim().to_string();
            if is_valid_name(&clean) {
                Some(BBCodeNode::EIcon(clean))
            } else {
                None
            }
        }
        "channel" => {
            let clean = content.trim().to_string();
            if clean.is_empty() {
                None
            } else {
                Some(BBCodeNode::Channel {
                    id: clean.clone(),
                    title: clean,
                })
            }
        }
        "session" => {
            let id = content.trim().to_string();
            let title = param.unwrap_or(content).trim().to_string();
            if id.is_empty() {
                None
            } else {
                Some(BBCodeNode::Channel { id, title })
            }
        }
        "img" => {
            let id = param.unwrap_or("").trim();
            if !id.is_empty() && id.chars().all(|c| c.is_ascii_digit()) {
                Some(BBCodeNode::InlineImage {
                    id: id.to_string(),
                    alt: content.trim().to_string(),
                })
            } else {
                None
            }
        }
        "url" => {
            let (raw_url, label) = match param {
                Some(p) if !p.trim().is_empty() => (p.trim(), content.trim()),
                _ => (content.trim(), content.trim()),
            };
            let mut href = raw_url.replace(' ', "%20");
            if href.to_ascii_lowercase().starts_with("www.") {
                href = format!("https://{href}");
            }
            if !url_regex().is_match(&href) {
                return Some(BBCodeNode::Text(format!("[BAD URL] {raw_url}")));
            }
            let domain = extract_domain(&href);
            let display_label = if label.is_empty() {
                href.clone()
            } else {
                label.to_string()
            };
            Some(BBCodeNode::Url {
                href,
                label: display_label,
                domain,
            })
        }
        _ => None,
    }
}

fn extract_domain(url: &str) -> String {
    let after_scheme = url.split_once("://").map(|(_, rest)| rest).unwrap_or(url);
    let host = after_scheme.split('/').next().unwrap_or(after_scheme);
    let host_no_port = host.split(':').next().unwrap_or(host);
    host_no_port.to_string()
}

fn plain_text_from_nodes(nodes: &[BBCodeNode]) -> String {
    let mut out = String::new();
    for node in nodes {
        match node {
            BBCodeNode::Text(t) => out.push_str(t),
            BBCodeNode::Bold(c)
            | BBCodeNode::Italic(c)
            | BBCodeNode::Shaky(c)
            | BBCodeNode::Underline(c)
            | BBCodeNode::Strikethrough(c)
            | BBCodeNode::Sub(c)
            | BBCodeNode::Sup(c)
            | BBCodeNode::Big(c)
            | BBCodeNode::Small(c)
            | BBCodeNode::Heading(c)
            | BBCodeNode::Quote(c)
            | BBCodeNode::Center(c)
            | BBCodeNode::Right(c)
            | BBCodeNode::Indent(c)
            | BBCodeNode::Spoiler(c)
            | BBCodeNode::Collapse { children: c, .. }
            | BBCodeNode::Color { children: c, .. } => out.push_str(&plain_text_from_nodes(c)),
            BBCodeNode::Url { label, .. } => out.push_str(label),
            BBCodeNode::User(u) => out.push_str(u),
            BBCodeNode::Channel { title, .. } => out.push_str(title),
            BBCodeNode::VisualiserCompare { summary, .. } => out.push_str(summary),
            _ => {}
        }
    }
    out
}

/// Strip BBCode for desktop notifications / plain-text previews (matches Horizon's `electron/notifications.ts`).
pub fn strip_bbcode_for_notification(input: &str) -> String {
    static RE_SPOILER: OnceLock<Regex> = OnceLock::new();
    static RE_EICON: OnceLock<Regex> = OnceLock::new();
    static RE_URL_PARAM: OnceLock<Regex> = OnceLock::new();
    static RE_TAGS: OnceLock<Regex> = OnceLock::new();

    let s = RE_SPOILER
        .get_or_init(|| Regex::new(r"(?is)\[spoiler\].*?\[/spoiler(?:=[^\]]*)?\]").unwrap())
        .replace_all(input, "██████");
    let s = RE_EICON
        .get_or_init(|| Regex::new(r"(?i)\[eicon\]([^\[]+)\[/eicon(?:=[^\]]*)?\]").unwrap())
        .replace_all(&s, ":$1:");
    let s = RE_URL_PARAM
        .get_or_init(|| Regex::new(r"(?i)\[url=([^\]]+)\]\s*\[/url(?:=[^\]]*)?\]").unwrap())
        .replace_all(&s, "$1");
    let s = RE_TAGS
        .get_or_init(|| Regex::new(r"\[/?[a-zA-Z]+(?:=[^\]]*)?\]").unwrap())
        .replace_all(&s, "");
    s.trim().to_string()
}

/// Horizon's `formatEiconMessage` helper: prepends a newline when consecutive lines contain `[eicon]`
/// so multi-row eicon mosaics align cleanly.
pub fn format_eicon_message(input: &str) -> String {
    let lines: Vec<&str> = input.lines().collect();
    if lines.len() < 2 {
        return input.to_string();
    }
    let has_consecutive_eicons = lines.windows(2).any(|w| {
        w[0].to_ascii_lowercase().contains("[eicon]")
            && w[1].to_ascii_lowercase().contains("[eicon]")
    });
    if !has_consecutive_eicons {
        return input.to_string();
    }
    if input.starts_with("/me ") {
        format!("/me\n{}", &input[4..])
    } else if !input.starts_with('\n') && !input.starts_with('/') {
        format!("\n{input}")
    } else {
        input.to_string()
    }
}

/// Safely truncate BBCode text to at most `max_visible_chars` visible characters without ever
/// cutting inside a `[tag]` or splitting an atomic tag (`[eicon]...[/eicon]`, `[icon]...[/icon]`,
/// `[user]...[/user]`, `[url=...]...[/url]`, `[session=...]...[/session]`, `[channel]...[/channel]`,
/// `[img=...]...[/img]`, `[noparse]...[/noparse]`).
///
/// Automatically closes any still-open formatting tags so the result always parses cleanly.
/// Returns `None` if `input` already fits within `max_visible_chars`.
pub fn truncate_bbcode_safe(input: &str, max_visible_chars: usize) -> Option<String> {
    const ATOMIC_TAGS: &[&str] = &[
        "eicon", "icon", "user", "channel", "session", "url", "img", "noparse",
    ];
    const CONTAINER_TAGS: &[&str] = &[
        "b", "i", "u", "s", "sub", "sup", "big", "small", "color", "spoiler", "quote", "indent",
        "heading", "left", "center", "right", "justify", "collapse",
    ];

    let bytes = input.as_bytes();
    let lower = input.to_ascii_lowercase();
    let mut i = 0usize;
    let mut visible = 0usize;
    let mut truncated = false;
    let mut out = String::with_capacity(input.len().min(max_visible_chars * 2 + 64));
    let mut open_stack: Vec<String> = Vec::new();

    while i < bytes.len() {
        if bytes[i] == b'[' {
            if let Some(close) = parser::find_matching_close(input, i) {
                let tag_end = close + 1;
                let inner = &lower[i + 1..close];
                let is_closing = inner.starts_with('/');
                let name_part = if is_closing { &inner[1..] } else { inner };
                let tag_name = name_part.split('=').next().unwrap_or("").trim();

                if !is_closing && ATOMIC_TAGS.contains(&tag_name) {
                    if let Some((end, full_end)) =
                        parser::find_closing_tag(input, tag_end, tag_name)
                    {
                        let cost = if matches!(tag_name, "eicon" | "icon" | "img") {
                            4
                        } else {
                            input[tag_end..end].chars().count().max(4)
                        };
                        if visible + cost > max_visible_chars && visible > 0 {
                            truncated = true;
                            break;
                        }
                        out.push_str(&input[i..full_end]);
                        visible += cost;
                        i = full_end;
                        continue;
                    }
                } else if CONTAINER_TAGS.contains(&tag_name) {
                    if is_closing {
                        if let Some(pos) = open_stack.iter().rposition(|t| t == tag_name) {
                            open_stack.remove(pos);
                        }
                    } else {
                        open_stack.push(tag_name.to_string());
                    }
                    out.push_str(&input[i..tag_end]);
                    i = tag_end;
                    continue;
                }
            }
        }

        if visible >= max_visible_chars {
            truncated = true;
            break;
        }
        let ch = input[i..].chars().next().unwrap();
        out.push(ch);
        visible += 1;
        i += ch.len_utf8();
    }

    if !truncated {
        return None;
    }

    // Trim trailing spaces before ellipsis
    while out.ends_with(' ') || out.ends_with('\t') {
        out.pop();
    }
    out.push_str("...");
    for tag in open_stack.into_iter().rev() {
        out.push_str("[/");
        out.push_str(&tag);
        out.push(']');
    }
    Some(out)
}

#[cfg(test)]
mod tests;
