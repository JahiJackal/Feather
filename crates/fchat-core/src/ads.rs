use rand::seq::SliceRandom;
use rand::Rng;
use regex::Regex;
use std::fmt;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

/// Horizon `AdManager` timing constants.
pub const DEFAULT_CAMPAIGN_DURATION: Duration = Duration::from_secs(3 * 3600);
pub const START_VARIANCE_SECS: u64 = 180; // 3m
pub const POST_VARIANCE_SECS: u64 = 480; // 8m
pub const MIN_POST_DELAY_SECS: u64 = 90; // 1.5m

/// True when an ad body starts with `/` (even after leading whitespace).
/// Manual and automatic ad paths reject command-like text rather than executing commands.
pub fn is_command_like_ad(text: &str) -> bool {
    text.trim_start().starts_with('/')
}

/// Count `[eicon]...[/eicon]` tags in `text` (case-insensitive, counting repeats).
pub fn count_eicons_in_text(text: &str) -> usize {
    let lower = text.to_ascii_lowercase();
    let mut rest = lower.as_str();
    let mut count = 0usize;
    while let Some(open) = rest.find("[eicon]") {
        let after_open = &rest[open + 7..];
        let Some(close) = after_open.find("[/eicon]") else {
            break;
        };
        if !after_open[..close].trim().is_empty() {
            count += 1;
        }
        rest = &after_open[close + 8..];
    }
    count
}

/// One frozen ad entry inside a running campaign snapshot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdSnapshotItem {
    pub source_id: Option<String>,
    pub content: String,
}

/// Configuration used to launch a new ad campaign.
#[derive(Debug, Clone)]
pub struct AdCampaignLaunch {
    pub name: String,
    pub preset_id: Option<String>,
    pub use_specific_ads: bool,
    pub selected_tags: Vec<String>,
    pub selected_ad_ids: Vec<String>,
    pub target_channel_ids: Vec<String>,
    pub random_order: bool,
    pub timeout_mins: u64,
    pub interval_mins: u64,
}

/// Runtime metadata for a currently running ad campaign.
#[derive(Debug, Clone)]
pub struct ActiveAdCampaign {
    pub id: String,
    pub preset_id: Option<String>,
    pub name: String,
    pub ad_count: usize,
    pub ad_source_ids: Vec<Option<String>>,
    pub channel_ids: Vec<String>,
    pub random_order: bool,
    pub timeout_mins: u64,
    pub interval_mins: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelConflict {
    pub channel_id: String,
    pub channel_name: String,
    pub campaign_name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LaunchCampaignError {
    SavedCampaignNotFound,
    NoMatchingAds,
    NoTargetChannels,
    InvalidAds(Vec<String>),
    ChannelConflicts(Vec<ChannelConflict>),
}

impl fmt::Display for LaunchCampaignError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SavedCampaignNotFound => write!(f, "Saved campaign was not found."),
            Self::NoMatchingAds => write!(f, "No enabled ads match this campaign's selection."),
            Self::NoTargetChannels => {
                write!(f, "Select at least one joined channel that allows RP ads.")
            }
            Self::InvalidAds(reasons) => {
                write!(f, "Cannot start campaign: {}", reasons.join(" "))
            }
            Self::ChannelConflicts(conflicts) => {
                write!(f, "Cannot start campaign: ads are already running in ")?;
                for (i, c) in conflicts.iter().enumerate() {
                    if i > 0 {
                        write!(f, ", ")?;
                    }
                    if let Some(name) = c.campaign_name.as_deref().filter(|n| !n.is_empty()) {
                        write!(f, "{} ({name})", c.channel_name)?;
                    } else {
                        write!(f, "{}", c.channel_name)?;
                    }
                }
                write!(f, ".")
            }
        }
    }
}

impl std::error::Error for LaunchCampaignError {}

/// Parse channel description overrides like `[ads: 30m]` or `[ads: 1h]` (Horizon's `determineNextAdDelayMs`).
pub fn parse_description_ad_delay(description: &str) -> Duration {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| {
        Regex::new(r"(?i)\[\s*ads:\s*([0-9.]+)\s*(m|mins?|minutes?|h|hrs?|hours?|s|secs?|seconds?)\.?\s*]")
            .expect("valid ad delay regex")
    });
    if let Some(caps) = re.captures(description) {
        if let Ok(num) = caps[1].parse::<f64>() {
            let unit = caps[2].to_ascii_lowercase();
            let secs = if unit.starts_with('h') {
                num * 3600.0
            } else if unit.starts_with('m') {
                num * 60.0
            } else {
                num
            };
            let clamped = (secs.round() as u64).max(MIN_POST_DELAY_SECS);
            return Duration::from_secs(clamped);
        }
    }
    Duration::from_secs(MIN_POST_DELAY_SECS)
}

#[derive(Debug, Clone)]
pub struct ChannelAdRunner {
    pub active: bool,
    pub campaign_id: Option<String>,
    pub campaign_name: Option<String>,
    pub ads: Vec<String>,
    pub ad_source_ids: Vec<Option<String>>,
    pub random_order: bool,
    pub index: usize,
    pub next_post_due: Option<Instant>,
    pub expire_due: Option<Instant>,
    pub min_post_delay_secs: u64,
    pub manual_cooldown_until: Option<Instant>,
}

impl Default for ChannelAdRunner {
    fn default() -> Self {
        Self {
            active: false,
            campaign_id: None,
            campaign_name: None,
            ads: Vec::new(),
            ad_source_ids: Vec::new(),
            random_order: false,
            index: 0,
            next_post_due: None,
            expire_due: None,
            min_post_delay_secs: 600,
            manual_cooldown_until: None,
        }
    }
}

impl ChannelAdRunner {
    #[allow(clippy::too_many_arguments)]
    pub fn start(
        &mut self,
        campaign_id: Option<String>,
        campaign_name: Option<String>,
        ads: Vec<String>,
        random_order: bool,
        timeout: Duration,
        min_post_delay_secs: u64,
        lfrp_flood_secs: u64,
    ) {
        let items = ads
            .into_iter()
            .map(|content| AdSnapshotItem {
                source_id: None,
                content,
            })
            .collect();
        self.start_items_at(
            Instant::now(),
            campaign_id,
            campaign_name,
            items,
            random_order,
            timeout,
            min_post_delay_secs,
            lfrp_flood_secs,
        );
    }

    #[allow(clippy::too_many_arguments)]
    pub fn start_items_at(
        &mut self,
        now: Instant,
        campaign_id: Option<String>,
        campaign_name: Option<String>,
        mut items: Vec<AdSnapshotItem>,
        random_order: bool,
        timeout: Duration,
        min_post_delay_secs: u64,
        lfrp_flood_secs: u64,
    ) {
        items.retain(|a| !a.content.trim().is_empty());
        if items.is_empty() {
            self.stop();
            return;
        }
        let mut rng = rand::thread_rng();
        if random_order {
            items.shuffle(&mut rng);
        }
        let start_jitter = rng.gen_range(2..=START_VARIANCE_SECS.min(30));
        let floor_due = self
            .manual_cooldown_until
            .unwrap_or(now)
            .max(now + Duration::from_secs(start_jitter));

        let (ad_source_ids, ads): (Vec<_>, Vec<_>) = items
            .into_iter()
            .map(|item| (item.source_id, item.content))
            .unzip();

        self.active = true;
        self.campaign_id = campaign_id;
        self.campaign_name = campaign_name;
        self.ads = ads;
        self.ad_source_ids = ad_source_ids;
        self.random_order = random_order;
        self.index = 0;
        self.min_post_delay_secs = min_post_delay_secs.max(lfrp_flood_secs);
        self.next_post_due = Some(floor_due);
        self.expire_due = Some(now + timeout);
    }

    pub fn stop(&mut self) {
        self.active = false;
        self.campaign_id = None;
        self.campaign_name = None;
        self.ad_source_ids.clear();
        self.next_post_due = None;
        self.expire_due = None;
    }

    pub fn renew(&mut self) {
        self.renew_at(Instant::now());
    }

    pub fn renew_at(&mut self, now: Instant) {
        if self.active {
            self.expire_due = Some(now + DEFAULT_CAMPAIGN_DURATION);
        }
    }

    pub fn skip_current(&mut self) {
        if !self.ads.is_empty() {
            self.index = (self.index + 1) % self.ads.len();
        }
    }

    pub fn current_ad(&self) -> Option<&str> {
        self.ads.get(self.index).map(String::as_str)
    }

    pub fn references_source_id(&self, id: &str) -> bool {
        self.active
            && self
                .ad_source_ids
                .iter()
                .any(|source| source.as_deref() == Some(id))
    }

    pub fn is_due(&self) -> bool {
        self.is_due_at(Instant::now())
    }

    pub fn is_due_at(&self, now: Instant) -> bool {
        if !self.active || self.ads.is_empty() {
            return false;
        }
        if let Some(exp) = self.expire_due {
            if now >= exp {
                return false;
            }
        }
        self.next_post_due.map(|d| now >= d).unwrap_or(false)
    }

    pub fn check_expired(&mut self) -> bool {
        self.check_expired_at(Instant::now())
    }

    pub fn check_expired_at(&mut self, now: Instant) -> bool {
        if self.active {
            if let Some(exp) = self.expire_due {
                if now >= exp {
                    self.stop();
                    return true;
                }
            }
        }
        false
    }

    /// Back off next attempt after a transport rejection to avoid a tight retry loop.
    pub fn backoff_after_reject_at(&mut self, now: Instant, delay: Duration) {
        if self.active {
            self.next_post_due = Some(now + delay);
        }
    }

    /// Advance index and compute next post time after an ad was successfully sent.
    pub fn record_sent(&mut self, channel_description: &str, lfrp_flood_secs: u64) {
        self.record_sent_at(Instant::now(), channel_description, lfrp_flood_secs);
    }

    pub fn record_sent_at(
        &mut self,
        now: Instant,
        channel_description: &str,
        lfrp_flood_secs: u64,
    ) {
        self.manual_cooldown_until = Some(now + Duration::from_secs(lfrp_flood_secs));
        if !self.active || self.ads.is_empty() {
            return;
        }
        self.index = (self.index + 1) % self.ads.len();
        if self.index == 0 && self.random_order {
            let mut rng = rand::thread_rng();
            let mut pairs: Vec<(Option<String>, String)> = self
                .ad_source_ids
                .iter()
                .cloned()
                .chain(std::iter::repeat(None))
                .zip(self.ads.drain(..))
                .collect();
            pairs.shuffle(&mut rng);
            let (ids, bodies): (Vec<_>, Vec<_>) = pairs.into_iter().unzip();
            self.ad_source_ids = ids;
            self.ads = bodies;
        }
        let mut rng = rand::thread_rng();
        let variance = rng.gen_range(0..=POST_VARIANCE_SECS);
        let desc_delay = parse_description_ad_delay(channel_description).as_secs();
        let base_delay = self.min_post_delay_secs.max(lfrp_flood_secs).max(desc_delay);
        self.next_post_due = Some(now + Duration::from_secs(base_delay + variance));
    }

    pub fn remaining_manual_cooldown_secs(&self) -> u64 {
        self.remaining_manual_cooldown_secs_at(Instant::now())
    }

    pub fn remaining_manual_cooldown_secs_at(&self, now: Instant) -> u64 {
        self.manual_cooldown_until
            .and_then(|t| t.checked_duration_since(now))
            .map(|d| d.as_secs())
            .unwrap_or(0)
    }

    pub fn remaining_next_auto_secs(&self) -> Option<u64> {
        self.remaining_next_auto_secs_at(Instant::now())
    }

    pub fn remaining_next_auto_secs_at(&self, now: Instant) -> Option<u64> {
        if !self.active {
            return None;
        }
        Some(
            self.next_post_due
                .and_then(|t| t.checked_duration_since(now))
                .map(|d| d.as_secs())
                .unwrap_or(0),
        )
    }

    pub fn remaining_duration_secs(&self) -> Option<u64> {
        self.remaining_duration_secs_at(Instant::now())
    }

    pub fn remaining_duration_secs_at(&self, now: Instant) -> Option<u64> {
        if !self.active {
            return None;
        }
        Some(
            self.expire_due
                .and_then(|t| t.checked_duration_since(now))
                .map(|d| d.as_secs())
                .unwrap_or(0),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_description_ad_delay() {
        assert_eq!(
            parse_description_ad_delay("Welcome! [ads: 30m] please respect."),
            Duration::from_secs(1800)
        );
        assert_eq!(
            parse_description_ad_delay("Rule: [ads: 1.5 hours]"),
            Duration::from_secs(5400)
        );
        assert_eq!(
            parse_description_ad_delay("No tag here"),
            Duration::from_secs(MIN_POST_DELAY_SECS)
        );
    }
}
