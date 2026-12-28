//! Prepare logical lines once, independent of available width, theme and UI state.
use super::{flatten_inline_items, BBCodeNode, InlineItem, TextStyleState, INLINE_ICON_SIZE};

#[derive(Default)]
pub(crate) struct PreparedText {
    pub(super) lines: Vec<Line>,
    pub(super) mosaics: Vec<super::mosaics::Rectangle>,
    pub(super) has_eicon: bool,
}

#[derive(Default)]
pub(super) struct Line {
    pub items: Vec<Item>,
    pub icon_height: f32,
}

pub(super) enum Item {
    Text(String, TextStyleState),
    Widget(BBCodeNode, TextStyleState),
    Container(Container, PreparedText, TextStyleState),
}

pub(super) enum Container {
    Heading,
    Quote,
    Aligned,
    Indent,
    Collapse { title: String, id: usize },
    Spoiler { id: usize },
}

impl PreparedText {
    pub fn new(nodes: &[BBCodeNode]) -> Self {
        Self::prepare(nodes, TextStyleState::default(), &mut 0)
    }

    fn prepare(nodes: &[BBCodeNode], style: TextStyleState, next_id: &mut usize) -> Self {
        let mut items = Vec::with_capacity(nodes.len());
        flatten_inline_items(nodes, style, &mut items);
        let mut doc = Self::default();
        let mut line = Line::default();
        for item in items {
            let item = match item {
                InlineItem::Newline => {
                    doc.lines.push(std::mem::take(&mut line));
                    continue;
                }
                InlineItem::TextSpan { text, style } => Item::Text(text.to_owned(), style),
                InlineItem::Widget { node, style } => Item::prepare_widget(node, style, next_id),
            };
            // A block owns its line even when wrapped in inline formatting.
            let block = item.is_block();
            if block && !line.items.is_empty() {
                doc.lines.push(std::mem::take(&mut line));
            }
            match &item {
                Item::Widget(BBCodeNode::EIcon(_), _) => {
                    doc.has_eicon = true;
                    line.icon_height = INLINE_ICON_SIZE;
                }
                Item::Widget(BBCodeNode::Icon(_), _) => {
                    line.icon_height = INLINE_ICON_SIZE;
                }
                Item::Container(kind, body, _) => {
                    doc.has_eicon |= body.has_eicon;
                    if matches!(kind, Container::Spoiler { .. }) {
                        for child in &body.lines {
                            line.icon_height = line.icon_height.max(child.icon_height);
                        }
                    }
                }
                _ => {}
            }
            line.items.push(item);
            if block {
                doc.lines.push(std::mem::take(&mut line));
            }
        }
        doc.lines.push(line);
        if doc.has_eicon {
            doc.mosaics = super::mosaics::detect(&doc.lines);
        }
        doc
    }
}

impl Item {
    fn is_block(&self) -> bool {
        match self {
            Self::Text(..) | Self::Container(Container::Spoiler { .. }, ..) => false,
            Self::Container(..) => true,
            Self::Widget(node, _) => {
                matches!(
                    node,
                    BBCodeNode::Hr
                        | BBCodeNode::InlineImage { .. }
                        | BBCodeNode::VisualiserCompare { .. }
                )
            }
        }
    }

    fn prepare_widget(node: &BBCodeNode, mut style: TextStyleState, next_id: &mut usize) -> Self {
        use BBCodeNode as N;
        // Assign IDs in source order, including the contents of closed cards.
        let mut allocate_id = || {
            let id = *next_id;
            *next_id += 1;
            id
        };
        let (kind, children) = match node {
            N::Heading(c) => {
                style.tags.heading = true;
                style.scale *= 1.5;
                (Container::Heading, c)
            }
            N::Center(c) | N::Right(c) => {
                style.halign = if matches!(node, N::Center(_)) {
                    egui::Align::Center
                } else {
                    egui::Align::Max
                };
                (Container::Aligned, c)
            }
            N::Indent(c) => (Container::Indent, c),
            N::Quote(c) => {
                style.tags.quote = true;
                (Container::Quote, c)
            }
            N::Collapse { title, children } => (
                Container::Collapse {
                    title: title.clone(),
                    id: allocate_id(),
                },
                children,
            ),
            N::Spoiler(c) => {
                style.tags.spoiler = true;
                (Container::Spoiler { id: allocate_id() }, c)
            }

            N::Hr
            | N::InlineImage { .. }
            | N::Icon(_)
            | N::EIcon(_)
            | N::Url { .. }
            | N::User(_)
            | N::Channel { .. }
            | N::VisualiserCompare { .. } => return Self::Widget(node.clone(), style),
            N::Text(_)
            | N::Bold(_)
            | N::Italic(_)
            | N::Shaky(_)
            | N::Underline(_)
            | N::Strikethrough(_)
            | N::Sub(_)
            | N::Sup(_)
            | N::Small(_)
            | N::Big(_)
            | N::Color { .. } => {
                unreachable!("flatten_inline_items consumes inline formatting")
            }
        };

        let body = PreparedText::prepare(children, style, next_id);
        Self::Container(kind, body, style)
    }
}
