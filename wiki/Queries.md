> 🌐 [한국어로 보기](KO-Queries)

# Queries: SPARQL and DL Query

Darkstar v0.3.1 has two query tabs:

- **SPARQL** — ask questions over triples with SELECT, ASK, CONSTRUCT, and DESCRIBE, and change data with SPARQL Update.
- **DL Query** — type a class expression in Manchester syntax (for example `Activist and age some xsd:integer[< 19]`) and see matching individuals and related classes. No SPARQL needed.

This page uses the bundled sample ontology `samples/darkstar_showcase.ttl` (1919 independence movement). Open it first (**File → Open...**); reasoning runs automatically when the file opens. If the SPARQL or DL Query tab is not visible, open it from the **Window** menu. See [Getting-Started](Getting-Started) and [Menus](Menus).

> ⚠ **Prefix warning — read this first.** In the sample file, `ex:` means `http://darkstar.io/demo#`. But the built-in examples in the SPARQL, SHACL, and Rules tabs use `ex:` for `http://example.org/`. If you copy a built-in example and run it against the sample, it will match nothing until you fix the prefix line. Every query on this page already uses the sample's namespace.

The prefixes `rdf:`, `rdfs:`, `owl:`, `xsd:`, and `sh:` work without declaring them. Any other prefix, including `ex:`, must be declared with a `PREFIX` line.

---

## 1. The SPARQL tab at a glance

| Control | What it does |
|---|---|
| **Examples** combo | Loads one of 7 built-in example queries into the editor. Selecting an example **replaces the editor contents immediately, with no confirmation**, and does not run it. Copy your own query somewhere safe before picking an example. |
| **Include inferences** checkbox (on by default) | When on, queries also match inferred triples (for example, Yu Gwan-sun being a `Person`, which is inferred from `Activist ⊑ Person`). When off, only asserted triples are matched. |
| **▶ Run (⌘/Ctrl+Enter)** | Runs a SELECT / ASK / CONSTRUCT / DESCRIBE query. |
| **⚡ UPDATE** badge + **🔍 Dry Run** | Appear when the editor contains an Update statement. Dry Run previews the change without applying it (see §6). |
| **⚡ Execute Update (⌘/Ctrl+Enter)** | Applies an Update **immediately, with no confirmation dialog**. Always Dry Run first. |

Limits: results are capped at **10,000 rows** and queries time out after **30 seconds**. If results are truncated, a warning line appears above the results.

![SPARQL SELECT results in Darkstar](https://raw.githubusercontent.com/tsarkr/darkstar/main/wiki/images/en/26-sparql-select.png)
*The SPARQL tab after running a SELECT query against the sample ontology.*

---

## 2. SELECT: get a table of answers

SELECT returns rows of variable bindings, shown as a table.

1. Open the **SPARQL** tab.
2. Paste the query below into the editor.
3. Leave **Include inferences** checked.
4. Click **▶ Run** (or press ⌘/Ctrl+Enter while the editor has focus).

```sparql
PREFIX ex: <http://darkstar.io/demo#>
PREFIX rdfs: <http://www.w3.org/2000/01/rdf-schema#>

SELECT ?person ?label ?age WHERE {
  ?person a ex:Activist ;
          rdfs:label ?label ;
          ex:age ?age .
  FILTER(LANG(?label) = "ko")
}
ORDER BY ?age
```

You should see Yu Gwan-sun (유관순, age 17) and Son Byeong-hui (손병희, age 58). Kim Rickshaw is also an Activist but has no `ex:age` in the asserted data, so he does not appear — every pattern in the `WHERE` block must match.

Things you can do with the result table:

- **Click an IRI cell** to select that entity; the Graph View and Property Editor follow the selection. The tab does not switch automatically.
- **Hover an IRI cell** to see the full IRI.
- The header line shows the row count and elapsed time, e.g. `2 rows · 3ms`.

### Try the inference toggle

Run this query twice — once with **Include inferences** on, once off:

```sparql
PREFIX ex: <http://darkstar.io/demo#>

SELECT ?person WHERE {
  ?person a ex:Person .
}
```

With inferences on, you also get people who are only *inferred* to be a `Person` (Activists and Laborers, via subclass reasoning). With it off, only individuals explicitly typed `ex:Person` appear. This toggle is the first thing to check when a query "should" return more rows. See [Reasoning-and-Rules](Reasoning-and-Rules).

### A query that only works with inference

The sample defines `ex:hasColleague` with a property chain (`worksAt ∘ employs`), so colleague links exist only as inferred triples:

```sparql
PREFIX ex: <http://darkstar.io/demo#>
PREFIX rdfs: <http://www.w3.org/2000/01/rdf-schema#>

SELECT ?a ?b WHERE {
  ?a ex:hasColleague ?b .
}
```

With **Include inferences** on, Kim Rickshaw `hasColleague` Lee Chul-soo appears. Turn the toggle off and the result is empty — that is expected, not a bug.

---

## 3. ASK: yes or no

ASK returns a single large `true` or `false`.

```sparql
PREFIX ex: <http://darkstar.io/demo#>

ASK {
  ex:SonByeonghui ex:founded ex:Cheondogyo .
}
```

This returns `true`. ASK is handy for quick checks before writing a bigger query or an Update.

---

## 4. CONSTRUCT and DESCRIBE: get a subgraph

CONSTRUCT builds a new set of triples from a template; DESCRIBE returns triples about a resource. Both show a result you can view two ways:

- **🕸 Subgraph** — a mini graph canvas. Drag to pan, scroll to zoom (0.2–3.5), **⛶ Fit** fits everything, **⟲ Relayout** re-runs the layout. Click a node to select it; double-click to focus it in the main [Graph-View](Graph-View). Only the first **300 triples** are drawn, with a warning if there are more.
- **📋 Table** — the same triples as `subject / predicate / object` rows.

Two buttons act on the whole result graph:

- **➕ Merge into Ontology** — adds the result triples to your ontology. Only triples that are actually new are added, and a status message reports what happened. This changes your working copy; save the file yourself afterwards.
- **💾 Export Turtle (.ttl)** — saves the result as a Turtle file (default name `constructed_subgraph.ttl`) without touching your ontology.

Example — build the class hierarchy as a subgraph:

```sparql
PREFIX ex: <http://darkstar.io/demo#>
PREFIX rdfs: <http://www.w3.org/2000/01/rdf-schema#>

CONSTRUCT { ?sub rdfs:subClassOf ?super }
WHERE     { ?sub rdfs:subClassOf ?super }
```

Example — everything directly connected to Son Byeong-hui:

```sparql
PREFIX ex: <http://darkstar.io/demo#>

DESCRIBE ex:SonByeonghui
```

![CONSTRUCT result shown as a subgraph](https://raw.githubusercontent.com/tsarkr/darkstar/main/wiki/images/en/28-sparql-construct.png)
*A CONSTRUCT result in the subgraph view, with Merge and Export Turtle buttons.*

> ⚠ Merging a CONSTRUCT result that was computed **with inferences on** writes inferred triples into your file as asserted triples. That is sometimes what you want (materializing results), but it can surprise you later. If you only want to share the result, use **Export Turtle** instead. To export the whole inferred graph, see [Data-Quality-and-IO](Data-Quality-and-IO).

---

## 5. Exporting results: CSV, JSON, TSV

Above every result there are three export controls:

| Button | Output |
|---|---|
| **📋 Copy TSV** | Copies the result to the clipboard as tab-separated values — paste straight into a spreadsheet. |
| **💾 Export CSV** | Saves a CSV file (default `sparql_results.csv`). |
| **💾 Export JSON** | Saves SPARQL JSON results (default `sparql_results.srj.json`). |

⚠ There is **no success/failure feedback** after saving. If you are not sure the file was written, check the folder you chose. Exports contain what is shown, so the 10,000-row cap applies to them too.

---

## 6. SPARQL Update: change data safely with Dry Run

Update statements (`INSERT DATA`, `DELETE/INSERT ... WHERE`, etc.) modify the ontology in memory. The tab detects them automatically: a yellow **⚡ UPDATE** badge appears, the run button becomes **⚡ Execute Update**, and a **🔍 Dry Run** button shows up.

> ⚠ **Execute Update applies immediately — there is no confirmation dialog.** Make Dry Run a habit: preview first, then apply from the preview.

### Step by step

1. Paste an Update into the editor (example below).
2. Click **🔍 Dry Run**. Nothing is changed yet. A preview line appears: `🔍 Preview (not applied): +N to add · -M to delete`, with a table of the exact triples (`− DELETE` rows first, then `+ INSERT`).
3. Read the table. If it is what you intended, click **✅ Apply Changes** in the preview. (Clicking **⚡ Execute Update** instead also works, but skips the safety net.)
4. After applying, the result line shows `✅ Applied: +N added · -M deleted` and an **↩ Undo** button.
5. To take it back, click **↩ Undo**, or use **Edit → Undo** / the History tab. One Update is one history step.
6. The change is in memory only — **File → Save** writes it to disk.

![SPARQL Update Dry Run preview](https://raw.githubusercontent.com/tsarkr/darkstar/main/wiki/images/en/27-sparql-update-dryrun.png)
*Dry Run preview: the triples that would be added and deleted, before anything is applied.*

### Example 1: add a link

Son Byeong-hui already `knows` Yu Gwan-sun in the sample; add the reverse link:

```sparql
PREFIX ex: <http://darkstar.io/demo#>

INSERT DATA {
  ex:YuGwansun ex:knows ex:SonByeonghui .
}
```

Dry Run should show `+1 to add · -0 to delete`. Apply it, then check Yu Gwan-sun in the Property Editor — and try **↩ Undo** to remove it again.

### Example 2: fix bad data with DELETE/INSERT WHERE

The sample deliberately contains a broken record with `ex:age -3`. Fix negative ages:

```sparql
PREFIX ex: <http://darkstar.io/demo#>

DELETE { ?person ex:age ?age }
INSERT { ?person ex:age 30 }
WHERE  { ?person ex:age ?age . FILTER(?age < 0) }
```

Dry Run shows one `− DELETE` (age -3) and one `+ INSERT` (age 30). This is the same fix the sample walkthrough uses; afterwards the SHACL violations drop (see [Data-Quality-and-IO](Data-Quality-and-IO)). Undo restores -3.

### Update rules and limits

- **Only asserted triples can be deleted.** Inferred triples and triples from `owl:imports` are excluded from deletion, and the preview tells you when that happens. To remove an inferred fact, delete the asserted axioms it comes from.
- The `WHERE` matching follows the **Include inferences** toggle, so a pattern can match through inferred triples while only asserted triples are deleted.
- ⚠ If you edit the query or the ontology after a Dry Run, the preview is **not automatically invalidated**. Re-run Dry Run before applying so the preview matches reality.
- ⚠ Completion messages may mention ⌘/Ctrl+Z, but v0.3.1 has **no global undo shortcut**. Use the **↩ Undo** button, **Edit → Undo**, or the History tab. See [Plugins-Settings-and-Help](Plugins-Settings-and-Help) for the full shortcut list.

---

## 7. The built-in examples

The **Examples** combo contains 7 ready-made queries (names shown in English and Korean):

1. Count individuals per class (this is also the editor's initial content)
2. Find by label (searches for `강명하`)
3. Class hierarchy CONSTRUCT
4. CONSTRUCT around an individual
5. INSERT DATA (`ex:SamplePerson`)
6. DELETE/INSERT WHERE refactoring
7. Find individuals without a label

Use them as templates: pick one, then edit. Remember the two warnings from §1: picking an example **overwrites the editor with no confirmation**, and the examples' `ex:` is `http://example.org/`, **not** the sample's `http://darkstar.io/demo#`. Change the `PREFIX ex:` line before running against the sample, or the query will silently return nothing.

---

## 8. Copy-and-run sample queries

All of these work against `darkstar_showcase.ttl` as-is.

Who founded an organization?

```sparql
PREFIX ex: <http://darkstar.io/demo#>
PREFIX rdfs: <http://www.w3.org/2000/01/rdf-schema#>

SELECT ?person ?org WHERE {
  ?person ex:founded ?org .
}
```

Everyone with a registration number, sorted:

```sparql
PREFIX ex: <http://darkstar.io/demo#>

SELECT ?person ?number WHERE {
  ?person ex:registrationNumber ?number .
}
ORDER BY ?number
```

Organizations and their transitive parent organizations (needs **Include inferences** on, because `ex:partOf` is transitive):

```sparql
PREFIX ex: <http://darkstar.io/demo#>

SELECT ?org ?parent WHERE {
  ?org ex:partOf ?parent .
}
```

People with no Korean label (data-quality check; compare with SHACL in [Data-Quality-and-IO](Data-Quality-and-IO)):

```sparql
PREFIX ex: <http://darkstar.io/demo#>
PREFIX rdfs: <http://www.w3.org/2000/01/rdf-schema#>

SELECT ?person WHERE {
  ?person a ex:Person .
  FILTER NOT EXISTS { ?person rdfs:label ?label . FILTER(LANG(?label) = "ko") }
}
```

---

## 9. DL Query: class expressions without SPARQL

The **DL Query** tab answers questions like "which individuals are Activists younger than 19?" by evaluating a Manchester-syntax class expression against the ontology (inferences included; there is no toggle to turn them off here).

### How to run one

1. Open the **DL Query** tab (Window menu if hidden).
2. Type an expression in the one-line input, e.g. `ex:Activist`.
3. Choose which result sections to show with the checkboxes: **Instances**, **Superclasses**, **Equivalent**, **Subclasses** (all on by default).
4. Click **▶ Execute** or press Enter.
5. Results appear as collapsible sections — Superclasses, Equivalent, Subclasses, then Instances — each with a count. Click any item to select that entity.

The `ⓘ` icon next to the tab title shows a syntax cheat sheet on hover (⚠ in v0.3.1 that help text is Korean-only, even in English mode). There is no export and no built-in example list in this tab.

![DL Query results](https://raw.githubusercontent.com/tsarkr/darkstar/main/wiki/images/en/29-dl-query.png)
*DL Query for `ex:Activist`, showing superclasses, subclasses, and instances.*

### Manchester syntax cheat sheet

| Pattern | Meaning | Sample example |
|---|---|---|
| `A and B` | intersection (both) | `ex:Activist and ex:Laborer` |
| `A or B` | union (either) | `ex:Activist or ex:Laborer` |
| `not A` | complement | `ex:Person and not ex:Activist` |
| `A that ...` | like `and`, for restrictions | `ex:Person that ex:worksAt some ex:Organization` |
| `( ... )` | grouping | `(ex:Activist or ex:Laborer) and ex:Person` |
| `{a, b}` | enumeration of individuals | `{ex:SonByeonghui, ex:YuGwansun}` |
| `p some C` | at least one `p` value in `C` | `ex:founded some ex:Organization` |
| `p only C` | all `p` values in `C` | `ex:memberOf only ex:Organization` |
| `p value a` | `p` has the specific value `a` | `ex:memberOf value ex:Sinminhoe` |
| `p min n C` / `p max n C` / `p exactly n C` | cardinality | `ex:knows min 1 ex:Person` |
| `inverse p some C` | follow `p` backwards | `inverse ex:hasParent some ex:Person` |
| `p Self` | `p` relates the individual to itself | `ex:knows Self` |
| `p some xsd:integer[>= 1900, < 1946]` | datatype range facet | `ex:age some xsd:integer[< 19]` |

Names can be written as a local name (`Activist`), a prefixed name (`ex:Activist`, `crm:E5_Event`), a full IRI in angle brackets (`<http://darkstar.io/demo#Activist>`), or a quoted label (`'독립운동가'`).

### Examples with expected results (sample ontology)

| Expression | Instances you should get |
|---|---|
| `ex:Activist` | Son Byeong-hui, Yu Gwan-sun, Kim Rickshaw; Superclasses include `Person`, Subclasses include `YouthActivist` |
| `ex:worksAt some ex:Organization` | Kim Rickshaw, Kim Amugae (via `owl:sameAs` merging), Lee Chul-soo (via inverse `employs`), UnnamedLaborer |
| `ex:Activist and ex:age some xsd:integer[< 19]` | Yu Gwan-sun (17) |
| `ex:founded some ex:Organization` | Son Byeong-hui — the same condition that makes him an inferred `Founder` |

### ⚠ Closed-world caution

Darkstar's DL Query evaluates expressions over the triples it has (asserted + inferred). For `not`, `only`, `max`, and `exactly`, "no value found" is treated as "no value exists" — a **closed-world** reading. A full OWL DL reasoner (such as HermiT in Protégé) uses open-world semantics and can give different answers for those constructs. The tab shows a warning about this; treat `not`/`only`/`max`/`exactly` results as "true in the current data", not as logical entailments.

One more limit: for a **composite expression** (anything more complex than a named class), Instances are computed, but Superclasses / Equivalent / Subclasses show a note that they need an OWL DL reasoner and are not supported. Query a named class like `ex:Activist` when you want the hierarchy sections.

---

## 10. Troubleshooting

- **Empty result, no error.** Check the `ex:` prefix first (built-in examples use `http://example.org/`), then the **Include inferences** toggle, then whether every pattern in `WHERE` can match (a missing property, like Kim Rickshaw's age, removes the whole row).
- **Update deleted fewer triples than expected.** Inferred and imported triples cannot be deleted; the preview says so. Delete the asserted source axioms instead.
- **⌘/Ctrl+Enter does nothing.** The shortcut only works while the query editor has focus. Click into the editor first.
- **Result looks cut off.** The 10,000-row cap and 30-second timeout apply; add `LIMIT`, filters, or narrower patterns.

Related pages: [Home](Home) · [Getting-Started](Getting-Started) · [Menus](Menus) · [Workspace-Tabs](Workspace-Tabs) · [Graph-View](Graph-View) · [Reasoning-and-Rules](Reasoning-and-Rules) · [Data-Quality-and-IO](Data-Quality-and-IO)
