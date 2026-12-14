//! SPARQL 1.1 Query (SELECT / ASK / CONSTRUCT / DESCRIBE) & Update
//! (INSERT DATA / DELETE DATA / DELETE-INSERT WHERE / DELETE WHERE / CLEAR)
//! evaluated directly over Darkstar's in-memory graphs using Oxigraph's
//! `spargebra` parser and `spareval` evaluator.

use std::collections::{HashMap, HashSet};
use std::convert::Infallible;
use std::time::{Duration, Instant};

use oxrdf::{BlankNode, Literal, NamedNode, NamedOrBlankNode, Term};
use sophia::api::prelude::*;
use sophia::api::term::{BnodeId, IriRef, LanguageTag, SimpleTerm};
use sophia::inmem::graph::FastGraph;
use spareval::{CancellationToken, InternalQuad, QueryEvaluator, QueryResults, QuerySolution, QueryableDataset};
use spargebra::algebra::GraphTarget;
use spargebra::term::{
    GraphName, GraphNamePattern, GroundQuad, GroundQuadPattern, GroundTerm, GroundTermPattern,
    NamedNodePattern, Quad, QuadPattern, TermPattern,
};
use spargebra::{GraphUpdateOperation, Query, SparqlParser};

/// Prefixes available in every query/update without declaring them (a query's own PREFIX wins).
pub const DEFAULT_PREFIXES: &[(&str, &str)] = crate::vocab::STANDARD_PREFIXES;

pub enum SparqlResult {
    /// SELECT: variable names and rows of cells (Darkstar term strings: `i:`, `l:`, `b:`).
    Select {
        vars: Vec<String>,
        rows: Vec<Vec<Option<String>>>,
    },
    Ask(bool),
    /// CONSTRUCT / DESCRIBE
    Graph(Vec<[String; 3]>),
    /// SPARQL 1.1 Update execution or dry-run preview
    Update(SparqlUpdatePlan),
}

#[derive(Debug, Clone)]
pub struct SparqlUpdatePlan {
    /// Existing asserted triples to remove (`[s, p, o]` Darkstar term strings).
    pub removes: Vec<[String; 3]>,
    /// New triples to add to `asserted_graph` (`[s, p, o]` Darkstar term strings).
    pub adds: Vec<[String; 3]>,
    /// Matched DELETE triples that were not in `asserted_graph` (e.g. inferred or imported triples).
    pub skipped_non_asserted_deletes: usize,
    /// Number of update operations processed.
    pub operations_count: usize,
    /// True once committed to `DarkstarManager` (false when previewed via Dry Run).
    pub applied: bool,
}

pub struct SparqlOutput {
    pub result: SparqlResult,
    /// More results existed than `max_rows`.
    pub truncated: bool,
    pub elapsed: Duration,
}

// ---------------------------------------------------------------------------
// Term conversion (sophia <-> oxrdf)
// ---------------------------------------------------------------------------

fn to_ox(t: &SimpleTerm<'_>) -> Term {
    match t {
        SimpleTerm::Iri(iri) => NamedNode::new_unchecked(iri.as_str()).into(),
        SimpleTerm::BlankNode(b) => BlankNode::new_unchecked(b.as_str()).into(),
        SimpleTerm::LiteralLanguage(lex, lang) => {
            Literal::new_language_tagged_literal_unchecked(lex.as_ref(), lang.as_str()).into()
        }
        SimpleTerm::LiteralDatatype(lex, dt) => {
            Literal::new_typed_literal(lex.as_ref(), NamedNode::new_unchecked(dt.as_str())).into()
        }
        _ => BlankNode::new_unchecked("anon").into(),
    }
}

fn to_sophia(t: &Term) -> Option<SimpleTerm<'static>> {
    use crate::rules::engine::InferenceEngine;
    Some(match t {
        Term::NamedNode(n) => {
            SimpleTerm::Iri(IriRef::new_unchecked(InferenceEngine::intern(n.as_str()).into()))
        }
        Term::BlankNode(b) => {
            SimpleTerm::BlankNode(BnodeId::new_unchecked(InferenceEngine::intern(b.as_str()).into()))
        }
        Term::Literal(l) => match l.language() {
            Some(lang) => SimpleTerm::LiteralLanguage(
                InferenceEngine::intern(l.value()).into(),
                LanguageTag::new_unchecked(InferenceEngine::intern(lang).into()),
            ),
            None => SimpleTerm::LiteralDatatype(
                InferenceEngine::intern(l.value()).into(),
                IriRef::new_unchecked(InferenceEngine::intern(l.datatype().as_str()).into()),
            ),
        },
        #[allow(unreachable_patterns)]
        _ => return None,
    })
}

/// Same string encoding as `rules::extract_str`, so results can be selected in the UI.
pub fn term_to_darkstar(t: &Term) -> String {
    match t {
        Term::NamedNode(n) => format!("i:{}", n.as_str()),
        Term::BlankNode(b) => format!("b:{}", b.as_str()),
        Term::Literal(l) => {
            if let Some(lang) = l.language() {
                format!("l:{}@{}", l.value(), lang)
            } else if l.datatype().as_str() == crate::vocab::XSD_STRING {
                format!("l:{}", l.value())
            } else {
                format!("l:{}^^{}", l.value(), l.datatype().as_str())
            }
        }
        #[allow(unreachable_patterns)]
        other => format!("l:{}", other),
    }
}

/// Lossless Darkstar term encoding for graph mutations (`InferenceEngine::make_term` round-trip safe
/// even when an `xsd:string` contains `@` or `^^`, such as email addresses).
pub fn sophia_term_to_mutation_str<T: sophia::api::term::Term>(term: &T) -> String {
    if let Some(iri) = term.iri() {
        format!("i:{}", iri.as_str())
    } else if let Some(bnode) = term.bnode_id() {
        format!("b:{}", bnode.as_str())
    } else if let Some(lex) = term.lexical_form() {
        if let Some(lang) = term.language_tag() {
            format!("l:{}@{}", lex, lang.as_str())
        } else {
            let dt = term
                .datatype()
                .map(|d| d.as_str().to_string())
                .unwrap_or_else(|| crate::vocab::XSD_STRING.to_string());
            if dt == crate::vocab::XSD_STRING && !lex.contains('@') && !lex.contains("^^") {
                format!("l:{}", lex)
            } else {
                format!("l:{}^^{}", lex, dt)
            }
        }
    } else {
        "b:anon".to_string()
    }
}

// ---------------------------------------------------------------------------
// Dataset adapter
// ---------------------------------------------------------------------------

/// Lightweight SPARQL internal term that borrows `&'a SimpleTerm<'static>` directly
/// from `FastGraph` during triple scans (copying an 8-byte reference on `.clone()`)
/// and only owns a `SimpleTerm<'static>` for constants internalized from the query AST.
#[derive(Clone)]
pub enum SparqlTerm<'a> {
    Borrowed(&'a SimpleTerm<'static>),
    Owned(SimpleTerm<'static>),
}

impl<'a> SparqlTerm<'a> {
    #[inline]
    fn as_simple(&self) -> &SimpleTerm<'static> {
        match self {
            SparqlTerm::Borrowed(t) => t,
            SparqlTerm::Owned(t) => t,
        }
    }
}

impl<'a> PartialEq for SparqlTerm<'a> {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.as_simple() == other.as_simple()
    }
}

impl<'a> Eq for SparqlTerm<'a> {}

impl<'a> std::hash::Hash for SparqlTerm<'a> {
    #[inline]
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        std::hash::Hash::hash(self.as_simple(), state)
    }
}

/// Term matcher where `None` is a wildcard (sophia's `Option` matcher treats `None` as "nothing").
struct Slot<'a>(Option<SimpleTerm<'a>>);

impl<'a> sophia::api::term::matcher::TermMatcher for Slot<'a> {
    type Term = SimpleTerm<'a>;
    fn matches<T2: sophia::api::term::Term + ?Sized>(&self, term: &T2) -> bool {
        match &self.0 {
            Some(mine) => sophia::api::term::Term::eq(mine, term.borrow_term()),
            None => true,
        }
    }
    fn constant(&self) -> Option<&Self::Term> {
        self.0.as_ref()
    }
}

/// Exposes one Darkstar graph as the SPARQL default graph (no named graphs).
#[derive(Clone, Copy)]
pub struct GraphDataset<'a> {
    graph: &'a FastGraph,
}

impl<'a> QueryableDataset<'a> for GraphDataset<'a> {
    type InternalTerm = SparqlTerm<'a>;
    type Error = Infallible;

    fn internal_quads_for_pattern(
        &self,
        subject: Option<&SparqlTerm<'a>>,
        predicate: Option<&SparqlTerm<'a>>,
        object: Option<&SparqlTerm<'a>>,
        graph_name: Option<Option<&SparqlTerm<'a>>>,
    ) -> impl Iterator<Item = Result<InternalQuad<SparqlTerm<'a>>, Infallible>> + use<'a> {
        let in_default = matches!(graph_name, Some(None) | None);
        let pattern = if in_default {
            Some((
                subject.map(|t| t.as_simple().clone()),
                predicate.map(|t| t.as_simple().clone()),
                object.map(|t| t.as_simple().clone()),
            ))
        } else {
            None
        };
        let graph = self.graph;
        pattern.into_iter().flat_map(move |(s, p, o)| {
            graph.triples_matching(Slot(s), Slot(p), Slot(o)).flatten().map(|t| {
                Ok(InternalQuad {
                    subject: SparqlTerm::Borrowed(t[0]),
                    predicate: SparqlTerm::Borrowed(t[1]),
                    object: SparqlTerm::Borrowed(t[2]),
                    graph_name: None,
                })
            })
        })
    }

    fn internalize_term(&self, term: Term) -> Result<SparqlTerm<'a>, Infallible> {
        Ok(SparqlTerm::Owned(
            to_sophia(&term)
                .unwrap_or_else(|| SimpleTerm::BlankNode(BnodeId::new_unchecked("anon".into()))),
        ))
    }

    fn externalize_term(&self, term: SparqlTerm<'a>) -> Result<Term, Infallible> {
        Ok(to_ox(term.as_simple()))
    }
}

// ---------------------------------------------------------------------------
// Statement Classification & Query Evaluation
// ---------------------------------------------------------------------------

fn configured_parser() -> Result<SparqlParser, String> {
    let mut parser = SparqlParser::new();
    for (p, iri) in DEFAULT_PREFIXES {
        parser = parser.with_prefix(*p, *iri).map_err(|e| e.to_string())?;
    }
    Ok(parser)
}

/// Detects whether `sparql_text` is a SPARQL 1.1 Update statement (`INSERT`, `DELETE`, `WITH`, `CLEAR`, `DROP`, `CREATE`, `LOAD`).
pub fn is_update_statement(sparql_text: &str) -> bool {
    let mut rest = sparql_text;
    loop {
        rest = rest.trim_start();
        if rest.starts_with('#') {
            rest = match rest.find('\n') {
                Some(nl) => &rest[nl + 1..],
                None => return false,
            };
            continue;
        }
        let upper_prefix: String = rest.chars().take(12).collect::<String>().to_ascii_uppercase();
        if upper_prefix.starts_with("PREFIX") || upper_prefix.starts_with("BASE") {
            // Skip past closing '>' of IRI declaration
            if let Some(gt) = rest.find('>') {
                rest = &rest[gt + 1..];
                // Optional trailing dot in Turtle-style prefix
                let trimmed = rest.trim_start();
                if let Some(after_dot) = trimmed.strip_prefix('.') {
                    rest = after_dot;
                }
                continue;
            } else {
                return false;
            }
        }
        let kw: String = rest
            .chars()
            .take_while(|c| c.is_ascii_alphabetic())
            .collect::<String>()
            .to_ascii_uppercase();
        return matches!(
            kw.as_str(),
            "INSERT" | "DELETE" | "WITH" | "CLEAR" | "DROP" | "CREATE" | "LOAD" | "COPY" | "MOVE" | "ADD"
        );
    }
}

/// Parses and evaluates a read-only SPARQL query (`SELECT` / `ASK` / `CONSTRUCT` / `DESCRIBE`) over `graph`.
/// Stops after `max_rows` results and cancels evaluation after `timeout`.
pub fn run_query(
    graph: &FastGraph,
    query: &str,
    max_rows: usize,
    timeout: Duration,
) -> Result<SparqlOutput, String> {
    let parsed = configured_parser()?
        .parse_query(query)
        .map_err(|e| format!("구문 오류 (syntax error): {}", e))?;

    let start = Instant::now();
    let token = CancellationToken::new();
    let (done_tx, done_rx) = std::sync::mpsc::channel::<()>();
    {
        let token = token.clone();
        std::thread::spawn(move || {
            if done_rx.recv_timeout(timeout).is_err() {
                token.cancel();
            }
        });
    }

    let evaluator = QueryEvaluator::new().with_cancellation_token(token);
    let dataset = GraphDataset { graph };
    let results = evaluator.prepare(&parsed).execute(dataset).map_err(|e| e.to_string());
    let timeout_msg = || {
        format!(
            "{}초 안에 끝나지 않아 중단했습니다. LIMIT을 추가하거나 조건을 좁혀 보세요. (Query cancelled after {}s.)",
            timeout.as_secs(),
            timeout.as_secs()
        )
    };

    let mut truncated = false;
    let out = match results? {
        QueryResults::Boolean(b) => SparqlResult::Ask(b),
        QueryResults::Solutions(solutions) => {
            let vars: Vec<String> = solutions
                .variables()
                .iter()
                .map(|v| v.as_str().to_string())
                .collect();
            let mut rows = Vec::new();
            for sol in solutions {
                if rows.len() >= max_rows {
                    truncated = true;
                    break;
                }
                let sol = sol.map_err(|e| {
                    if start.elapsed() >= timeout {
                        timeout_msg()
                    } else {
                        e.to_string()
                    }
                })?;
                rows.push(
                    sol.values()
                        .iter()
                        .map(|v| v.as_ref().map(term_to_darkstar))
                        .collect(),
                );
            }
            SparqlResult::Select { vars, rows }
        }
        QueryResults::Graph(triples) => {
            let mut rows = Vec::new();
            for t in triples {
                if rows.len() >= max_rows {
                    truncated = true;
                    break;
                }
                let t = t.map_err(|e| {
                    if start.elapsed() >= timeout {
                        timeout_msg()
                    } else {
                        e.to_string()
                    }
                })?;
                rows.push([
                    term_to_darkstar(&Term::from(t.subject)),
                    term_to_darkstar(&Term::from(t.predicate)),
                    term_to_darkstar(&t.object),
                ]);
            }
            SparqlResult::Graph(rows)
        }
    };
    let _ = done_tx.send(());
    Ok(SparqlOutput {
        result: out,
        truncated,
        elapsed: start.elapsed(),
    })
}

// ---------------------------------------------------------------------------
// SPARQL 1.1 Update Planner (Dry-Run & Atomic Undoable Execution)
// ---------------------------------------------------------------------------

/// Evaluates a SPARQL 1.1 Update script against `asserted_graph` (using `query_graph` for `WHERE`
/// pattern matching, which may include `inferred` and `imported` triples) and computes the exact
/// atomic `(removes, adds)` change set without mutating the input graphs.
pub fn plan_update(
    asserted_graph: &FastGraph,
    extra_read_graph: Option<&FastGraph>,
    update_str: &str,
    timeout: Duration,
) -> Result<(SparqlUpdatePlan, Duration), String> {
    let parsed = configured_parser()?
        .parse_update(update_str)
        .map_err(|e| format!("SPARQL Update 구문 오류 (syntax error): {}", e))?;

    let start = Instant::now();
    let token = CancellationToken::new();
    let (done_tx, done_rx) = std::sync::mpsc::channel::<()>();
    {
        let token = token.clone();
        std::thread::spawn(move || {
            if done_rx.recv_timeout(timeout).is_err() {
                token.cancel();
            }
        });
    }

    let mut working_asserted = asserted_graph.clone();
    let mut skipped_non_asserted_deletes = 0usize;
    let batch_uid = uuid::Uuid::new_v4().simple().to_string();
    let short_uid = &batch_uid[..8];
    let mut row_counter = 0usize;

    for (op_idx, op) in parsed.operations.iter().enumerate() {
        if start.elapsed() >= timeout {
            let _ = done_tx.send(());
            return Err(format!(
                "SPARQL Update가 {}초 제한 시간을 초과하여 취소되었습니다.",
                timeout.as_secs()
            ));
        }

        match op {
            GraphUpdateOperation::InsertData { data } => {
                let mut bnode_map: HashMap<String, BlankNode> = HashMap::new();
                for quad in data {
                    ensure_default_graph(&quad.graph_name)?;
                    let (s, p, o) = instantiate_data_quad(quad, short_uid, op_idx, &mut bnode_map)?;
                    let _ = working_asserted.insert(&s, &p, &o);
                }
            }
            GraphUpdateOperation::DeleteData { data } => {
                for quad in data {
                    ensure_default_graph(&quad.graph_name)?;
                    let (s, p, o) = convert_ground_quad(quad)?;
                    if working_asserted.contains(&s, &p, &o).unwrap_or(false) {
                        let _ = working_asserted.remove(&s, &p, &o);
                    } else if extra_read_graph.is_some_and(|g| g.contains(&s, &p, &o).unwrap_or(false))
                    {
                        skipped_non_asserted_deletes += 1;
                    }
                }
            }
            GraphUpdateOperation::DeleteInsert {
                delete,
                insert,
                using,
                pattern,
            } => {
                // Build queryable graph = current working_asserted ∪ extra_read_graph (inferred/imported)
                let mut eval_graph = working_asserted.clone();
                if let Some(extra) = extra_read_graph {
                    for t in extra.triples().flatten() {
                        let _ = eval_graph.insert(t.s(), t.p(), t.o());
                    }
                }

                let select_query = Query::Select {
                    dataset: using.clone(),
                    pattern: (**pattern).clone(),
                    base_iri: parsed.base_iri.clone(),
                };

                let evaluator = QueryEvaluator::new().with_cancellation_token(token.clone());
                let results = evaluator
                    .prepare(&select_query)
                    .execute(GraphDataset { graph: &eval_graph })
                    .map_err(|e| e.to_string())?;

                let mut to_delete: Vec<(
                    SimpleTerm<'static>,
                    SimpleTerm<'static>,
                    SimpleTerm<'static>,
                )> = Vec::new();
                let mut to_insert: Vec<(
                    SimpleTerm<'static>,
                    SimpleTerm<'static>,
                    SimpleTerm<'static>,
                )> = Vec::new();

                if let QueryResults::Solutions(solutions) = results {
                    for sol_res in solutions {
                        let sol = sol_res.map_err(|e| {
                            if start.elapsed() >= timeout {
                                format!(
                                    "SPARQL Update가 {}초 제한 시간을 초과했습니다.",
                                    timeout.as_secs()
                                )
                            } else {
                                e.to_string()
                            }
                        })?;
                        row_counter += 1;

                        for del_pat in delete {
                            ensure_default_graph_pattern(&del_pat.graph_name)?;
                            if let Some(triple) = instantiate_ground_pattern(del_pat, &sol) {
                                to_delete.push(triple);
                            }
                        }

                        let mut row_bnodes: HashMap<String, BlankNode> = HashMap::new();
                        for ins_pat in insert {
                            ensure_default_graph_pattern(&ins_pat.graph_name)?;
                            if let Some(triple) = instantiate_quad_pattern(
                                ins_pat,
                                &sol,
                                short_uid,
                                row_counter,
                                &mut row_bnodes,
                            ) {
                                to_insert.push(triple);
                            }
                        }
                    }
                }

                // W3C SPARQL 1.1 Update §3.1.3: deletions happen before insertions
                for (s, p, o) in to_delete {
                    if working_asserted.contains(&s, &p, &o).unwrap_or(false) {
                        let _ = working_asserted.remove(&s, &p, &o);
                    } else if eval_graph.contains(&s, &p, &o).unwrap_or(false) {
                        skipped_non_asserted_deletes += 1;
                    }
                }
                for (s, p, o) in to_insert {
                    let _ = working_asserted.insert(&s, &p, &o);
                }
            }
            GraphUpdateOperation::Clear { graph, silent }
            | GraphUpdateOperation::Drop { graph, silent } => match graph {
                GraphTarget::DefaultGraph | GraphTarget::AllGraphs => {
                    working_asserted = FastGraph::new();
                }
                GraphTarget::NamedNode(_) | GraphTarget::NamedGraphs => {
                    if !silent {
                        let _ = done_tx.send(());
                        return Err(
                            "Darkstar는 단일 기본 그래프(Default Graph)만 지원합니다. CLEAR DEFAULT 를 사용하세요. (Named graphs are not supported; use CLEAR DEFAULT.)".to_string(),
                        );
                    }
                }
            },
            GraphUpdateOperation::Create { silent, .. } => {
                if !silent {
                    let _ = done_tx.send(());
                    return Err(
                        "Named Graph 생성(CREATE GRAPH)은 지원하지 않습니다. (Named graphs are not supported.)"
                            .to_string(),
                    );
                }
            }
            GraphUpdateOperation::Load { silent, .. } => {
                if !silent {
                    let _ = done_tx.send(());
                    return Err(
                        "SPARQL LOAD 대신 파일 > 열기 또는 owl:imports 기능을 사용해 주세요. (SPARQL LOAD is not supported; use File > Open or owl:imports.)"
                            .to_string(),
                    );
                }
            }
        }
    }

    // Compute exact net diff against original `asserted_graph`
    let mut removes = Vec::new();
    for t in asserted_graph.triples().flatten() {
        if !working_asserted.contains(t.s(), t.p(), t.o()).unwrap_or(false) {
            removes.push([
                sophia_term_to_mutation_str(&t.s()),
                sophia_term_to_mutation_str(&t.p()),
                sophia_term_to_mutation_str(&t.o()),
            ]);
        }
    }

    let mut adds = Vec::new();
    for t in working_asserted.triples().flatten() {
        if !asserted_graph.contains(t.s(), t.p(), t.o()).unwrap_or(false) {
            adds.push([
                sophia_term_to_mutation_str(&t.s()),
                sophia_term_to_mutation_str(&t.p()),
                sophia_term_to_mutation_str(&t.o()),
            ]);
        }
    }

    removes.sort_unstable();
    adds.sort_unstable();

    let _ = done_tx.send(());
    let elapsed = start.elapsed();
    Ok((
        SparqlUpdatePlan {
            removes,
            adds,
            skipped_non_asserted_deletes,
            operations_count: parsed.operations.len(),
            applied: false,
        },
        elapsed,
    ))
}

fn ensure_default_graph(gn: &GraphName) -> Result<(), String> {
    match gn {
        GraphName::DefaultGraph => Ok(()),
        GraphName::NamedNode(n) => Err(format!(
            "GRAPH <{}> 지정은 지원하지 않습니다. 기본 그래프(Default Graph)를 사용해 주세요.",
            n.as_str()
        )),
    }
}

fn ensure_default_graph_pattern(gn: &GraphNamePattern) -> Result<(), String> {
    match gn {
        GraphNamePattern::DefaultGraph => Ok(()),
        other => Err(format!(
            "GRAPH {} 패턴은 지원하지 않습니다. 기본 그래프(Default Graph)에서 실행해 주세요.",
            other
        )),
    }
}

fn instantiate_data_quad(
    quad: &Quad,
    uid: &str,
    op_idx: usize,
    bnode_map: &mut HashMap<String, BlankNode>,
) -> Result<
    (
        SimpleTerm<'static>,
        SimpleTerm<'static>,
        SimpleTerm<'static>,
    ),
    String,
> {
    let s_term = match &quad.subject {
        NamedOrBlankNode::NamedNode(n) => Term::NamedNode(n.clone()),
        NamedOrBlankNode::BlankNode(b) => {
            let mapped = bnode_map
                .entry(b.as_str().to_string())
                .or_insert_with(|| {
                    BlankNode::new_unchecked(format!("u_{}_{}_{}", uid, op_idx, b.as_str()))
                })
                .clone();
            Term::BlankNode(mapped)
        }
    };
    let p_term = Term::NamedNode(quad.predicate.clone());
    let o_term = match &quad.object {
        Term::BlankNode(b) => {
            let mapped = bnode_map
                .entry(b.as_str().to_string())
                .or_insert_with(|| {
                    BlankNode::new_unchecked(format!("u_{}_{}_{}", uid, op_idx, b.as_str()))
                })
                .clone();
            Term::BlankNode(mapped)
        }
        other => other.clone(),
    };

    Ok((
        to_sophia(&s_term).ok_or("Unsupported subject term")?,
        to_sophia(&p_term).ok_or("Unsupported predicate term")?,
        to_sophia(&o_term).ok_or("Unsupported object term")?,
    ))
}

fn convert_ground_quad(
    quad: &GroundQuad,
) -> Result<
    (
        SimpleTerm<'static>,
        SimpleTerm<'static>,
        SimpleTerm<'static>,
    ),
    String,
> {
    let s_term = Term::NamedNode(quad.subject.clone());
    let p_term = Term::NamedNode(quad.predicate.clone());
    let o_term = match &quad.object {
        GroundTerm::NamedNode(n) => Term::NamedNode(n.clone()),
        GroundTerm::Literal(l) => Term::Literal(l.clone()),
        #[allow(unreachable_patterns)]
        _ => return Err("Unsupported ground object in DELETE DATA".to_string()),
    };
    Ok((
        to_sophia(&s_term).ok_or("Unsupported subject")?,
        to_sophia(&p_term).ok_or("Unsupported predicate")?,
        to_sophia(&o_term).ok_or("Unsupported object")?,
    ))
}

fn instantiate_ground_pattern(
    pat: &GroundQuadPattern,
    sol: &QuerySolution,
) -> Option<(
    SimpleTerm<'static>,
    SimpleTerm<'static>,
    SimpleTerm<'static>,
)> {
    let s_ox = match &pat.subject {
        GroundTermPattern::NamedNode(n) => Term::NamedNode(n.clone()),
        GroundTermPattern::Literal(_) => return None, // Literals cannot be RDF subjects
        GroundTermPattern::Variable(v) => {
            let bound = sol.get(v)?.clone();
            if matches!(bound, Term::Literal(_)) {
                return None;
            }
            bound
        }
        #[allow(unreachable_patterns)]
        _ => return None,
    };

    let p_ox = match &pat.predicate {
        NamedNodePattern::NamedNode(n) => Term::NamedNode(n.clone()),
        NamedNodePattern::Variable(v) => {
            let bound = sol.get(v)?.clone();
            if !matches!(bound, Term::NamedNode(_)) {
                return None;
            }
            bound
        }
    };

    let o_ox = match &pat.object {
        GroundTermPattern::NamedNode(n) => Term::NamedNode(n.clone()),
        GroundTermPattern::Literal(l) => Term::Literal(l.clone()),
        GroundTermPattern::Variable(v) => sol.get(v)?.clone(),
        #[allow(unreachable_patterns)]
        _ => return None,
    };

    Some((to_sophia(&s_ox)?, to_sophia(&p_ox)?, to_sophia(&o_ox)?))
}

fn instantiate_quad_pattern(
    pat: &QuadPattern,
    sol: &QuerySolution,
    uid: &str,
    row_id: usize,
    row_bnodes: &mut HashMap<String, BlankNode>,
) -> Option<(
    SimpleTerm<'static>,
    SimpleTerm<'static>,
    SimpleTerm<'static>,
)> {
    let mut map_bnode = |b: &BlankNode| -> Term {
        let mapped = row_bnodes
            .entry(b.as_str().to_string())
            .or_insert_with(|| {
                BlankNode::new_unchecked(format!("u_{}_r{}_{}", uid, row_id, b.as_str()))
            })
            .clone();
        Term::BlankNode(mapped)
    };

    let s_ox = match &pat.subject {
        TermPattern::NamedNode(n) => Term::NamedNode(n.clone()),
        TermPattern::BlankNode(b) => map_bnode(b),
        TermPattern::Literal(_) => return None,
        TermPattern::Variable(v) => {
            let bound = sol.get(v)?.clone();
            match bound {
                Term::NamedNode(_) | Term::BlankNode(_) => bound,
                _ => return None,
            }
        }
        #[allow(unreachable_patterns)]
        _ => return None,
    };

    let p_ox = match &pat.predicate {
        NamedNodePattern::NamedNode(n) => Term::NamedNode(n.clone()),
        NamedNodePattern::Variable(v) => {
            let bound = sol.get(v)?.clone();
            if !matches!(bound, Term::NamedNode(_)) {
                return None;
            }
            bound
        }
    };

    let o_ox = match &pat.object {
        TermPattern::NamedNode(n) => Term::NamedNode(n.clone()),
        TermPattern::BlankNode(b) => map_bnode(b),
        TermPattern::Literal(l) => Term::Literal(l.clone()),
        TermPattern::Variable(v) => sol.get(v)?.clone(),
        #[allow(unreachable_patterns)]
        _ => return None,
    };

    Some((to_sophia(&s_ox)?, to_sophia(&p_ox)?, to_sophia(&o_ox)?))
}

// ---------------------------------------------------------------------------
// Export Helpers (TSV, CSV, W3C SPARQL JSON, CONSTRUCT Turtle)
// ---------------------------------------------------------------------------

pub fn sparql_tsv(r: &SparqlResult) -> String {
    let clean = |s: &str| s.replace(['\t', '\n', '\r'], " ");
    let term = |t: &str| {
        clean(
            t.strip_prefix("i:")
                .or_else(|| t.strip_prefix("l:"))
                .unwrap_or(t),
        )
    };
    match r {
        SparqlResult::Ask(b) => b.to_string(),
        SparqlResult::Select { vars, rows } => {
            let mut out = vars.join("\t");
            for row in rows {
                out.push('\n');
                out.push_str(
                    &row.iter()
                        .map(|c| c.as_deref().map(term).unwrap_or_default())
                        .collect::<Vec<_>>()
                        .join("\t"),
                );
            }
            out
        }
        SparqlResult::Graph(ts) => {
            let mut out = String::from("subject\tpredicate\tobject");
            for t in ts {
                out.push('\n');
                out.push_str(&t.iter().map(|x| term(x)).collect::<Vec<_>>().join("\t"));
            }
            out
        }
        SparqlResult::Update(plan) => {
            let mut out = String::from("action\tsubject\tpredicate\tobject");
            for [s, p, o] in &plan.removes {
                out.push_str(&format!("\nDELETE\t{}\t{}\t{}", term(s), term(p), term(o)));
            }
            for [s, p, o] in &plan.adds {
                out.push_str(&format!("\nINSERT\t{}\t{}\t{}", term(s), term(p), term(o)));
            }
            out
        }
    }
}

pub fn sparql_csv(r: &SparqlResult) -> String {
    fn csv_cell(raw: &str) -> String {
        let stripped = raw
            .strip_prefix("i:")
            .or_else(|| raw.strip_prefix("l:"))
            .unwrap_or(raw);
        if stripped.contains([',', '"', '\n', '\r']) {
            format!("\"{}\"", stripped.replace('"', "\"\""))
        } else {
            stripped.to_string()
        }
    }

    match r {
        SparqlResult::Ask(b) => format!("result\n{}\n", b),
        SparqlResult::Select { vars, rows } => {
            let mut out = vars
                .iter()
                .map(|v| csv_cell(v))
                .collect::<Vec<_>>()
                .join(",");
            out.push('\n');
            for row in rows {
                let line = row
                    .iter()
                    .map(|c| c.as_deref().map(csv_cell).unwrap_or_default())
                    .collect::<Vec<_>>()
                    .join(",");
                out.push_str(&line);
                out.push('\n');
            }
            out
        }
        SparqlResult::Graph(triples) => {
            let mut out = String::from("subject,predicate,object\n");
            for [s, p, o] in triples {
                out.push_str(&format!("{},{},{}\n", csv_cell(s), csv_cell(p), csv_cell(o)));
            }
            out
        }
        SparqlResult::Update(plan) => {
            let mut out = String::from("action,subject,predicate,object\n");
            for [s, p, o] in &plan.removes {
                out.push_str(&format!("DELETE,{},{},{}\n", csv_cell(s), csv_cell(p), csv_cell(o)));
            }
            for [s, p, o] in &plan.adds {
                out.push_str(&format!("INSERT,{},{},{}\n", csv_cell(s), csv_cell(p), csv_cell(o)));
            }
            out
        }
    }
}

/// Serializes query results in W3C `application/sparql-results+json` (or JSON triples for CONSTRUCT/Update).
pub fn sparql_json(r: &SparqlResult) -> String {
    fn term_json(t: &str) -> serde_json::Value {
        if let Some(iri) = t.strip_prefix("i:") {
            serde_json::json!({ "type": "uri", "value": iri })
        } else if let Some(bnode) = t.strip_prefix("b:") {
            serde_json::json!({ "type": "bnode", "value": bnode })
        } else if let Some(lit) = t.strip_prefix("l:") {
            if let Some(idx) = lit.rfind("^^") {
                serde_json::json!({
                    "type": "literal",
                    "value": &lit[..idx],
                    "datatype": &lit[idx + 2..]
                })
            } else if let Some(idx) = lit.rfind('@') {
                serde_json::json!({
                    "type": "literal",
                    "value": &lit[..idx],
                    "xml:lang": &lit[idx + 1..]
                })
            } else {
                serde_json::json!({ "type": "literal", "value": lit })
            }
        } else {
            serde_json::json!({ "type": "literal", "value": t })
        }
    }

    let doc = match r {
        SparqlResult::Ask(b) => serde_json::json!({
            "head": {},
            "boolean": b
        }),
        SparqlResult::Select { vars, rows } => {
            let bindings: Vec<serde_json::Value> = rows
                .iter()
                .map(|row| {
                    let mut obj = serde_json::Map::new();
                    for (idx, var) in vars.iter().enumerate() {
                        if let Some(Some(val)) = row.get(idx) {
                            obj.insert(var.clone(), term_json(val));
                        }
                    }
                    serde_json::Value::Object(obj)
                })
                .collect();
            serde_json::json!({
                "head": { "vars": vars },
                "results": { "bindings": bindings }
            })
        }
        SparqlResult::Graph(triples) => {
            let items: Vec<serde_json::Value> = triples
                .iter()
                .map(|[s, p, o]| {
                    serde_json::json!({
                        "subject": term_json(s),
                        "predicate": term_json(p),
                        "object": term_json(o),
                    })
                })
                .collect();
            serde_json::json!({ "triples": items })
        }
        SparqlResult::Update(plan) => {
            serde_json::json!({
                "applied": plan.applied,
                "operations": plan.operations_count,
                "deleted_count": plan.removes.len(),
                "inserted_count": plan.adds.len(),
                "deleted": plan.removes,
                "inserted": plan.adds,
            })
        }
    };

    serde_json::to_string_pretty(&doc).unwrap_or_else(|_| "{}".to_string())
}

/// Serializes `CONSTRUCT` / `DESCRIBE` triples as a valid Turtle document.
pub fn construct_triples_to_turtle(triples: &[[String; 3]]) -> String {
    use crate::rules::engine::InferenceEngine;
    let mut g = FastGraph::new();
    for [s, p, o] in triples {
        let st = InferenceEngine::make_term(s);
        let pt = InferenceEngine::make_term(p);
        let ot = InferenceEngine::make_term(o);
        let _ = g.insert(&st, &pt, &ot);
    }
    crate::core::io::serialize_graph(&g, crate::core::io::OntologyFormat::Turtle)
        .unwrap_or_default()
}

/// Helper used for tests and callers that want unique triples from a slice.
pub fn dedup_triples(triples: &[[String; 3]]) -> Vec<[String; 3]> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for t in triples {
        if seen.insert(t.clone()) {
            out.push(t.clone());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::io::{parse_into, OntologyFormat};

    fn graph(ttl: &str) -> FastGraph {
        let mut g = FastGraph::new();
        parse_into(&mut g, ttl, OntologyFormat::Turtle, None).unwrap();
        g
    }

    const DATA: &str = r#"
        @prefix ex: <http://example.org/> .
        @prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .
        ex:kim a ex:Activist ; rdfs:label "김아무개"@ko ; ex:age 25 ; ex:knows ex:lee .
        ex:lee a ex:Activist ; rdfs:label "이아무개"@ko ; ex:age 31 .
        ex:park a ex:Merchant ; rdfs:label "박아무개"@ko .
    "#;

    #[test]
    fn select_filter_optional_order_count() {
        let g = graph(DATA);
        let q = r#"PREFIX ex: <http://example.org/>
            SELECT ?x ?label ?friend WHERE {
              ?x a ex:Activist ; rdfs:label ?label ; ex:age ?age .
              OPTIONAL { ?x ex:knows ?friend }
              FILTER(?age > 20 && LANG(?label) = "ko")
            } ORDER BY DESC(?age)"#;
        let out = run_query(&g, q, 100, Duration::from_secs(10)).unwrap();
        let SparqlResult::Select { vars, rows } = out.result else {
            panic!()
        };
        assert_eq!(vars, vec!["x", "label", "friend"]);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0][0].as_deref(), Some("i:http://example.org/lee"));
        assert_eq!(rows[0][1].as_deref(), Some("l:이아무개@ko"));
        assert_eq!(rows[0][2], None);
        assert_eq!(rows[1][2].as_deref(), Some("i:http://example.org/lee"));

        let q = "PREFIX ex: <http://example.org/> SELECT ?t (COUNT(?x) AS ?n) WHERE { ?x a ?t } GROUP BY ?t ORDER BY ?t";
        let SparqlResult::Select { rows, .. } =
            run_query(&g, q, 100, Duration::from_secs(10)).unwrap().result
        else {
            panic!()
        };
        assert_eq!(
            rows[0][1].as_deref(),
            Some("l:2^^http://www.w3.org/2001/XMLSchema#integer")
        );
    }

    #[test]
    fn ask_construct_limit_and_errors() {
        let g = graph(DATA);
        let SparqlResult::Ask(b) = run_query(
            &g,
            "ASK { ?x rdfs:label \"박아무개\"@ko }",
            10,
            Duration::from_secs(5),
        )
        .unwrap()
        .result
        else {
            panic!()
        };
        assert!(b);
        let out = run_query(
            &g,
            "CONSTRUCT { ?x rdfs:seeAlso ?y } WHERE { ?x <http://example.org/knows> ?y }",
            10,
            Duration::from_secs(5),
        )
        .unwrap();
        let SparqlResult::Graph(t) = out.result else {
            panic!()
        };
        assert_eq!(t.len(), 1);
        let out = run_query(&g, "SELECT * WHERE { ?s ?p ?o }", 3, Duration::from_secs(5)).unwrap();
        assert!(out.truncated);
        assert!(run_query(&g, "SELEC * WHERE { ?s ?p ?o }", 3, Duration::from_secs(5)).is_err());
    }

    #[test]
    fn sparql_update_insert_delete_where_and_manager_undo() {
        let mut mgr = crate::core::manager::DarkstarManager::new();
        parse_into(
            &mut mgr.memory.asserted_graph,
            DATA,
            OntologyFormat::Turtle,
            None,
        )
        .unwrap();
        mgr.invalidate_reasoning();
        mgr.run_reasoning(&crate::core::settings::ReasonerRules::default());

        let initial_count = mgr.memory.asserted_graph.triples().count();

        let upd = r#"
            # 1. Insert new person with email containing '@'
            PREFIX ex: <http://example.org/>
            INSERT DATA {
                ex:choi a ex:Activist ;
                        rdfs:label "최아무개"@ko ;
                        ex:email "choi@example.org" ;
                        ex:age 28 .
            } ;
            # 2. Refactor ex:Activist -> ex:IndependenceActivist
            DELETE { ?x a ex:Activist }
            INSERT { ?x a ex:IndependenceActivist }
            WHERE  { ?x a ex:Activist }
        "#;

        assert!(is_update_statement(upd));
        let (plan, _) = plan_update(
            &mgr.memory.asserted_graph,
            Some(&mgr.memory.main_graph),
            upd,
            Duration::from_secs(10),
        )
        .unwrap();

        // kim and lee were ex:Activist originally -> 2 removed; choi's ex:Activist was inserted then refactored in step 2
        assert_eq!(plan.removes.len(), 2);
        // choi gets 4 triples (IndependenceActivist, label, email, age) + kim & lee get IndependenceActivist = 6 new triples
        assert_eq!(plan.adds.len(), 6);

        let removes_tuples: Vec<(String, String, String)> = plan
            .removes
            .iter()
            .cloned()
            .map(|[s, p, o]| (s, p, o))
            .collect();
        let adds_tuples: Vec<(String, String, String)> = plan
            .adds
            .iter()
            .cloned()
            .map(|[s, p, o]| (s, p, o))
            .collect();

        mgr.apply_changes(removes_tuples, adds_tuples);
        assert_eq!(
            mgr.memory.asserted_graph.triples().count(),
            initial_count - 2 + 6
        );

        // Verify email plain string with '@' survived round-trip as xsd:string (not language-tagged!)
        let email_ask = run_query(
            &mgr.memory.asserted_graph,
            "PREFIX ex: <http://example.org/> ASK { ex:choi ex:email ?e . FILTER(DATATYPE(?e) = xsd:string && STR(?e) = \"choi@example.org\") }",
            10,
            Duration::from_secs(5),
        )
        .unwrap();
        assert!(matches!(email_ask.result, SparqlResult::Ask(true)));

        // Single Undo restores exact original graph!
        mgr.undo();
        assert_eq!(mgr.memory.asserted_graph.triples().count(), initial_count);
        let orig_ask = run_query(
            &mgr.memory.asserted_graph,
            "PREFIX ex: <http://example.org/> ASK { ex:kim a ex:Activist . FILTER NOT EXISTS { ex:choi ?p ?o } }",
            10,
            Duration::from_secs(5),
        )
        .unwrap();
        assert!(matches!(orig_ask.result, SparqlResult::Ask(true)));
    }

    #[test]
    fn delete_data_clear_and_export_formats() {
        let g = graph(DATA);
        let (plan_del, _) = plan_update(
            &g,
            None,
            "PREFIX ex: <http://example.org/> DELETE DATA { ex:kim ex:knows ex:lee }",
            Duration::from_secs(5),
        )
        .unwrap();
        assert_eq!(plan_del.removes.len(), 1);
        assert!(plan_del.adds.is_empty());

        let (plan_clear, _) = plan_update(&g, None, "CLEAR DEFAULT", Duration::from_secs(5)).unwrap();
        assert_eq!(plan_clear.removes.len(), g.triples().count());

        // CSV / JSON / Turtle exports
        let sel = run_query(
            &g,
            "PREFIX ex: <http://example.org/> SELECT ?x ?age WHERE { ?x ex:age ?age } ORDER BY ?age",
            10,
            Duration::from_secs(5),
        )
        .unwrap();
        let csv = sparql_csv(&sel.result);
        assert!(csv.starts_with("x,age\nhttp://example.org/kim,"));

        let js: serde_json::Value = serde_json::from_str(&sparql_json(&sel.result)).unwrap();
        assert_eq!(js["results"]["bindings"].as_array().unwrap().len(), 2);

        let con = run_query(
            &g,
            "PREFIX ex: <http://example.org/> CONSTRUCT { ?x ex:friend ?y } WHERE { ?x ex:knows ?y }",
            10,
            Duration::from_secs(5),
        )
        .unwrap();
        if let SparqlResult::Graph(triples) = &con.result {
            let ttl = construct_triples_to_turtle(triples);
            let reparsed = graph(&ttl);
            assert_eq!(reparsed.triples().count(), 1);
        } else {
            panic!("expected Graph result");
        }
    }
}
