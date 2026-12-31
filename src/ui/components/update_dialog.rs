//! New-version notification: once-per-launch check and the update window.

use eframe::egui;
use crate::core::updater::{UpdateStatus, CURRENT_VERSION};
use crate::ui::app::DarkstarApp;

impl DarkstarApp {
    pub(crate) fn check_for_updates(&mut self, ctx: &egui::Context, manual: bool) {
        let ctx = ctx.clone();
        self.updater.check(manual, move || ctx.request_repaint());
    }

    /// Runs the automatic check once per launch and collects finished checks.
    pub(crate) fn poll_updates(&mut self, ctx: &egui::Context) {
        if !self.updater.auto_check_done {
            self.updater.auto_check_done = true;
            if self.settings.check_updates {
                self.check_for_updates(ctx, false);
            }
        }
        self.updater.poll(self.settings.skipped_update.as_deref());
    }

    pub(crate) fn render_update_window(&mut self, ctx: &egui::Context) {
        if !self.updater.show_window { return; }
        let i = self.i18n();
        let mut open = true;
        let mut close = false;
        let mut retry = false;
        let mut skip = None;

        egui::Window::new(i.update_title)
            .open(&mut open)
            .resizable(false)
            .collapsible(false)
            .default_width(420.0)
            .show(ctx, |ui| {
                ui.label(format!("{}: v{}", i.update_current, CURRENT_VERSION));
                match &self.updater.status {
                    UpdateStatus::Idle | UpdateStatus::Checking => {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label(i.update_checking);
                        });
                    }
                    UpdateStatus::UpToDate => {
                        ui.label(i.update_up_to_date);
                        ui.add_space(10.0);
                        close = ui.button(i.close).clicked();
                    }
                    UpdateStatus::Failed(err) => {
                        ui.label(i.update_failed);
                        ui.label(egui::RichText::new(err).weak());
                        ui.add_space(10.0);
                        ui.horizontal(|ui| {
                            retry = ui.button(i.update_retry).clicked();
                            close = ui.button(i.close).clicked();
                        });
                    }
                    UpdateStatus::Available(release) => {
                        let date = if release.date.is_empty() { String::new() } else { format!(" ({})", release.date) };
                        ui.label(egui::RichText::new(format!("{}: v{}{}", i.update_new, release.version, date)).strong());
                        if !release.notes.is_empty() {
                            ui.add_space(8.0);
                            ui.label(egui::RichText::new(i.update_notes).strong());
                            ui.group(|ui| {
                                egui::ScrollArea::vertical().max_height(220.0).show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.label(&release.notes);
                                });
                            });
                        }
                        ui.add_space(10.0);
                        ui.horizontal(|ui| {
                            if ui.button(i.update_open_page).clicked() {
                                ctx.open_url(egui::OpenUrl::new_tab(&release.page_url));
                                close = true;
                            }
                            close |= ui.button(i.update_later).clicked();
                            if ui.button(i.update_skip).clicked() {
                                skip = Some(release.version.clone());
                            }
                        });
                    }
                }
            });

        if !open || close {
            self.updater.show_window = false;
        }
        if retry {
            self.check_for_updates(ctx, true);
        }
        if let Some(version) = skip {
            self.settings.skipped_update = Some(version);
            self.settings.save();
            self.updater.status = UpdateStatus::Idle;
            self.updater.show_window = false;
        }
    }
}
