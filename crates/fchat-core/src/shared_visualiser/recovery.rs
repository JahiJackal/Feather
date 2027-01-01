use super::{Packet, Phase, Sharing};
use fchat_storage::{BacklogPage, LogMessageType, LogStore};

const MAX_AGE: i64 = 12 * 60 * 60;

/// Closing can happen with DM logging disabled or after a silent local stop.
/// A stop suppresses replay of older logs for the rest of their lifetime.
#[derive(Debug)]
pub(crate) struct ClosedComparison {
    pub expires: i64,
    pub state: Option<Box<Sharing>>,
}

impl ClosedComparison {
    pub fn new(state: Option<Box<Sharing>>, now: i64) -> Self {
        let state = state.and_then(|s| s.reopen(now));
        Self {
            expires: state.as_ref().map_or(now, |s| s.last_action) + MAX_AGE,
            state,
        }
    }
}

impl Sharing {
    /// Keep only a confirmed comparison, never a queued action.
    pub(crate) fn reopen(mut self: Box<Self>, now: i64) -> Option<Box<Self>> {
        if self.phase != Phase::Active || !(0..=MAX_AGE).contains(&(now - self.last_action)) {
            return None;
        }
        self.undo();
        Some(self)
    }

    /// Walk backwards only until we find the current invitation. The invitation
    /// can predate the cutoff when a more recent change kept it alive.
    pub(crate) fn recover(
        logs: &LogStore,
        me: &str,
        partner: &str,
        first: &BacklogPage,
        now: i64,
    ) -> Option<Box<Self>> {
        let mut events = Vec::new();
        let mut page = first;
        let mut older;
        let mut id = None;
        loop {
            for (_, record) in page.records.iter().rev() {
                let time = record.time.timestamp();
                if events.is_empty() && time < now - MAX_AGE {
                    return None;
                }
                if time > now || record.msg_type != LogMessageType::Action {
                    continue;
                }
                let sender = if record.sender.eq_ignore_ascii_case(me) {
                    0
                } else if record.sender.eq_ignore_ascii_case(partner) {
                    1
                } else {
                    continue;
                };
                let Some((_, packet)) = Packet::extract_action(&record.text) else {
                    continue;
                };
                match packet {
                    Packet::End(_) => return None,
                    Packet::Invite(session, mut heights, both) => {
                        if id != Some(session) {
                            return None;
                        }
                        if sender == 1 {
                            heights.swap(0, 1);
                        }
                        let (other, accepted, Packet::Accept(_)) = events.pop()? else {
                            return None;
                        };
                        if other == sender {
                            return None;
                        }
                        let mut state = Box::new(Self::new(session, heights, both, Phase::Active));
                        state.last_action = accepted;
                        for (owner, at, packet) in events.into_iter().rev() {
                            if let Packet::Update(_, changes, reference) = packet {
                                if state.apply_update(changes, reference, owner) {
                                    state.last_action = at;
                                }
                            }
                        }
                        return state.reopen(now);
                    }
                    Packet::Accept(session) | Packet::Update(session, _, _) => {
                        if *id.get_or_insert(session) != session {
                            return None;
                        }
                        events.push((sender, time, packet));
                    }
                }
            }
            if page.before == 0 {
                return None;
            }
            older = logs
                .backlog_page(me, partner, Some(page.before), 256)
                .ok()?;
            page = &older;
        }
    }
}
