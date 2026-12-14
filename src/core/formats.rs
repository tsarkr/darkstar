//! Native parsers and serializers for W3C OWL 2 XML (`OntologyFormat::OwlXml`)
//! and JSON-LD 1.0/1.1 (`OntologyFormat::JsonLd`).

use std::collections::{BTreeMap, HashMap};

use quick_xml::events::{BytesStart, Event};
use quick_xml::Reader;
use serde_json::{Map, Value};
use sophia::api::prelude::*;
use sophia::inmem::graph::FastGraph;

use crate::rules::engine::InferenceEngine;
use crate::vocab::{
    OWL, OWL_ALL_VALUES_FROM, OWL_ANNOTATION_PROPERTY, OWL_ASYMMETRIC_PROPERTY, OWL_CLASS,
    OWL_DATATYPE_PROPERTY, OWL_DIFFERENT_FROM, OWL_DISJOINT_WITH, OWL_EQUIVALENT_CLASS,
    OWL_FUNCTIONAL_PROPERTY, OWL_HAS_KEY, OWL_IMPORTS, OWL_INTERSECTION_OF,
    OWL_INVERSE_FUNCTIONAL_PROPERTY, OWL_INVERSE_OF, OWL_IRREFLEXIVE_PROPERTY,
    OWL_NAMED_INDIVIDUAL, OWL_OBJECT_PROPERTY, OWL_ON_PROPERTY, OWL_ONTOLOGY,
    OWL_PROPERTY_CHAIN_AXIOM, OWL_RESTRICTION, OWL_SAME_AS, OWL_SOME_VALUES_FROM,
    OWL_SYMMETRIC_PROPERTY, OWL_TRANSITIVE_PROPERTY, OWL_UNION_OF, RDF, RDF_FIRST, RDF_NIL,
    RDF_REST, RDF_TYPE, RDFS, RDFS_DATATYPE, RDFS_DOMAIN, RDFS_LABEL, RDFS_RANGE, RDFS_SUBCLASS_OF,
    RDFS_SUBPROPERTY_OF, SHACL, XSD, XSD_STRING,
};

// ===========================================================================
// Helper Graph Insertion Utilities
// ===========================================================================

fn insert_triple(g: &mut FastGraph, s: &str, p: &str, o: &str) {
    let st = InferenceEngine::make_term(s);
    let pt = InferenceEngine::make_term(p);
    let ot = InferenceEngine::make_term(o);
    let _ = g.insert(&st, &pt, &ot);
}

fn fresh_bnode(counter: &mut usize, tag: &str) -> String {
    *counter += 1;
    format!("b:{}_{}", tag, *counter)
}

fn build_rdf_list(g: &mut FastGraph, items: &[String], counter: &mut usize, tag: &str) -> String {
    if items.is_empty() {
        return format!("i:{}", RDF_NIL);
    }
    let mut head = format!("i:{}", RDF_NIL);
    for item in items.iter().rev() {
        let cell = fresh_bnode(counter, tag);
        insert_triple(g, &cell, RDF_TYPE, &format!("{}List", RDF));
        insert_triple(g, &cell, RDF_FIRST, item);
        insert_triple(g, &cell, RDF_REST, &head);
        head = cell;
    }
    head
}

fn encode_literal_term(lex: &str, dt: Option<&str>, lang: Option<&str>) -> String {
    if let Some(l) = lang.filter(|s| !s.is_empty()) {
        format!("l:{}@{}", lex, l)
    } else {
        let dtype = dt.filter(|s| !s.is_empty()).unwrap_or(XSD_STRING);
        if dtype == XSD_STRING && !lex.contains('@') && !lex.contains("^^") {
            format!("l:{}", lex)
        } else {
            format!("l:{}^^{}", lex, dtype)
        }
    }
}

// ===========================================================================
// 1. OWL 2 XML Parser & Serializer (`OntologyFormat::OwlXml`)
// ===========================================================================

#[derive(Debug, Clone)]
struct XmlNode {
    tag: String,
    attrs: HashMap<String, String>,
    text: String,
    children: Vec<XmlNode>,
}

fn parse_xml_tree(xml: &str) -> Result<XmlNode, String> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(false);

    let mut stack: Vec<XmlNode> = Vec::new();
    let mut root: Option<XmlNode> = None;

    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                stack.push(elem_from_start(&reader, &e)?);
            }
            Ok(Event::Empty(e)) => {
                let node = elem_from_start(&reader, &e)?;
                if let Some(parent) = stack.last_mut() {
                    parent.children.push(node);
                } else {
                    root = Some(node);
                }
            }
            Ok(Event::Text(e)) => {
                if let Some(top) = stack.last_mut() {
                    let decoded = e
                        .unescape()
                        .map_err(|err| format!("XML text escape error: {}", err))?;
                    top.text.push_str(&decoded);
                }
            }
            Ok(Event::CData(e)) => {
                if let Some(top) = stack.last_mut() {
                    top.text.push_str(&String::from_utf8_lossy(&e));
                }
            }
            Ok(Event::End(_)) => {
                if let Some(done) = stack.pop() {
                    if let Some(parent) = stack.last_mut() {
                        parent.children.push(done);
                    } else {
                        root = Some(done);
                    }
                }
            }
            Ok(Event::Eof) => break,
            Ok(_) => {}
            Err(e) => return Err(format!("OWL/XML 파싱 오류: {}", e)),
        }
    }

    root.ok_or_else(|| "빈 OWL/XML 문서입니다 (Empty OWL/XML document)".to_string())
}

fn elem_from_start(reader: &Reader<&[u8]>, e: &BytesStart<'_>) -> Result<XmlNode, String> {
    let raw_name = String::from_utf8_lossy(e.name().as_ref()).to_string();
    let local_tag = raw_name
        .rsplit_once(':')
        .map(|(_, l)| l.to_string())
        .unwrap_or(raw_name);

    let mut attrs = HashMap::new();
    for attr_res in e.attributes() {
        let attr = attr_res.map_err(|err| format!("XML attribute error: {}", err))?;
        let key = String::from_utf8_lossy(attr.key.as_ref()).to_string();
        let val = attr
            .decode_and_unescape_value(reader.decoder())
            .map_err(|err| format!("XML attribute decode error: {}", err))?
            .to_string();
        attrs.insert(key, val);
    }

    Ok(XmlNode {
        tag: local_tag,
        attrs,
        text: String::new(),
        children: Vec::new(),
    })
}

struct OwlXmlCtx {
    prefixes: HashMap<String, String>,
    xml_base: Option<String>,
    ontology_iri: Option<String>,
    bnode_counter: usize,
}

impl OwlXmlCtx {
    fn new(fallback_base: Option<&str>) -> Self {
        let mut prefixes = HashMap::new();
        prefixes.insert("rdf".to_string(), RDF.to_string());
        prefixes.insert("rdfs".to_string(), RDFS.to_string());
        prefixes.insert("owl".to_string(), OWL.to_string());
        prefixes.insert("xsd".to_string(), XSD.to_string());
        prefixes.insert("sh".to_string(), SHACL.to_string());
        Self {
            prefixes,
            xml_base: fallback_base.map(|s| s.to_string()),
            ontology_iri: None,
            bnode_counter: 0,
        }
    }

    fn resolve_iri(&self, raw: &str) -> String {
        if raw.starts_with("http://")
            || raw.starts_with("https://")
            || raw.starts_with("urn:")
            || raw.starts_with("file:")
        {
            return raw.to_string();
        }
        if let Some(default_ns) = self.prefixes.get("") {
            if !default_ns.is_empty() {
                if let Some(frag) = raw.strip_prefix('#') {
                    let base = default_ns.trim_end_matches('#');
                    return format!("{}#{}", base, frag);
                }
                return format!("{}{}", default_ns, raw);
            }
        }
        if let Some(base) = self.ontology_iri.as_deref().or(self.xml_base.as_deref()) {
            if raw.starts_with('#') {
                return format!("{}{}", base.trim_end_matches('#'), raw);
            }
            if base.ends_with('#') || base.ends_with('/') {
                return format!("{}{}", base, raw);
            }
            return format!("{}#{}", base, raw);
        }
        format!("http://darkstar.local/owlxml#{}", raw.trim_start_matches('#'))
    }

    fn resolve_abbreviated(&self, abbr: &str) -> String {
        if let Some((pfx, local)) = abbr.split_once(':') {
            if let Some(ns) = self.prefixes.get(pfx) {
                return format!("{}{}", ns, local);
            }
        }
        self.resolve_iri(abbr)
    }

    fn entity_iri_from_elem(&self, node: &XmlNode) -> Option<String> {
        if let Some(iri) = node.attrs.get("IRI") {
            Some(self.resolve_iri(iri))
        } else if let Some(abbr) = node.attrs.get("abbreviatedIRI") {
            Some(self.resolve_abbreviated(abbr))
        } else if let Some(facet) = node.attrs.get("facet") {
            Some(self.resolve_iri(facet))
        } else {
            None
        }
    }

    fn parse_term_or_expr(&mut self, g: &mut FastGraph, node: &XmlNode) -> Option<String> {
        match node.tag.as_str() {
            "IRI" => Some(format!("i:{}", self.resolve_iri(node.text.trim()))),
            "AbbreviatedIRI" => Some(format!("i:{}", self.resolve_abbreviated(node.text.trim()))),
            "AnonymousIndividual" => {
                let id = node
                    .attrs
                    .get("nodeID")
                    .map(|s| s.trim_start_matches("_:").to_string())
                    .unwrap_or_else(|| {
                        self.bnode_counter += 1;
                        format!("anon_{}", self.bnode_counter)
                    });
                Some(format!("b:{}", id))
            }
            "Literal" => {
                let lang = node
                    .attrs
                    .get("xml:lang")
                    .or_else(|| node.attrs.get("lang"))
                    .map(|s| s.as_str());
                let dt_owned = node.attrs.get("datatypeIRI").map(|d| {
                    if d.contains(':') && !d.starts_with("http://") && !d.starts_with("https://") {
                        self.resolve_abbreviated(d)
                    } else {
                        self.resolve_iri(d)
                    }
                });
                Some(encode_literal_term(&node.text, dt_owned.as_deref(), lang))
            }
            "Class"
            | "Datatype"
            | "ObjectProperty"
            | "DataProperty"
            | "AnnotationProperty"
            | "NamedIndividual" => self.entity_iri_from_elem(node).map(|i| format!("i:{}", i)),

            "ObjectInverseOf" => {
                let inner = node.children.first()?;
                let p = self.parse_term_or_expr(g, inner)?;
                let b = fresh_bnode(&mut self.bnode_counter, "owx");
                insert_triple(g, &b, OWL_INVERSE_OF, &p);
                Some(b)
            }
            "ObjectIntersectionOf" | "DataIntersectionOf" => {
                let items = self.parse_child_exprs(g, &node.children);
                let list = build_rdf_list(g, &items, &mut self.bnode_counter, "owx");
                let b = fresh_bnode(&mut self.bnode_counter, "owx");
                insert_triple(g, &b, RDF_TYPE, OWL_CLASS);
                insert_triple(g, &b, OWL_INTERSECTION_OF, &list);
                Some(b)
            }
            "ObjectUnionOf" | "DataUnionOf" => {
                let items = self.parse_child_exprs(g, &node.children);
                let list = build_rdf_list(g, &items, &mut self.bnode_counter, "owx");
                let b = fresh_bnode(&mut self.bnode_counter, "owx");
                insert_triple(g, &b, RDF_TYPE, OWL_CLASS);
                insert_triple(g, &b, OWL_UNION_OF, &list);
                Some(b)
            }
            "ObjectComplementOf" => {
                let inner = self.parse_term_or_expr(g, node.children.first()?)?;
                let b = fresh_bnode(&mut self.bnode_counter, "owx");
                insert_triple(g, &b, RDF_TYPE, OWL_CLASS);
                insert_triple(g, &b, &format!("{}complementOf", OWL), &inner);
                Some(b)
            }
            "ObjectOneOf" | "DataOneOf" => {
                let items = self.parse_child_exprs(g, &node.children);
                let list = build_rdf_list(g, &items, &mut self.bnode_counter, "owx");
                let b = fresh_bnode(&mut self.bnode_counter, "owx");
                insert_triple(g, &b, RDF_TYPE, OWL_CLASS);
                insert_triple(g, &b, &format!("{}oneOf", OWL), &list);
                Some(b)
            }
            "ObjectSomeValuesFrom" | "DataSomeValuesFrom" => {
                let args = self.non_annotation_children(&node.children);
                if args.len() < 2 {
                    return None;
                }
                let prop = self.parse_term_or_expr(g, args[0])?;
                let filler = self.parse_term_or_expr(g, args[1])?;
                let b = fresh_bnode(&mut self.bnode_counter, "owx");
                insert_triple(g, &b, RDF_TYPE, OWL_RESTRICTION);
                insert_triple(g, &b, OWL_ON_PROPERTY, &prop);
                insert_triple(g, &b, OWL_SOME_VALUES_FROM, &filler);
                Some(b)
            }
            "ObjectAllValuesFrom" | "DataAllValuesFrom" => {
                let args = self.non_annotation_children(&node.children);
                if args.len() < 2 {
                    return None;
                }
                let prop = self.parse_term_or_expr(g, args[0])?;
                let filler = self.parse_term_or_expr(g, args[1])?;
                let b = fresh_bnode(&mut self.bnode_counter, "owx");
                insert_triple(g, &b, RDF_TYPE, OWL_RESTRICTION);
                insert_triple(g, &b, OWL_ON_PROPERTY, &prop);
                insert_triple(g, &b, OWL_ALL_VALUES_FROM, &filler);
                Some(b)
            }
            "ObjectHasValue" | "DataHasValue" => {
                let args = self.non_annotation_children(&node.children);
                if args.len() < 2 {
                    return None;
                }
                let prop = self.parse_term_or_expr(g, args[0])?;
                let val = self.parse_term_or_expr(g, args[1])?;
                let b = fresh_bnode(&mut self.bnode_counter, "owx");
                insert_triple(g, &b, RDF_TYPE, OWL_RESTRICTION);
                insert_triple(g, &b, OWL_ON_PROPERTY, &prop);
                insert_triple(g, &b, &format!("{}hasValue", OWL), &val);
                Some(b)
            }
            "ObjectHasSelf" => {
                let args = self.non_annotation_children(&node.children);
                let prop = self.parse_term_or_expr(g, *args.first()?)?;
                let b = fresh_bnode(&mut self.bnode_counter, "owx");
                insert_triple(g, &b, RDF_TYPE, OWL_RESTRICTION);
                insert_triple(g, &b, OWL_ON_PROPERTY, &prop);
                insert_triple(
                    g,
                    &b,
                    &format!("{}hasSelf", OWL),
                    &format!("l:true^^{}boolean", XSD),
                );
                Some(b)
            }
            "ObjectMinCardinality"
            | "ObjectMaxCardinality"
            | "ObjectExactCardinality"
            | "DataMinCardinality"
            | "DataMaxCardinality"
            | "DataExactCardinality" => {
                let card = node.attrs.get("cardinality")?.trim();
                let args = self.non_annotation_children(&node.children);
                let prop = self.parse_term_or_expr(g, *args.first()?)?;
                let filler = if args.len() >= 2 {
                    self.parse_term_or_expr(g, args[1])
                } else {
                    None
                };
                let is_data = node.tag.starts_with("Data");
                let b = fresh_bnode(&mut self.bnode_counter, "owx");
                insert_triple(g, &b, RDF_TYPE, OWL_RESTRICTION);
                insert_triple(g, &b, OWL_ON_PROPERTY, &prop);
                let card_lit = format!("l:{}^^{}nonNegativeInteger", card, XSD);
                if let Some(fil) = filler {
                    let pred = if node.tag.contains("Min") {
                        format!("{}minQualifiedCardinality", OWL)
                    } else if node.tag.contains("Max") {
                        format!("{}maxQualifiedCardinality", OWL)
                    } else {
                        format!("{}qualifiedCardinality", OWL)
                    };
                    insert_triple(g, &b, &pred, &card_lit);
                    let on_pred = if is_data {
                        format!("{}onDataRange", OWL)
                    } else {
                        format!("{}onClass", OWL)
                    };
                    insert_triple(g, &b, &on_pred, &fil);
                } else {
                    let pred = if node.tag.contains("Min") {
                        format!("{}minCardinality", OWL)
                    } else if node.tag.contains("Max") {
                        format!("{}maxCardinality", OWL)
                    } else {
                        format!("{}cardinality", OWL)
                    };
                    insert_triple(g, &b, &pred, &card_lit);
                }
                Some(b)
            }
            "DatatypeRestriction" => {
                let args = self.non_annotation_children(&node.children);
                let dt = self.parse_term_or_expr(g, *args.first()?)?;
                let mut facet_nodes = Vec::new();
                for f_elem in args.iter().skip(1) {
                    if f_elem.tag == "FacetRestriction" {
                        if let (Some(facet_iri), Some(val_child)) =
                            (self.entity_iri_from_elem(f_elem), f_elem.children.first())
                        {
                            if let Some(val_term) = self.parse_term_or_expr(g, val_child) {
                                let fb = fresh_bnode(&mut self.bnode_counter, "owx");
                                insert_triple(g, &fb, &facet_iri, &val_term);
                                facet_nodes.push(fb);
                            }
                        }
                    }
                }
                let list = build_rdf_list(g, &facet_nodes, &mut self.bnode_counter, "owx");
                let b = fresh_bnode(&mut self.bnode_counter, "owx");
                insert_triple(g, &b, RDF_TYPE, RDFS_DATATYPE);
                insert_triple(g, &b, &format!("{}onDatatype", OWL), &dt);
                insert_triple(g, &b, &format!("{}withRestrictions", OWL), &list);
                Some(b)
            }
            _ => None,
        }
    }

    fn non_annotation_children<'a>(&self, children: &'a [XmlNode]) -> Vec<&'a XmlNode> {
        children.iter().filter(|c| c.tag != "Annotation").collect()
    }

    fn parse_child_exprs(&mut self, g: &mut FastGraph, children: &[XmlNode]) -> Vec<String> {
        let mut out = Vec::new();
        for c in children {
            if c.tag == "Annotation" {
                continue;
            }
            if let Some(t) = self.parse_term_or_expr(g, c) {
                out.push(t);
            }
        }
        out
    }

    fn process_axiom(&mut self, g: &mut FastGraph, axiom: &XmlNode) {
        let args = self.non_annotation_children(&axiom.children);
        match axiom.tag.as_str() {
            "Import" => {
                let imp_iri = self.resolve_iri(axiom.text.trim());
                let ont = self
                    .ontology_iri
                    .clone()
                    .map(|s| format!("i:{}", s))
                    .unwrap_or_else(|| fresh_bnode(&mut self.bnode_counter, "ont"));
                insert_triple(g, &ont, RDF_TYPE, OWL_ONTOLOGY);
                insert_triple(g, &ont, OWL_IMPORTS, &format!("i:{}", imp_iri));
            }
            "Annotation" => {
                // Ontology-level annotation
                if args.len() >= 2 {
                    if let (Some(ap), Some(val)) = (
                        self.parse_term_or_expr(g, args[0]),
                        self.parse_term_or_expr(g, args[1]),
                    ) {
                        if let Some(ont_iri) = &self.ontology_iri {
                            insert_triple(g, &format!("i:{}", ont_iri), &ap, &val);
                        }
                    }
                }
            }
            "Declaration" => {
                for child in args {
                    if let Some(iri) = self.entity_iri_from_elem(child) {
                        let subj = format!("i:{}", iri);
                        let rdf_type_obj = match child.tag.as_str() {
                            "Class" => Some(OWL_CLASS),
                            "ObjectProperty" => Some(OWL_OBJECT_PROPERTY),
                            "DataProperty" => Some(OWL_DATATYPE_PROPERTY),
                            "AnnotationProperty" => Some(OWL_ANNOTATION_PROPERTY),
                            "NamedIndividual" => Some(OWL_NAMED_INDIVIDUAL),
                            "Datatype" => Some(RDFS_DATATYPE),
                            _ => None,
                        };
                        if let Some(ty) = rdf_type_obj {
                            insert_triple(g, &subj, RDF_TYPE, ty);
                        }
                    }
                }
            }
            "SubClassOf" => {
                if args.len() >= 2 {
                    if let (Some(sub), Some(sup)) = (
                        self.parse_term_or_expr(g, args[0]),
                        self.parse_term_or_expr(g, args[1]),
                    ) {
                        insert_triple(g, &sub, RDFS_SUBCLASS_OF, &sup);
                    }
                }
            }
            "EquivalentClasses" => {
                let exprs = self.parse_child_exprs(g, &axiom.children);
                for pair in exprs.windows(2) {
                    insert_triple(g, &pair[0], OWL_EQUIVALENT_CLASS, &pair[1]);
                }
            }
            "DisjointClasses" => {
                let exprs = self.parse_child_exprs(g, &axiom.children);
                for i in 0..exprs.len() {
                    for j in (i + 1)..exprs.len() {
                        insert_triple(g, &exprs[i], OWL_DISJOINT_WITH, &exprs[j]);
                    }
                }
            }
            "ClassAssertion" => {
                if args.len() >= 2 {
                    if let (Some(cls), Some(ind)) = (
                        self.parse_term_or_expr(g, args[0]),
                        self.parse_term_or_expr(g, args[1]),
                    ) {
                        insert_triple(g, &ind, RDF_TYPE, &cls);
                    }
                }
            }
            "SameIndividual" => {
                let inds = self.parse_child_exprs(g, &axiom.children);
                for pair in inds.windows(2) {
                    insert_triple(g, &pair[0], OWL_SAME_AS, &pair[1]);
                }
            }
            "DifferentIndividuals" => {
                let inds = self.parse_child_exprs(g, &axiom.children);
                for i in 0..inds.len() {
                    for j in (i + 1)..inds.len() {
                        insert_triple(g, &inds[i], OWL_DIFFERENT_FROM, &inds[j]);
                    }
                }
            }
            "ObjectPropertyAssertion" | "DataPropertyAssertion" => {
                if args.len() >= 3 {
                    if let (Some(prop), Some(subj), Some(obj)) = (
                        self.parse_term_or_expr(g, args[0]),
                        self.parse_term_or_expr(g, args[1]),
                        self.parse_term_or_expr(g, args[2]),
                    ) {
                        insert_triple(g, &subj, &prop, &obj);
                    }
                }
            }
            "NegativeObjectPropertyAssertion" | "NegativeDataPropertyAssertion" => {
                if args.len() >= 3 {
                    if let (Some(prop), Some(subj), Some(obj)) = (
                        self.parse_term_or_expr(g, args[0]),
                        self.parse_term_or_expr(g, args[1]),
                        self.parse_term_or_expr(g, args[2]),
                    ) {
                        let b = fresh_bnode(&mut self.bnode_counter, "npa");
                        insert_triple(g, &b, RDF_TYPE, &format!("{}NegativePropertyAssertion", OWL));
                        insert_triple(g, &b, &format!("{}sourceIndividual", OWL), &subj);
                        insert_triple(g, &b, &format!("{}assertionProperty", OWL), &prop);
                        let target_pred = if axiom.tag.starts_with("NegativeData") {
                            format!("{}targetValue", OWL)
                        } else {
                            format!("{}targetIndividual", OWL)
                        };
                        insert_triple(g, &b, &target_pred, &obj);
                    }
                }
            }
            "SubObjectPropertyOf" | "SubDataPropertyOf" | "SubAnnotationPropertyOf" => {
                if args.len() >= 2 {
                    if args[0].tag == "ObjectPropertyChain" {
                        let chain = self.parse_child_exprs(g, &args[0].children);
                        if let Some(sup) = self.parse_term_or_expr(g, args[1]) {
                            let list = build_rdf_list(g, &chain, &mut self.bnode_counter, "chain");
                            insert_triple(g, &sup, OWL_PROPERTY_CHAIN_AXIOM, &list);
                        }
                    } else if let (Some(sub), Some(sup)) = (
                        self.parse_term_or_expr(g, args[0]),
                        self.parse_term_or_expr(g, args[1]),
                    ) {
                        insert_triple(g, &sub, RDFS_SUBPROPERTY_OF, &sup);
                    }
                }
            }
            "EquivalentObjectProperties" | "EquivalentDataProperties" => {
                let props = self.parse_child_exprs(g, &axiom.children);
                for pair in props.windows(2) {
                    insert_triple(g, &pair[0], &format!("{}equivalentProperty", OWL), &pair[1]);
                }
            }
            "InverseObjectProperties" => {
                if args.len() >= 2 {
                    if let (Some(p1), Some(p2)) = (
                        self.parse_term_or_expr(g, args[0]),
                        self.parse_term_or_expr(g, args[1]),
                    ) {
                        insert_triple(g, &p1, OWL_INVERSE_OF, &p2);
                    }
                }
            }
            "ObjectPropertyDomain" | "DataPropertyDomain" | "AnnotationPropertyDomain" => {
                if args.len() >= 2 {
                    if let (Some(prop), Some(dom)) = (
                        self.parse_term_or_expr(g, args[0]),
                        self.parse_term_or_expr(g, args[1]),
                    ) {
                        insert_triple(g, &prop, RDFS_DOMAIN, &dom);
                    }
                }
            }
            "ObjectPropertyRange" | "DataPropertyRange" | "AnnotationPropertyRange" => {
                if args.len() >= 2 {
                    if let (Some(prop), Some(rng)) = (
                        self.parse_term_or_expr(g, args[0]),
                        self.parse_term_or_expr(g, args[1]),
                    ) {
                        insert_triple(g, &prop, RDFS_RANGE, &rng);
                    }
                }
            }
            "FunctionalObjectProperty" | "FunctionalDataProperty" => {
                if let Some(p) = args.first().and_then(|n| self.parse_term_or_expr(g, n)) {
                    insert_triple(g, &p, RDF_TYPE, OWL_FUNCTIONAL_PROPERTY);
                }
            }
            "InverseFunctionalObjectProperty" => {
                if let Some(p) = args.first().and_then(|n| self.parse_term_or_expr(g, n)) {
                    insert_triple(g, &p, RDF_TYPE, OWL_INVERSE_FUNCTIONAL_PROPERTY);
                }
            }
            "TransitiveObjectProperty" => {
                if let Some(p) = args.first().and_then(|n| self.parse_term_or_expr(g, n)) {
                    insert_triple(g, &p, RDF_TYPE, OWL_TRANSITIVE_PROPERTY);
                }
            }
            "SymmetricObjectProperty" => {
                if let Some(p) = args.first().and_then(|n| self.parse_term_or_expr(g, n)) {
                    insert_triple(g, &p, RDF_TYPE, OWL_SYMMETRIC_PROPERTY);
                }
            }
            "AsymmetricObjectProperty" => {
                if let Some(p) = args.first().and_then(|n| self.parse_term_or_expr(g, n)) {
                    insert_triple(g, &p, RDF_TYPE, OWL_ASYMMETRIC_PROPERTY);
                }
            }
            "ReflexiveObjectProperty" => {
                if let Some(p) = args.first().and_then(|n| self.parse_term_or_expr(g, n)) {
                    insert_triple(g, &p, RDF_TYPE, &format!("{}ReflexiveProperty", OWL));
                }
            }
            "IrreflexiveObjectProperty" => {
                if let Some(p) = args.first().and_then(|n| self.parse_term_or_expr(g, n)) {
                    insert_triple(g, &p, RDF_TYPE, OWL_IRREFLEXIVE_PROPERTY);
                }
            }
            "HasKey" => {
                if args.len() >= 2 {
                    if let Some(cls) = self.parse_term_or_expr(g, args[0]) {
                        let mut key_props = Vec::new();
                        for child in args.iter().skip(1) {
                            if let Some(p) = self.parse_term_or_expr(g, child) {
                                key_props.push(p);
                            }
                        }
                        let list = build_rdf_list(g, &key_props, &mut self.bnode_counter, "key");
                        insert_triple(g, &cls, OWL_HAS_KEY, &list);
                    }
                }
            }
            "AnnotationAssertion" => {
                if args.len() >= 3 {
                    if let (Some(ap), Some(subj), Some(target)) = (
                        self.parse_term_or_expr(g, args[0]),
                        self.parse_term_or_expr(g, args[1]),
                        self.parse_term_or_expr(g, args[2]),
                    ) {
                        insert_triple(g, &subj, &ap, &target);
                    }
                }
            }
            _ => {}
        }
    }
}

pub fn parse_owlxml(
    graph: &mut FastGraph,
    data: &str,
    base_iri: Option<&str>,
) -> Result<usize, String> {
    let root = parse_xml_tree(data)?;
    if root.tag != "Ontology" {
        return Err(format!(
            "OWL/XML 루트 엘리먼트는 <Ontology>여야 합니다 (발견됨: <{}>)",
            root.tag
        ));
    }

    let before = graph.triples().count();
    let mut ctx = OwlXmlCtx::new(base_iri);

    if let Some(xb) = root.attrs.get("xml:base") {
        ctx.xml_base = Some(xb.clone());
    }
    for (k, v) in &root.attrs {
        if let Some(pfx) = k.strip_prefix("xmlns:") {
            ctx.prefixes.insert(pfx.to_string(), v.clone());
        }
    }
    if let Some(ont_iri) = root.attrs.get("ontologyIRI") {
        ctx.ontology_iri = Some(ont_iri.clone());
        insert_triple(graph, &format!("i:{}", ont_iri), RDF_TYPE, OWL_ONTOLOGY);
    }

    // First pass: collect `<Prefix name="..." IRI="..."/>`
    for child in &root.children {
        if child.tag == "Prefix" {
            let name = child.attrs.get("name").cloned().unwrap_or_default();
            if let Some(iri) = child.attrs.get("IRI") {
                ctx.prefixes.insert(name, iri.clone());
            }
        }
    }

    // Second pass: convert axioms into RDF triples
    for child in &root.children {
        if child.tag != "Prefix" {
            ctx.process_axiom(graph, child);
        }
    }

    Ok(graph.triples().count().saturating_sub(before))
}

fn xml_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(c),
        }
    }
    out
}

/// Serializes `graph` into W3C OWL 2 XML (`<Ontology xmlns="http://www.w3.org/2002/07/owl#">`).
pub fn serialize_owlxml(graph: &FastGraph) -> Result<String, String> {
    let mut ontology_iri: Option<String> = None;
    let mut imports: Vec<String> = Vec::new();
    let mut obj_props = std::collections::HashSet::new();
    let mut data_props = std::collections::HashSet::new();
    let mut ann_props = std::collections::HashSet::new();
    for (_, iri) in crate::core::owl_edit::COMMON_ANNOTATIONS {
        ann_props.insert((*iri).to_string());
    }
    ann_props.insert(RDFS_LABEL.to_string());

    // Pass 1: Discover ontology IRI, imports, and property kinds
    for t in graph.triples().flatten() {
        let Some(p) = t.p().iri().map(|i| i.as_str().to_string()) else {
            continue;
        };
        if p == RDF_TYPE {
            if let (Some(s), Some(o)) = (t.s().iri(), t.o().iri()) {
                let s_str = s.as_str().to_string();
                match o.as_str() {
                    OWL_ONTOLOGY => {
                        if ontology_iri.is_none() {
                            ontology_iri = Some(s_str);
                        }
                    }
                    OWL_OBJECT_PROPERTY
                    | OWL_TRANSITIVE_PROPERTY
                    | OWL_SYMMETRIC_PROPERTY
                    | OWL_ASYMMETRIC_PROPERTY
                    | OWL_IRREFLEXIVE_PROPERTY
                    | OWL_INVERSE_FUNCTIONAL_PROPERTY => {
                        obj_props.insert(s_str);
                    }
                    OWL_DATATYPE_PROPERTY => {
                        data_props.insert(s_str);
                    }
                    OWL_ANNOTATION_PROPERTY => {
                        ann_props.insert(s_str);
                    }
                    _ => {}
                }
            }
        } else if p == OWL_IMPORTS {
            if let Some(o) = t.o().iri() {
                imports.push(o.as_str().to_string());
            }
        }
    }

    let mut xml = String::new();
    xml.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    if let Some(ont) = &ontology_iri {
        xml.push_str(&format!(
            "<Ontology xmlns=\"http://www.w3.org/2002/07/owl#\"\n     xml:base=\"{}\"\n     ontologyIRI=\"{}\">\n",
            xml_escape(ont),
            xml_escape(ont)
        ));
    } else {
        xml.push_str("<Ontology xmlns=\"http://www.w3.org/2002/07/owl#\">\n");
    }

    for (pfx, ns) in crate::vocab::STANDARD_PREFIXES {
        xml.push_str(&format!(
            "    <Prefix name=\"{}\" IRI=\"{}\"/>\n",
            pfx,
            xml_escape(ns)
        ));
    }

    for imp in &imports {
        xml.push_str(&format!("    <Import>{}</Import>\n", xml_escape(imp)));
    }

    // Pass 2: Emit axioms for IRI-subject triples (and anonymous individuals)
    for t in graph.triples().flatten() {
        let Some(p_iri_ref) = t.p().iri() else {
            continue;
        };
        let p = p_iri_ref.as_str();
        if p == OWL_IMPORTS {
            continue;
        }

        let s_iri_opt = t.s().iri().map(|i| i.as_str().to_string());
        let s_bnode_opt = t.s().bnode_id().map(|b| b.as_str().to_string());
        let o_iri_opt = t.o().iri().map(|i| i.as_str().to_string());
        let o_bnode_opt = t.o().bnode_id().map(|b| b.as_str().to_string());

        if p == RDF_TYPE {
            if let (Some(s), Some(o)) = (&s_iri_opt, &o_iri_opt) {
                match o.as_str() {
                    OWL_ONTOLOGY => {}
                    OWL_CLASS => xml.push_str(&format!(
                        "    <Declaration><Class IRI=\"{}\"/></Declaration>\n",
                        xml_escape(s)
                    )),
                    OWL_OBJECT_PROPERTY => xml.push_str(&format!(
                        "    <Declaration><ObjectProperty IRI=\"{}\"/></Declaration>\n",
                        xml_escape(s)
                    )),
                    OWL_DATATYPE_PROPERTY => xml.push_str(&format!(
                        "    <Declaration><DataProperty IRI=\"{}\"/></Declaration>\n",
                        xml_escape(s)
                    )),
                    OWL_ANNOTATION_PROPERTY => xml.push_str(&format!(
                        "    <Declaration><AnnotationProperty IRI=\"{}\"/></Declaration>\n",
                        xml_escape(s)
                    )),
                    OWL_NAMED_INDIVIDUAL => xml.push_str(&format!(
                        "    <Declaration><NamedIndividual IRI=\"{}\"/></Declaration>\n",
                        xml_escape(s)
                    )),
                    RDFS_DATATYPE => xml.push_str(&format!(
                        "    <Declaration><Datatype IRI=\"{}\"/></Declaration>\n",
                        xml_escape(s)
                    )),
                    OWL_FUNCTIONAL_PROPERTY => {
                        if data_props.contains(s) {
                            xml.push_str(&format!(
                                "    <FunctionalDataProperty><DataProperty IRI=\"{}\"/></FunctionalDataProperty>\n",
                                xml_escape(s)
                            ));
                        } else {
                            xml.push_str(&format!(
                                "    <FunctionalObjectProperty><ObjectProperty IRI=\"{}\"/></FunctionalObjectProperty>\n",
                                xml_escape(s)
                            ));
                        }
                    }
                    OWL_INVERSE_FUNCTIONAL_PROPERTY => xml.push_str(&format!(
                        "    <InverseFunctionalObjectProperty><ObjectProperty IRI=\"{}\"/></InverseFunctionalObjectProperty>\n",
                        xml_escape(s)
                    )),
                    OWL_TRANSITIVE_PROPERTY => xml.push_str(&format!(
                        "    <TransitiveObjectProperty><ObjectProperty IRI=\"{}\"/></TransitiveObjectProperty>\n",
                        xml_escape(s)
                    )),
                    OWL_SYMMETRIC_PROPERTY => xml.push_str(&format!(
                        "    <SymmetricObjectProperty><ObjectProperty IRI=\"{}\"/></SymmetricObjectProperty>\n",
                        xml_escape(s)
                    )),
                    OWL_ASYMMETRIC_PROPERTY => xml.push_str(&format!(
                        "    <AsymmetricObjectProperty><ObjectProperty IRI=\"{}\"/></AsymmetricObjectProperty>\n",
                        xml_escape(s)
                    )),
                    OWL_IRREFLEXIVE_PROPERTY => xml.push_str(&format!(
                        "    <IrreflexiveObjectProperty><ObjectProperty IRI=\"{}\"/></IrreflexiveObjectProperty>\n",
                        xml_escape(s)
                    )),
                    cls => {
                        xml.push_str(&format!(
                            "    <ClassAssertion><Class IRI=\"{}\"/><NamedIndividual IRI=\"{}\"/></ClassAssertion>\n",
                            xml_escape(cls),
                            xml_escape(s)
                        ));
                    }
                }
            }
            continue;
        }

        let Some(s) = s_iri_opt.or_else(|| s_bnode_opt.map(|b| format!("_:{}", b))) else {
            continue;
        };
        if s.starts_with("_:") {
            // Skip internal blank-node list/restriction helper triples
            continue;
        }

        match p {
            RDFS_SUBCLASS_OF => {
                if let Some(o) = &o_iri_opt {
                    xml.push_str(&format!(
                        "    <SubClassOf><Class IRI=\"{}\"/><Class IRI=\"{}\"/></SubClassOf>\n",
                        xml_escape(&s),
                        xml_escape(o)
                    ));
                }
            }
            OWL_EQUIVALENT_CLASS => {
                if let Some(o) = &o_iri_opt {
                    xml.push_str(&format!(
                        "    <EquivalentClasses><Class IRI=\"{}\"/><Class IRI=\"{}\"/></EquivalentClasses>\n",
                        xml_escape(&s),
                        xml_escape(o)
                    ));
                }
            }
            OWL_DISJOINT_WITH => {
                if let Some(o) = &o_iri_opt {
                    xml.push_str(&format!(
                        "    <DisjointClasses><Class IRI=\"{}\"/><Class IRI=\"{}\"/></DisjointClasses>\n",
                        xml_escape(&s),
                        xml_escape(o)
                    ));
                }
            }
            RDFS_SUBPROPERTY_OF => {
                if let Some(o) = &o_iri_opt {
                    if data_props.contains(&s) || data_props.contains(o) {
                        xml.push_str(&format!(
                            "    <SubDataPropertyOf><DataProperty IRI=\"{}\"/><DataProperty IRI=\"{}\"/></SubDataPropertyOf>\n",
                            xml_escape(&s),
                            xml_escape(o)
                        ));
                    } else if ann_props.contains(&s) {
                        xml.push_str(&format!(
                            "    <SubAnnotationPropertyOf><AnnotationProperty IRI=\"{}\"/><AnnotationProperty IRI=\"{}\"/></SubAnnotationPropertyOf>\n",
                            xml_escape(&s),
                            xml_escape(o)
                        ));
                    } else {
                        xml.push_str(&format!(
                            "    <SubObjectPropertyOf><ObjectProperty IRI=\"{}\"/><ObjectProperty IRI=\"{}\"/></SubObjectPropertyOf>\n",
                            xml_escape(&s),
                            xml_escape(o)
                        ));
                    }
                }
            }
            OWL_INVERSE_OF => {
                if let Some(o) = &o_iri_opt {
                    xml.push_str(&format!(
                        "    <InverseObjectProperties><ObjectProperty IRI=\"{}\"/><ObjectProperty IRI=\"{}\"/></InverseObjectProperties>\n",
                        xml_escape(&s),
                        xml_escape(o)
                    ));
                }
            }
            RDFS_DOMAIN => {
                if let Some(o) = &o_iri_opt {
                    if data_props.contains(&s) {
                        xml.push_str(&format!(
                            "    <DataPropertyDomain><DataProperty IRI=\"{}\"/><Class IRI=\"{}\"/></DataPropertyDomain>\n",
                            xml_escape(&s),
                            xml_escape(o)
                        ));
                    } else {
                        xml.push_str(&format!(
                            "    <ObjectPropertyDomain><ObjectProperty IRI=\"{}\"/><Class IRI=\"{}\"/></ObjectPropertyDomain>\n",
                            xml_escape(&s),
                            xml_escape(o)
                        ));
                    }
                }
            }
            RDFS_RANGE => {
                if let Some(o) = &o_iri_opt {
                    if data_props.contains(&s) || o.starts_with(XSD) {
                        xml.push_str(&format!(
                            "    <DataPropertyRange><DataProperty IRI=\"{}\"/><Datatype IRI=\"{}\"/></DataPropertyRange>\n",
                            xml_escape(&s),
                            xml_escape(o)
                        ));
                    } else {
                        xml.push_str(&format!(
                            "    <ObjectPropertyRange><ObjectProperty IRI=\"{}\"/><Class IRI=\"{}\"/></ObjectPropertyRange>\n",
                            xml_escape(&s),
                            xml_escape(o)
                        ));
                    }
                }
            }
            OWL_SAME_AS => {
                if let Some(o) = &o_iri_opt {
                    xml.push_str(&format!(
                        "    <SameIndividual><NamedIndividual IRI=\"{}\"/><NamedIndividual IRI=\"{}\"/></SameIndividual>\n",
                        xml_escape(&s),
                        xml_escape(o)
                    ));
                }
            }
            OWL_DIFFERENT_FROM => {
                if let Some(o) = &o_iri_opt {
                    xml.push_str(&format!(
                        "    <DifferentIndividuals><NamedIndividual IRI=\"{}\"/><NamedIndividual IRI=\"{}\"/></DifferentIndividuals>\n",
                        xml_escape(&s),
                        xml_escape(o)
                    ));
                }
            }
            _ => {
                let is_ann = ann_props.contains(p);
                if let Some(o) = &o_iri_opt {
                    if is_ann {
                        xml.push_str(&format!(
                            "    <AnnotationAssertion><AnnotationProperty IRI=\"{}\"/><IRI>{}</IRI><IRI>{}</IRI></AnnotationAssertion>\n",
                            xml_escape(p),
                            xml_escape(&s),
                            xml_escape(o)
                        ));
                    } else {
                        xml.push_str(&format!(
                            "    <ObjectPropertyAssertion><ObjectProperty IRI=\"{}\"/><NamedIndividual IRI=\"{}\"/><NamedIndividual IRI=\"{}\"/></ObjectPropertyAssertion>\n",
                            xml_escape(p),
                            xml_escape(&s),
                            xml_escape(o)
                        ));
                    }
                } else if let Some(b) = &o_bnode_opt {
                    if !is_ann && obj_props.contains(p) {
                        xml.push_str(&format!(
                            "    <ObjectPropertyAssertion><ObjectProperty IRI=\"{}\"/><NamedIndividual IRI=\"{}\"/><AnonymousIndividual nodeID=\"{}\"/></ObjectPropertyAssertion>\n",
                            xml_escape(p),
                            xml_escape(&s),
                            xml_escape(b)
                        ));
                    }
                } else if let Some(lex) = t.o().lexical_form() {
                    let lit_xml = format_owlxml_literal(&lex, t.o().datatype().map(|d| d.as_str().to_string()).as_deref(), t.o().language_tag().map(|l| l.as_str().to_string()).as_deref());
                    if is_ann {
                        xml.push_str(&format!(
                            "    <AnnotationAssertion><AnnotationProperty IRI=\"{}\"/><IRI>{}</IRI>{}</AnnotationAssertion>\n",
                            xml_escape(p),
                            xml_escape(&s),
                            lit_xml
                        ));
                    } else {
                        xml.push_str(&format!(
                            "    <DataPropertyAssertion><DataProperty IRI=\"{}\"/><NamedIndividual IRI=\"{}\"/>{}</DataPropertyAssertion>\n",
                            xml_escape(p),
                            xml_escape(&s),
                            lit_xml
                        ));
                    }
                }
            }
        }
    }

    xml.push_str("</Ontology>\n");
    Ok(xml)
}

fn format_owlxml_literal(lex: &str, dt: Option<&str>, lang: Option<&str>) -> String {
    if let Some(l) = lang {
        format!("<Literal xml:lang=\"{}\">{}</Literal>", xml_escape(l), xml_escape(lex))
    } else if let Some(d) = dt.filter(|d| *d != XSD_STRING) {
        format!("<Literal datatypeIRI=\"{}\">{}</Literal>", xml_escape(d), xml_escape(lex))
    } else {
        format!("<Literal>{}</Literal>", xml_escape(lex))
    }
}

// ===========================================================================
// 2. JSON-LD 1.0/1.1 Parser & Serializer (`OntologyFormat::JsonLd`)
// ===========================================================================

#[derive(Debug, Clone, Default)]
struct JsonLdTermDef {
    id: String,
    type_coercion: Option<String>, // "@id", "@vocab", or datatype IRI
    language: Option<String>,
    is_list: bool,
}

#[derive(Debug, Clone)]
struct JsonLdContext {
    prefixes: HashMap<String, String>,
    terms: HashMap<String, JsonLdTermDef>,
    base: Option<String>,
    vocab: Option<String>,
    default_lang: Option<String>,
}

impl JsonLdContext {
    fn new(base: Option<&str>) -> Self {
        let mut prefixes = HashMap::new();
        for (p, ns) in crate::vocab::STANDARD_PREFIXES {
            prefixes.insert((*p).to_string(), (*ns).to_string());
        }
        Self {
            prefixes,
            terms: HashMap::new(),
            base: base.map(|s| s.to_string()),
            vocab: None,
            default_lang: None,
        }
    }

    fn apply_context(&mut self, val: &Value) {
        match val {
            Value::Array(arr) => {
                for item in arr {
                    self.apply_context(item);
                }
            }
            Value::Object(map) => {
                if let Some(Value::String(b)) = map.get("@base") {
                    self.base = Some(b.clone());
                }
                if let Some(Value::String(v)) = map.get("@vocab") {
                    self.vocab = Some(v.clone());
                }
                if let Some(l) = map.get("@language") {
                    self.default_lang = l.as_str().map(|s| s.to_string());
                }

                // First pass: simple string prefixes/terms
                for (k, v) in map {
                    if k.starts_with('@') {
                        continue;
                    }
                    if let Value::String(target) = v {
                        let expanded = self.expand_iri(target, true);
                        self.prefixes.insert(k.clone(), expanded.clone());
                        self.terms.insert(
                            k.clone(),
                            JsonLdTermDef {
                                id: expanded,
                                ..Default::default()
                            },
                        );
                    }
                }

                // Second pass: object term definitions
                for (k, v) in map {
                    if k.starts_with('@') {
                        continue;
                    }
                    if let Value::Object(obj) = v {
                        let raw_id = obj
                            .get("@id")
                            .and_then(|x| x.as_str())
                            .unwrap_or(k.as_str());
                        let id = self.expand_iri(raw_id, true);
                        let type_coercion = obj
                            .get("@type")
                            .and_then(|x| x.as_str())
                            .map(|t| {
                                if t == "@id" || t == "@vocab" {
                                    t.to_string()
                                } else {
                                    self.expand_iri(t, true)
                                }
                            });
                        let language = obj
                            .get("@language")
                            .and_then(|x| x.as_str())
                            .map(|s| s.to_string());
                        let is_list = obj.get("@container").and_then(|x| x.as_str()) == Some("@list");
                        self.terms.insert(
                            k.clone(),
                            JsonLdTermDef {
                                id,
                                type_coercion,
                                language,
                                is_list,
                            },
                        );
                    }
                }
            }
            _ => {}
        }
    }

    fn expand_iri(&self, raw: &str, use_vocab: bool) -> String {
        if raw == "@type" {
            return RDF_TYPE.to_string();
        }
        if let Some(b) = raw.strip_prefix("_:") {
            return format!("_:{}", b);
        }
        if let Some(def) = self.terms.get(raw) {
            return def.id.clone();
        }
        if raw.starts_with("http://")
            || raw.starts_with("https://")
            || raw.starts_with("urn:")
            || raw.starts_with("file:")
        {
            return raw.to_string();
        }
        if let Some((pfx, local)) = raw.split_once(':') {
            if let Some(ns) = self.prefixes.get(pfx) {
                return format!("{}{}", ns, local);
            }
        }
        if use_vocab {
            if let Some(vocab) = &self.vocab {
                return format!("{}{}", vocab, raw);
            }
        }
        if let Some(base) = &self.base {
            if raw.starts_with('#') {
                return format!("{}{}", base.trim_end_matches('#'), raw);
            }
            if base.ends_with('/') || base.ends_with('#') {
                return format!("{}{}", base, raw);
            }
            return format!("{}/{}", base, raw);
        }
        format!("http://darkstar.local/jsonld/{}", raw)
    }

    fn subject_term(&self, raw: &str) -> String {
        let exp = self.expand_iri(raw, false);
        if let Some(b) = exp.strip_prefix("_:") {
            format!("b:{}", b)
        } else {
            format!("i:{}", exp)
        }
    }
}

pub fn parse_jsonld(
    graph: &mut FastGraph,
    data: &str,
    base_iri: Option<&str>,
) -> Result<usize, String> {
    let doc: Value =
        serde_json::from_str(data).map_err(|e| format!("JSON-LD 파싱 오류: {}", e))?;
    let before = graph.triples().count();
    let ctx = JsonLdContext::new(base_iri);
    let mut counter = 0usize;
    process_jsonld_value(graph, &doc, &ctx, &mut counter);
    Ok(graph.triples().count().saturating_sub(before))
}

fn process_jsonld_value(
    g: &mut FastGraph,
    val: &Value,
    parent_ctx: &JsonLdContext,
    counter: &mut usize,
) -> Option<String> {
    match val {
        Value::Array(arr) => {
            let mut last = None;
            for item in arr {
                last = process_jsonld_value(g, item, parent_ctx, counter);
            }
            last
        }
        Value::Object(map) => process_jsonld_object(g, map, parent_ctx, counter, None),
        _ => None,
    }
}

fn process_jsonld_object(
    g: &mut FastGraph,
    map: &Map<String, Value>,
    parent_ctx: &JsonLdContext,
    counter: &mut usize,
    term_def: Option<&JsonLdTermDef>,
) -> Option<String> {
    let mut local_ctx;
    let ctx = if let Some(c_val) = map.get("@context") {
        local_ctx = parent_ctx.clone();
        local_ctx.apply_context(c_val);
        &local_ctx
    } else {
        parent_ctx
    };

    // Value object: `{ "@value": ... }`
    if let Some(v) = map.get("@value") {
        let lex = match v {
            Value::String(s) => s.clone(),
            Value::Number(n) => n.to_string(),
            Value::Bool(b) => b.to_string(),
            Value::Null => return None,
            other => other.to_string(),
        };
        let lang = map
            .get("@language")
            .and_then(|x| x.as_str())
            .or_else(|| term_def.and_then(|d| d.language.as_deref()))
            .or(ctx.default_lang.as_deref());
        let dt_owned = map
            .get("@type")
            .and_then(|x| x.as_str())
            .map(|t| ctx.expand_iri(t, true))
            .or_else(|| {
                if lang.is_none() {
                    match v {
                        Value::Bool(_) => Some(format!("{}boolean", XSD)),
                        Value::Number(n) if n.is_i64() || n.is_u64() => {
                            Some(format!("{}integer", XSD))
                        }
                        Value::Number(_) => Some(format!("{}double", XSD)),
                        _ => term_def
                            .and_then(|d| d.type_coercion.as_deref())
                            .filter(|t| *t != "@id" && *t != "@vocab")
                            .map(|t| t.to_string()),
                    }
                } else {
                    None
                }
            });
        return Some(encode_literal_term(&lex, dt_owned.as_deref(), lang));
    }

    // List object: `{ "@list": [ ... ] }`
    if let Some(list_val) = map.get("@list") {
        let items = collect_jsonld_objects(g, list_val, ctx, counter, term_def);
        return Some(build_rdf_list(g, &items, counter, "jld"));
    }

    // Set object: `{ "@set": [ ... ] }`
    if let Some(set_val) = map.get("@set") {
        return process_jsonld_value(g, set_val, ctx, counter);
    }

    // Named / Default `@graph` container without node properties
    let has_non_graph_props = map
        .keys()
        .any(|k| k != "@context" && k != "@graph" && k != "@id");
    if let Some(graph_val) = map.get("@graph") {
        process_jsonld_value(g, graph_val, ctx, counter);
        if !has_non_graph_props {
            return map.get("@id").and_then(|x| x.as_str()).map(|s| ctx.subject_term(s));
        }
    }

    let subj = match map.get("@id").and_then(|x| x.as_str()) {
        Some(id_str) => ctx.subject_term(id_str),
        None => fresh_bnode(counter, "jld"),
    };

    // `@type`
    if let Some(ty_val) = map.get("@type") {
        match ty_val {
            Value::String(t) => {
                let cls = format!("i:{}", ctx.expand_iri(t, true));
                insert_triple(g, &subj, RDF_TYPE, &cls);
            }
            Value::Array(arr) => {
                for item in arr {
                    if let Some(t) = item.as_str() {
                        let cls = format!("i:{}", ctx.expand_iri(t, true));
                        insert_triple(g, &subj, RDF_TYPE, &cls);
                    }
                }
            }
            _ => {}
        }
    }

    // `@reverse`
    if let Some(Value::Object(rev_map)) = map.get("@reverse") {
        for (rev_key, rev_targets) in rev_map {
            let pred_iri = ctx.expand_iri(rev_key, true);
            let t_def = ctx.terms.get(rev_key);
            for rev_subj in collect_jsonld_objects(g, rev_targets, ctx, counter, t_def) {
                if !rev_subj.starts_with("l:") {
                    insert_triple(g, &rev_subj, &pred_iri, &subj);
                }
            }
        }
    }

    // Standard predicates
    for (k, v) in map {
        if k.starts_with('@') {
            continue;
        }
        let pred_iri = ctx.expand_iri(k, true);
        let t_def = ctx.terms.get(k);
        if t_def.is_some_and(|d| d.is_list) {
            let items = collect_jsonld_objects(g, v, ctx, counter, t_def);
            let list_head = build_rdf_list(g, &items, counter, "jld");
            insert_triple(g, &subj, &pred_iri, &list_head);
        } else {
            for obj_term in collect_jsonld_objects(g, v, ctx, counter, t_def) {
                insert_triple(g, &subj, &pred_iri, &obj_term);
            }
        }
    }

    Some(subj)
}

fn collect_jsonld_objects(
    g: &mut FastGraph,
    val: &Value,
    ctx: &JsonLdContext,
    counter: &mut usize,
    term_def: Option<&JsonLdTermDef>,
) -> Vec<String> {
    let mut out = Vec::new();
    match val {
        Value::Null => {}
        Value::Array(arr) => {
            for item in arr {
                out.extend(collect_jsonld_objects(g, item, ctx, counter, term_def));
            }
        }
        Value::Object(map) => {
            if let Some(t) = process_jsonld_object(g, map, ctx, counter, term_def) {
                out.push(t);
            }
        }
        Value::String(s) => {
            let coerce = term_def.and_then(|d| d.type_coercion.as_deref());
            if coerce == Some("@id") {
                out.push(ctx.subject_term(s));
            } else if coerce == Some("@vocab") {
                out.push(format!("i:{}", ctx.expand_iri(s, true)));
            } else if let Some(dt) = coerce {
                out.push(encode_literal_term(s, Some(dt), None));
            } else {
                let lang = term_def
                    .and_then(|d| d.language.as_deref())
                    .or(ctx.default_lang.as_deref());
                out.push(encode_literal_term(s, None, lang));
            }
        }
        Value::Bool(b) => {
            out.push(format!("l:{}^^{}boolean", b, XSD));
        }
        Value::Number(n) => {
            if n.is_i64() || n.is_u64() {
                out.push(format!("l:{}^^{}integer", n, XSD));
            } else {
                out.push(format!("l:{}^^{}double", n, XSD));
            }
        }
    }
    out
}

/// Serializes `graph` into a clean, standards-compliant JSON-LD document (`@context` + `@graph`).
pub fn serialize_jsonld(graph: &FastGraph) -> Result<String, String> {
    let mut nodes: BTreeMap<String, (Vec<String>, BTreeMap<String, Vec<Value>>)> = BTreeMap::new();

    let compact_iri = |iri: &str| -> String {
        for (pfx, ns) in crate::vocab::STANDARD_PREFIXES {
            if let Some(local) = iri.strip_prefix(ns) {
                if !local.contains(['/', '#']) {
                    return format!("{}:{}", pfx, local);
                }
            }
        }
        iri.to_string()
    };

    for t in graph.triples().flatten() {
        let subj_id = if let Some(iri) = t.s().iri() {
            compact_iri(iri.as_str())
        } else if let Some(b) = t.s().bnode_id() {
            format!("_:{}", b.as_str())
        } else {
            continue;
        };

        let Some(p_iri) = t.p().iri().map(|i| i.as_str().to_string()) else {
            continue;
        };

        let entry = nodes.entry(subj_id).or_default();

        if p_iri == RDF_TYPE {
            if let Some(o_iri) = t.o().iri() {
                entry.0.push(compact_iri(o_iri.as_str()));
                continue;
            }
        }

        let pred_key = compact_iri(&p_iri);
        let obj_val = if let Some(o_iri) = t.o().iri() {
            serde_json::json!({ "@id": compact_iri(o_iri.as_str()) })
        } else if let Some(o_bnode) = t.o().bnode_id() {
            serde_json::json!({ "@id": format!("_:{}", o_bnode.as_str()) })
        } else if let Some(lex) = t.o().lexical_form() {
            if let Some(lang) = t.o().language_tag() {
                serde_json::json!({
                    "@value": lex.as_ref(),
                    "@language": lang.as_str()
                })
            } else {
                let dt = t
                    .o()
                    .datatype()
                    .map(|d| d.as_str().to_string())
                    .unwrap_or_else(|| XSD_STRING.to_string());
                if dt == XSD_STRING {
                    Value::String(lex.to_string())
                } else if dt == format!("{}integer", XSD) {
                    if let Ok(n) = lex.parse::<i64>() {
                        serde_json::json!(n)
                    } else {
                        serde_json::json!({ "@value": lex.as_ref(), "@type": compact_iri(&dt) })
                    }
                } else if dt == format!("{}boolean", XSD) {
                    match lex.as_ref() {
                        "true" | "1" => Value::Bool(true),
                        "false" | "0" => Value::Bool(false),
                        _ => serde_json::json!({ "@value": lex.as_ref(), "@type": compact_iri(&dt) }),
                    }
                } else {
                    serde_json::json!({
                        "@value": lex.as_ref(),
                        "@type": compact_iri(&dt)
                    })
                }
            }
        } else {
            continue;
        };

        entry.1.entry(pred_key).or_default().push(obj_val);
    }

    let mut ctx_map = Map::new();
    for (pfx, ns) in crate::vocab::STANDARD_PREFIXES {
        ctx_map.insert((*pfx).to_string(), Value::String((*ns).to_string()));
    }

    let mut graph_arr = Vec::with_capacity(nodes.len());
    for (id, (mut types, props)) in nodes {
        let mut obj = Map::new();
        obj.insert("@id".to_string(), Value::String(id));
        if !types.is_empty() {
            types.sort_unstable();
            types.dedup();
            if types.len() == 1 {
                obj.insert("@type".to_string(), Value::String(types.pop().unwrap()));
            } else {
                obj.insert(
                    "@type".to_string(),
                    Value::Array(types.into_iter().map(Value::String).collect()),
                );
            }
        }
        for (pred, mut vals) in props {
            if vals.len() == 1 {
                obj.insert(pred, vals.pop().unwrap());
            } else {
                obj.insert(pred, Value::Array(vals));
            }
        }
        graph_arr.push(Value::Object(obj));
    }

    let root = serde_json::json!({
        "@context": Value::Object(ctx_map),
        "@graph": graph_arr,
    });

    serde_json::to_string_pretty(&root).map_err(|e| format!("JSON-LD 직렬화 실패: {}", e))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::io::{parse_into, serialize_graph, OntologyFormat};
    use crate::core::manager::DarkstarManager;
    use crate::core::settings::ReasonerRules;

    #[test]
    fn owlxml_protege_parse_reason_and_roundtrip() {
        let owx = r##"<?xml version="1.0"?>
<Ontology xmlns="http://www.w3.org/2002/07/owl#"
     xml:base="http://example.org/family"
     ontologyIRI="http://example.org/family">
    <Prefix name="" IRI="http://example.org/family#"/>
    <Prefix name="owl" IRI="http://www.w3.org/2002/07/owl#"/>
    <Prefix name="rdf" IRI="http://www.w3.org/1999/02/22-rdf-syntax-ns#"/>
    <Prefix name="rdfs" IRI="http://www.w3.org/2000/01/rdf-schema#"/>
    <Prefix name="xsd" IRI="http://www.w3.org/2001/XMLSchema#"/>

    <Declaration><Class IRI="#Person"/></Declaration>
    <Declaration><Class IRI="#Parent"/></Declaration>
    <Declaration><ObjectProperty IRI="#hasChild"/></Declaration>
    <Declaration><DataProperty IRI="#age"/></Declaration>
    <Declaration><NamedIndividual IRI="#Alice"/></Declaration>
    <Declaration><NamedIndividual IRI="#Bob"/></Declaration>

    <SubClassOf>
        <Class IRI="#Parent"/>
        <Class IRI="#Person"/>
    </SubClassOf>
    <SubClassOf>
        <ObjectSomeValuesFrom>
            <ObjectProperty IRI="#hasChild"/>
            <Class IRI="#Person"/>
        </ObjectSomeValuesFrom>
        <Class IRI="#Parent"/>
    </SubClassOf>

    <ClassAssertion>
        <Class IRI="#Person"/>
        <NamedIndividual IRI="#Bob"/>
    </ClassAssertion>
    <ObjectPropertyAssertion>
        <ObjectProperty IRI="#hasChild"/>
        <NamedIndividual IRI="#Alice"/>
        <NamedIndividual IRI="#Bob"/>
    </ObjectPropertyAssertion>
    <DataPropertyAssertion>
        <DataProperty IRI="#age"/>
        <NamedIndividual IRI="#Alice"/>
        <Literal datatypeIRI="http://www.w3.org/2001/XMLSchema#integer">36</Literal>
    </DataPropertyAssertion>
    <AnnotationAssertion>
        <AnnotationProperty abbreviatedIRI="rdfs:label"/>
        <IRI>#Alice</IRI>
        <Literal xml:lang="ko">앨리스</Literal>
    </AnnotationAssertion>
</Ontology>"##;

        let mut mgr = DarkstarManager::new();
        mgr.replace_from_string(owx, OntologyFormat::OwlXml, &ReasonerRules::default())
            .unwrap();

        // Reasoner should infer: Alice hasChild Bob (a Person) => Alice a (hasChild some Person) => Alice a Parent => Alice a Person!
        assert!(crate::graph_util::has(
            &mgr.memory.inferred_graph,
            "i:http://example.org/family#Alice",
            RDF_TYPE,
            "i:http://example.org/family#Parent"
        ));
        assert!(crate::graph_util::has(
            &mgr.memory.inferred_graph,
            "i:http://example.org/family#Alice",
            RDF_TYPE,
            "i:http://example.org/family#Person"
        ));

        // Serialize back to OWL/XML and re-parse
        let serialized = serialize_graph(&mgr.memory.asserted_graph, OntologyFormat::OwlXml).unwrap();
        assert!(serialized.contains("<Ontology"));
        assert!(serialized.contains("앨리스"));
        let mut g2 = FastGraph::new();
        parse_into(&mut g2, &serialized, OntologyFormat::OwlXml, None).unwrap();
        assert!(crate::graph_util::has(
            &g2,
            "i:http://example.org/family#Alice",
            "i:http://example.org/family#hasChild",
            "i:http://example.org/family#Bob"
        ));
    }

    #[test]
    fn jsonld_context_coercion_and_roundtrip() {
        let jld = r#"{
            "@context": {
                "ex": "http://example.org/",
                "rdfs": "http://www.w3.org/2000/01/rdf-schema#",
                "knows": { "@id": "ex:knows", "@type": "@id" },
                "label_ko": { "@id": "rdfs:label", "@language": "ko" }
            },
            "@graph": [
                {
                    "@id": "ex:Kim",
                    "@type": ["ex:Activist", "ex:Leader"],
                    "label_ko": "김구",
                    "ex:birthYear": 1876,
                    "knows": "ex:Ahn"
                }
            ]
        }"#;

        let mut g = FastGraph::new();
        parse_into(&mut g, jld, OntologyFormat::JsonLd, None).unwrap();
        assert!(crate::graph_util::has(
            &g,
            "i:http://example.org/Kim",
            "i:http://example.org/knows",
            "i:http://example.org/Ahn"
        ));
        assert!(crate::graph_util::has(
            &g,
            "i:http://example.org/Kim",
            RDFS_LABEL,
            "l:김구@ko"
        ));

        // Round-trip serialize to JSON-LD and parse back
        let out_jld = serialize_graph(&g, OntologyFormat::JsonLd).unwrap();
        let mut g2 = FastGraph::new();
        parse_into(&mut g2, &out_jld, OntologyFormat::JsonLd, None).unwrap();
        assert_eq!(g.triples().count(), g2.triples().count());
    }
}
