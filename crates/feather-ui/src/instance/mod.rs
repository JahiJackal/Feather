//! One window per user and release binary. Claim the signal before creating
//! the event loop so a second launch during startup also reaches the first.
#[cfg(unix)]
mod unix;
#[cfg(unix)]
use unix::Signal;
#[cfg(windows)]
mod windows;
#[cfg(windows)]
use windows::Signal;

use egui::{Context, ViewportCommand, ViewportId};
use sha2::{Digest, Sha256};
use std::{fs::File, io};

pub enum Launch {
    Forwarded,
    Start(Option<Listener>),
}

pub struct Listener(Signal);

// Hash the executable as a stream. Identical copies share a key even when
// their installation paths and timestamps differ. Keep Unix socket names short.
fn build_id(mut executable: impl io::Read) -> io::Result<String> {
    let mut hash = Sha256::new();
    io::copy(&mut executable, &mut hash)?;
    Ok(hex::encode(&hash.finalize()[..16]))
}

pub fn claim() -> Launch {
    if cfg!(any(debug_assertions, feature = "dev-tools")) {
        return Launch::Start(None);
    }

    let signal = std::env::current_exe()
        .and_then(File::open)
        .and_then(build_id)
        .and_then(|id| Signal::claim(&id));
    match signal {
        Ok(Some(signal)) => Launch::Start(Some(Listener(signal))),
        Ok(None) => Launch::Forwarded,
        Err(err) => {
            // A broken runtime directory must not prevent manual startup.
            tracing::warn!("Cannot check for a running Feather window: {err}");
            Launch::Start(None)
        }
    }
}

impl Listener {
    pub fn listen(self, ctx: Context) {
        // The process owns this listener for its lifetime. No timer or repaint
        // polling is needed, even when idle on the login screen.
        if let Err(err) = std::thread::Builder::new()
            .name("feather-activation".into())
            .spawn(move || loop {
                if let Err(err) = self.0.wait() {
                    tracing::warn!("Window activation listener stopped: {err}");
                    break;
                }
                activate(&ctx);
            })
        {
            tracing::warn!("Could not start window activation listener: {err}");
        }
    }
}

fn activate(ctx: &Context) {
    ctx.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::Minimized(false));
    ctx.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::Focus);
    // Native Wayland delegates activation to the compositor.
    #[cfg(target_os = "linux")]
    if std::env::var_os("FCHAT_FORCE_WAYLAND").is_some() || std::env::var_os("DISPLAY").is_none() {
        ctx.send_viewport_cmd_to(
            ViewportId::ROOT,
            ViewportCommand::RequestUserAttention(egui::UserAttentionType::Informational),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_version_rebuilds_only_match_when_the_bytes_match() {
        let a = build_id(&b"Feather 1.0.0 build A"[..]).unwrap();
        let copy = build_id(&b"Feather 1.0.0 build A"[..]).unwrap();
        let b = build_id(&b"Feather 1.0.0 build B"[..]).unwrap();
        assert_eq!(a, copy);
        assert_ne!(a, b);
    }

    #[cfg(any(debug_assertions, feature = "dev-tools"))]
    #[test]
    fn development_launches_neither_forward_nor_listen() {
        assert!(matches!(claim(), Launch::Start(None)));
        assert!(matches!(claim(), Launch::Start(None)));
    }

    #[test]
    fn activation_restores_before_focusing_root() {
        let ctx = Context::default();
        let output = ctx.run(Default::default(), |ctx| activate(ctx));
        assert!(output.viewport_output[&ViewportId::ROOT]
            .commands
            .starts_with(&[ViewportCommand::Minimized(false), ViewportCommand::Focus]));
    }
}
