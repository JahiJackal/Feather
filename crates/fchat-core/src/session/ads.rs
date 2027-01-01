use super::{ChatSession, ConnectionStatus};
use crate::ads::{
    is_command_like_ad, ActiveAdCampaign, AdCampaignLaunch, AdSnapshotItem, ChannelConflict,
    LaunchCampaignError,
};
use crate::conversation::channel_conv_key;
use fchat_bbcode::format_eicon_message;
use fchat_protocol::ChannelMode;
use fchat_storage::SavedAdCampaign;
use std::collections::HashSet;
use std::time::{Duration, Instant};
use uuid::Uuid;

/// Outcome of a manual `post_ad` attempt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AdPostOutcome {
    /// Accepted by the local WebSocket transport queue.
    Sent,
    /// Queued locally behind the 1250ms post throttle; will revalidate before dispatch.
    Queued,
    /// Rejected before dispatch; the draft was preserved.
    Blocked(String),
    /// Transport write failed or connection dropped after dispatch attempt.
    Uncertain(String),
}

impl ChatSession {
    /// Validate a single ad body against blank, command-like, and formatted UTF-8 byte limits.
    pub fn validate_ad_body(&self, raw: &str) -> Result<String, String> {
        if raw.trim().is_empty() {
            return Err("Ad cannot be empty.".into());
        }
        if is_command_like_ad(raw) {
            return Err(
                "Ads cannot start with '/'. Remove the leading slash or use Run command instead."
                    .into(),
            );
        }
        let formatted = format_eicon_message(raw);
        if formatted.len() > self.vars.lfrp_max {
            return Err(format!(
                "Ad exceeds server limit ({} / {} bytes).",
                formatted.len(),
                self.vars.lfrp_max
            ));
        }
        Ok(formatted)
    }

    /// Verify that `conv_key` is currently joined with an authoritative ad-capable mode
    /// on the active WebSocket connection. Missing rooms or unknown modes are rejected.
    pub fn channel_allows_ads_now(&self, conv_key: &str) -> Result<String, String> {
        if self.status != ConnectionStatus::Connected || self.socket.is_none() {
            return Err("Not connected to F-Chat.".into());
        }
        let Some(conv) = self.channel_convs.iter().find(|c| c.key == conv_key) else {
            return Err("You are not in that channel.".into());
        };
        if conv.confirmed_socket != self.socket {
            return Err("Channel membership is not confirmed on the current connection.".into());
        }
        if conv.mode_confirmed_socket != self.socket {
            return Err("Channel mode has not been confirmed yet.".into());
        }
        let Some(mode) = conv.authoritative_mode else {
            return Err("Channel mode is unknown.".into());
        };
        if mode == ChannelMode::Chat {
            return Err("This channel only allows chat messages.".into());
        }
        let Some(cid) = conv.channel_id.as_deref() else {
            return Err("Channel identity is missing.".into());
        };
        if !self.channels.contains_key(&cid.to_lowercase()) {
            return Err("Channel state is unavailable.".into());
        }
        Ok(cid.to_string())
    }

    /// Resolve enabled, non-empty ad items (with source IDs) matching a campaign's selection.
    pub fn resolve_campaign_items(
        &self,
        use_specific_ads: bool,
        selected_tags: &[String],
        selected_ad_ids: &[String],
    ) -> Vec<AdSnapshotItem> {
        let enabled = self
            .char_settings
            .ads
            .iter()
            .filter(|a| !a.disabled && !a.content.trim().is_empty());

        if use_specific_ads {
            let id_set: HashSet<&str> = selected_ad_ids.iter().map(String::as_str).collect();
            enabled
                .filter(|a| id_set.contains(a.id.as_str()))
                .map(|a| AdSnapshotItem {
                    source_id: Some(a.id.clone()),
                    content: a.content.clone(),
                })
                .collect()
        } else {
            let tag_set: HashSet<String> = selected_tags.iter().map(|t| t.to_lowercase()).collect();
            enabled
                .filter(|a| {
                    tag_set.is_empty()
                        || a.tags
                            .iter()
                            .any(|t| tag_set.contains(&t.to_lowercase()))
                })
                .map(|a| AdSnapshotItem {
                    source_id: Some(a.id.clone()),
                    content: a.content.clone(),
                })
                .collect()
        }
    }

    /// Resolve enabled, non-empty ad bodies matching a campaign's selection.
    pub fn resolve_campaign_ads(
        &self,
        use_specific_ads: bool,
        selected_tags: &[String],
        selected_ad_ids: &[String],
    ) -> Vec<String> {
        self.resolve_campaign_items(use_specific_ads, selected_tags, selected_ad_ids)
            .into_iter()
            .map(|item| item.content)
            .collect()
    }

    /// Launch a new ad campaign across target channels.
    ///
    /// Fails atomically without modifying any channel if no enabled ads match,
    /// any matched ad is invalid/over-limit, no joined ad-capable channels are
    /// selected, or any target channel already has an active campaign running.
    pub fn launch_ad_campaign(
        &mut self,
        config: AdCampaignLaunch,
    ) -> Result<String, LaunchCampaignError> {
        let items = self.resolve_campaign_items(
            config.use_specific_ads,
            &config.selected_tags,
            &config.selected_ad_ids,
        );
        self.launch_ad_campaign_snapshot_at(
            Instant::now(),
            config.name,
            config.preset_id,
            items,
            config.target_channel_ids,
            config.random_order,
            config.timeout_mins,
            config.interval_mins,
        )
    }

    /// Launch a campaign from a pre-verified snapshot of ad items (preserving source IDs).
    #[allow(clippy::too_many_arguments)]
    pub fn launch_ad_campaign_snapshot_at(
        &mut self,
        now: Instant,
        name: String,
        preset_id: Option<String>,
        items: Vec<AdSnapshotItem>,
        target_channel_ids: Vec<String>,
        random_order: bool,
        timeout_mins: u64,
        interval_mins: u64,
    ) -> Result<String, LaunchCampaignError> {
        self.prune_finished_campaigns();

        let items: Vec<AdSnapshotItem> = items
            .into_iter()
            .filter(|a| !a.content.trim().is_empty())
            .collect();
        if items.is_empty() {
            return Err(LaunchCampaignError::NoMatchingAds);
        }

        let mut invalid = Vec::new();
        for (idx, item) in items.iter().enumerate() {
            if let Err(reason) = self.validate_ad_body(&item.content) {
                invalid.push(format!("Ad #{}: {reason}", idx + 1));
            }
        }
        if !invalid.is_empty() {
            return Err(LaunchCampaignError::InvalidAds(invalid));
        }

        // Resolve joined, confirmed ad-capable target channels (deduplicated by conversation key).
        let mut seen_keys = HashSet::new();
        let mut target_indices = Vec::new();
        for cid in &target_channel_ids {
            let key = channel_conv_key(cid);
            if !seen_keys.insert(key.clone()) {
                continue;
            }
            if self.channel_allows_ads_now(&key).is_ok() {
                if let Some(idx) = self.channel_convs.iter().position(|c| c.key == key) {
                    target_indices.push(idx);
                }
            }
        }

        if target_indices.is_empty() {
            return Err(LaunchCampaignError::NoTargetChannels);
        }

        // Enforce channel exclusivity across all concurrent campaigns before mutating state.
        let mut conflicts = Vec::new();
        for &idx in &target_indices {
            let conv = &self.channel_convs[idx];
            if conv.ad_runner.active {
                conflicts.push(ChannelConflict {
                    channel_id: conv.channel_id.clone().unwrap_or_else(|| conv.key.clone()),
                    channel_name: conv.name.clone(),
                    campaign_name: conv.ad_runner.campaign_name.clone(),
                });
            }
        }
        if !conflicts.is_empty() {
            return Err(LaunchCampaignError::ChannelConflicts(conflicts));
        }

        let campaign_id = Uuid::new_v4().to_string();
        let campaign_name = self.resolve_campaign_display_name(&name);
        let timeout_mins = timeout_mins.max(1);
        let interval_mins = interval_mins.max(1);
        let lfrp_flood = self.vars.lfrp_flood.max(600.0) as u64;

        let mut started_channel_ids = Vec::with_capacity(target_indices.len());
        for idx in target_indices {
            let conv = &mut self.channel_convs[idx];
            if let Some(cid) = conv.channel_id.clone() {
                started_channel_ids.push(cid);
            }
            conv.ad_runner.start_items_at(
                now,
                Some(campaign_id.clone()),
                Some(campaign_name.clone()),
                items.clone(),
                random_order,
                Duration::from_secs(timeout_mins * 60),
                interval_mins * 60,
                lfrp_flood,
            );
        }

        let ad_source_ids = items.iter().map(|item| item.source_id.clone()).collect();
        self.active_campaigns.push(ActiveAdCampaign {
            id: campaign_id.clone(),
            preset_id,
            name: campaign_name,
            ad_count: items.len(),
            ad_source_ids,
            channel_ids: started_channel_ids,
            random_order,
            timeout_mins,
            interval_mins,
        });

        Ok(campaign_id)
    }

    /// Launch a saved campaign preset by ID.
    pub fn launch_saved_ad_campaign(
        &mut self,
        preset_id: &str,
    ) -> Result<String, LaunchCampaignError> {
        let Some(preset) = self
            .char_settings
            .ad_campaigns
            .iter()
            .find(|c| c.id == preset_id)
            .cloned()
        else {
            return Err(LaunchCampaignError::SavedCampaignNotFound);
        };
        self.launch_ad_campaign(AdCampaignLaunch {
            name: preset.name,
            preset_id: Some(preset.id),
            use_specific_ads: preset.use_specific_ads,
            selected_tags: preset.tags,
            selected_ad_ids: preset.ad_ids,
            target_channel_ids: preset.channels,
            random_order: preset.random_order,
            timeout_mins: preset.timeout_mins,
            interval_mins: preset.interval_mins,
        })
    }

    /// Stop auto-posting in a single channel and prune its owning campaign if empty.
    pub fn stop_channel_ads(&mut self, conv_key: &str) {
        if let Some(conv) = self.channel_convs.iter_mut().find(|c| c.key == conv_key) {
            conv.ad_runner.stop();
        }
        self.prune_finished_campaigns();
    }

    /// Stop all channels belonging to a single running campaign.
    pub fn stop_ad_campaign(&mut self, campaign_id: &str) {
        for conv in &mut self.channel_convs {
            if conv.ad_runner.campaign_id.as_deref() == Some(campaign_id) {
                conv.ad_runner.stop();
            }
        }
        self.active_campaigns.retain(|c| c.id != campaign_id);
    }

    /// Reset remaining duration to 3 hours for all channels in a running campaign.
    pub fn renew_ad_campaign(&mut self, campaign_id: &str) {
        self.renew_ad_campaign_at(campaign_id, Instant::now());
    }

    pub fn renew_ad_campaign_at(&mut self, campaign_id: &str, now: Instant) {
        for conv in &mut self.channel_convs {
            if conv.ad_runner.campaign_id.as_deref() == Some(campaign_id) {
                conv.ad_runner.renew_at(now);
            }
        }
    }

    /// Reset remaining duration to 3 hours for one channel's active runner.
    pub fn renew_channel_ads(&mut self, conv_key: &str) {
        if let Some(conv) = self.channel_convs.iter_mut().find(|c| c.key == conv_key) {
            conv.ad_runner.renew();
        }
    }

    pub fn stop_all_ads(&mut self) {
        for conv in &mut self.channel_convs {
            conv.ad_runner.stop();
        }
        self.active_campaigns.clear();
    }

    /// Synchronize `active_campaigns` with live channel runners and drop campaigns
    /// with no remaining active channels.
    pub fn prune_finished_campaigns(&mut self) {
        let mut active_by_campaign: Vec<(String, String)> = Vec::new();
        for conv in &self.channel_convs {
            if conv.ad_runner.active {
                if let (Some(camp_id), Some(chan_id)) = (
                    conv.ad_runner.campaign_id.as_ref(),
                    conv.channel_id.as_ref(),
                ) {
                    active_by_campaign.push((camp_id.clone(), chan_id.clone()));
                }
            }
        }
        for camp in &mut self.active_campaigns {
            camp.channel_ids.retain(|cid| {
                let key = channel_conv_key(cid);
                active_by_campaign
                    .iter()
                    .any(|(id, active_cid)| id == &camp.id && channel_conv_key(active_cid) == key)
            });
        }
        self.active_campaigns
            .retain(|c| !c.channel_ids.is_empty());
    }

    pub fn has_active_ads(&self) -> bool {
        self.channel_convs.iter().any(|c| c.ad_runner.active)
    }

    pub fn active_ad_campaign_count(&self) -> usize {
        if !self.active_campaigns.is_empty() {
            self.active_campaigns.len()
        } else if self.has_active_ads() {
            1
        } else {
            0
        }
    }

    /// Return the name of the active campaign running in `channel_id`, if any.
    pub fn channel_active_campaign_name(&self, channel_id: &str) -> Option<&str> {
        let key = channel_conv_key(channel_id);
        let conv = self.channel_convs.iter().find(|c| c.key == key)?;
        if !conv.ad_runner.active {
            return None;
        }
        Some(
            conv.ad_runner
                .campaign_name
                .as_deref()
                .filter(|n| !n.is_empty())
                .unwrap_or("Active Campaign"),
        )
    }

    /// If a running campaign was launched from `preset_id`, return its runtime campaign ID.
    pub fn running_campaign_for_preset(&self, preset_id: &str) -> Option<&str> {
        self.active_campaigns
            .iter()
            .find(|c| c.preset_id.as_deref() == Some(preset_id))
            .map(|c| c.id.as_str())
    }

    /// Return `(campaign_id, campaign_name)` for every running campaign whose snapshot
    /// includes the saved ad with `ad_id` (matched by source ID, not body text).
    pub fn campaigns_referencing_ad_id(&self, ad_id: &str) -> Vec<(String, String)> {
        self.active_campaigns
            .iter()
            .filter(|camp| {
                self.channel_convs.iter().any(|conv| {
                    conv.ad_runner.campaign_id.as_deref() == Some(camp.id.as_str())
                        && conv.ad_runner.references_source_id(ad_id)
                })
            })
            .map(|camp| (camp.id.clone(), camp.name.clone()))
            .collect()
    }

    /// Create or update a saved campaign preset, confirming persistence before
    /// declaring success or updating running display names.
    pub fn try_save_ad_campaign(&mut self, mut campaign: SavedAdCampaign) -> Result<String, String> {
        campaign.name = campaign.name.trim().to_string();
        if campaign.timeout_mins == 0 {
            campaign.timeout_mins = 180;
        }
        if campaign.interval_mins == 0 {
            campaign.interval_mins = 10;
        }
        if campaign.id.is_empty() {
            campaign.id = Uuid::new_v4().to_string();
        }
        let id = campaign.id.clone();
        let previous = self.char_settings.ad_campaigns.clone();
        let is_update = if let Some(existing) = self
            .char_settings
            .ad_campaigns
            .iter_mut()
            .find(|c| c.id == id)
        {
            *existing = campaign.clone();
            true
        } else {
            self.char_settings.ad_campaigns.push(campaign.clone());
            false
        };

        if let Err(err) = self.try_save_char_settings() {
            self.char_settings.ad_campaigns = previous;
            return Err(err);
        }

        if is_update && !campaign.name.is_empty() {
            for active in &mut self.active_campaigns {
                if active.preset_id.as_deref() == Some(id.as_str()) {
                    active.name = campaign.name.clone();
                    for conv in &mut self.channel_convs {
                        if conv.ad_runner.campaign_id.as_deref() == Some(active.id.as_str()) {
                            conv.ad_runner.campaign_name = Some(campaign.name.clone());
                        }
                    }
                }
            }
        }
        Ok(id)
    }

    /// Create or update a saved campaign preset and persist character settings.
    pub fn save_ad_campaign(&mut self, campaign: SavedAdCampaign) -> String {
        let fallback_id = if campaign.id.is_empty() {
            Uuid::new_v4().to_string()
        } else {
            campaign.id.clone()
        };
        let mut c = campaign;
        c.id = fallback_id.clone();
        self.try_save_ad_campaign(c).unwrap_or(fallback_id)
    }

    /// Delete a saved campaign preset, confirming persistence before detaching running links.
    pub fn try_delete_ad_campaign(&mut self, preset_id: &str) -> Result<(), String> {
        let previous = self.char_settings.ad_campaigns.clone();
        self.char_settings
            .ad_campaigns
            .retain(|c| c.id != preset_id);
        if let Err(err) = self.try_save_char_settings() {
            self.char_settings.ad_campaigns = previous;
            return Err(err);
        }
        for active in &mut self.active_campaigns {
            if active.preset_id.as_deref() == Some(preset_id) {
                active.preset_id = None;
            }
        }
        Ok(())
    }

    /// Delete a saved campaign preset and persist character settings.
    pub fn delete_ad_campaign(&mut self, preset_id: &str) {
        let _ = self.try_delete_ad_campaign(preset_id);
    }

    fn resolve_campaign_display_name(&self, raw: &str) -> String {
        let trimmed = raw.trim();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
        let mut n = 1usize;
        loop {
            let candidate = format!("Campaign {n}");
            if !self
                .active_campaigns
                .iter()
                .any(|c| c.name.eq_ignore_ascii_case(&candidate))
            {
                return candidate;
            }
            n += 1;
        }
    }
}
