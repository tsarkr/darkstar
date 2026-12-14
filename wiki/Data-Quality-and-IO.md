> 🌐 [한국어로 보기](KO-Data-Quality-and-IO)

# Data Quality and Import/Export

This page covers four things in Darkstar v0.3.1: validating data with **SHACL**, reviewing changes with **Semantic Diff**, importing spreadsheets with the **CSV/TSV wizard**, and moving data in and out (**owl:imports**, inferred-graph export, and the file-format table).

Examples use the bundled samples: `samples/darkstar_showcase.ttl`, `samples/showcase.shacl.ttl`, and `samples/showcase_people.csv`. Open the showcase ontology first (**File → Open...**).

> ⚠ The built-in examples in the SHACL tab use `ex:` = `http://example.org/`, while the sample ontology uses `ex:` = `http://darkstar.io/demo#`. Fix the prefix line before running a built-in example against the sample, or nothing will match. The same warning applies to SPARQL and Rules examples — see [Queries](Queries).

---

## 1. SHACL validation

SHACL shapes describe what good data looks like ("every Person must have a label", "age must be between 0 and 130"). The **SHACL** tab checks your ontology against shapes and lists every violation. Open it from **Tools → 🛡 SHACL** or the **Window** menu.

### Toolbar

| Control | What it does |
|---|---|
| **📝 Shapes Editor** | Shows/hides the shapes editor (shown by default). |
| **Examples** combo | Loads one of 4 built-in shape examples into the editor. ⚠ Selecting one **replaces the editor contents with no confirmation** and does not validate automatically. |
| **✨ Generate from Schema** | Builds starter shapes from your classes, domains, ranges, and functional properties. ⚠ Also replaces the editor contents with no confirmation. |
| **📂 Load** | Loads a shapes file (`.ttl`, `.shacl`, `.rdf`, `.owl`, `.nt`) and **validates automatically** right after loading. |
| **💾 Save** | Saves the editor contents as shapes (default `shapes.shacl.ttl`). |
| **Inferred** checkbox (on) | Validate inferred triples too, not just asserted ones. |
| **Ontology Shapes** checkbox (on) | Also use shapes that are already inside the ontology itself. |
| **▶ Validate (⌘/Ctrl+Enter)** | Runs validation. The shortcut works while the editor has focus. |

### Step by step with the sample

1. Open `darkstar_showcase.ttl`.
2. Open the **SHACL** tab (**Tools → 🛡 SHACL**).
3. Click **📂 Load** and choose `samples/showcase.shacl.ttl`. Validation runs automatically.
4. Read the banner: **❌ Non-conformant**, with the number of active shapes, validated nodes, and elapsed time.
5. Look at the result table. The sample has exactly **3 planted problems**:

| # | Severity | Focus node | Path | Problem |
|---|---|---|---|---|
| 1 | 🔴 Violation | `ex:BrokenRecord` | `ex:age` | Age is `-3`, below the allowed minimum 0 |
| 2 | 🔴 Violation | `ex:BrokenRecord` | `ex:registrationNumber` | `"ABC"` does not match the pattern `^[0-9]{4}-[0-9]{3}$` (YYYY-NNN) |
| 3 | 🟡 Warning | `ex:UnnamedLaborer` | `rdfs:label` | No label (the shape sets `sh:severity sh:Warning` for missing labels) |

![SHACL validation results for the sample](https://raw.githubusercontent.com/tsarkr/darkstar/main/wiki/images/en/30-shacl.png)
*The SHACL tab after loading `showcase.shacl.ttl`: non-conformant banner, severity filters, and the 3 planted issues.*

The shapes that catch these are worth reading — this is the core of `showcase.shacl.ttl`:

```turtle
@prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .
@prefix xsd:  <http://www.w3.org/2001/XMLSchema#> .
@prefix sh:   <http://www.w3.org/ns/shacl#> .
@prefix ex:   <http://darkstar.io/demo#> .

ex:PersonShape a sh:NodeShape ;
    sh:targetClass ex:Person ;          # includes inferred Persons (Activist, Laborer…)
    sh:property [
        sh:path rdfs:label ;
        sh:minCount 1 ;
        sh:severity sh:Warning ;
        sh:message "인물에 rdfs:label 이 없습니다 (Missing label)"
    ] ;
    sh:property [
        sh:path ex:age ;
        sh:maxCount 1 ;
        sh:datatype xsd:integer ;
        sh:minInclusive 0 ;
        sh:maxInclusive 130
    ] ;
    sh:property [
        sh:path ex:registrationNumber ;
        sh:minCount 1 ;
        sh:pattern "^[0-9]{4}-[0-9]{3}$" ;
        sh:message "등록번호 형식은 YYYY-NNN 이어야 합니다"
    ] .
```

Note `sh:targetClass ex:Person` also covers *inferred* Persons (Activists, Laborers) because **Inferred** is on. Turn it off and only explicitly typed Persons are checked — `ex:UnnamedLaborer` (a Laborer) would drop out of the results.

### Reading and filtering results

- **Severity filter checkboxes** — `🔴 Violations: N`, `🟡 Warnings: N`, `🔵 Infos: N`. Uncheck a severity to hide those rows.
- **Text filter** — type to filter rows by text (`Filter results...`).
- **Table columns** — Severity / Focus Node / Path / Value / Constraint / Shape / Message.
- **🎯 button** — jumps to the node in the [Graph-View](Graph-View) and focuses it. Clicking a label only selects the entity. Value and Shape IRIs are clickable too.
- Problem nodes get a **severity ring** in the graph (red/orange/blue). **🧹 Clear Highlights** removes the rings.
- Zero results shows a congratulatory message instead of a table. If your *filters* hide everything, you just get an empty table — check the severity checkboxes.

### Exporting the report

- **📋 Copy TSV** copies the results as tab-separated values for a spreadsheet.
- **📄 Export Report (.ttl)** saves a standard W3C `sh:ValidationReport` Turtle file (default `validation_report.ttl`) that other SHACL tools can read.

⚠ The exported report always contains the **full report**, ignoring your on-screen severity/text filters. What you filtered out is still in the file.

### Fixing the sample and re-validating

1. In the **SPARQL** tab, run the age fix from [Queries](Queries) §6 (Dry Run first): negative ages become 30. One violation disappears.
2. Select `ex:UnnamedLaborer` and give it a label in the Property Editor. The warning disappears.
3. Click **▶ Validate** again. Only the registration-number pattern violation remains — fix `"ABC"` to something like `"1919-100"` and the banner turns **✅ Conforms**.

### Built-in examples and auto-generation

The **Examples** combo has 4 shape sets: required label; cardinality + datatype + regex; closed shape & `sh:in`; property paths & `sh:or`. They are good templates — but remember their `ex:` is `http://example.org/`, and picking one overwrites the editor without asking.

No shapes yet? **✨ Generate from Schema** drafts shapes from your classes, property domains/ranges, and functional properties. Treat the output as a starting template to edit, not as finished rules, and save it with **💾 Save** before experimenting further (generation overwrites the editor).

Supported constraint families include SHACL Core: cardinality, datatype, value ranges, `sh:pattern`, `sh:in`, `sh:closed`, `sh:and`/`or`/`not`/`xone`, qualified shapes, and complex property paths.

---

## 2. Semantic Diff: what changed?

The **Diff** tab (internal title **🔀 Semantic Diff**) compares your current working copy against a baseline and lists axiom-level changes — added and removed triples, classified and individually reversible. Open it from **Tools → 🔀 Diff** or the **Window** menu. Because the comparison is semantic, blank-node structures (like class restrictions) are normalized: merely re-saving a file produces **zero** diffs.

### Choose a baseline

| Button | Baseline |
|---|---|
| **💾 vs Saved File** | The file on disk, as last saved. The classic "what have I changed since saving?" |
| **🌿 vs Git HEAD** | The version committed in Git. Only enabled when the open file is in a Git repository. |
| **📂 vs External File...** | Any other file you pick (`.ttl`, `.owl`, `.rdf`, `.xml`, `.nt`, `.n3`). |

After choosing, **🔄 Refresh** re-runs the comparison. The **🧠 Compare Inferences** checkbox (on by default) also compares the inferred consequences of your changes; toggling it re-runs the comparison automatically.

### Try it with the sample

1. Open `darkstar_showcase.ttl` and save a copy you can edit (**File → Save As...**).
2. Change something small — for example delete the `ex:Founder` equivalent-class restriction, or change Yu Gwan-sun's age from 17 to 18.
3. Open the **Diff** tab and click **💾 vs Saved File**.
4. The header reads `baseline ➡ current working copy`, with elapsed time, an entity summary (`Classes +N/-M · Props … · Indivs …`), and a warning if consistency changed.
5. With **🧠 Compare Inferences** on, you also see knock-on effects — e.g. removing the Founder restriction makes "Son Byeong-hui a Founder" show up as a removed inference.

![Semantic Diff with added and removed rows](https://raw.githubusercontent.com/tsarkr/darkstar/main/wiki/images/en/32-diff.png)
*Semantic Diff: added (`+ ADD`) and removed (`− DEL`) axioms with per-row actions.*

### Filtering and per-row actions

- Filter checkboxes: **🟢 + Added: N**, **🔴 − Removed: N**, plus four category filters (Schema / Individual / Annotation / Inferred) and a text filter (`Filter diff...`).
- Columns: Change / Category / Subject / Predicate / Object·Expression / Action. Rows are marked `+ ADD` or `− DEL`.
- **🎯** focuses the entity in the graph; clicking a label selects it. Manchester-expression objects are shown in yellow monospace and are not clickable.
- **↩ Revert** (on an added axiom) removes it again. **➕ Restore** (on a removed axiom) brings it back. No confirmation dialog — but every action is undoable via **Edit → Undo** / History.
- **📥 Merge All Missing (N)** restores *all* removed axioms at once, as one undoable batch. It only appears when there are removed axioms.
- Inferred rows: an added inference has a **🔍 Explain** button showing its derivation. A removed inference cannot be restored directly — restore the asserted axiom that caused it, and the inference comes back with re-reasoning.
- If nothing differs, you get: `✨ The two ontologies are semantically identical…`

### Exporting the diff

- **📋 Copy Markdown** copies a Markdown report to the clipboard — handy for a commit message or review note.
- **💾 Export .md** saves it (default `ontology_diff.md`).

⚠ Both exports contain the **full report**, regardless of your on-screen filters.

---

## 3. CSV/TSV import wizard

**File → 📊 Import CSV/TSV to RDF...** (also in the **Tools** menu) opens the mapping wizard, which turns spreadsheet rows into individuals. The wizard opens with a small built-in sample already loaded (3 rows: Son Byeong-hui, Yu Gwan-sun, Ahn Chang-ho), so you can click Import immediately to see how it works — or load your own file. **🧪 Load Sample** reloads that built-in sample at any time.

### Step by step

1. **Open a file** — **📂 Open CSV/TSV File...** (`.csv`, `.tsv`, `.txt`). Files must be **UTF-8**; other encodings fail to load with an error message.
2. **Delimiter and header** — Comma / Tab / Semicolon (auto-detected), and **Header row** (on by default).
3. **Base Namespace** — the IRI prefix for new individuals (default `http://example.org/data/`). **Target Class** — the class each row becomes (default `Person`; use the **Pick** combo to choose an existing class).
4. **Subject ID Column** — which column becomes the individual IRI, or `<Auto Row Number: row_1…>`. **ID Prefix / Schema** and **Declare Schema** (also create class/property declarations) are optional refinements.
5. **Column → RDF Property Mappings** — one row per column: **Use** checkbox, column name, a sample value from row 1, the **Predicate** (editable), the **Target Type** (`xsd:string`, `Lang String (@lang)`, `xsd:integer`, `xsd:decimal`, `xsd:boolean`, `xsd:date`, or `Object IRI` for a reference to another individual), and **Lang/Split** (a language tag for Lang String, and/or a `split:` delimiter for multi-value cells).
6. **Preview** — **🔍 Preview Generated RDF Triples (First 3 Rows)** shows the Turtle that will be generated (first 3 rows, up to 14 lines). Check it before importing.
7. **Import** — **🚀 Import into Ontology (N rows · Undoable)** adds the triples, closes the wizard, and shows a completion message in the status bar. **Close** cancels.

Import adds triples to the current ontology in memory — it does not save the file. Duplicate triples are skipped and only new ones are counted. The whole import is **one history step**: undo it with **Edit → Undo** or the History tab. ⚠ There is no ⌘/Ctrl+Z shortcut in v0.3.1, even if a completion message mentions one.

> ⚠ **Order matters:** changing the delimiter or header setting re-infers the column mappings and **resets your manual mapping edits** (only Base Namespace and Target Class survive). So: settle delimiter/header first, *then* edit mappings.

### Worked example: `showcase_people.csv`

With `darkstar_showcase.ttl` open, load `samples/showcase_people.csv` in the wizard and set:

| Setting | Value |
|---|---|
| Base Namespace | `http://darkstar.io/demo#` |
| Target Class | `Activist` |
| `role` column → split delimiter | `;` |

The split delimiter is **not** automatic — you must type `;` in the `role` row's Lang/Split field after loading. The rest is auto-detected: `id` becomes the subject IRI (`P101`–`P104`), `name` becomes `rdfs:label`, `age` becomes `xsd:integer`, and `memberOf` / `knows` become Object IRIs (their cells already contain full IRIs like `http://darkstar.io/demo#Sinminhoe`).

![CSV import wizard with mappings](https://raw.githubusercontent.com/tsarkr/darkstar/main/wiki/images/en/33-csv-wizard.png)
*The CSV/TSV mapping wizard: column mappings, target types, and the Turtle preview.*

Click **🚀 Import into Ontology**. Four new Activists join the graph: Ahn Chang-ho (안창호), Kim Gu (김구, 백범 — the quoted field with a comma is parsed correctly), Lee Seung-hun (이승훈), and the unnamed student (무명 학생). If you previously loaded the sample SWRL rules ([Reasoning-and-Rules](Reasoning-and-Rules)), reasoning classifies Kim Gu, Ahn Chang-ho, and Lee Seung-hun as **Adult** and the 16-year-old student as **YouthActivist** immediately. Pathfinding examples like `P103 → SonByeonghui → Cheondogyo` now work in the [Graph-View](Graph-View).

---

## 4. owl:imports: ontologies that include other ontologies

If your file declares `owl:imports`, Darkstar loads the imported ontologies alongside it. The status bar shows `📦 imports N (+M triples)`, or in orange `⚠ imports F/N failed` if some could not be loaded. **Click that status-bar item** to open the **Imported ontologies** window. It also opens automatically after opening a file whose imports failed — a common reason a Protégé file looks "empty" is a failed import, so check here first.

![Imported ontologies window](https://raw.githubusercontent.com/tsarkr/darkstar/main/wiki/images/en/42-imports.png)
*The imports window: successful (`✔`) and failed (`✖`) imports with sources and errors.*

- The tree shows imports by depth: green `✔` + IRI + source and triple count for successes, red `✖` + error for failures.
- **Resolution order:** `catalog-v001.xml` next to the file → `file:` IRIs → a same-named file in the same folder → web download.
- **🔄 Reload imports** re-loads imports and re-runs reasoning — use it after fixing a path or adding the missing file.
- Imported axioms take part in reasoning and browsing (they appear in the Property Editor as read-only "Imported" axioms), but they are **not written into your file when you save**. Your file keeps only its own asserted triples plus the `owl:imports` declaration.

---

## 5. Exporting the inferred graph

**File → Export Inferred Graph...** writes asserted **plus** inferred triples to a separate file (default `inferred.ttl`). Use it to hand results to a tool that has no reasoner, or to inspect everything the reasoner derived.

- Your working file and recent-files list are **not** changed.
- ⚠ The exported file contains inferred triples as plain asserted triples. If you later open and edit it in Darkstar, those facts no longer update when the source axioms change. Keep the original as your source of truth.
- For a *partial* result (one query's worth), CONSTRUCT + **Export Turtle** in the SPARQL tab is usually better — see [Queries](Queries) §4.

Regular **Save** never includes inferred or imported triples: it writes only your asserted triples, in the format detected when the file was opened (see the table below).

---

## 6. File formats at a glance

### Opening

The format is detected from the **file contents first**, not just the extension. Supported: Turtle, N-Triples, RDF/XML, OWL/XML, JSON-LD, and N3 (read with the Turtle parser). The Open dialog filters for `.owl`, `.owx`, `.rdf`, `.xml`, `.ttl`, `.n3`, `.nt`, `.jsonld`, `.json`. Manchester syntax and OWL Functional syntax files are rejected with an explanatory error — convert them to Turtle or RDF/XML first (e.g. in Protégé).

### Saving

| Action | Format rule |
|---|---|
| **Save** | Overwrites in the **format detected when the file was opened** — even if the extension says otherwise. ⚠ Renaming `ontology.ttl` to `ontology.owl` does not change what Save writes. |
| **Save As...** | Format follows the **extension you choose**: `.ttl` Turtle, `.owl`/`.rdf`/`.xml` RDF/XML, `.owx` OWL/XML, `.jsonld`/`.json` JSON-LD, `.nt` N-Triples. Unknown extension → Turtle. Default name `ontology.ttl`. |
| **Export Inferred Graph...** | Asserted + inferred, to a new file (default `inferred.ttl`). |

Save and Save As write **asserted triples only** — no inferred triples, no imported axioms.

### Per-tab exports

| Where | Export |
|---|---|
| SPARQL results | CSV, SPARQL JSON, TSV clipboard; CONSTRUCT/DESCRIBE also Turtle |
| SHACL | Validation report Turtle (`sh:ValidationReport`), TSV clipboard; shapes file save |
| Semantic Diff | Markdown report (copy or `.md` file) |
| Graph View | SVG, GraphML, Cytoscape JSON, PNG screenshot (current filtered/focused subgraph only — see [Graph-View](Graph-View)) |
| Rules | Rules file save (`.swrl`) |

---

## 7. A data-quality routine that works

1. **Validate** with SHACL after bulk edits or imports; fix 🔴 violations first, then 🟡 warnings.
2. **Diff against the saved file** before saving, and read the inferred rows — they show consequences you may not have intended.
3. **Import CSVs into a copy** (or be ready to Undo the single import step), preview the generated triples, and validate again afterwards.
4. **Save** asserted data; export the inferred graph only as a deliverable, never as the file you keep editing.

Related pages: [Home](Home) · [Getting-Started](Getting-Started) · [Menus](Menus) · [Workspace-Tabs](Workspace-Tabs) · [Graph-View](Graph-View) · [Reasoning-and-Rules](Reasoning-and-Rules) · [Queries](Queries) · [Plugins-Settings-and-Help](Plugins-Settings-and-Help)
