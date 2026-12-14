[한국어](KO-Graph-View) · [Home](Home) · [Getting Started](Getting-Started)

# Graph View

> Applies to Darkstar **v0.3.1**. Examples use `samples/darkstar_showcase.ttl`. Open it with **File → Open...**, then select 손병희 (Son Byeong-hui) in the Individuals tab so the graph has something to focus on. See [Workspace Tabs](Workspace-Tabs) for selecting entities and [Getting Started](Getting-Started) for opening the sample.

The Graph View draws your ontology as nodes and arrows: entities are nodes, and relations between them are labelled arrows. It is the fastest way to *see* a neighbourhood — who is connected to whom — while the tabs in [Workspace Tabs](Workspace-Tabs) are better for precise editing. Clicking a node selects that entity everywhere, including the Property Editor.

## The toolbar

The Graph View tab has two toolbar rows.

**Row 1:**

- **Layout Algorithm:** a combo box with six layouts — Force Directed, Hierarchical, Radial, Grid, Circular, Concentric (the menu items are always in English; the selected value may be shown as an enum name such as `ForceDirected`). See [Choosing a layout](#choosing-a-layout).
- **Spacing:** a slider from 0.3 to 2.5 controlling how far apart nodes sit. It mainly affects the Force Directed simulation.
- **⛶** — Fit: zoom so all visible nodes fit in the canvas. (The **View** menu also has Zoom In, Zoom Out, Reset Zoom, and Fit; they change the same zoom value even if the graph tab is not visible.)
- **⟲** — re-synchronizes the graph drawing. Despite its tooltip ("Synchronize Reasoner"), in the current version this button only refreshes the graph view; it does not run the reasoner. To run reasoning, use the **Reasoner** menu — see [Reasoning and Rules](Reasoning-and-Rules).
- **📷** — Screenshot: saves a PNG image of the canvas as `graph_capture.png`.
- **📤 Export** — a menu with SVG, GraphML, and Cytoscape JSON export. See [Exporting the graph](#exporting-the-graph).
- **🧭 Pathfind** — toggles the pathfinding bar. See [Finding a path between two entities](#finding-a-path-between-two-entities).

**Row 2 (filters):**

- **Individuals** — show individual nodes.
- **Schema** — show class and property nodes (this label is always in English).
- **Inferred** — include inferred (reasoner-derived) edges.
- **Show System Relations** — include system relations such as type/subclass plumbing that is normally hidden.
- **Focus Mode** — show only the neighbourhood of the selected entity (on by default). When it is on, an **Expansion Depth:** slider (1–5) appears next to it.

Defaults: Individuals, Schema, and Inferred on; Show System Relations off; Focus Mode on with depth 1; Spacing 1.0. Literal value nodes are shown by default.

> **In the current version,** there is no toolbar checkbox to hide literal nodes — the label exists in the language files but the control is not in the toolbar, so literals cannot be switched off here. If the canvas is crowded, use Focus Mode and a smaller expansion depth instead.

## Focus Mode and expansion depth

![Graph View in Focus Mode around the selected entity](https://raw.githubusercontent.com/tsarkr/darkstar/main/wiki/images/en/21-graph-focus.png)

Focus Mode answers the question "what is around this entity?" instead of drawing the whole ontology.

1. Select an entity, for example 손병희 in the Individuals tab or by clicking his node.
2. Make sure **Focus Mode** is checked. The canvas now shows 손병희 plus everything within **Expansion Depth** steps of him, following edges in both directions. Asserted edges are always followed; inferred edges are followed when **Inferred** is checked; imported edges are included too.
3. Drag **Expansion Depth** from 1 to 2. At depth 1 you see his direct neighbours (천도교, 유관순, his types, his age). At depth 2 you also see *their* neighbours, which is where the picture starts to tell a story — for example 유관순's school and father appear.
4. Double-click any node to **expand** it: it gains a sky-blue ring and its neighbourhood is added to the focus set. Double-click again to collapse it back.
5. Click **⛶** (Fit) whenever you lose the picture, to frame everything visible.

Things to know:

- With Focus Mode on but **nothing selected** (and no pathfinding result), the canvas is replaced by a prompt to select an entity. That is not an error — select something in any tab.
- Focus Mode shows at most **300 nodes** at a time. If there are more, a "show 300 more" button (labelled in Korean) lets you page further.
- Turning Focus Mode **off** draws the whole ontology, but with a cap of **500 edges**: beyond that, extra edges are silently omitted with no warning in the current version, and imported edges are not included in this mode. For anything but a small ontology, Focus Mode is the reliable way to look around.
- When more than 150 nodes are visible, a warning (in Korean) appears with four suggestion buttons: enable Focus Mode, reduce expansion depth to 1, hide classes/properties, or hide individuals. These buttons simply flip the corresponding filters for you.

## Choosing a layout

The layout decides where nodes are placed. It never changes your data — only the picture. Try each one on the sample with 손병희 selected and depth 2.

| Layout | How it places nodes | Good for | Watch out |
|---|---|---|---|
| **Force Directed** | A physics simulation: connected nodes attract, all nodes repel. The Spacing slider affects it. | Exploring an unfamiliar neighbourhood; clusters become visible. | Positions keep settling; large graphs can churn. |
| **Hierarchical** | Layers nodes using `subClassOf` edges only. | Reading the class hierarchy as a tree. | Relations other than subclass do not affect placement, so individuals may sit oddly. |
| **Radial** | Concentric circles around the selected node. | "Everything around X" pictures for presentations. | With nothing selected, an arbitrary first node becomes the centre. |
| **Grid** | A regular grid in URI order. | A stable, predictable overview; finding a node by scanning. | Connections are hard to follow. |
| **Circular** | A ring in URI order. | Small graphs; seeing all edges at once. | Edge crossings grow quickly with size. |
| **Concentric** | Rings by kind: classes (radius 65), properties (150), individuals (250), literals (350). | Separating schema from data at a glance. | Radius is fixed by kind, not by importance. |

![Hierarchical layout](https://raw.githubusercontent.com/tsarkr/darkstar/main/wiki/images/en/22-graph-hierarchical.png)

*Hierarchical with an individual selected: layers follow `subClassOf` only, so most nodes share the top layer. It reads best on a class-focused graph.*

![Concentric layout](https://raw.githubusercontent.com/tsarkr/darkstar/main/wiki/images/en/23-graph-concentric.png)

*Concentric: classes in the middle, then properties, individuals, and literals on the outside.*

After a static layout (all except Force Directed) is applied, Darkstar runs an overlap-resolution pass so nodes do not sit exactly on top of each other. You can still drag any node to a better spot; dragging is a view change only.

Beginner recommendation: stay in **Force Directed + Focus Mode** for everyday exploration, switch to **Hierarchical** when you want to check the class tree, and use **Concentric** or **Radial** when preparing a picture to show someone.

## Reading nodes: shapes, colours, and rings

Node shape and colour tell you what kind of thing you are looking at, and a letter is drawn inside:

| Appearance | Meaning |
|---|---|
| Orange circle, **C** | Class (e.g. Person, Activist) |
| Blue rounded rectangle, **P** | Property (e.g. `worksAt`, `age`) |
| Purple diamond, **I** | Individual (e.g. 손병희, 유관순, 천도교) |
| Green node, **L** | Literal value (e.g. `58`, `"1919-001"`) |
| Grey node, **_** | Blank node (part of a complex expression, e.g. a restriction) |

Rings around a node add extra information; several can apply at once:

| Ring | Meaning |
|---|---|
| Orange | Matches the current search text |
| White / thick | Currently selected |
| Blue | Mouse is hovering over it |
| Sky blue | Expanded by double-click in Focus Mode |
| Pink | Part of the current pathfinding result |
| Red / orange / blue (SHACL) | Flagged by SHACL validation with violation / warning / info severity — see [Data Quality and IO](Data-Quality-and-IO) |

Edges (arrows) are labelled with the predicate. **Inferred edges are green** (in exported SVG they are also dashed), asserted edges use the normal colour, and a pathfinding result is drawn as a thick pink line. So in the sample, the green arrow 손병희 → Founder-type membership or 김아무개 `worksAt` 종로 운수회사 tells you at a glance: "the reasoner derived this; it is not written in the file." See [Reasoning and Rules](Reasoning-and-Rules) for where those come from.

Labels appear only when you are zoomed in enough: edge labels from zoom 0.55, node labels from 0.45, and the small letter inside nodes from 0.75. If labels seem missing, zoom in with the mouse wheel or **View → Zoom In** before assuming anything is wrong.

## Mouse controls

| Action | Result |
|---|---|
| Drag empty canvas | Pan the view |
| Mouse wheel | Zoom (range 0.05–10) |
| Click a node | Select that entity (Property Editor follows) |
| Drag a node | Move it (view only; data unchanged) |
| Double-click a node | Toggle expansion in Focus Mode (sky-blue ring) |
| Hover a node | Its connections are highlighted and a tooltip appears |

The hover tooltip shows the kind (e.g. `[Class]`, always in English), the label, the internal URI, connection counts (`In n / Out m`), SHACL severity if any, and a reminder of the click/double-click/drag actions. Some tooltip lines are in Korean even in English mode in the current version; the numbers are still readable.

There is no right-click menu in the graph (or anywhere in Darkstar v0.3.1). Everything is left-click, drag, double-click, and the toolbar.

## Finding a path between two entities

![Pathfinding result highlighted in pink](https://raw.githubusercontent.com/tsarkr/darkstar/main/wiki/images/en/24-graph-pathfind.png)

Pathfind answers "how are these two entities connected?" with the shortest chain of relations.

1. Click **🧭 Pathfind** in the toolbar. A bar appears with **Start(A):** and **End(B):** fields.
2. Type each endpoint as a name, label, or IRI — for example `YuGwansun` and `Cheondogyo`. You can also select an entity first and click the **📍** button next to a field to fill it with the current selection.
3. Leave **Directed** unchecked for a first try (edges may be traversed either way), and decide whether `rdf:type` edges count with the **rdf:type** checkbox.
4. Click **🔍 Find Shortest Path**.
5. On success, the path is highlighted in pink (nodes get pink rings, edges become thick pink lines) and a summary such as `🧭 2 hops: YuGwansun ➡ … ➡ Cheondogyo` is shown. Check **Isolate** ("path only") to hide everything except the path — handy before taking a screenshot.
6. Click **✖ Clear** to remove the highlight. Note that Clear does not uncheck Isolate; uncheck it yourself if the graph still looks empty.

How endpoints are interpreted: internal representation, `<full IRI>`, full IRI, an exact label or local name, or — as a last resort — a partial substring, in which case the **first candidate found** is used in the current version. If the path starts somewhere unexpected, type a more exact label or the full local name.

Search scope: the whole ontology is searched (breadth-first), following asserted and imported edges always, and inferred edges only when the **Inferred** filter is checked. Literal nodes and RDF lists are not traversed.

If no path is found, the error message suggests the two usual fixes, and they are worth trying in order:

1. Uncheck **Directed** — many connections only exist in the opposite direction (for example, `employs` points from the company to the person, while `worksAt` points back).
2. Check the **rdf:type** option — sometimes two individuals are only connected through their shared class.

A richer example needs the CSV import first (see [Data Quality and IO](Data-Quality-and-IO)): after importing `showcase_people.csv`, paths such as `P103 → SonByeonghui → Cheondogyo` and `P102 → P101 → Sinminhoe` become findable.

## Exporting the graph

![Graph export menu](https://raw.githubusercontent.com/tsarkr/darkstar/main/wiki/images/en/25-graph-export-menu.png)

There are four ways to get the picture out:

1. **📷 Screenshot (PNG)** — saves the canvas exactly as drawn to `graph_capture.png`. Best for slides and documents.
2. **📤 Export → 🎨 SVG Vector (.svg)** — a scalable vector image, default file name `ontology_graph.svg`. Inferred edges are dashed in SVG. Best for print and for editing in a vector tool.
3. **📤 Export → 🕸 GraphML (.graphml)** — for graph tools such as Gephi or yEd.
4. **📤 Export → 🧬 Cytoscape JSON (.json)** — default file name `ontology_cytoscape.json`, for Cytoscape.

Before exporting, set up the view you actually want:

1. Select the central entity and set Focus Mode depth.
2. Choose filters (for example, turn **Inferred** off if you only want stated facts).
3. Pick a layout, drag any badly placed nodes, and click **⛶** Fit.
4. Then export.

Important caveats in the current version:

- Export contains **only the currently visible, filtered/focused subgraph** — not the whole ontology. If a node is filtered out, it is not in the file.
- Edge predicates are stored as **labels only, without their IRIs**, and node IDs may be internal representations. Treat GraphML/Cytoscape exports as visualization data, not as a round-trippable copy of your ontology. To share the ontology itself, save/export the RDF file instead — see [Data Quality and IO](Data-Quality-and-IO).
- If writing the file fails, **no error is shown**. After exporting, check that the file exists and is non-empty before relying on it.

## Large ontologies: limits to know

- Focus Mode: at most 300 nodes shown, with a "show 300 more" button.
- Whole-graph mode (Focus Mode off): at most 500 edges drawn; extras are silently omitted and imported edges are excluded. In the current version there is no on-canvas notice when edges are dropped, so a whole-graph picture of a big ontology can look deceptively complete. Prefer Focus Mode.
- More than 150 visible nodes triggers the Korean warning with filter suggestion buttons described above.
- Labels hide below zoom thresholds (edge 0.55 / node 0.45 / inner letter 0.75), which keeps big pictures readable but can look like missing data.

## Common beginner confusions

- **"The canvas is empty and asks me to select something."** Focus Mode is on and nothing is selected. Click an entity in any list tab.
- **"Some arrows are green."** Those are inferred edges. Uncheck **Inferred** to see only stated facts, or read [Reasoning and Rules](Reasoning-and-Rules).
- **"Labels disappeared."** You zoomed out below the label thresholds. Zoom in or click ⛶ Fit.
- **"The ⟲ button did not re-run reasoning."** Correct in the current version; it only refreshes the drawing. Use the Reasoner menu.
- **"My export is missing nodes."** Export is the visible subgraph only. Widen filters/depth, or export the RDF file for the full ontology.
- **"Pathfind connected the wrong person."** A partial name matched the first candidate. Type the exact label or local name, or use 📍 with a selection.
- **"I cannot hide the green literal nodes."** There is no literal filter checkbox in the current version. Reduce expansion depth or use Isolate after pathfinding.

## See also

- [Home](Home) · [Getting Started](Getting-Started) · [Menus](Menus)
- [Workspace Tabs](Workspace-Tabs) — selecting and editing the same entities
- [Reasoning and Rules](Reasoning-and-Rules) — why some edges are green
- [Queries](Queries) · [Data Quality and IO](Data-Quality-and-IO) · [Plugins, Settings and Help](Plugins-Settings-and-Help)
