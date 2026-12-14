//! Graph Shortest-Path Finder (BFS over full ontology) and Vector / Network Exporters
//! (SVG 1.1, GraphML, Cytoscape JSON).

use std::collections::{HashMap, HashSet, VecDeque};

use sophia::api::prelude::*;

use crate::memory::EngineMemory;
use crate::query::dlquery::DlIndex;
use crate::rules::extract_str;
use crate::ui::{GraphEdge, GraphNode, NodeType};
use crate::vocab::{RDF_FIRST, RDF_NIL, RDF_REST, RDF_TYPE};

#[derive(Debug, Clone)]
pub struct PathHop {
    pub from: String,
    pub to: String,
    pub predicate: String,
    /// True if traversed against triple direction (`to --predicate--> from`).
    pub reversed: bool,
    pub is_inferred: bool,
}

#[derive(Debug, Clone)]
pub struct ShortestPathResult {
    pub nodes: Vec<String>,
    pub hops: Vec<PathHop>,
    pub node_set: HashSet<String>,
    /// Directed pairs `(edge.from, edge.to)` belonging to the shortest path for O(1) rendering highlight.
    pub edge_pairs: HashSet<(String, String)>,
}

#[derive(Default)]
pub struct GraphPathfinderState {
    pub show_bar: bool,
    pub start_input: String,
    pub end_input: String,
    pub directed_only: bool,
    pub include_rdf_type: bool,
    pub isolate_path: bool,
    pub active_path: Option<ShortestPathResult>,
    pub status_error: Option<String>,
}

/// Resolves a user query (Darkstar `i:...` term, `<IRI>`, local name, or `rdfs:label`) to a node URI.
pub fn resolve_node_input(input: &str, mem: &EngineMemory, dl_idx: Option<&DlIndex>) -> Option<String> {
    let t = input.trim().trim_matches('\'').trim_matches('"');
    if t.is_empty() {
        return None;
    }
    if t.starts_with("i:") || t.starts_with("b:") {
        return Some(t.to_string());
    }
    if let Some(inner) = t.strip_prefix('<').and_then(|s| s.strip_suffix('>')) {
        return Some(format!("i:{}", inner));
    }
    if t.starts_with("http://") || t.starts_with("https://") || t.starts_with("urn:") {
        return Some(format!("i:{}", t));
    }

    let low = t.to_lowercase();
    // 1. Exact label or local-name match via DlIndex
    if let Some(idx) = dl_idx {
        for (term, lbl) in &idx.labels {
            if lbl.to_lowercase() == low {
                return Some(term.clone());
            }
        }
    }

    // 2. Exact local-name match or substring match across main_graph IRI nodes
    let mut substring_candidate: Option<String> = None;
    for tr in mem.main_graph.triples().flatten() {
        for iri_opt in [tr.s().iri(), tr.o().iri()] {
            if let Some(iri) = iri_opt {
                let full = iri.as_str();
                let local = full
                    .trim_end_matches(['/', '#'])
                    .rsplit(['/', '#'])
                    .next()
                    .unwrap_or(full);
                if local.eq_ignore_ascii_case(t) {
                    return Some(format!("i:{}", full));
                }
                if substring_candidate.is_none() && local.to_lowercase().contains(&low) {
                    substring_candidate = Some(format!("i:{}", full));
                }
            }
        }
    }

    if substring_candidate.is_none() {
        if let Some(idx) = dl_idx {
            for (term, lbl) in &idx.labels {
                if lbl.to_lowercase().contains(&low) {
                    return Some(term.clone());
                }
            }
        }
    }
    substring_candidate
}

/// Finds a shortest path between `start_uri` and `end_uri` over the ontology using BFS.
pub fn find_shortest_path(
    mem: &EngineMemory,
    start_uri: &str,
    end_uri: &str,
    include_inferred: bool,
    directed_only: bool,
    include_rdf_type: bool,
) -> Option<ShortestPathResult> {
    if start_uri == end_uri {
        let mut node_set = HashSet::new();
        node_set.insert(start_uri.to_string());
        return Some(ShortestPathResult {
            nodes: vec![start_uri.to_string()],
            hops: Vec::new(),
            node_set,
            edge_pairs: HashSet::new(),
        });
    }

    // Build adjacency list over IRI/Blank nodes (excluding RDF list internal plumbing & literals)
    let rdf_type_t = format!("i:{}", RDF_TYPE);
    let rdf_first_t = format!("i:{}", RDF_FIRST);
    let rdf_rest_t = format!("i:{}", RDF_REST);
    let rdf_nil_t = format!("i:{}", RDF_NIL);

    // neighbor_entry: (next_node, predicate, reversed, is_inferred)
    let mut adj: HashMap<String, Vec<(String, String, bool, bool)>> = HashMap::new();

    let mut ingest_graph = |g: &crate::memory::DarkstarGraph, is_inf: bool| {
        for tr in g.triples().flatten() {
            // Skip literal objects (paths connect entities)
            if tr.o().lexical_form().is_some() && tr.o().iri().is_none() {
                continue;
            }
            let s = extract_str(&tr.s());
            let p = extract_str(&tr.p());
            let o = extract_str(&tr.o());

            if p == rdf_first_t || p == rdf_rest_t || o == rdf_nil_t {
                continue;
            }
            if !include_rdf_type && p == rdf_type_t {
                continue;
            }

            adj.entry(s.clone())
                .or_default()
                .push((o.clone(), p.clone(), false, is_inf));
            if !directed_only {
                adj.entry(o)
                    .or_default()
                    .push((s, p, true, is_inf));
            }
        }
    };

    ingest_graph(&mem.asserted_graph, false);
    ingest_graph(&mem.imported_graph, false);
    if include_inferred {
        ingest_graph(&mem.inferred_graph, true);
    }

    // BFS
    let mut visited: HashSet<String> = HashSet::new();
    // parent map: node -> (prev_node, predicate, reversed, is_inferred)
    let mut parent: HashMap<String, (String, String, bool, bool)> = HashMap::new();
    let mut queue: VecDeque<String> = VecDeque::new();

    visited.insert(start_uri.to_string());
    queue.push_back(start_uri.to_string());

    let mut found = false;
    while let Some(curr) = queue.pop_front() {
        if curr == end_uri {
            found = true;
            break;
        }
        if let Some(neighbors) = adj.get(&curr) {
            for (next, pred, rev, is_inf) in neighbors {
                if visited.insert(next.clone()) {
                    parent.insert(next.clone(), (curr.clone(), pred.clone(), *rev, *is_inf));
                    if next == end_uri {
                        found = true;
                        break;
                    }
                    queue.push_back(next.clone());
                }
            }
        }
        if found {
            break;
        }
    }

    if !found {
        return None;
    }

    let mut nodes = Vec::new();
    let mut hops = Vec::new();
    let mut curr = end_uri.to_string();
    nodes.push(curr.clone());

    while let Some((prev, pred, rev, is_inf)) = parent.remove(&curr) {
        hops.push(PathHop {
            from: prev.clone(),
            to: curr.clone(),
            predicate: pred,
            reversed: rev,
            is_inferred: is_inf,
        });
        curr = prev;
        nodes.push(curr.clone());
    }

    nodes.reverse();
    hops.reverse();

    let node_set: HashSet<String> = nodes.iter().cloned().collect();
    let mut edge_pairs = HashSet::new();
    for h in &hops {
        if h.reversed {
            edge_pairs.insert((h.to.clone(), h.from.clone()));
        } else {
            edge_pairs.insert((h.from.clone(), h.to.clone()));
        }
    }

    Some(ShortestPathResult {
        nodes,
        hops,
        node_set,
        edge_pairs,
    })
}

// ---------------------------------------------------------------------------
// Vector (SVG) & Network (GraphML, Cytoscape JSON) Exporters
// ---------------------------------------------------------------------------

fn xml_esc(s: &str) -> String {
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

/// Exports the active visual graph (`nodes` & `edges`) as a publication-quality standalone SVG 1.1 document.
pub fn export_graph_svg(
    nodes: &HashMap<String, GraphNode>,
    edges: &[GraphEdge],
    dark_theme: bool,
    active_path: Option<&ShortestPathResult>,
) -> String {
    if nodes.is_empty() {
        return "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"400\" height=\"200\"></svg>\n"
            .to_string();
    }

    let pad = 90.0_f32;
    let mut min_x = f32::INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    for n in nodes.values() {
        min_x = min_x.min(n.pos.x);
        min_y = min_y.min(n.pos.y);
        max_x = max_x.max(n.pos.x);
        max_y = max_y.max(n.pos.y);
    }

    let vx = min_x - pad;
    let vy = min_y - pad;
    let vw = (max_x - min_x + pad * 2.0).max(240.0);
    let vh = (max_y - min_y + pad * 2.0).max(180.0);

    let bg = if dark_theme { "#0f141c" } else { "#f8fafc" };
    let text_col = if dark_theme { "#f1f5f9" } else { "#0f172a" };
    let edge_col = if dark_theme { "#94a3b8" } else { "#64748b" };
    let inf_col = "#10b981";
    let path_col = "#f43f5e";
    let r = 13.0_f32;

    let mut svg = String::with_capacity(nodes.len() * 260 + edges.len() * 260 + 1024);
    svg.push_str(&format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"{:.1} {:.1} {:.1} {:.1}\" width=\"{:.0}\" height=\"{:.0}\" font-family=\"-apple-system, BlinkMacSystemFont, 'Apple SD Gothic Neo', 'Malgun Gothic', sans-serif\">\n",
        vx, vy, vw, vh, vw.clamp(600.0, 2400.0), vh.clamp(450.0, 1800.0)
    ));

    svg.push_str(&format!(
        "  <defs>\n\
         \x20   <marker id=\"arrow-std\" viewBox=\"0 0 10 10\" refX=\"9\" refY=\"5\" markerWidth=\"6\" markerHeight=\"6\" orient=\"auto-start-reverse\">\n\
         \x20     <path d=\"M 0 1.5 L 10 5 L 0 8.5 z\" fill=\"{}\"/>\n\
         \x20   </marker>\n\
         \x20   <marker id=\"arrow-inf\" viewBox=\"0 0 10 10\" refX=\"9\" refY=\"5\" markerWidth=\"6\" markerHeight=\"6\" orient=\"auto-start-reverse\">\n\
         \x20     <path d=\"M 0 1.5 L 10 5 L 0 8.5 z\" fill=\"{}\"/>\n\
         \x20   </marker>\n\
         \x20   <marker id=\"arrow-path\" viewBox=\"0 0 10 10\" refX=\"9\" refY=\"5\" markerWidth=\"6\" markerHeight=\"6\" orient=\"auto-start-reverse\">\n\
         \x20     <path d=\"M 0 1.5 L 10 5 L 0 8.5 z\" fill=\"{}\"/>\n\
         \x20   </marker>\n\
           </defs>\n",
        edge_col, inf_col, path_col
    ));
    svg.push_str(&format!(
        "  <rect x=\"{:.1}\" y=\"{:.1}\" width=\"{:.1}\" height=\"{:.1}\" fill=\"{}\"/>\n",
        vx, vy, vw, vh, bg
    ));

    // Edges
    let mut pair_counts: HashMap<(String, String), usize> = HashMap::new();
    for edge in edges {
        let (Some(n1), Some(n2)) = (nodes.get(&edge.from), nodes.get(&edge.to)) else {
            continue;
        };
        let d = n2.pos - n1.pos;
        let len = d.length();
        if len < 2.0 {
            continue;
        }
        let dir = d / len;
        let perp = dir.rot90();

        let pair_key = if edge.from <= edge.to {
            (edge.from.clone(), edge.to.clone())
        } else {
            (edge.to.clone(), edge.from.clone())
        };
        let idx = *pair_counts.entry(pair_key).and_modify(|c| *c += 1).or_insert(0);
        let shift = if idx == 0 {
            0.0
        } else if idx % 2 == 1 {
            ((idx + 1) / 2) as f32 * 14.0
        } else {
            -((idx / 2) as f32) * 14.0
        };

        let p1 = n1.pos + dir * (r + 2.0) + perp * shift;
        let p2 = n2.pos - dir * (r + 3.0) + perp * shift;

        let is_on_path = active_path
            .is_some_and(|ap| ap.edge_pairs.contains(&(edge.from.clone(), edge.to.clone())));
        let (stroke_col, width, dash, marker) = if is_on_path {
            (path_col, 2.6, "", "url(#arrow-path)")
        } else if edge.is_inferred {
            (inf_col, 1.4, " stroke-dasharray=\"5,3\"", "url(#arrow-inf)")
        } else {
            (edge_col, 1.2, "", "url(#arrow-std)")
        };

        svg.push_str(&format!(
            "  <line x1=\"{:.1}\" y1=\"{:.1}\" x2=\"{:.1}\" y2=\"{:.1}\" stroke=\"{}\" stroke-width=\"{:.1}\"{} marker-end=\"{}\"/>\n",
            p1.x, p1.y, p2.x, p2.y, stroke_col, width, dash, marker
        ));

        let mid = (p1 + p2) * 0.5;
        svg.push_str(&format!(
            "  <text x=\"{:.1}\" y=\"{:.1}\" font-size=\"9\" fill=\"{}\" text-anchor=\"middle\" dy=\"-3\">{}</text>\n",
            mid.x,
            mid.y,
            stroke_col,
            xml_esc(&edge.label)
        ));
    }

    // Nodes (sorted deterministically)
    let mut keys: Vec<&String> = nodes.keys().collect();
    keys.sort_unstable();
    for uri in keys {
        let node = &nodes[uri];
        let p = node.pos;
        let is_path_node = active_path.is_some_and(|ap| ap.node_set.contains(uri.as_str()));

        if is_path_node {
            svg.push_str(&format!(
                "  <circle cx=\"{:.1}\" cy=\"{:.1}\" r=\"{:.1}\" fill=\"none\" stroke=\"{}\" stroke-width=\"2.8\"/>\n",
                p.x,
                p.y,
                r + 5.0,
                path_col
            ));
        }

        let (fill, glyph) = match node.node_type {
            NodeType::Class => ("#f59e0b", "C"),
            NodeType::Property => ("#3b82f6", "P"),
            NodeType::Individual => ("#a855f7", "I"),
            NodeType::Literal => ("#10b981", "L"),
            NodeType::Blank => ("#64748b", "_"),
        };

        match node.node_type {
            NodeType::Class | NodeType::Blank => {
                let nr = if node.node_type == NodeType::Blank { r * 0.85 } else { r };
                svg.push_str(&format!(
                    "  <circle cx=\"{:.1}\" cy=\"{:.1}\" r=\"{:.1}\" fill=\"{}\" stroke=\"#ffffff\" stroke-opacity=\"0.6\" stroke-width=\"1\"/>\n",
                    p.x, p.y, nr, fill
                ));
            }
            NodeType::Property | NodeType::Literal => {
                let w = r * 2.2;
                let h = r * 1.25;
                svg.push_str(&format!(
                    "  <rect x=\"{:.1}\" y=\"{:.1}\" width=\"{:.1}\" height=\"{:.1}\" rx=\"3.5\" fill=\"{}\" stroke=\"#ffffff\" stroke-opacity=\"0.6\" stroke-width=\"1\"/>\n",
                    p.x - w * 0.5,
                    p.y - h * 0.5,
                    w,
                    h,
                    fill
                ));
            }
            NodeType::Individual => {
                svg.push_str(&format!(
                    "  <polygon points=\"{:.1},{:.1} {:.1},{:.1} {:.1},{:.1} {:.1},{:.1}\" fill=\"{}\" stroke=\"#ffffff\" stroke-opacity=\"0.6\" stroke-width=\"1\"/>\n",
                    p.x,
                    p.y - r,
                    p.x + r,
                    p.y,
                    p.x,
                    p.y + r,
                    p.x - r,
                    p.y,
                    fill
                ));
            }
        }

        svg.push_str(&format!(
            "  <text x=\"{:.1}\" y=\"{:.1}\" font-size=\"9\" font-weight=\"bold\" fill=\"#ffffff\" text-anchor=\"middle\" dominant-baseline=\"central\">{}</text>\n",
            p.x, p.y, glyph
        ));
        svg.push_str(&format!(
            "  <text x=\"{:.1}\" y=\"{:.1}\" font-size=\"10.5\" fill=\"{}\" text-anchor=\"middle\">{}</text>\n",
            p.x,
            p.y + r + 13.0,
            text_col,
            xml_esc(&node.label)
        ));
    }

    svg.push_str("</svg>\n");
    svg
}

/// Exports the active visual graph as standard GraphML (`.graphml`) for Gephi / yEd / NetworkX.
pub fn export_graph_graphml(nodes: &HashMap<String, GraphNode>, edges: &[GraphEdge]) -> String {
    let mut out = String::new();
    out.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    out.push_str("<graphml xmlns=\"http://graphml.graphdrawing.org/xmlns\">\n");
    out.push_str("  <key id=\"d_label\" for=\"node\" attr.name=\"label\" attr.type=\"string\"/>\n");
    out.push_str("  <key id=\"d_type\" for=\"node\" attr.name=\"node_type\" attr.type=\"string\"/>\n");
    out.push_str("  <key id=\"d_x\" for=\"node\" attr.name=\"x\" attr.type=\"double\"/>\n");
    out.push_str("  <key id=\"d_y\" for=\"node\" attr.name=\"y\" attr.type=\"double\"/>\n");
    out.push_str("  <key id=\"e_label\" for=\"edge\" attr.name=\"predicate\" attr.type=\"string\"/>\n");
    out.push_str("  <key id=\"e_inf\" for=\"edge\" attr.name=\"inferred\" attr.type=\"boolean\"/>\n");
    out.push_str("  <graph id=\"DarkstarOntology\" edgedefault=\"directed\">\n");

    let mut keys: Vec<&String> = nodes.keys().collect();
    keys.sort_unstable();
    for uri in keys {
        let n = &nodes[uri];
        let kind = format!("{:?}", n.node_type);
        out.push_str(&format!(
            "    <node id=\"{}\">\n\
             \x20     <data key=\"d_label\">{}</data>\n\
             \x20     <data key=\"d_type\">{}</data>\n\
             \x20     <data key=\"d_x\">{:.2}</data>\n\
             \x20     <data key=\"d_y\">{:.2}</data>\n\
                 </node>\n",
            xml_esc(uri),
            xml_esc(&n.label),
            kind,
            n.pos.x,
            n.pos.y
        ));
    }

    for (idx, e) in edges.iter().enumerate() {
        out.push_str(&format!(
            "    <edge id=\"e{}\" source=\"{}\" target=\"{}\">\n\
             \x20     <data key=\"e_label\">{}</data>\n\
             \x20     <data key=\"e_inf\">{}</data>\n\
                 </edge>\n",
            idx,
            xml_esc(&e.from),
            xml_esc(&e.to),
            xml_esc(&e.label),
            if e.is_inferred { "true" } else { "false" }
        ));
    }

    out.push_str("  </graph>\n</graphml>\n");
    out
}

/// Exports the active visual graph as Cytoscape.js / Cytoscape Desktop JSON (`.json`).
pub fn export_graph_cytoscape_json(
    nodes: &HashMap<String, GraphNode>,
    edges: &[GraphEdge],
) -> String {
    let mut keys: Vec<&String> = nodes.keys().collect();
    keys.sort_unstable();

    let cy_nodes: Vec<serde_json::Value> = keys
        .into_iter()
        .map(|uri| {
            let n = &nodes[uri];
            serde_json::json!({
                "data": {
                    "id": uri,
                    "label": n.label,
                    "type": format!("{:?}", n.node_type),
                },
                "position": {
                    "x": n.pos.x,
                    "y": n.pos.y,
                }
            })
        })
        .collect();

    let cy_edges: Vec<serde_json::Value> = edges
        .iter()
        .enumerate()
        .map(|(idx, e)| {
            serde_json::json!({
                "data": {
                    "id": format!("e{}", idx),
                    "source": e.from,
                    "target": e.to,
                    "label": e.label,
                    "inferred": e.is_inferred,
                }
            })
        })
        .collect();

    let doc = serde_json::json!({
        "elements": {
            "nodes": cy_nodes,
            "edges": cy_edges,
        }
    });

    serde_json::to_string_pretty(&doc).unwrap_or_else(|_| "{}".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::io::{parse_into, OntologyFormat};
    use eframe::egui::Vec2;

    #[test]
    fn finds_directed_and_undirected_shortest_paths_and_exports_svg_graphml_cytoscape() {
        let mut mem = EngineMemory::new();
        parse_into(
            &mut mem.asserted_graph,
            r#"
            @prefix ex: <http://example.org/> .
            @prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .
            ex:A ex:knows ex:B ; rdfs:label "노드A"@ko .
            ex:C ex:knows ex:B ; rdfs:label "노드C"@ko .
            ex:C ex:worksWith ex:D ; rdfs:label "노드D_link"@ko .
            "#,
            OntologyFormat::Turtle,
            None,
        )
        .unwrap();
        mem.main_graph = mem.asserted_graph.clone();

        // Directed A -> ... -> D has NO path because C -> B is reversed!
        assert!(find_shortest_path(
            &mem,
            "i:http://example.org/A",
            "i:http://example.org/D",
            true,
            true,
            false
        )
        .is_none());

        // Undirected A <-> B <-> C -> D finds 3-hop path [A, B, C, D]!
        let path = find_shortest_path(
            &mem,
            "i:http://example.org/A",
            "i:http://example.org/D",
            true,
            false,
            false,
        )
        .expect("undirected path exists");
        assert_eq!(path.nodes.len(), 4);
        assert_eq!(path.hops.len(), 3);
        assert!(path.hops[1].reversed); // B <-knows- C

        // Export SVG, GraphML, Cytoscape JSON
        let mut nodes = HashMap::new();
        nodes.insert(
            "i:http://example.org/A".to_string(),
            GraphNode {
                pos: Vec2::new(0.0, 0.0),
                vel: Vec2::ZERO,
                label: "A".to_string(),
                node_type: NodeType::Individual,
            },
        );
        nodes.insert(
            "i:http://example.org/B".to_string(),
            GraphNode {
                pos: Vec2::new(120.0, 0.0),
                vel: Vec2::ZERO,
                label: "B".to_string(),
                node_type: NodeType::Class,
            },
        );
        let edges = vec![GraphEdge {
            from: "i:http://example.org/A".to_string(),
            to: "i:http://example.org/B".to_string(),
            label: "knows".to_string(),
            is_inferred: false,
        }];

        let svg = export_graph_svg(&nodes, &edges, true, Some(&path));
        assert!(svg.contains("<svg") && svg.contains("arrow-path"));

        let gml = export_graph_graphml(&nodes, &edges);
        assert!(gml.contains("<graphml") && gml.contains("DarkstarOntology"));

        let cy: serde_json::Value =
            serde_json::from_str(&export_graph_cytoscape_json(&nodes, &edges)).unwrap();
        assert_eq!(cy["elements"]["nodes"].as_array().unwrap().len(), 2);
        assert_eq!(cy["elements"]["edges"].as_array().unwrap().len(), 1);
    }
}
