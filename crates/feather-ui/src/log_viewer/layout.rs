//! Positions are indices in the complete filtered list, so prepending
//! another page doesn't invalidate measurements or the scroll anchor.
use crate::bbcode_render::PreparedText;
use fchat_bbcode::BBCodeParser;
use std::{collections::HashMap, ops::Range};

#[derive(Default)]
pub(super) struct FeedLayout {
    offsets: Vec<f32>,
    measured: Vec<f32>,
    tags: Vec<String>,
    parser: BBCodeParser,
    bodies: HashMap<usize, PreparedText>,
}

impl FeedLayout {
    pub fn prepare(&mut self, count: usize, tags: &[String]) {
        if self.tags != tags || self.offsets.len() != count + 1 {
            self.tags = tags.to_vec();
            self.parser = BBCodeParser::chat().with_disallowed(tags.iter().cloned());
            self.bodies.clear();
            self.offsets = (0..=count).map(|i| i as f32 * 56.0).collect();
        }
    }

    pub fn offset(&self, start: usize, index: usize) -> f32 {
        self.offsets[index] - self.offsets[start]
    }

    pub fn first_row(&self, start: usize, y: f32) -> usize {
        let target = self.offsets[start] + y.max(0.0);
        self.offsets
            .partition_point(|&offset| offset <= target)
            .saturating_sub(1)
            .clamp(start, self.offsets.len() - 2)
    }

    pub fn body(&mut self, index: usize, text: &str) -> &PreparedText {
        self.bodies
            .entry(index)
            .or_insert_with(|| PreparedText::new(&self.parser.parse(text)))
    }

    pub fn measure(&mut self, height: f32) {
        self.measured.push(height);
    }

    /// Keep prepared BBCode only around the viewport. Correct the suffix
    /// once per pass, and leave it untouched when the row heights are stable.
    pub fn finish(&mut self, first: usize) -> Range<usize> {
        let end = first + self.measured.len();
        let old_end = self.offsets[end];
        for (index, height) in (first..end).zip(self.measured.drain(..)) {
            self.offsets[index + 1] = self.offsets[index] + height;
        }
        let delta = self.offsets[end] - old_end;
        if delta != 0.0 {
            for y in &mut self.offsets[end + 1..] {
                *y += delta;
            }
        }
        self.bodies.retain(|i, _| (first..end).contains(i));
        first..end
    }

    #[cfg(test)]
    pub fn cached_rows(&self) -> usize {
        self.bodies.len()
    }
}
