//! Custom SWRL / Datalog forward-chaining rule parser, evaluator, and backward explainer.
//!
//! Supported syntax examples:
//! ```text
//! @prefix ex: <http://example.org/> .
//!
//! # 1. SWRL style (^ or , conjunction; -> or => implication)
//! [uncle-rule] ex:hasParent(?x, ?p) ^ ex:hasBrother(?p, ?u) -> ex:hasUncle(?x, ?u)
//!
//! # 2. Class atoms + numeric / inequality filters
//! [adult-rule] ex:Person(?x) ^ ex:age(?x, ?a) ^ ?a >= 19 -> ex:Adult(?x)
//!
//! # 3. Datalog triple pattern style
//! [colleague] (?x ex:worksFor ?org), (?y ex:worksFor ?org), ?x != ?y => (?x ex:colleagueOf ?y)
//! ```

use std::collections::{HashMap, HashSet};

use regex::Regex;
use sophia::api::prelude::*;
use sophia::api::term::matcher::Any;

use crate::memory::{normalize_term, DarkstarGraph, Fact, Inconsistency};
use crate::rules::engine::InferenceEngine;
use crate::rules::{extract_str, InferenceRule};
use crate::vocab::{OWL_DIFFERENT_FROM, OWL_SAME_AS, RDF_TYPE, STANDARD_PREFIXES, XSD};

pub const SWRLB: &str = "http://www.w3.org/2003/11/swrlb#";
const DEFAULT_EX_NS: &str = "http://example.org/";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RuleTerm {
    Var(String),
    /// Canonical Darkstar term string (`i:...`, `l:...`, `b:...`).
    Const(String),
}

impl RuleTerm {
    pub fn display(&self) -> String {
        match self {
            RuleTerm::Var(v) => format!("?{}", v),
            RuleTerm::Const(c) => short_const(c),
        }
    }
}

fn short_const(c: &str) -> String {
    if let Some(iri) = c.strip_prefix("i:") {
        crate::shacl::short_iri(iri)
    } else if let Some(lit) = c.strip_prefix("l:") {
        if let Some(idx) = lit.rfind("^^") {
            let (lex, dt) = (&lit[..idx], &lit[idx + 2..]);
            if dt.starts_with(XSD)
                && matches!(
                    &dt[XSD.len()..],
                    "integer" | "decimal" | "double" | "float" | "boolean" | "int" | "long"
                )
            {
                return lex.to_string();
            }
            format!("\"{}\"^^{}", lex, crate::shacl::short_iri(dt))
        } else if let Some(idx) = lit.rfind('@') {
            format!("\"{}\"@{}", &lit[..idx], &lit[idx + 1..])
        } else {
            format!("\"{}\"", lit)
        }
    } else {
        c.to_string()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TriplePattern {
    pub s: RuleTerm,
    pub p: RuleTerm,
    pub o: RuleTerm,
}

impl TriplePattern {
    pub fn display(&self) -> String {
        if self.p == RuleTerm::Const(format!("i:{}", RDF_TYPE)) {
            if let RuleTerm::Const(cls) = &self.o {
                return format!("{}({})", short_const(cls), self.s.display());
            }
        }
        if let RuleTerm::Const(pred) = &self.p {
            return format!(
                "{}({}, {})",
                short_const(pred),
                self.s.display(),
                self.o.display()
            );
        }
        format!(
            "({} {} {})",
            self.s.display(),
            self.p.display(),
            self.o.display()
        )
    }

    fn collect_vars(&self, out: &mut HashSet<String>) {
        for t in [&self.s, &self.p, &self.o] {
            if let RuleTerm::Var(v) = t {
                out.insert(v.clone());
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterOp {
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    Contains,
    StartsWith,
    EndsWith,
    MatchesRegex,
}

impl FilterOp {
    fn symbol(&self) -> &'static str {
        match self {
            FilterOp::Eq => "==",
            FilterOp::Ne => "!=",
            FilterOp::Lt => "<",
            FilterOp::Le => "<=",
            FilterOp::Gt => ">",
            FilterOp::Ge => ">=",
            FilterOp::Contains => "contains",
            FilterOp::StartsWith => "startsWith",
            FilterOp::EndsWith => "endsWith",
            FilterOp::MatchesRegex => "matches",
        }
    }
}

#[derive(Debug, Clone)]
pub struct FilterAtom {
    pub op: FilterOp,
    pub left: RuleTerm,
    pub right: RuleTerm,
    compiled_re: Option<Regex>,
}

impl FilterAtom {
    fn new(op: FilterOp, left: RuleTerm, right: RuleTerm) -> Result<Self, String> {
        let compiled_re = if op == FilterOp::MatchesRegex {
            if let RuleTerm::Const(c) = &right {
                let pat = literal_lexical(c);
                Some(
                    Regex::new(&pat)
                        .map_err(|e| format!("정규식 오류 (Invalid regex '{}'): {}", pat, e))?,
                )
            } else {
                None
            }
        } else {
            None
        };
        Ok(Self {
            op,
            left,
            right,
            compiled_re,
        })
    }

    pub fn display(&self) -> String {
        match self.op {
            FilterOp::Contains | FilterOp::StartsWith | FilterOp::EndsWith | FilterOp::MatchesRegex => {
                format!(
                    "swrlb:{}({}, {})",
                    self.op.symbol(),
                    self.left.display(),
                    self.right.display()
                )
            }
            _ => format!(
                "{} {} {}",
                self.left.display(),
                self.op.symbol(),
                self.right.display()
            ),
        }
    }

    fn collect_vars(&self, out: &mut HashSet<String>) {
        if let RuleTerm::Var(v) = &self.left {
            out.insert(v.clone());
        }
        if let RuleTerm::Var(v) = &self.right {
            out.insert(v.clone());
        }
    }

    pub fn eval(&self, env: &HashMap<String, String>) -> bool {
        let Some(lv) = resolve_term(&self.left, env) else {
            return false;
        };
        let Some(rv) = resolve_term(&self.right, env) else {
            return false;
        };

        match self.op {
            FilterOp::Eq => terms_equal(lv, rv),
            FilterOp::Ne => !terms_equal(lv, rv),
            FilterOp::Lt => compare_terms(lv, rv) == Some(std::cmp::Ordering::Less),
            FilterOp::Le => matches!(
                compare_terms(lv, rv),
                Some(std::cmp::Ordering::Less | std::cmp::Ordering::Equal)
            ),
            FilterOp::Gt => compare_terms(lv, rv) == Some(std::cmp::Ordering::Greater),
            FilterOp::Ge => matches!(
                compare_terms(lv, rv),
                Some(std::cmp::Ordering::Greater | std::cmp::Ordering::Equal)
            ),
            FilterOp::Contains => literal_lexical(lv).contains(&literal_lexical(rv)),
            FilterOp::StartsWith => literal_lexical(lv).starts_with(&literal_lexical(rv)),
            FilterOp::EndsWith => literal_lexical(lv).ends_with(&literal_lexical(rv)),
            FilterOp::MatchesRegex => {
                let s = literal_lexical(lv);
                if let Some(re) = &self.compiled_re {
                    re.is_match(&s)
                } else {
                    Regex::new(&literal_lexical(rv)).is_ok_and(|re| re.is_match(&s))
                }
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct CustomRule {
    pub name: String,
    pub interned_name: &'static str,
    pub enabled: bool,
    pub body: Vec<TriplePattern>,
    pub filters: Vec<FilterAtom>,
    pub head: Vec<TriplePattern>,
}

impl CustomRule {
    pub fn formula_display(&self) -> String {
        let mut lhs: Vec<String> = self.body.iter().map(|b| b.display()).collect();
        lhs.extend(self.filters.iter().map(|f| f.display()));
        let rhs: Vec<String> = self.head.iter().map(|h| h.display()).collect();
        format!("{} → {}", lhs.join(" ∧ "), rhs.join(" ∧ "))
    }

    /// Evaluates backward for `explain::Explainer`: finds a ground assignment of `self.body`
    /// in `graph` that produces `target_fact` via one of `self.head` patterns, satisfies all
    /// `self.filters`, and satisfies `valid_premise(&premise)` (e.g. `level(premise) < target_lvl`).
    pub fn find_explanation_premises(
        &self,
        graph: &DarkstarGraph,
        target_fact: &Fact,
        mut valid_premise: impl FnMut(&Fact) -> bool,
    ) -> Option<Vec<Fact>> {
        if !self.enabled {
            return None;
        }
        for head_pat in &self.head {
            let mut seed_env: HashMap<String, String> = HashMap::new();
            if !unify_term(&head_pat.s, &target_fact.s, &mut seed_env) {
                continue;
            }
            if !unify_term(&head_pat.p, &target_fact.p, &mut seed_env) {
                continue;
            }
            if !unify_term(&head_pat.o, &target_fact.o, &mut seed_env) {
                continue;
            }

            let mut matched_premises = Vec::with_capacity(self.body.len());
            if self.search_body_backward(
                graph,
                0,
                &mut seed_env,
                &mut matched_premises,
                &mut valid_premise,
            ) {
                return Some(matched_premises);
            }
        }
        None
    }

    fn search_body_backward(
        &self,
        graph: &DarkstarGraph,
        idx: usize,
        env: &mut HashMap<String, String>,
        acc: &mut Vec<Fact>,
        valid_premise: &mut impl FnMut(&Fact) -> bool,
    ) -> bool {
        if idx == self.body.len() {
            return self.filters.iter().all(|f| f.eval(env));
        }

        let pat = &self.body[idx];
        let candidates = match_pattern_in_graph(graph, pat, env);

        for [s_val, p_val, o_val] in candidates {
            let fact = Fact {
                s: normalize_term(&s_val),
                p: normalize_term(&p_val),
                o: normalize_term(&o_val),
            };
            if !valid_premise(&fact) {
                continue;
            }

            let mut added_vars: Vec<String> = Vec::new();
            let mut ok = true;
            for (rt, val) in [(&pat.s, &fact.s), (&pat.p, &fact.p), (&pat.o, &fact.o)] {
                if let RuleTerm::Var(v) = rt {
                    if let Some(existing) = env.get(v) {
                        if existing != val {
                            ok = false;
                            break;
                        }
                    } else {
                        env.insert(v.clone(), val.clone());
                        added_vars.push(v.clone());
                    }
                }
            }

            if ok {
                acc.push(fact);
                if self.search_body_backward(graph, idx + 1, env, acc, valid_premise) {
                    return true;
                }
                acc.pop();
            }
            for v in added_vars {
                env.remove(&v);
            }
        }
        false
    }
}

impl InferenceRule for CustomRule {
    fn apply(&self, main: &DarkstarGraph, delta: &DarkstarGraph) -> Result<HashSet<Fact>, Inconsistency> {
        if !self.enabled || self.body.is_empty() || self.head.is_empty() {
            return Ok(HashSet::new());
        }

        // Semi-naive fast check: when `delta` is distinct from `main`, if NONE of our body
        // patterns match any triple in `delta`, this rule cannot derive anything new in this step!
        let use_semi_naive = !std::ptr::eq(main, delta);
        if use_semi_naive {
            let empty_env = HashMap::new();
            let any_delta_hit = self
                .body
                .iter()
                .any(|pat| !match_pattern_in_graph(delta, pat, &empty_env).is_empty());
            if !any_delta_hit {
                return Ok(HashSet::new());
            }
        }

        let mut derived = HashSet::new();
        if use_semi_naive && self.body.len() > 1 {
            // Semi-naive evaluation: for each body position `delta_pos`, evaluate `body[delta_pos]`
            // against `delta` and all other body positions against `main`.
            for delta_pos in 0..self.body.len() {
                let mut order: Vec<usize> = Vec::with_capacity(self.body.len());
                order.push(delta_pos);
                for i in 0..self.body.len() {
                    if i != delta_pos {
                        order.push(i);
                    }
                }
                let mut env = HashMap::new();
                self.eval_ordered(main, delta, delta_pos, &order, 0, &mut env, &mut derived);
            }
        } else {
            let order: Vec<usize> = (0..self.body.len()).collect();
            let source = if use_semi_naive && self.body.len() == 1 {
                delta
            } else {
                main
            };
            let mut env = HashMap::new();
            self.eval_ordered(source, delta, usize::MAX, &order, 0, &mut env, &mut derived);
        }

        Ok(derived)
    }
}

impl CustomRule {
    #[allow(clippy::too_many_arguments)]
    fn eval_ordered(
        &self,
        main: &DarkstarGraph,
        delta: &DarkstarGraph,
        delta_pos: usize,
        order: &[usize],
        step: usize,
        env: &mut HashMap<String, String>,
        derived: &mut HashSet<Fact>,
    ) {
        if step == order.len() {
            if !self.filters.iter().all(|f| f.eval(env)) {
                return;
            }
            for h in &self.head {
                let (Some(s), Some(p), Some(o)) = (
                    resolve_term(&h.s, env),
                    resolve_term(&h.p, env),
                    resolve_term(&h.o, env),
                ) else {
                    continue;
                };
                // RDF subjects must not be literals; RDF predicates must be IRIs
                if s.starts_with("l:") || !p.starts_with("i:") {
                    continue;
                }
                derived.insert(Fact {
                    s: s.to_string(),
                    p: p.to_string(),
                    o: o.to_string(),
                });
            }
            return;
        }

        let body_idx = order[step];
        let pat = &self.body[body_idx];
        let g = if body_idx == delta_pos { delta } else { main };

        for [s_val, p_val, o_val] in match_pattern_in_graph(g, pat, env) {
            let mut bound_now: Vec<String> = Vec::new();
            let mut ok = true;
            for (rt, val) in [(&pat.s, &s_val), (&pat.p, &p_val), (&pat.o, &o_val)] {
                if let RuleTerm::Var(v) = rt {
                    if let Some(prev) = env.get(v) {
                        if prev != val {
                            ok = false;
                            break;
                        }
                    } else {
                        env.insert(v.clone(), val.clone());
                        bound_now.push(v.clone());
                    }
                }
            }
            if ok {
                self.eval_ordered(main, delta, delta_pos, order, step + 1, env, derived);
            }
            for v in bound_now {
                env.remove(&v);
            }
        }
    }
}

fn resolve_term<'a>(rt: &'a RuleTerm, env: &'a HashMap<String, String>) -> Option<&'a str> {
    match rt {
        RuleTerm::Var(v) => env.get(v).map(|s| s.as_str()),
        RuleTerm::Const(c) => Some(c.as_str()),
    }
}

fn unify_term(rt: &RuleTerm, concrete: &str, env: &mut HashMap<String, String>) -> bool {
    let norm = normalize_term(concrete);
    match rt {
        RuleTerm::Const(c) => *c == norm,
        RuleTerm::Var(v) => {
            if let Some(prev) = env.get(v) {
                *prev == norm
            } else {
                env.insert(v.clone(), norm);
                true
            }
        }
    }
}

fn match_pattern_in_graph(
    g: &DarkstarGraph,
    pat: &TriplePattern,
    env: &HashMap<String, String>,
) -> Vec<[String; 3]> {
    let s_bound = resolve_term(&pat.s, env).map(InferenceEngine::make_term);
    let p_bound = resolve_term(&pat.p, env).map(InferenceEngine::make_term);
    let o_bound = resolve_term(&pat.o, env).map(InferenceEngine::make_term);

    let mut out = Vec::new();
    match (&s_bound, &p_bound, &o_bound) {
        (Some(s), Some(p), Some(o)) => {
            if g.contains(s, p, o).unwrap_or(false) {
                out.push([extract_str(s), extract_str(p), extract_str(o)]);
            }
        }
        (Some(s), Some(p), None) => {
            for t in g.triples_matching(Some(s), Some(p), Any).flatten() {
                out.push([extract_str(&t.s()), extract_str(&t.p()), extract_str(&t.o())]);
            }
        }
        (None, Some(p), Some(o)) => {
            for t in g.triples_matching(Any, Some(p), Some(o)).flatten() {
                out.push([extract_str(&t.s()), extract_str(&t.p()), extract_str(&t.o())]);
            }
        }
        (Some(s), None, Some(o)) => {
            for t in g.triples_matching(Some(s), Any, Some(o)).flatten() {
                out.push([extract_str(&t.s()), extract_str(&t.p()), extract_str(&t.o())]);
            }
        }
        (None, Some(p), None) => {
            for t in g.triples_matching(Any, Some(p), Any).flatten() {
                out.push([extract_str(&t.s()), extract_str(&t.p()), extract_str(&t.o())]);
            }
        }
        (Some(s), None, None) => {
            for t in g.triples_matching(Some(s), Any, Any).flatten() {
                out.push([extract_str(&t.s()), extract_str(&t.p()), extract_str(&t.o())]);
            }
        }
        (None, None, Some(o)) => {
            for t in g.triples_matching(Any, Any, Some(o)).flatten() {
                out.push([extract_str(&t.s()), extract_str(&t.p()), extract_str(&t.o())]);
            }
        }
        (None, None, None) => {
            for t in g.triples().flatten() {
                out.push([extract_str(&t.s()), extract_str(&t.p()), extract_str(&t.o())]);
            }
        }
    }
    out
}

fn literal_lexical(term: &str) -> String {
    if let Some(raw) = term.strip_prefix("l:") {
        if let Some(idx) = raw.rfind("^^") {
            raw[..idx].to_string()
        } else if let Some(idx) = raw.rfind('@') {
            raw[..idx].to_string()
        } else {
            raw.to_string()
        }
    } else if let Some(iri) = term.strip_prefix("i:") {
        iri.to_string()
    } else {
        term.to_string()
    }
}

fn term_as_f64(term: &str) -> Option<f64> {
    let raw = term.strip_prefix("l:")?;
    let lex = if let Some(idx) = raw.rfind("^^") {
        let dt = &raw[idx + 2..];
        if !dt.starts_with(XSD) {
            return None;
        }
        &raw[..idx]
    } else if raw.contains('@') {
        return None;
    } else {
        raw
    };
    lex.trim().parse::<f64>().ok()
}

fn terms_equal(a: &str, b: &str) -> bool {
    if a == b {
        return true;
    }
    if let (Some(fa), Some(fb)) = (term_as_f64(a), term_as_f64(b)) {
        return (fa - fb).abs() < f64::EPSILON;
    }
    false
}

fn compare_terms(a: &str, b: &str) -> Option<std::cmp::Ordering> {
    if let (Some(fa), Some(fb)) = (term_as_f64(a), term_as_f64(b)) {
        return fa.partial_cmp(&fb);
    }
    if a.starts_with("l:") && b.starts_with("l:") {
        return Some(literal_lexical(a).cmp(&literal_lexical(b)));
    }
    if a.starts_with("i:") && b.starts_with("i:") {
        return Some(Ord::cmp(a, b));
    }
    None
}

// ---------------------------------------------------------------------------
// SWRL & Datalog Rule Document Parser
// ---------------------------------------------------------------------------

pub const DEFAULT_CUSTOM_RULES: &str = "\
# SWRL / Datalog 커스텀 추론 규칙 편집기 (Custom Reasoning Rules)
# 문법 예시:
#   [규칙이름] 클래스(?x) ^ 속성(?x, ?y) ^ ?x != ?y -> 결과속성(?x, ?y)
#   @prefix 선언 가능 (rdf:, rdfs:, owl:, xsd:, sh:, swrlb: 기본 내장)

@prefix ex: <http://example.org/> .

# 예시 1: 부모의 형제는 삼촌/백부 (SWRL 스타일)
[uncle-rule]
  ex:hasParent(?x, ?p) ^ ex:hasBrother(?p, ?u) -> ex:hasUncle(?x, ?u) .

# 예시 2: 19세 이상인 Person은 Adult 클래스로 자동 분류
[adult-classification]
  ex:Person(?x) ^ ex:age(?x, ?age) ^ ?age >= 19 -> ex:Adult(?x) .
";

/// Parses a multi-rule SWRL / Datalog document into validated `CustomRule`s.
pub fn parse_rules_document(
    text: &str,
    fallback_namespace: Option<&str>,
) -> Result<Vec<CustomRule>, String> {
    let mut prefixes: HashMap<String, String> = STANDARD_PREFIXES
        .iter()
        .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
        .collect();
    prefixes.insert("swrlb".to_string(), SWRLB.to_string());
    let base_ns = fallback_namespace.unwrap_or(DEFAULT_EX_NS).to_string();
    prefixes.insert(String::new(), base_ns.clone());

    // Strip `#` comments outside quotes & `<...>` IRIs while preserving lines
    let cleaned = strip_comments(text);

    // Extract `@prefix pfx: <iri> .` and `PREFIX pfx: <iri>` lines/directives first
    let mut remaining_statements = String::new();
    for line in cleaned.lines() {
        let t = line.trim();
        if t.is_empty() {
            continue;
        }
        let lower = t.to_ascii_lowercase();
        if lower.starts_with("@prefix ") || lower.starts_with("prefix ") {
            parse_prefix_line(t, &mut prefixes)?;
        } else {
            remaining_statements.push_str(t);
            remaining_statements.push('\n');
        }
    }

    let raw_rules = split_rule_statements(&remaining_statements);
    let mut out = Vec::new();

    for (idx, stmt) in raw_rules.into_iter().enumerate() {
        let s = stmt.trim();
        if s.is_empty() {
            continue;
        }
        let rule = parse_single_rule(s, idx + 1, &prefixes, &base_ns)?;
        out.push(rule);
    }

    Ok(out)
}

fn strip_comments(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut in_quote = false;
    let mut in_iri = false;
    let mut escape = false;
    let mut chars = input.chars().peekable();

    while let Some(c) = chars.next() {
        if escape {
            out.push(c);
            escape = false;
            continue;
        }
        if in_quote {
            if c == '\\' {
                escape = true;
            } else if c == '"' {
                in_quote = false;
            }
            out.push(c);
            continue;
        }
        if in_iri {
            if c == '>' {
                in_iri = false;
            }
            out.push(c);
            continue;
        }
        match c {
            '"' => {
                in_quote = true;
                out.push(c);
            }
            '<' => {
                // Only treat `<...>` as IRI if followed by non-whitespace and no `=`
                if chars
                    .peek()
                    .is_some_and(|n| !n.is_whitespace() && *n != '=')
                {
                    in_iri = true;
                }
                out.push(c);
            }
            '#' => {
                for nc in chars.by_ref() {
                    if nc == '\n' {
                        out.push('\n');
                        break;
                    }
                }
            }
            _ => out.push(c),
        }
    }
    out
}

fn parse_prefix_line(line: &str, prefixes: &mut HashMap<String, String>) -> Result<(), String> {
    let rest = line
        .trim()
        .trim_end_matches('.')
        .trim();
    let after_kw = if rest.len() >= 7 && rest[..7].eq_ignore_ascii_case("@prefix") {
        rest[7..].trim()
    } else if rest.len() >= 6 && rest[..6].eq_ignore_ascii_case("prefix") {
        rest[6..].trim()
    } else {
        return Err(format!("잘못된 prefix 선언: {}", line));
    };

    let Some(colon_pos) = after_kw.find(':') else {
        return Err(format!("prefix 선언에 ':'가 없습니다: {}", line));
    };
    let pfx = after_kw[..colon_pos].trim().to_string();
    let iri_part = after_kw[colon_pos + 1..].trim();
    let Some(stripped) = iri_part.strip_prefix('<').and_then(|s| s.strip_suffix('>')) else {
        return Err(format!("prefix IRI는 <...> 형식이어야 합니다: {}", line));
    };
    prefixes.insert(pfx, stripped.to_string());
    Ok(())
}

/// Splits multi-rule text into individual rule statements.
/// Rules end at a top-level `.` (outside quotes, `<...>`, `(...)`, `[...]`, and numeric decimals `3.14`),
/// OR at a newline when the statement already contains `->` / `=>` / `→` and the next line starts a new rule.
fn split_rule_statements(text: &str) -> Vec<String> {
    let mut rules = Vec::new();
    let mut curr = String::new();
    let mut in_quote = false;
    let mut in_iri = false;
    let mut paren_depth = 0i32;
    let mut bracket_depth = 0i32;
    let mut escape = false;

    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if escape {
            curr.push(c);
            escape = false;
            i += 1;
            continue;
        }
        if in_quote {
            if c == '\\' {
                escape = true;
            } else if c == '"' {
                in_quote = false;
            }
            curr.push(c);
            i += 1;
            continue;
        }
        if in_iri {
            if c == '>' {
                in_iri = false;
            }
            curr.push(c);
            i += 1;
            continue;
        }

        match c {
            '"' => {
                in_quote = true;
                curr.push(c);
            }
            '<' if chars
                .get(i + 1)
                .is_some_and(|n| !n.is_whitespace() && *n != '=') =>
            {
                in_iri = true;
                curr.push(c);
            }
            '(' => {
                paren_depth += 1;
                curr.push(c);
            }
            ')' => {
                paren_depth = (paren_depth - 1).max(0);
                curr.push(c);
            }
            '[' => {
                // If `curr` already has an implication (`->`, `=>`, `→`) and we hit `[` at top level,
                // a new `[rule-name]` is starting without a trailing dot!
                if paren_depth == 0
                    && bracket_depth == 0
                    && has_top_level_arrow(&curr)
                {
                    let finished = std::mem::take(&mut curr);
                    if !finished.trim().is_empty() {
                        rules.push(finished);
                    }
                }
                bracket_depth += 1;
                curr.push(c);
            }
            ']' => {
                bracket_depth = (bracket_depth - 1).max(0);
                curr.push(c);
            }
            '.' if paren_depth == 0 && bracket_depth == 0 => {
                let prev_digit = i > 0 && chars[i - 1].is_ascii_digit();
                let next_digit = chars.get(i + 1).is_some_and(|n| n.is_ascii_digit());
                if prev_digit && next_digit {
                    // Decimal number like `19.5`
                    curr.push(c);
                } else {
                    let finished = std::mem::take(&mut curr);
                    if !finished.trim().is_empty() {
                        rules.push(finished);
                    }
                }
            }
            '\n' if paren_depth == 0 && bracket_depth == 0 => {
                // Peek ahead to next non-whitespace char: if `curr` already has an arrow AND
                // does not end with a continuation token (`->`, `=>`, `→`, `^`, `,`, `&`),
                // treat newline as statement boundary unless next line starts with `^`, `,`, `->`, `=>`
                let trimmed_curr = curr.trim_end();
                let ends_with_cont = trimmed_curr.ends_with("->")
                    || trimmed_curr.ends_with("=>")
                    || trimmed_curr.ends_with('→')
                    || trimmed_curr.ends_with('^')
                    || trimmed_curr.ends_with(',')
                    || trimmed_curr.ends_with('&');
                let rest_after = text_from_chars(&chars[i + 1..]);
                let next_trimmed = rest_after.trim_start();
                let next_is_cont = next_trimmed.starts_with('^')
                    || next_trimmed.starts_with(',')
                    || next_trimmed.starts_with('&')
                    || next_trimmed.starts_with("->")
                    || next_trimmed.starts_with("=>")
                    || next_trimmed.starts_with('→');

                if has_top_level_arrow(trimmed_curr) && !ends_with_cont && !next_is_cont {
                    let finished = std::mem::take(&mut curr);
                    if !finished.trim().is_empty() {
                        rules.push(finished);
                    }
                } else {
                    curr.push(' ');
                }
            }
            _ => curr.push(c),
        }
        i += 1;
    }

    if !curr.trim().is_empty() {
        rules.push(curr);
    }
    rules
}

fn text_from_chars(chars: &[char]) -> String {
    chars.iter().collect()
}

fn find_top_level_arrow(s: &str) -> Option<(usize, usize)> {
    let bytes = s.as_bytes();
    let mut in_quote = false;
    let mut in_iri = false;
    let mut paren = 0i32;
    let mut escape = false;

    let mut i = 0;
    while i < s.len() {
        let ch = s[i..].chars().next().unwrap();
        let ch_len = ch.len_utf8();
        if escape {
            escape = false;
            i += ch_len;
            continue;
        }
        if in_quote {
            if ch == '\\' {
                escape = true;
            } else if ch == '"' {
                in_quote = false;
            }
            i += ch_len;
            continue;
        }
        if in_iri {
            if ch == '>' {
                in_iri = false;
            }
            i += ch_len;
            continue;
        }
        match ch {
            '"' => in_quote = true,
            '<' if bytes.get(i + 1).is_some_and(|b| !b.is_ascii_whitespace() && *b != b'=') => {
                in_iri = true;
            }
            '(' => paren += 1,
            ')' => paren = (paren - 1).max(0),
            '-' if paren == 0 && bytes.get(i + 1) == Some(&b'>') => return Some((i, i + 2)),
            '=' if paren == 0 && bytes.get(i + 1) == Some(&b'>') => return Some((i, i + 2)),
            '→' if paren == 0 => return Some((i, i + ch_len)),
            _ => {}
        }
        i += ch_len;
    }
    None
}

fn has_top_level_arrow(s: &str) -> bool {
    find_top_level_arrow(s).is_some()
}

fn parse_single_rule(
    stmt: &str,
    index: usize,
    prefixes: &HashMap<String, String>,
    base_ns: &str,
) -> Result<CustomRule, String> {
    let mut rest = stmt.trim();

    // Optional `[rule-name]` or `rule name:` prefix
    let name = if rest.starts_with('[') {
        let Some(end_b) = rest.find(']') else {
            return Err(format!("규칙 #{}의 '[' 이름 괄호가 닫히지 않았습니다: {}", index, rest));
        };
        let raw_name = rest[1..end_b].trim();
        rest = rest[end_b + 1..].trim_start().trim_start_matches(':').trim_start();
        if raw_name.is_empty() {
            format!("custom-{}", index)
        } else {
            raw_name.to_string()
        }
    } else {
        format!("custom-{}", index)
    };

    let Some((arrow_start, arrow_end)) = find_top_level_arrow(rest) else {
        return Err(format!(
            "규칙 '{}'에 화살표('->' 또는 '=>')가 없습니다: {}",
            name, rest
        ));
    };

    let body_str = rest[..arrow_start].trim();
    let head_str = rest[arrow_end..].trim();

    if body_str.is_empty() {
        return Err(format!("규칙 '{}'의 조건부(Body)가 비어 있습니다.", name));
    }
    if head_str.is_empty() {
        return Err(format!("규칙 '{}'의 결론부(Head)가 비어 있습니다.", name));
    }

    let body_tokens = split_conjuncts(body_str);
    let head_tokens = split_conjuncts(head_str);

    let mut body = Vec::new();
    let mut filters = Vec::new();
    for tok in body_tokens {
        match parse_atom(&tok, prefixes, base_ns, true)? {
            ParsedAtom::Triple(tp) => body.push(tp),
            ParsedAtom::Filter(fa) => filters.push(fa),
        }
    }

    if body.is_empty() {
        return Err(format!(
            "규칙 '{}'의 조건부(Body)에는 최소 1개의 클래스/속성 패턴이 필요합니다 (필터만 단독 사용 불가).",
            name
        ));
    }

    let mut head = Vec::new();
    for tok in head_tokens {
        match parse_atom(&tok, prefixes, base_ns, false)? {
            ParsedAtom::Triple(tp) => head.push(tp),
            ParsedAtom::Filter(_) => {
                return Err(format!(
                    "규칙 '{}'의 결론부(Head)에는 비교 필터를 사용할 수 없습니다: {}",
                    name, tok
                ));
            }
        }
    }

    // Datalog range-restriction safety check: every head & filter variable must be bound in body
    let mut bound_vars = HashSet::new();
    for b in &body {
        b.collect_vars(&mut bound_vars);
    }

    let mut filter_vars = HashSet::new();
    for f in &filters {
        f.collect_vars(&mut filter_vars);
    }
    for fv in filter_vars {
        if !bound_vars.contains(&fv) {
            return Err(format!(
                "규칙 '{}'의 필터 변수 ?{} 가 Body 트리플 패턴에 등장하지 않습니다 (Unbound filter variable ?{}).",
                name, fv, fv
            ));
        }
    }

    let mut head_vars = HashSet::new();
    for h in &head {
        h.collect_vars(&mut head_vars);
    }
    for hv in head_vars {
        if !bound_vars.contains(&hv) {
            return Err(format!(
                "규칙 '{}'의 결론부(Head) 변수 ?{} 가 Body에서 바인딩되지 않았습니다 (Unbound head variable ?{}).",
                name, hv, hv
            ));
        }
    }

    let interned_name = InferenceEngine::intern(&name);
    Ok(CustomRule {
        name,
        interned_name,
        enabled: true,
        body,
        filters,
        head,
    })
}

/// Splits `A(?x) ^ B(?x, ?y), ?x != ?y` at top-level `^`, `,`, or `&&` / `&` (outside `(...)`, `"..."`, `<...>`).
fn split_conjuncts(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut curr = String::new();
    let mut in_quote = false;
    let mut in_iri = false;
    let mut paren = 0i32;
    let mut escape = false;

    let chars: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if escape {
            curr.push(c);
            escape = false;
            i += 1;
            continue;
        }
        if in_quote {
            if c == '\\' {
                escape = true;
            } else if c == '"' {
                in_quote = false;
            }
            curr.push(c);
            i += 1;
            continue;
        }
        if in_iri {
            if c == '>' {
                in_iri = false;
            }
            curr.push(c);
            i += 1;
            continue;
        }
        match c {
            '"' => {
                in_quote = true;
                curr.push(c);
            }
            '<' if chars
                .get(i + 1)
                .is_some_and(|n| !n.is_whitespace() && *n != '=') =>
            {
                in_iri = true;
                curr.push(c);
            }
            '(' => {
                paren += 1;
                curr.push(c);
            }
            ')' => {
                paren = (paren - 1).max(0);
                curr.push(c);
            }
            '^' | ',' if paren == 0 => {
                let tok = std::mem::take(&mut curr);
                if !tok.trim().is_empty() {
                    out.push(tok.trim().to_string());
                }
            }
            '&' if paren == 0 => {
                if chars.get(i + 1) == Some(&'&') {
                    i += 1;
                }
                let tok = std::mem::take(&mut curr);
                if !tok.trim().is_empty() {
                    out.push(tok.trim().to_string());
                }
            }
            _ => curr.push(c),
        }
        i += 1;
    }

    if !curr.trim().is_empty() {
        out.push(curr.trim().to_string());
    }
    out
}

enum ParsedAtom {
    Triple(TriplePattern),
    Filter(FilterAtom),
}

fn parse_atom(
    raw: &str,
    prefixes: &HashMap<String, String>,
    base_ns: &str,
    allow_filter: bool,
) -> Result<ParsedAtom, String> {
    let s = raw.trim();

    // 1. Check inline binary comparison filter: `?a >= 18`, `?x != ?y`
    if let Some((op, lhs, rhs)) = split_inline_comparison(s) {
        if !allow_filter {
            return Err(format!("결론부(Head)에는 비교 연산을 쓸 수 없습니다: {}", s));
        }
        let left = parse_term(lhs.trim(), prefixes, base_ns)?;
        let right = parse_term(rhs.trim(), prefixes, base_ns)?;
        return Ok(ParsedAtom::Filter(FilterAtom::new(op, left, right)?));
    }

    // 2. Datalog parenthesized triple pattern: `(?s ex:p ?o)`
    if s.starts_with('(') && s.ends_with(')') {
        let inner = s[1..s.len() - 1].trim();
        let parts = tokenize_whitespace_terms(inner);
        if parts.len() != 3 {
            return Err(format!(
                "괄호 트리플 패턴은 (주어 서술어 목적어) 3개 항이어야 합니다: {}",
                s
            ));
        }
        let subj = parse_term(&parts[0], prefixes, base_ns)?;
        let pred = parse_predicate_term(&parts[1], prefixes, base_ns)?;
        let obj = parse_term(&parts[2], prefixes, base_ns)?;
        return Ok(ParsedAtom::Triple(TriplePattern {
            s: subj,
            p: pred,
            o: obj,
        }));
    }

    // 3. Functional SWRL atom: `Pred(?x, ?y)`, `Class(?x)`, `sameAs(?x, ?y)`, `swrlb:greaterThan(?a, 18)`
    if let Some(open_p) = find_top_level_open_paren(s) {
        if !s.ends_with(')') {
            return Err(format!("원자 표현식의 닫는 ')'가 누락되었습니다: {}", s));
        }
        let functor = s[..open_p].trim();
        let args_str = s[open_p + 1..s.len() - 1].trim();
        let args = split_conjuncts(args_str);

        // Built-in SWRL keywords & swrlb:* functions
        if functor == "sameAs" || functor == "owl:sameAs" {
            if args.len() != 2 {
                return Err(format!("sameAs는 2개의 인자가 필요합니다: {}", s));
            }
            return Ok(ParsedAtom::Triple(TriplePattern {
                s: parse_term(&args[0], prefixes, base_ns)?,
                p: RuleTerm::Const(format!("i:{}", OWL_SAME_AS)),
                o: parse_term(&args[1], prefixes, base_ns)?,
            }));
        }
        if functor == "differentFrom" || functor == "owl:differentFrom" {
            if args.len() != 2 {
                return Err(format!("differentFrom은 2개의 인자가 필요합니다: {}", s));
            }
            let a1 = parse_term(&args[0], prefixes, base_ns)?;
            let a2 = parse_term(&args[1], prefixes, base_ns)?;
            if allow_filter {
                return Ok(ParsedAtom::Filter(FilterAtom::new(FilterOp::Ne, a1, a2)?));
            } else {
                return Ok(ParsedAtom::Triple(TriplePattern {
                    s: a1,
                    p: RuleTerm::Const(format!("i:{}", OWL_DIFFERENT_FROM)),
                    o: a2,
                }));
            }
        }

        if let Some(swrlb_fn) = functor.strip_prefix("swrlb:") {
            if args.len() != 2 {
                return Err(format!(
                    "swrlb:{} 함수는 2개의 인자가 필요합니다: {}",
                    swrlb_fn, s
                ));
            }
            let op = match swrlb_fn {
                "equal" => FilterOp::Eq,
                "notEqual" => FilterOp::Ne,
                "lessThan" => FilterOp::Lt,
                "lessThanOrEqual" => FilterOp::Le,
                "greaterThan" => FilterOp::Gt,
                "greaterThanOrEqual" => FilterOp::Ge,
                "contains" => FilterOp::Contains,
                "startsWith" => FilterOp::StartsWith,
                "endsWith" => FilterOp::EndsWith,
                "matches" => FilterOp::MatchesRegex,
                other => {
                    return Err(format!(
                        "지원하지 않는 swrlb 내장 함수입니다 ('swrlb:{}'). 지원 목록: equal, notEqual, lessThan, lessThanOrEqual, greaterThan, greaterThanOrEqual, contains, startsWith, endsWith, matches",
                        other
                    ));
                }
            };
            let left = parse_term(&args[0], prefixes, base_ns)?;
            let right = parse_term(&args[1], prefixes, base_ns)?;
            return Ok(ParsedAtom::Filter(FilterAtom::new(op, left, right)?));
        }

        let functor_iri = resolve_iri_token(functor, prefixes, base_ns)?;
        match args.len() {
            1 => {
                // Unary Class atom `Class(?x)` -> `(?x rdf:type Class)`
                let subj = parse_term(&args[0], prefixes, base_ns)?;
                return Ok(ParsedAtom::Triple(TriplePattern {
                    s: subj,
                    p: RuleTerm::Const(format!("i:{}", RDF_TYPE)),
                    o: RuleTerm::Const(format!("i:{}", functor_iri)),
                }));
            }
            2 => {
                // Binary Property atom `prop(?x, ?y)` -> `(?x prop ?y)`
                let subj = parse_term(&args[0], prefixes, base_ns)?;
                let obj = parse_term(&args[1], prefixes, base_ns)?;
                return Ok(ParsedAtom::Triple(TriplePattern {
                    s: subj,
                    p: RuleTerm::Const(format!("i:{}", functor_iri)),
                    o: obj,
                }));
            }
            _ => {
                return Err(format!(
                    "'{}' 원자 표현식은 1개(클래스) 또는 2개(속성)의 인자만 가질 수 있습니다: {}",
                    functor, s
                ));
            }
        }
    }

    // 4. Bare 3-token triple pattern: `?x ex:hasParent ?y` or `?x a ex:Person`
    let parts = tokenize_whitespace_terms(s);
    if parts.len() == 3 {
        let subj = parse_term(&parts[0], prefixes, base_ns)?;
        let pred = parse_predicate_term(&parts[1], prefixes, base_ns)?;
        let obj = parse_term(&parts[2], prefixes, base_ns)?;
        return Ok(ParsedAtom::Triple(TriplePattern {
            s: subj,
            p: pred,
            o: obj,
        }));
    }

    Err(format!(
        "인식할 수 없는 규칙 조건입니다: '{}'. 예: ex:Person(?x), ex:knows(?x, ?y), (?x ex:knows ?y), ?age >= 19",
        s
    ))
}

fn find_top_level_open_paren(s: &str) -> Option<usize> {
    let mut in_quote = false;
    let mut in_iri = false;
    for (idx, c) in s.char_indices() {
        if in_quote {
            if c == '"' {
                in_quote = false;
            }
            continue;
        }
        if in_iri {
            if c == '>' {
                in_iri = false;
            }
            continue;
        }
        match c {
            '"' => in_quote = true,
            '<' => in_iri = true,
            '(' => return Some(idx),
            _ => {}
        }
    }
    None
}

fn split_inline_comparison(s: &str) -> Option<(FilterOp, &str, &str)> {
    let bytes = s.as_bytes();
    let mut in_quote = false;
    let mut in_iri = false;
    let mut paren = 0i32;
    let mut escape = false;

    let mut i = 0;
    while i < s.len() {
        let ch = s[i..].chars().next().unwrap();
        let ch_len = ch.len_utf8();
        if escape {
            escape = false;
            i += ch_len;
            continue;
        }
        if in_quote {
            if ch == '\\' {
                escape = true;
            } else if ch == '"' {
                in_quote = false;
            }
            i += ch_len;
            continue;
        }
        if in_iri {
            if ch == '>' {
                in_iri = false;
            }
            i += ch_len;
            continue;
        }
        match ch {
            '"' => in_quote = true,
            '<' if bytes.get(i + 1).is_some_and(|b| !b.is_ascii_whitespace() && *b != b'=') => {
                in_iri = true;
            }
            '(' => paren += 1,
            ')' => paren = (paren - 1).max(0),
            '!' if paren == 0 && bytes.get(i + 1) == Some(&b'=') => {
                return Some((FilterOp::Ne, &s[..i], &s[i + 2..]));
            }
            '=' if paren == 0 && bytes.get(i + 1) == Some(&b'=') => {
                return Some((FilterOp::Eq, &s[..i], &s[i + 2..]));
            }
            '>' if paren == 0 => {
                if bytes.get(i + 1) == Some(&b'=') {
                    return Some((FilterOp::Ge, &s[..i], &s[i + 2..]));
                } else {
                    return Some((FilterOp::Gt, &s[..i], &s[i + 1..]));
                }
            }
            '<' if paren == 0 => {
                if bytes.get(i + 1) == Some(&b'=') {
                    return Some((FilterOp::Le, &s[..i], &s[i + 2..]));
                } else {
                    return Some((FilterOp::Lt, &s[..i], &s[i + 1..]));
                }
            }
            _ => {}
        }
        i += ch_len;
    }
    None
}

fn tokenize_whitespace_terms(s: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut curr = String::new();
    let mut in_quote = false;
    let mut in_iri = false;
    let mut escape = false;

    for c in s.chars() {
        if escape {
            curr.push(c);
            escape = false;
            continue;
        }
        if in_quote {
            if c == '\\' {
                escape = true;
            } else if c == '"' {
                in_quote = false;
            }
            curr.push(c);
            continue;
        }
        if in_iri {
            if c == '>' {
                in_iri = false;
            }
            curr.push(c);
            continue;
        }
        match c {
            '"' => {
                in_quote = true;
                curr.push(c);
            }
            '<' => {
                in_iri = true;
                curr.push(c);
            }
            w if w.is_whitespace() => {
                if !curr.is_empty() {
                    tokens.push(std::mem::take(&mut curr));
                }
            }
            _ => curr.push(c),
        }
    }
    if !curr.is_empty() {
        tokens.push(curr);
    }
    tokens
}

fn parse_predicate_term(
    tok: &str,
    prefixes: &HashMap<String, String>,
    base_ns: &str,
) -> Result<RuleTerm, String> {
    if tok == "a" {
        return Ok(RuleTerm::Const(format!("i:{}", RDF_TYPE)));
    }
    parse_term(tok, prefixes, base_ns)
}

fn parse_term(
    tok: &str,
    prefixes: &HashMap<String, String>,
    base_ns: &str,
) -> Result<RuleTerm, String> {
    let t = tok.trim();
    if t.is_empty() {
        return Err("빈 항(empty term)이 있습니다.".to_string());
    }

    // Variable: `?x` or `$x`
    if let Some(v) = t.strip_prefix('?').or_else(|| t.strip_prefix('$')) {
        if v.is_empty() || !v.chars().all(|c| c.is_alphanumeric() || c == '_') {
            return Err(format!("잘못된 변수 이름입니다: '{}'", t));
        }
        return Ok(RuleTerm::Var(v.to_string()));
    }

    // Boolean literals
    if t == "true" || t == "false" {
        return Ok(RuleTerm::Const(format!("l:{}^^{}boolean", t, XSD)));
    }

    // Numeric literals (integer / decimal)
    if t.parse::<i128>().is_ok() {
        return Ok(RuleTerm::Const(format!("l:{}^^{}integer", t, XSD)));
    }
    if t.parse::<f64>().is_ok() && t.chars().any(|c| c.is_ascii_digit()) {
        return Ok(RuleTerm::Const(format!("l:{}^^{}decimal", t, XSD)));
    }

    // Quoted string literal: `"hello"`, `"안녕"@ko`, `"42"^^xsd:integer`
    if let Some(after_open) = t.strip_prefix('"') {
        let mut lex = String::new();
        let mut chars = after_open.chars();
        let mut closed = false;
        let mut esc = false;
        while let Some(c) = chars.next() {
            if esc {
                match c {
                    'n' => lex.push('\n'),
                    't' => lex.push('\t'),
                    'r' => lex.push('\r'),
                    other => lex.push(other),
                }
                esc = false;
                continue;
            }
            if c == '\\' {
                esc = true;
                continue;
            }
            if c == '"' {
                closed = true;
                break;
            }
            lex.push(c);
        }
        if !closed {
            return Err(format!("문자열 리터럴의 닫는 따옴표가 없습니다: {}", t));
        }
        let suffix: String = chars.collect();
        let suffix = suffix.trim();
        if suffix.is_empty() {
            if lex.contains('@') || lex.contains("^^") {
                return Ok(RuleTerm::Const(format!("l:{}^^{}string", lex, XSD)));
            }
            return Ok(RuleTerm::Const(format!("l:{}", lex)));
        }
        if let Some(lang) = suffix.strip_prefix('@') {
            return Ok(RuleTerm::Const(format!("l:{}@{}", lex, lang)));
        }
        if let Some(dt_tok) = suffix.strip_prefix("^^") {
            let dt_iri = resolve_iri_token(dt_tok.trim(), prefixes, base_ns)?;
            if dt_iri == format!("{}string", XSD) && !lex.contains('@') && !lex.contains("^^") {
                return Ok(RuleTerm::Const(format!("l:{}", lex)));
            }
            return Ok(RuleTerm::Const(format!("l:{}^^{}", lex, dt_iri)));
        }
        return Err(format!("잘못된 리터럴 접미어입니다: {}", t));
    }

    // IRI or Prefixed Name
    let iri = resolve_iri_token(t, prefixes, base_ns)?;
    Ok(RuleTerm::Const(format!("i:{}", iri)))
}

fn resolve_iri_token(
    tok: &str,
    prefixes: &HashMap<String, String>,
    base_ns: &str,
) -> Result<String, String> {
    if let Some(inner) = tok.strip_prefix('<').and_then(|s| s.strip_suffix('>')) {
        return Ok(inner.to_string());
    }
    if tok.starts_with("http://") || tok.starts_with("https://") || tok.starts_with("urn:") {
        return Ok(tok.to_string());
    }
    if let Some((pfx, local)) = tok.split_once(':') {
        if let Some(ns) = prefixes.get(pfx) {
            return Ok(format!("{}{}", ns, local));
        }
        return Err(format!(
            "선언되지 않은 접두어(prefix) '{}': '{}' ('@prefix {}: <http://...> .'를 상단에 추가해 주세요)",
            pfx, tok, pfx
        ));
    }
    Ok(format!("{}{}", base_ns, tok))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::io::OntologyFormat;
    use crate::core::manager::DarkstarManager;
    use crate::core::settings::ReasonerRules;
    use crate::rules::explain::{self, Origin};

    #[test]
    fn mutual_owl2rl_and_custom_rule_fixpoint_with_full_explanation() {
        let ttl = r#"
            @prefix ex: <http://example.org/> .
            @prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .

            # OWL 2 RL schema: Student ⊑ Person, hasUncle ⊑ hasRelative
            ex:Student rdfs:subClassOf ex:Person .
            ex:hasUncle rdfs:subPropertyOf ex:hasRelative .

            ex:Minjun a ex:Student ;
                ex:age 21 ;
                ex:hasParent ex:Father .
            ex:Father ex:hasBrother ex:Samchon .

            ex:Jimin a ex:Student ;
                ex:age 15 .
        "#;

        let rules_doc = r#"
            @prefix ex: <http://example.org/> .

            [uncle-rule]
              ex:hasParent(?x, ?p) ^ ex:hasBrother(?p, ?u) -> ex:hasUncle(?x, ?u) .

            [adult-rule]
              ex:Person(?x) ^ ex:age(?x, ?a) ^ ?a >= 19 -> ex:Adult(?x) .
        "#;

        let parsed_rules = parse_rules_document(rules_doc, None).expect("valid custom rules");
        assert_eq!(parsed_rules.len(), 2);

        let mut mgr = DarkstarManager::new();
        mgr.set_custom_rules(parsed_rules);
        mgr.replace_from_string(ttl, OntologyFormat::Turtle, &ReasonerRules::default())
            .unwrap();

        // 1. OWL 2 RL derives `Minjun a Person` (iter 1) -> custom `[adult-rule]` derives `Minjun a Adult` (iter 2),
        //    while Jimin (age 15) is NOT Adult!
        assert!(crate::graph_util::has(
            &mgr.memory.inferred_graph,
            "i:http://example.org/Minjun",
            RDF_TYPE,
            "i:http://example.org/Adult"
        ));
        assert!(!crate::graph_util::has(
            &mgr.memory.main_graph,
            "i:http://example.org/Jimin",
            RDF_TYPE,
            "i:http://example.org/Adult"
        ));

        // 2. Custom `[uncle-rule]` derives `Minjun hasUncle Samchon` (iter 1)
        //    -> OWL 2 RL `prp-spo1` derives `Minjun hasRelative Samchon` (iter 2)!
        assert!(crate::graph_util::has(
            &mgr.memory.inferred_graph,
            "i:http://example.org/Minjun",
            "i:http://example.org/hasRelative",
            "i:http://example.org/Samchon"
        ));

        // 3. Hybrid Explanation: `Minjun a Adult` rests on 3 asserted axioms (`Minjun a Student`, `Student subClassOf Person`, `Minjun age 21`)
        //    with depth 2 (`adult-rule` -> `cax-sco`)!
        let ex_adult = explain::explain(
            &mgr.memory,
            "i:http://example.org/Minjun",
            RDF_TYPE,
            "i:http://example.org/Adult",
        );
        assert!(matches!(
            ex_adult.nodes[ex_adult.root].origin,
            Origin::Inferred { rule: "adult-rule", .. }
        ));
        assert_eq!(ex_adult.depth(), 2);
        assert_eq!(ex_adult.justification().len(), 3);

        // 4. Hybrid Explanation in reverse direction: `Minjun hasRelative Samchon` -> `prp-spo1` -> `uncle-rule`!
        let ex_rel = explain::explain(
            &mgr.memory,
            "i:http://example.org/Minjun",
            "i:http://example.org/hasRelative",
            "i:http://example.org/Samchon",
        );
        assert!(matches!(
            ex_rel.nodes[ex_rel.root].origin,
            Origin::Inferred { rule: "prp-spo1", .. }
        ));
        assert_eq!(ex_rel.depth(), 2);
        assert_eq!(ex_rel.justification().len(), 3);
    }

    #[test]
    fn rejects_unsafe_unbound_head_variables_and_supports_datalog_and_swrlb() {
        let bad = parse_rules_document(
            "@prefix ex: <http://example.org/> . ex:Person(?x) -> ex:knows(?x, ?unbound) .",
            None,
        );
        assert!(bad.is_err());

        let datalog = r#"
            @prefix ex: <http://example.org/> .
            [colleagues]
              (?x ex:worksFor ?org), (?y ex:worksFor ?org), ?x != ?y,
              rdfs:label(?x, ?lbl), swrlb:contains(?lbl, "팀장")
              => (?x ex:leadsColleague ?y)
        "#;
        let rules = parse_rules_document(datalog, None).expect("valid datalog + swrlb");
        assert_eq!(rules.len(), 1);

        let mut mgr = DarkstarManager::new();
        mgr.set_custom_rules(rules);
        mgr.replace_from_string(
            r#"
            @prefix ex: <http://example.org/> .
            @prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .
            ex:A ex:worksFor ex:Lab ; rdfs:label "김팀장"@ko .
            ex:B ex:worksFor ex:Lab ; rdfs:label "이연구원"@ko .
            "#,
            OntologyFormat::Turtle,
            &ReasonerRules::default(),
        )
        .unwrap();

        assert!(crate::graph_util::has(
            &mgr.memory.inferred_graph,
            "i:http://example.org/A",
            "i:http://example.org/leadsColleague",
            "i:http://example.org/B"
        ));
        assert!(!crate::graph_util::has(
            &mgr.memory.main_graph,
            "i:http://example.org/A",
            "i:http://example.org/leadsColleague",
            "i:http://example.org/A"
        ));
    }
}
