//! The local user is always index zero. Pending clicks replay on top of
//! received edits until actually dispatched, including during throttling.
mod recovery;
mod summary;
use fchat_protocol::{
    shared_visualiser::{valid_height, Packet},
    MAX_LENGTH_CM, MIN_LENGTH_CM,
};
pub(crate) use recovery::ClosedComparison;
use std::time::{Duration, Instant};
pub use summary::length;

pub const WINDOW: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Inviting,
    Waiting,
    Offered,
    Joining,
    Active,
    Ending,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Edit {
    Multiply(f64),
    Add(f64),
    Percent(f64),
    Set(f64),
    Reset,
}

#[derive(Debug, Clone)]
pub struct Sharing {
    id: u64,
    last_action: i64,
    phase: Phase,
    initial: [f64; 2],
    both: bool,
    committed: [f64; 2],
    revisions: [u32; 2],
    reference: (u32, Option<u8>),
    pending_reference: Option<Option<u8>>,
    edits: [Vec<Edit>; 2],
    due: Option<Instant>,
    pub paused: Option<&'static str>,
    pub collapsed: bool,
}

impl Sharing {
    fn new(id: u64, initial: [f64; 2], both: bool, phase: Phase) -> Self {
        Self {
            id,
            last_action: chrono::Utc::now().timestamp(),
            phase,
            initial,
            both,
            committed: initial,
            revisions: [0; 2],
            reference: (0, None),
            pending_reference: None,
            edits: Default::default(),
            due: None,
            paused: None,
            collapsed: false,
        }
    }

    pub fn invite(initial: [f64; 2], both: bool) -> Option<Self> {
        if !initial.into_iter().all(valid_height) {
            return None;
        }
        let mut state = Self::new(rand::random(), initial, both, Phase::Inviting);
        state.due = Some(Instant::now());
        Some(state)
    }

    pub fn session_id(&self) -> u64 {
        self.id
    }

    pub fn initial_heights(&self) -> [f64; 2] {
        self.initial
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }
    pub fn both(&self) -> bool {
        self.both
    }
    pub fn due(&self) -> Option<Instant> {
        self.due
    }

    pub fn accept(&mut self) {
        if self.phase == Phase::Offered {
            self.phase = Phase::Joining;
            self.due = Some(Instant::now());
        }
    }

    pub fn end(&mut self) {
        self.undo();
        self.phase = Phase::Ending;
        self.due = Some(Instant::now());
    }

    pub fn undo(&mut self) {
        self.pending_reference = None;
        self.edits = Default::default();
        self.due = None;
    }

    pub fn reference(&self) -> Option<u8> {
        self.pending_reference.unwrap_or(self.reference.1)
    }

    pub fn set_reference(&mut self, object: Option<u8>, now: Instant) {
        if self.phase != Phase::Active || self.paused.is_some() {
            return;
        }
        self.pending_reference = Some(object);
        self.due.get_or_insert(now + WINDOW);
        self.remove_cancelled();
    }

    pub fn heights(&self) -> [f64; 2] {
        std::array::from_fn(|i| {
            self.edits[i].iter().fold(self.committed[i], |h, e| {
                match *e {
                    Edit::Multiply(x) => h * x,
                    Edit::Add(x) => h + x,
                    Edit::Percent(x) => h * (1. + x / 100.),
                    Edit::Set(x) => x,
                    Edit::Reset => self.initial[i],
                }
                .clamp(MIN_LENGTH_CM, MAX_LENGTH_CM)
            })
        })
    }

    pub fn edit(&mut self, i: usize, edit: Edit, now: Instant) {
        if self.phase != Phase::Active
            || self.paused.is_some()
            || i > 1
            || (i == 1 && !self.both)
            || self.edits[i].len() >= 1024
        {
            return;
        }
        let valid = match edit {
            Edit::Multiply(x) => x.is_finite() && x > 0.,
            Edit::Add(x) => x.is_finite(),
            Edit::Percent(x) => x.is_finite() && x > -100.,
            Edit::Set(x) => valid_height(x),
            Edit::Reset => true,
        };
        if !valid {
            return;
        }
        self.edits[i].push(edit);
        self.due.get_or_insert(now + WINDOW);
        self.remove_cancelled();
    }

    fn remove_cancelled(&mut self) {
        for (i, h) in self.heights().into_iter().enumerate() {
            if (self.committed[i] - h).abs() <= self.committed[i] * 1e-12 {
                self.edits[i].clear();
            }
        }
        if self.pending_reference == Some(self.reference.1) {
            self.pending_reference = None;
        }
        if self.pending_reference.is_none() && self.edits.iter().all(Vec::is_empty) {
            self.due = None;
        }
    }

    pub fn preview(&self, partner: &str) -> Option<String> {
        self.due?;
        let mut action: String = match self.phase {
            Phase::Inviting => format!("invited {partner} to share a size comparison"),
            Phase::Joining => "accepted the shared size comparison".into(),
            Phase::Ending => "ended the shared size comparison".into(),
            Phase::Active => {
                let heights = self.heights();
                if self.edits.iter().all(|v| v.last() == Some(&Edit::Reset)) {
                    "restored both characters to their original sizes".into()
                } else {
                    (0..2)
                        .filter(|&i| !self.edits[i].is_empty())
                        .map(|i| {
                            summary::describe(
                                &self.edits[i],
                                self.committed[i],
                                heights[i],
                                (i == 1).then_some(partner),
                            )
                        })
                        .collect::<Vec<_>>()
                        .join(" and ")
                }
            }
            _ => return None,
        };
        if let Some(next) = self.pending_reference {
            if !action.is_empty() {
                action.push_str(" and ");
            }
            action.push_str(match (self.reference.1, next) {
                (_, None) => "removed the reference object",
                (None, _) => "added a reference object",
                _ => "changed the reference object",
            });
        }
        Some(format!("{action}."))
    }

    pub(crate) fn outgoing(&self, partner: &str) -> Option<(String, String)> {
        let text = self.preview(partner)?;
        let packet = match self.phase {
            Phase::Inviting => Packet::Invite(self.id, self.initial, self.both),
            Phase::Joining => Packet::Accept(self.id),
            Phase::Ending => Packet::End(self.id),
            Phase::Active => {
                let h = self.heights();
                Packet::Update(
                    self.id,
                    std::array::from_fn(|i| {
                        (!self.edits[i].is_empty()).then(|| (self.revisions[i] + 1, h[i]))
                    }),
                    self.pending_reference
                        .map(|object| (self.reference.0 + 1, object)),
                )
            }
            _ => return None,
        };
        Some((packet.encode(&text), text))
    }

    pub(crate) fn sent(slot: &mut Option<Box<Self>>) {
        let Some(s) = slot else {
            return;
        };
        match s.phase {
            Phase::Inviting => s.phase = Phase::Waiting,
            Phase::Joining => s.phase = Phase::Active,
            Phase::Ending => {
                *slot = None;
                return;
            }
            Phase::Active => {
                s.committed = s.heights();
                if let Some(object) = s.pending_reference {
                    s.reference = (s.reference.0 + 1, object);
                }
                for i in 0..2 {
                    if !s.edits[i].is_empty() {
                        s.revisions[i] += 1;
                    }
                }
            }
            _ => return,
        }
        s.last_action = chrono::Utc::now().timestamp();
        s.undo();
    }

    pub(crate) fn receive(slot: &mut Option<Box<Self>>, packet: Packet) -> bool {
        if let Packet::Invite(id, [theirs, mine], both) = packet {
            // Crossed invitations converge on one offer. Still require acceptance.
            if slot
                .as_ref()
                .is_none_or(|s| matches!(s.phase, Phase::Waiting | Phase::Inviting) && id < s.id)
            {
                *slot = Some(Box::new(Self::new(
                    id,
                    [mine, theirs],
                    both,
                    Phase::Offered,
                )));
                return true;
            }
            return false;
        }
        let Some(s) = slot else { return false };
        match packet {
            Packet::Accept(id) if id == s.id && s.phase == Phase::Waiting => {
                s.phase = Phase::Active
            }
            Packet::End(id) if id == s.id => {
                *slot = None;
                return true;
            }
            Packet::Update(id, changes, reference) if id == s.id && s.phase == Phase::Active => {
                if !s.apply_update(changes, reference, 1) {
                    return false;
                }
                s.remove_cancelled();
            }
            _ => return false,
        }
        s.last_action = chrono::Utc::now().timestamp();
        true
    }

    fn apply_update(
        &mut self,
        changes: [Option<(u32, f64)>; 2],
        reference: Option<(u32, Option<u8>)>,
        sender: usize,
    ) -> bool {
        let mut changed = false;
        // Both peers order simultaneous picks identically, independent of sender.
        if let Some(next) = reference {
            if next > self.reference && next.0 <= self.reference.0.saturating_add(1_000_000) {
                self.reference = next;
                changed = true;
            }
        }
        for (index, change) in changes.into_iter().enumerate() {
            let Some((rev, h)) = change else { continue };
            let i = if index == 0 { sender } else { 1 - sender };
            // The figure owner wins simultaneous edits at the same revision.
            if (i == sender || self.both)
                && rev <= self.revisions[i].saturating_add(1_000_000)
                && (rev > self.revisions[i]
                    || (rev == self.revisions[i] && i == sender && self.committed[i] != h))
            {
                self.committed[i] = h;
                self.revisions[i] = rev;
                changed = true;
            }
        }
        changed
    }
}
