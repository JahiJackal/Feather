use super::ChatSession;
use crate::ads::{ActiveAdCampaign, AdCampaignLaunch, ChannelConflict, LaunchCampaignError};
use crate::conversation::channel_conv_key;
use fchat_protocol::ChannelMode;
use fchat_storage::SavedAdCampaign;
use std::collections::HashSet;
use std::time::Duration;
use uuid::Uuid;

impl ChatSession {
    /// Resolve enabled, non-empty ad bodies matching a campaign's selection.
    pub fn resolve_campaign_ads(
        &self,
        use_specific_ads: bool,
        selected_tags: &[String],
        selected_ad_ids: &[String],
    ) -> Vec<String> {
        let enabled = self
            .char_settings
            .ads
            .iter()
            .filter(|a| !a.disabled && !a.content.trim().is_empty());

        if use_specific_ads {
            let id_set: HashSet<&str> = selected_ad_ids.iter().map(String::as_str).collect();
            enabled
                .filter(|a| id_set.contains(a.id.as_str()))
                .map(|a| a.content.clone())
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
                .map(|a| a.content.clone())
                .collect()
        }
    }

    /// Launch a new ad campaign across target channels.
    ///
    /// Fails atomically without modifying any channel if no enabled ads match,
    /// no joined ad-capable channels are selected, or any target channel already
    /// has an active campaign running.
    pub fn launch_ad_campaign(
        &mut self,
        config: AdCampaignLaunch,
    ) -> Result<String, LaunchCampaignError> {
        self.prune_finished_campaigns();

        let matching_ads = self.resolve_campaign_ads(
            config.use_specific_ads,
            &config.selected_tags,
            &config.selected_ad_ids,
        );
        if matching_ads.is_empty() {
            return Err(LaunchCampaignError::NoMatchingAds);
        }

        // Resolve joined, ad-capable target channels (deduplicated by conversation key).
        let mut seen_keys = HashSet::new();
        let mut target_indices = Vec::new();
        for cid in &config.target_channel_ids {
            let key = channel_conv_key(cid);
            if !seen_keys.insert(key.clone()) {
                continue;
            }
            if let Some(idx) = self.channel_convs.iter().position(|c| c.key == key) {
                let real_cid = self.channel_convs[idx]
                    .channel_id
                    .as_deref()
                    .unwrap_or(cid.as_str());
                let mode = self
                    .channels
                    .get(&real_cid.to_lowercase())
                    .map(|c| c.mode)
                    .unwrap_or(ChannelMode::Both);
                if mode != ChannelMode::Chat {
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
        let campaign_name = self.resolve_campaign_display_name(&config.name);
        let timeout_mins = config.timeout_mins.max(1);
        let interval_mins = config.interval_mins.max(1);
        let lfrp_flood = self.vars.lfrp_flood.max(600.0) as u64;

        let mut started_channel_ids = Vec::with_capacity(target_indices.len());
        for idx in target_indices {
            let conv = &mut self.channel_convs[idx];
            if let Some(cid) = conv.channel_id.clone() {
                started_channel_ids.push(cid);
            }
            conv.ad_runner.start(
                Some(campaign_id.clone()),
                Some(campaign_name.clone()),
                matching_ads.clone(),
                config.random_order,
                Duration::from_secs(timeout_mins * 60),
                interval_mins * 60,
                lfrp_flood,
            );
        }

        self.active_campaigns.push(ActiveAdCampaign {
            id: campaign_id.clone(),
            preset_id: config.preset_id,
            name: campaign_name,
            ad_count: matching_ads.len(),
            channel_ids: started_channel_ids,
            random_order: config.random_order,
            timeout_mins,
            interval_mins,
        });

        Ok(campaign_id)
    }

    /// Launch a saved campaign preset by its ID.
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

    /// Stop a single active campaign without affecting other running campaigns.
    pub fn stop_ad_campaign(&mut self, campaign_id: &str) {
        for conv in &mut self.channel_convs {
            if conv.ad_runner.campaign_id.as_deref() == Some(campaign_id) {
                conv.ad_runner.stop();
            }
        }
        self.active_campaigns.retain(|c| c.id != campaign_id);
    }

    /// Renew all active channels belonging to a specific campaign (+3h).
    pub fn renew_ad_campaign(&mut self, campaign_id: &str) {
        for conv in &mut self.channel_convs {
            if conv.ad_runner.campaign_id.as_deref() == Some(campaign_id) {
                conv.ad_runner.renew();
            }
        }
    }

    /// Stop automated ads on a single channel conversation and prune empty campaigns.
    pub fn stop_channel_ads(&mut self, conv_key: &str) {
        if let Some(conv) = self.channel_convs.iter_mut().find(|c| c.key == conv_key) {
            conv.ad_runner.stop();
        }
        self.prune_finished_campaigns();
    }

    pub fn stop_all_ads(&mut self) {
        for conv in &mut self.channel_convs {
            conv.ad_runner.stop();
        }
        self.active_campaigns.clear();
    }

    /// Remove channels that stopped/closed/expired from active campaign metadata,
    /// and drop any campaign with no remaining active channels.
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

    /// Create or update a saved campaign preset and persist character settings.
    pub fn save_ad_campaign(&mut self, mut campaign: SavedAdCampaign) -> String {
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
        if let Some(existing) = self
            .char_settings
            .ad_campaigns
            .iter_mut()
            .find(|c| c.id == id)
        {
            *existing = campaign.clone();
            // Keep running campaign display name in sync if renamed.
            if !campaign.name.is_empty() {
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
        } else {
            self.char_settings.ad_campaigns.push(campaign);
        }
        self.save_char_settings();
        id
    }

    /// Delete a saved campaign preset and persist character settings.
    /// Any currently running instance continues under its name until stopped.
    pub fn delete_ad_campaign(&mut self, preset_id: &str) {
        self.char_settings
            .ad_campaigns
            .retain(|c| c.id != preset_id);
        for active in &mut self.active_campaigns {
            if active.preset_id.as_deref() == Some(preset_id) {
                active.preset_id = None;
            }
        }
        self.save_char_settings();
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
