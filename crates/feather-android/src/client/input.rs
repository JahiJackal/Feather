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
        (field.owner.as_deref() == Some(live.own_character().as_str())).then_some(live)
    }

    pub fn image(&mut self, field: &Field, bytes: Vec<u8>, ctx: &Context) {
        if let Prompt::Message { key, .. } = &field.prompt {
            if let Some(live) = self.input_session(field) {
                live.review_image(ctx, key, bytes);
            }
        }
    }
}
