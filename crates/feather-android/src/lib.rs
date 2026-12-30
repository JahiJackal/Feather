#![cfg(any(target_os = "android", test))]

mod bbcode_doc;
mod chat;
mod chooser;
mod client;
mod eicons;
mod input;
mod insets;
mod live;
mod media;
mod rich;
mod syncing;

#[cfg(target_os = "android")]
mod android {
    use super::{
        client::Client,
        input::{Field, Prompt},
        live::Background,
        rich,
    };
    use android_activity::AndroidApp;
    use jni::{
        objects::{GlobalRef, JObject, JString, JValue},
        JavaVM,
    };
    use std::{sync::Arc, time::Duration};

    fn call_bridge(
        bridge: &(JavaVM, GlobalRef),
        f: impl FnOnce(&mut jni::JNIEnv, &JObject) -> jni::errors::Result<()>,
    ) {
        if let Ok(mut env) = bridge.0.attach_current_thread() {
            let res = env.with_local_frame(12, |env| f(env, bridge.1.as_obj()));
            if res.is_err() && env.exception_check().unwrap_or(false) {
                let _ = env.exception_clear();
            }
        }
    }

    fn make_background(app: &AndroidApp) -> Background {
        let bridge = (|| -> jni::errors::Result<(JavaVM, GlobalRef)> {
            let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast())? };
            let activity = unsafe { JObject::from_raw(app.activity_as_ptr().cast()) };
            let global = {
                let mut env = vm.attach_current_thread()?;
                env.with_local_frame(8, |env| {
                    let obj = env
                        .call_method(&activity, "createBridge", "()Ljava/lang/Object;", &[])?
                        .l()?;
                    env.new_global_ref(obj)
                })?
            };
            Ok((vm, global))
        })()
        .ok()
        .map(Arc::new);
        let Some(bridge) = bridge else {
            return Background::default();
        };
        let b_notify = bridge.clone();
        let b_cancel = bridge.clone();
        let b_status = bridge.clone();
        let b_url = bridge.clone();
        let b_copy = bridge;
        Background {
            notify: Arc::new(move |note| {
                call_bridge(&b_notify, |env, obj| {
                    let title = env.new_string(&note.title)?;
                    let body = env.new_string(&note.body)?;
                    let key = env.new_string(&note.conversation_key)?;
                    env.call_method(
                        obj,
                        "notifyMessage",
                        "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Z)V",
                        &[
                            JValue::Object(&title),
                            JValue::Object(&body),
                            JValue::Object(&key),
                            JValue::Bool(note.is_urgent.into()),
                        ],
                    )?;
                    Ok(())
                });
            }),
            cancel: Arc::new(move |key| {
                call_bridge(&b_cancel, |env, obj| {
                    let key = env.new_string(key)?;
                    env.call_method(
                        obj,
                        "cancelNotification",
                        "(Ljava/lang/String;)V",
                        &[JValue::Object(&key)],
                    )?;
                    Ok(())
                });
            }),
            status: Arc::new(move |character, status| {
                call_bridge(&b_status, |env, obj| {
                    let character = env.new_string(character)?;
                    let status = env.new_string(status)?;
                    env.call_method(
                        obj,
                        "updateConnection",
                        "(Ljava/lang/String;Ljava/lang/String;)V",
                        &[JValue::Object(&character), JValue::Object(&status)],
                    )?;
                    Ok(())
                });
            }),
            open_url: Arc::new(move |url| {
                call_bridge(&b_url, |env, obj| {
                    let url = env.new_string(url)?;
                    env.call_method(
                        obj,
                        "openUrl",
                        "(Ljava/lang/String;)V",
                        &[JValue::Object(&url)],
                    )?;
                    Ok(())
                });
            }),
            copy_text: Arc::new(move |text| {
                call_bridge(&b_copy, |env, obj| {
                    let text = env.new_string(text)?;
                    env.call_method(
                        obj,
                        "copyText",
                        "(Ljava/lang/String;)V",
                        &[JValue::Object(&text)],
                    )?;
                    Ok(())
                });
            }),
        }
    }

    #[no_mangle]
    fn android_main(app: AndroidApp) {
        // Match the provider selected by the desktop executable.
        #[allow(deprecated)]
        let _ = rustls::crypto::ring::default_provider().install_default();
        let options = eframe::NativeOptions {
            android_app: Some(app.clone()),
            ..Default::default()
        };
        eframe::run_native(
            "Feather",
            options,
            Box::new(move |cc| {
                rich::install_fonts(&cc.egui_ctx);
                let bg = make_background(&app);
                Ok(Box::new(Feather {
                    client: Client::with_background(app.internal_data_path(), bg),
                    app,
                    editing: None,
                    generation: 0,
                    bounds: [0; 4],
                    connection: None,
                    error: false,
                }))
            }),
        )
        .unwrap();
    }

    struct Feather {
        app: AndroidApp,
        client: Client,
        editing: Option<Prompt>,
        generation: i32,
        bounds: [i32; 4],
        connection: Option<(String, &'static str)>,
        error: bool,
    }

    impl Feather {
        fn with_activity<T>(
            &self,
            f: impl FnOnce(&mut jni::JNIEnv, &JObject) -> jni::errors::Result<T>,
        ) -> jni::errors::Result<T> {
            // AndroidApp owns both references for this call. Never free the activity
            // or keep it across activity recreation. Release temporary JNI strings each poll.
            let vm = unsafe { JavaVM::from_raw(self.app.vm_as_ptr().cast())? };
            let activity = unsafe { JObject::from_raw(self.app.activity_as_ptr().cast()) };
            let mut env = vm.attach_current_thread()?;
            let result = env.with_local_frame(12, |env| f(env, &activity));
            if result.is_err() && env.exception_check()? {
                env.exception_clear()?;
            }
            result
        }

        fn poll_open_conversation(&self) -> jni::errors::Result<Option<String>> {
            self.with_activity(|env, activity| {
                let value = env
                    .call_method(
                        activity,
                        "takeOpenConversation",
                        "()Ljava/lang/String;",
                        &[],
                    )?
                    .l()?;
                if value.is_null() {
                    return Ok(None);
                }
                let value = JString::from(value);
                let key: String = env.get_string(&value)?.into();
                Ok(Some(key))
            })
        }

        fn sync_connection(&mut self, next: Option<(String, &'static str)>) {
            if self.connection == next {
                return;
            }
            let (active, character, status) = match &next {
                Some((character, status)) => (true, character.as_str(), *status),
                None => (false, "", ""),
            };
            let _ = self.with_activity(|env, activity| {
                let character = env.new_string(character)?;
                let status = env.new_string(status)?;
                env.call_method(
                    activity,
                    "setConnection",
                    "(ZLjava/lang/String;Ljava/lang/String;)V",
                    &[
                        JValue::Bool(active.into()),
                        JValue::Object(&character),
                        JValue::Object(&status),
                    ],
                )?;
                Ok(())
            });
            self.connection = next;
        }

        fn poll(&self) -> jni::errors::Result<Option<String>> {
            self.with_activity(|env, activity| {
                let value = env
                    .call_method(
                        activity,
                        "takeInput",
                        "(I)Ljava/lang/String;",
                        &[JValue::Int(self.generation)],
                    )?
                    .l()?;
                if value.is_null() {
                    return Ok(None);
                }
                let value = JString::from(value);
                let text: String = env.get_string(&value)?.into();
                Ok(Some(text))
            })
        }

        fn bind(
            &mut self,
            field: Option<Field>,
            scale: f32,
            submitted: Option<&str>,
        ) -> jni::errors::Result<()> {
            let same = match (&self.editing, &field) {
                (Some(old), Some(new)) => old.same_target(&new.prompt),
                (None, None) => return Ok(()),
                _ => false,
            };
            let bounds = field.as_ref().map_or([0; 4], |f| f.pixels(scale));
            let (kind, hint, draft) = field
                .as_ref()
                .map(|f| f.prompt.fields())
                .unwrap_or_default();
            if !same || bounds != self.bounds {
                if !same {
                    self.generation = self.generation.wrapping_add(1);
                }
                self.with_activity(|env, activity| {
                    let kind = env.new_string(kind)?;
                    let hint = env.new_string(hint)?;
                    let draft = env.new_string(draft)?;
                    env.call_method(
                        activity,
                        "bind",
                        "(ILjava/lang/String;Ljava/lang/String;Ljava/lang/String;IIII)V",
                        &[
                            JValue::Int(self.generation),
                            JValue::Object(&kind),
                            JValue::Object(&hint),
                            JValue::Object(&draft),
                            JValue::Int(bounds[0]),
                            JValue::Int(bounds[1]),
                            JValue::Int(bounds[2]),
                            JValue::Int(bounds[3]),
                        ],
                    )?;
                    Ok(())
                })?;
                self.bounds = bounds;
            }
            if same && matches!(kind, "message" | "private" | "status" | "memo") {
                let old = self.editing.as_ref().unwrap().fields().2;
                let choice = field.as_ref().and_then(|f| f.choice.as_ref());
                if submitted.is_some()
                    || choice.is_some()
                    || (old != draft && matches!(kind, "message" | "status" | "memo"))
                {
                    self.with_activity(|env, activity| {
                        let (previous, next, caret) = match choice {
                            Some((text, pos)) => (draft, text.as_str(), *pos),
                            None => (submitted.unwrap_or(old), draft, -1),
                        };
                        let previous = env.new_string(previous)?;
                        let draft = env.new_string(next)?;
                        env.call_method(
                            activity,
                            "reconcile",
                            "(ILjava/lang/String;Ljava/lang/String;I)V",
                            &[
                                JValue::Int(self.generation),
                                JValue::Object(&previous),
                                JValue::Object(&draft),
                                JValue::Int(caret),
                            ],
                        )?;
                        Ok(())
                    })?;
                }
            }
            self.editing = field.map(|f| f.prompt);
            Ok(())
        }
    }

    impl eframe::App for Feather {
        fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] {
            crate::chat::NAVY.to_normalized_gamma_f32()
        }

        fn raw_input_hook(&mut self, ctx: &egui::Context, input: &mut egui::RawInput) {
            if let Some(screen) = input.screen_rect {
                let packed = self
                    .with_activity(|env, activity| {
                        input.focused |= env.get_field(activity, "editorFocused", "Z")?.z()?;
                        let caret = env.get_field(activity, "caret", "I")?.i()?;
                        ctx.data_mut(|d| d.insert_temp(egui::Id::new("android-caret"), caret));
                        let safe = env.get_field(activity, "safeInsets", "J")?.j()? as u64;
                        let keyboard = env.get_field(activity, "keyboard", "I")?.i()? as u64;
                        Ok(safe.max((safe & !0xffff) | keyboard.min(0xffff)))
                    })
                    .unwrap_or_default();
                input.screen_rect = Some(crate::insets::safe_rect(
                    screen,
                    packed,
                    ctx.pixels_per_point(),
                ));
                if packed == 0 {
                    ctx.request_repaint_after(Duration::from_millis(100));
                }
            }
        }

        fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
            if let Ok(Some(key)) = self.poll_open_conversation() {
                self.client.open_conversation(&key);
            }
            let mut submitted = None;
            if let Some(target) = &self.editing {
                match self.poll() {
                    Ok(Some(value)) => {
                        let prompt = target.clone();
                        if matches!(
                            prompt,
                            Prompt::Demo(_)
                                | Prompt::Message { .. }
                                | Prompt::Private
                                | Prompt::StatusMessage(_)
                                | Prompt::Memo(_)
                        ) {
                            submitted = value.strip_prefix('S').map(str::to_owned);
                        }
                        // Avoid echoing IME composition back into the native text buffer.
                        if let Some(draft) = value.strip_prefix('D') {
                            if let Some(
                                Prompt::Demo(previous)
                                | Prompt::PairCode(previous)
                                | Prompt::StatusMessage(previous)
                                | Prompt::Memo(previous)
                                | Prompt::Message {
                                    draft: previous, ..
                                },
                            ) = &mut self.editing
                            {
                                draft.clone_into(previous);
                            }
                        }
                        self.client.finish(prompt, &value);
                    }
                    Ok(None) => {}
                    Err(_) => self.error = true,
                }
            }
            let field = self.client.show(ctx);
            self.sync_connection(self.client.connection_info());
            if let Some((name, password, remember)) = self.client.accepted_login() {
                // Keep credentials out of UI state, diagnostics and settings files.
                let data = if remember {
                    (name.to_owned(), password.to_owned())
                } else {
                    Default::default()
                };
                if self
                    .with_activity(|env, activity| {
                        let account = env.new_string(data.0)?;
                        let secret = env.new_string(data.1)?;
                        env.call_method(
                            activity,
                            "acceptedLogin",
                            "(Ljava/lang/String;Ljava/lang/String;Z)V",
                            &[
                                JValue::Object(&account),
                                JValue::Object(&secret),
                                JValue::Bool(remember.into()),
                            ],
                        )?;
                        Ok(())
                    })
                    .is_err()
                {
                    self.error = true;
                }
            }
            if self
                .bind(field, ctx.pixels_per_point(), submitted.as_deref())
                .is_err()
            {
                self.error = true;
            }
            if self.editing.is_some() {
                ctx.request_repaint_after(Duration::from_millis(60));
            }
            if self.error {
                egui::Window::new("Could not open Android input").show(ctx, |ui| {
                    if ui.button("Dismiss").clicked() {
                        self.error = false;
                    }
                });
            }
        }
    }
}
