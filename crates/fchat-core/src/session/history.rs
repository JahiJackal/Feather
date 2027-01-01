use super::ChatSession;
use crate::conversation::{accepts, ChatMessage, Conversation, ConversationKind};
use crate::shared_visualiser::Sharing;
use fchat_storage::LogRecord;

const PAGE_SIZE: usize = 100;

impl ChatSession {
    fn historical_message(&mut self, end: u64, mut record: LogRecord) -> ChatMessage {
        record.hide_visualiser_metadata();
        let own = record.sender.eq_ignore_ascii_case(&self.own_character);
        let mut message = ChatMessage::new(
            self.alloc_msg_id(),
            record.msg_type,
            record.sender,
            record.text,
            own,
        );
        message.time = record.time;
        message.log_end = Some(end);
        message
    }

    pub(super) fn restore_backlog(&mut self, conv: &mut Conversation) {
        let now = chrono::Utc::now().timestamp();
        let closed = self
            .closed_visualisers
            .remove(&conv.key)
            .filter(|e| e.expires >= now);
        let recover = conv.kind == ConversationKind::Private && closed.is_none();
        conv.sharing = closed.and_then(|entry| entry.state);
        if let Ok(page) =
            self.log_store
                .backlog_page(&self.own_character, &conv.key, None, PAGE_SIZE)
        {
            if recover {
                conv.sharing =
                    Sharing::recover(&self.log_store, &self.own_character, &conv.key, &page, now);
            }
            for history in &mut conv.history {
                history.before = page.before;
            }
            for (end, record) in page.records {
                conv.push_message(self.historical_message(end, record));
            }
        }
    }

    /// Advance one page even if the channel filter hides every record.
    pub fn load_older_messages(&mut self) -> bool {
        let conv = self.active_conversation_mut();
        if conv.kind == ConversationKind::Console {
            return false;
        }
        let mode = conv.view_mode;
        let before = conv.queue(mode).1.before;
        if before == 0 {
            return false;
        }
        let Ok(page) = self.log_store.backlog_page(
            &self.own_character,
            &self.selected_key,
            Some(before),
            PAGE_SIZE,
        ) else {
            return false;
        };
        let older = page
            .records
            .into_iter()
            .filter(|(_, record)| accepts(mode, record.msg_type))
            .map(|(end, record)| self.historical_message(end, record))
            .collect::<Vec<_>>();
        let (messages, history) = self.active_conversation_mut().queue(mode);
        history.before = page.before;
        history.expanded |= !older.is_empty();
        for message in older.into_iter().rev() {
            messages.push_front(message);
        }
        true
    }
}
