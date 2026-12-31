use std::time::Duration;
use eframe::egui;
use egui_extras::{Column, TableBuilder};
use sophia::api::prelude::*;

use crate::query::dlquery;
use crate::query::sparql::{self, SparqlOutput, SparqlResult, SparqlUpdatePlan};
use crate::rules::engine::InferenceEngine;
use crate::core::render::EntityRendering;
use crate::ui::app::DarkstarApp;

const SPARQL_MAX_ROWS: usize = 10_000;
const SPARQL_TIMEOUT: Duration = Duration::from_secs(30);

pub const SPARQL_DEFAULT: &str = "# rdf:, rdfs:, owl:, xsd:, sh: 접두어는 선언 없이 쓸 수 있습니다.\nSELECT ?class (COUNT(?x) AS ?n)\nWHERE { ?x a ?class }\nGROUP BY ?class\nORDER BY DESC(?n)\nLIMIT 50";

const SPARQL_EXAMPLES: &[(&str, &str)] = &[
    ("클래스별 개체 수 (SELECT instances per class)", SPARQL_DEFAULT),
    (
        "라벨로 찾기 (SELECT find by label)",
        "SELECT ?x ?label\nWHERE {\n  ?x rdfs:label ?label .\n  FILTER(CONTAINS(STR(?label), \"강명하\"))\n}\nLIMIT 100",
    ),
    (
        "클래스 계층 서브그래프 (CONSTRUCT class hierarchy)",
        "CONSTRUCT {\n  ?sub rdfs:subClassOf ?super ;\n       rdfs:label ?subLabel .\n  ?super rdfs:label ?supLabel .\n}\nWHERE {\n  ?sub rdfs:subClassOf ?super .\n  FILTER(?sub != ?super && !ISBLANK(?sub) && !ISBLANK(?super))\n  OPTIONAL { ?sub rdfs:label ?subLabel }\n  OPTIONAL { ?super rdfs:label ?supLabel }\n}\nLIMIT 120",
    ),
    (
        "개체 주변 관계 서브그래프 (CONSTRUCT neighborhood)",
        "CONSTRUCT {\n  ?s ?p ?o .\n}\nWHERE {\n  ?s ?p ?o .\n  FILTER(?p != rdf:type && !ISBLANK(?s))\n}\nLIMIT 100",
    ),
    (
        "데이터 추가 (INSERT DATA example)",
        "PREFIX ex: <http://example.org/>\nINSERT DATA {\n  ex:SamplePerson a owl:NamedIndividual , ex:Person ;\n      rdfs:label \"홍길동\"@ko ,\n                 \"Hong Gildong\"@en .\n}",
    ),
    (
        "일괄 리팩터링 (DELETE / INSERT WHERE refactoring)",
        "PREFIX ex: <http://example.org/>\nDELETE {\n  ?x a ex:OldClass .\n}\nINSERT {\n  ?x a ex:NewClass .\n}\nWHERE {\n  ?x a ex:OldClass .\n}",
    ),
    (
        "라벨 없는 개체 찾기 (SELECT entities without label)",
        "SELECT DISTINCT ?x\nWHERE {\n  ?x a ?c .\n  FILTER NOT EXISTS { ?x rdfs:label ?l }\n}\nLIMIT 200",
    ),
];

const DL_HELP: &str = "문법 (Manchester syntax):\n\
  A and B · A that B · A or B · not A · ( … ) · { a, b }\n\
  p some C · p only C · p value a · p value \"텍스트\"@ko · p value 1919\n\
  p min 2 C · p max 1 · p exactly 1 C · inverse p some C · p Self\n\
  p some xsd:integer[>= 1900, < 1946]\n\
이름: E5_Event · crm:E5_Event · <전체 IRI> · '라벨' (공백이 있으면 작은따옴표)\n\
예: E7_Activity and P14_carried_out_by value '손병희'";

impl DarkstarApp {
    /// (Re)builds the DL-query name index when the ontology changed.
    pub fn ensure_dl_index(&mut self) {
        if self.dl_index.is_some() && self.dl_index_revision == self.manager.revision {
            return;
        }
        self.dl_index = Some(dlquery::DlIndex::build(&self.manager.memory.main_graph));
        self.dl_index_revision = self.manager.revision;
    }

    /// Text for a result cell. The automatic view shows rdfs:label when known, else the short form.
    pub(crate) fn display_term(&self, term: &str) -> String {
        if self.renderer.mode() == EntityRendering::Automatic {
            if let Some(l) = self.dl_index.as_ref().and_then(|i| i.label_of(term)) {
                return l.clone();
            }
        }
        self.renderer.render(term)
    }

    /// A clickable result cell: clicking an IRI selects it in the editor / graph.
    fn term_cell(&mut self, ui: &mut egui::Ui, term: &str) {
        let text = self.display_term(term);
        let full = term.strip_prefix("i:").unwrap_or(term);
        if term.starts_with("i:") {
            let r = ui.add(
                egui::Label::new(
                    egui::RichText::new(text).color(egui::Color32::from_rgb(110, 170, 240)),
                )
                .sense(egui::Sense::click())
                .truncate(),
            );
            if r.on_hover_text(full).clicked() {
                self.selected_uri = Some(term.to_string());
                self.graph_needs_sync = true;
            }
        } else {
            ui.add(egui::Label::new(text).truncate()).on_hover_text(full);
        }
    }

    fn commit_update_plan(&mut self, plan: &mut SparqlUpdatePlan, is_korean: bool) {
        if plan.applied {
            return;
        }
        let removes: Vec<(String, String, String)> = plan
            .removes
            .iter()
            .cloned()
            .map(|[s, p, o]| (s, p, o))
            .collect();
        let adds: Vec<(String, String, String)> = plan
            .adds
            .iter()
            .cloned()
            .map(|[s, p, o]| (s, p, o))
            .collect();

        let del_n = removes.len();
        let add_n = adds.len();
        self.manager.apply_changes(removes, adds);
        plan.applied = true;

        // Refresh DL label index on next query/display
        self.dl_index_revision = u64::MAX;

        let msg = if is_korean {
            format!(
                "SPARQL Update 적용 완료: +{} 추가, -{} 삭제 (⌘/Ctrl+Z로 실행 취소 가능)",
                add_n, del_n
            )
        } else {
            format!(
                "Applied SPARQL Update: +{} inserted, -{} deleted (Undoable via ⌘/Ctrl+Z)",
                add_n, del_n
            )
        };
        self.status_message = Some((msg, std::time::Instant::now()));
    }

    pub fn render_sparql_tab(&mut self, ui: &mut egui::Ui) {
        let is_korean = self.is_korean();
        let is_update = sparql::is_update_statement(&self.sparql_query);
        let mut run = false;
        let mut dry_run = false;

        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new("SPARQL").size(11.0).strong());
            if is_update {
                ui.colored_label(
                    egui::Color32::from_rgb(251, 191, 36),
                    egui::RichText::new("⚡ UPDATE").size(10.5).strong(),
                )
                .on_hover_text(if is_korean {
                    "SPARQL 1.1 Update 문입니다. 모든 변경은 히스토리에 기록되어 Undo/Redo 가능합니다."
                } else {
                    "SPARQL 1.1 Update statement. Changes are atomic and Undo/Redo-able."
                });
            }

            egui::ComboBox::from_id_salt("sparql_examples")
                .selected_text(if is_korean { "예제 쿼리 / Update" } else { "Examples" })
                .show_ui(ui, |ui| {
                    for (name, q) in SPARQL_EXAMPLES {
                        if ui.selectable_label(false, *name).clicked() {
                            self.sparql_query = q.to_string();
                        }
                    }
                });

            ui.checkbox(
                &mut self.sparql_include_inferred,
                if is_korean {
                    "추론 결과 포함"
                } else {
                    "Include inferences"
                },
            )
            .on_hover_text(if is_korean {
                "끄면 직접 입력한 트리플(+imports)만 조회/WHERE 매칭에 사용합니다"
            } else {
                "Off: only asserted (+imported) triples are matched"
            });

            if is_update
                && ui
                    .button(if is_korean {
                        "🔍 미리보기 (Dry Run)"
                    } else {
                        "🔍 Dry Run"
                    })
                    .on_hover_text(if is_korean {
                        "온톨로지를 실제로 수정하지 않고 추가/삭제될 트리플 목록을 미리 계산합니다"
                    } else {
                        "Preview triples to be inserted/deleted without modifying the ontology"
                    })
                    .clicked()
            {
                dry_run = true;
            }

            let run_label = if is_update {
                if is_korean {
                    "⚡ Update 실행 (⌘/Ctrl+Enter)"
                } else {
                    "⚡ Execute Update (⌘/Ctrl+Enter)"
                }
            } else if is_korean {
                "▶ 실행 (⌘/Ctrl+Enter)"
            } else {
                "▶ Run (⌘/Ctrl+Enter)"
            };
            let run_col = if is_update {
                egui::Color32::from_rgb(251, 191, 36)
            } else {
                egui::Color32::from_rgb(100, 200, 100)
            };
            if ui
                .button(egui::RichText::new(run_label).color(run_col).strong())
                .clicked()
            {
                run = true;
            }
        });

        let editor = egui::ScrollArea::vertical()
            .id_salt("sparql_editor")
            .max_height(170.0)
            .show(ui, |ui| {
                ui.add(
                    egui::TextEdit::multiline(&mut self.sparql_query)
                        .code_editor()
                        .desired_rows(8)
                        .desired_width(f32::INFINITY),
                )
            })
            .inner;
        if editor.has_focus()
            && ui.input(|i| i.modifiers.command && i.key_pressed(egui::Key::Enter))
        {
            run = true;
        }

        if run || dry_run {
            if is_update {
                let extra_graph = if self.sparql_include_inferred {
                    Some(&self.manager.memory.main_graph)
                } else if self.manager.memory.has_imports() {
                    Some(&self.manager.memory.imported_graph)
                } else {
                    None
                };

                match sparql::plan_update(
                    &self.manager.memory.asserted_graph,
                    extra_graph,
                    &self.sparql_query,
                    SPARQL_TIMEOUT,
                ) {
                    Ok((mut plan, elapsed)) => {
                        if run && (!plan.removes.is_empty() || !plan.adds.is_empty()) {
                            self.commit_update_plan(&mut plan, is_korean);
                        } else if run {
                            plan.applied = true;
                        }
                        self.ensure_dl_index();
                        self.sparql_result = Some(Ok(SparqlOutput {
                            result: SparqlResult::Update(plan),
                            truncated: false,
                            elapsed,
                        }));
                    }
                    Err(e) => {
                        self.sparql_result = Some(Err(e));
                    }
                }
            } else {
                self.ensure_dl_index();
                let union;
                let graph = if self.sparql_include_inferred {
                    &self.manager.memory.main_graph
                } else if !self.manager.memory.has_imports() {
                    &self.manager.memory.asserted_graph
                } else {
                    union = self.manager.memory.asserted_plus_imported();
                    &union
                };
                let res = sparql::run_query(graph, &self.sparql_query, SPARQL_MAX_ROWS, SPARQL_TIMEOUT);
                if let Ok(out) = &res {
                    if let SparqlResult::Graph(triples) = &out.result {
                        let dl_idx = self.dl_index.as_ref().filter(|_| self.renderer.mode() == EntityRendering::Automatic);
                        self.construct_subgraph.build_from_triples(triples, |term| {
                            dl_idx
                                .and_then(|i| i.label_of(term).cloned())
                                .unwrap_or_else(|| self.renderer.render(term))
                        });
                    }
                }
                self.sparql_result = Some(res);
            }
        }
        ui.separator();

        let Some(mut result) = self.sparql_result.take() else {
            ui.label(
                egui::RichText::new(if is_korean {
                    "SPARQL 쿼리(SELECT / ASK / CONSTRUCT / DESCRIBE) 또는 Update(INSERT / DELETE)를 입력하고 실행하세요."
                } else {
                    "Write a SPARQL Query (SELECT / ASK / CONSTRUCT / DESCRIBE) or Update (INSERT / DELETE) and run it."
                })
                .weak(),
            );
            return;
        };

        let mut apply_preview_clicked = false;
        let mut undo_last_update = false;
        let mut merge_construct_triples: Option<Vec<[String; 3]>> = None;

        match &mut result {
            Err(e) => {
                ui.label(
                    egui::RichText::new(&*e)
                        .color(egui::Color32::from_rgb(230, 100, 90))
                        .monospace(),
                );
            }
            Ok(out) => {
                let count = match &out.result {
                    SparqlResult::Select { rows, .. } => rows.len(),
                    SparqlResult::Graph(t) => t.len(),
                    SparqlResult::Ask(_) => 1,
                    SparqlResult::Update(p) => p.removes.len() + p.adds.len(),
                };

                // Action & Export Bar
                ui.horizontal_wrapped(|ui| {
                    let unit = match &out.result {
                        SparqlResult::Graph(_) => {
                            if is_korean { "트리플" } else { "triples" }
                        }
                        SparqlResult::Update(_) => {
                            if is_korean { "변경 트리플" } else { "changed triples" }
                        }
                        _ => {
                            if is_korean { "행" } else { "rows" }
                        }
                    };
                    ui.label(
                        egui::RichText::new(format!("{} {} · {:.0?}", count, unit, out.elapsed))
                            .size(11.0)
                            .weak(),
                    );

                    if out.truncated {
                        ui.label(
                            egui::RichText::new(format!(
                                "⚠ {}개까지만 표시 (LIMIT으로 줄이세요)",
                                SPARQL_MAX_ROWS
                            ))
                            .size(11.0)
                            .color(egui::Color32::from_rgb(230, 160, 40)),
                        );
                    }

                    // View mode switcher & Merge button for CONSTRUCT / DESCRIBE
                    if let SparqlResult::Graph(triples) = &out.result {
                        ui.separator();
                        if ui
                            .selectable_label(
                                !self.construct_subgraph.show_table,
                                if is_korean {
                                    "🕸 서브그래프 뷰"
                                } else {
                                    "🕸 Subgraph"
                                },
                            )
                            .clicked()
                        {
                            self.construct_subgraph.show_table = false;
                        }
                        if ui
                            .selectable_label(
                                self.construct_subgraph.show_table,
                                if is_korean { "📋 테이블 뷰" } else { "📋 Table" },
                            )
                            .clicked()
                        {
                            self.construct_subgraph.show_table = true;
                        }

                        if !triples.is_empty()
                            && ui
                                .small_button(if is_korean {
                                    "➕ 온톨로지에 병합"
                                } else {
                                    "➕ Merge into Ontology"
                                })
                                .on_hover_text(if is_korean {
                                    "생성된 CONSTRUCT 트리플들을 현재 온톨로지에 추가합니다 (Undo 가능)"
                                } else {
                                    "Assert all constructed triples into the active ontology (Undoable)"
                                })
                                .clicked()
                        {
                            merge_construct_triples = Some(triples.clone());
                        }
                    }

                    ui.separator();

                    if ui
                        .small_button(if is_korean { "📋 TSV 복사" } else { "📋 Copy TSV" })
                        .clicked()
                    {
                        ui.ctx().copy_text(sparql::sparql_tsv(&out.result));
                    }

                    if ui
                        .small_button(if is_korean { "💾 CSV 저장" } else { "💾 Export CSV" })
                        .clicked()
                    {
                        if let Some(path) = rfd::FileDialog::new()
                            .set_file_name("sparql_results.csv")
                            .add_filter("CSV", &["csv"])
                            .save_file()
                        {
                            let _ = std::fs::write(&path, sparql::sparql_csv(&out.result));
                        }
                    }

                    if ui
                        .small_button(if is_korean { "💾 JSON 저장" } else { "💾 Export JSON" })
                        .clicked()
                    {
                        if let Some(path) = rfd::FileDialog::new()
                            .set_file_name("sparql_results.srj.json")
                            .add_filter("SPARQL JSON", &["json", "srj"])
                            .save_file()
                        {
                            let _ = std::fs::write(&path, sparql::sparql_json(&out.result));
                        }
                    }

                    if let SparqlResult::Graph(triples) = &out.result {
                        if ui
                            .small_button(if is_korean {
                                "💾 Turtle(.ttl) 저장"
                            } else {
                                "💾 Export Turtle (.ttl)"
                            })
                            .clicked()
                        {
                            if let Some(path) = rfd::FileDialog::new()
                                .set_file_name("constructed_subgraph.ttl")
                                .add_filter("Turtle", &["ttl"])
                                .save_file()
                            {
                                let _ = std::fs::write(
                                    &path,
                                    sparql::construct_triples_to_turtle(triples),
                                );
                            }
                        }
                    }
                });

                // Result Body
                match &out.result {
                    SparqlResult::Ask(b) => {
                        ui.heading(if *b { "true" } else { "false" });
                    }
                    SparqlResult::Select { vars, rows } => {
                        let headers: Vec<String> = vars.iter().map(|v| format!("?{}", v)).collect();
                        self.result_table(ui, "sparql_table", &headers, rows.len(), |app, ui, r, c| {
                            if let Some(t) = &rows[r][c] {
                                app.term_cell(ui, t);
                            }
                        });
                    }
                    SparqlResult::Graph(triples) => {
                        if triples.is_empty() {
                            ui.label(
                                egui::RichText::new(if is_korean {
                                    "결과 트리플이 없습니다 (0 triples)."
                                } else {
                                    "No triples constructed (0 triples)."
                                })
                                .weak(),
                            );
                        } else if self.construct_subgraph.show_table {
                            let headers = vec![
                                "subject".to_string(),
                                "predicate".to_string(),
                                "object".to_string(),
                            ];
                            self.result_table(
                                ui,
                                "sparql_graph_table",
                                &headers,
                                triples.len(),
                                |app, ui, r, c| app.term_cell(ui, &triples[r][c]),
                            );
                        } else {
                            self.render_construct_subgraph(ui, is_korean);
                        }
                    }
                    SparqlResult::Update(plan) => {
                        ui.horizontal_wrapped(|ui| {
                            if plan.applied {
                                ui.colored_label(
                                    egui::Color32::from_rgb(52, 211, 153),
                                    egui::RichText::new(if is_korean {
                                        format!(
                                            "✅ 적용됨: +{} 추가 · -{} 삭제",
                                            plan.adds.len(),
                                            plan.removes.len()
                                        )
                                    } else {
                                        format!(
                                            "✅ Applied: +{} inserted · -{} deleted",
                                            plan.adds.len(),
                                            plan.removes.len()
                                        )
                                    })
                                    .strong(),
                                );
                                if (!plan.adds.is_empty() || !plan.removes.is_empty())
                                    && !self.manager.history.is_undo_empty()
                                    && ui
                                        .small_button(if is_korean {
                                            "↩ 실행 취소 (Undo)"
                                        } else {
                                            "↩ Undo"
                                        })
                                        .clicked()
                                {
                                    undo_last_update = true;
                                }
                            } else {
                                ui.colored_label(
                                    egui::Color32::from_rgb(251, 191, 36),
                                    egui::RichText::new(if is_korean {
                                        format!(
                                            "🔍 미리보기 (미적용): +{} 추가 예정 · -{} 삭제 예정",
                                            plan.adds.len(),
                                            plan.removes.len()
                                        )
                                    } else {
                                        format!(
                                            "🔍 Dry Run Preview: +{} to insert · -{} to delete",
                                            plan.adds.len(),
                                            plan.removes.len()
                                        )
                                    })
                                    .strong(),
                                );
                                if (!plan.adds.is_empty() || !plan.removes.is_empty())
                                    && ui
                                        .button(
                                            egui::RichText::new(if is_korean {
                                                "✅ 변경사항 적용"
                                            } else {
                                                "✅ Apply Changes"
                                            })
                                            .color(egui::Color32::from_rgb(52, 211, 153))
                                            .strong(),
                                        )
                                        .clicked()
                                {
                                    apply_preview_clicked = true;
                                }
                            }

                            if plan.skipped_non_asserted_deletes > 0 {
                                ui.label(
                                    egui::RichText::new(if is_korean {
                                        format!(
                                            "ℹ 추론/임포트 트리플 {}개는 직접 삭제 대상에서 제외됨",
                                            plan.skipped_non_asserted_deletes
                                        )
                                    } else {
                                        format!(
                                            "ℹ {} inferred/imported triple(s) skipped (only asserted triples can be deleted)",
                                            plan.skipped_non_asserted_deletes
                                        )
                                    })
                                    .size(10.5)
                                    .color(egui::Color32::from_rgb(230, 160, 40)),
                                );
                            }
                        });

                        let total_diff = plan.removes.len() + plan.adds.len();
                        if total_diff == 0 {
                            ui.add_space(6.0);
                            ui.label(
                                egui::RichText::new(if is_korean {
                                    "변경된 명시적 트리플이 없습니다 (이미 반영되었거나 매칭된 데이터가 없음)."
                                } else {
                                    "No net changes to asserted triples (already up to date or no matches)."
                                })
                                .weak(),
                            );
                        } else {
                            let removes_ref = plan.removes.clone();
                            let adds_ref = plan.adds.clone();
                            let n_rem = removes_ref.len();
                            let headers = if is_korean {
                                vec![
                                    "작업".to_string(),
                                    "주어 (Subject)".to_string(),
                                    "서술어 (Predicate)".to_string(),
                                    "목적어 (Object)".to_string(),
                                ]
                            } else {
                                vec![
                                    "Action".to_string(),
                                    "Subject".to_string(),
                                    "Predicate".to_string(),
                                    "Object".to_string(),
                                ]
                            };
                            self.result_table(
                                ui,
                                "sparql_update_diff_table",
                                &headers,
                                total_diff,
                                |app, ui, r, c| {
                                    let (is_del, triple) = if r < n_rem {
                                        (true, &removes_ref[r])
                                    } else {
                                        (false, &adds_ref[r - n_rem])
                                    };
                                    if c == 0 {
                                        if is_del {
                                            ui.colored_label(
                                                egui::Color32::from_rgb(248, 113, 113),
                                                egui::RichText::new("− DELETE").monospace().strong(),
                                            );
                                        } else {
                                            ui.colored_label(
                                                egui::Color32::from_rgb(52, 211, 153),
                                                egui::RichText::new("+ INSERT").monospace().strong(),
                                            );
                                        }
                                    } else {
                                        app.term_cell(ui, &triple[c - 1]);
                                    }
                                },
                            );
                        }
                    }
                }
            }
        }

        // Deferred mutations after rendering
        if apply_preview_clicked {
            if let Ok(SparqlOutput {
                result: SparqlResult::Update(plan),
                ..
            }) = &mut result
            {
                self.commit_update_plan(plan, is_korean);
                self.ensure_dl_index();
            }
        } else if undo_last_update {
            self.manager.undo();
            self.dl_index_revision = u64::MAX;
            if let Ok(SparqlOutput {
                result: SparqlResult::Update(plan),
                ..
            }) = &mut result
            {
                plan.applied = false;
            }
        } else if let Some(triples) = merge_construct_triples {
            let mut new_adds = Vec::new();
            for [s, p, o] in sparql::dedup_triples(&triples) {
                let st = InferenceEngine::make_term(&s);
                let pt = InferenceEngine::make_term(&p);
                let ot = InferenceEngine::make_term(&o);
                if !self
                    .manager
                    .memory
                    .asserted_graph
                    .contains(&st, &pt, &ot)
                    .unwrap_or(false)
                {
                    let mut_s = sparql::sophia_term_to_mutation_str(&st);
                    let mut_p = sparql::sophia_term_to_mutation_str(&pt);
                    let mut_o = sparql::sophia_term_to_mutation_str(&ot);
                    new_adds.push((mut_s, mut_p, mut_o));
                }
            }
            let added_count = new_adds.len();
            self.manager.apply_changes(Vec::new(), new_adds);
            self.dl_index_revision = u64::MAX;
            let msg = if is_korean {
                format!(
                    "CONSTRUCT 결과 중 신규 트리플 {}개를 온톨로지에 병합했습니다.",
                    added_count
                )
            } else {
                format!(
                    "Merged {} new CONSTRUCT triple(s) into the ontology.",
                    added_count
                )
            };
            self.status_message = Some((msg, std::time::Instant::now()));
        }

        self.sparql_result = Some(result);
    }

    /// Virtualized result table (only visible rows are laid out).
    fn result_table(
        &mut self,
        ui: &mut egui::Ui,
        id: &str,
        headers: &[String],
        n_rows: usize,
        mut cell: impl FnMut(&mut Self, &mut egui::Ui, usize, usize),
    ) {
        if headers.is_empty() {
            return;
        }
        let row_h = ui.spacing().interact_size.y;
        TableBuilder::new(ui)
            .id_salt(id)
            .striped(true)
            .resizable(true)
            .auto_shrink([false, false])
            .columns(
                Column::initial(170.0).at_least(40.0).clip(true),
                headers.len().saturating_sub(1),
            )
            .column(Column::remainder().at_least(40.0).clip(true))
            .header(row_h, |mut h| {
                for name in headers {
                    h.col(|ui| {
                        ui.strong(name);
                    });
                }
            })
            .body(|body| {
                body.rows(row_h, n_rows, |mut row| {
                    let r = row.index();
                    for c in 0..headers.len() {
                        row.col(|ui| cell(self, ui, r, c));
                    }
                });
            });
    }

    pub fn render_dl_query_tab(&mut self, ui: &mut egui::Ui) {
        let is_korean = self.is_korean();
        let mut run = false;
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("DL Query").size(11.0).strong());
            ui.label(egui::RichText::new("ⓘ").size(11.0))
                .on_hover_text(DL_HELP);
        });
        ui.horizontal(|ui| {
            let r = ui.add(
                egui::TextEdit::singleline(&mut self.dl_query)
                    .hint_text("E7_Activity and P14_carried_out_by value '손병희'")
                    .desired_width(ui.available_width() - 90.0)
                    .font(egui::TextStyle::Monospace),
            );
            if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                run = true;
            }
            if ui
                .button(
                    egui::RichText::new(if is_korean { "▶ 실행" } else { "▶ Execute" })
                        .color(egui::Color32::from_rgb(100, 200, 100)),
                )
                .clicked()
            {
                run = true;
            }
        });
        ui.horizontal(|ui| {
            ui.checkbox(
                &mut self.dl_show[0],
                if is_korean { "개체" } else { "Instances" },
            );
            ui.checkbox(
                &mut self.dl_show[1],
                if is_korean {
                    "상위 클래스"
                } else {
                    "Superclasses"
                },
            );
            ui.checkbox(
                &mut self.dl_show[2],
                if is_korean {
                    "동등 클래스"
                } else {
                    "Equivalent"
                },
            );
            ui.checkbox(
                &mut self.dl_show[3],
                if is_korean {
                    "하위 클래스"
                } else {
                    "Subclasses"
                },
            );
        });

        if run {
            self.ensure_dl_index();
            let idx = self.dl_index.as_ref().unwrap();
            self.dl_result = Some(dlquery::run(
                &self.manager.memory.main_graph,
                idx,
                &self.dl_query,
            ));
        }
        ui.separator();

        let Some(result) = self.dl_result.take() else {
            ui.label(egui::RichText::new(DL_HELP).size(11.0).weak());
            return;
        };
        match &result {
            Err(e) => {
                ui.label(egui::RichText::new(e).color(egui::Color32::from_rgb(230, 100, 90)));
            }
            Ok(res) => {
                if res.closed_world {
                    ui.label(egui::RichText::new(if is_korean {
                        "ⓘ not / only / max / exactly는 '명시되거나 추론되지 않은 것은 거짓'으로 보는 닫힌 세계 방식으로 계산했습니다. HermiT 같은 OWL DL 추론기 결과와 다를 수 있습니다."
                    } else {
                        "ⓘ not / only / max / exactly were answered under a closed-world reading; an OWL DL reasoner (e.g. HermiT) may answer differently."
                    }).size(10.0).color(egui::Color32::from_rgb(230, 160, 40)));
                }
                ui.label(egui::RichText::new(format!("{:.0?}", res.elapsed)).size(10.0).weak());
                egui::ScrollArea::vertical()
                    .id_salt("dl_results")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let sections: [(usize, &str, &str, Option<&Vec<String>>); 4] = [
                            (1, "상위 클래스", "Superclasses", res.superclasses.as_ref()),
                            (
                                2,
                                "동등 클래스",
                                "Equivalent classes",
                                res.equivalent.as_ref(),
                            ),
                            (3, "하위 클래스", "Subclasses", res.subclasses.as_ref()),
                            (0, "개체", "Instances", Some(&res.instances)),
                        ];
                        for (k, ko, en, items) in sections {
                            if !self.dl_show[k] {
                                continue;
                            }
                            let title = if is_korean { ko } else { en };
                            match items {
                                None => {
                                    ui.label(egui::RichText::new(format!(
                                        "{}: {}",
                                        title,
                                        if is_korean {
                                            "복합 클래스 식의 상·하위 클래스 계산은 OWL DL 추론기가 필요해 지원하지 않습니다"
                                        } else {
                                            "needs an OWL DL reasoner for complex expressions (not supported)"
                                        }
                                    )).size(10.0).weak());
                                }
                                Some(items) => {
                                    egui::CollapsingHeader::new(
                                        egui::RichText::new(format!("{} ({})", title, items.len()))
                                            .strong(),
                                    )
                                    .id_salt(("dl_section", k))
                                    .default_open(true)
                                    .show(ui, |ui| {
                                        let row_h = ui.spacing().interact_size.y;
                                        let height = (items.len() as f32
                                            * (row_h + ui.spacing().item_spacing.y))
                                            .min(320.0);
                                        egui::ScrollArea::vertical()
                                            .id_salt(("dl_list", k))
                                            .max_height(height)
                                            .auto_shrink([false, true])
                                            .show_rows(ui, row_h, items.len(), |ui, range| {
                                                for item in &items[range] {
                                                    self.term_cell(ui, item);
                                                }
                                            });
                                    });
                                }
                            }
                        }
                    });
            }
        }
        self.dl_result = Some(result);
    }
}
