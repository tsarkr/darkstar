> 🇰🇷 [한국어로 보기](KO-Home)

# Darkstar Wiki

**Darkstar** is a desktop ontology editor for building, exploring, and checking OWL/RDF ontologies. It combines a class/property/individual workspace, a visual graph, an OWL 2 RL reasoner with explanations, SPARQL and DL queries, SHACL validation, SWRL-style custom rules, CSV/TSV import, and a semantic diff — in one window, with an English/Korean interface.

> This wiki describes **Darkstar v0.3.1**. Screenshots were taken with the bundled sample ontology `samples/darkstar_showcase.ttl` (a small ontology about the 1919 March 1st Movement), so you can follow every example yourself.

![Graph View in focus mode](https://raw.githubusercontent.com/tsarkr/darkstar/main/wiki/images/en/21-graph-focus.png)
*Graph View focused on one individual, with inferred relations shown in green.*

## Get Darkstar

- ⬇️ **Download:** [GitHub Releases](https://github.com/tsarkr/darkstar/releases) — macOS (`Darkstar.app` zip), Windows (zip), Linux (tar.gz)
- 🌐 **Homepage:** [tsar.kr/darkstar](https://tsar.kr/darkstar/)
- 💻 **Source code:** [github.com/tsarkr/darkstar](https://github.com/tsarkr/darkstar)

New here? Start with [Getting Started](Getting-Started): install, first launch, and opening the sample file take about five minutes.

## What you can do with Darkstar

- **Edit an ontology visually** — class, object property, and data property hierarchies on the left; individuals below the center; a Property Editor on the right for labels, annotations, axioms (Manchester syntax), and assertions. See [Workspace Tabs](Workspace-Tabs).
- **See it as a graph** — six layout algorithms, focus mode around a selected entity, filters for individuals/schema/inferred facts, shortest-path finding, and export to SVG, GraphML, Cytoscape JSON, or PNG. See [Graph View](Graph-View).
- **Reason and ask "why?"** — OWL 2 RL reasoning runs automatically as you edit; every inferred fact can open an Explanation window showing the justification axioms and derivation steps. Custom SWRL-style rules run together with the built-in rules. See [Reasoning and Rules](Reasoning-and-Rules).
- **Query your data** — SPARQL SELECT/ASK/CONSTRUCT/DESCRIBE and SPARQL Update with a Dry Run preview, plus DL Query in Manchester syntax (`worksAt some Organization`). See [Queries](Queries).
- **Check data quality** — SHACL validation with severity filters and graph highlighting, CSV/TSV import with a mapping wizard, and a semantic Diff against the saved file, Git HEAD, or another file. See [Data Quality and IO](Data-Quality-and-IO).
- **Extend it** — built-in Entity Statistics and Health Checker plugins, external plugin loading, preferences (theme, UI scale, language, reasoner rule toggles), and the in-app help. See [Plugins, Settings and Help](Plugins-Settings-and-Help).
- **Work in common formats** — open Turtle, RDF/XML, OWL/XML, JSON-LD, and N-Triples (detected from file content); save in any of the five; export the inferred graph separately. `owl:imports` are followed for reasoning and browsing.

## Documentation

| Page | What it covers |
|---|---|
| [Getting Started](Getting-Started) | Install on macOS/Windows/Linux, first-launch language choice, opening the sample, main-window anatomy, global search, reading the status bar, file formats |
| [Menus](Menus) | Every item of the 9 top menus (File, Edit, View, Reasoner, Refactor, Tools, Window, Plugins, Help), with screenshots |
| [Workspace Tabs](Workspace-Tabs) | Classes, Object/Data Properties, Individuals, Property Editor, Source Editor, History |
| [Graph View](Graph-View) | Layouts, focus mode, filters, pathfinding, graph export |
| [Reasoning and Rules](Reasoning-and-Rules) | OWL 2 RL reasoning, explanations, inconsistency handling, custom SWRL rules |
| [Queries](Queries) | SPARQL (including Update with Dry Run) and DL Query |
| [Data Quality and IO](Data-Quality-and-IO) | SHACL validation, CSV/TSV import wizard, semantic Diff, imports |
| [Plugins, Settings and Help](Plugins-Settings-and-Help) | Built-in and external plugins, Preferences, Help windows, known limitations |

## 10-minute tour

With the sample files from the repository's `samples/` folder, you can try the whole program in order. The steps build on each other, so go 1 → 7.

1. **Reasoning & explanation** — Open `darkstar_showcase.ttl`. Reasoning runs automatically: check the status bar for the triple count and the green `● Consistent` badge. Select **SonByeonghui (손병희)** and look at the inferred types in the Property Editor; click the `?` next to an inferred fact to see *why* it was derived. ([Reasoning and Rules](Reasoning-and-Rules))
2. **Custom rules** — Open the Rules tab, load `showcase.swrl`, and apply. New facts such as `hasUncle`, `hasRelative`, `Adult`, and `YouthActivist` appear. ([Reasoning and Rules](Reasoning-and-Rules))
3. **SHACL validation** — In the SHACL tab, load `showcase.shacl.ttl`. Validation runs automatically and reports 3 intentional problems, highlighted in the graph. ([Data Quality and IO](Data-Quality-and-IO))
4. **Queries** — Try the DL Query `worksAt some Organization`, a SPARQL SELECT over `hasColleague`, and a SPARQL Update with Dry Run preview before applying. ([Queries](Queries))
5. **CSV import** — Run the CSV wizard on `showcase_people.csv` (set the base namespace, target class `Activist`, and split `role` on `;`). Four more people join the ontology and are classified by the rules from step 2. ([Data Quality and IO](Data-Quality-and-IO))
6. **Graph** — Use Pathfind to find the shortest path between two people, then export the current view as SVG. ([Graph View](Graph-View))
7. **Diff** — Save a copy, edit something, then compare against the saved file in the Diff tab and revert individual changes. ([Data Quality and IO](Data-Quality-and-IO))

## A note on honesty

This wiki documents Darkstar as it actually behaves in v0.3.1, including rough edges. Where something is not implemented yet — for example, there are no global keyboard shortcuts such as Ctrl+Z, and Edit → Cut/Copy/Paste are disabled — the page says so plainly under "in the current version" instead of pretending otherwise.
