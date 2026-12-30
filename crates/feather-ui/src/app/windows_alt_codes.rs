//! winit 0.30 only attaches WM_CHAR to pending key *presses*. Windows commits
//! Alt+numpad on Alt *release*. Keep Windows' own translation (including the
//! leading-zero code page choice) and deliver that orphan character to egui.

use windows_sys::Win32::UI::{
    Input::KeyboardAndMouse::{VK_MENU, VK_NUMPAD0, VK_NUMPAD9},
    WindowsAndMessaging::{
        KF_ALTDOWN, MSG, WM_CHAR, WM_KEYDOWN, WM_KEYUP, WM_SYSKEYDOWN, WM_SYSKEYUP,
    },
};

#[cfg(windows)]
pub(crate) fn hooks() -> (
    Option<eframe::EventLoopBuilderHook>,
    impl FnOnce(&eframe::CreationContext<'_>),
) {
    use std::{
        cell::OnceCell,
        rc::Rc,
        sync::{Arc, Mutex},
    };
    use winit::{
        platform::windows::EventLoopBuilderExtWindows,
        raw_window_handle::{HasWindowHandle, RawWindowHandle},
    };

    // The event loop is built before eframe creates the main window.
    let target = Rc::new(OnceCell::<(isize, egui::Context)>::new());
    let input = Arc::new(Mutex::new(AltCodes::default()));
    let hook_target = target.clone();
    let hook_input = input.clone();
    let builder: eframe::EventLoopBuilderHook = Box::new(move |builder| {
        builder.with_msg_hook(move |ptr| {
            let Some((hwnd, ctx)) = hook_target.get() else {
                return false;
            };
            // SAFETY: winit supplies a pointer to the current MSG for this callback.
            let msg = unsafe { &*ptr.cast::<MSG>() };
            if msg.hwnd as isize != *hwnd
                || !matches!(
                    msg.message,
                    WM_KEYDOWN | WM_SYSKEYDOWN | WM_KEYUP | WM_SYSKEYUP | WM_CHAR
                )
            {
                return false;
            }
            let handled = hook_input.lock().unwrap().message(msg);
            if handled {
                ctx.request_repaint();
            }
            handled
        });
    });
    let bind = move |cc: &eframe::CreationContext<'_>| {
        let Ok(handle) = cc.window_handle() else {
            return;
        };
        let RawWindowHandle::Win32(window) = handle.as_raw() else {
            return;
        };
        let _ = target.set((window.hwnd.get(), cc.egui_ctx.clone()));
        cc.egui_ctx.on_begin_pass(
            "Windows Alt codes",
            Arc::new(move |ctx| {
                ctx.input_mut(|i| input.lock().unwrap().flush(i.focused, &mut i.events));
            }),
        );
    };
    (Some(builder), bind)
}

#[derive(Default, PartialEq)]
enum Phase {
    #[default]
    Idle,
    Digits,
    Released,
}

#[derive(Default)]
struct AltCodes {
    phase: Phase,
    // egui can batch the commit with typing before and after the sequence.
    digits_this_pass: usize,
    commits: Vec<(usize, char)>,
}

impl AltCodes {
    fn message(&mut self, msg: &MSG) -> bool {
        let key = msg.wParam as u16;
        match msg.message {
            WM_SYSKEYDOWN | WM_KEYDOWN => {
                let alt = (msg.lParam >> 16) & KF_ALTDOWN as isize != 0;
                self.phase = if alt && (VK_NUMPAD0..=VK_NUMPAD9).contains(&key) {
                    self.digits_this_pass += 1;
                    Phase::Digits
                } else {
                    Phase::Idle
                };
            }
            WM_SYSKEYUP | WM_KEYUP if key == VK_MENU => {
                if self.phase == Phase::Digits {
                    self.phase = Phase::Released;
                }
            }
            WM_CHAR if self.phase == Phase::Released => {
                self.phase = Phase::Idle;
                if let Some(ch) = char::from_u32(msg.wParam as u32).filter(|ch| !ch.is_control()) {
                    self.commits.push((self.digits_this_pass, ch));
                    return true;
                }
            }
            _ => {}
        }
        false
    }

    fn flush(&mut self, focused: bool, events: &mut Vec<egui::Event>) {
        if !focused || events.contains(&egui::Event::WindowFocused(false)) {
            *self = Self::default();
            return;
        }
        self.digits_this_pass = 0;
        let mut index = 0;
        let mut digits = 0;
        for (after, ch) in self.commits.drain(..) {
            while digits < after && index < events.len() {
                if let egui::Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    ..
                } = events[index]
                {
                    if modifiers.alt && (egui::Key::Num0..=egui::Key::Num9).contains(&key) {
                        digits += 1;
                    }
                }
                index += 1;
            }
            events.insert(index, egui::Event::Text(ch.to_string()));
            index += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, Key, Modifiers};
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{VK_1, VK_LEFT, VK_X};

    fn msg(message: u32, key: u16) -> MSG {
        MSG {
            message,
            wParam: key.into(),
            lParam: if message == WM_SYSKEYDOWN { 1 << 29 } else { 0 },
            ..Default::default()
        }
    }

    fn enter(input: &mut AltCodes, digits: &str) {
        assert!(!input.message(&msg(WM_SYSKEYDOWN, VK_MENU)));
        for digit in digits.bytes() {
            let key = VK_NUMPAD0 + u16::from(digit - b'0');
            assert!(!input.message(&msg(WM_SYSKEYDOWN, key)));
            assert!(!input.message(&msg(WM_SYSKEYUP, key)));
        }
    }

    #[test]
    fn inserts_windows_translation_once_at_the_caret_across_frames() {
        let ctx = egui::Context::default();
        let id = egui::Id::new("editor");
        let mut text = String::from("ab");
        let mut input = AltCodes::default();
        let mut frame = |input: &mut AltCodes, mut events: Vec<Event>| {
            input.flush(true, &mut events);
            let _ = ctx.run(
                egui::RawInput {
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        ui.add(egui::TextEdit::singleline(&mut text).id(id))
                            .request_focus();
                    });
                },
            );
        };
        frame(&mut input, vec![]);
        enter(&mut input, "0169");
        frame(
            &mut input,
            vec![Event::Key {
                key: Key::ArrowLeft,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            }],
        );
        assert!(!input.message(&msg(WM_KEYUP, VK_MENU)));
        assert!(input.message(&msg(WM_CHAR, '©' as u16)));
        assert!(!input.message(&msg(WM_CHAR, '©' as u16)));
        frame(&mut input, vec![Event::Text("x".into())]);
        frame(&mut input, vec![]);
        assert_eq!(text, "a©xb");
    }

    #[test]
    fn preserves_order_of_batched_codes_and_normal_typing() {
        let mut input = AltCodes::default();
        let mut events = vec![Event::Text("a".into())];
        for (digit, ch) in [(Key::Num3, '♥'), (Key::Num1, '☺')] {
            enter(&mut input, if digit == Key::Num3 { "3" } else { "1" });
            events.push(Event::Key {
                key: digit,
                physical_key: Some(digit),
                pressed: true,
                repeat: false,
                modifiers: Modifiers::ALT,
            });
            assert!(!input.message(&msg(WM_SYSKEYUP, VK_MENU)));
            assert!(input.message(&msg(WM_CHAR, ch as u16)));
            events.push(Event::Text("z".into()));
        }
        input.flush(true, &mut events);
        let text: String = events
            .iter()
            .filter_map(|event| match event {
                Event::Text(s) => Some(s.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(text, "a♥z☺z");
    }

    #[test]
    fn shortcuts_ordinary_typing_and_cancelled_sequences_pass_through() {
        let mut input = AltCodes::default();
        for key in [VK_LEFT, VK_1] {
            assert!(!input.message(&msg(WM_SYSKEYDOWN, key)));
            assert!(!input.message(&msg(WM_SYSKEYUP, VK_MENU)));
            assert!(!input.message(&msg(WM_CHAR, 'x' as u16)));
        }
        enter(&mut input, "0");
        input.message(&msg(WM_KEYUP, VK_MENU));
        assert!(!input.message(&msg(WM_KEYDOWN, VK_X)));
        assert!(!input.message(&msg(WM_CHAR, 'x' as u16)));
        enter(&mut input, "013");
        input.message(&msg(WM_KEYUP, VK_MENU));
        assert!(!input.message(&msg(WM_CHAR, 13)));
        assert!(input.commits.is_empty());
    }

    #[test]
    fn losing_focus_discards_pending_and_unfinished_codes() {
        let mut input = AltCodes::default();
        enter(&mut input, "3");
        input.message(&msg(WM_KEYUP, VK_MENU));
        assert!(input.message(&msg(WM_CHAR, '♥' as u16)));
        enter(&mut input, "1");
        input.flush(false, &mut vec![]);
        input.message(&msg(WM_KEYUP, VK_MENU));
        assert!(!input.message(&msg(WM_CHAR, '☺' as u16)));
        let mut events = vec![];
        input.flush(true, &mut events);
        assert!(events.is_empty());
    }
}
