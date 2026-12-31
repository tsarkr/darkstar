//! How entities are named on screen, following Protégé's View menu: by IRI short name,
//! prefixed name or annotation value (`rdfs:label`, `skos:prefLabel`, …). Display only:
//! IRIs in the ontology never change.

use std::cmp::Reverse;
use std::collections::HashMap;
use once_cell::sync::Lazy;
use regex::Regex;
use serde::{Deserialize, Serialize};
use sophia::api::prelude::*;
use sophia::api::term::matcher::Any;
use crate::memory::DarkstarGraph;
use crate::rules::extract_str;

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum EntityRendering {
    /// Short names in trees and the graph, `rdfs:label` in query and validation results.
    #[default]
    Automatic,
    ShortName,
    PrefixedName,
    Label,
    LabelAndName,
    FullIri,
}

impl EntityRendering {
    pub const ALL: [Self; 6] =
        [Self::Automatic, Self::ShortName, Self::PrefixedName, Self::Label, Self::LabelAndName, Self::FullIri];

    fn uses_labels(self) -> bool {
        matches!(self, Self::Label | Self::LabelAndName)
    }
}

/// View choices remembered between sessions.
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
#[serde(default)]
pub struct ViewSettings {
    pub rendering: EntityRendering,
    /// Annotation properties (bare IRIs) that supply labels, most preferred first.
    pub label_properties: Vec<String>,
    /// Preferred label languages, most preferred first; empty follows the UI language.
    pub label_languages: Vec<String>,
    /// Class and property trees show only stated axioms, without inferred ones.
    pub asserted_hierarchy: bool,
}

impl Default for ViewSettings {
    fn default() -> Self {
        Self {
            rendering: EntityRendering::default(),
            label_properties: vec![
                crate::vocab::RDFS_LABEL.to_string(),
                "http://www.w3.org/2004/02/skos/core#prefLabel".to_string(),
            ],
            label_languages: Vec::new(),
            asserted_hierarchy: false,
        }
    }
}

/// Fallback prefixes for files that do not declare their own.
const WELL_KNOWN_PREFIXES: &[(&str, &str)] = &[
    ("skos", "http://www.w3.org/2004/02/skos/core#"),
    ("dc", "http://purl.org/dc/elements/1.1/"),
    ("dcterms", "http://purl.org/dc/terms/"),
    ("foaf", "http://xmlns.com/foaf/0.1/"),
    ("prov", "http://www.w3.org/ns/prov#"),
    ("schema", "http://schema.org/"),
    ("crm", "http://www.cidoc-crm.org/cidoc-crm/"),
];

/// Prefix declarations in an ontology document (Turtle, RDF/XML, OWL/XML or JSON-LD).
/// The parsers do not keep them, so they are read from the text.
pub fn extract_prefixes(data: &str, format: crate::core::io::OntologyFormat) -> Vec<(String, String)> {
    use crate::core::io::OntologyFormat as F;
    static TURTLE: Lazy<Regex> = Lazy::new(|| Regex::new(r"(?im)^\s*@?prefix\s+([\w.-]*):\s*<([^<>\s]+)>").unwrap());
    static XMLNS: Lazy<Regex> = Lazy::new(|| Regex::new(r#"\sxmlns(?::([\w.-]+))?\s*=\s*["']([^"'&]+)["']"#).unwrap());
    static OWLXML: Lazy<Regex> = Lazy::new(|| Regex::new(r#"<Prefix\s+name\s*=\s*"([^"]*)"\s+IRI\s*=\s*"([^"&]+)""#).unwrap());
    static JSONLD: Lazy<Regex> = Lazy::new(|| Regex::new(r#""([\w.-]+)"\s*:\s*"(https?://[^"\s]*[#/])""#).unwrap());

    let patterns: &[&Lazy<Regex>] = match format {
        F::Turtle => &[&TURTLE],
        F::RdfXml => &[&XMLNS],
        F::OwlXml => &[&OWLXML, &XMLNS],
        F::JsonLd => &[&JSONLD],
        F::NTriples => &[],
    };
    // Declarations sit at the top; do not scan the whole of a huge file.
    let mut end = data.len().min(256 * 1024);
    while !data.is_char_boundary(end) { end -= 1; }
    let head = &data[..end];

    let mut out: Vec<(String, String)> = Vec::new();
    for pattern in patterns {
        for c in pattern.captures_iter(head) {
            let name = c.get(1).map_or("", |m| m.as_str());
            if !out.iter().any(|(n, _)| n == name) {
                out.push((name.to_string(), c[2].to_string()));
            }
        }
    }
    out
}

/// Local name of an IRI or readable form of a literal / blank node (Darkstar term string).
pub fn short_name(term: &str) -> String {
    if let Some(raw) = term.strip_prefix("l:") {
        if let Some(idx) = raw.rfind("^^") {
            format!("\"{}\"^^{}", &raw[..idx], local_name(&raw[idx + 2..]))
        } else if let Some(idx) = raw.rfind('@') {
            format!("\"{}\"@{}", &raw[..idx], &raw[idx + 1..])
        } else {
            format!("\"{}\"", raw)
        }
    } else if let Some(bnode) = term.strip_prefix("b:") {
        format!("_:{}", bnode)
    } else {
        local_name(term.strip_prefix("i:").unwrap_or(term)).to_string()
    }
}

fn local_name(iri: &str) -> &str {
    let tail = iri.rsplit('/').next().unwrap_or(iri);
    tail.rsplit('#').next().unwrap_or(tail)
}

/// Turns Darkstar term strings into display text according to [`ViewSettings`].
#[derive(Default)]
pub struct EntityRenderer {
    mode: EntityRendering,
    /// (prefix, namespace), longest namespace first.
    prefixes: Vec<(String, String)>,
    /// Best label per entity; only filled for the label modes.
    labels: HashMap<String, String>,
}

impl EntityRenderer {
    pub fn new(view: &ViewSettings, ui_language: &str, prefixes: &[(String, String)], graph: &DarkstarGraph) -> Self {
        let mut all: Vec<(String, String)> = prefixes.to_vec();
        for (name, ns) in crate::vocab::STANDARD_PREFIXES.iter().chain(WELL_KNOWN_PREFIXES) {
            // The file's own declarations win, both for a name and for a namespace.
            if !all.iter().any(|(n, i)| n == name || i == ns) {
                all.push((name.to_string(), ns.to_string()));
            }
        }
        all.sort_by_key(|(_, ns)| Reverse(ns.len()));
        let labels = if view.rendering.uses_labels() { collect_labels(view, ui_language, graph) } else { HashMap::new() };
        Self { mode: view.rendering, prefixes: all, labels }
    }

    pub fn mode(&self) -> EntityRendering {
        self.mode
    }

    pub fn render(&self, term: &str) -> String {
        let Some(iri) = term.strip_prefix("i:") else { return short_name(term) };
        match self.mode {
            EntityRendering::Automatic | EntityRendering::ShortName => short_name(term),
            EntityRendering::PrefixedName => self.prefixed(iri).unwrap_or_else(|| short_name(term)),
            EntityRendering::Label => self.labels.get(term).cloned().unwrap_or_else(|| short_name(term)),
            EntityRendering::LabelAndName => {
                let name = short_name(term);
                match self.labels.get(term) {
                    Some(label) if *label != name => format!("{} ({})", label, name),
                    _ => name,
                }
            }
            EntityRendering::FullIri => iri.to_string(),
        }
    }

    pub fn prefixed(&self, iri: &str) -> Option<String> {
        self.prefixes.iter().find_map(|(name, ns)| {
            let local = iri.strip_prefix(ns.as_str())?;
            (!local.is_empty() && !local.contains(['/', '#'])).then(|| format!("{}:{}", name, local))
        })
    }

    /// Bare IRI for `prefix:name`, `<iri>` or a full IRI typed by the user.
    pub fn resolve(&self, text: &str) -> Option<String> {
        let text = text.trim();
        let bare = text.strip_prefix('<').and_then(|t| t.strip_suffix('>')).unwrap_or(text);
        if bare.contains(char::is_whitespace) { return None; }
        if bare.contains("://") || bare.starts_with("urn:") { return Some(bare.to_string()); }
        let (name, local) = bare.split_once(':')?;
        let (_, ns) = self.prefixes.iter().find(|(n, _)| n == name)?;
        (!local.is_empty()).then(|| format!("{}{}", ns, local))
    }

    /// Orders entities the way they read on screen. `Automatic` keeps IRI order.
    pub fn sort(&self, terms: &mut [String]) {
        if self.mode != EntityRendering::Automatic {
            terms.sort_by_cached_key(|t| self.render(t).to_lowercase());
        }
    }
}

fn collect_labels(view: &ViewSettings, ui_language: &str, graph: &DarkstarGraph) -> HashMap<String, String> {
    let ui = [ui_language.to_string()];
    let languages: &[String] = if view.label_languages.is_empty() { &ui } else { &view.label_languages };
    // Listed languages first, then untagged labels, then any other language.
    let language_rank = |tag: Option<&str>| match tag {
        None => languages.len(),
        Some(tag) => {
            let tag = tag.to_ascii_lowercase();
            languages
                .iter()
                .position(|l| {
                    let l = l.to_ascii_lowercase();
                    tag == l || tag.strip_prefix(&l).is_some_and(|rest| rest.starts_with('-'))
                })
                .unwrap_or(languages.len() + 1)
        }
    };

    let mut best: HashMap<String, (usize, usize, String)> = HashMap::new();
    for (property_rank, property) in view.label_properties.iter().enumerate() {
        let predicate = crate::graph_util::term(property);
        for t in graph.triples_matching(Any, Some(&predicate), Any).flatten() {
            let object = t.o();
            let Some(text) = object.lexical_form() else { continue };
            if text.trim().is_empty() { continue; }
            let tag = object.language_tag();
            // The text itself breaks ties, so the choice does not depend on triple order.
            let candidate = (property_rank, language_rank(tag.as_ref().map(|t| t.as_str())), text.trim().to_string());
            match best.entry(extract_str(&t.s())) {
                std::collections::hash_map::Entry::Vacant(e) => { e.insert(candidate); }
                std::collections::hash_map::Entry::Occupied(mut e) => {
                    if candidate < *e.get() { e.insert(candidate); }
                }
            }
        }
    }
    best.into_iter().map(|(entity, (_, _, text))| (entity, text)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::io::OntologyFormat as F;

    const TTL: &str = r#"
        @prefix ex: <http://example.org/> .
        @prefix sub: <http://example.org/sub#> .
        @prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .
        @prefix skos: <http://www.w3.org/2004/02/skos/core#> .
        ex:A rdfs:label "Person"@en-US, "사람"@ko, "plain" ; skos:prefLabel "Human"@en .
        ex:B skos:prefLabel "Bee"@fr .
        sub:C rdfs:label "C" .
    "#;

    fn renderer(change: impl FnOnce(&mut ViewSettings)) -> EntityRenderer {
        let mut g = DarkstarGraph::new();
        crate::core::io::parse_into(&mut g, TTL, F::Turtle, None).unwrap();
        let mut view = ViewSettings::default();
        change(&mut view);
        EntityRenderer::new(&view, "ko", &extract_prefixes(TTL, F::Turtle), &g)
    }

    #[test]
    fn each_mode_names_entities() {
        let show = |mode, t: &str| renderer(|v| v.rendering = mode).render(t);
        let a = "i:http://example.org/A";
        assert_eq!(show(EntityRendering::Automatic, a), "A");
        assert_eq!(show(EntityRendering::ShortName, a), "A");
        assert_eq!(show(EntityRendering::PrefixedName, a), "ex:A");
        assert_eq!(show(EntityRendering::PrefixedName, "i:http://example.org/sub#C"), "sub:C");
        assert_eq!(show(EntityRendering::PrefixedName, "i:http://nowhere.test/x/Y"), "Y");
        assert_eq!(show(EntityRendering::Label, a), "사람");
        assert_eq!(show(EntityRendering::LabelAndName, a), "사람 (A)");
        assert_eq!(show(EntityRendering::LabelAndName, "i:http://example.org/sub#C"), "C");
        assert_eq!(show(EntityRendering::Label, "i:http://example.org/none"), "none");
        assert_eq!(show(EntityRendering::FullIri, a), "http://example.org/A");
        assert_eq!(show(EntityRendering::FullIri, "l:hi@en"), "\"hi\"@en");
    }

    #[test]
    fn label_choice_follows_property_then_language_order() {
        let a = "i:http://example.org/A";
        let label = |languages: &[&str]| {
            renderer(|v| {
                v.rendering = EntityRendering::Label;
                v.label_languages = languages.iter().map(|s| s.to_string()).collect();
            }).render(a)
        };
        assert_eq!(label(&["en", "ko"]), "Person");
        assert_eq!(label(&["de"]), "plain");
        let r = renderer(|v| { v.rendering = EntityRendering::Label; v.label_properties.reverse(); });
        assert_eq!(r.render(a), "Human");
        assert_eq!(r.render("i:http://example.org/B"), "Bee");
    }

    #[test]
    fn sorting_follows_the_display_name() {
        let mut terms = vec!["i:http://example.org/A".to_string(), "i:http://example.org/B".to_string()];
        renderer(|v| v.rendering = EntityRendering::Label).sort(&mut terms);
        assert_eq!(terms[0], "i:http://example.org/B"); // "Bee" < "사람"
    }

    #[test]
    fn prefixes_are_read_from_every_format() {
        let p = |a: &str, b: &str| (a.to_string(), b.to_string());
        assert_eq!(extract_prefixes("PREFIX : <http://a#>\n", F::Turtle), [p("", "http://a#")]);
        assert_eq!(extract_prefixes("<rdf:RDF xmlns=\"http://a#\"\n xmlns:b='http://b/'>", F::RdfXml), [p("", "http://a#"), p("b", "http://b/")]);
        assert_eq!(extract_prefixes("<Prefix name=\"c\" IRI=\"http://c#\"/>", F::OwlXml), [p("c", "http://c#")]);
        assert_eq!(extract_prefixes("{\"@context\":{\"d\":\"http://d/\"}}", F::JsonLd), [p("d", "http://d/")]);
    }

    #[test]
    fn typed_properties_resolve() {
        let r = renderer(|_| {});
        assert_eq!(r.resolve("ex:p").as_deref(), Some("http://example.org/p"));
        assert_eq!(r.resolve(" <http://x/y> ").as_deref(), Some("http://x/y"));
        assert_eq!(r.resolve("dcterms:title").as_deref(), Some("http://purl.org/dc/terms/title"));
        assert_eq!(r.resolve("nope:title"), None);
        assert_eq!(r.resolve("title"), None);
    }
}
