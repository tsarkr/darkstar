use eframe::egui;
use egui_extras::{Column, TableBuilder};

use crate::core::diff::{self, DiffCategory, DiffKind, SemanticDiffReport};
use crate::ui::app::DarkstarApp;

impl DarkstarApp {
    fn active_target_label(&self, is_korean: bool) -> String {
        match &self.manager.active_file_path {
            Some(p) => {
                let name = p
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_else(|| p.display().to_string());
                if is_korean {
                    format!("현재 작업본 ({})", name)
                } else {
                    format!("Working Copy ({})", name)
                }
            }
            None => {
                if is_korean {
                    "현재 작업본 (미저장)".to_string()
                } else {
                    "Working Copy (Unsaved)".to_string()
                }
            }
        }
    }

    pub fn recompute_diff_from_cached_baseline(&mut self) {
        let Some((base_label, base_graph)) = self.diff_baseline.clone() else {
            return;
        };
        if self.manager.is_dirty {
            self.manager.run_reasoning(&self.settings.enabled_rules);
        }
        self.ensure_dl_index();
        let target_label = self.active_target_label(self.is_korean());
        let report = diff::compute_semantic_diff(
            base_label,
            &base_graph,
            target_label,
            &self.manager.memory,
            self.diff_include_inferred,
            &self.settings.enabled_rules,
            self.dl_index.as_ref(),
        );
        self.diff_result = Some(Ok(report));
    }

    pub fn render_diff_tab(&mut self, ui: &mut egui::Ui) {
        let is_korean = self.is_korean();
        let has_active_file = self.manager.active_file_path.is_some();

        // Top Baseline Toolbar
        let mut load_saved = false;
        let mut load_git_head = false;
        let mut load_external = false;
        let mut rerun_cached = false;

        ui.horizontal_wrapped(|ui| {
            ui.label(
                egui::RichText::new(if is_korean {
                    "🔀 온톨로지 Diff"
                } else {
                    "🔀 Semantic Diff"
                })
                .size(11.0)
                .strong(),
            );

            if ui
                .add_enabled(
                    has_active_file,
                    egui::Button::new(if is_korean {
                        "💾 저장된 파일 대비"
                    } else {
                        "💾 vs Saved File"
                    }),
                )
                .on_hover_text(if is_korean {
                    "디스크에 마지막으로 저장된 파일과 현재 메모리의 편집 상태를 비교합니다"
                } else {
                    "Compare current in-memory edits against the saved file on disk"
                })
                .clicked()
            {
                load_saved = true;
            }

            if ui
                .add_enabled(
                    has_active_file,
                    egui::Button::new(if is_korean {
                        "🌿 Git HEAD 대비"
                    } else {
                        "🌿 vs Git HEAD"
                    }),
                )
                .on_hover_text(if is_korean {
                    "현재 파일의 마지막 Git 커밋(HEAD) 버전과 의미론적으로 비교합니다"
                } else {
                    "Compare current working ontology against Git HEAD commit"
                })
                .clicked()
            {
                load_git_head = true;
            }

            if ui
                .button(if is_korean {
                    "📂 외부 파일 비교..."
                } else {
                    "📂 vs External File..."
                })
                .on_hover_text(if is_korean {
                    "임의의 다른 버전 온톨로지 파일(.ttl, .owl, .rdf, .nt)을 기준(Baseline)으로 선택해 비교합니다"
                } else {
                    "Pick any external ontology file (.ttl, .owl, .rdf, .nt) as the baseline"
                })
                .clicked()
            {
                load_external = true;
            }

            if self.diff_baseline.is_some()
                && ui
                    .button(if is_korean { "🔄 새로고침" } else { "🔄 Refresh" })
                    .on_hover_text(if is_korean {
                        "현재 선택된 기준(Baseline)과 다시 비교합니다"
                    } else {
                        "Re-run diff against the current baseline"
                    })
                    .clicked()
            {
                rerun_cached = true;
            }

            ui.separator();

            if ui
                .checkbox(
                    &mut self.diff_include_inferred,
                    if is_korean {
                        "🧠 추론 영향 비교"
                    } else {
                        "🧠 Compare Inferences"
                    },
                )
                .on_hover_text(if is_korean {
                    "기준 온톨로지에도 OWL 2 RL 추론기를 실행해 새로 도출되거나 사라진 추론 트리플까지 비교합니다"
                } else {
                    "Run OWL 2 RL reasoner on the baseline as well to compare newly derived and lost inferences"
                })
                .changed()
                && self.diff_baseline.is_some()
            {
                rerun_cached = true;
            }
        });

        if load_saved {
            if let Some(path) = self.manager.active_file_path.clone() {
                match diff::load_graph_from_file(&path) {
                    Ok((name, g)) => {
                        let label = if is_korean {
                            format!("디스크 저장본 ({})", name)
                        } else {
                            format!("Saved Disk ({})", name)
                        };
                        self.diff_baseline = Some((label, g));
                        self.recompute_diff_from_cached_baseline();
                    }
                    Err(e) => self.diff_result = Some(Err(e)),
                }
            }
        } else if load_git_head {
            if let Some(path) = self.manager.active_file_path.clone() {
                match diff::load_graph_from_git_head(&path) {
                    Ok((label, g)) => {
                        self.diff_baseline = Some((label, g));
                        self.recompute_diff_from_cached_baseline();
                    }
                    Err(e) => self.diff_result = Some(Err(e)),
                }
            }
        } else if load_external {
            if let Some(path) = rfd::FileDialog::new()
                .add_filter("OWL / RDF", &["ttl", "owl", "rdf", "xml", "nt", "n3"])
                .pick_file()
            {
                match diff::load_graph_from_file(&path) {
                    Ok((name, g)) => {
                        self.diff_baseline = Some((name, g));
                        self.recompute_diff_from_cached_baseline();
                    }
                    Err(e) => self.diff_result = Some(Err(e)),
                }
            }
        } else if rerun_cached {
            self.recompute_diff_from_cached_baseline();
        }

        ui.separator();

        let Some(res) = self.diff_result.take() else {
            ui.label(
                egui::RichText::new(if is_korean {
                    "비교할 기준을 선택하세요: [💾 저장된 파일 대비], [🌿 Git HEAD 대비], 또는 [📂 외부 파일 비교...]\n\
                     (공백 노드로 표현된 복합 OWL 제약조건도 ID와 무관하게 구조적으로 비교합니다.)"
                } else {
                    "Choose a baseline to compare: [💾 vs Saved File], [🌿 vs Git HEAD], or [📂 vs External File...]\n\
                     (Blank-node OWL class expressions are structurally canonicalized to eliminate re-serialization noise.)"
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
                self.render_diff_report(ui, report, is_korean);
            }
        }

        // Only restore `res` if an action inside `render_diff_report` didn't already replace `self.diff_result`
        if self.diff_result.is_none() {
            self.diff_result = Some(res);
        }
    }

    fn render_diff_report(
        &mut self,
        ui: &mut egui::Ui,
        report: &SemanticDiffReport,
        is_korean: bool,
    ) {
        let mut merge_all_missing = false;

        // 1. Header Summary Banner
        ui.horizontal_wrapped(|ui| {
            ui.label(
                egui::RichText::new(format!(
                    "{}  ➡  {}",
                    report.baseline_label, report.target_label
                ))
                .strong(),
            );
            ui.label(
                egui::RichText::new(format!("· {:.1?}", report.elapsed))
                    .size(11.0)
                    .weak(),
            );

            if report.baseline_consistent != report.target_consistent {
                let warn_col = if report.target_consistent {
                    egui::Color32::from_rgb(52, 211, 153)
                } else {
                    egui::Color32::from_rgb(248, 113, 113)
                };
                ui.colored_label(
                    warn_col,
                    egui::RichText::new(if is_korean {
                        format!(
                            "⚠ 일관성 변화: {} → {}",
                            if report.baseline_consistent { "정상" } else { "모순" },
                            if report.target_consistent { "정상" } else { "모순" }
                        )
                    } else {
                        format!(
                            "⚠ Consistency: {} → {}",
                            if report.baseline_consistent { "Consistent" } else { "Inconsistent" },
                            if report.target_consistent { "Consistent" } else { "Inconsistent" }
                        )
                    })
                    .strong(),
                );
            }

            ui.separator();

            let s = &report.entity_summary;
            ui.label(
                egui::RichText::new(format!(
                    "Classes +{}/-{} · Props +{}/-{} · Indivs +{}/-{}",
                    s.added_classes.len(),
                    s.removed_classes.len(),
                    s.added_properties.len(),
                    s.removed_properties.len(),
                    s.added_individuals.len(),
                    s.removed_individuals.len(),
                ))
                .size(10.5),
            );

            ui.separator();

            if report.asserted_removed > 0
                && ui
                    .small_button(if is_korean {
                        format!("📥 삭제된 공리 전체 복원 ({})", report.asserted_removed)
                    } else {
                        format!("📥 Merge All Missing ({})", report.asserted_removed)
                    })
                    .on_hover_text(if is_korean {
                        "기준(Baseline)에는 있지만 현재 작업본에서 빠진 모든 명시적 공리를 한 번에 병합합니다 (Undo 가능)"
                    } else {
                        "Cherry-pick all missing baseline axioms into the active ontology as one Undoable batch"
                    })
                    .clicked()
            {
                merge_all_missing = true;
            }

            if ui
                .small_button(if is_korean {
                    "📋 Markdown 복사"
                } else {
                    "📋 Copy Markdown"
                })
                .clicked()
            {
                ui.ctx().copy_text(report.to_markdown(is_korean));
            }

            if ui
                .small_button(if is_korean {
                    "💾 리포트(.md) 저장"
                } else {
                    "💾 Export .md"
                })
                .clicked()
            {
                if let Some(path) = rfd::FileDialog::new()
                    .set_file_name("ontology_diff.md")
                    .add_filter("Markdown", &["md"])
                    .save_file()
                {
                    let _ = std::fs::write(&path, report.to_markdown(is_korean));
                }
            }
        });

        // 2. Filter Bar
        let mut cat_counts = [0usize; 4];
        for e in &report.entries {
            match e.category {
                DiffCategory::Schema => cat_counts[0] += 1,
                DiffCategory::Individual => cat_counts[1] += 1,
                DiffCategory::Annotation => cat_counts[2] += 1,
                DiffCategory::Inferred => cat_counts[3] += 1,
            }
        }

        ui.horizontal_wrapped(|ui| {
            ui.checkbox(
                &mut self.diff_show_kinds[0],
                egui::RichText::new(format!(
                    "🟢 + {}: {}",
                    if is_korean { "추가" } else { "Added" },
                    report.asserted_added + report.inferred_added
                ))
                .color(egui::Color32::from_rgb(52, 211, 153)),
            );
            ui.checkbox(
                &mut self.diff_show_kinds[1],
                egui::RichText::new(format!(
                    "🔴 − {}: {}",
                    if is_korean { "삭제" } else { "Removed" },
                    report.asserted_removed + report.inferred_removed
                ))
                .color(egui::Color32::from_rgb(248, 113, 113)),
            );

            ui.separator();

            let cat_meta = [
                (0, DiffCategory::Schema),
                (1, DiffCategory::Individual),
                (2, DiffCategory::Annotation),
                (3, DiffCategory::Inferred),
            ];
            for (idx, cat) in cat_meta {
                ui.checkbox(
                    &mut self.diff_show_categories[idx],
                    format!("{} ({})", cat.label(is_korean), cat_counts[idx]),
                );
            }

            ui.separator();

            ui.add(
                egui::TextEdit::singleline(&mut self.diff_filter_text)
                    .desired_width(140.0)
                    .hint_text(if is_korean {
                        "공리 검색..."
                    } else {
                        "Filter diff..."
                    }),
            );
        });

        if report.is_identical() {
            ui.add_space(12.0);
            ui.label(
                egui::RichText::new(if is_korean {
                    "✨ 두 온톨로지가 의미론적으로 완전히 동일합니다 (변경된 공리 및 추론 없음)."
                } else {
                    "✨ The two ontologies are semantically identical (no axiom or inference differences)."
                })
                .color(egui::Color32::from_rgb(52, 211, 153)),
            );
            return;
        }

        // Filter rows
        let needle = self.diff_filter_text.trim().to_lowercase();
        let filtered_indices: Vec<usize> = report
            .entries
            .iter()
            .enumerate()
            .filter(|(_, e)| {
                let kind_ok = match e.kind {
                    DiffKind::Added => self.diff_show_kinds[0],
                    DiffKind::Removed => self.diff_show_kinds[1],
                };
                if !kind_ok {
                    return false;
                }
                let cat_ok = match e.category {
                    DiffCategory::Schema => self.diff_show_categories[0],
                    DiffCategory::Individual => self.diff_show_categories[1],
                    DiffCategory::Annotation => self.diff_show_categories[2],
                    DiffCategory::Inferred => self.diff_show_categories[3],
                };
                if !cat_ok {
                    return false;
                }
                if needle.is_empty() {
                    return true;
                }
                self.display_term(&e.subject).to_lowercase().contains(&needle)
                    || e.subject.to_lowercase().contains(&needle)
                    || self.renderer.render(&e.predicate).to_lowercase().contains(&needle)
                    || e.object_rendered
                        .as_deref()
                        .is_some_and(|r| r.to_lowercase().contains(&needle))
                    || self.display_term(&e.object).to_lowercase().contains(&needle)
            })
            .map(|(i, _)| i)
            .collect();

        ui.add_space(4.0);

        let mut focus_target: Option<String> = None;
        let mut select_target: Option<String> = None;
        let mut revert_entry_idx: Option<usize> = None;
        let mut restore_entry_idx: Option<usize> = None;
        let mut explain_triple: Option<(String, String, String)> = None;

        let row_h = ui.spacing().interact_size.y + 2.0;

        TableBuilder::new(ui)
            .id_salt("semantic_diff_table")
            .striped(true)
            .resizable(true)
            .auto_shrink([false, false])
            .column(Column::initial(66.0).at_least(55.0).clip(true)) // Change
            .column(Column::initial(92.0).at_least(70.0).clip(true)) // Category
            .column(Column::initial(185.0).at_least(100.0).clip(true)) // Subject
            .column(Column::initial(135.0).at_least(80.0).clip(true)) // Predicate
            .column(Column::remainder().at_least(140.0).clip(true)) // Object / Expression
            .column(Column::initial(96.0).at_least(78.0).clip(true)) // Action
            .header(row_h, |mut h| {
                let cols = if is_korean {
                    [
                        "변화",
                        "분류",
                        "주어 (Subject)",
                        "서술어 (Predicate)",
                        "목적어 / 논리식 (Object)",
                        "작업",
                    ]
                } else {
                    [
                        "Change",
                        "Category",
                        "Subject",
                        "Predicate",
                        "Object / Expression",
                        "Action",
                    ]
                };
                for name in cols {
                    h.col(|ui| {
                        ui.strong(name);
                    });
                }
            })
            .body(|body| {
                body.rows(row_h, filtered_indices.len(), |mut row| {
                    let entry_idx = filtered_indices[row.index()];
                    let e = &report.entries[entry_idx];

                    // 1. Change kind
                    row.col(|ui| match e.kind {
                        DiffKind::Added => {
                            ui.colored_label(
                                egui::Color32::from_rgb(52, 211, 153),
                                egui::RichText::new("+ ADD").monospace().strong(),
                            );
                        }
                        DiffKind::Removed => {
                            ui.colored_label(
                                egui::Color32::from_rgb(248, 113, 113),
                                egui::RichText::new("− DEL").monospace().strong(),
                            );
                        }
                    });

                    // 2. Category
                    row.col(|ui| {
                        let col = match e.category {
                            DiffCategory::Schema => egui::Color32::from_rgb(251, 191, 36),
                            DiffCategory::Individual => egui::Color32::from_rgb(192, 132, 252),
                            DiffCategory::Annotation => egui::Color32::from_rgb(148, 163, 184),
                            DiffCategory::Inferred => egui::Color32::from_rgb(56, 189, 248),
                        };
                        ui.colored_label(
                            col,
                            egui::RichText::new(e.category.label(is_korean)).size(10.5),
                        );
                    });

                    // 3. Subject
                    row.col(|ui| {
                        ui.horizontal(|ui| {
                            if e.subject.starts_with("i:")
                                && ui
                                    .small_button("🎯")
                                    .on_hover_text(if is_korean {
                                        "그래프 뷰에서 이 엔티티로 포커스 이동"
                                    } else {
                                        "Focus this entity in the Graph View"
                                    })
                                    .clicked()
                            {
                                focus_target = Some(e.subject.clone());
                            }
                            let label = self.display_term(&e.subject);
                            let full = e.subject.strip_prefix("i:").unwrap_or(&e.subject);
                            if e.subject.starts_with("i:") {
                                let r = ui.add(
                                    egui::Label::new(
                                        egui::RichText::new(label)
                                            .color(egui::Color32::from_rgb(110, 170, 240)),
                                    )
                                    .sense(egui::Sense::click())
                                    .truncate(),
                                );
                                if r.on_hover_text(full).clicked() {
                                    select_target = Some(e.subject.clone());
                                }
                            } else {
                                ui.add(egui::Label::new(label).truncate()).on_hover_text(full);
                            }
                        });
                    });

                    // 4. Predicate
                    row.col(|ui| {
                        let p_text = self.renderer.render(&e.predicate);
                        let p_full = e.predicate.strip_prefix("i:").unwrap_or(&e.predicate);
                        ui.add(
                            egui::Label::new(egui::RichText::new(&p_text).monospace()).truncate(),
                        )
                        .on_hover_text(p_full);
                    });

                    // 5. Object / Rendered Manchester Expression
                    row.col(|ui| {
                        if let Some(expr) = &e.object_rendered {
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(expr)
                                        .monospace()
                                        .color(egui::Color32::from_rgb(250, 204, 21)),
                                )
                                .truncate(),
                            )
                            .on_hover_text(expr);
                        } else if e.object.starts_with("i:") {
                            let label = self.display_term(&e.object);
                            let full = e.object.strip_prefix("i:").unwrap_or(&e.object);
                            let r = ui.add(
                                egui::Label::new(
                                    egui::RichText::new(label)
                                        .color(egui::Color32::from_rgb(110, 170, 240)),
                                )
                                .sense(egui::Sense::click())
                                .truncate(),
                            );
                            if r.on_hover_text(full).clicked() {
                                select_target = Some(e.object.clone());
                            }
                        } else {
                            let label = self.display_term(&e.object);
                            ui.add(egui::Label::new(&label).truncate())
                                .on_hover_text(&e.object);
                        }
                    });

                    // 6. Action (Revert / Restore / Explain Inference)
                    row.col(|ui| {
                        if e.category == DiffCategory::Inferred {
                            if e.kind == DiffKind::Added
                                && ui
                                    .small_button(if is_korean {
                                        "🔍 증명"
                                    } else {
                                        "🔍 Explain"
                                    })
                                    .on_hover_text(if is_korean {
                                        "이 추론 트리플이 새로 도출된 논리적 근거(Justification)를 확인합니다"
                                    } else {
                                        "Inspect the OWL 2 RL justification tree for this newly derived inference"
                                    })
                                    .clicked()
                            {
                                explain_triple = Some((
                                    e.subject.clone(),
                                    e.predicate.clone(),
                                    e.object.clone(),
                                ));
                            } else {
                                ui.weak(if is_korean { "추론됨" } else { "inferred" });
                            }
                        } else if !e.backing_triples.is_empty() {
                            match e.kind {
                                DiffKind::Added => {
                                    if ui
                                        .small_button(if is_korean {
                                            "↩ 되돌리기"
                                        } else {
                                            "↩ Revert"
                                        })
                                        .on_hover_text(if is_korean {
                                            "추가된 이 공리를 현재 작업본에서 제거합니다 (Undo 가능)"
                                        } else {
                                            "Remove this added axiom from the active ontology (Undoable)"
                                        })
                                        .clicked()
                                    {
                                        revert_entry_idx = Some(entry_idx);
                                    }
                                }
                                DiffKind::Removed => {
                                    if ui
                                        .small_button(if is_korean {
                                            "➕ 복원"
                                        } else {
                                            "➕ Restore"
                                        })
                                        .on_hover_text(if is_korean {
                                            "삭제된 이 공리를 기준(Baseline)으로부터 다시 가져옵니다 (Undo 가능)"
                                        } else {
                                            "Cherry-pick / restore this axiom from the baseline (Undoable)"
                                        })
                                        .clicked()
                                    {
                                        restore_entry_idx = Some(entry_idx);
                                    }
                                }
                            }
                        }
                    });
                });
            });

        // Execute deferred UI actions
        if let Some(uri) = focus_target {
            self.focus_node_in_graph(&uri);
        } else if let Some(uri) = select_target {
            self.selected_uri = Some(uri);
            self.graph_needs_sync = true;
        } else if let Some((s, p, o)) = explain_triple {
            self.request_explanation(&s, &p, &o);
        } else if let Some(idx) = revert_entry_idx {
            let removes: Vec<(String, String, String)> = report.entries[idx]
                .backing_triples
                .iter()
                .cloned()
                .map(|[s, p, o]| (s, p, o))
                .collect();
            self.manager.apply_changes(removes, Vec::new());
            self.dl_index_revision = u64::MAX;
            self.recompute_diff_from_cached_baseline();
        } else if let Some(idx) = restore_entry_idx {
            let adds = diff::freshen_blank_nodes(&report.entries[idx].backing_triples);
            self.manager.apply_changes(Vec::new(), adds);
            self.dl_index_revision = u64::MAX;
            self.recompute_diff_from_cached_baseline();
        } else if merge_all_missing {
            let mut all_adds = Vec::new();
            for e in &report.entries {
                if e.kind == DiffKind::Removed && e.category != DiffCategory::Inferred {
                    all_adds.extend(diff::freshen_blank_nodes(&e.backing_triples));
                }
            }
            let count = all_adds.len();
            self.manager.apply_changes(Vec::new(), all_adds);
            self.dl_index_revision = u64::MAX;
            self.recompute_diff_from_cached_baseline();
            let msg = if is_korean {
                format!("기준(Baseline)에서 누락된 트리플 {}개를 복원·병합했습니다.", count)
            } else {
                format!("Restored {} missing triple(s) from baseline.", count)
            };
            self.status_message = Some((msg, std::time::Instant::now()));
        }
    }
}
