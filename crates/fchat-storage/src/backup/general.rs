use super::*;

pub(super) fn apply_horizon_general_settings(val: &Value, general: &mut GeneralSettings) {
    if let Some(words) = val.get("customDictionary").and_then(Value::as_array) {
        for word in words.iter().filter_map(Value::as_str) {
            if !general.custom_dictionary.iter().any(|w| w == word) {
                general.custom_dictionary.push(word.to_owned());
            }
        }
    }
    if let Some(acc) = val.get("account").and_then(Value::as_str) {
        if !acc.is_empty() && general.account.is_empty() {
            general.account = acc.to_string();
        }
    }
    if let Some(b) = val.get("use12HourTime").and_then(Value::as_bool) {
        general.use_12_hour_time = b;
    }
    if let Some(b) = val.get("showSeconds").and_then(Value::as_bool) {
        general.show_seconds = b;
    }
    if let Some(b) = val.get("horizonAutoLogin").and_then(Value::as_bool) {
        general.auto_login = b;
    }
}

pub(super) fn apply_horizon_global_chat_settings(val: &Value, general: &mut GeneralSettings) {
    if let Some(b) = val
        .get("horizonCacheDraftMessages")
        .and_then(Value::as_bool)
    {
        general.save_drafts = b;
    }
    if let Some(b) = val.get("showAvatars").and_then(Value::as_bool) {
        general.show_avatars = b;
    }
    if let Some(b) = val.get("animatedEicons").and_then(Value::as_bool) {
        general.animated_eicons = b;
    }
    if let Some(b) = val.get("playSound").and_then(Value::as_bool) {
        general.play_sound = b;
    }
    if let Some(b) = val.get("notifications").and_then(Value::as_bool) {
        general.desktop_notifications = b;
    }
    if let Some(b) = val.get("alwaysNotify").and_then(Value::as_bool) {
        general.always_notify = b;
    }
    if let Some(b) = val.get("highlight").and_then(Value::as_bool) {
        general.highlight_self = b;
    }
    if let Some(b) = val.get("logMessages").and_then(Value::as_bool) {
        general.log_messages = b;
    }
    if let Some(b) = val.get("horizonLogChannels").and_then(Value::as_bool) {
        general.log_channels = b;
    }
    if let Some(b) = val.get("logAds").and_then(Value::as_bool) {
        general.log_ads = b;
    }
    if let Some(b) = val.get("enterSend").and_then(Value::as_bool) {
        general.enter_send = b;
    }
    if let Some(b) = val.get("eventMessages").and_then(Value::as_bool) {
        general.event_messages_in_active_tab = b;
    }
    if let Some(b) = val
        .get("horizonShowSigninNotifications")
        .and_then(Value::as_bool)
    {
        general.show_signin_notifications = b;
    }
    if let Some(b) = val.get("joinMessages").and_then(Value::as_bool) {
        general.show_join_messages = b;
    }
    if let Some(b) = val.get("horizonShowGenderMarker").and_then(Value::as_bool) {
        general.show_gender_markers = b;
    }
    if let Some(b) = val.get("messageGrouping").and_then(Value::as_bool) {
        general.message_grouping = b;
    }
    if let Some(mode) = val.get("chatLayoutMode").and_then(Value::as_str) {
        general.layout_mode = if mode == "classic" {
            ChatLayoutMode::Classic
        } else {
            ChatLayoutMode::Modern
        };
    }
    if let Some(idle) = val.get("idleTimer").and_then(Value::as_u64) {
        general.idle_timer_minutes = idle.min(1440) as u32;
    }
    if let Some(arr) = val.get("highlightWords").and_then(Value::as_array) {
        for w in arr.iter().filter_map(Value::as_str) {
            if !general
                .highlight_words
                .iter()
                .any(|x| x.eq_ignore_ascii_case(w))
            {
                general.highlight_words.push(w.to_string());
            }
        }
    }
    if let Some(arr) = val.get("horizonHighlightUsers").and_then(Value::as_array) {
        for u in arr.iter().filter_map(Value::as_str) {
            if !general
                .highlight_users
                .iter()
                .any(|x| x.eq_ignore_ascii_case(u))
            {
                general.highlight_users.push(u.to_string());
            }
        }
    }
    if let Some(arr) = val.get("disallowedTags").and_then(Value::as_array) {
        for t in arr.iter().filter_map(Value::as_str) {
            if !general
                .disallowed_tags
                .iter()
                .any(|x| x.eq_ignore_ascii_case(t))
            {
                general.disallowed_tags.push(t.to_string());
            }
        }
    }
}
