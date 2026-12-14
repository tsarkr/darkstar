use std::collections::HashMap;
use eframe::egui::{self, Pos2, Vec2};

use crate::ui::app::DarkstarApp;
use crate::ui::NodeType;

pub const MAX_SUBGRAPH_TRIPLES: usize = 300;

pub struct SubgraphNode {
    pub pos: Vec2,
    pub vel: Vec2,
    pub label: String,
    pub node_type: NodeType,
}

pub struct SubgraphEdge {
    pub from: String,
    pub to: String,
    pub label: String,
}

pub struct ConstructSubgraphState {
    pub nodes: HashMap<String, SubgraphNode>,
    pub edges: Vec<SubgraphEdge>,
    pub offset: Vec2,
    pub scale: f32,
    pub alpha: f32,
    pub dragging: Option<String>,
    pub needs_fit: bool,
    pub show_table: bool,
    pub capped: bool,
}

impl Default for ConstructSubgraphState {
    fn default() -> Self {
        Self::new()
    }
}

impl ConstructSubgraphState {
    pub fn new() -> Self {
        Self {
            nodes: HashMap::new(),
            edges: Vec::new(),
            offset: Vec2::ZERO,
            scale: 1.0,
            alpha: 0.0,
            dragging: None,
            needs_fit: true,
            show_table: false,
            capped: false,
        }
    }

    pub fn clear(&mut self) {
        self.nodes.clear();
        self.edges.clear();
        self.dragging = None;
        self.alpha = 0.0;
        self.capped = false;
    }

    pub fn build_from_triples(&mut self, triples: &[[String; 3]], mut label_fn: impl FnMut(&str) -> String) {
        self.nodes.clear();
        self.edges.clear();
        self.dragging = None;
        self.capped = triples.len() > MAX_SUBGRAPH_TRIPLES;

        let slice = if self.capped {
            &triples[..MAX_SUBGRAPH_TRIPLES]
        } else {
            triples
        };

        // Determine classes referenced as rdf:type objects
        let rdf_type = format!("i:{}", crate::vocab::RDF_TYPE);
        let mut class_uris = std::collections::HashSet::new();
        for [_, p, o] in slice {
            if *p == rdf_type && o.starts_with("i:") {
                class_uris.insert(o.clone());
            }
        }

        let classify = |term: &str, is_class: bool| -> NodeType {
            if term.starts_with("l:") {
                NodeType::Literal
            } else if term.starts_with("b:") {
                NodeType::Blank
            } else if is_class
                || term.ends_with("#Class")
                || term == &format!("i:{}", crate::vocab::OWL_CLASS)
                || term == &format!("i:{}", crate::vocab::RDFS_CLASS)
            {
                NodeType::Class
            } else {
                NodeType::Individual
            }
        };

        // Collect unique nodes in deterministic order
        let mut ordered_keys: Vec<String> = Vec::new();
        for [s, p, o] in slice {
            if !self.nodes.contains_key(s) {
                let nt = classify(s, class_uris.contains(s));
                self.nodes.insert(
                    s.clone(),
                    SubgraphNode {
                        pos: Vec2::ZERO,
                        vel: Vec2::ZERO,
                        label: label_fn(s),
                        node_type: nt,
                    },
                );
                ordered_keys.push(s.clone());
            }
            // Literal nodes that appear across multiple subjects get disambiguated ONLY if desired,
            // here keeping canonical term keys keeps shared values visibly connected.
            if !self.nodes.contains_key(o) {
                let nt = classify(o, class_uris.contains(o));
                self.nodes.insert(
                    o.clone(),
                    SubgraphNode {
                        pos: Vec2::ZERO,
                        vel: Vec2::ZERO,
                        label: label_fn(o),
                        node_type: nt,
                    },
                );
                ordered_keys.push(o.clone());
            }
            self.edges.push(SubgraphEdge {
                from: s.clone(),
                to: o.clone(),
                label: label_fn(p),
            });
        }

        self.relayout_circle(&ordered_keys);
    }

    pub fn relayout(&mut self) {
        let mut keys: Vec<String> = self.nodes.keys().cloned().collect();
        keys.sort_unstable();
        self.relayout_circle(&keys);
    }

    fn relayout_circle(&mut self, keys: &[String]) {
        let n = keys.len().max(1) as f32;
        let radius = (45.0 * n.sqrt()).clamp(60.0, 420.0);
        for (i, k) in keys.iter().enumerate() {
            let angle = (i as f32 / n) * std::f32::consts::TAU;
            let r = if i % 2 == 0 { radius } else { radius * 0.68 };
            if let Some(node) = self.nodes.get_mut(k) {
                node.pos = Vec2::new(angle.cos() * r, angle.sin() * r);
                node.vel = Vec2::ZERO;
            }
        }
        self.alpha = 12.0;
        self.needs_fit = true;
    }

    fn step_physics(&mut self) {
        if self.alpha < 0.05 || self.nodes.len() <= 1 {
            return;
        }

        let keys: Vec<String> = self.nodes.keys().cloned().collect();
        let n = keys.len();
        let mut forces: HashMap<String, Vec2> = keys.iter().map(|k| (k.clone(), Vec2::ZERO)).collect();

        // Pairwise repulsion
        let repulsion = 4200.0;
        for i in 0..n {
            for j in (i + 1)..n {
                let p1 = self.nodes[&keys[i]].pos;
                let p2 = self.nodes[&keys[j]].pos;
                let delta = p1 - p2;
                let dist_sq = delta.length_sq().max(36.0);
                let dist = dist_sq.sqrt();
                let dir = if dist > 0.001 {
                    delta / dist
                } else {
                    Vec2::new(1.0, 0.0)
                };
                let f = dir * (repulsion / dist_sq);
                *forces.get_mut(&keys[i]).unwrap() += f;
                *forces.get_mut(&keys[j]).unwrap() -= f;
            }
        }

        // Edge springs
        let ideal_len = 105.0;
        let spring_k = 0.045;
        for edge in &self.edges {
            if edge.from == edge.to {
                continue;
            }
            if let (Some(n1), Some(n2)) = (self.nodes.get(&edge.from), self.nodes.get(&edge.to)) {
                let delta = n2.pos - n1.pos;
                let dist = delta.length().max(1.0);
                let f = (delta / dist) * ((dist - ideal_len) * spring_k);
                *forces.get_mut(&edge.from).unwrap() += f;
                *forces.get_mut(&edge.to).unwrap() -= f;
            }
        }

        // Mild gravity toward origin
        for k in &keys {
            let p = self.nodes[k].pos;
            *forces.get_mut(k).unwrap() -= p * 0.008;
        }

        let dt = (self.alpha * 0.08).clamp(0.05, 0.75);
        for k in &keys {
            if self.dragging.as_deref() == Some(k.as_str()) {
                continue;
            }
            if let Some(node) = self.nodes.get_mut(k) {
                node.vel = (node.vel + forces[k] * dt) * 0.72;
                let speed = node.vel.length();
                if speed > 35.0 {
                    node.vel = (node.vel / speed) * 35.0;
                }
                node.pos += node.vel;
            }
        }

        self.alpha *= 0.93;
    }

    fn fit_to_rect(&mut self, rect: egui::Rect) {
        if self.nodes.is_empty() {
            self.offset = rect.center().to_vec2();
            self.scale = 1.0;
            return;
        }
        let mut min_p = Vec2::splat(f32::INFINITY);
        let mut max_p = Vec2::splat(f32::NEG_INFINITY);
        for node in self.nodes.values() {
            min_p = min_p.min(node.pos);
            max_p = max_p.max(node.pos);
        }
        let span = (max_p - min_p) + Vec2::splat(110.0);
        let sx = (rect.width() / span.x.max(1.0)).clamp(0.25, 1.6);
        let sy = (rect.height() / span.y.max(1.0)).clamp(0.25, 1.6);
        self.scale = sx.min(sy);
        let center_world = (min_p + max_p) * 0.5;
        self.offset = rect.center().to_vec2() - center_world * self.scale;
    }
}

impl DarkstarApp {
    pub fn render_construct_subgraph(&mut self, ui: &mut egui::Ui, is_korean: bool) {
        let dark = self.settings.theme_dark;
        let selected_before = self.selected_uri.clone();

        // Mini canvas controls
        ui.horizontal(|ui| {
            if ui
                .small_button(if is_korean { "⛶ 화면 맞춤" } else { "⛶ Fit" })
                .clicked()
            {
                self.construct_subgraph.needs_fit = true;
            }
            if ui
                .small_button(if is_korean { "⟲ 재배치" } else { "⟲ Relayout" })
                .clicked()
            {
                self.construct_subgraph.relayout();
            }
            ui.label(
                egui::RichText::new(if is_korean {
                    "드래그: 이동 · 휠: 확대/축소 · 클릭: 선택 · 더블클릭: 메인 그래프 포커스"
                } else {
                    "Drag: move/pan · Scroll: zoom · Click: select · Double-click: focus in main Graph"
                })
                .size(10.0)
                .weak(),
            );
            if self.construct_subgraph.capped {
                ui.label(
                    egui::RichText::new(if is_korean {
                        format!("⚠ 시각화는 상위 {}개 트리플까지만 표시됩니다", MAX_SUBGRAPH_TRIPLES)
                    } else {
                        format!("⚠ Showing first {} triples in graph view", MAX_SUBGRAPH_TRIPLES)
                    })
                    .size(10.0)
                    .color(egui::Color32::from_rgb(230, 160, 40)),
                );
            }
        });

        let avail = ui.available_size_before_wrap();
        let canvas_size = Vec2::new(avail.x.max(200.0), avail.y.max(180.0));
        let (rect, response) = ui.allocate_exact_size(canvas_size, egui::Sense::click_and_drag());
        let painter = ui.painter_at(rect);

        let bg = if dark {
            egui::Color32::from_rgb(17, 22, 31)
        } else {
            egui::Color32::from_rgb(246, 248, 252)
        };
        let border = if dark {
            egui::Color32::from_rgb(45, 55, 72)
        } else {
            egui::Color32::from_rgb(203, 213, 225)
        };
        painter.rect(rect, 6.0, bg, egui::Stroke::new(1.0, border));

        if self.construct_subgraph.needs_fit {
            self.construct_subgraph.fit_to_rect(rect);
            self.construct_subgraph.needs_fit = false;
        }

        if self.construct_subgraph.alpha >= 0.05 {
            self.construct_subgraph.step_physics();
            ui.ctx().request_repaint();
        }

        let to_screen = |world: Vec2, offset: Vec2, scale: f32| -> Pos2 {
            Pos2::new(world.x * scale + offset.x, world.y * scale + offset.y)
        };
        let to_world = |screen: Pos2, offset: Vec2, scale: f32| -> Vec2 {
            (screen.to_vec2() - offset) / scale.max(0.05)
        };

        let base_r = (11.0 * self.construct_subgraph.scale).clamp(5.5, 22.0);
        let pointer_pos = response.hover_pos().or_else(|| ui.input(|i| i.pointer.interact_pos()));

        // Find hovered node
        let mut hovered_uri: Option<String> = None;
        if let Some(mp) = pointer_pos {
            if rect.contains(mp) {
                let mut best_d = base_r + 5.0;
                for (uri, node) in &self.construct_subgraph.nodes {
                    let sp = to_screen(
                        node.pos,
                        self.construct_subgraph.offset,
                        self.construct_subgraph.scale,
                    );
                    let d = sp.distance(mp);
                    if d < best_d {
                        best_d = d;
                        hovered_uri = Some(uri.clone());
                    }
                }
            }
        }

        // Zoom on wheel
        if response.hovered() {
            let scroll = ui.input(|i| i.raw_scroll_delta.y);
            let zoom_delta = ui.input(|i| i.zoom_delta());
            let factor = if (zoom_delta - 1.0).abs() > 0.001 {
                zoom_delta
            } else if scroll.abs() > 0.1 {
                (1.0 + scroll * 0.0015).clamp(0.8, 1.25)
            } else {
                1.0
            };
            if (factor - 1.0).abs() > 0.001 {
                let anchor = pointer_pos.unwrap_or_else(|| rect.center());
                let old_scale = self.construct_subgraph.scale;
                let new_scale = (old_scale * factor).clamp(0.2, 3.5);
                let world_anchor = to_world(anchor, self.construct_subgraph.offset, old_scale);
                self.construct_subgraph.scale = new_scale;
                self.construct_subgraph.offset = anchor.to_vec2() - world_anchor * new_scale;
            }
        }

        // Drag node or pan canvas
        if response.drag_started() {
            self.construct_subgraph.dragging = hovered_uri.clone();
        }
        if response.dragged() {
            let delta = response.drag_delta();
            if let Some(drag_uri) = self.construct_subgraph.dragging.clone() {
                let scale = self.construct_subgraph.scale.max(0.05);
                if let Some(node) = self.construct_subgraph.nodes.get_mut(&drag_uri) {
                    node.pos += delta / scale;
                    node.vel = Vec2::ZERO;
                }
                self.construct_subgraph.alpha = self.construct_subgraph.alpha.max(2.0);
            } else {
                self.construct_subgraph.offset += delta;
            }
        }
        if response.drag_stopped() {
            self.construct_subgraph.dragging = None;
        }

        // Click / Double-click actions
        let mut jump_to_main_graph: Option<String> = None;
        if response.double_clicked() {
            if let Some(uri) = &hovered_uri {
                if uri.starts_with("i:") || uri.starts_with("b:") {
                    jump_to_main_graph = Some(uri.clone());
                }
            }
        } else if response.clicked() {
            if let Some(uri) = &hovered_uri {
                if uri.starts_with("i:") || uri.starts_with("b:") {
                    self.selected_uri = Some(uri.clone());
                    if self.selected_uri != selected_before {
                        self.graph_needs_sync = true;
                    }
                }
            }
        }

        // Draw Edges (grouped by endpoint pair for clean multi-edge offsets)
        let mut pair_counts: HashMap<(String, String), usize> = HashMap::new();
        for edge in &self.construct_subgraph.edges {
            let Some(n_from) = self.construct_subgraph.nodes.get(&edge.from) else {
                continue;
            };
            let Some(n_to) = self.construct_subgraph.nodes.get(&edge.to) else {
                continue;
            };

            let p1 = to_screen(
                n_from.pos,
                self.construct_subgraph.offset,
                self.construct_subgraph.scale,
            );
            let p2 = to_screen(
                n_to.pos,
                self.construct_subgraph.offset,
                self.construct_subgraph.scale,
            );

            let key = if edge.from <= edge.to {
                (edge.from.clone(), edge.to.clone())
            } else {
                (edge.to.clone(), edge.from.clone())
            };
            let idx = *pair_counts.entry(key).and_modify(|c| *c += 1).or_insert(0);

            let dir_vec = p2 - p1;
            let len = dir_vec.length();
            if len < 2.0 {
                continue;
            }
            let dir = dir_vec / len;
            let perp = dir.rot90();
            let lane_shift = if idx == 0 {
                0.0
            } else if idx % 2 == 1 {
                ((idx + 1) / 2) as f32 * 13.0 * self.construct_subgraph.scale
            } else {
                -((idx / 2) as f32) * 13.0 * self.construct_subgraph.scale
            };

            let start = p1 + dir * base_r + perp * lane_shift;
            let end = p2 - dir * base_r + perp * lane_shift;

            let edge_col = if dark {
                egui::Color32::from_rgb(120, 145, 180)
            } else {
                egui::Color32::from_rgb(100, 116, 139)
            };
            let stroke = egui::Stroke::new((1.2 * self.construct_subgraph.scale).clamp(0.8, 2.2), edge_col);
            painter.line_segment([start, end], stroke);

            // Arrowhead
            let head = (6.0 * self.construct_subgraph.scale).clamp(3.5, 10.0);
            painter.line_segment([end, end - (dir + perp * 0.5).normalized() * head], stroke);
            painter.line_segment([end, end - (dir - perp * 0.5).normalized() * head], stroke);

            // Edge label badge
            if self.construct_subgraph.scale > 0.5 && len > base_r * 3.0 {
                let mid = start + (end - start) * 0.5;
                let font = egui::FontId::proportional((8.5 * self.construct_subgraph.scale).clamp(7.0, 11.5));
                let t_col = if dark {
                    egui::Color32::from_rgb(203, 213, 225)
                } else {
                    egui::Color32::from_rgb(30, 41, 59)
                };
                let galley = painter.layout_no_wrap(edge.label.clone(), font, t_col);
                let b_rect = egui::Rect::from_center_size(mid, galley.size() + Vec2::new(6.0, 2.0));
                let b_bg = if dark {
                    egui::Color32::from_rgba_unmultiplied(15, 20, 28, 215)
                } else {
                    egui::Color32::from_rgba_unmultiplied(248, 250, 252, 225)
                };
                painter.rect_filled(b_rect, 2.5, b_bg);
                painter.galley(b_rect.min + Vec2::new(3.0, 1.0), galley, t_col);
            }
        }

        // Draw Nodes & Labels
        for (uri, node) in &self.construct_subgraph.nodes {
            let pos = to_screen(
                node.pos,
                self.construct_subgraph.offset,
                self.construct_subgraph.scale,
            );
            let is_sel = self.selected_uri.as_deref() == Some(uri.as_str());
            let is_hov = hovered_uri.as_deref() == Some(uri.as_str());

            if is_sel {
                painter.circle_stroke(
                    pos,
                    base_r + 3.5,
                    egui::Stroke::new(
                        2.0,
                        if dark {
                            egui::Color32::WHITE
                        } else {
                            egui::Color32::from_rgb(30, 41, 59)
                        },
                    ),
                );
            } else if is_hov {
                painter.circle_stroke(
                    pos,
                    base_r + 3.0,
                    egui::Stroke::new(1.5, egui::Color32::from_rgb(96, 165, 250)),
                );
            }

            let fill = match node.node_type {
                NodeType::Class => egui::Color32::from_rgb(245, 158, 11),
                NodeType::Property => egui::Color32::from_rgb(59, 130, 246),
                NodeType::Individual => egui::Color32::from_rgb(168, 85, 247),
                NodeType::Literal => egui::Color32::from_rgb(16, 185, 129),
                NodeType::Blank => egui::Color32::from_rgb(100, 116, 139),
            };
            let stroke = egui::Stroke::new(
                1.0,
                if is_sel {
                    egui::Color32::WHITE
                } else {
                    egui::Color32::from_rgba_unmultiplied(255, 255, 255, 90)
                },
            );

            match node.node_type {
                NodeType::Literal => {
                    painter.rect(
                        egui::Rect::from_center_size(pos, Vec2::new(base_r * 2.1, base_r * 1.15)),
                        3.0,
                        fill,
                        stroke,
                    );
                }
                NodeType::Individual => {
                    let pts = vec![
                        pos + Vec2::new(0.0, -base_r),
                        pos + Vec2::new(base_r, 0.0),
                        pos + Vec2::new(0.0, base_r),
                        pos + Vec2::new(-base_r, 0.0),
                    ];
                    painter.add(egui::Shape::convex_polygon(pts, fill, stroke));
                }
                _ => {
                    painter.circle(pos, base_r, fill, stroke);
                }
            }

            if self.construct_subgraph.scale > 0.4 {
                let font = egui::FontId::proportional((9.5 * self.construct_subgraph.scale).clamp(7.5, 13.0));
                let t_col = if dark {
                    egui::Color32::from_rgb(241, 245, 249)
                } else {
                    egui::Color32::from_rgb(15, 23, 42)
                };
                let short = if node.label.chars().count() > 24 {
                    let s: String = node.label.chars().take(22).collect();
                    format!("{}…", s)
                } else {
                    node.label.clone()
                };
                let galley = painter.layout_no_wrap(short, font, t_col);
                let l_pos = pos + Vec2::new(0.0, base_r + 3.0 + galley.size().y * 0.5);
                let pill = egui::Rect::from_center_size(l_pos, galley.size() + Vec2::new(6.0, 2.0));
                let p_bg = if dark {
                    egui::Color32::from_rgba_unmultiplied(15, 20, 28, 195)
                } else {
                    egui::Color32::from_rgba_unmultiplied(250, 252, 255, 220)
                };
                painter.rect_filled(pill, 2.5, p_bg);
                painter.galley(pill.min + Vec2::new(3.0, 1.0), galley, t_col);
            }
        }

        // Hover Tooltip
        if let Some(h_uri) = &hovered_uri {
            if let Some(node) = self.construct_subgraph.nodes.get(h_uri) {
                let layer = egui::LayerId::new(egui::Order::Tooltip, egui::Id::new("construct_sg_tip"));
                egui::show_tooltip_at_pointer(ui.ctx(), layer, egui::Id::new("construct_sg_tip_box"), |ui| {
                    ui.label(egui::RichText::new(&node.label).strong());
                    ui.label(egui::RichText::new(h_uri).size(10.0).weak());
                });
            }
        }

        if let Some(uri) = jump_to_main_graph {
            self.focus_node_in_graph(&uri);
        }
    }
}
