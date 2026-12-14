use eframe::egui;
use egui_extras::{Column, TableBuilder};

use crate::shacl::{self, ShaclReport, ShaclSeverity};
use crate::ui::app::DarkstarApp;
use crate::ui::DarkstarTab;

const SHACL_EXAMPLES: &[(&str, &str, &str)] = &[
    (
        "라벨 필수 검사 (Require rdfs:label)",
        "Require rdfs:label on NamedIndividuals",
        shacl::DEFAULT_SHAPES_TURTLE,
    ),
    (
        "카디널리티·데이터타입·정규식 (Cardinality, Datatype & Regex)",
        "Cardinality, Datatype & Regex Pattern",
        r#"@prefix ex:   <http://example.org/> .
@prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .
@prefix xsd:  <http://www.w3.org/2001/XMLSchema#> .
@prefix sh:   <http://www.w3.org/ns/shacl#> .

ex:PersonShape
    a sh:NodeShape ;
    sh:targetClass ex:Person ;
    sh:property [
        sh:path rdfs:label ;
        sh:minCount 1 ;
        sh:minLength 2 ;
    ] ;
    sh:property [
        sh:path ex:age ;
        sh:maxCount 1 ;
        sh:datatype xsd:integer ;
        sh:minInclusive 0 ;
        sh:maxInclusive 130 ;
    ] ;
    sh:property [
        sh:path ex:email ;
        sh:datatype xsd:string ;
        sh:pattern "^[^@\\s]+@[^@\\s]+\\.[^@\\s]+$" ;
        sh:message "올바른 이메일 형식이 아닙니다 (Invalid email format)" ;
    ] .
"#,
    ),
    (
        "닫힌 Shape & 허용 값 목록 (Closed Shape & sh:in)",
        "Closed Shape & Allowed Value Set (sh:in)",
        r#"@prefix ex:   <http://example.org/> .
@prefix rdf:  <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .
@prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .
@prefix sh:   <http://www.w3.org/ns/shacl#> .

ex:StrictStatusShape
    a sh:NodeShape ;
    sh:targetSubjectsOf ex:status ;
    sh:closed true ;
    sh:ignoredProperties ( rdf:type rdfs:label ) ;
    sh:property [
        sh:path ex:status ;
        sh:minCount 1 ;
        sh:maxCount 1 ;
        sh:in ( "draft" "active" "archived" ) ;
    ] .
"#,
    ),
    (
        "프로퍼티 경로 & 논리 연산 (Property Paths & sh:or)",
        "Property Paths & Logical Constraints (sh:or)",
        r#"@prefix ex:   <http://example.org/> .
@prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .
@prefix xsd:  <http://www.w3.org/2001/XMLSchema#> .
@prefix sh:   <http://www.w3.org/ns/shacl#> .

ex:StringLabel a sh:NodeShape ; sh:datatype xsd:string .
ex:LangLabel   a sh:NodeShape ; sh:languageIn ( "ko" "en" ) .

ex:MultilingualShape
    a sh:NodeShape ;
    sh:targetSubjectsOf rdfs:label ;
    sh:property [
        sh:path rdfs:label ;
        sh:uniqueLang true ;
        sh:or ( ex:StringLabel ex:LangLabel ) ;
    ] .
"#,
    ),
];

impl DarkstarApp {
    /// Selects `uri` and jumps straight to the Graph View tab with focus on that node.
    pub fn focus_node_in_graph(&mut self, uri: &str) {
        self.selected_uri = Some(uri.to_string());
        self.filters.focus_mode = true;
        self.graph_needs_sync = true;
        self.trigger_fit = true;
        self.simulation_alpha = 20.0;
        if let Some(path) = self.dock_state.find_tab(&DarkstarTab::Graph) {
            self.dock_state.set_active_tab(path);
        }
    }

    pub fn run_shacl_validation(&mut self) {
        self.ensure_dl_index();
        match shacl::parse_shapes_document(&self.shacl_shapes_buffer) {
            Ok(shapes_graph) => {
                let union;
                let data_graph = if self.shacl_include_inferred {
                    &self.manager.memory.main_graph
                } else if !self.manager.memory.has_imports() {
                    &self.manager.memory.asserted_graph
                } else {
                    union = self.manager.memory.asserted_plus_imported();
                    &union
                };
                let report = shacl::validate(
                    data_graph,
                    &shapes_graph,
                    self.shacl_include_ontology_shapes,
                );
                self.shacl_node_severities = report.node_severities();
                self.shacl_result = Some(Ok(report));
            }
            Err(err) => {
                self.shacl_result = Some(Err(err));
            }
        }
    }

    pub fn render_shacl_tab(&mut self, ui: &mut egui::Ui) {
        let is_korean = self.is_korean();
        let mut trigger_run = false;

        // Top toolbar
        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new("🛡 SHACL").size(11.0).strong());

            if ui
                .selectable_label(
                    self.shacl_show_editor,
                    if is_korean { "📝 Shapes 편집기" } else { "📝 Shapes Editor" },
                )
                .on_hover_text(if is_korean {
                    "SHACL Shapes Turtle 편집기 표시/숨기기"
                } else {
                    "Show/Hide SHACL Shapes Turtle editor"
                })
                .clicked()
            {
                self.shacl_show_editor = !self.shacl_show_editor;
            }

            egui::ComboBox::from_id_salt("shacl_examples_combo")
                .selected_text(if is_korean { "예제 Shapes" } else { "Examples" })
                .show_ui(ui, |ui| {
                    for (ko, en, ttl) in SHACL_EXAMPLES {
                        let label = if is_korean { *ko } else { *en };
                        if ui.selectable_label(false, label).clicked() {
                            self.shacl_shapes_buffer = (*ttl).to_string();
                            self.shacl_show_editor = true;
                        }
                    }
                });

            if ui
                .button(if is_korean {
                    "✨ 스키마에서 자동 생성"
                } else {
                    "✨ Generate from Schema"
                })
                .on_hover_text(if is_korean {
                    "현재 온톨로지의 클래스·도메인·범위·함수형 속성을 분석해 SHACL Shapes 템플릿을 생성합니다"
                } else {
                    "Auto-generate SHACL NodeShapes from classes, domains, ranges, and functional properties in the active ontology"
                })
                .clicked()
            {
                self.shacl_shapes_buffer =
                    shacl::generate_shapes_from_ontology(&self.manager.memory.main_graph);
                self.shacl_show_editor = true;
            }

            if ui
                .button(if is_korean { "📂 불러오기" } else { "📂 Load" })
                .on_hover_text(if is_korean {
                    "외부 SHACL Shapes 파일(.ttl, .rdf, .owl, .nt) 불러오기"
                } else {
                    "Load external SHACL Shapes file (.ttl, .rdf, .owl, .nt)"
                })
                .clicked()
            {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("SHACL / RDF", &["ttl", "shacl", "rdf", "owl", "nt"])
                    .pick_file()
                {
                    match std::fs::read_to_string(&path) {
                        Ok(content) => {
                            self.shacl_shapes_buffer = content;
                            self.shacl_show_editor = true;
                            trigger_run = true;
                        }
                        Err(e) => {
                            self.shacl_result = Some(Err(format!("Failed to read file: {}", e)));
                        }
                    }
                }
            }

            if ui
                .button(if is_korean { "💾 저장" } else { "💾 Save" })
                .on_hover_text(if is_korean {
                    "현재 Shapes 문서를 .ttl 파일로 저장"
                } else {
                    "Save current Shapes Turtle document to disk"
                })
                .clicked()
            {
                if let Some(path) = rfd::FileDialog::new()
                    .set_file_name("shapes.shacl.ttl")
                    .add_filter("Turtle", &["ttl"])
                    .save_file()
                {
                    if let Err(e) = std::fs::write(&path, &self.shacl_shapes_buffer) {
                        self.status_message = Some((
                            format!("Shapes save error: {}", e),
                            std::time::Instant::now(),
                        ));
                    } else {
                        let msg = if is_korean {
                            format!("SHACL Shapes 저장 완료: {}", path.display())
                        } else {
                            format!("Saved SHACL Shapes to {}", path.display())
                        };
                        self.status_message = Some((msg, std::time::Instant::now()));
                    }
                }
            }

            ui.separator();

            ui.checkbox(
                &mut self.shacl_include_inferred,
                if is_korean { "추론 포함" } else { "Inferred" },
            )
            .on_hover_text(if is_korean {
                "OWL 2 RL 추론 엔진이 도출한 트리플까지 포함하여 검증합니다"
            } else {
                "Validate over asserted + OWL 2 RL inferred triples"
            });

            ui.checkbox(
                &mut self.shacl_include_ontology_shapes,
                if is_korean {
                    "온톨로지 내장 Shapes"
                } else {
                    "Ontology Shapes"
                },
            )
            .on_hover_text(if is_korean {
                "현재 열려 있는 온톨로지 그래프 내부에 정의된 sh:NodeShape / sh:PropertyShape 도 함께 실행합니다"
            } else {
                "Also evaluate sh:NodeShape / sh:PropertyShape embedded inside the loaded ontology"
            });

            if ui
                .button(
                    egui::RichText::new(if is_korean {
                        "▶ 검증 실행 (⌘/Ctrl+Enter)"
                    } else {
                        "▶ Validate (⌘/Ctrl+Enter)"
                    })
                    .color(egui::Color32::from_rgb(100, 210, 110))
                    .strong(),
                )
                .clicked()
            {
                trigger_run = true;
            }
        });

        // Collapsible Shapes Turtle Editor
        if self.shacl_show_editor {
            let editor = egui::ScrollArea::vertical()
                .id_salt("shacl_shapes_editor_scroll")
                .max_height(175.0)
                .show(ui, |ui| {
                    ui.add(
                        egui::TextEdit::multiline(&mut self.shacl_shapes_buffer)
                            .code_editor()
                            .desired_rows(8)
                            .desired_width(f32::INFINITY),
                    )
                })
                .inner;
            if editor.has_focus()
                && ui.input(|i| i.modifiers.command && i.key_pressed(egui::Key::Enter))
            {
                trigger_run = true;
            }
        }

        if trigger_run {
            self.run_shacl_validation();
        }

        ui.separator();

        // Validation Report Area
        let Some(res) = self.shacl_result.take() else {
            ui.label(
                egui::RichText::new(if is_korean {
                    "SHACL Shapes를 작성하거나 [✨ 스키마에서 자동 생성]을 누른 뒤 [▶ 검증 실행]을 클릭하세요."
                } else {
                    "Write SHACL Shapes or click [✨ Generate from Schema], then press [▶ Validate]."
                })
                .weak(),
            );
            return;
        };

        match &res {
            Err(err) => {
                ui.label(
                    egui::RichText::new(err)
                        .color(egui::Color32::from_rgb(235, 95, 85))
                        .monospace(),
                );
            }
            Ok(report) => {
                self.render_shacl_report(ui, report, is_korean);
            }
        }

        self.shacl_result = Some(res);
    }

    fn render_shacl_report(&mut self, ui: &mut egui::Ui, report: &ShaclReport, is_korean: bool) {
        // Summary Banner & Filter Bar
        let mut clear_highlights = false;
        ui.horizontal_wrapped(|ui| {
            if report.conforms {
                ui.label(
                    egui::RichText::new(if is_korean {
                        "✅ 적합 (Conforms)"
                    } else {
                        "✅ Conforms"
                    })
                    .color(egui::Color32::from_rgb(52, 211, 153))
                    .strong(),
                );
            } else {
                ui.label(
                    egui::RichText::new(if is_korean {
                        "❌ 부적합 (Non-conformant)"
                    } else {
                        "❌ Non-conformant"
                    })
                    .color(egui::Color32::from_rgb(248, 113, 113))
                    .strong(),
                );
            }

            ui.label(
                egui::RichText::new(format!(
                    "· {} {} · {} {} · {:.1?}",
                    report.shapes_count,
                    if is_korean { "활성 Shape" } else { "active shapes" },
                    report.focus_nodes_checked,
                    if is_korean { "검증 노드" } else { "focus nodes" },
                    report.elapsed
                ))
                .size(11.0)
                .weak(),
            );

            ui.separator();

            // Severity toggles
            ui.checkbox(
                &mut self.shacl_filter_severities[0],
                egui::RichText::new(format!(
                    "🔴 {}: {}",
                    if is_korean { "위반" } else { "Violations" },
                    report.violation_count
                ))
                .color(egui::Color32::from_rgb(248, 113, 113)),
            );
            ui.checkbox(
                &mut self.shacl_filter_severities[1],
                egui::RichText::new(format!(
                    "🟡 {}: {}",
                    if is_korean { "경고" } else { "Warnings" },
                    report.warning_count
                ))
                .color(egui::Color32::from_rgb(251, 191, 36)),
            );
            ui.checkbox(
                &mut self.shacl_filter_severities[2],
                egui::RichText::new(format!(
                    "🔵 {}: {}",
                    if is_korean { "정보" } else { "Infos" },
                    report.info_count
                ))
                .color(egui::Color32::from_rgb(96, 165, 250)),
            );

            ui.separator();

            ui.add(
                egui::TextEdit::singleline(&mut self.shacl_filter_text)
                    .desired_width(130.0)
                    .hint_text(if is_korean {
                        "결과 필터..."
                    } else {
                        "Filter results..."
                    }),
            );

            if ui
                .small_button(if is_korean { "📋 TSV 복사" } else { "📋 Copy TSV" })
                .clicked()
            {
                ui.ctx().copy_text(report.to_tsv());
            }

            if ui
                .small_button(if is_korean {
                    "📄 리포트(.ttl) 저장"
                } else {
                    "📄 Export Report (.ttl)"
                })
                .on_hover_text(if is_korean {
                    "W3C 표준 sh:ValidationReport Turtle 파일로 내보내기"
                } else {
                    "Export standard W3C sh:ValidationReport as Turtle"
                })
                .clicked()
            {
                if let Some(path) = rfd::FileDialog::new()
                    .set_file_name("validation_report.ttl")
                    .add_filter("Turtle", &["ttl"])
                    .save_file()
                {
                    let ttl = report.to_validation_report_turtle();
                    if let Err(e) = std::fs::write(&path, ttl) {
                        self.status_message =
                            Some((format!("Export failed: {}", e), std::time::Instant::now()));
                    } else {
                        let msg = if is_korean {
                            format!("검증 리포트 저장 완료: {}", path.display())
                        } else {
                            format!("Exported validation report to {}", path.display())
                        };
                        self.status_message = Some((msg, std::time::Instant::now()));
                    }
                }
            }

            if !self.shacl_node_severities.is_empty()
                && ui
                    .small_button(if is_korean {
                        "🧹 하이라이트 해제"
                    } else {
                        "🧹 Clear Highlights"
                    })
                    .on_hover_text(if is_korean {
                        "그래프 뷰의 SHACL 위반 노드 테두리 표시를 지웁니다"
                    } else {
                        "Clear SHACL violation rings in the Graph View"
                    })
                    .clicked()
            {
                clear_highlights = true;
            }
        });

        if clear_highlights {
            self.shacl_node_severities.clear();
        }

        if report.results.is_empty() {
            ui.add_space(12.0);
            ui.label(
                egui::RichText::new(if is_korean {
                    "🎉 모든 검증 대상 노드가 SHACL 제약조건을 만족합니다!"
                } else {
                    "🎉 All target focus nodes conform to the SHACL shapes!"
                })
                .color(egui::Color32::from_rgb(52, 211, 153)),
            );
            return;
        }

        // Filter indices
        let needle = self.shacl_filter_text.trim().to_lowercase();
        let filtered_indices: Vec<usize> = report
            .results
            .iter()
            .enumerate()
            .filter(|(_, r)| {
                let sev_ok = match r.severity {
                    ShaclSeverity::Violation => self.shacl_filter_severities[0],
                    ShaclSeverity::Warning => self.shacl_filter_severities[1],
                    ShaclSeverity::Info => self.shacl_filter_severities[2],
                };
                if !sev_ok {
                    return false;
                }
                if needle.is_empty() {
                    return true;
                }
                self.display_term(&r.focus_node).to_lowercase().contains(&needle)
                    || r.focus_node.to_lowercase().contains(&needle)
                    || r.result_path
                        .as_deref()
                        .is_some_and(|p| p.to_lowercase().contains(&needle))
                    || r.constraint_component.to_lowercase().contains(&needle)
                    || r.message.to_lowercase().contains(&needle)
                    || r.value
                        .as_deref()
                        .is_some_and(|v| v.to_lowercase().contains(&needle))
            })
            .map(|(idx, _)| idx)
            .collect();

        ui.add_space(4.0);

        let mut focus_in_graph_target: Option<String> = None;
        let mut select_only_target: Option<String> = None;
        let row_h = ui.spacing().interact_size.y + 2.0;

        TableBuilder::new(ui)
            .id_salt("shacl_results_table")
            .striped(true)
            .resizable(true)
            .auto_shrink([false, false])
            .column(Column::initial(86.0).at_least(65.0).clip(true)) // Severity
            .column(Column::initial(180.0).at_least(100.0).clip(true)) // Focus Node + Jump
            .column(Column::initial(125.0).at_least(60.0).clip(true)) // Path
            .column(Column::initial(135.0).at_least(60.0).clip(true)) // Value
            .column(Column::initial(110.0).at_least(70.0).clip(true)) // Constraint
            .column(Column::initial(130.0).at_least(70.0).clip(true)) // Shape
            .column(Column::remainder().at_least(140.0).clip(true)) // Message
            .header(row_h, |mut header| {
                let cols = if is_korean {
                    ["심각도", "대상 노드 (Focus)", "경로 (Path)", "값 (Value)", "제약조건", "Shape", "메시지"]
                } else {
                    ["Severity", "Focus Node", "Path", "Value", "Constraint", "Shape", "Message"]
                };
                for c in cols {
                    header.col(|ui| {
                        ui.strong(c);
                    });
                }
            })
            .body(|body| {
                body.rows(row_h, filtered_indices.len(), |mut row| {
                    let r = &report.results[filtered_indices[row.index()]];

                    // 1. Severity
                    row.col(|ui| {
                        let (icon, col) = match r.severity {
                            ShaclSeverity::Violation => ("🔴", egui::Color32::from_rgb(248, 113, 113)),
                            ShaclSeverity::Warning => ("🟡", egui::Color32::from_rgb(251, 191, 36)),
                            ShaclSeverity::Info => ("🔵", egui::Color32::from_rgb(96, 165, 250)),
                        };
                        ui.colored_label(
                            col,
                            egui::RichText::new(format!("{} {}", icon, r.severity.short_badge()))
                                .size(10.5)
                                .strong(),
                        );
                    });

                    // 2. Focus Node + Graph Focus Button
                    row.col(|ui| {
                        ui.horizontal(|ui| {
                            if ui
                                .small_button("🎯")
                                .on_hover_text(if is_korean {
                                    "그래프 뷰로 이동해 이 노드를 포커스합니다"
                                } else {
                                    "Focus and highlight this node in the Graph View"
                                })
                                .clicked()
                            {
                                focus_in_graph_target = Some(r.focus_node.clone());
                            }
                            let label = self.display_term(&r.focus_node);
                            let full = r.focus_node.strip_prefix("i:").unwrap_or(&r.focus_node);
                            let resp = ui.add(
                                egui::Label::new(
                                    egui::RichText::new(label)
                                        .color(egui::Color32::from_rgb(110, 170, 240)),
                                )
                                .sense(egui::Sense::click())
                                .truncate(),
                            );
                            if resp.on_hover_text(full).clicked() {
                                select_only_target = Some(r.focus_node.clone());
                            }
                        });
                    });

                    // 3. Path
                    row.col(|ui| {
                        let p = r.result_path.as_deref().unwrap_or("—");
                        ui.add(egui::Label::new(egui::RichText::new(p).monospace()).truncate())
                            .on_hover_text(p);
                    });

                    // 4. Value
                    row.col(|ui| {
                        if let Some(val) = &r.value {
                            let label = self.display_term(val);
                            let full = val.strip_prefix("i:").unwrap_or(val);
                            if val.starts_with("i:") {
                                let resp = ui.add(
                                    egui::Label::new(
                                        egui::RichText::new(label)
                                            .color(egui::Color32::from_rgb(110, 170, 240)),
                                    )
                                    .sense(egui::Sense::click())
                                    .truncate(),
                                );
                                if resp.on_hover_text(full).clicked() {
                                    select_only_target = Some(val.clone());
                                }
                            } else {
                                ui.add(egui::Label::new(label).truncate()).on_hover_text(full);
                            }
                        } else {
                            ui.weak("—");
                        }
                    });

                    // 5. Constraint Component
                    row.col(|ui| {
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(&r.constraint_component).monospace(),
                            )
                            .truncate(),
                        )
                        .on_hover_text(&r.constraint_component);
                    });

                    // 6. Source Shape
                    row.col(|ui| {
                        let s_label = r.source_shape_raw.short_label();
                        let full = r
                            .source_shape
                            .strip_prefix("i:")
                            .unwrap_or(&r.source_shape);
                        if r.source_shape.starts_with("i:") {
                            let resp = ui.add(
                                egui::Label::new(
                                    egui::RichText::new(s_label)
                                        .color(egui::Color32::from_rgb(168, 162, 255)),
                                )
                                .sense(egui::Sense::click())
                                .truncate(),
                            );
                            if resp.on_hover_text(full).clicked() {
                                select_only_target = Some(r.source_shape.clone());
                            }
                        } else {
                            ui.add(egui::Label::new(s_label).truncate()).on_hover_text(full);
                        }
                    });

                    // 7. Message
                    row.col(|ui| {
                        ui.add(egui::Label::new(&r.message).truncate())
                            .on_hover_text(&r.message);
                    });
                });
            });

        if let Some(uri) = focus_in_graph_target {
            self.focus_node_in_graph(&uri);
        } else if let Some(uri) = select_only_target {
            self.selected_uri = Some(uri);
            self.graph_needs_sync = true;
        }
    }
}
