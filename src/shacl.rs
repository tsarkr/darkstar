//! SHACL (Shapes Constraint Language) Core validation engine for Darkstar.
//!
//! Parses `sh:NodeShape` and `sh:PropertyShape` definitions from a shapes graph
//! (Turtle editor, external `.ttl` file, and/or shapes embedded in the active ontology)
//! and validates them against Darkstar's RDF graph (`main_graph` or asserted graph).

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::time::{Duration, Instant};

use regex::{Regex, RegexBuilder};
use sophia::api::prelude::*;
use sophia::inmem::graph::FastGraph;

use crate::memory::DarkstarGraph;
use crate::vocab::{
    OWL, OWL_CLASS, OWL_DATATYPE_PROPERTY, OWL_FUNCTIONAL_PROPERTY, OWL_OBJECT_PROPERTY, RDF,
    RDF_FIRST, RDF_LANG_STRING, RDF_NIL, RDF_PROPERTY, RDF_REST, RDF_TYPE, RDFS, RDFS_CLASS,
    RDFS_DOMAIN, RDFS_RANGE, RDFS_SUBCLASS_OF, SHACL, XSD, XSD_STRING,
};

// ---------------------------------------------------------------------------
// SHACL Vocabulary Constants
// ---------------------------------------------------------------------------

pub const SH_NODE_SHAPE: &str = "http://www.w3.org/ns/shacl#NodeShape";
pub const SH_PROPERTY_SHAPE: &str = "http://www.w3.org/ns/shacl#PropertyShape";
pub const SH_SHAPE: &str = "http://www.w3.org/ns/shacl#Shape";

pub const SH_TARGET_CLASS: &str = "http://www.w3.org/ns/shacl#targetClass";
pub const SH_TARGET_NODE: &str = "http://www.w3.org/ns/shacl#targetNode";
pub const SH_TARGET_SUBJECTS_OF: &str = "http://www.w3.org/ns/shacl#targetSubjectsOf";
pub const SH_TARGET_OBJECTS_OF: &str = "http://www.w3.org/ns/shacl#targetObjectsOf";

pub const SH_PROPERTY: &str = "http://www.w3.org/ns/shacl#property";
pub const SH_PATH: &str = "http://www.w3.org/ns/shacl#path";
pub const SH_INVERSE_PATH: &str = "http://www.w3.org/ns/shacl#inversePath";
pub const SH_ALTERNATIVE_PATH: &str = "http://www.w3.org/ns/shacl#alternativePath";
pub const SH_ZERO_OR_MORE_PATH: &str = "http://www.w3.org/ns/shacl#zeroOrMorePath";
pub const SH_ONE_OR_MORE_PATH: &str = "http://www.w3.org/ns/shacl#oneOrMorePath";
pub const SH_ZERO_OR_ONE_PATH: &str = "http://www.w3.org/ns/shacl#zeroOrOnePath";

pub const SH_DEACTIVATED: &str = "http://www.w3.org/ns/shacl#deactivated";
pub const SH_SEVERITY: &str = "http://www.w3.org/ns/shacl#severity";
pub const SH_MESSAGE: &str = "http://www.w3.org/ns/shacl#message";

pub const SH_VIOLATION: &str = "http://www.w3.org/ns/shacl#Violation";
pub const SH_WARNING: &str = "http://www.w3.org/ns/shacl#Warning";
pub const SH_INFO: &str = "http://www.w3.org/ns/shacl#Info";

// Constraint predicates
pub const SH_CLASS: &str = "http://www.w3.org/ns/shacl#class";
pub const SH_DATATYPE: &str = "http://www.w3.org/ns/shacl#datatype";
pub const SH_NODE_KIND: &str = "http://www.w3.org/ns/shacl#nodeKind";
pub const SH_MIN_COUNT: &str = "http://www.w3.org/ns/shacl#minCount";
pub const SH_MAX_COUNT: &str = "http://www.w3.org/ns/shacl#maxCount";
pub const SH_MIN_EXCLUSIVE: &str = "http://www.w3.org/ns/shacl#minExclusive";
pub const SH_MIN_INCLUSIVE: &str = "http://www.w3.org/ns/shacl#minInclusive";
pub const SH_MAX_EXCLUSIVE: &str = "http://www.w3.org/ns/shacl#maxExclusive";
pub const SH_MAX_INCLUSIVE: &str = "http://www.w3.org/ns/shacl#maxInclusive";
pub const SH_MIN_LENGTH: &str = "http://www.w3.org/ns/shacl#minLength";
pub const SH_MAX_LENGTH: &str = "http://www.w3.org/ns/shacl#maxLength";
pub const SH_PATTERN: &str = "http://www.w3.org/ns/shacl#pattern";
pub const SH_FLAGS: &str = "http://www.w3.org/ns/shacl#flags";
pub const SH_LANGUAGE_IN: &str = "http://www.w3.org/ns/shacl#languageIn";
pub const SH_UNIQUE_LANG: &str = "http://www.w3.org/ns/shacl#uniqueLang";
pub const SH_EQUALS: &str = "http://www.w3.org/ns/shacl#equals";
pub const SH_DISJOINT: &str = "http://www.w3.org/ns/shacl#disjoint";
pub const SH_LESS_THAN: &str = "http://www.w3.org/ns/shacl#lessThan";
pub const SH_LESS_THAN_OR_EQUALS: &str = "http://www.w3.org/ns/shacl#lessThanOrEquals";
pub const SH_NOT: &str = "http://www.w3.org/ns/shacl#not";
pub const SH_AND: &str = "http://www.w3.org/ns/shacl#and";
pub const SH_OR: &str = "http://www.w3.org/ns/shacl#or";
pub const SH_XONE: &str = "http://www.w3.org/ns/shacl#xone";
pub const SH_NODE: &str = "http://www.w3.org/ns/shacl#node";
pub const SH_QUALIFIED_VALUE_SHAPE: &str = "http://www.w3.org/ns/shacl#qualifiedValueShape";
pub const SH_QUALIFIED_MIN_COUNT: &str = "http://www.w3.org/ns/shacl#qualifiedMinCount";
pub const SH_QUALIFIED_MAX_COUNT: &str = "http://www.w3.org/ns/shacl#qualifiedMaxCount";
pub const SH_CLOSED: &str = "http://www.w3.org/ns/shacl#closed";
pub const SH_IGNORED_PROPERTIES: &str = "http://www.w3.org/ns/shacl#ignoredProperties";
pub const SH_HAS_VALUE: &str = "http://www.w3.org/ns/shacl#hasValue";
pub const SH_IN: &str = "http://www.w3.org/ns/shacl#in";

// Node kinds
pub const SH_IRI: &str = "http://www.w3.org/ns/shacl#IRI";
pub const SH_BLANK_NODE: &str = "http://www.w3.org/ns/shacl#BlankNode";
pub const SH_LITERAL: &str = "http://www.w3.org/ns/shacl#Literal";
pub const SH_BLANK_NODE_OR_IRI: &str = "http://www.w3.org/ns/shacl#BlankNodeOrIRI";
pub const SH_BLANK_NODE_OR_LITERAL: &str = "http://www.w3.org/ns/shacl#BlankNodeOrLiteral";
pub const SH_IRI_OR_LITERAL: &str = "http://www.w3.org/ns/shacl#IRIOrLiteral";

// ---------------------------------------------------------------------------
// Exact RDF Node Representation (preserves `@` in plain strings vs lang tags)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum RdfNode {
    Iri(String),
    Blank(String),
    Literal {
        lexical: String,
        datatype: String,
        lang: Option<String>,
    },
}

impl RdfNode {
    pub fn from_term<T: Term>(t: &T) -> Self {
        if let Some(iri) = t.iri() {
            RdfNode::Iri(iri.as_str().to_string())
        } else if let Some(bnode) = t.bnode_id() {
            RdfNode::Blank(bnode.as_str().to_string())
        } else if let Some(lex) = t.lexical_form() {
            if let Some(lang) = t.language_tag() {
                RdfNode::Literal {
                    lexical: lex.to_string(),
                    datatype: RDF_LANG_STRING.to_string(),
                    lang: Some(lang.as_str().to_string()),
                }
            } else {
                let dt = t
                    .datatype()
                    .map(|d| d.as_str().to_string())
                    .unwrap_or_else(|| XSD_STRING.to_string());
                RdfNode::Literal {
                    lexical: lex.to_string(),
                    datatype: dt,
                    lang: None,
                }
            }
        } else {
            RdfNode::Blank("anon".to_string())
        }
    }

    pub fn as_iri(&self) -> Option<&str> {
        match self {
            RdfNode::Iri(s) => Some(s.as_str()),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            RdfNode::Literal { lexical, datatype, .. }
                if datatype == "http://www.w3.org/2001/XMLSchema#boolean" =>
            {
                match lexical.trim() {
                    "true" | "1" => Some(true),
                    "false" | "0" => Some(false),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    pub fn as_usize(&self) -> Option<usize> {
        match self {
            RdfNode::Literal { lexical, .. } => lexical.trim().parse::<usize>().ok(),
            _ => None,
        }
    }

    pub fn as_f64(&self) -> Option<f64> {
        match self {
            RdfNode::Literal { lexical, datatype, .. } if is_numeric_datatype(datatype) => {
                lexical.trim().parse::<f64>().ok()
            }
            _ => None,
        }
    }

    pub fn string_value(&self) -> &str {
        match self {
            RdfNode::Iri(s) => s,
            RdfNode::Blank(s) => s,
            RdfNode::Literal { lexical, .. } => lexical,
        }
    }

    /// Converts to Darkstar UI term string (`i:...`, `b:...`, `l:...`).
    pub fn to_darkstar_term(&self) -> String {
        match self {
            RdfNode::Iri(iri) => format!("i:{}", iri),
            RdfNode::Blank(b) => format!("b:{}", b),
            RdfNode::Literal { lexical, datatype, lang } => {
                if let Some(l) = lang {
                    format!("l:{}@{}", lexical, l)
                } else if datatype == XSD_STRING {
                    format!("l:{}", lexical)
                } else {
                    format!("l:{}^^{}", lexical, datatype)
                }
            }
        }
    }

    pub fn short_label(&self) -> String {
        match self {
            RdfNode::Iri(iri) => short_iri(iri),
            RdfNode::Blank(b) => format!("_:{}", b),
            RdfNode::Literal { lexical, datatype, lang } => {
                if let Some(l) = lang {
                    format!("\"{}\"@{}", lexical, l)
                } else if datatype == XSD_STRING {
                    format!("\"{}\"", lexical)
                } else {
                    format!("\"{}\"^^{}", lexical, short_iri(datatype))
                }
            }
        }
    }

    fn to_turtle_token(&self) -> String {
        match self {
            RdfNode::Iri(iri) => format!("<{}>", iri),
            RdfNode::Blank(b) => {
                let clean: String = b
                    .chars()
                    .map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '_' })
                    .collect();
                format!("_:b_{}", clean)
            }
            RdfNode::Literal { lexical, datatype, lang } => {
                let esc = escape_turtle_literal(lexical);
                if let Some(l) = lang {
                    format!("\"{}\"@{}", esc, l)
                } else if datatype == XSD_STRING {
                    format!("\"{}\"", esc)
                } else {
                    format!("\"{}\"^^<{}>", esc, datatype)
                }
            }
        }
    }
}

pub fn short_iri(iri: &str) -> String {
    for (prefix, ns) in crate::vocab::STANDARD_PREFIXES {
        if let Some(rest) = iri.strip_prefix(ns) {
            return format!("{}:{}", prefix, rest);
        }
    }
    let tail = iri
        .rsplit_once('#')
        .map(|(_, r)| r)
        .or_else(|| iri.rsplit_once('/').map(|(_, r)| r))
        .unwrap_or(iri);
    if tail.is_empty() { iri.to_string() } else { tail.to_string() }
}

fn escape_turtle_literal(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            _ => out.push(c),
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Indexed Read-Only Graph View for Fast SHACL Lookups
// ---------------------------------------------------------------------------

struct IndexedGraph {
    spo: HashMap<RdfNode, HashMap<String, Vec<RdfNode>>>,
    pos: HashMap<String, HashMap<RdfNode, Vec<RdfNode>>>,
    by_predicate_subjects: HashMap<String, BTreeSet<RdfNode>>,
    by_predicate_objects: HashMap<String, BTreeSet<RdfNode>>,
    subclasses_of: HashMap<String, HashSet<String>>, // super_class_iri -> all sub_class_iris (incl. self)
}

impl IndexedGraph {
    fn from_sophia(g: &DarkstarGraph) -> Self {
        let mut spo: HashMap<RdfNode, HashMap<String, Vec<RdfNode>>> = HashMap::new();
        let mut pos: HashMap<String, HashMap<RdfNode, Vec<RdfNode>>> = HashMap::new();
        let mut by_predicate_subjects: HashMap<String, BTreeSet<RdfNode>> = HashMap::new();
        let mut by_predicate_objects: HashMap<String, BTreeSet<RdfNode>> = HashMap::new();
        let mut direct_subs: HashMap<String, Vec<String>> = HashMap::new();
        let mut all_classes: HashSet<String> = HashSet::new();

        for t in g.triples().flatten() {
            let s = RdfNode::from_term(&t.s());
            let Some(p_iri) = t.p().iri().map(|i| i.as_str().to_string()) else {
                continue;
            };
            let o = RdfNode::from_term(&t.o());

            if p_iri == RDFS_SUBCLASS_OF {
                if let (Some(sub), Some(sup)) = (s.as_iri(), o.as_iri()) {
                    all_classes.insert(sub.to_string());
                    all_classes.insert(sup.to_string());
                    direct_subs.entry(sup.to_string()).or_default().push(sub.to_string());
                }
            } else if p_iri == RDF_TYPE {
                if let Some(cls) = o.as_iri() {
                    all_classes.insert(cls.to_string());
                }
            }

            by_predicate_subjects.entry(p_iri.clone()).or_default().insert(s.clone());
            by_predicate_objects.entry(p_iri.clone()).or_default().insert(o.clone());

            spo.entry(s.clone()).or_default().entry(p_iri.clone()).or_default().push(o.clone());
            pos.entry(p_iri).or_default().entry(o).or_default().push(s);
        }

        // Precompute reflexive-transitive subclass closure
        let mut subclasses_of: HashMap<String, HashSet<String>> = HashMap::new();
        for cls in all_classes {
            let mut visited = HashSet::new();
            let mut queue = VecDeque::new();
            visited.insert(cls.clone());
            queue.push_back(cls.clone());
            while let Some(curr) = queue.pop_front() {
                if let Some(subs) = direct_subs.get(&curr) {
                    for sub in subs {
                        if visited.insert(sub.clone()) {
                            queue.push_back(sub.clone());
                        }
                    }
                }
            }
            subclasses_of.insert(cls, visited);
        }

        Self {
            spo,
            pos,
            by_predicate_subjects,
            by_predicate_objects,
            subclasses_of,
        }
    }

    fn objects(&self, s: &RdfNode, p: &str) -> &[RdfNode] {
        self.spo
            .get(s)
            .and_then(|m| m.get(p))
            .map(|v| v.as_slice())
            .unwrap_or(&[])
    }

    fn subjects(&self, p: &str, o: &RdfNode) -> &[RdfNode] {
        self.pos
            .get(p)
            .and_then(|m| m.get(o))
            .map(|v| v.as_slice())
            .unwrap_or(&[])
    }

    fn has_triple(&self, s: &RdfNode, p: &str, o: &RdfNode) -> bool {
        self.objects(s, p).contains(o)
    }

    fn rdf_list(&self, head: &RdfNode) -> Vec<RdfNode> {
        let mut out = Vec::new();
        let mut curr = head.clone();
        let mut seen = HashSet::new();
        while curr.as_iri() != Some(RDF_NIL) && seen.insert(curr.clone()) {
            let Some(first) = self.objects(&curr, RDF_FIRST).first() else {
                break;
            };
            out.push(first.clone());
            let Some(rest) = self.objects(&curr, RDF_REST).first() else {
                break;
            };
            curr = rest.clone();
        }
        out
    }

    fn instances_of_class(&self, class_iri: &str, extra_subclasses: Option<&HashMap<String, HashSet<String>>>) -> BTreeSet<RdfNode> {
        let mut classes = HashSet::new();
        classes.insert(class_iri.to_string());
        if let Some(subs) = self.subclasses_of.get(class_iri) {
            classes.extend(subs.iter().cloned());
        }
        if let Some(extra) = extra_subclasses.and_then(|m| m.get(class_iri)) {
            classes.extend(extra.iter().cloned());
        }

        let mut instances = BTreeSet::new();
        for c in classes {
            let c_node = RdfNode::Iri(c);
            for inst in self.subjects(RDF_TYPE, &c_node) {
                instances.insert(inst.clone());
            }
        }
        instances
    }

    fn has_class(&self, node: &RdfNode, class_iri: &str, extra_subclasses: Option<&HashMap<String, HashSet<String>>>) -> bool {
        let types = self.objects(node, RDF_TYPE);
        if types.is_empty() {
            return false;
        }
        let allowed_self = self.subclasses_of.get(class_iri);
        let allowed_extra = extra_subclasses.and_then(|m| m.get(class_iri));
        for t in types {
            if let Some(t_iri) = t.as_iri() {
                if t_iri == class_iri {
                    return true;
                }
                if allowed_self.is_some_and(|s| s.contains(t_iri)) {
                    return true;
                }
                if allowed_extra.is_some_and(|s| s.contains(t_iri)) {
                    return true;
                }
            }
        }
        false
    }
}

// ---------------------------------------------------------------------------
// Public Report & Severity Types
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ShaclSeverity {
    Info,
    Warning,
    Violation,
}

impl ShaclSeverity {
    pub fn from_iri(iri: &str) -> Self {
        match iri {
            SH_INFO => ShaclSeverity::Info,
            SH_WARNING => ShaclSeverity::Warning,
            _ => ShaclSeverity::Violation,
        }
    }

    pub fn iri(&self) -> &'static str {
        match self {
            ShaclSeverity::Violation => SH_VIOLATION,
            ShaclSeverity::Warning => SH_WARNING,
            ShaclSeverity::Info => SH_INFO,
        }
    }

    pub fn label(&self, is_korean: bool) -> &'static str {
        match (self, is_korean) {
            (ShaclSeverity::Violation, true) => "위반 (Violation)",
            (ShaclSeverity::Violation, false) => "Violation",
            (ShaclSeverity::Warning, true) => "경고 (Warning)",
            (ShaclSeverity::Warning, false) => "Warning",
            (ShaclSeverity::Info, true) => "정보 (Info)",
            (ShaclSeverity::Info, false) => "Info",
        }
    }

    pub fn short_badge(&self) -> &'static str {
        match self {
            ShaclSeverity::Violation => "Violation",
            ShaclSeverity::Warning => "Warning",
            ShaclSeverity::Info => "Info",
        }
    }
}

#[derive(Debug, Clone)]
pub struct ShaclValidationResult {
    pub severity: ShaclSeverity,
    /// Darkstar term string (`i:...`, `b:...`, `l:...`) for the offending focus node.
    pub focus_node: String,
    pub focus_raw: RdfNode,
    /// Optional property path display (e.g. `ex:age`, `^ex:parent`, `ex:a / ex:b`).
    pub result_path: Option<String>,
    /// Optional offending value as a Darkstar term string (`i:...`, `l:...`, `b:...`).
    pub value: Option<String>,
    pub value_raw: Option<RdfNode>,
    /// Source shape identifier (`i:...` or `b:...`).
    pub source_shape: String,
    pub source_shape_raw: RdfNode,
    /// Short constraint component name (e.g. `sh:minCount`, `sh:datatype`, `sh:pattern`).
    pub constraint_component: String,
    pub message: String,
}

#[derive(Debug, Clone)]
pub struct ShaclReport {
    /// True iff no validation results were produced (W3C SHACL §3.4 `sh:conforms`).
    pub conforms: bool,
    pub violation_count: usize,
    pub warning_count: usize,
    pub info_count: usize,
    pub shapes_count: usize,
    pub focus_nodes_checked: usize,
    pub results: Vec<ShaclValidationResult>,
    pub elapsed: Duration,
}

impl ShaclReport {
    /// Highest severity per focus node Darkstar term (`i:...`, `b:...`), used to highlight nodes in the Graph view.
    pub fn node_severities(&self) -> HashMap<String, ShaclSeverity> {
        let mut map = HashMap::new();
        for r in &self.results {
            let entry = map.entry(r.focus_node.clone()).or_insert(r.severity);
            if r.severity > *entry {
                *entry = r.severity;
            }
        }
        map
    }

    /// Exports the report as a standard W3C `sh:ValidationReport` Turtle document.
    pub fn to_validation_report_turtle(&self) -> String {
        let mut out = String::new();
        out.push_str("@prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .\n");
        out.push_str("@prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .\n");
        out.push_str("@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .\n");
        out.push_str("@prefix sh: <http://www.w3.org/ns/shacl#> .\n\n");

        out.push_str("[] a sh:ValidationReport ;\n");
        out.push_str(&format!(
            "    sh:conforms {} ",
            if self.conforms { "true" } else { "false" }
        ));

        if self.results.is_empty() {
            out.push_str(".\n");
            return out;
        }

        for r in &self.results {
            out.push_str(";\n    sh:result [\n");
            out.push_str("        a sh:ValidationResult ;\n");
            out.push_str(&format!("        sh:resultSeverity <{}> ;\n", r.severity.iri()));
            out.push_str(&format!("        sh:focusNode {} ;\n", r.focus_raw.to_turtle_token()));
            if let Some(path) = &r.result_path {
                if let Some(local) = path.strip_prefix("sh:") {
                    out.push_str(&format!("        sh:resultPath sh:{} ;\n", local));
                } else if path.starts_with("http://") || path.starts_with("https://") {
                    out.push_str(&format!("        sh:resultPath <{}> ;\n", path));
                } else {
                    out.push_str(&format!(
                        "        rdfs:comment \"path: {}\" ;\n",
                        escape_turtle_literal(path)
                    ));
                }
            }
            if let Some(val) = &r.value_raw {
                out.push_str(&format!("        sh:value {} ;\n", val.to_turtle_token()));
            }
            out.push_str(&format!(
                "        sh:sourceShape {} ;\n",
                r.source_shape_raw.to_turtle_token()
            ));
            let comp_local = r.constraint_component.strip_prefix("sh:").unwrap_or(&r.constraint_component);
            out.push_str(&format!(
                "        sh:sourceConstraintComponent sh:{}ConstraintComponent ;\n",
                capitalize_first(comp_local)
            ));
            out.push_str(&format!(
                "        sh:resultMessage \"{}\"\n",
                escape_turtle_literal(&r.message)
            ));
            out.push_str("    ] ");
        }
        out.push_str(".\n");
        out
    }

    pub fn to_tsv(&self) -> String {
        let mut out = String::from("severity\tfocus_node\tpath\tvalue\tconstraint\tsource_shape\tmessage\n");
        for r in &self.results {
            out.push_str(&format!(
                "{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
                r.severity.short_badge(),
                r.focus_raw.short_label(),
                r.result_path.as_deref().unwrap_or(""),
                r.value_raw.as_ref().map(|v| v.short_label()).unwrap_or_default(),
                r.constraint_component,
                r.source_shape_raw.short_label(),
                r.message.replace(['\t', '\n', '\r'], " "),
            ));
        }
        out
    }
}

fn capitalize_first(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        None => String::new(),
        Some(f) => f.to_uppercase().collect::<String>() + chars.as_str(),
    }
}

// ---------------------------------------------------------------------------
// SHACL Path Model & Evaluator
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
enum ShaclPath {
    Predicate(String),
    Inverse(Box<ShaclPath>),
    Sequence(Vec<ShaclPath>),
    Alternative(Vec<ShaclPath>),
    ZeroOrMore(Box<ShaclPath>),
    OneOrMore(Box<ShaclPath>),
    ZeroOrOne(Box<ShaclPath>),
}

impl ShaclPath {
    fn parse(g: &IndexedGraph, node: &RdfNode, depth: usize) -> Option<Self> {
        if depth > 16 {
            return None;
        }
        if let Some(iri) = node.as_iri() {
            if iri == RDF_NIL {
                return None;
            }
            return Some(ShaclPath::Predicate(iri.to_string()));
        }

        // Sequence path: RDF list `( p1 p2 ... )`
        if !g.objects(node, RDF_FIRST).is_empty() {
            let items = g.rdf_list(node);
            let mut seq = Vec::with_capacity(items.len());
            for item in items {
                seq.push(Self::parse(g, &item, depth + 1)?);
            }
            return if seq.is_empty() { None } else { Some(ShaclPath::Sequence(seq)) };
        }

        if let Some(inv) = g.objects(node, SH_INVERSE_PATH).first() {
            return Some(ShaclPath::Inverse(Box::new(Self::parse(g, inv, depth + 1)?)));
        }
        if let Some(alt_head) = g.objects(node, SH_ALTERNATIVE_PATH).first() {
            let items = g.rdf_list(alt_head);
            let mut alts = Vec::with_capacity(items.len());
            for item in items {
                alts.push(Self::parse(g, &item, depth + 1)?);
            }
            return if alts.is_empty() { None } else { Some(ShaclPath::Alternative(alts)) };
        }
        if let Some(sub) = g.objects(node, SH_ZERO_OR_MORE_PATH).first() {
            return Some(ShaclPath::ZeroOrMore(Box::new(Self::parse(g, sub, depth + 1)?)));
        }
        if let Some(sub) = g.objects(node, SH_ONE_OR_MORE_PATH).first() {
            return Some(ShaclPath::OneOrMore(Box::new(Self::parse(g, sub, depth + 1)?)));
        }
        if let Some(sub) = g.objects(node, SH_ZERO_OR_ONE_PATH).first() {
            return Some(ShaclPath::ZeroOrOne(Box::new(Self::parse(g, sub, depth + 1)?)));
        }
        None
    }

    fn display(&self) -> String {
        match self {
            ShaclPath::Predicate(iri) => short_iri(iri),
            ShaclPath::Inverse(inner) => format!("^{}", inner.display()),
            ShaclPath::Sequence(items) => items.iter().map(|i| i.display()).collect::<Vec<_>>().join(" / "),
            ShaclPath::Alternative(items) => items.iter().map(|i| i.display()).collect::<Vec<_>>().join(" | "),
            ShaclPath::ZeroOrMore(inner) => format!("({})*", inner.display()),
            ShaclPath::OneOrMore(inner) => format!("({})+", inner.display()),
            ShaclPath::ZeroOrOne(inner) => format!("({})?", inner.display()),
        }
    }

    fn direct_predicate(&self) -> Option<&str> {
        match self {
            ShaclPath::Predicate(iri) => Some(iri.as_str()),
            _ => None,
        }
    }

    fn eval(&self, g: &IndexedGraph, focus: &RdfNode) -> Vec<RdfNode> {
        match self {
            ShaclPath::Predicate(p) => {
                // Deduplicate preserving order
                let mut seen = HashSet::new();
                let mut out = Vec::new();
                for o in g.objects(focus, p) {
                    if seen.insert(o.clone()) {
                        out.push(o.clone());
                    }
                }
                out
            }
            ShaclPath::Inverse(inner) => match inner.as_ref() {
                ShaclPath::Predicate(p) => {
                    let mut seen = HashSet::new();
                    let mut out = Vec::new();
                    for s in g.subjects(p, focus) {
                        if seen.insert(s.clone()) {
                            out.push(s.clone());
                        }
                    }
                    out
                }
                other => {
                    // General inverse: find all nodes `n` in `spo` whose `other.eval(g, n)` contains `focus`
                    let mut out = BTreeSet::new();
                    for cand in g.spo.keys() {
                        if other.eval(g, cand).contains(focus) {
                            out.insert(cand.clone());
                        }
                    }
                    out.into_iter().collect()
                }
            },
            ShaclPath::Sequence(steps) => {
                let mut current = vec![focus.clone()];
                for step in steps {
                    let mut next = Vec::new();
                    let mut seen = HashSet::new();
                    for node in &current {
                        for v in step.eval(g, node) {
                            if seen.insert(v.clone()) {
                                next.push(v);
                            }
                        }
                    }
                    current = next;
                    if current.is_empty() {
                        break;
                    }
                }
                current
            }
            ShaclPath::Alternative(alts) => {
                let mut seen = HashSet::new();
                let mut out = Vec::new();
                for alt in alts {
                    for v in alt.eval(g, focus) {
                        if seen.insert(v.clone()) {
                            out.push(v);
                        }
                    }
                }
                out
            }
            ShaclPath::ZeroOrOne(inner) => {
                let mut seen = HashSet::new();
                let mut out = Vec::new();
                seen.insert(focus.clone());
                out.push(focus.clone());
                for v in inner.eval(g, focus) {
                    if seen.insert(v.clone()) {
                        out.push(v);
                    }
                }
                out
            }
            ShaclPath::ZeroOrMore(inner) => Self::transitive_eval(g, inner, focus, true),
            ShaclPath::OneOrMore(inner) => Self::transitive_eval(g, inner, focus, false),
        }
    }

    fn transitive_eval(g: &IndexedGraph, step: &ShaclPath, start: &RdfNode, include_self: bool) -> Vec<RdfNode> {
        let mut visited = HashSet::new();
        let mut out = Vec::new();
        let mut queue = VecDeque::new();
        if include_self {
            visited.insert(start.clone());
            out.push(start.clone());
        }
        for first in step.eval(g, start) {
            if visited.insert(first.clone()) {
                out.push(first.clone());
                queue.push_back(first);
            }
        }
        while let Some(curr) = queue.pop_front() {
            for next in step.eval(g, &curr) {
                if visited.insert(next.clone()) {
                    out.push(next.clone());
                    queue.push_back(next);
                }
            }
        }
        out
    }
}

// ---------------------------------------------------------------------------
// Parsed Shape Model
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
struct CompiledRegex {
    pattern: String,
    flags: Option<String>,
    regex: Option<Regex>,
}

#[derive(Debug, Clone)]
struct ParsedShape {
    id: RdfNode,
    is_property_shape: bool,
    path: Option<ShaclPath>,
    deactivated: bool,
    severity: ShaclSeverity,
    messages: Vec<String>,

    // Targets
    target_nodes: Vec<RdfNode>,
    target_classes: Vec<String>,
    target_subjects_of: Vec<String>,
    target_objects_of: Vec<String>,

    // Constraints
    classes: Vec<String>,
    datatypes: Vec<String>,
    node_kinds: Vec<String>,
    min_count: Option<usize>,
    max_count: Option<usize>,
    min_inclusive: Vec<RdfNode>,
    max_inclusive: Vec<RdfNode>,
    min_exclusive: Vec<RdfNode>,
    max_exclusive: Vec<RdfNode>,
    min_length: Option<usize>,
    max_length: Option<usize>,
    patterns: Vec<CompiledRegex>,
    language_in: Option<Vec<String>>,
    unique_lang: bool,
    has_values: Vec<RdfNode>,
    in_lists: Vec<Vec<RdfNode>>,
    equals_props: Vec<String>,
    disjoint_props: Vec<String>,
    less_than_props: Vec<String>,
    less_than_or_equals_props: Vec<String>,

    // Shape-based & Logical
    property_shapes: Vec<RdfNode>,
    node_shapes: Vec<RdfNode>,
    not_shapes: Vec<RdfNode>,
    and_lists: Vec<Vec<RdfNode>>,
    or_lists: Vec<Vec<RdfNode>>,
    xone_lists: Vec<Vec<RdfNode>>,
    qualified_shape: Option<RdfNode>,
    qualified_min: Option<usize>,
    qualified_max: Option<usize>,

    // Closed shape
    closed: bool,
    ignored_properties: HashSet<String>,
}

impl ParsedShape {
    fn has_targets(&self) -> bool {
        !self.target_nodes.is_empty()
            || !self.target_classes.is_empty()
            || !self.target_subjects_of.is_empty()
            || !self.target_objects_of.is_empty()
    }

    fn format_message(&self, fallback: String) -> String {
        if self.messages.is_empty() {
            fallback
        } else {
            self.messages.join(" / ")
        }
    }
}

const SHAPE_PREDICATES: &[&str] = &[
    SH_TARGET_CLASS,
    SH_TARGET_NODE,
    SH_TARGET_SUBJECTS_OF,
    SH_TARGET_OBJECTS_OF,
    SH_PROPERTY,
    SH_PATH,
    SH_CLASS,
    SH_DATATYPE,
    SH_NODE_KIND,
    SH_MIN_COUNT,
    SH_MAX_COUNT,
    SH_MIN_INCLUSIVE,
    SH_MAX_INCLUSIVE,
    SH_MIN_EXCLUSIVE,
    SH_MAX_EXCLUSIVE,
    SH_MIN_LENGTH,
    SH_MAX_LENGTH,
    SH_PATTERN,
    SH_LANGUAGE_IN,
    SH_UNIQUE_LANG,
    SH_HAS_VALUE,
    SH_IN,
    SH_EQUALS,
    SH_DISJOINT,
    SH_LESS_THAN,
    SH_LESS_THAN_OR_EQUALS,
    SH_NOT,
    SH_AND,
    SH_OR,
    SH_XONE,
    SH_NODE,
    SH_QUALIFIED_VALUE_SHAPE,
    SH_CLOSED,
];

fn extract_shapes(sg: &IndexedGraph) -> BTreeMap<RdfNode, ParsedShape> {
    let mut candidate_ids: BTreeSet<RdfNode> = BTreeSet::new();

    for s in sg.subjects(RDF_TYPE, &RdfNode::Iri(SH_NODE_SHAPE.to_string())) {
        candidate_ids.insert(s.clone());
    }
    for s in sg.subjects(RDF_TYPE, &RdfNode::Iri(SH_PROPERTY_SHAPE.to_string())) {
        candidate_ids.insert(s.clone());
    }
    for s in sg.subjects(RDF_TYPE, &RdfNode::Iri(SH_SHAPE.to_string())) {
        candidate_ids.insert(s.clone());
    }
    for &pred in SHAPE_PREDICATES {
        if let Some(subjs) = sg.by_predicate_subjects.get(pred) {
            candidate_ids.extend(subjs.iter().cloned());
        }
    }
    for &ref_pred in &[SH_PROPERTY, SH_NODE, SH_NOT, SH_QUALIFIED_VALUE_SHAPE] {
        if let Some(objs) = sg.by_predicate_objects.get(ref_pred) {
            candidate_ids.extend(objs.iter().cloned());
        }
    }
    for &list_pred in &[SH_AND, SH_OR, SH_XONE] {
        if let Some(heads) = sg.by_predicate_objects.get(list_pred) {
            for h in heads {
                for item in sg.rdf_list(h) {
                    candidate_ids.insert(item);
                }
            }
        }
    }

    let mut shapes = BTreeMap::new();
    for id in candidate_ids {
        let path_node = sg.objects(&id, SH_PATH).first();
        let path = path_node.and_then(|p| ShaclPath::parse(sg, p, 0));
        let is_property_shape = path.is_some()
            || sg.has_triple(&id, RDF_TYPE, &RdfNode::Iri(SH_PROPERTY_SHAPE.to_string()));

        let deactivated = sg
            .objects(&id, SH_DEACTIVATED)
            .iter()
            .any(|v| v.as_bool() == Some(true));

        let severity = sg
            .objects(&id, SH_SEVERITY)
            .iter()
            .find_map(|v| v.as_iri().map(ShaclSeverity::from_iri))
            .unwrap_or(ShaclSeverity::Violation);

        let messages: Vec<String> = sg
            .objects(&id, SH_MESSAGE)
            .iter()
            .map(|v| v.string_value().to_string())
            .collect();

        let target_nodes = sg.objects(&id, SH_TARGET_NODE).to_vec();
        let mut target_classes: Vec<String> = sg
            .objects(&id, SH_TARGET_CLASS)
            .iter()
            .filter_map(|v| v.as_iri().map(|s| s.to_string()))
            .collect();

        // Implicit class target (W3C SHACL §2.1.3.1): a shape that is also rdfs:Class or owl:Class
        if let Some(self_iri) = id.as_iri() {
            let is_class = sg.has_triple(&id, RDF_TYPE, &RdfNode::Iri(RDFS_CLASS.to_string()))
                || sg.has_triple(&id, RDF_TYPE, &RdfNode::Iri(OWL_CLASS.to_string()));
            let is_explicit_shape =
                sg.has_triple(&id, RDF_TYPE, &RdfNode::Iri(SH_NODE_SHAPE.to_string()))
                    || !sg.objects(&id, SH_PROPERTY).is_empty();
            if is_class && is_explicit_shape && !target_classes.iter().any(|c| c == self_iri) {
                target_classes.push(self_iri.to_string());
            }
        }

        let target_subjects_of = sg
            .objects(&id, SH_TARGET_SUBJECTS_OF)
            .iter()
            .filter_map(|v| v.as_iri().map(|s| s.to_string()))
            .collect();
        let target_objects_of = sg
            .objects(&id, SH_TARGET_OBJECTS_OF)
            .iter()
            .filter_map(|v| v.as_iri().map(|s| s.to_string()))
            .collect();

        let classes = sg
            .objects(&id, SH_CLASS)
            .iter()
            .filter_map(|v| v.as_iri().map(|s| s.to_string()))
            .collect();
        let datatypes = sg
            .objects(&id, SH_DATATYPE)
            .iter()
            .filter_map(|v| v.as_iri().map(|s| s.to_string()))
            .collect();
        let node_kinds = sg
            .objects(&id, SH_NODE_KIND)
            .iter()
            .filter_map(|v| v.as_iri().map(|s| s.to_string()))
            .collect();

        let min_count = sg.objects(&id, SH_MIN_COUNT).iter().find_map(|v| v.as_usize());
        let max_count = sg.objects(&id, SH_MAX_COUNT).iter().find_map(|v| v.as_usize());
        let min_inclusive = sg.objects(&id, SH_MIN_INCLUSIVE).to_vec();
        let max_inclusive = sg.objects(&id, SH_MAX_INCLUSIVE).to_vec();
        let min_exclusive = sg.objects(&id, SH_MIN_EXCLUSIVE).to_vec();
        let max_exclusive = sg.objects(&id, SH_MAX_EXCLUSIVE).to_vec();
        let min_length = sg.objects(&id, SH_MIN_LENGTH).iter().find_map(|v| v.as_usize());
        let max_length = sg.objects(&id, SH_MAX_LENGTH).iter().find_map(|v| v.as_usize());

        let flags = sg
            .objects(&id, SH_FLAGS)
            .first()
            .map(|v| v.string_value().to_string());
        let patterns: Vec<CompiledRegex> = sg
            .objects(&id, SH_PATTERN)
            .iter()
            .map(|v| {
                let pat = v.string_value().to_string();
                let mut builder = RegexBuilder::new(&pat);
                if let Some(fl) = &flags {
                    builder.case_insensitive(fl.contains('i'));
                    builder.multi_line(fl.contains('m'));
                    builder.dot_matches_new_line(fl.contains('s'));
                    builder.ignore_whitespace(fl.contains('x'));
                }
                CompiledRegex {
                    pattern: pat,
                    flags: flags.clone(),
                    regex: builder.build().ok(),
                }
            })
            .collect();

        let language_in = sg.objects(&id, SH_LANGUAGE_IN).first().map(|head| {
            sg.rdf_list(head)
                .into_iter()
                .map(|n| n.string_value().to_ascii_lowercase())
                .collect()
        });
        let unique_lang = sg
            .objects(&id, SH_UNIQUE_LANG)
            .iter()
            .any(|v| v.as_bool() == Some(true));

        let has_values = sg.objects(&id, SH_HAS_VALUE).to_vec();
        let in_lists = sg
            .objects(&id, SH_IN)
            .iter()
            .map(|head| sg.rdf_list(head))
            .collect();

        let equals_props = sg
            .objects(&id, SH_EQUALS)
            .iter()
            .filter_map(|v| v.as_iri().map(|s| s.to_string()))
            .collect();
        let disjoint_props = sg
            .objects(&id, SH_DISJOINT)
            .iter()
            .filter_map(|v| v.as_iri().map(|s| s.to_string()))
            .collect();
        let less_than_props = sg
            .objects(&id, SH_LESS_THAN)
            .iter()
            .filter_map(|v| v.as_iri().map(|s| s.to_string()))
            .collect();
        let less_than_or_equals_props = sg
            .objects(&id, SH_LESS_THAN_OR_EQUALS)
            .iter()
            .filter_map(|v| v.as_iri().map(|s| s.to_string()))
            .collect();

        let property_shapes = sg.objects(&id, SH_PROPERTY).to_vec();
        let node_shapes = sg.objects(&id, SH_NODE).to_vec();
        let not_shapes = sg.objects(&id, SH_NOT).to_vec();
        let and_lists = sg.objects(&id, SH_AND).iter().map(|h| sg.rdf_list(h)).collect();
        let or_lists = sg.objects(&id, SH_OR).iter().map(|h| sg.rdf_list(h)).collect();
        let xone_lists = sg.objects(&id, SH_XONE).iter().map(|h| sg.rdf_list(h)).collect();

        let qualified_shape = sg.objects(&id, SH_QUALIFIED_VALUE_SHAPE).first().cloned();
        let qualified_min = sg.objects(&id, SH_QUALIFIED_MIN_COUNT).iter().find_map(|v| v.as_usize());
        let qualified_max = sg.objects(&id, SH_QUALIFIED_MAX_COUNT).iter().find_map(|v| v.as_usize());

        let closed = sg
            .objects(&id, SH_CLOSED)
            .iter()
            .any(|v| v.as_bool() == Some(true));
        let mut ignored_properties = HashSet::new();
        for head in sg.objects(&id, SH_IGNORED_PROPERTIES) {
            for item in sg.rdf_list(head) {
                if let Some(p) = item.as_iri() {
                    ignored_properties.insert(p.to_string());
                }
            }
        }

        shapes.insert(
            id.clone(),
            ParsedShape {
                id,
                is_property_shape,
                path,
                deactivated,
                severity,
                messages,
                target_nodes,
                target_classes,
                target_subjects_of,
                target_objects_of,
                classes,
                datatypes,
                node_kinds,
                min_count,
                max_count,
                min_inclusive,
                max_inclusive,
                min_exclusive,
                max_exclusive,
                min_length,
                max_length,
                patterns,
                language_in,
                unique_lang,
                has_values,
                in_lists,
                equals_props,
                disjoint_props,
                less_than_props,
                less_than_or_equals_props,
                property_shapes,
                node_shapes,
                not_shapes,
                and_lists,
                or_lists,
                xone_lists,
                qualified_shape,
                qualified_min,
                qualified_max,
                closed,
                ignored_properties,
            },
        );
    }

    shapes
}

// ---------------------------------------------------------------------------
// Validation Execution
// ---------------------------------------------------------------------------

struct ValidationCtx<'a> {
    data: &'a IndexedGraph,
    shapes_graph: &'a IndexedGraph,
    shapes: &'a BTreeMap<RdfNode, ParsedShape>,
}

impl<'a> ValidationCtx<'a> {
    fn resolve_targets(&self, shape: &ParsedShape) -> BTreeSet<RdfNode> {
        let mut targets = BTreeSet::new();
        for n in &shape.target_nodes {
            targets.insert(n.clone());
        }
        for cls in &shape.target_classes {
            targets.extend(
                self.data
                    .instances_of_class(cls, Some(&self.shapes_graph.subclasses_of)),
            );
        }
        for pred in &shape.target_subjects_of {
            if let Some(subjs) = self.data.by_predicate_subjects.get(pred) {
                targets.extend(subjs.iter().cloned());
            }
        }
        for pred in &shape.target_objects_of {
            if let Some(objs) = self.data.by_predicate_objects.get(pred) {
                targets.extend(objs.iter().cloned());
            }
        }
        targets
    }

    fn node_conforms_to_shape(
        &self,
        shape_id: &RdfNode,
        focus: &RdfNode,
        active_stack: &mut HashSet<(RdfNode, RdfNode)>,
    ) -> bool {
        let Some(shape) = self.shapes.get(shape_id) else {
            return true;
        };
        if shape.deactivated {
            return true;
        }
        let key = (shape_id.clone(), focus.clone());
        if !active_stack.insert(key.clone()) {
            // Break recursive shape cycles optimistically (standard well-founded convention)
            return true;
        }
        let mut sub_results = Vec::new();
        self.validate_node_against_shape(shape, focus, &mut sub_results, active_stack);
        active_stack.remove(&key);
        sub_results.is_empty()
    }

    fn validate_node_against_shape(
        &self,
        shape: &ParsedShape,
        focus: &RdfNode,
        out: &mut Vec<ShaclValidationResult>,
        active_stack: &mut HashSet<(RdfNode, RdfNode)>,
    ) {
        if shape.deactivated {
            return;
        }

        let (value_nodes, path_str): (Vec<RdfNode>, Option<String>) = if shape.is_property_shape {
            if let Some(path) = &shape.path {
                (path.eval(self.data, focus), Some(path.display()))
            } else {
                return;
            }
        } else {
            (vec![focus.clone()], None)
        };

        let emit = |out: &mut Vec<ShaclValidationResult>,
                    val: Option<&RdfNode>,
                    comp: &str,
                    fallback_msg: String| {
            out.push(ShaclValidationResult {
                severity: shape.severity,
                focus_node: focus.to_darkstar_term(),
                focus_raw: focus.clone(),
                result_path: path_str.clone(),
                value: val.map(|v| v.to_darkstar_term()),
                value_raw: val.cloned(),
                source_shape: shape.id.to_darkstar_term(),
                source_shape_raw: shape.id.clone(),
                constraint_component: comp.to_string(),
                message: shape.format_message(fallback_msg),
            });
        };

        // 1. Cardinality (minCount / maxCount)
        if let Some(min_c) = shape.min_count {
            if value_nodes.len() < min_c {
                emit(
                    out,
                    None,
                    "sh:minCount",
                    format!(
                        "Expected at least {} value(s){}, found {}",
                        min_c,
                        path_suffix(&path_str),
                        value_nodes.len()
                    ),
                );
            }
        }
        if let Some(max_c) = shape.max_count {
            if value_nodes.len() > max_c {
                emit(
                    out,
                    None,
                    "sh:maxCount",
                    format!(
                        "Expected at most {} value(s){}, found {}",
                        max_c,
                        path_suffix(&path_str),
                        value_nodes.len()
                    ),
                );
            }
        }

        // 2. Value set constraints (hasValue, uniqueLang)
        for req_val in &shape.has_values {
            if !value_nodes.contains(req_val) {
                emit(
                    out,
                    None,
                    "sh:hasValue",
                    format!(
                        "Missing required value {}{}",
                        req_val.short_label(),
                        path_suffix(&path_str)
                    ),
                );
            }
        }

        if shape.unique_lang {
            let mut seen_langs: HashMap<String, usize> = HashMap::new();
            for v in &value_nodes {
                if let RdfNode::Literal { lang: Some(l), .. } = v {
                    *seen_langs.entry(l.to_ascii_lowercase()).or_insert(0) += 1;
                }
            }
            for (lang, count) in seen_langs {
                if count > 1 {
                    emit(
                        out,
                        None,
                        "sh:uniqueLang",
                        format!(
                            "Language tag '@{}' used {} times{} (must be unique)",
                            lang,
                            count,
                            path_suffix(&path_str)
                        ),
                    );
                }
            }
        }

        // 3. Property pair constraints (equals, disjoint, lessThan, lessThanOrEquals)
        for eq_prop in &shape.equals_props {
            let other_vals: HashSet<&RdfNode> = self.data.objects(focus, eq_prop).iter().collect();
            let this_vals: HashSet<&RdfNode> = value_nodes.iter().collect();
            for v in &value_nodes {
                if !other_vals.contains(v) {
                    emit(
                        out,
                        Some(v),
                        "sh:equals",
                        format!("Value {} is missing from {}", v.short_label(), short_iri(eq_prop)),
                    );
                }
            }
            for &ov in &other_vals {
                if !this_vals.contains(ov) {
                    emit(
                        out,
                        Some(ov),
                        "sh:equals",
                        format!(
                            "Value {} present on {} is missing{}",
                            ov.short_label(),
                            short_iri(eq_prop),
                            path_suffix(&path_str)
                        ),
                    );
                }
            }
        }

        for dj_prop in &shape.disjoint_props {
            let other_vals = self.data.objects(focus, dj_prop);
            for v in &value_nodes {
                if other_vals.contains(v) {
                    emit(
                        out,
                        Some(v),
                        "sh:disjoint",
                        format!(
                            "Value {} must be disjoint from {}",
                            v.short_label(),
                            short_iri(dj_prop)
                        ),
                    );
                }
            }
        }

        for lt_prop in &shape.less_than_props {
            let other_vals = self.data.objects(focus, lt_prop);
            for v in &value_nodes {
                for ov in other_vals {
                    if compare_rdf_nodes(v, ov) != Some(std::cmp::Ordering::Less) {
                        emit(
                            out,
                            Some(v),
                            "sh:lessThan",
                            format!(
                                "Value {} must be < {} ({})",
                                v.short_label(),
                                ov.short_label(),
                                short_iri(lt_prop)
                            ),
                        );
                    }
                }
            }
        }

        for lte_prop in &shape.less_than_or_equals_props {
            let other_vals = self.data.objects(focus, lte_prop);
            for v in &value_nodes {
                for ov in other_vals {
                    if !matches!(
                        compare_rdf_nodes(v, ov),
                        Some(std::cmp::Ordering::Less | std::cmp::Ordering::Equal)
                    ) {
                        emit(
                            out,
                            Some(v),
                            "sh:lessThanOrEquals",
                            format!(
                                "Value {} must be <= {} ({})",
                                v.short_label(),
                                ov.short_label(),
                                short_iri(lte_prop)
                            ),
                        );
                    }
                }
            }
        }

        // 4. Qualified value shapes
        if let Some(q_shape_id) = &shape.qualified_shape {
            let matching = value_nodes
                .iter()
                .filter(|v| self.node_conforms_to_shape(q_shape_id, v, active_stack))
                .count();
            if let Some(q_min) = shape.qualified_min {
                if matching < q_min {
                    emit(
                        out,
                        None,
                        "sh:qualifiedMinCount",
                        format!(
                            "Expected at least {} value(s) conforming to {}, found {}",
                            q_min,
                            q_shape_id.short_label(),
                            matching
                        ),
                    );
                }
            }
            if let Some(q_max) = shape.qualified_max {
                if matching > q_max {
                    emit(
                        out,
                        None,
                        "sh:qualifiedMaxCount",
                        format!(
                            "Expected at most {} value(s) conforming to {}, found {}",
                            q_max,
                            q_shape_id.short_label(),
                            matching
                        ),
                    );
                }
            }
        }

        // 5. Per-value constraints
        for v in &value_nodes {
            // sh:class
            for cls in &shape.classes {
                if !self
                    .data
                    .has_class(v, cls, Some(&self.shapes_graph.subclasses_of))
                {
                    emit(
                        out,
                        Some(v),
                        "sh:class",
                        format!(
                            "Value {} is not an instance of {}",
                            v.short_label(),
                            short_iri(cls)
                        ),
                    );
                }
            }

            // sh:datatype
            for dt in &shape.datatypes {
                if !matches_datatype(v, dt) {
                    emit(
                        out,
                        Some(v),
                        "sh:datatype",
                        format!(
                            "Value {} does not have datatype {}",
                            v.short_label(),
                            short_iri(dt)
                        ),
                    );
                }
            }

            // sh:nodeKind
            for nk in &shape.node_kinds {
                if !matches_node_kind(v, nk) {
                    emit(
                        out,
                        Some(v),
                        "sh:nodeKind",
                        format!(
                            "Value {} does not match node kind {}",
                            v.short_label(),
                            short_iri(nk)
                        ),
                    );
                }
            }

            // Value ranges
            for bound in &shape.min_inclusive {
                if !matches!(
                    compare_rdf_nodes(v, bound),
                    Some(std::cmp::Ordering::Greater | std::cmp::Ordering::Equal)
                ) {
                    emit(
                        out,
                        Some(v),
                        "sh:minInclusive",
                        format!(
                            "Value {} is less than minimum {}",
                            v.short_label(),
                            bound.short_label()
                        ),
                    );
                }
            }
            for bound in &shape.max_inclusive {
                if !matches!(
                    compare_rdf_nodes(v, bound),
                    Some(std::cmp::Ordering::Less | std::cmp::Ordering::Equal)
                ) {
                    emit(
                        out,
                        Some(v),
                        "sh:maxInclusive",
                        format!(
                            "Value {} exceeds maximum {}",
                            v.short_label(),
                            bound.short_label()
                        ),
                    );
                }
            }
            for bound in &shape.min_exclusive {
                if compare_rdf_nodes(v, bound) != Some(std::cmp::Ordering::Greater) {
                    emit(
                        out,
                        Some(v),
                        "sh:minExclusive",
                        format!(
                            "Value {} must be strictly greater than {}",
                            v.short_label(),
                            bound.short_label()
                        ),
                    );
                }
            }
            for bound in &shape.max_exclusive {
                if compare_rdf_nodes(v, bound) != Some(std::cmp::Ordering::Less) {
                    emit(
                        out,
                        Some(v),
                        "sh:maxExclusive",
                        format!(
                            "Value {} must be strictly less than {}",
                            v.short_label(),
                            bound.short_label()
                        ),
                    );
                }
            }

            // String length & regex pattern
            if let Some(min_len) = shape.min_length {
                if matches!(v, RdfNode::Blank(_)) || v.string_value().chars().count() < min_len {
                    emit(
                        out,
                        Some(v),
                        "sh:minLength",
                        format!(
                            "Value {} length is shorter than {}",
                            v.short_label(),
                            min_len
                        ),
                    );
                }
            }
            if let Some(max_len) = shape.max_length {
                if matches!(v, RdfNode::Blank(_)) || v.string_value().chars().count() > max_len {
                    emit(
                        out,
                        Some(v),
                        "sh:maxLength",
                        format!("Value {} length exceeds {}", v.short_label(), max_len),
                    );
                }
            }
            for pat in &shape.patterns {
                let ok = match (&pat.regex, v) {
                    (_, RdfNode::Blank(_)) => false,
                    (Some(re), _) => re.is_match(v.string_value()),
                    (None, _) => false,
                };
                if !ok {
                    let flag_note = pat
                        .flags
                        .as_deref()
                        .map(|f| format!(" (flags: {})", f))
                        .unwrap_or_default();
                    emit(
                        out,
                        Some(v),
                        "sh:pattern",
                        format!(
                            "Value {} does not match pattern /{}/{}",
                            v.short_label(),
                            pat.pattern,
                            flag_note
                        ),
                    );
                }
            }

            // LanguageIn
            if let Some(allowed_langs) = &shape.language_in {
                let ok = match v {
                    RdfNode::Literal { lang: Some(l), .. } => {
                        let l_low = l.to_ascii_lowercase();
                        allowed_langs.iter().any(|al| {
                            l_low == *al || l_low.starts_with(&format!("{}-", al))
                        })
                    }
                    _ => false,
                };
                if !ok {
                    emit(
                        out,
                        Some(v),
                        "sh:languageIn",
                        format!(
                            "Value {} does not have an allowed language tag ({})",
                            v.short_label(),
                            allowed_langs.join(", ")
                        ),
                    );
                }
            }

            // sh:in
            for allowed in &shape.in_lists {
                if !allowed.contains(v) {
                    let preview: Vec<String> =
                        allowed.iter().take(6).map(|n| n.short_label()).collect();
                    emit(
                        out,
                        Some(v),
                        "sh:in",
                        format!(
                            "Value {} is not in allowed set [{}]",
                            v.short_label(),
                            preview.join(", ")
                        ),
                    );
                }
            }

            // Logical: sh:node, sh:not, sh:and, sh:or, sh:xone
            for ns in &shape.node_shapes {
                if !self.node_conforms_to_shape(ns, v, active_stack) {
                    emit(
                        out,
                        Some(v),
                        "sh:node",
                        format!(
                            "Value {} does not conform to shape {}",
                            v.short_label(),
                            ns.short_label()
                        ),
                    );
                }
            }
            for not_s in &shape.not_shapes {
                if self.node_conforms_to_shape(not_s, v, active_stack) {
                    emit(
                        out,
                        Some(v),
                        "sh:not",
                        format!(
                            "Value {} must NOT conform to shape {}",
                            v.short_label(),
                            not_s.short_label()
                        ),
                    );
                }
            }
            for and_list in &shape.and_lists {
                if !and_list
                    .iter()
                    .all(|s| self.node_conforms_to_shape(s, v, active_stack))
                {
                    emit(
                        out,
                        Some(v),
                        "sh:and",
                        format!(
                            "Value {} failed one or more shapes in sh:and",
                            v.short_label()
                        ),
                    );
                }
            }
            for or_list in &shape.or_lists {
                if !or_list
                    .iter()
                    .any(|s| self.node_conforms_to_shape(s, v, active_stack))
                {
                    emit(
                        out,
                        Some(v),
                        "sh:or",
                        format!("Value {} did not match any shape in sh:or", v.short_label()),
                    );
                }
            }
            for xone_list in &shape.xone_lists {
                let matched = xone_list
                    .iter()
                    .filter(|s| self.node_conforms_to_shape(s, v, active_stack))
                    .count();
                if matched != 1 {
                    emit(
                        out,
                        Some(v),
                        "sh:xone",
                        format!(
                            "Value {} matched {} shapes in sh:xone (expected exactly 1)",
                            v.short_label(),
                            matched
                        ),
                    );
                }
            }

            // Nested sh:property on each value node (for NodeShape, value_nodes == [focus])
            for prop_shape_id in &shape.property_shapes {
                if let Some(prop_shape) = self.shapes.get(prop_shape_id) {
                    let key = (prop_shape_id.clone(), v.clone());
                    if active_stack.insert(key.clone()) {
                        self.validate_node_against_shape(prop_shape, v, out, active_stack);
                        active_stack.remove(&key);
                    }
                }
            }

            // sh:closed
            if shape.closed {
                let mut allowed_preds: HashSet<&str> =
                    shape.ignored_properties.iter().map(|s| s.as_str()).collect();
                for prop_shape_id in &shape.property_shapes {
                    if let Some(ps) = self.shapes.get(prop_shape_id) {
                        if let Some(pred) = ps.path.as_ref().and_then(|p| p.direct_predicate()) {
                            allowed_preds.insert(pred);
                        }
                    }
                }
                if let Some(pred_map) = self.data.spo.get(v) {
                    for (pred, objs) in pred_map {
                        if !allowed_preds.contains(pred.as_str()) {
                            for obj in objs {
                                out.push(ShaclValidationResult {
                                    severity: shape.severity,
                                    focus_node: v.to_darkstar_term(),
                                    focus_raw: v.clone(),
                                    result_path: Some(short_iri(pred)),
                                    value: Some(obj.to_darkstar_term()),
                                    value_raw: Some(obj.clone()),
                                    source_shape: shape.id.to_darkstar_term(),
                                    source_shape_raw: shape.id.clone(),
                                    constraint_component: "sh:closed".to_string(),
                                    message: shape.format_message(format!(
                                        "Predicate {} is not allowed on closed shape {}",
                                        short_iri(pred),
                                        shape.id.short_label()
                                    )),
                                });
                            }
                        }
                    }
                }
            }
        }
    }
}

fn path_suffix(path: &Option<String>) -> String {
    match path {
        Some(p) => format!(" on path {}", p),
        None => String::new(),
    }
}

fn is_numeric_datatype(dt: &str) -> bool {
    matches!(
        dt,
        "http://www.w3.org/2001/XMLSchema#integer"
            | "http://www.w3.org/2001/XMLSchema#decimal"
            | "http://www.w3.org/2001/XMLSchema#float"
            | "http://www.w3.org/2001/XMLSchema#double"
            | "http://www.w3.org/2001/XMLSchema#int"
            | "http://www.w3.org/2001/XMLSchema#long"
            | "http://www.w3.org/2001/XMLSchema#short"
            | "http://www.w3.org/2001/XMLSchema#byte"
            | "http://www.w3.org/2001/XMLSchema#nonNegativeInteger"
            | "http://www.w3.org/2001/XMLSchema#positiveInteger"
            | "http://www.w3.org/2001/XMLSchema#unsignedLong"
            | "http://www.w3.org/2001/XMLSchema#unsignedInt"
            | "http://www.w3.org/2001/XMLSchema#unsignedShort"
            | "http://www.w3.org/2001/XMLSchema#unsignedByte"
            | "http://www.w3.org/2001/XMLSchema#nonPositiveInteger"
            | "http://www.w3.org/2001/XMLSchema#negativeInteger"
    )
}

fn is_valid_lexical_for_datatype(lex: &str, dt: &str) -> bool {
    let s = lex.trim();
    match dt {
        "http://www.w3.org/2001/XMLSchema#boolean" => matches!(s, "true" | "false" | "1" | "0"),
        "http://www.w3.org/2001/XMLSchema#integer"
        | "http://www.w3.org/2001/XMLSchema#int"
        | "http://www.w3.org/2001/XMLSchema#long"
        | "http://www.w3.org/2001/XMLSchema#short"
        | "http://www.w3.org/2001/XMLSchema#byte" => s.parse::<i128>().is_ok(),
        "http://www.w3.org/2001/XMLSchema#nonNegativeInteger"
        | "http://www.w3.org/2001/XMLSchema#unsignedLong"
        | "http://www.w3.org/2001/XMLSchema#unsignedInt" => s.parse::<u128>().is_ok(),
        "http://www.w3.org/2001/XMLSchema#positiveInteger" => {
            s.parse::<u128>().is_ok_and(|v| v >= 1)
        }
        "http://www.w3.org/2001/XMLSchema#decimal"
        | "http://www.w3.org/2001/XMLSchema#float"
        | "http://www.w3.org/2001/XMLSchema#double" => s.parse::<f64>().is_ok(),
        _ => true,
    }
}

fn matches_datatype(node: &RdfNode, expected_dt: &str) -> bool {
    match node {
        RdfNode::Literal { lexical, datatype, .. } => {
            datatype == expected_dt && is_valid_lexical_for_datatype(lexical, expected_dt)
        }
        _ => false,
    }
}

fn matches_node_kind(node: &RdfNode, kind: &str) -> bool {
    match (kind, node) {
        (SH_IRI, RdfNode::Iri(_)) => true,
        (SH_BLANK_NODE, RdfNode::Blank(_)) => true,
        (SH_LITERAL, RdfNode::Literal { .. }) => true,
        (SH_BLANK_NODE_OR_IRI, RdfNode::Blank(_) | RdfNode::Iri(_)) => true,
        (SH_BLANK_NODE_OR_LITERAL, RdfNode::Blank(_) | RdfNode::Literal { .. }) => true,
        (SH_IRI_OR_LITERAL, RdfNode::Iri(_) | RdfNode::Literal { .. }) => true,
        _ => false,
    }
}

fn compare_rdf_nodes(a: &RdfNode, b: &RdfNode) -> Option<std::cmp::Ordering> {
    if let (Some(fa), Some(fb)) = (a.as_f64(), b.as_f64()) {
        return fa.partial_cmp(&fb);
    }
    match (a, b) {
        (
            RdfNode::Literal {
                lexical: la,
                datatype: dta,
                lang: None,
            },
            RdfNode::Literal {
                lexical: lb,
                datatype: dtb,
                lang: None,
            },
        ) if dta == dtb => Some(la.cmp(lb)),
        (RdfNode::Iri(ia), RdfNode::Iri(ib)) => Some(ia.cmp(ib)),
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// Public Entry Points
// ---------------------------------------------------------------------------

/// Standard Turtle preamble with common prefixes for SHACL authoring.
pub const DEFAULT_SHAPES_TURTLE: &str = "\
@prefix rdf:  <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .
@prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .
@prefix owl:  <http://www.w3.org/2002/07/owl#> .
@prefix xsd:  <http://www.w3.org/2001/XMLSchema#> .
@prefix sh:   <http://www.w3.org/ns/shacl#> .
@prefix ex:   <http://example.org/shapes#> .

# 예시: 모든 owl:NamedIndividual 은 최소 1개의 rdfs:label 을 가져야 함 (경고)
# Example: Warn when an owl:NamedIndividual is missing an rdfs:label
ex:LabeledIndividualShape
    a sh:NodeShape ;
    sh:targetClass owl:NamedIndividual ;
    sh:property [
        sh:path rdfs:label ;
        sh:minCount 1 ;
        sh:severity sh:Warning ;
        sh:message \"개체에 rdfs:label 이 누락되었습니다 (Missing rdfs:label)\"
    ] .
";

/// Parses a SHACL Shapes document (Turtle, N-Triples, or RDF/XML), auto-injecting
/// `rdf:`, `rdfs:`, `owl:`, `xsd:`, `sh:` prefixes for Turtle snippets if omitted.
pub fn parse_shapes_document(text: &str) -> Result<DarkstarGraph, String> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Ok(FastGraph::new());
    }

    let format = crate::core::io::OntologyFormat::detect(None, trimmed)?;
    let mut g = FastGraph::new();

    if format == crate::core::io::OntologyFormat::Turtle {
        let mut preamble = String::new();
        for (pfx, ns) in crate::vocab::STANDARD_PREFIXES {
            let needle_at = format!("@prefix {}:", pfx);
            let needle_sp = format!("PREFIX {}:", pfx.to_ascii_uppercase());
            let low = trimmed.to_ascii_lowercase();
            if !low.contains(&needle_at) && !trimmed.to_ascii_uppercase().contains(&needle_sp) {
                preamble.push_str(&format!("@prefix {}: <{}> .\n", pfx, ns));
            }
        }
        let combined = if preamble.is_empty() {
            trimmed.to_string()
        } else {
            format!("{}\n{}", preamble, trimmed)
        };
        crate::core::io::parse_into(&mut g, &combined, format, None)
            .map_err(|e| format!("SHACL Turtle 구문 오류 (Syntax error): {}", e))?;
    } else {
        crate::core::io::parse_into(&mut g, trimmed, format, None)
            .map_err(|e| format!("SHACL 파싱 오류 (Parse error): {}", e))?;
    }

    Ok(g)
}

/// Validates `data_graph` against `shapes_graph` (and optionally also shapes found inside `data_graph`).
pub fn validate(
    data_graph: &DarkstarGraph,
    shapes_graph: &DarkstarGraph,
    include_shapes_from_data: bool,
) -> ShaclReport {
    let start = Instant::now();

    let merged_shapes;
    let effective_shapes_graph = if include_shapes_from_data {
        let mut g = shapes_graph.clone();
        for t in data_graph.triples().flatten() {
            let _ = g.insert(t.s(), t.p(), t.o());
        }
        merged_shapes = g;
        &merged_shapes
    } else {
        shapes_graph
    };

    let data_idx = IndexedGraph::from_sophia(data_graph);
    let shapes_idx = IndexedGraph::from_sophia(effective_shapes_graph);
    let shapes = extract_shapes(&shapes_idx);

    let ctx = ValidationCtx {
        data: &data_idx,
        shapes_graph: &shapes_idx,
        shapes: &shapes,
    };

    let mut results = Vec::new();
    let mut checked_focus_nodes = HashSet::new();
    let mut active_shapes_count = 0usize;

    for shape in shapes.values() {
        if shape.deactivated {
            continue;
        }
        let targets = ctx.resolve_targets(shape);
        if targets.is_empty() && !shape.has_targets() {
            // Referenced helper shape (via sh:property / sh:node / sh:or), not top-level targeted
            continue;
        }
        active_shapes_count += 1;
        for focus in targets {
            checked_focus_nodes.insert(focus.clone());
            let mut active_stack = HashSet::new();
            active_stack.insert((shape.id.clone(), focus.clone()));
            ctx.validate_node_against_shape(shape, &focus, &mut results, &mut active_stack);
        }
    }

    // Sort results: Violation first, then Warning, then Info; then focus node & path
    results.sort_by(|a, b| {
        b.severity
            .cmp(&a.severity)
            .then_with(|| a.focus_node.cmp(&b.focus_node))
            .then_with(|| a.result_path.cmp(&b.result_path))
            .then_with(|| a.constraint_component.cmp(&b.constraint_component))
    });

    let mut violation_count = 0;
    let mut warning_count = 0;
    let mut info_count = 0;
    for r in &results {
        match r.severity {
            ShaclSeverity::Violation => violation_count += 1,
            ShaclSeverity::Warning => warning_count += 1,
            ShaclSeverity::Info => info_count += 1,
        }
    }

    ShaclReport {
        conforms: results.is_empty(),
        violation_count,
        warning_count,
        info_count,
        shapes_count: active_shapes_count,
        focus_nodes_checked: checked_focus_nodes.len(),
        results,
        elapsed: start.elapsed(),
    }
}

/// Generates starter SHACL `NodeShape` definitions in Turtle by inspecting classes,
/// `rdfs:domain`, `rdfs:range`, `owl:FunctionalProperty`, and actual instance properties
/// in `data_graph`.
pub fn generate_shapes_from_ontology(data_graph: &DarkstarGraph) -> String {
    let idx = IndexedGraph::from_sophia(data_graph);

    let mut classes: BTreeSet<String> = BTreeSet::new();
    for c_type in [OWL_CLASS, RDFS_CLASS] {
        for s in idx.subjects(RDF_TYPE, &RdfNode::Iri(c_type.to_string())) {
            if let Some(iri) = s.as_iri() {
                if !is_builtin_vocab(iri) {
                    classes.insert(iri.to_string());
                }
            }
        }
    }
    // Also discover classes used as `rdf:type` of individuals
    if classes.is_empty() {
        if let Some(type_objs) = idx.by_predicate_objects.get(RDF_TYPE) {
            for o in type_objs {
                if let Some(iri) = o.as_iri() {
                    if !is_builtin_vocab(iri) {
                        classes.insert(iri.to_string());
                    }
                }
            }
        }
    }

    // Functional properties
    let functional_props: HashSet<String> = idx
        .subjects(RDF_TYPE, &RdfNode::Iri(OWL_FUNCTIONAL_PROPERTY.to_string()))
        .iter()
        .filter_map(|n| n.as_iri().map(|s| s.to_string()))
        .collect();

    let obj_props: HashSet<String> = idx
        .subjects(RDF_TYPE, &RdfNode::Iri(OWL_OBJECT_PROPERTY.to_string()))
        .iter()
        .filter_map(|n| n.as_iri().map(|s| s.to_string()))
        .collect();

    let data_props: HashSet<String> = idx
        .subjects(RDF_TYPE, &RdfNode::Iri(OWL_DATATYPE_PROPERTY.to_string()))
        .iter()
        .filter_map(|n| n.as_iri().map(|s| s.to_string()))
        .collect();

    // Domain & Range maps
    let mut domain_props: HashMap<String, BTreeSet<String>> = HashMap::new();
    if let Some(dom_subjs) = idx.by_predicate_subjects.get(RDFS_DOMAIN) {
        for p_node in dom_subjs {
            if let Some(p_iri) = p_node.as_iri() {
                for dom in idx.objects(p_node, RDFS_DOMAIN) {
                    if let Some(c_iri) = dom.as_iri() {
                        domain_props
                            .entry(c_iri.to_string())
                            .or_default()
                            .insert(p_iri.to_string());
                    }
                }
            }
        }
    }

    let mut out = String::new();
    out.push_str("@prefix rdf:  <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .\n");
    out.push_str("@prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .\n");
    out.push_str("@prefix owl:  <http://www.w3.org/2002/07/owl#> .\n");
    out.push_str("@prefix xsd:  <http://www.w3.org/2001/XMLSchema#> .\n");
    out.push_str("@prefix sh:   <http://www.w3.org/ns/shacl#> .\n");
    out.push_str("@prefix shapes: <http://darkstar.local/shapes#> .\n\n");

    if classes.is_empty() {
        out.push_str("# 현재 온톨로지에서 사용자 정의 클래스를 찾지 못했습니다. 기본 예제를 생성합니다.\n");
        return DEFAULT_SHAPES_TURTLE.to_string();
    }

    out.push_str("# 현재 온톨로지의 클래스 및 속성 스키마에서 자동 생성된 SHACL Shapes 입니다.\n");
    out.push_str("# 필요에 따라 sh:minCount, sh:pattern 등의 제약조건을 자유롭게 수정하세요.\n\n");

    for (idx_num, cls_iri) in classes.iter().take(25).enumerate() {
        let local = sanitize_local_name(&short_iri(cls_iri));
        let shape_name = if local.is_empty() {
            format!("AutoShape_{}", idx_num + 1)
        } else {
            format!("{}Shape", local)
        };

        // Gather properties via rdfs:domain OR observed on instances of this class
        let mut props: BTreeSet<String> = domain_props.get(cls_iri).cloned().unwrap_or_default();
        let instances = idx.subjects(RDF_TYPE, &RdfNode::Iri(cls_iri.clone()));
        for inst in instances.iter().take(50) {
            if let Some(pmap) = idx.spo.get(inst) {
                for p in pmap.keys() {
                    if !is_builtin_vocab(p) && props.len() < 12 {
                        props.insert(p.clone());
                    }
                }
            }
        }

        out.push_str(&format!("shapes:{}\n", shape_name));
        out.push_str("    a sh:NodeShape ;\n");
        out.push_str(&format!("    sh:targetClass <{}> ;\n", cls_iri));
        out.push_str("    sh:property [\n");
        out.push_str("        sh:path rdfs:label ;\n");
        out.push_str("        sh:minCount 1 ;\n");
        out.push_str("        sh:severity sh:Warning ;\n");
        out.push_str(&format!(
            "        sh:message \"{} 인스턴스에 rdfs:label 이 없습니다.\"\n",
            short_iri(cls_iri)
        ));
        out.push_str("    ]");

        for prop_iri in &props {
            let p_node = RdfNode::Iri(prop_iri.clone());
            let range = idx
                .objects(&p_node, RDFS_RANGE)
                .iter()
                .find_map(|n| n.as_iri());
            let is_func = functional_props.contains(prop_iri);
            let is_obj = obj_props.contains(prop_iri);
            let is_data = data_props.contains(prop_iri);

            out.push_str(" ;\n    sh:property [\n");
            out.push_str(&format!("        sh:path <{}>", prop_iri));

            if is_func {
                out.push_str(" ;\n        sh:maxCount 1");
            }
            if let Some(r_iri) = range {
                if r_iri.starts_with(XSD) || r_iri == RDF_LANG_STRING {
                    out.push_str(&format!(" ;\n        sh:datatype <{}>", r_iri));
                } else if !is_builtin_vocab(r_iri) {
                    out.push_str(&format!(" ;\n        sh:class <{}>", r_iri));
                }
            } else if is_obj {
                out.push_str(" ;\n        sh:nodeKind sh:BlankNodeOrIRI");
            } else if is_data {
                out.push_str(" ;\n        sh:nodeKind sh:Literal");
            }
            out.push_str("\n    ]");
        }

        out.push_str(" .\n\n");
    }

    out
}

fn is_builtin_vocab(iri: &str) -> bool {
    iri.starts_with(RDF)
        || iri.starts_with(RDFS)
        || iri.starts_with(OWL)
        || iri.starts_with(XSD)
        || iri.starts_with(SHACL)
        || iri == RDF_PROPERTY
}

fn sanitize_local_name(s: &str) -> String {
    let tail = s.rsplit_once(':').map(|(_, r)| r).unwrap_or(s);
    tail.chars()
        .filter(|c| c.is_alphanumeric() || *c == '_')
        .collect()
}

// ---------------------------------------------------------------------------
// Unit Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_data(ttl: &str) -> DarkstarGraph {
        parse_shapes_document(ttl).expect("valid test turtle")
    }

    #[test]
    fn validates_cardinality_datatype_range_and_pattern() {
        let data = parse_data(
            r#"
            @prefix ex: <http://example.org/> .
            @prefix xsd: <http://www.w3.org/2001/XMLSchema#> .

            ex:Alice a ex:Person ;
                ex:name "Alice" ;
                ex:age 30 ;
                ex:email "alice@example.org" .

            ex:Bob a ex:Person ;
                ex:age -5 ;
                ex:email "not-an-email" .
            "#,
        );

        let shapes = parse_data(
            r#"
            @prefix ex: <http://example.org/> .
            @prefix sh: <http://www.w3.org/ns/shacl#> .
            @prefix xsd: <http://www.w3.org/2001/XMLSchema#> .

            ex:PersonShape a sh:NodeShape ;
                sh:targetClass ex:Person ;
                sh:property [
                    sh:path ex:name ;
                    sh:minCount 1 ;
                    sh:datatype xsd:string ;
                ] ;
                sh:property [
                    sh:path ex:age ;
                    sh:datatype xsd:integer ;
                    sh:minInclusive 0 ;
                    sh:maxInclusive 150 ;
                ] ;
                sh:property [
                    sh:path ex:email ;
                    sh:datatype xsd:string ;
                    sh:pattern "^[^@]+@[^@]+\\.[^@]+$" ;
                ] .
            "#,
        );

        let report = validate(&data, &shapes, false);
        assert!(!report.conforms);
        assert_eq!(report.focus_nodes_checked, 2);
        // Alice conforms completely (including plain string email containing '@'); Bob has 3 violations
        assert_eq!(report.violation_count, 3);
        assert!(report
            .results
            .iter()
            .all(|r| r.focus_node == "i:http://example.org/Bob"));
    }

    #[test]
    fn validates_subclass_targets_paths_and_closed_shapes() {
        let data = parse_data(
            r#"
            @prefix ex: <http://example.org/> .
            @prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .

            ex:Employee rdfs:subClassOf ex:Person .
            ex:Carol a ex:Employee ;
                rdfs:label "Carol"@en ;
                ex:worksFor ex:Acme ;
                ex:unexpectedProp "oops" .
            ex:Acme a ex:Organization .
            "#,
        );

        let shapes = parse_data(
            r#"
            @prefix ex: <http://example.org/> .
            @prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .
            @prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .
            @prefix sh: <http://www.w3.org/ns/shacl#> .

            ex:PersonShape a sh:NodeShape ;
                sh:targetClass ex:Person ;
                sh:closed true ;
                sh:ignoredProperties ( rdf:type rdfs:label ) ;
                sh:property [
                    sh:path ex:worksFor ;
                    sh:class ex:Company ;
                    sh:severity sh:Warning ;
                ] .
            "#,
        );

        let report = validate(&data, &shapes, false);
        assert!(!report.conforms);
        // 1 closed violation (ex:unexpectedProp) + 1 warning (ex:Acme is Organization, not Company)
        assert_eq!(report.violation_count, 1);
        assert_eq!(report.warning_count, 1);
        let severities = report.node_severities();
        assert_eq!(
            severities.get("i:http://example.org/Carol"),
            Some(&ShaclSeverity::Violation)
        );
    }

    #[test]
    fn validates_logical_or_and_sequence_path() {
        let data = parse_data(
            r#"
            @prefix ex: <http://example.org/> .
            ex:Item1 a ex:Product ; ex:price 100 ; ex:maker ex:M1 .
            ex:M1 ex:country "KR" .

            ex:Item2 a ex:Product ; ex:price "free" ; ex:maker ex:M2 .
            ex:M2 ex:country "INVALID" .
            "#,
        );

        let shapes = parse_data(
            r#"
            @prefix ex: <http://example.org/> .
            @prefix sh: <http://www.w3.org/ns/shacl#> .
            @prefix xsd: <http://www.w3.org/2001/XMLSchema#> .

            ex:IntShape a sh:NodeShape ; sh:datatype xsd:integer .
            ex:FreeShape a sh:NodeShape ; sh:hasValue "free" .

            ex:ProductShape a sh:NodeShape ;
                sh:targetClass ex:Product ;
                sh:property [
                    sh:path ex:price ;
                    sh:or ( ex:IntShape ex:FreeShape ) ;
                ] ;
                sh:property [
                    sh:path ( ex:maker ex:country ) ;
                    sh:in ( "KR" "US" "JP" ) ;
                ] .
            "#,
        );

        let report = validate(&data, &shapes, false);
        assert!(!report.conforms);
        assert_eq!(report.violation_count, 1);
        assert_eq!(report.results[0].focus_node, "i:http://example.org/Item2");
        assert_eq!(report.results[0].constraint_component, "sh:in");

        // Exported W3C ValidationReport must itself be valid parseable Turtle
        let exported = report.to_validation_report_turtle();
        let parsed_report = parse_shapes_document(&exported).expect("valid W3C report turtle");
        assert!(parsed_report.triples().count() >= 5);
    }

    #[test]
    fn generates_shapes_from_ontology_and_validates() {
        let data = parse_data(
            r#"
            @prefix ex: <http://example.org/> .
            @prefix owl: <http://www.w3.org/2002/07/owl#> .
            @prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .
            @prefix xsd: <http://www.w3.org/2001/XMLSchema#> .

            ex:Book a owl:Class .
            ex:isbn a owl:DatatypeProperty , owl:FunctionalProperty ;
                rdfs:domain ex:Book ;
                rdfs:range xsd:string .

            ex:B1 a ex:Book ;
                rdfs:label "Rust in Action" ;
                ex:isbn "111" , "222" .

            ex:B2 a ex:Book ;
                ex:isbn "333" .
            "#,
        );

        let generated_ttl = generate_shapes_from_ontology(&data);
        let shapes = parse_shapes_document(&generated_ttl).expect("generated shapes parse cleanly");
        let report = validate(&data, &shapes, false);
        // B1 violates functional maxCount 1 on ex:isbn; B2 triggers Warning for missing rdfs:label
        assert_eq!(report.violation_count, 1);
        assert_eq!(report.warning_count, 1);
    }
}
