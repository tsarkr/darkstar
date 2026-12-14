//! CSV / TSV to RDF bulk mapping engine for Darkstar.
//!
//! Parses RFC-4180 CSV / TSV / semicolon-separated tables, auto-detects delimiters and column
//! datatypes, and generates mutation-safe Darkstar RDF triples (`(s, p, o)`) ready for
//! single-batch Undoable insertion via `DarkstarManager::apply_changes`.

use std::collections::HashSet;

use crate::vocab::{
    OWL_CLASS, OWL_DATATYPE_PROPERTY, OWL_NAMED_INDIVIDUAL, OWL_OBJECT_PROPERTY, RDF_TYPE,
    RDFS_LABEL, STANDARD_PREFIXES, XSD, XSD_STRING,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CsvDelimiter {
    Comma,
    Tab,
    Semicolon,
}

impl CsvDelimiter {
    pub fn byte(&self) -> u8 {
        match self {
            CsvDelimiter::Comma => b',',
            CsvDelimiter::Tab => b'\t',
            CsvDelimiter::Semicolon => b';',
        }
    }

    pub fn char(&self) -> char {
        self.byte() as char
    }

    pub fn label(&self, is_korean: bool) -> &'static str {
        match (self, is_korean) {
            (CsvDelimiter::Comma, true) => "쉼표 (,)",
            (CsvDelimiter::Comma, false) => "Comma (,)",
            (CsvDelimiter::Tab, true) => "탭 (TSV)",
            (CsvDelimiter::Tab, false) => "Tab (TSV)",
            (CsvDelimiter::Semicolon, true) => "세미콜론 (;)",
            (CsvDelimiter::Semicolon, false) => "Semicolon (;)",
        }
    }

    pub fn detect(sample: &str) -> Self {
        let first_line = sample
            .trim_start_matches('\u{feff}')
            .lines()
            .find(|l| !l.trim().is_empty())
            .unwrap_or("");
        let tabs = first_line.matches('\t').count();
        let commas = first_line.matches(',').count();
        let semis = first_line.matches(';').count();
        if tabs > commas && tabs >= semis && tabs > 0 {
            CsvDelimiter::Tab
        } else if semis > commas && semis > 0 {
            CsvDelimiter::Semicolon
        } else {
            CsvDelimiter::Comma
        }
    }
}

#[derive(Debug, Clone)]
pub struct ParsedTable {
    pub headers: Vec<String>,
    pub rows: Vec<Vec<String>>,
}

/// Parses RFC-4180 CSV/TSV text (supports quoted fields, `""` escapes, and embedded newlines).
pub fn parse_delimited_table(text: &str, delimiter: CsvDelimiter, has_header: bool) -> ParsedTable {
    let clean = text.trim_start_matches('\u{feff}');
    let sep = delimiter.char();
    let mut raw_rows: Vec<Vec<String>> = Vec::new();
    let mut curr_row: Vec<String> = Vec::new();
    let mut curr_cell = String::new();
    let mut in_quotes = false;

    let mut chars = clean.chars().peekable();
    while let Some(c) = chars.next() {
        if in_quotes {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    curr_cell.push('"');
                    chars.next();
                } else {
                    in_quotes = false;
                }
            } else {
                curr_cell.push(c);
            }
            continue;
        }

        match c {
            '"' if curr_cell.trim().is_empty() => {
                curr_cell.clear();
                in_quotes = true;
            }
            d if d == sep => {
                curr_row.push(std::mem::take(&mut curr_cell));
            }
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
                curr_row.push(std::mem::take(&mut curr_cell));
                if curr_row.iter().any(|cell| !cell.trim().is_empty()) {
                    raw_rows.push(std::mem::take(&mut curr_row));
                } else {
                    curr_row.clear();
                }
            }
            '\n' => {
                curr_row.push(std::mem::take(&mut curr_cell));
                if curr_row.iter().any(|cell| !cell.trim().is_empty()) {
                    raw_rows.push(std::mem::take(&mut curr_row));
                } else {
                    curr_row.clear();
                }
            }
            _ => curr_cell.push(c),
        }
    }

    if !curr_cell.is_empty() || !curr_row.is_empty() {
        curr_row.push(curr_cell);
        if curr_row.iter().any(|cell| !cell.trim().is_empty()) {
            raw_rows.push(curr_row);
        }
    }

    if raw_rows.is_empty() {
        return ParsedTable {
            headers: Vec::new(),
            rows: Vec::new(),
        };
    }

    let max_cols = raw_rows.iter().map(|r| r.len()).max().unwrap_or(0);
    let headers = if has_header {
        let mut h = raw_rows.remove(0);
        for idx in 0..max_cols {
            if idx >= h.len() || h[idx].trim().is_empty() {
                let fallback = format!("col_{}", idx + 1);
                if idx >= h.len() {
                    h.push(fallback);
                } else {
                    h[idx] = fallback;
                }
            } else {
                h[idx] = h[idx].trim().to_string();
            }
        }
        h
    } else {
        (0..max_cols).map(|i| format!("col_{}", i + 1)).collect()
    };

    ParsedTable {
        headers,
        rows: raw_rows,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColumnTargetKind {
    LiteralString,
    LiteralLang,
    LiteralInteger,
    LiteralDecimal,
    LiteralBoolean,
    LiteralDate,
    ObjectIri,
}

impl ColumnTargetKind {
    pub const ALL: &'static [ColumnTargetKind] = &[
        ColumnTargetKind::LiteralString,
        ColumnTargetKind::LiteralLang,
        ColumnTargetKind::LiteralInteger,
        ColumnTargetKind::LiteralDecimal,
        ColumnTargetKind::LiteralBoolean,
        ColumnTargetKind::LiteralDate,
        ColumnTargetKind::ObjectIri,
    ];

    pub fn label(&self, is_korean: bool) -> &'static str {
        match (self, is_korean) {
            (ColumnTargetKind::LiteralString, _) => "xsd:string",
            (ColumnTargetKind::LiteralLang, true) => "다국어 문자열 (@lang)",
            (ColumnTargetKind::LiteralLang, false) => "Lang String (@lang)",
            (ColumnTargetKind::LiteralInteger, _) => "xsd:integer",
            (ColumnTargetKind::LiteralDecimal, _) => "xsd:decimal",
            (ColumnTargetKind::LiteralBoolean, _) => "xsd:boolean",
            (ColumnTargetKind::LiteralDate, _) => "xsd:date",
            (ColumnTargetKind::ObjectIri, true) => "객체 참조 (Object IRI)",
            (ColumnTargetKind::ObjectIri, false) => "Object IRI",
        }
    }
}

#[derive(Debug, Clone)]
pub struct ColumnMapping {
    pub enabled: bool,
    pub column_name: String,
    /// Full IRI or prefixed name (e.g. `rdfs:label`, `hasAge` resolved against base_namespace).
    pub predicate: String,
    pub target_kind: ColumnTargetKind,
    /// Used when `target_kind == LiteralLang` (e.g. `"ko"`, `"en"`).
    pub lang_tag: String,
    /// Optional multi-value split delimiter inside a cell (e.g. `"|"` or `";"`).
    pub split_delimiter: String,
}

#[derive(Debug, Clone)]
pub struct CsvMappingConfig {
    pub base_namespace: String,
    /// Class IRI or local name assigned to every generated individual (empty = only `owl:NamedIndividual`).
    pub target_class: String,
    /// `None` = use row number (`row_1`, `row_2`, …); `Some(col_idx)` = build subject IRI from that column.
    pub id_column: Option<usize>,
    /// Optional prefix prepended to slugified IDs (e.g. `"person_"`).
    pub subject_prefix: String,
    /// Whether to emit `a owl:Class`, `a owl:ObjectProperty` / `owl:DatatypeProperty` declarations.
    pub declare_schema: bool,
    pub columns: Vec<ColumnMapping>,
}

impl CsvMappingConfig {
    /// Builds smart initial column mappings by inspecting headers and sample row values.
    pub fn infer_from_table(table: &ParsedTable, default_base_ns: &str) -> Self {
        let base_ns = ensure_trailing_sep(default_base_ns);

        // Guess ID column if first column looks like `id`, `uri`, `iri`, `code`, `식별자`
        let id_column = table.headers.iter().position(|h| {
            let low = h.trim().to_lowercase();
            matches!(
                low.as_str(),
                "id" | "uri" | "iri" | "key" | "code" | "식별자" | "코드"
            )
        });

        let mut columns = Vec::with_capacity(table.headers.len());
        for (col_idx, header) in table.headers.iter().enumerate() {
            let low = header.trim().to_lowercase();
            let is_id_col = id_column == Some(col_idx);

            let is_label = matches!(
                low.as_str(),
                "label" | "name" | "title" | "이름" | "라벨" | "명칭" | "제목"
            );

            // Inspect up to 25 non-empty sample values in this column
            let samples: Vec<&str> = table
                .rows
                .iter()
                .filter_map(|r| r.get(col_idx).map(|s| s.trim()).filter(|s| !s.is_empty()))
                .take(25)
                .collect();

            let target_kind = if samples.is_empty() {
                ColumnTargetKind::LiteralString
            } else if samples
                .iter()
                .all(|s| s.starts_with("http://") || s.starts_with("https://") || s.starts_with("urn:"))
            {
                ColumnTargetKind::ObjectIri
            } else if samples.iter().all(|s| s.parse::<i64>().is_ok()) && !is_id_col {
                ColumnTargetKind::LiteralInteger
            } else if samples
                .iter()
                .all(|s| s.parse::<f64>().is_ok() && s.contains('.'))
            {
                ColumnTargetKind::LiteralDecimal
            } else if samples
                .iter()
                .all(|s| matches!(s.to_ascii_lowercase().as_str(), "true" | "false"))
            {
                ColumnTargetKind::LiteralBoolean
            } else if samples.iter().all(|s| looks_like_iso_date(s)) {
                ColumnTargetKind::LiteralDate
            } else {
                ColumnTargetKind::LiteralString
            };

            let predicate = if is_label {
                "rdfs:label".to_string()
            } else {
                sanitize_identifier(header)
            };

            columns.push(ColumnMapping {
                enabled: !is_id_col,
                column_name: header.clone(),
                predicate,
                target_kind,
                lang_tag: "ko".to_string(),
                split_delimiter: String::new(),
            });
        }

        Self {
            base_namespace: base_ns,
            target_class: "ImportedRecord".to_string(),
            id_column,
            subject_prefix: String::new(),
            declare_schema: true,
            columns,
        }
    }
}

fn looks_like_iso_date(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 10
        && b[4] == b'-'
        && b[7] == b'-'
        && b[0..4].iter().all(|c| c.is_ascii_digit())
        && b[5..7].iter().all(|c| c.is_ascii_digit())
        && b[8..10].iter().all(|c| c.is_ascii_digit())
}

fn ensure_trailing_sep(ns: &str) -> String {
    let t = ns.trim();
    if t.is_empty() {
        "http://example.org/data/".to_string()
    } else if t.ends_with('/') || t.ends_with('#') {
        t.to_string()
    } else {
        format!("{}/", t)
    }
}

fn sanitize_identifier(raw: &str) -> String {
    let mut out = String::new();
    let mut prev_underscore = false;
    for c in raw.trim().chars() {
        if c.is_alphanumeric() || c == '_' || c == '-' {
            out.push(c);
            prev_underscore = false;
        } else if !prev_underscore && !out.is_empty() {
            out.push('_');
            prev_underscore = true;
        }
    }
    let trimmed = out.trim_matches('_').to_string();
    if trimmed.is_empty() {
        "prop".to_string()
    } else {
        trimmed
    }
}

fn resolve_user_iri(token: &str, base_ns: &str) -> String {
    let t = token.trim();
    if let Some(inner) = t.strip_prefix('<').and_then(|s| s.strip_suffix('>')) {
        return inner.to_string();
    }
    if t.starts_with("http://") || t.starts_with("https://") || t.starts_with("urn:") {
        return t.to_string();
    }
    if let Some((pfx, local)) = t.split_once(':') {
        for (std_pfx, std_ns) in STANDARD_PREFIXES {
            if pfx == *std_pfx {
                return format!("{}{}", std_ns, local);
            }
        }
    }
    format!("{}{}", base_ns, sanitize_identifier(t))
}

#[derive(Debug, Clone)]
pub struct CsvMappingResult {
    /// Mutation-safe `(s, p, o)` Darkstar term strings ready for `DarkstarManager::apply_changes`.
    pub triples: Vec<(String, String, String)>,
    pub individuals_created: usize,
    pub skipped_empty_cells: usize,
}

/// Generates all RDF triples from `table` according to `config`.
pub fn generate_triples(table: &ParsedTable, config: &CsvMappingConfig) -> CsvMappingResult {
    let base_ns = ensure_trailing_sep(&config.base_namespace);
    let mut triples: Vec<(String, String, String)> = Vec::new();
    let mut seen: HashSet<(String, String, String)> = HashSet::new();
    let mut individuals = HashSet::new();
    let mut skipped_empty_cells = 0usize;

    let mut push_unique = |s: String, p: String, o: String| {
        let key = (s, p, o);
        if seen.insert(key.clone()) {
            triples.push(key);
        }
    };

    let target_class_iri = if config.target_class.trim().is_empty() {
        None
    } else {
        Some(resolve_user_iri(&config.target_class, &base_ns))
    };

    // Optional schema declarations
    if config.declare_schema {
        if let Some(cls) = &target_class_iri {
            push_unique(
                format!("i:{}", cls),
                format!("i:{}", RDF_TYPE),
                format!("i:{}", OWL_CLASS),
            );
        }
        for col in &config.columns {
            if !col.enabled || col.predicate.trim().is_empty() {
                continue;
            }
            let p_iri = resolve_user_iri(&col.predicate, &base_ns);
            if p_iri == RDFS_LABEL || p_iri == RDF_TYPE {
                continue;
            }
            let prop_type = if col.target_kind == ColumnTargetKind::ObjectIri {
                OWL_OBJECT_PROPERTY
            } else {
                OWL_DATATYPE_PROPERTY
            };
            push_unique(
                format!("i:{}", p_iri),
                format!("i:{}", RDF_TYPE),
                format!("i:{}", prop_type),
            );
        }
    }

    for (row_idx, row) in table.rows.iter().enumerate() {
        // Resolve subject IRI
        let subj_iri = match config.id_column.and_then(|c| row.get(c)).map(|s| s.trim()) {
            Some(id_val) if !id_val.is_empty() => {
                if id_val.starts_with("http://")
                    || id_val.starts_with("https://")
                    || id_val.starts_with("urn:")
                {
                    id_val.to_string()
                } else {
                    format!(
                        "{}{}{}",
                        base_ns,
                        config.subject_prefix.trim(),
                        sanitize_identifier(id_val)
                    )
                }
            }
            _ => format!(
                "{}{}row_{}",
                base_ns,
                if config.subject_prefix.trim().is_empty() {
                    ""
                } else {
                    config.subject_prefix.trim()
                },
                row_idx + 1
            ),
        };

        let subj_term = format!("i:{}", subj_iri);
        individuals.insert(subj_term.clone());

        push_unique(
            subj_term.clone(),
            format!("i:{}", RDF_TYPE),
            format!("i:{}", OWL_NAMED_INDIVIDUAL),
        );
        if let Some(cls) = &target_class_iri {
            push_unique(
                subj_term.clone(),
                format!("i:{}", RDF_TYPE),
                format!("i:{}", cls),
            );
        }

        for (col_idx, col_map) in config.columns.iter().enumerate() {
            if !col_map.enabled || col_map.predicate.trim().is_empty() {
                continue;
            }
            let Some(raw_cell) = row.get(col_idx) else {
                continue;
            };
            let trimmed = raw_cell.trim();
            if trimmed.is_empty() {
                skipped_empty_cells += 1;
                continue;
            }

            let pred_iri = resolve_user_iri(&col_map.predicate, &base_ns);
            let pred_term = format!("i:{}", pred_iri);

            let values: Vec<&str> = if col_map.split_delimiter.is_empty() {
                vec![trimmed]
            } else {
                trimmed
                    .split(&col_map.split_delimiter)
                    .map(|s| s.trim())
                    .filter(|s| !s.is_empty())
                    .collect()
            };

            for val in values {
                let obj_term = match col_map.target_kind {
                    ColumnTargetKind::ObjectIri => {
                        let target_iri = if val.starts_with("http://")
                            || val.starts_with("https://")
                            || val.starts_with("urn:")
                        {
                            val.to_string()
                        } else {
                            resolve_user_iri(val, &base_ns)
                        };
                        format!("i:{}", target_iri)
                    }
                    ColumnTargetKind::LiteralLang => {
                        let lang = col_map.lang_tag.trim();
                        if lang.is_empty() {
                            safe_string_literal(val)
                        } else {
                            format!("l:{}@{}", val, lang)
                        }
                    }
                    ColumnTargetKind::LiteralString => safe_string_literal(val),
                    ColumnTargetKind::LiteralInteger => {
                        if val.parse::<i128>().is_ok() {
                            format!("l:{}^^{}integer", val, XSD)
                        } else {
                            safe_string_literal(val)
                        }
                    }
                    ColumnTargetKind::LiteralDecimal => {
                        if val.parse::<f64>().is_ok() {
                            format!("l:{}^^{}decimal", val, XSD)
                        } else {
                            safe_string_literal(val)
                        }
                    }
                    ColumnTargetKind::LiteralBoolean => {
                        let low = val.to_ascii_lowercase();
                        let norm = match low.as_str() {
                            "true" | "1" | "yes" | "y" => Some("true"),
                            "false" | "0" | "no" | "n" => Some("false"),
                            _ => None,
                        };
                        if let Some(b) = norm {
                            format!("l:{}^^{}boolean", b, XSD)
                        } else {
                            safe_string_literal(val)
                        }
                    }
                    ColumnTargetKind::LiteralDate => {
                        format!("l:{}^^{}date", val, XSD)
                    }
                };

                push_unique(subj_term.clone(), pred_term.clone(), obj_term);
            }
        }
    }

    CsvMappingResult {
        triples,
        individuals_created: individuals.len(),
        skipped_empty_cells,
    }
}

fn safe_string_literal(val: &str) -> String {
    if val.contains('@') || val.contains("^^") {
        format!("l:{}^^{}", val, XSD_STRING)
    } else {
        format!("l:{}", val)
    }
}

/// Renders a readable Turtle snippet preview of the first `max_triples` generated triples.
pub fn preview_turtle(triples: &[(String, String, String)], max_triples: usize) -> String {
    let mut out = String::new();
    for (s, p, o) in triples.iter().take(max_triples) {
        let fmt_t = |t: &str| -> String {
            if let Some(iri) = t.strip_prefix("i:") {
                format!("<{}>", iri)
            } else if let Some(lit) = t.strip_prefix("l:") {
                if let Some(idx) = lit.rfind("^^") {
                    format!("\"{}\"^^<{}>", &lit[..idx], &lit[idx + 2..])
                } else if let Some(idx) = lit.rfind('@') {
                    format!("\"{}\"@{}", &lit[..idx], &lit[idx + 1..])
                } else {
                    format!("\"{}\"", lit)
                }
            } else {
                t.to_string()
            }
        };
        out.push_str(&format!("{} {} {} .\n", fmt_t(s), fmt_t(p), fmt_t(o)));
    }
    if triples.len() > max_triples {
        out.push_str(&format!("# … (+{} more triples)\n", triples.len() - max_triples));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_quoted_csv_infers_types_and_splits_multivalues() {
        let csv = "\
id,name,age,email,tags
u1,\"홍길동, 의적\",25,hong@example.org,영웅;소설
u2,이순신,47,yi@Joseon.kr,장군;영웅
";
        assert_eq!(CsvDelimiter::detect(csv), CsvDelimiter::Comma);
        let table = parse_delimited_table(csv, CsvDelimiter::Comma, true);
        assert_eq!(table.headers, vec!["id", "name", "age", "email", "tags"]);
        assert_eq!(table.rows.len(), 2);
        assert_eq!(table.rows[0][1], "홍길동, 의적");

        let mut cfg = CsvMappingConfig::infer_from_table(&table, "http://example.org/users/");
        cfg.target_class = "Hero".to_string();
        // Verify smart inference: id_column = Some(0), name -> rdfs:label, age -> LiteralInteger
        assert_eq!(cfg.id_column, Some(0));
        assert!(!cfg.columns[0].enabled); // id column disabled as property by default
        assert_eq!(cfg.columns[1].predicate, "rdfs:label");
        assert_eq!(cfg.columns[2].target_kind, ColumnTargetKind::LiteralInteger);

        // Configure tags column as multi-value Object IRI split by `;`
        cfg.columns[4].target_kind = ColumnTargetKind::ObjectIri;
        cfg.columns[4].split_delimiter = ";".to_string();

        let res = generate_triples(&table, &cfg);
        assert_eq!(res.individuals_created, 2);

        // Verify email containing '@' is safely encoded with explicit xsd:string datatype
        assert!(res.triples.iter().any(|(s, p, o)| {
            s == "i:http://example.org/users/u1"
                && p == "i:http://example.org/users/email"
                && o == "l:hong@example.org^^http://www.w3.org/2001/XMLSchema#string"
        }));

        // Verify multi-value Object IRI generation
        assert!(res.triples.iter().any(|(s, p, o)| {
            s == "i:http://example.org/users/u1"
                && p == "i:http://example.org/users/tags"
                && o == "i:http://example.org/users/영웅"
        }));
    }
}
