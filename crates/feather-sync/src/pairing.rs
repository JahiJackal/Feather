use super::*;

pub struct Prompt {
    pub input: String,
    pub(super) peer: Device,
    pub(super) code: String,
    pub(super) reply: mpsc::Sender<Option<String>>,
    pub(super) started: Instant,
}

impl Prompt {
    pub fn name(&self) -> &str {
        &self.peer.name
    }
    pub fn code(&self) -> &str {
        &self.code
    }
    pub fn seconds_left(&self) -> u64 {
        TIMEOUT.saturating_sub(self.started.elapsed()).as_secs()
    }
    pub fn submit(&self) {
        if self.code.is_empty()
            && self.input.len() == 6
            && self.input.bytes().all(|n| n.is_ascii_digit())
        {
            let _ = self.reply.send(Some(self.input.clone()));
        }
    }
    pub fn cancel(&self) {
        let _ = self.reply.send(None);
    }
}
