//! Regression tests for the files in `samples/`.
//!
//! The README and landing page walk users through these samples, so every
//! inference / validation result promised there is asserted here.

use crate::core::csv_mapper::{self, CsvDelimiter, CsvMappingConfig};
use crate::core::io::OntologyFormat;
use crate::core::manager::DarkstarManager;
use crate::core::settings::ReasonerRules;
use crate::graph_util::has;
use crate::rules::custom::parse_rules_document;
use crate::vocab::RDF_TYPE;

const SHOWCASE_TTL: &str = include_str!("../samples/darkstar_showcase.ttl");
const SHOWCASE_SHACL: &str = include_str!("../samples/showcase.shacl.ttl");
const SHOWCASE_SWRL: &str = include_str!("../samples/showcase.swrl");
const SHOWCASE_CSV: &str = include_str!("../samples/showcase_people.csv");

const NS: &str = "http://darkstar.io/demo#";
const OWL_SAME_AS: &str = "http://www.w3.org/2002/07/owl#sameAs";

fn ex(local: &str) -> String {
    format!("i:{NS}{local}")
}

fn loaded(with_rules: bool) -> DarkstarManager {
    let mut mgr = DarkstarManager::new();
    if with_rules {
        mgr.set_custom_rules(parse_rules_document(SHOWCASE_SWRL, None).expect("showcase.swrl parses"));
    }
    mgr.replace_from_string(SHOWCASE_TTL, OntologyFormat::Turtle, &ReasonerRules::default())
        .expect("darkstar_showcase.ttl parses");
    mgr
}

#[test]
fn showcase_owl2rl_inferences() {
    let mgr = loaded(false);
    let g = &mgr.memory.main_graph;
    let ty = RDF_TYPE;

    // cls-svf1 + cax-eqc: founded some Organization ⇒ Founder
    assert!(has(g, &ex("SonByeonghui"), ty, &ex("Founder")));
    // cls-int1: Laborer ⊓ Activist ⇒ PatriotWorker
    assert!(has(g, &ex("KimRickshaw"), ty, &ex("PatriotWorker")));
    // prp-key: same registration number ⇒ owl:sameAs, then eq-rep merges facts
    assert!(has(g, &ex("KimRickshaw"), OWL_SAME_AS, &ex("KimAmugae")));
    assert!(has(g, &ex("KimAmugae"), &ex("worksAt"), &ex("JongnoTransport")));
    // prp-inv + prp-spo2: worksAt ∘ employs ⇒ hasColleague
    assert!(has(g, &ex("LeeChulsoo"), &ex("worksAt"), &ex("JongnoTransport")));
    assert!(has(g, &ex("KimRickshaw"), &ex("hasColleague"), &ex("LeeChulsoo")));
    // prp-trp: transitive partOf
    assert!(has(g, &ex("JongnoTransport"), &ex("partOf"), &ex("JoseonLaborFederation")));
    // cax-sco: Activist ⊑ Person
    assert!(has(g, &ex("YuGwansun"), ty, &ex("Person")));
    // Without custom rules, no SWRL conclusions
    assert!(!has(g, &ex("SonByeonghui"), ty, &ex("Adult")));
}

#[test]
fn showcase_custom_rules_chain_with_owl() {
    let mgr = loaded(true);
    let g = &mgr.memory.main_graph;
    let ty = RDF_TYPE;

    // [uncle-rule] → hasUncle, then prp-spo1 → hasRelative
    assert!(has(g, &ex("YuGwansun"), &ex("hasUncle"), &ex("YuJungmu")));
    assert!(has(g, &ex("YuGwansun"), &ex("hasRelative"), &ex("YuJungmu")));
    // [adult-rule] fires on inferred Person types
    assert!(has(g, &ex("SonByeonghui"), ty, &ex("Adult")));
    assert!(has(g, &ex("KimAmugae"), ty, &ex("Adult")));
    // [youth-activist]
    assert!(has(g, &ex("YuGwansun"), ty, &ex("YouthActivist")));
    assert!(!has(g, &ex("YuGwansun"), ty, &ex("Adult")));
    // Negative age matches neither rule
    assert!(!has(g, &ex("BrokenRecord"), ty, &ex("Adult")));
    assert!(!has(g, &ex("BrokenRecord"), ty, &ex("YouthActivist")));
}

#[test]
fn showcase_shacl_finds_exactly_the_planted_issues() {
    let mgr = loaded(false);
    let shapes = crate::shacl::parse_shapes_document(SHOWCASE_SHACL).expect("shapes parse");
    let report = crate::shacl::validate(&mgr.memory.main_graph, &shapes, false);

    assert!(!report.conforms);
    let mut focus: Vec<&str> = report.results.iter().map(|r| r.focus_node.as_str()).collect();
    focus.sort();
    focus.dedup();
    assert_eq!(focus, vec![ex("BrokenRecord").as_str(), ex("UnnamedLaborer").as_str()]);
    assert_eq!(report.violation_count, 2, "BrokenRecord: negative age + bad registration number");
    assert_eq!(report.warning_count, 1, "UnnamedLaborer: missing rdfs:label");
}

#[test]
fn showcase_csv_maps_onto_showcase_vocabulary() {
    let delimiter = CsvDelimiter::detect(SHOWCASE_CSV);
    assert_eq!(delimiter, CsvDelimiter::Comma);
    let table = csv_mapper::parse_delimited_table(SHOWCASE_CSV, delimiter, true);
    assert_eq!(table.rows.len(), 4);
    assert_eq!(table.rows[1][1], "김구, 백범", "quoted field keeps its comma");

    // Settings the README tells users to enter in the wizard.
    let mut config = CsvMappingConfig::infer_from_table(&table, NS);
    config.target_class = "Activist".to_string();
    for col in config.columns.iter_mut().filter(|c| c.column_name == "role") {
        col.split_delimiter = ";".to_string();
    }
    let result = csv_mapper::generate_triples(&table, &config);
    assert_eq!(result.individuals_created, 4);

    let mut mgr = loaded(true);
    mgr.apply_changes(Vec::new(), result.triples);
    mgr.run_reasoning(&ReasonerRules::default());
    let g = &mgr.memory.main_graph;

    let p101 = ex("P101");
    let p104 = ex("P104");
    assert!(has(g, &p101, &ex("memberOf"), &ex("Sinminhoe")));
    assert!(has(g, &p101, RDF_TYPE, &ex("Person")));
    assert!(has(g, &p101, RDF_TYPE, &ex("Adult")));
    assert!(has(g, &p104, RDF_TYPE, &ex("YouthActivist")));
    // `knows` links imported rows into the hand-written ontology (Graph pathfinding demo)
    assert!(has(g, &ex("P103"), &ex("knows"), &ex("SonByeonghui")));
    assert!(has(g, &ex("P102"), &ex("knows"), &p101));
}

#[test]
fn showcase_walkthrough_queries() {
    let mgr = loaded(false);
    let g = &mgr.memory.main_graph;

    // DL Query: `worksAt some Organization` — asserted, inverse-derived and sameAs-merged members
    let idx = crate::query::dlquery::DlIndex::build(g);
    let r = crate::query::dlquery::run(g, &idx, "worksAt some Organization").expect("DL query runs");
    for who in ["KimRickshaw", "KimAmugae", "LeeChulsoo", "UnnamedLaborer"] {
        assert!(r.instances.contains(&ex(who)), "{who} missing from DL result");
    }

    // SPARQL: who are colleagues (property chain) in the Jongno transport company?
    let q = r#"PREFIX ex: <http://darkstar.io/demo#>
        SELECT DISTINCT ?a ?b WHERE { ?a ex:hasColleague ?b FILTER(?a != ?b) } ORDER BY ?a ?b"#;
    let out = crate::query::sparql::run_query(g, q, 100, std::time::Duration::from_secs(10))
        .expect("SPARQL runs");
    let crate::query::sparql::SparqlResult::Select { rows, .. } = out.result else {
        panic!("expected SELECT result")
    };
    let pairs: Vec<(String, String)> = rows
        .iter()
        .map(|r| (r[0].clone().unwrap_or_default(), r[1].clone().unwrap_or_default()))
        .collect();
    assert!(pairs.contains(&(ex("KimRickshaw"), ex("LeeChulsoo"))));
    assert!(pairs.contains(&(ex("LeeChulsoo"), ex("UnnamedLaborer"))));
}
