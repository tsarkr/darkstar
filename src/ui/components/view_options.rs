//! Protégé-style view options: entity rendering, label settings, tree source and text size.

use eframe::egui;
use crate::core::render::{EntityRenderer, EntityRendering, ViewSettings};
use crate::core::settings::Language;
use crate::ui::app::DarkstarApp;

/// What the current renderer was built from.
pub type RendererKey = (u64, ViewSettings, Language);

/// Edit buffers of the label settings window.
pub struct LabelSettingsForm {
    /// One annotation property per line.
    properties: String,
    /// Comma separated language tags.
    languages: String,
    error: Option<String>,
}

const COMMON_LABEL_PROPERTIES: [&str; 5] =
    ["rdfs:label", "skos:prefLabel", "skos:altLabel", "dcterms:title", "foaf:name"];

impl DarkstarApp {
    /// Rebuilds the renderer, and everything showing names, when the ontology or the view changed.
    pub(crate) fn refresh_renderer(&mut self) {
        let current = self.renderer_key.as_ref().is_some_and(|(revision, view, language)| {
            *revision == self.manager.revision && *view == self.settings.view && *language == self.settings.language
        });
        if current { return; }
        let ui_language = if self.is_korean() { "ko" } else { "en" };
        self.renderer = EntityRenderer::new(
            &self.settings.view,
            ui_language,
            &self.manager.prefixes,
            &self.manager.memory.main_graph,
        );
        self.renderer_key = Some((self.manager.revision, self.settings.view.clone(), self.settings.language));
        self.label_index_revision = u64::MAX;
        self.classes_cache_dirty = true;
        self.properties_cache_dirty = true;
        self.individuals_cache_dirty = true;
        self.graph_needs_sync = true;
    }

    fn rendering_name(&self, mode: EntityRendering) -> &'static str {
        let i = self.i18n();
        match mode {
            EntityRendering::Automatic => i.render_automatic,
            EntityRendering::ShortName => i.render_short,
            EntityRendering::PrefixedName => i.render_prefixed,
            EntityRendering::Label => i.render_label,
            EntityRendering::LabelAndName => i.render_label_name,
            EntityRendering::FullIri => i.render_iri,
        }
    }

    /// View menu entries.
    pub(crate) fn render_view_options(&mut self, ui: &mut egui::Ui) {
        let i = self.i18n();
        let before = self.settings.view.clone();

        ui.label(egui::RichText::new(i.view_entity_names).weak());
        for mode in EntityRendering::ALL {
            if ui.radio(self.settings.view.rendering == mode, self.rendering_name(mode)).clicked() {
                self.settings.view.rendering = mode;
                ui.close_menu();
            }
        }
        if ui.button(i.view_label_settings).clicked() {
            self.open_label_settings();
            ui.close_menu();
        }
        ui.separator();

        ui.label(egui::RichText::new(i.view_hierarchy).weak());
        for (asserted, name) in [(false, i.view_inferred), (true, i.view_asserted)] {
            if ui.radio(self.settings.view.asserted_hierarchy == asserted, name).clicked() {
                self.settings.view.asserted_hierarchy = asserted;
                ui.close_menu();
            }
        }
        ui.separator();

        let scale = self.settings.ui_scale;
        if ui.button(i.view_text_larger).clicked() { self.set_ui_scale(ui.ctx(), scale + 0.1); }
        if ui.button(i.view_text_smaller).clicked() { self.set_ui_scale(ui.ctx(), scale - 0.1); }
        if ui.button(i.view_text_reset).clicked() { self.set_ui_scale(ui.ctx(), 1.0); }

        if self.settings.view != before { self.settings.save(); }
    }

    fn set_ui_scale(&mut self, ctx: &egui::Context, scale: f32) {
        self.settings.ui_scale = ((scale * 10.0).round() / 10.0).clamp(0.5, 2.0);
        ctx.set_pixels_per_point(ctx.native_pixels_per_point().unwrap_or(1.0) * self.settings.ui_scale);
        self.settings.save();
    }

    /// Asserted / inferred switch shown above the class and property trees.
    pub(crate) fn hierarchy_source_combo(&mut self, ui: &mut egui::Ui, id: &str) {
        let i = self.i18n();
        let before = self.settings.view.asserted_hierarchy;
        egui::ComboBox::from_id_salt(id)
            .selected_text(if before { i.view_asserted } else { i.view_inferred })
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut self.settings.view.asserted_hierarchy, false, i.view_inferred);
                ui.selectable_value(&mut self.settings.view.asserted_hierarchy, true, i.view_asserted);
            });
        if self.settings.view.asserted_hierarchy != before { self.settings.save(); }
    }

    fn property_lines(&self, view: &ViewSettings) -> String {
        let lines: Vec<String> = view
            .label_properties
            .iter()
            .map(|iri| self.renderer.prefixed(iri).unwrap_or_else(|| iri.clone()))
            .collect();
        lines.join("\n")
    }

    pub(crate) fn open_label_settings(&mut self) {
        self.label_settings_form = Some(LabelSettingsForm {
            properties: self.property_lines(&self.settings.view),
            languages: self.settings.view.label_languages.join(", "),
            error: None,
        });
    }

    pub(crate) fn render_label_settings(&mut self, ctx: &egui::Context) {
        let Some(mut form) = self.label_settings_form.take() else { return };
        let i = self.i18n();
        let mut open = true;
        let mut apply = false;
        let mut cancel = false;

        egui::Window::new(i.label_settings_title)
            .open(&mut open)
            .resizable(false)
            .collapsible(false)
            .default_width(380.0)
            .show(ctx, |ui| {
                ui.label(egui::RichText::new(i.label_properties).strong());
                ui.label(egui::RichText::new(i.label_properties_hint).weak());
                ui.add(egui::TextEdit::multiline(&mut form.properties).desired_rows(4).desired_width(f32::INFINITY));
                ui.horizontal_wrapped(|ui| {
                    for name in COMMON_LABEL_PROPERTIES {
                        let present = form.properties.lines().any(|l| l.trim() == name);
                        if ui.add_enabled(!present, egui::Button::new(format!("+ {}", name)).small()).clicked() {
                            if !form.properties.is_empty() && !form.properties.ends_with('\n') { form.properties.push('\n'); }
                            form.properties.push_str(name);
                        }
                    }
                });
                ui.add_space(8.0);
                ui.label(egui::RichText::new(i.label_languages).strong());
                ui.label(egui::RichText::new(i.label_languages_hint).weak());
                ui.add(egui::TextEdit::singleline(&mut form.languages).hint_text("ko, en").desired_width(f32::INFINITY));
                if let Some(error) = &form.error {
                    ui.colored_label(egui::Color32::from_rgb(230, 90, 90), error);
                }
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    apply = ui.button(i.apply).clicked();
                    cancel = ui.button(i.cancel).clicked();
                    if ui.button(i.label_defaults).clicked() {
                        form.properties = self.property_lines(&ViewSettings::default());
                        form.languages.clear();
                        form.error = None;
                    }
                });
            });

        if apply {
            match self.parse_label_settings(&form) {
                Ok((properties, languages)) => {
                    self.settings.view.label_properties = properties;
                    self.settings.view.label_languages = languages;
                    self.settings.save();
                    return;
                }
                Err(error) => form.error = Some(error),
            }
        }
        if open && !cancel { self.label_settings_form = Some(form); }
    }

    fn parse_label_settings(&self, form: &LabelSettingsForm) -> Result<(Vec<String>, Vec<String>), String> {
        let i = self.i18n();
        let mut properties: Vec<String> = Vec::new();
        for line in form.properties.lines().map(str::trim).filter(|l| !l.is_empty()) {
            let iri = self.renderer.resolve(line).ok_or_else(|| format!("{}: {}", i.label_unknown, line))?;
            if !properties.contains(&iri) { properties.push(iri); }
        }
        if properties.is_empty() { return Err(i.label_need_one.to_string()); }
        let languages = form.languages.split([',', ' ']).filter(|l| !l.is_empty()).map(str::to_string).collect();
        Ok((properties, languages))
    }
}
