//! Progress for the single active connection, shared by manual and scheduled sync.
use super::*;
pub fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;
    let b = bytes as f64;
    if b >= GB {
        format!("{:.2} GB", b / GB)
    } else if b >= MB {
        format!("{:.1} MB", b / MB)
    } else if b >= KB {
        format!("{:.1} KB", b / KB)
    } else {
        format!("{bytes} B")
    }
}

#[derive(Clone, Copy)]
pub(super) enum Update {
    Scan,
    Pass {
        sending: bool,
        second: bool,
        full: bool,
    },
    Conversation {
        index: usize,
        total: Option<usize>,
    },
    Bytes {
        done: usize,
        total: usize,
    },
    Merge,
    Pins,
    Confirm,
}

#[derive(Default)]
pub(super) struct Progress {
    full: bool,
    sending: bool,
    second: bool,
    confirming: bool,
    index: usize,
    total: Option<usize>,
    bytes: Option<(usize, usize)>,
    stage: &'static str,
    updated: Option<Instant>,
}

impl Progress {
    pub fn apply(&mut self, event: Update) {
        match event {
            Update::Scan => self.stage = "Finding changed logs",
            Update::Pass {
                sending,
                second,
                full,
            } => {
                *self = Self {
                    full,
                    sending,
                    second,
                    stage: if sending {
                        "Scanning local logs"
                    } else {
                        "Waiting for remote logs"
                    },
                    ..Self::default()
                };
            }
            Update::Conversation { index, total } => {
                self.index = index;
                self.total = total.filter(|&n| n >= index && index > 0);
                self.bytes = None;
                self.stage = if self.sending {
                    "Checking local logs"
                } else {
                    "Checking remote logs"
                };
            }
            Update::Bytes { done, total } => {
                self.bytes = Some((done, total));
                self.stage = if self.sending { "Sending" } else { "Receiving" };
            }
            Update::Merge => {
                self.stage = if self.sending {
                    "Waiting for remote merge"
                } else {
                    "Merging messages"
                };
            }
            Update::Pins => {
                self.stage = "Syncing pins & data";
                self.index = 0;
                self.bytes = None;
            }
            Update::Confirm => {
                self.stage = "Confirming sync";
                self.confirming = true;
                self.index = 0;
                self.bytes = None;
            }
        }
        self.updated = Some(Instant::now());
    }

    // Each direction gets half the bar, with partial credit for chunks
    // of the current log. Only selected conversations count toward the total.
    fn fraction(&self) -> f32 {
        if self.confirming {
            return 0.999;
        }
        let base = if self.second { 0.5 } else { 0.0 };
        let Some(total) = self.total else { return base };
        let part = self
            .bytes
            .map_or(0., |(done, size)| done as f32 / size.max(1) as f32);
        (base + 0.5 * (self.index.saturating_sub(1) as f32 + part) / total as f32).min(0.999)
    }

    fn percent(&self) -> Option<u8> {
        (self.total.is_some() || self.confirming).then(|| (self.fraction() * 100.).floor() as u8)
    }

    // Discovery, connection retries and pairing do not transfer any logs.
    pub fn activity(&self) -> Option<String> {
        self.updated?;
        Some(match self.percent() {
            Some(percent) => format!("Syncing {percent}%"),
            None => "Syncing".into(),
        })
    }

    pub fn show(&self, ui: &mut egui::Ui) {
        ui.ctx().request_repaint_after(Duration::from_millis(100));
        let idle = self.updated.map_or(0, |t| t.elapsed().as_secs());
        let fraction = self.fraction();
        let mut label = if self.updated.is_none() {
            "Connecting…".to_owned()
        } else {
            self.stage.to_owned()
        };
        if self.full {
            label.insert_str(0, "Full check · ");
        }
        if self.index > 0 {
            label.push_str(&format!(" · Conversation {}", self.index));
            if let Some(total) = self.total {
                label.push_str(&format!(" of {total}"));
            }
        }
        if let Some((done, total)) = self.bytes {
            label.push_str(&format!(
                " · {} / {}",
                format_bytes(done as u64),
                format_bytes(total as u64)
            ));
        }
        ui.label(label);
        let mut bar = egui::ProgressBar::new(fraction).animate(idle < 5);
        if let Some(percent) = self.percent() {
            bar = bar.text(format!("{percent}%"));
        }
        ui.add(bar);
        if idle >= 5 {
            ui.small(format!("Last progress {idle}s ago"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_pass_progress_counts_chunks_and_resets_for_unknown_totals() {
        let mut p = Progress::default();
        assert_eq!(p.activity(), None);
        p.apply(Update::Pass {
            sending: true,
            second: false,
            full: false,
        });
        p.apply(Update::Conversation {
            index: 2,
            total: Some(4),
        });
        assert_eq!(p.fraction(), 0.125);
        p.apply(Update::Bytes {
            done: 500,
            total: 1000,
        });
        assert_eq!(p.fraction(), 0.1875);
        assert_eq!(p.activity().as_deref(), Some("Syncing 18%"));
        p.apply(Update::Pass {
            sending: false,
            second: true,
            full: false,
        });
        p.apply(Update::Conversation {
            index: 1,
            total: None,
        });
        assert_eq!(p.fraction(), 0.5);
        assert_eq!(p.activity().as_deref(), Some("Syncing"));
        assert!(p.bytes.is_none());
        p.apply(Update::Conversation {
            index: 3,
            total: Some(3),
        });
        p.apply(Update::Bytes {
            done: 1000,
            total: 1000,
        });
        p.apply(Update::Merge);
        assert!(p.fraction() > 0.99 && p.fraction() < 1.0);
    }
}
