//! Semantic Ontology Diff & Merge engine for Darkstar.
//!
//! Compares a baseline ontology (Disk saved version, Git `HEAD`, or any external `.ttl`/`.owl`/`.rdf`/`.nt` file)
//! against the active ontology in memory:
//! - Canonicalizes blank-node structures (OWL restrictions, `intersectionOf`/`unionOf` lists, anonymous nodes)
//!   so re-serialized files with different `_:bnode` IDs produce ZERO false-positive diffs.
//! - Categorizes changes into Schema/Axioms, Individuals, Annotations, and Inferred Reasoning Impact.
//! - Tracks backing triples for each semantic change so individual axioms can be reverted or cherry-picked
//!   into the active ontology as undoable `DarkstarManager::apply_changes` operations.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

use sophia::api::prelude::*;
use sophia::inmem::graph::FastGraph;

use crate::core::io::{self, OntologyFormat};
use crate::core::owl_edit::{self, EntityKind};
use crate::core::settings::ReasonerRules;
use crate::memory::EngineMemory;
use crate::query::dlquery::DlIndex;
use crate::query::sparql::sophia_term_to_mutation_str;
use crate::rules::engine::InferenceEngine;
use crate::rules::extract_str;
use crate::vocab::{
    OWL, OWL_ANNOTATION_PROPERTY, OWL_CLASS, OWL_DATATYPE_PROPERTY, OWL_OBJECT_PROPERTY, RDF,
    RDF_FIRST, RDF_NIL, RDF_PROPERTY, RDF_REST, RDF_TYPE, RDFS, RDFS_CLASS, RDFS_DOMAIN,
    RDFS_LABEL, RDFS_RANGE, RDFS_SUBCLASS_OF, RDFS_SUBPROPERTY_OF, SHACL,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DiffKind {
    Removed,
    Added,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DiffCategory {
    Schema,
    Individual,
    Annotation,
    Inferred,
}

impl DiffCategory {
    pub fn label(&self, is_korean: bool) -> &'static str {
        match (self, is_korean) {
            (DiffCategory::Schema, true) => "스키마/공리",
            (DiffCategory::Schema, false) => "Schema",
            (DiffCategory::Individual, true) => "개체",
            (DiffCategory::Individual, false) => "Individual",
            (DiffCategory::Annotation, true) => "주석/라벨",
            (DiffCategory::Annotation, false) => "Annotation",
            (DiffCategory::Inferred, true) => "추론 영향",
            (DiffCategory::Inferred, false) => "Inferred",
        }
    }
}

#[derive(Debug, Clone)]
pub struct DiffEntry {
    pub kind: DiffKind,
    pub category: DiffCategory,
    /// Root subject Darkstar term (`i:...` or `b:...`).
    pub subject: String,
    /// Predicate Darkstar term (`i:...`).
    pub predicate: String,
    /// Object Darkstar term (`i:...`, `l:...`, or `b:...`).
    pub object: String,
    /// Human-readable object expression (e.g. Manchester `hasParent some Person` for blank-node restrictions).
    pub object_rendered: Option<String>,
    /// All concrete RDF triples (`[s, p, o]` mutation-safe strings) backing this semantic axiom.
    /// Empty for `DiffCategory::Inferred` entries (since inferred triples cannot be asserted/removed directly).
    pub backing_triples: Vec<[String; 3]>,
}

#[derive(Debug, Clone, Default)]
pub struct EntityDiffSummary {
    pub added_classes: Vec<String>,
    pub removed_classes: Vec<String>,
    pub added_properties: Vec<String>,
    pub removed_properties: Vec<String>,
    pub added_individuals: Vec<String>,
    pub removed_individuals: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct SemanticDiffReport {
    pub baseline_label: String,
    pub target_label: String,
    pub entries: Vec<DiffEntry>,
    pub entity_summary: EntityDiffSummary,
    pub asserted_added: usize,
    pub asserted_removed: usize,
    pub inferred_added: usize,
    pub inferred_removed: usize,
    pub baseline_consistent: bool,
    pub target_consistent: bool,
    pub elapsed: Duration,
}

impl SemanticDiffReport {
    pub fn is_identical(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn to_markdown(&self, is_korean: bool) -> String {
        let mut md = String::new();
        if is_korean {
            md.push_str(&format!(
                "# 온톨로지 의미론적 Diff 리포트\n\n- **기준(Baseline)**: `{}`\n- **비교 대상(Target)**: `{}`\n",
                self.baseline_label, self.target_label
            ));
            md.push_str(&format!(
                "- **명시적 공리 변화**: `+{} 추가` / `-{} 삭제`\n",
                self.asserted_added, self.asserted_removed
            ));
            md.push_str(&format!(
                "- **추론 결과 변화**: `+{} 신규 도출` / `-{} 소멸`\n",
                self.inferred_added, self.inferred_removed
            ));
            md.push_str(&format!(
                "- **일관성(Consistency)**: `{}` → `{}`\n\n",
                if self.baseline_consistent { "정상" } else { "모순" },
                if self.target_consistent { "정상" } else { "모순" },
            ));
        } else {
            md.push_str(&format!(
                "# Semantic Ontology Diff Report\n\n- **Baseline**: `{}`\n- **Target**: `{}`\n",
                self.baseline_label, self.target_label
            ));
            md.push_str(&format!(
                "- **Asserted Axioms**: `+{} added` / `-{} removed`\n",
                self.asserted_added, self.asserted_removed
            ));
            md.push_str(&format!(
                "- **Inferred Triples**: `+{} newly inferred` / `-{} lost`\n",
                self.inferred_added, self.inferred_removed
            ));
            md.push_str(&format!(
                "- **Consistency**: `{}` → `{}`\n\n",
                if self.baseline_consistent { "Consistent" } else { "Inconsistent" },
                if self.target_consistent { "Consistent" } else { "Inconsistent" },
            ));
        }

        let s = &self.entity_summary;
        if !s.added_classes.is_empty()
            || !s.removed_classes.is_empty()
            || !s.added_properties.is_empty()
            || !s.removed_properties.is_empty()
            || !s.added_individuals.is_empty()
            || !s.removed_individuals.is_empty()
        {
            md.push_str(if is_korean {
                "## 엔티티 요약\n\n"
            } else {
                "## Entity Summary\n\n"
            });
            md.push_str(&format!(
                "- Classes: `+{}` / `-{}`\n- Properties: `+{}` / `-{}`\n- Individuals: `+{}` / `-{}`\n\n",
                s.added_classes.len(),
                s.removed_classes.len(),
                s.added_properties.len(),
                s.removed_properties.len(),
                s.added_individuals.len(),
                s.removed_individuals.len(),
            ));
        }

        md.push_str("| Change | Category | Subject | Predicate | Object |\n");
        md.push_str("| :--- | :--- | :--- | :--- | :--- |\n");
        for e in self.entries.iter().take(1000) {
            let sign = match e.kind {
                DiffKind::Added => "+ ADD",
                DiffKind::Removed => "- DEL",
            };
            let obj_disp = e
                .object_rendered
                .as_deref()
                .map(|s| s.to_string())
                .unwrap_or_else(|| short_term(&e.object));
            md.push_str(&format!(
                "| `{}` | {} | `{}` | `{}` | `{}` |\n",
                sign,
                e.category.label(is_korean),
                short_term(&e.subject).replace('|', "\\|"),
                short_term(&e.predicate).replace('|', "\\|"),
                obj_disp.replace('|', "\\|"),
            ));
        }
        if self.entries.len() > 1000 {
            md.push_str(&format!("\n_… (+{} more entries)_\n", self.entries.len() - 1000));
        }
        md
    }
}

fn short_term(t: &str) -> String {
    if let Some(iri) = t.strip_prefix("i:") {
        crate::shacl::short_iri(iri)
    } else if let Some(b) = t.strip_prefix("b:") {
        format!("_:{}", b)
    } else if let Some(l) = t.strip_prefix("l:") {
        format!("\"{}\"", l)
    } else {
        t.to_string()
    }
}

// ---------------------------------------------------------------------------
// Baseline Loaders (Disk Saved File / Git HEAD / External File)
// ---------------------------------------------------------------------------

pub fn load_graph_from_file(path: &Path) -> Result<(String, FastGraph), String> {
    let content = std::fs::read_to_string(path)
        .map_err(|e| format!("파일을 읽을 수 없습니다 ({}): {}", path.display(), e))?;
    let format = OntologyFormat::detect(Some(path), &content)?;
    let base = io::file_iri(path);
    let mut g = FastGraph::new();
    io::parse_into(&mut g, &content, format, base)
        .map_err(|e| format!("온톨로지 파싱 실패 ({}): {}", path.display(), e))?;
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| path.display().to_string());
    Ok((name, g))
}

pub fn load_graph_from_git_head(active_file: &Path) -> Result<(String, FastGraph), String> {
    let abs = std::fs::canonicalize(active_file).unwrap_or_else(|_| active_file.to_path_buf());
    let parent_dir = abs.parent().unwrap_or_else(|| Path::new("."));

    let toplevel_out = Command::new("git")
        .arg("-C")
        .arg(parent_dir)
        .args(["rev-parse", "--show-toplevel"])
        .output()
        .map_err(|e| format!("git 실행 실패 (Failed to invoke git): {}", e))?;

    if !toplevel_out.status.success() {
        return Err(
            "현재 파일이 Git 저장소 안에 있지 않습니다. (Current file is not inside a Git repository.)"
                .to_string(),
        );
    }

    let repo_root_str = String::from_utf8_lossy(&toplevel_out.stdout).trim().to_string();
    let repo_root =
        std::fs::canonicalize(&repo_root_str).unwrap_or_else(|_| std::path::PathBuf::from(&repo_root_str));

    let rel_path = abs.strip_prefix(&repo_root).map_err(|_| {
        "Git 저장소 루트 대비 상대 경로를 계산할 수 없습니다. (Could not compute path relative to Git root.)"
            .to_string()
    })?;
    let rel_slash = rel_path.to_string_lossy().replace('\\', "/");
    let git_spec = format!("HEAD:{}", rel_slash);

    let show_out = Command::new("git")
        .arg("-C")
        .arg(&repo_root)
        .args(["show", &git_spec])
        .output()
        .map_err(|e| format!("git show 실행 실패: {}", e))?;

    if !show_out.status.success() {
        let stderr = String::from_utf8_lossy(&show_out.stderr);
        return Err(format!(
            "Git HEAD에서 '{}' 파일을 찾을 수 없습니다 (아직 커밋되지 않은 새 파일일 수 있습니다): {}",
            rel_slash,
            stderr.trim()
        ));
    }

    let content = String::from_utf8(show_out.stdout)
        .map_err(|e| format!("Git HEAD 파일이 UTF-8 텍스트가 아닙니다: {}", e))?;
    let format = OntologyFormat::detect(Some(&abs), &content)?;
    let base = io::file_iri(&abs);
    let mut g = FastGraph::new();
    io::parse_into(&mut g, &content, format, base)
        .map_err(|e| format!("Git HEAD 온톨로지 파싱 오류: {}", e))?;

    Ok((format!("HEAD:{}", rel_slash), g))
}

// ---------------------------------------------------------------------------
// Blank-Node Structural Canonicalization & Axiom Extraction
// ---------------------------------------------------------------------------

struct CanonicalAxiom {
    subject: String,
    predicate: String,
    object: String,
    object_rendered: Option<String>,
    category: DiffCategory,
    backing_triples: Vec<[String; 3]>,
}

struct GraphIndex {
    /// outgoing map: `term_str -> Vec<(pred_str, obj_str, [mut_s, mut_p, mut_o])>`
    outgoing: HashMap<String, Vec<(String, String, [String; 3])>>,
    /// incoming reference count for blank nodes
    bnode_in_degree: HashMap<String, usize>,
    annotation_props: HashSet<String>,
    schema_entities: HashSet<String>,
}

impl GraphIndex {
    fn build(g: &FastGraph) -> Self {
        let mut outgoing: HashMap<String, Vec<(String, String, [String; 3])>> = HashMap::new();
        let mut bnode_in_degree: HashMap<String, usize> = HashMap::new();
        let mut annotation_props: HashSet<String> = HashSet::new();
        let mut schema_entities: HashSet<String> = HashSet::new();

        for (_, iri) in owl_edit::COMMON_ANNOTATIONS {
            annotation_props.insert(format!("i:{}", iri));
        }
        annotation_props.insert(format!("i:{}", RDFS_LABEL));

        let rdf_type_str = format!("i:{}", RDF_TYPE);
        let ann_prop_type = format!("i:{}", OWL_ANNOTATION_PROPERTY);

        for t in g.triples().flatten() {
            let s = extract_str(&t.s());
            let p = extract_str(&t.p());
            let o = extract_str(&t.o());

            let mut_triple = [
                sophia_term_to_mutation_str(&t.s()),
                sophia_term_to_mutation_str(&t.p()),
                sophia_term_to_mutation_str(&t.o()),
            ];

            if o.starts_with("b:") {
                *bnode_in_degree.entry(o.clone()).or_insert(0) += 1;
            }
            if p == rdf_type_str {
                if o == ann_prop_type {
                    annotation_props.insert(s.clone());
                }
                if let Some(o_iri) = o.strip_prefix("i:") {
                    if crate::vocab::META_TYPES.contains(&o_iri) {
                        schema_entities.insert(s.clone());
                    }
                }
            }
            if matches!(
                p.strip_prefix("i:"),
                Some(
                    RDFS_SUBCLASS_OF
                        | RDFS_SUBPROPERTY_OF
                        | RDFS_DOMAIN
                        | RDFS_RANGE
                )
            ) {
                schema_entities.insert(s.clone());
            }

            outgoing
                .entry(s)
                .or_default()
                .push((p, o, mut_triple));
        }

        Self {
            outgoing,
            bnode_in_degree,
            annotation_props,
            schema_entities,
        }
    }

    fn canonical_term_sig(&self, term: &str, visited: &mut HashSet<String>, depth: usize) -> String {
        if !term.starts_with("b:") || depth > 10 {
            return term.to_string();
        }
        if !visited.insert(term.to_string()) {
            return "b:<cycle>".to_string();
        }

        let result = if let Some(edges) = self.outgoing.get(term) {
            // Check RDF list (`rdf:first` / `rdf:rest`) for order-preserving canonical signature
            let rdf_first = format!("i:{}", RDF_FIRST);
            let rdf_rest = format!("i:{}", RDF_REST);
            let first = edges.iter().find(|(p, _, _)| *p == rdf_first).map(|(_, o, _)| o);
            let rest = edges.iter().find(|(p, _, _)| *p == rdf_rest).map(|(_, o, _)| o);
            if let (Some(f), Some(r)) = (first, rest) {
                let f_sig = self.canonical_term_sig(f, visited, depth + 1);
                let r_sig = if r.as_str() == format!("i:{}", RDF_NIL) {
                    "nil".to_string()
                } else {
                    self.canonical_term_sig(r, visited, depth + 1)
                };
                format!("list({}, {})", f_sig, r_sig)
            } else {
                let mut parts: Vec<String> = edges
                    .iter()
                    .map(|(p, o, _)| {
                        format!(
                            "{}={}",
                            p,
                            self.canonical_term_sig(o, visited, depth + 1)
                        )
                    })
                    .collect();
                parts.sort_unstable();
                format!("bnode{{{}}}", parts.join(";"))
            }
        } else {
            "bnode{}".to_string()
        };

        visited.remove(term);
        result
    }

    fn collect_bnode_tree(
        &self,
        root_bnode: &str,
        seen: &mut HashSet<String>,
        out: &mut Vec<[String; 3]>,
    ) {
        if !root_bnode.starts_with("b:") || !seen.insert(root_bnode.to_string()) {
            return;
        }
        if let Some(edges) = self.outgoing.get(root_bnode) {
            for (_, o, mut_t) in edges {
                out.push(mut_t.clone());
                if o.starts_with("b:") && self.bnode_in_degree.get(o).copied().unwrap_or(0) <= 1 {
                    self.collect_bnode_tree(o, seen, out);
                }
            }
        }
    }

    fn render_bnode_human(&self, g: &FastGraph, bnode: &str, dl_idx: Option<&DlIndex>) -> String {
        let owl_rendered = owl_edit::render(g, bnode, dl_idx);
        if !owl_rendered.starts_with("b:") && !owl_rendered.starts_with("_:") {
            return owl_rendered;
        }
        // Fallback: compact inline blank-node summary `[ p1 o1 ; p2 o2 ]`
        if let Some(edges) = self.outgoing.get(bnode) {
            let mut pairs: Vec<String> = edges
                .iter()
                .take(5)
                .map(|(p, o, _)| format!("{} {}", short_term(p), short_term(o)))
                .collect();
            if edges.len() > 5 {
                pairs.push("…".to_string());
            }
            format!("[ {} ]", pairs.join(" ; "))
        } else {
            short_term(bnode)
        }
    }

    fn classify_triple(&self, s: &str, p: &str, o: &str) -> DiffCategory {
        if self.annotation_props.contains(p) {
            return DiffCategory::Annotation;
        }
        let p_iri = p.strip_prefix("i:").unwrap_or(p);
        if p_iri == RDF_TYPE {
            if let Some(o_iri) = o.strip_prefix("i:") {
                if crate::vocab::META_TYPES.contains(&o_iri) || o_iri.starts_with(SHACL) {
                    return DiffCategory::Schema;
                }
            }
            return DiffCategory::Individual;
        }
        if p_iri.starts_with(RDFS) || p_iri.starts_with(OWL) || p_iri.starts_with(SHACL) {
            return DiffCategory::Schema;
        }
        if self.schema_entities.contains(s) {
            return DiffCategory::Schema;
        }
        DiffCategory::Individual
    }
}

fn extract_canonical_axioms(
    g: &FastGraph,
    dl_idx: Option<&DlIndex>,
) -> BTreeMap<String, CanonicalAxiom> {
    let idx = GraphIndex::build(g);
    let mut map = BTreeMap::new();

    for (s, edges) in &idx.outgoing {
        // Skip internal blank nodes that belong to an enclosing axiom structure
        if s.starts_with("b:") && idx.bnode_in_degree.get(s).copied().unwrap_or(0) >= 1 {
            continue;
        }

        let s_sig = if s.starts_with("b:") {
            let mut vis = HashSet::new();
            idx.canonical_term_sig(s, &mut vis, 0)
        } else {
            s.clone()
        };

        if s.starts_with("b:") {
            // Root unreferenced blank node (e.g. `[] a owl:AllDisjointClasses ; ...` or anonymous SHACL shape)
            let mut backing = Vec::new();
            let mut seen = HashSet::new();
            idx.collect_bnode_tree(s, &mut seen, &mut backing);
            let rendered = idx.render_bnode_human(g, s, dl_idx);
            let key = format!("ROOT_BNODE::{}", s_sig);
            map.insert(
                key,
                CanonicalAxiom {
                    subject: s.clone(),
                    predicate: "i:http://www.w3.org/1999/02/22-rdf-syntax-ns#type".to_string(),
                    object: s.clone(),
                    object_rendered: Some(rendered),
                    category: DiffCategory::Schema,
                    backing_triples: backing,
                },
            );
            continue;
        }

        for (p, o, root_mut) in edges {
            let mut vis = HashSet::new();
            let o_sig = idx.canonical_term_sig(o, &mut vis, 0);
            let key = format!("{} || {} || {}", s_sig, p, o_sig);

            let mut backing = vec![root_mut.clone()];
            let object_rendered = if o.starts_with("b:") {
                let mut seen = HashSet::new();
                idx.collect_bnode_tree(o, &mut seen, &mut backing);
                Some(idx.render_bnode_human(g, o, dl_idx))
            } else {
                None
            };

            let category = idx.classify_triple(s, p, o);
            map.insert(
                key,
                CanonicalAxiom {
                    subject: s.clone(),
                    predicate: p.clone(),
                    object: o.clone(),
                    object_rendered,
                    category,
                    backing_triples: backing,
                },
            );
        }
    }

    map
}

fn collect_entities_by_kind(g: &FastGraph) -> (BTreeSet<String>, BTreeSet<String>, BTreeSet<String>) {
    let mut classes = BTreeSet::new();
    let mut props = BTreeSet::new();
    let mut indivs = BTreeSet::new();

    let mut candidates = HashSet::new();
    for t in g.triples().flatten() {
        for iri_opt in [t.s().iri(), t.p().iri(), t.o().iri()] {
            if let Some(iri) = iri_opt {
                let s = iri.as_str();
                if !s.starts_with(RDF)
                    && !s.starts_with(RDFS)
                    && !s.starts_with(OWL)
                    && !s.starts_with(SHACL)
                    && !s.starts_with(crate::vocab::XSD)
                {
                    candidates.insert(format!("i:{}", s));
                }
            }
        }
    }

    for uri in candidates {
        match owl_edit::entity_kind(g, &uri) {
            EntityKind::Class => {
                classes.insert(uri);
            }
            EntityKind::ObjectProperty
            | EntityKind::DataProperty
            | EntityKind::AnnotationProperty => {
                props.insert(uri);
            }
            EntityKind::Individual => {
                indivs.insert(uri);
            }
            EntityKind::Datatype | EntityKind::Unknown => {}
        }
    }

    // Double-check explicit declarations that might have no outgoing non-type triples
    let rdf_type = InferenceEngine::make_term(RDF_TYPE);
    for t in g
        .triples_matching(sophia::api::term::matcher::Any, Some(&rdf_type), sophia::api::term::matcher::Any)
        .flatten()
    {
        let s = extract_str(&t.s());
        if !s.starts_with("i:") {
            continue;
        }
        let Some(o_iri_ref) = t.o().iri() else {
            continue;
        };
        let o_iri = o_iri_ref.as_str();
        if o_iri == OWL_CLASS || o_iri == RDFS_CLASS {
            classes.insert(s);
        } else if matches!(
            o_iri,
            OWL_OBJECT_PROPERTY | OWL_DATATYPE_PROPERTY | OWL_ANNOTATION_PROPERTY | RDF_PROPERTY
        ) {
            props.insert(s);
        }
    }

    (classes, props, indivs)
}

/// Remaps any blank node IDs (`b:...`) inside `triples` to fresh unique blank node IDs
/// so cherry-picking/restoring a blank-node axiom from Baseline never collides with existing blank nodes.
pub fn freshen_blank_nodes(triples: &[[String; 3]]) -> Vec<(String, String, String)> {
    let uid = &uuid::Uuid::new_v4().simple().to_string()[..8];
    let mut bmap: HashMap<String, String> = HashMap::new();
    let mut counter = 0usize;

    let mut remap = |term: &str| -> String {
        if let Some(b) = term.strip_prefix("b:") {
            bmap.entry(b.to_string())
                .or_insert_with(|| {
                    counter += 1;
                    format!("b:diff_{}_{}", uid, counter)
                })
                .clone()
        } else {
            term.to_string()
        }
    };

    triples
        .iter()
        .map(|[s, p, o]| (remap(s), remap(p), remap(o)))
        .collect()
}

// ---------------------------------------------------------------------------
// Main Semantic Diff Entry Point
// ---------------------------------------------------------------------------

pub fn compute_semantic_diff(
    baseline_label: String,
    baseline_asserted: &FastGraph,
    target_label: String,
    target_memory: &EngineMemory,
    include_inferred_diff: bool,
    rules_settings: &ReasonerRules,
    target_dl_index: Option<&DlIndex>,
) -> SemanticDiffReport {
    let start = Instant::now();

    let base_dl = DlIndex::build(baseline_asserted);
    let base_axioms = extract_canonical_axioms(baseline_asserted, Some(&base_dl));
    let target_axioms =
        extract_canonical_axioms(&target_memory.asserted_graph, target_dl_index.or(Some(&base_dl)));

    let mut entries = Vec::new();
    let mut asserted_removed = 0usize;
    let mut asserted_added = 0usize;

    for (key, ax) in &base_axioms {
        if !target_axioms.contains_key(key) {
            asserted_removed += 1;
            entries.push(DiffEntry {
                kind: DiffKind::Removed,
                category: ax.category,
                subject: ax.subject.clone(),
                predicate: ax.predicate.clone(),
                object: ax.object.clone(),
                object_rendered: ax.object_rendered.clone(),
                backing_triples: ax.backing_triples.clone(),
            });
        }
    }

    for (key, ax) in &target_axioms {
        if !base_axioms.contains_key(key) {
            asserted_added += 1;
            entries.push(DiffEntry {
                kind: DiffKind::Added,
                category: ax.category,
                subject: ax.subject.clone(),
                predicate: ax.predicate.clone(),
                object: ax.object.clone(),
                object_rendered: ax.object_rendered.clone(),
                backing_triples: ax.backing_triples.clone(),
            });
        }
    }

    // Entity-level summary
    let (b_cls, b_prp, b_ind) = collect_entities_by_kind(baseline_asserted);
    let (t_cls, t_prp, t_ind) = collect_entities_by_kind(&target_memory.asserted_graph);

    let entity_summary = EntityDiffSummary {
        added_classes: t_cls.difference(&b_cls).cloned().collect(),
        removed_classes: b_cls.difference(&t_cls).cloned().collect(),
        added_properties: t_prp.difference(&b_prp).cloned().collect(),
        removed_properties: b_prp.difference(&t_prp).cloned().collect(),
        added_individuals: t_ind.difference(&b_ind).cloned().collect(),
        removed_individuals: b_ind.difference(&t_ind).cloned().collect(),
    };

    // Inferred diff (runs reasoner over baseline_asserted + current imported_graph)
    let mut inferred_added = 0usize;
    let mut inferred_removed = 0usize;
    let mut baseline_consistent = true;

    if include_inferred_diff {
        let mut base_mem = EngineMemory::new();
        base_mem.asserted_graph = baseline_asserted.clone();
        base_mem.imported_graph = target_memory.imported_graph.clone();
        base_mem.custom_rules = target_memory.custom_rules.clone();
        let engine = InferenceEngine::new();
        engine.run_inference(&mut base_mem, rules_settings);
        baseline_consistent = base_mem.is_consistent;

        let collect_non_bnode_inferences = |g: &FastGraph| -> BTreeSet<[String; 3]> {
            let mut set = BTreeSet::new();
            for t in g.triples().flatten() {
                let s = extract_str(&t.s());
                let p = extract_str(&t.p());
                let o = extract_str(&t.o());
                // Skip anonymous blank-node entailments whose IDs are ephemeral across graphs
                if !s.starts_with("b:") && !o.starts_with("b:") {
                    set.insert([s, p, o]);
                }
            }
            set
        };

        let base_inf = collect_non_bnode_inferences(&base_mem.inferred_graph);
        let target_inf = collect_non_bnode_inferences(&target_memory.inferred_graph);

        for [s, p, o] in base_inf.difference(&target_inf) {
            inferred_removed += 1;
            entries.push(DiffEntry {
                kind: DiffKind::Removed,
                category: DiffCategory::Inferred,
                subject: s.clone(),
                predicate: p.clone(),
                object: o.clone(),
                object_rendered: None,
                backing_triples: Vec::new(),
            });
        }
        for [s, p, o] in target_inf.difference(&base_inf) {
            inferred_added += 1;
            entries.push(DiffEntry {
                kind: DiffKind::Added,
                category: DiffCategory::Inferred,
                subject: s.clone(),
                predicate: p.clone(),
                object: o.clone(),
                object_rendered: None,
                backing_triples: Vec::new(),
            });
        }
    }

    // Sort: Schema -> Individual -> Annotation -> Inferred, then Subject -> Kind -> Predicate
    entries.sort_by(|a, b| {
        a.category
            .cmp(&b.category)
            .then_with(|| a.subject.cmp(&b.subject))
            .then_with(|| a.predicate.cmp(&b.predicate))
            .then_with(|| a.kind.cmp(&b.kind))
            .then_with(|| a.object.cmp(&b.object))
    });

    SemanticDiffReport {
        baseline_label,
        target_label,
        entries,
        entity_summary,
        asserted_added,
        asserted_removed,
        inferred_added,
        inferred_removed,
        baseline_consistent,
        target_consistent: target_memory.is_consistent,
        elapsed: start.elapsed(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_ttl(ttl: &str) -> FastGraph {
        let mut g = FastGraph::new();
        io::parse_into(&mut g, ttl, OntologyFormat::Turtle, None).unwrap();
        g
    }

    #[test]
    fn ignores_renumbered_blank_nodes_and_detects_real_axiom_and_inference_diffs() {
        let base_ttl = r#"
            @prefix ex: <http://example.org/> .
            @prefix owl: <http://www.w3.org/2002/07/owl#> .
            @prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .

            ex:Parent a owl:Class ;
                rdfs:subClassOf _:b1 .
            _:b1 a owl:Restriction ;
                owl:onProperty ex:hasChild ;
                owl:someValuesFrom ex:Person .

            ex:Student a owl:Class ;
                rdfs:subClassOf ex:Person ;
                rdfs:label "학생"@ko .

            ex:Alice a ex:Student .
        "#;

        // Target uses completely different blank node ID `_:re_serialized_99` for the SAME restriction,
        // adds `ex:Person rdfs:subClassOf ex:Agent` (which causes a NEW inference `ex:Alice a ex:Agent`!),
        // and updates `ex:Student` label.
        let target_ttl = r#"
            @prefix ex: <http://example.org/> .
            @prefix owl: <http://www.w3.org/2002/07/owl#> .
            @prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .

            ex:Alice a ex:Student .

            ex:Parent a owl:Class ;
                rdfs:subClassOf _:re_serialized_99 .
            _:re_serialized_99 owl:someValuesFrom ex:Person ;
                owl:onProperty ex:hasChild ;
                a owl:Restriction .

            ex:Agent a owl:Class .
            ex:Person rdfs:subClassOf ex:Agent .

            ex:Student a owl:Class ;
                rdfs:subClassOf ex:Person ;
                rdfs:label "재학생"@ko .
        "#;

        let base_g = parse_ttl(base_ttl);
        let mut target_mem = EngineMemory::new();
        target_mem.asserted_graph = parse_ttl(target_ttl);
        let rules = ReasonerRules::default();
        InferenceEngine::new().run_inference(&mut target_mem, &rules);

        let report = compute_semantic_diff(
            "v1.ttl".to_string(),
            &base_g,
            "working".to_string(),
            &target_mem,
            true,
            &rules,
            None,
        );

        // Blank-node restriction on ex:Parent MUST NOT show up as added or removed!
        assert!(
            !report
                .entries
                .iter()
                .any(|e| e.subject == "i:http://example.org/Parent" && e.category == DiffCategory::Schema),
            "Renumbered identical blank-node restriction produced a false diff!"
        );

        // Asserted removed: 1 (`ex:Student rdfs:label "학생"@ko`)
        assert_eq!(report.asserted_removed, 1);
        // Asserted added: 3 (`ex:Agent a owl:Class`, `ex:Person rdfs:subClassOf ex:Agent`, `ex:Student rdfs:label "재학생"@ko`)
        assert_eq!(report.asserted_added, 3);
        assert_eq!(
            report.entity_summary.added_classes,
            vec!["i:http://example.org/Agent".to_string()]
        );

        // Inferred added includes `ex:Alice a ex:Agent` and `ex:Student rdfs:subClassOf ex:Agent`
        assert!(report.inferred_added >= 2);
        assert!(report.entries.iter().any(|e| {
            e.category == DiffCategory::Inferred
                && e.kind == DiffKind::Added
                && e.subject == "i:http://example.org/Alice"
                && e.object == "i:http://example.org/Agent"
        }));

        let md = report.to_markdown(true);
        assert!(md.contains("온톨로지 의미론적 Diff 리포트"));
    }

    #[test]
    fn cherry_pick_restore_complex_blank_node_restriction_without_collision() {
        let base_ttl = r#"
            @prefix ex: <http://example.org/> .
            @prefix owl: <http://www.w3.org/2002/07/owl#> .
            @prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .

            ex:Author a owl:Class ;
                rdfs:subClassOf [
                    a owl:Restriction ;
                    owl:onProperty ex:wrote ;
                    owl:someValuesFrom ex:Book
                ] .
        "#;

        let target_ttl = r#"
            @prefix ex: <http://example.org/> .
            @prefix owl: <http://www.w3.org/2002/07/owl#> .
            ex:Author a owl:Class .
        "#;

        let base_g = parse_ttl(base_ttl);
        let mut mgr = crate::core::manager::DarkstarManager::new();
        mgr.memory.asserted_graph = parse_ttl(target_ttl);
        let rules = ReasonerRules::default();

        let report1 = compute_semantic_diff(
            "base".to_string(),
            &base_g,
            "target".to_string(),
            &mgr.memory,
            false,
            &rules,
            None,
        );
        assert_eq!(report1.asserted_removed, 1);
        assert_eq!(
            report1.entries[0].object_rendered.as_deref(),
            Some("wrote some Book")
        );

        // Cherry-pick restore the missing blank-node restriction axiom into target
        let adds = freshen_blank_nodes(&report1.entries[0].backing_triples);
        mgr.apply_changes(Vec::new(), adds);

        // Re-running semantic diff now shows ZERO differences!
        let report2 = compute_semantic_diff(
            "base".to_string(),
            &base_g,
            "target".to_string(),
            &mgr.memory,
            false,
            &rules,
            None,
        );
        assert!(report2.is_identical());

        // And Undo restores the pre-cherry-pick state
        mgr.undo();
        let report3 = compute_semantic_diff(
            "base".to_string(),
            &base_g,
            "target".to_string(),
            &mgr.memory,
            false,
            &rules,
            None,
        );
        assert_eq!(report3.asserted_removed, 1);
    }
}
