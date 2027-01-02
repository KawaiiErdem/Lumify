//! Lumify Android — 100% Pure-Rust mobile & tablet music experience.
//! Shares `lumify-core`, `lumify-theme`, `lumify-lyrics`, `lumify-providers`,
//! `lumify-i18n`, and `lumify-audio` across Linux, Windows, and Android.

pub mod bridge;
pub mod icons;
pub mod state;
pub mod theme_ui;
pub mod views;

use crate::state::LumifyMobileApp;
use crate::theme_ui::apply_egui_theme;

impl eframe::App for LumifyMobileApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let screen = ctx.content_rect().size();
        let visuals_changed = self.tick(&ctx, screen);
        if visuals_changed {
            apply_egui_theme(&ctx, self.active_scheme, self.theme_cfg.style);
        }
        views::render_app(self, ui);

        // Full 60-120 FPS whenever ANY spring, waterfall transition, modal fade, veil, or track is animating!
        if self.needs_continuous_repaint() {
            ctx.request_repaint();
        } else {
            ctx.request_repaint_after(std::time::Duration::from_millis(80));
        }
    }
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub fn android_main(app: android_activity::AndroidApp) {
    android_logger::init_once(
        android_logger::Config::default()
            .with_max_level(log::LevelFilter::Info)
            .with_tag("Lumify"),
    );

    bridge::set_android_activity(app.vm_as_ptr(), app.activity_as_ptr());
    if let Some(dir) = app.internal_data_path() {
        bridge::set_android_data_dir(dir);
    }
    bridge::init_platform_hooks();

    let mut options = eframe::NativeOptions::default();
    options.android_app = Some(app);
    options.renderer = eframe::Renderer::Glow;

    let _ = eframe::run_native(
        "Lumify",
        options,
        Box::new(|cc| Ok(Box::new(LumifyMobileApp::new(cc)))),
    );
}

#[cfg(test)]
mod tests {
    use super::bridge::{drain_deeplinks, push_deeplink, should_allow_landscape_rotation};

    #[test]
    fn phone_locks_portrait_except_fullscreen_lyrics_and_tablet_always_rotates() {
        assert!(!should_allow_landscape_rotation(false, false));
        assert!(should_allow_landscape_rotation(false, true));
        assert!(should_allow_landscape_rotation(true, false));
        assert!(should_allow_landscape_rotation(true, true));
    }

    #[test]
    fn deeplink_bridge_queues_and_drains_cleanly() {
        push_deeplink("lumify://jam/TEST1234".into());
        push_deeplink("lumify://blend/MIX99887".into());
        let drained = drain_deeplinks();
        assert!(drained.iter().any(|u| u == "lumify://jam/TEST1234"));
        assert!(drained.iter().any(|u| u == "lumify://blend/MIX99887"));
        assert!(drain_deeplinks().is_empty());
    }
}
