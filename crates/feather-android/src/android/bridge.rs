use super::*;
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

pub(super) fn make_background(app: &AndroidApp) -> Background {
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
    let b_clear = bridge.clone();
    let b_status = bridge.clone();
    let b_url = bridge.clone();
    let b_copy = bridge;
    Background {
        notify: Arc::new(move |note| {
            call_bridge(&b_notify, |env, obj| {
                let title = env.new_string(format!("{} · {}", note.title, note.character_name))?;
                let body = env.new_string(&note.body)?;
                let key = env.new_string(crate::live::notification_key(
                    &note.character_name,
                    &note.conversation_key,
                ))?;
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
        clear_character: Arc::new(move |character| {
            call_bridge(&b_clear, |env, obj| {
                let prefix = env.new_string(crate::live::notification_key(character, ""))?;
                env.call_method(
                    obj,
                    "clearCharacter",
                    "(Ljava/lang/String;)V",
                    &[JValue::Object(&prefix)],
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
