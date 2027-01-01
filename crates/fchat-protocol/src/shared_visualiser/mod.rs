//! Private actions can carry a shared comparison. Coordinates are
//! sender first, recipient second. Updates include only figures actually edited.
use crate::{MAX_LENGTH_CM, MIN_LENGTH_CM};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use serde::{Deserialize, Serialize};

const PREFIX: &str = "[i=fcv1://";

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub enum Packet {
    Invite(u64, [f64; 2], bool),
    Accept(u64),
    End(u64),
    // Absent means unchanged (including older packets). A revision with
    // null removes the reference. Zero is a valid built-in object ID.
    Update(
        u64,
        [Option<(u32, f64)>; 2],
        #[serde(default, skip_serializing_if = "Option::is_none")] Option<(u32, Option<u8>)>,
    ),
}

pub fn valid_height(cm: f64) -> bool {
    (MIN_LENGTH_CM..=MAX_LENGTH_CM).contains(&cm)
}

impl Packet {
    pub fn encode(&self, action: &str) -> String {
        let bytes = serde_json::to_vec(self).expect("serializable visualiser packet");
        format!("/me {action}{PREFIX}{}][/i]", URL_SAFE_NO_PAD.encode(bytes))
    }

    pub fn extract(message: &str) -> Option<(&str, Self)> {
        let (body, packet) = Self::extract_action(message.strip_prefix("/me ")?)?;
        Some((&message[..4 + body.len()], packet))
    }

    /// Action records in Horizon logs omit the command prefix.
    pub fn extract_action(message: &str) -> Option<(&str, Self)> {
        let (body, data) = message.strip_suffix("][/i]")?.rsplit_once(PREFIX)?;
        if data.len() > 256 || body.trim().is_empty() || body.contains(['[', ']', '\n', '\r']) {
            return None;
        }
        let packet: Self = serde_json::from_slice(&URL_SAFE_NO_PAD.decode(data).ok()?).ok()?;
        let valid = match packet {
            Self::Invite(_, heights, _) => heights.into_iter().all(valid_height),
            Self::Update(_, changes, reference) => {
                (reference.is_some() || changes.iter().any(Option::is_some))
                    && reference.is_none_or(|(rev, _)| (1..u32::MAX).contains(&rev))
                    && changes
                        .into_iter()
                        .flatten()
                        .all(|(rev, h)| (1..u32::MAX).contains(&rev) && valid_height(h))
            }
            _ => true,
        };
        valid.then_some((body, packet))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn legacy_size_updates_and_optional_reference_changes() {
        let old = r#"{"Update":[7,[[1,340.0],null]]}"#;
        let update: Packet = serde_json::from_str(old).unwrap();
        assert_eq!(serde_json::to_string(&update).unwrap(), old);
        for object in [Some(0), Some(35), None] {
            let packet = Packet::Update(7, [None; 2], Some((1, object)));
            assert_eq!(
                Packet::extract(&packet.encode("changed.")).unwrap().1,
                packet
            );
        }
        for invalid in [None, Some((0, Some(3))), Some((u32::MAX, None))] {
            assert!(
                Packet::extract(&Packet::Update(7, [None; 2], invalid).encode("test")).is_none()
            );
        }
    }

    #[test]
    fn largest_height_survives_a_shared_update() {
        let packet = Packet::Update(7, [Some((1, MAX_LENGTH_CM)), None], None);
        assert_eq!(Packet::extract(&packet.encode("grew.")).unwrap().1, packet);
        assert!(!valid_height(MAX_LENGTH_CM * 1.01));
    }

    #[test]
    fn only_bounded_trailing_action_metadata() {
        let packet = Packet::Update(7, [Some((1, 340.)), None], None);
        let msg = packet.encode("doubled in size.");
        assert_eq!(
            Packet::extract(&msg),
            Some(("/me doubled in size.", packet))
        );
        for bad in [
            format!("{msg} more"),
            msg.replace("fcv1", "fcv2"),
            format!("[quote]{msg}[/quote]"),
            msg.replace("/me ", ""),
            msg.replace("doubled", "[quote]doubled"),
            Packet::Invite(0, [0., 1.], true).encode("test"),
            Packet::Update(1, [Some((0, 20.)), None], None).encode("test"),
            format!("/me hello{PREFIX}{}][/i]", "a".repeat(257)),
        ] {
            assert!(Packet::extract(&bad).is_none());
        }
    }
}
