use std::collections::HashMap;
use eframe::egui;
use egui_extras::{Column, TableBuilder};
use sophia::api::prelude::*;

use crate::memory::{normalize_fact_owned, Fact};
use crate::rules::custom::{self, CustomRule};
use crate::rules::InferenceRule;
use crate::ui::app::DarkstarApp;

const RULES_SYNTAX_HELP: &str = "\
SWRL / Datalog 커스텀 규칙 문법:
  • 접두어: @prefix ex: <http://example.org/> . (rdf:, rdfs:, owl:, xsd:, sh:, swrlb: 기본 내장)
  • 규칙 이름(선택): [rule-name] 조건부 -> 결론부 .
  • 논리곱(AND):  ^  또는  ,  또는  &&
  • 함의(THEN):   ->  또는  =>  또는  →
  • 클래스 원자:  ex:Person(?x)          ⇔  (?x rdf:type ex:Person)
  • 속성 원자:    ex:hasParent(?x, ?y)   ⇔  (?x ex:hasParent ?y)
  • 비교 필터:    ?age >= 19, ?x != ?y, ?code == \"KR\"
  • 내장 함수:    swrlb:contains(?s, \"키워드\"), swrlb:startsWith(?s, \"A\"), swrlb:matches(?s, \"^[0-9]+$\")
  • 모순 검출:    ex:Minor(?x) ^ ex:Voter(?x) -> owl:Nothing(?x)";

const RULE_EXAMPLES: &[(&str, &str, &str)] = &[
    (
        "가족 관계 & 연령 분류 (SWRL Family & Age)",
        "SWRL Family & Age Classification",
        custom::DEFAULT_CUSTOM_RULES,
    ),
    (
        "동료 관계 추론 (Datalog Colleagues with !=)",
        "Datalog Colleagues (?x != ?y)",
        r#"@prefix ex: <http://example.org/> .

# 같은 조직에서 일하는 서로 다른 두 사람은 동료(colleagueOf)
[colleague-rule]
  (?x ex:worksFor ?org), (?y ex:worksFor ?org), ?x != ?y
  => (?x ex:colleagueOf ?y) .
"#,
    ),
    (
        "문자열 필터 기반 태깅 (swrlb:contains / matches)",
        "String Built-ins (swrlb:contains / matches)",
        r#"@prefix ex: <http://example.org/> .

# 라벨에 '운동' 또는 '독립'이 포함된 활동을 주요 역사 사건으로 분류
[historic-keyword-tag]
  rdfs:label(?x, ?lbl) ^ swrlb:contains(?lbl, "독립")
  -> ex:HistoricEntity(?x) .
"#,
    ),
    (
        "무결성 모순 검출 (-> owl:Nothing)",
        "Integrity Constraint via owl:Nothing",
        r#"@prefix ex: <http://example.org/> .

# 미성년자(age < 19)이면서 유권자(Voter)이면 논리적 모순(Inconsistency) 발생
[minor-voter-conflict]
  ex:Voter(?x) ^ ex:age(?x, ?a) ^ ?a < 19
  -> owl:Nothing(?x) .
"#,
    ),
];

impl DarkstarApp {
    /// Parses `custom_rules_buffer`, installs active rules into `manager`, runs reasoning,
    /// and collects all facts currently entailed by the custom rules.
    pub fn apply_and_run_custom_rules(&mut self, preserve_toggles: bool) {
        let prev_toggles: HashMap<String, bool> = if preserve_toggles {
            self.custom_rules_parsed
                .iter()
                .map(|r| (r.name.clone(), r.enabled))
                .collect()
        } else {
            HashMap::new()
        };

        match custom::parse_rules_document(&self.custom_rules_buffer, None) {
            Ok(mut rules) => {
                for r in &mut rules {
                    if let Some(&en) = prev_toggles.get(&r.name) {
                        r.enabled = en;
                    }
                }
                self.custom_rules_error = None;
                self.custom_rules_parsed = rules.clone();

                let active_for_engine = if self.custom_rules_enabled {
                    rules
                } else {
                    Vec::new()
                };
                self.manager.set_custom_rules(active_for_engine);
                self.manager.run_reasoning(&self.settings.enabled_rules);
                self.refresh_custom_rule_matches();

                // Persist in settings
                self.settings.custom_rules_text = self.custom_rules_buffer.clone();
                self.settings.custom_rules_enabled = self.custom_rules_enabled;
                self.settings.save();

                self.source_needs_sync = true;
                self.graph_needs_sync = true;
                self.dl_index_revision = u64::MAX;
            }
            Err(err) => {
                self.custom_rules_error = Some(err);
            }
        }
    }

    /// Re-evaluates each active custom rule over `main_graph` to list facts produced by custom rules
    /// (excluding facts that were already directly asserted in `asserted_graph`).
    pub fn refresh_custom_rule_matches(&mut self) {
        self.custom_rule_matches.clear();
        self.custom_rules_matches_revision = self.manager.revision;
        if !self.custom_rules_enabled {
            return;
        }

        let main = &self.manager.memory.main_graph;
        let asserted = &self.manager.memory.asserted_graph;

        for rule in &self.custom_rules_parsed {
            if !rule.enabled {
                continue;
            }
            if let Ok(facts) = rule.apply(main, main) {
                for f in facts {
                    let nf = normalize_fact_owned(f);
                    let st = crate::rules::engine::InferenceEngine::make_term(&nf.s);
                    let pt = crate::rules::engine::InferenceEngine::make_term(&nf.p);
                    let ot = crate::rules::engine::InferenceEngine::make_term(&nf.o);
                    if !asserted.contains(&st, &pt, &ot).unwrap_or(false)
                        && main.contains(&st, &pt, &ot).unwrap_or(false)
                    {
                        self.custom_rule_matches.push((rule.name.clone(), nf));
                    }
                }
            }
        }

        self.custom_rule_matches
            .sort_by(|a, b| a.0.cmp(&b.0).then_with(|| (&a.1.s, &a.1.p, &a.1.o).cmp(&(&b.1.s, &b.1.p, &b.1.o))));
    }

    pub fn render_custom_rules_tab(&mut self, ui: &mut egui::Ui) {
        let is_korean = self.is_korean();
        if self.custom_rules_enabled
            && self.custom_rules_matches_revision != self.manager.revision
        {
            self.refresh_custom_rule_matches();
        }
        self.ensure_dl_index();

        let mut trigger_apply = false;
        let mut toggle_master_changed = false;

        // Top Toolbar
        ui.horizontal_wrapped(|ui| {
            ui.label(
                egui::RichText::new(if is_korean {
                    "⚙ 커스텀 추론 규칙"
                } else {
                    "⚙ Custom Rules"
                })
                .size(11.0)
                .strong(),
            );
            ui.label(egui::RichText::new("ⓘ").size(11.0))
                .on_hover_text(RULES_SYNTAX_HELP);

            if ui
                .checkbox(
                    &mut self.custom_rules_enabled,
                    if is_korean {
                        "규칙 엔진에 포함"
                    } else {
                        "Enabled"
                    },
                )
                .on_hover_text(if is_korean {
                    "켜면 OWL 2 RL 추론기와 동일한 고정점(Fixpoint) 루프에서 커스텀 규칙이 함께 실행됩니다"
                } else {
                    "Evaluate custom rules alongside OWL 2 RL rules inside the parallel fixpoint reasoner"
                })
                .changed()
            {
                toggle_master_changed = true;
            }

            if ui
                .selectable_label(
                    self.custom_rules_show_editor,
                    if is_korean { "📝 규칙 편집기" } else { "📝 Editor" },
                )
                .clicked()
            {
                self.custom_rules_show_editor = !self.custom_rules_show_editor;
            }

            egui::ComboBox::from_id_salt("custom_rules_examples")
                .selected_text(if is_korean { "예제 규칙" } else { "Examples" })
                .show_ui(ui, |ui| {
                    for (ko, en, code) in RULE_EXAMPLES {
                        let label = if is_korean { *ko } else { *en };
                        if ui.selectable_label(false, label).clicked() {
                            self.custom_rules_buffer = (*code).to_string();
                            self.custom_rules_show_editor = true;
                        }
                    }
                });

            if ui
                .button(if is_korean { "📂 불러오기" } else { "📂 Load" })
                .clicked()
            {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("SWRL / Rules", &["swrl", "rules", "txt", "dl"])
                    .pick_file()
                {
                    match std::fs::read_to_string(&path) {
                        Ok(text) => {
                            self.custom_rules_buffer = text;
                            self.custom_rules_enabled = true;
                            trigger_apply = true;
                        }
                        Err(e) => {
                            self.custom_rules_error = Some(format!("Failed to read file: {}", e));
                        }
                    }
                }
            }

            if ui
                .button(if is_korean { "💾 저장" } else { "💾 Save" })
                .clicked()
            {
                if let Some(path) = rfd::FileDialog::new()
                    .set_file_name("custom_rules.swrl")
                    .add_filter("SWRL / Rules", &["swrl", "rules"])
                    .save_file()
                {
                    let _ = std::fs::write(&path, &self.custom_rules_buffer);
                }
            }

            if ui
                .button(
                    egui::RichText::new(if is_korean {
                        "▶ 규칙 적용 & 추론 (⌘/Ctrl+Enter)"
                    } else {
                        "▶ Apply & Reason (⌘/Ctrl+Enter)"
                    })
                    .color(egui::Color32::from_rgb(100, 210, 110))
                    .strong(),
                )
                .clicked()
            {
                self.custom_rules_enabled = true;
                trigger_apply = true;
            }
        });

        // Code Editor
        if self.custom_rules_show_editor {
            let editor = egui::ScrollArea::vertical()
                .id_salt("custom_rules_editor_scroll")
                .max_height(165.0)
                .show(ui, |ui| {
                    ui.add(
                        egui::TextEdit::multiline(&mut self.custom_rules_buffer)
                            .code_editor()
                            .desired_rows(7)
                            .desired_width(f32::INFINITY),
                    )
                })
                .inner;
            if editor.has_focus()
                && ui.input(|i| i.modifiers.command && i.key_pressed(egui::Key::Enter))
            {
                self.custom_rules_enabled = true;
                trigger_apply = true;
            }
        }

        if trigger_apply {
            self.apply_and_run_custom_rules(false);
        } else if toggle_master_changed {
            self.apply_and_run_custom_rules(true);
        }

        if let Some(err) = &self.custom_rules_error {
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new(format!("❌ {}", err))
                    .color(egui::Color32::from_rgb(235, 95, 85))
                    .monospace(),
            );
        }

        ui.separator();

        // Active Parsed Rules List with Per-Rule Checkboxes
        if !self.custom_rules_parsed.is_empty() {
            let mut per_rule_toggled = false;
            egui::CollapsingHeader::new(
                egui::RichText::new(if is_korean {
                    format!("등록된 규칙 목록 ({})", self.custom_rules_parsed.len())
                } else {
                    format!("Parsed Rules ({})", self.custom_rules_parsed.len())
                })
                .strong(),
            )
            .id_salt("parsed_custom_rules_header")
            .default_open(true)
            .show(ui, |ui| {
                for rule in &mut self.custom_rules_parsed {
                    ui.horizontal_wrapped(|ui| {
                        if ui.checkbox(&mut rule.enabled, "").changed() {
                            per_rule_toggled = true;
                        }
                        ui.colored_label(
                            egui::Color32::from_rgb(251, 191, 36),
                            egui::RichText::new(format!("[{}]", rule.name))
                                .monospace()
                                .strong(),
                        );
                        ui.label(egui::RichText::new(rule.formula_display()).monospace());
                    });
                }
            });

            if per_rule_toggled {
                let updated: Vec<CustomRule> = if self.custom_rules_enabled {
                    self.custom_rules_parsed.clone()
                } else {
                    Vec::new()
                };
                self.manager.set_custom_rules(updated);
                self.manager.run_reasoning(&self.settings.enabled_rules);
                self.refresh_custom_rule_matches();
                self.graph_needs_sync = true;
                self.dl_index_revision = u64::MAX;
            }

            ui.separator();
        }

        // Derived Triples Table
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(if is_korean {
                    format!(
                        "🧠 커스텀 규칙으로 도출된 추론 결과: {}개",
                        self.custom_rule_matches.len()
                    )
                } else {
                    format!(
                        "🧠 Inferred Facts from Custom Rules: {}",
                        self.custom_rule_matches.len()
                    )
                })
                .strong(),
            );
            if !self.custom_rules_enabled {
                ui.label(
                    egui::RichText::new(if is_korean {
                        "(현재 비활성화됨 — [▶ 규칙 적용 & 추론]을 눌러 실행하세요)"
                    } else {
                        "(Currently disabled — click [▶ Apply & Reason] to activate)"
                    })
                    .weak(),
                );
            }
        });

        if self.custom_rule_matches.is_empty() {
            return;
        }

        ui.add_space(4.0);

        let rows_snapshot: Vec<(String, Fact)> = self.custom_rule_matches.clone();
        let mut focus_uri: Option<String> = None;
        let mut select_uri: Option<String> = None;
        let mut explain_target: Option<Fact> = None;
        let row_h = ui.spacing().interact_size.y + 2.0;

        TableBuilder::new(ui)
            .id_salt("custom_rule_inferences_table")
            .striped(true)
            .resizable(true)
            .auto_shrink([false, false])
            .column(Column::initial(130.0).at_least(80.0).clip(true)) // Rule
            .column(Column::initial(185.0).at_least(100.0).clip(true)) // Subject
            .column(Column::initial(145.0).at_least(80.0).clip(true)) // Predicate
            .column(Column::remainder().at_least(120.0).clip(true)) // Object
            .column(Column::initial(90.0).at_least(75.0).clip(true)) // Proof / Explain
            .header(row_h, |mut h| {
                let cols = if is_korean {
                    ["규칙", "주어 (Subject)", "서술어 (Predicate)", "목적어 (Object)", "추론 증명"]
                } else {
                    ["Rule", "Subject", "Predicate", "Object", "Justification"]
                };
                for c in cols {
                    h.col(|ui| {
                        ui.strong(c);
                    });
                }
            })
            .body(|body| {
                body.rows(row_h, rows_snapshot.len(), |mut row| {
                    let (r_name, fact) = &rows_snapshot[row.index()];

                    // 1. Rule Name
                    row.col(|ui| {
                        ui.colored_label(
                            egui::Color32::from_rgb(251, 191, 36),
                            egui::RichText::new(format!("[{}]", r_name)).monospace(),
                        );
                    });

                    // 2. Subject
                    row.col(|ui| {
                        ui.horizontal(|ui| {
                            if fact.s.starts_with("i:")
                                && ui
                                    .small_button("🎯")
                                    .on_hover_text(if is_korean {
                                        "그래프 뷰에서 포커스"
                                    } else {
                                        "Focus in Graph View"
                                    })
                                    .clicked()
                            {
                                focus_uri = Some(fact.s.clone());
                            }
                            let label = self.display_term(&fact.s);
                            let full = fact.s.strip_prefix("i:").unwrap_or(&fact.s);
                            if fact.s.starts_with("i:") {
                                let r = ui.add(
                                    egui::Label::new(
                                        egui::RichText::new(label)
                                            .color(egui::Color32::from_rgb(110, 170, 240)),
                                    )
                                    .sense(egui::Sense::click())
                                    .truncate(),
                                );
                                if r.on_hover_text(full).clicked() {
                                    select_uri = Some(fact.s.clone());
                                }
                            } else {
                                ui.add(egui::Label::new(label).truncate());
                            }
                        });
                    });

                    // 3. Predicate
                    row.col(|ui| {
                        let p_lbl = self.renderer.render(&fact.p);
                        ui.add(egui::Label::new(egui::RichText::new(&p_lbl).monospace()).truncate())
                            .on_hover_text(fact.p.strip_prefix("i:").unwrap_or(&fact.p));
                    });

                    // 4. Object
                    row.col(|ui| {
                        let o_lbl = self.display_term(&fact.o);
                        let full = fact.o.strip_prefix("i:").unwrap_or(&fact.o);
                        if fact.o.starts_with("i:") {
                            let r = ui.add(
                                egui::Label::new(
                                    egui::RichText::new(o_lbl)
                                        .color(egui::Color32::from_rgb(110, 170, 240)),
                                )
                                .sense(egui::Sense::click())
                                .truncate(),
                            );
                            if r.on_hover_text(full).clicked() {
                                select_uri = Some(fact.o.clone());
                            }
                        } else {
                            ui.add(egui::Label::new(o_lbl).truncate()).on_hover_text(full);
                        }
                    });

                    // 5. Explain Button
                    row.col(|ui| {
                        if ui
                            .small_button(if is_korean {
                                "🔍 증명 보기"
                            } else {
                                "🔍 Explain"
                            })
                            .on_hover_text(if is_korean {
                                "OWL 2 RL + 커스텀 규칙 통합 증명 트리(Justification) 열기"
                            } else {
                                "Open hybrid OWL 2 RL + Custom Rule justification tree"
                            })
                            .clicked()
                        {
                            explain_target = Some(fact.clone());
                        }
                    });
                });
            });

        if let Some(uri) = focus_uri {
            self.focus_node_in_graph(&uri);
        } else if let Some(uri) = select_uri {
            self.selected_uri = Some(uri);
            self.graph_needs_sync = true;
        } else if let Some(f) = explain_target {
            self.request_explanation(&f.s, &f.p, &f.o);
        }
    }
}
