use super::*;
impl Client {
    pub fn finish(&mut self, field: &Field, result: &str) {
        match &field.prompt {
            Prompt::Demo(_) => self.demo.finish(result),
            Prompt::Login => {
                if result == "C" {
                    self.stage = Stage::Offline;
                    return;
                }
                if result == "Y" {
                    self.sync.open();
                    return;
                }
                if let Some((name, password)) = result
                    .strip_prefix(['R', 'S'])
                    .and_then(|s| s.split_once('\n'))
                {
                    if !name.trim().is_empty() && !password.is_empty() {
                        self.reset();
                        self.login(name.trim().into(), password.into(), result.starts_with('R'));
                    }
                }
            }
            Prompt::PairCode(_) => self.sync.finish(result),
            Prompt::Characters(_) => {
                if let Some(query) = result.strip_prefix('S') {
                    match &mut self.stage {
                        Stage::Choose(account) => account.chooser.filter(query),
                        Stage::Online {
                            account,
                            choosing: true,
                            ..
                        } => account.chooser.filter(query),
                        _ => {}
                    }
                }
            }
            other => {
                if let Some(live) = self.input_session(field) {
                    live.finish(other.clone(), result);
                }
            }
        }
    }

    fn input_session(&mut self, field: &Field) -> Option<&mut Live> {
        let Stage::Online {
            sessions,
            active,
            choosing: false,
            ..
        } = &mut self.stage
        else {
            return None;
        };
        let live = sessions.get_mut(*active)?;
        (field.owner == Some(live.session_id)).then_some(live)
    }

    // Late text can update its original draft, but must never submit an action
    // after the foreground character or conversation changed.
    pub fn retire_input(&mut self, field: &Field, result: &str) {
        let Stage::Online { sessions, .. } = &mut self.stage else {
            return;
        };
        let Some(live) = sessions
            .iter_mut()
            .find(|s| Some(s.session_id) == field.owner)
        else {
            return;
        };
        match &field.prompt {
            Prompt::Message { .. }
            | Prompt::StatusMessage(_)
            | Prompt::AdBody(_)
            | Prompt::AdTags(_)
            | Prompt::CampaignName(_) => {
                if let Some(text) = result.strip_prefix(['S', 'D']) {
                    live.finish(field.prompt.clone(), &format!("D{text}"));
                }
            }
            Prompt::Search(..) | Prompt::People(_) | Prompt::Filter(_) | Prompt::AdSearch(_) => {
                live.finish(field.prompt.clone(), result)
            }
            _ => {}
        }
    }

    pub fn image(&mut self, field: &Field, bytes: Vec<u8>, ctx: &Context) {
        if let Prompt::Message { key, is_ad, .. } = &field.prompt {
            if let Some(live) = self.input_session(field) {
                live.review_image(ctx, key, *is_ad, bytes);
            }
        }
    }
}

impl Client {
    pub fn back(&mut self, ctx: &Context) -> bool {
        ctx.request_repaint();
        if self.sync.is_open() {
            self.sync.close();
            return true;
        }
        match &mut self.stage {
            Stage::Online {
                choosing,
                sessions,
                active,
                ..
            } => {
                if std::mem::take(choosing) {
                    return true;
                }
                sessions[*active].back(ctx)
            }
            Stage::Waiting(_) | Stage::Error(_) => {
                self.reset();
                true
            }
            Stage::Offline | Stage::Login | Stage::Choose(_) => false,
        }
    }
}
