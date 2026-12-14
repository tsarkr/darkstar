use eframe::egui;
use egui_extras::{Column, TableBuilder};
use sophia::api::prelude::*;

use crate::core::csv_mapper::{
    self, ColumnTargetKind, CsvDelimiter, CsvMappingConfig, ParsedTable,
};
use crate::rules::engine::InferenceEngine;
use crate::ui::app::DarkstarApp;

const SAMPLE_CSV: &str = "\
id,name,role,birth_year,organization
P001,손병희,독립운동가,1861,천도교
P002,유관순,학생;독립운동가,1902,이화학당
P003,안창호,교육자;독립운동가,1878,흥사단
";

pub struct CsvWizardState {
    pub open: bool,
    pub source_name: String,
    pub raw_text: String,
    pub delimiter: CsvDelimiter,
    pub has_header: bool,
    pub table: ParsedTable,
    pub config: CsvMappingConfig,
    pub error: Option<String>,
}

impl Default for CsvWizardState {
    fn default() -> Self {
        Self::new()
    }
}

impl CsvWizardState {
    pub fn new() -> Self {
        let delimiter = CsvDelimiter::Comma;
        let table = csv_mapper::parse_delimited_table(SAMPLE_CSV, delimiter, true);
        let mut config = CsvMappingConfig::infer_from_table(&table, "http://example.org/data/");
        config.target_class = "Person".to_string();
        if let Some(role_col) = config.columns.iter_mut().find(|c| c.column_name == "role") {
            role_col.split_delimiter = ";".to_string();
        }
        if let Some(org_col) = config
            .columns
            .iter_mut()
            .find(|c| c.column_name == "organization")
        {
            org_col.target_kind = ColumnTargetKind::ObjectIri;
        }
        Self {
            open: false,
            source_name: "sample.csv".to_string(),
            raw_text: SAMPLE_CSV.to_string(),
            delimiter,
            has_header: true,
            table,
            config,
            error: None,
        }
    }

    pub fn load_text(&mut self, name: String, text: String) {
        self.source_name = name;
        self.delimiter = CsvDelimiter::detect(&text);
        self.raw_text = text;
        self.reparse_and_reinfer();
        self.error = None;
    }

    pub fn reparse_and_reinfer(&mut self) {
        let prev_ns = self.config.base_namespace.clone();
        let prev_cls = self.config.target_class.clone();
        self.table =
            csv_mapper::parse_delimited_table(&self.raw_text, self.delimiter, self.has_header);
        self.config = CsvMappingConfig::infer_from_table(&self.table, &prev_ns);
        if !prev_cls.trim().is_empty() {
            self.config.target_class = prev_cls;
        }
    }
}

impl DarkstarApp {
    pub fn open_csv_import_wizard(&mut self) {
        self.csv_wizard.open = true;
    }

    pub fn render_csv_wizard_window(&mut self, ctx: &egui::Context) {
        if !self.csv_wizard.open {
            return;
        }
        let is_korean = self.is_korean();
        let mut open = self.csv_wizard.open;
        let mut do_import = false;

        // Collect known class IRIs from active ontology for quick selection
        let mut existing_classes: Vec<String> = self.class_roots.clone();
        for children in self.class_children.values() {
            existing_classes.extend(children.iter().cloned());
        }
        existing_classes.sort_unstable();
        existing_classes.dedup();

        egui::Window::new(if is_korean {
            "📊 CSV / TSV → RDF 매핑 임포트 위저드"
        } else {
            "📊 CSV / TSV → RDF Mapping Import Wizard"
        })
        .open(&mut open)
        .default_width(820.0)
        .default_height(560.0)
        .resizable(true)
        .show(ctx, |ui| {
            // 1. File / Sample / Delimiter Bar
            ui.horizontal_wrapped(|ui| {
                if ui
                    .button(if is_korean {
                        "📂 CSV/TSV 파일 열기..."
                    } else {
                        "📂 Open CSV/TSV File..."
                    })
                    .clicked()
                {
                    if let Some(path) = rfd::FileDialog::new()
                        .add_filter("CSV / TSV", &["csv", "tsv", "txt"])
                        .pick_file()
                    {
                        match std::fs::read_to_string(&path) {
                            Ok(content) => {
                                let name = path
                                    .file_name()
                                    .map(|n| n.to_string_lossy().to_string())
                                    .unwrap_or_else(|| "file.csv".to_string());
                                self.csv_wizard.load_text(name, content);
                            }
                            Err(e) => {
                                self.csv_wizard.error =
                                    Some(format!("파일 읽기 실패 (Read failed): {}", e));
                            }
                        }
                    }
                }

                if ui
                    .button(if is_korean {
                        "🧪 샘플 로드"
                    } else {
                        "🧪 Load Sample"
                    })
                    .clicked()
                {
                    let fresh = CsvWizardState::new();
                    self.csv_wizard.raw_text = fresh.raw_text;
                    self.csv_wizard.source_name = fresh.source_name;
                    self.csv_wizard.delimiter = fresh.delimiter;
                    self.csv_wizard.has_header = fresh.has_header;
                    self.csv_wizard.table = fresh.table;
                    self.csv_wizard.config = fresh.config;
                    self.csv_wizard.error = None;
                }

                ui.label(
                    egui::RichText::new(format!(
                        "📄 {} ({} {} × {} {})",
                        self.csv_wizard.source_name,
                        self.csv_wizard.table.rows.len(),
                        if is_korean { "행" } else { "rows" },
                        self.csv_wizard.table.headers.len(),
                        if is_korean { "열" } else { "cols" },
                    ))
                    .strong(),
                );

                ui.separator();

                let old_delim = self.csv_wizard.delimiter;
                egui::ComboBox::from_id_salt("csv_delim_combo")
                    .selected_text(self.csv_wizard.delimiter.label(is_korean))
                    .show_ui(ui, |ui| {
                        for d in [
                            CsvDelimiter::Comma,
                            CsvDelimiter::Tab,
                            CsvDelimiter::Semicolon,
                        ] {
                            ui.selectable_value(
                                &mut self.csv_wizard.delimiter,
                                d,
                                d.label(is_korean),
                            );
                        }
                    });

                let mut reparse = self.csv_wizard.delimiter != old_delim;
                if ui
                    .checkbox(
                        &mut self.csv_wizard.has_header,
                        if is_korean {
                            "첫 줄 헤더"
                        } else {
                            "Header row"
                        },
                    )
                    .changed()
                {
                    reparse = true;
                }
                if reparse {
                    self.csv_wizard.reparse_and_reinfer();
                }
            });

            if let Some(err) = &self.csv_wizard.error {
                ui.colored_label(egui::Color32::from_rgb(235, 95, 85), err);
            }

            ui.separator();

            // 2. Subject & Class Settings
            egui::Grid::new("csv_subject_config_grid")
                .num_columns(4)
                .spacing([10.0, 6.0])
                .show(ui, |ui| {
                    ui.label(if is_korean {
                        "기본 네임스페이스:"
                    } else {
                        "Base Namespace:"
                    });
                    ui.add(
                        egui::TextEdit::singleline(&mut self.csv_wizard.config.base_namespace)
                            .desired_width(250.0)
                            .font(egui::TextStyle::Monospace),
                    );

                    ui.label(if is_korean {
                        "대상 클래스:"
                    } else {
                        "Target Class:"
                    });
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut self.csv_wizard.config.target_class)
                                .desired_width(170.0)
                                .font(egui::TextStyle::Monospace),
                        );
                        if !existing_classes.is_empty() {
                            egui::ComboBox::from_id_salt("csv_existing_class_pick")
                                .selected_text(if is_korean { "선택" } else { "Pick" })
                                .width(70.0)
                                .show_ui(ui, |ui| {
                                    for cls in &existing_classes {
                                        let short = Self::get_label(cls);
                                        let raw = cls.strip_prefix("i:").unwrap_or(cls);
                                        if ui.selectable_label(false, &short).on_hover_text(raw).clicked() {
                                            self.csv_wizard.config.target_class = raw.to_string();
                                        }
                                    }
                                });
                        }
                    });
                    ui.end_row();

                    ui.label(if is_korean {
                        "개체 ID 컬럼:"
                    } else {
                        "Subject ID Column:"
                    });
                    let selected_id_text = match self.csv_wizard.config.id_column {
                        None => {
                            if is_korean {
                                "<행 번호 자동: row_1, row_2…>".to_string()
                            } else {
                                "<Auto Row Number: row_1, row_2…>".to_string()
                            }
                        }
                        Some(idx) => self
                            .csv_wizard
                            .table
                            .headers
                            .get(idx)
                            .cloned()
                            .unwrap_or_else(|| format!("col_{}", idx + 1)),
                    };
                    egui::ComboBox::from_id_salt("csv_id_col_combo")
                        .selected_text(selected_id_text)
                        .width(240.0)
                        .show_ui(ui, |ui| {
                            if ui
                                .selectable_label(
                                    self.csv_wizard.config.id_column.is_none(),
                                    if is_korean {
                                        "<행 번호 자동: row_1, row_2…>"
                                    } else {
                                        "<Auto Row Number: row_1, row_2…>"
                                    },
                                )
                                .clicked()
                            {
                                self.csv_wizard.config.id_column = None;
                            }
                            for (idx, h) in self.csv_wizard.table.headers.iter().enumerate() {
                                if ui
                                    .selectable_label(
                                        self.csv_wizard.config.id_column == Some(idx),
                                        h,
                                    )
                                    .clicked()
                                {
                                    self.csv_wizard.config.id_column = Some(idx);
                                }
                            }
                        });

                    ui.label(if is_korean {
                        "ID 접두어 / 스키마:"
                    } else {
                        "ID Prefix / Schema:"
                    });
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut self.csv_wizard.config.subject_prefix)
                                .desired_width(80.0)
                                .hint_text("ex: item_"),
                        );
                        ui.checkbox(
                            &mut self.csv_wizard.config.declare_schema,
                            if is_korean {
                                "Class/Property 선언 생성"
                            } else {
                                "Declare Schema"
                            },
                        );
                    });
                    ui.end_row();
                });

            ui.separator();

            // 3. Column Mappings Table
            ui.label(
                egui::RichText::new(if is_korean {
                    "컬럼 → RDF 프로퍼티 매핑"
                } else {
                    "Column → RDF Property Mappings"
                })
                .strong(),
            );

            let first_row = self.csv_wizard.table.rows.first().cloned().unwrap_or_default();
            let n_cols = self.csv_wizard.config.columns.len();
            let row_h = ui.spacing().interact_size.y + 4.0;

            egui::Frame::none().show(ui, |ui| {
                ui.set_max_height(210.0);
                TableBuilder::new(ui)
                    .id_salt("csv_column_mapping_table")
                    .striped(true)
                    .resizable(true)
                    .auto_shrink([false, true])
                    .column(Column::exact(36.0)) // Enable
                    .column(Column::initial(115.0).at_least(70.0).clip(true)) // Column
                    .column(Column::initial(130.0).at_least(70.0).clip(true)) // Sample
                    .column(Column::initial(175.0).at_least(100.0)) // Predicate
                    .column(Column::initial(155.0).at_least(110.0)) // Target Type
                    .column(Column::remainder().at_least(110.0)) // Lang / Split
                    .header(row_h, |mut h| {
                        let headers = if is_korean {
                            ["사용", "컬럼명", "샘플 값 (1행)", "서술어 (Predicate)", "데이터타입 / 참조", "언어(@) / 구분자"]
                        } else {
                            ["Use", "Column", "Sample (Row 1)", "Predicate", "Target Type", "Lang / Split"]
                        };
                        for title in headers {
                            h.col(|ui| {
                                ui.strong(title);
                            });
                        }
                    })
                    .body(|body| {
                        body.rows(row_h, n_cols, |mut row| {
                            let c_idx = row.index();
                            let sample_val = first_row
                                .get(c_idx)
                                .map(|s| s.as_str())
                                .unwrap_or("");
                            let col = &mut self.csv_wizard.config.columns[c_idx];

                            row.col(|ui| {
                                ui.checkbox(&mut col.enabled, "");
                            });
                            row.col(|ui| {
                                ui.strong(&col.column_name);
                            });
                            row.col(|ui| {
                                ui.add(
                                    egui::Label::new(egui::RichText::new(sample_val).weak())
                                        .truncate(),
                                )
                                .on_hover_text(sample_val);
                            });
                            row.col(|ui| {
                                ui.add_enabled(
                                    col.enabled,
                                    egui::TextEdit::singleline(&mut col.predicate)
                                        .desired_width(f32::INFINITY)
                                        .font(egui::TextStyle::Monospace),
                                );
                            });
                            row.col(|ui| {
                                ui.add_enabled_ui(col.enabled, |ui| {
                                    egui::ComboBox::from_id_salt(("csv_col_kind", c_idx))
                                        .selected_text(col.target_kind.label(is_korean))
                                        .width(145.0)
                                        .show_ui(ui, |ui| {
                                            for &k in ColumnTargetKind::ALL {
                                                ui.selectable_value(
                                                    &mut col.target_kind,
                                                    k,
                                                    k.label(is_korean),
                                                );
                                            }
                                        });
                                });
                            });
                            row.col(|ui| {
                                ui.add_enabled_ui(col.enabled, |ui| {
                                    ui.horizontal(|ui| {
                                        if col.target_kind == ColumnTargetKind::LiteralLang {
                                            ui.label("@");
                                            ui.add(
                                                egui::TextEdit::singleline(&mut col.lang_tag)
                                                    .desired_width(34.0),
                                            );
                                        }
                                        ui.label(if is_korean { "분할:" } else { "split:" });
                                        ui.add(
                                            egui::TextEdit::singleline(&mut col.split_delimiter)
                                                .desired_width(28.0)
                                                .hint_text(";"),
                                        );
                                    });
                                });
                            });
                        });
                    });
            });

            ui.separator();

            // 4. Live Preview & Import Button
            let preview_table = ParsedTable {
                headers: self.csv_wizard.table.headers.clone(),
                rows: self
                    .csv_wizard
                    .table
                    .rows
                    .iter()
                    .take(3)
                    .cloned()
                    .collect(),
            };
            let preview_res = csv_mapper::generate_triples(&preview_table, &self.csv_wizard.config);
            let sample_ttl = csv_mapper::preview_turtle(&preview_res.triples, 14);

            egui::CollapsingHeader::new(if is_korean {
                "🔍 생성될 RDF 트리플 미리보기 (상위 3행 샘플)"
            } else {
                "🔍 Preview Generated RDF Triples (First 3 Rows)"
            })
            .default_open(true)
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("csv_ttl_preview_scroll")
                    .max_height(110.0)
                    .show(ui, |ui| {
                        ui.label(egui::RichText::new(sample_ttl).monospace().size(10.0));
                    });
            });

            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui
                    .button(
                        egui::RichText::new(if is_korean {
                            format!(
                                "🚀 온톨로지로 가져오기 ({}행 변환 · Undo 지원)",
                                self.csv_wizard.table.rows.len()
                            )
                        } else {
                            format!(
                                "🚀 Import into Ontology ({} rows · Undoable)",
                                self.csv_wizard.table.rows.len()
                            )
                        })
                        .color(egui::Color32::from_rgb(52, 211, 153))
                        .strong(),
                    )
                    .clicked()
                {
                    do_import = true;
                }

                if ui
                    .button(if is_korean { "닫기" } else { "Close" })
                    .clicked()
                {
                    self.csv_wizard.open = false;
                }
            });
        });

        if !open {
            self.csv_wizard.open = false;
        }

        if do_import {
            let full_res =
                csv_mapper::generate_triples(&self.csv_wizard.table, &self.csv_wizard.config);
            let mut new_adds = Vec::new();
            for (s, p, o) in full_res.triples {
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
                    new_adds.push((s, p, o));
                }
            }
            let added_n = new_adds.len();
            self.manager.apply_changes(Vec::new(), new_adds);
            self.dl_index_revision = u64::MAX;
            self.csv_wizard.open = false;

            let msg = if is_korean {
                format!(
                    "CSV/TSV 임포트 완료: 개체 {}개, 신규 트리플 {}개 추가됨 (⌘/Ctrl+Z 실행 취소 가능)",
                    full_res.individuals_created, added_n
                )
            } else {
                format!(
                    "CSV/TSV import complete: {} individual(s), {} new triple(s) added (Undoable)",
                    full_res.individuals_created, added_n
                )
            };
            self.notify(msg);
        }
    }
}
