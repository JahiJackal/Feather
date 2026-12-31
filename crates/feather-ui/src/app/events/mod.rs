use crate::app::FeatherApp;
use tokio::sync::mpsc;

mod actions;
mod backup;
mod files;
mod friends;
mod horizon;
mod mappings;
mod profile;
mod results;
mod session;
mod shutdown;
mod sync;
mod themes;
mod visualiser;

pub(super) use results::BgResult;
pub(super) use shutdown::Shutdown;
use std::future::Future;

/// Every delivered result wakes egui, including login and update progress.
/// Dropping the receiver during shutdown makes late completions harmless.
#[derive(Clone)]
pub(super) struct ResultSender {
    tx: mpsc::UnboundedSender<BgResult>,
    ctx: egui::Context,
}

impl ResultSender {
    pub(super) fn channel(ctx: &egui::Context) -> (Self, mpsc::UnboundedReceiver<BgResult>) {
        let (tx, rx) = mpsc::unbounded_channel();
        (
            Self {
                tx,
                ctx: ctx.clone(),
            },
            rx,
        )
    }

    pub(super) fn send(&self, result: BgResult) {
        if self.tx.send(result).is_ok() {
            self.ctx.request_repaint();
        }
    }
}

impl FeatherApp {
    fn spawn_result(&self, task: impl Future<Output = BgResult> + Send + 'static) {
        self.spawn_optional(async move { Some(task.await) });
    }

    fn spawn_optional(&self, task: impl Future<Output = Option<BgResult>> + Send + 'static) {
        let tx = self.bg_tx.clone();
        self.rt.spawn(async move {
            if let Some(result) = task.await {
                tx.send(result);
            }
        });
    }

    fn spawn_blocking_result(&self, task: impl FnOnce() -> BgResult + Send + 'static) {
        let tx = self.bg_tx.clone();
        self.rt.spawn_blocking(move || tx.send(task()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn background_results_wake_the_ui_and_preserve_delivery_order() {
        let ctx = egui::Context::default();
        for _ in 0..3 {
            let _ = ctx.run(Default::default(), |_| {});
        }
        assert!(!ctx.has_requested_repaint());
        let (sender, mut receiver) = ResultSender::channel(&ctx);
        let worker = sender.clone();
        std::thread::spawn(move || {
            worker.send(BgResult::LoginErr {
                tab_id: 11,
                error: "offline".into(),
            });
            worker.send(BgResult::EIconIndexErr);
        })
        .join()
        .unwrap();
        assert!(ctx.has_requested_repaint());
        assert!(matches!(
            receiver.try_recv(),
            Ok(BgResult::LoginErr { tab_id: 11, .. })
        ));
        assert!(matches!(receiver.try_recv(), Ok(BgResult::EIconIndexErr)));
        assert!(receiver.try_recv().is_err());
        drop(receiver);
        sender.send(BgResult::EIconIndexErr);
    }
}
