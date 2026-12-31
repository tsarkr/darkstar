> 🌐 [한국어로 보기](KO-Plugins-Settings-and-Help)

# Plugins, Settings, and Help

This page covers the **Plugins** menu and its two built-in plugins, installing external plugins, every item in **Preferences**, the **Help** window, an overview of plugin development, the confirmation dialogs you will meet (delete / rename / unsaved changes), and an FAQ with troubleshooting, the shortcut table, and known limitations of Darkstar v0.3.1.

Examples use the sample ontology `samples/darkstar_showcase.ttl`.

---

## 1. The Plugins menu

The **Plugins** menu lists every registered plugin by name: the two built-ins (**Entity Statistics** and **Health Checker**) plus any external plugins found at startup. Clicking a name opens that plugin in its own tab. The menu shows names only — no descriptions or versions. If a plugin tab outlives its plugin (for example after removing an external plugin file), the tab shows `Plugin not found`.

⚠ Looking for statistics under **Tools → Ontology Metrics**? In v0.3.1 that menu item does nothing. Use **Plugins → Entity Statistics** instead.

---

## 2. Built-in: Entity Statistics

**Plugins → Entity Statistics** opens a tab with:

- **Total Triples: N**
- Counts of **Classes**, **Object Properties**, **Data Properties**, and **Individuals**
- **🔄 Refresh Data** button

1. Open `darkstar_showcase.ttl`.
2. Choose **Plugins → Entity Statistics**.
3. Read the counts; click **🔄 Refresh Data** after edits if the numbers look stale (the tab recalculates when you view it, so it can lag while you work elsewhere).

![Entity Statistics tab for the sample](https://raw.githubusercontent.com/tsarkr/darkstar/main/wiki/images/en/38-plugin-stats.png)
*Entity Statistics after loading the sample ontology.*

⚠ **Interpretation caution:** only entities with an explicit type declaration are counted. A class that appears only as the object of `rdfs:subClassOf`, without its own `a owl:Class` declaration, is missed. Treat the counts as a quick sanity check, not an audit. For exact numbers, use a SPARQL count query — see [Queries](Queries).

---

## 3. Built-in: Health Checker

**Plugins → Health Checker** opens the **🩺 Ontology Health Report**. Click **🚀 Run Health Scan** to fill three collapsible sections:

| Section | What it lists |
|---|---|
| **⚠️ Isolated Entities (N)** | Entities connected to nothing except their type declaration. |
| **📝 Missing Labels (N)** | Entities with no `rdfs:label`. |
| **📁 Empty Classes (N)** | Classes with no direct individuals. ⚠ Individuals of *subclasses* do not count, so a parent class like `Person` can be reported "empty" even though Activists and Laborers exist. |

Each section lists up to 500 entries (with a `… (+N)` note if there are more). Entries are plain `i:<IRI>` text — **not clickable**, and there is no auto-fix.

![Health Checker report with Missing Labels expanded](https://raw.githubusercontent.com/tsarkr/darkstar/main/wiki/images/en/39-plugin-health.png)
*Health Checker after a scan of the sample, with the Missing Labels section expanded.*

### Using it with the sample

1. Open `darkstar_showcase.ttl`, then **Plugins → Health Checker**, then **🚀 Run Health Scan**.
2. Expand **📝 Missing Labels** — `ex:UnnamedLaborer` is there, the same issue SHACL reports as a warning (see [Data-Quality-and-IO](Data-Quality-and-IO)).
3. Fix it in the main UI: search for the entity, select it, and add a label in the Property Editor (or use **Refactor → Rename Entity**, which sets a label — see §7).
4. Run the scan again to confirm the list shrank.

⚠ **Interpretation caution:** the checks are deliberately simple. A property used only as a predicate can be judged "isolated", and "empty" classes ignore subclass instances. Read the report as a list of things *worth a look*, then confirm with SHACL or SPARQL before changing data.

---

## 4. Installing external plugins

External plugins are native libraries (`.dll` on Windows, `.dylib` on macOS, `.so` on Linux) that Darkstar loads **once at startup**. To install one:

1. Quit Darkstar.
2. Copy the plugin library file into one of the plugin folders:
   - `./plugins/` — relative to the **current working directory** Darkstar is launched from (⚠ not necessarily the folder containing the app), or
   - the `plugins/` folder inside Darkstar's config directory (project dirs `com/darkstar/ontology`; Darkstar creates the folder if it does not exist).
3. Start Darkstar again. The plugin's name should appear in the **Plugins** menu; click it to open its tab.

Limitations to know:

- **No hot reload.** Adding, updating, or removing a plugin requires restarting Darkstar.
- Only files directly in the folder are scanned — subfolders are ignored — and only with your OS's library extension.
- ⚠ **Failures are silent in the UI.** A plugin that fails to load only logs to the console; it simply won't appear in the menu. If a plugin is missing, check the folder location and file extension first, then launch Darkstar from a terminal to see console messages.
- ⚠ There is **no signature check, sandbox, or version check**. A plugin runs with the same access as Darkstar itself. Only install plugins from sources you trust, built for a compatible Darkstar/Rust toolchain — an incompatible library can crash the app.

Each external plugin provides its own tab UI, so its controls are documented by its author, not here.

---

## 5. Preferences (File → Preferences...)

Preferences live at the bottom of the **File** menu, below Quit. There is no OK button: changes **save immediately** as you make them (the one exception is UI Scale, below). The window cannot be resized or collapsed.

![Preferences window](https://raw.githubusercontent.com/tsarkr/darkstar/main/wiki/images/en/34-preferences.png)
*Preferences: appearance/language group and reasoner rule toggles.*

### Basic settings group ("Appearance")

| Setting | Details |
|---|---|
| **Dark Mode** checkbox (on by default) | Switches between dark and light theme, effective immediately. |
| **UI Scale** slider (0.5–2.0) + **Apply** + **1.0** button | ⚠ Moving the slider only *saves* the value. It takes effect when you click **Apply** or restart Darkstar. The **1.0** button resets to 100% immediately. Example: text too small → set 1.25 → **Apply**. |
| **Language** combo (English / 한국어) | Switches the UI language immediately. ⚠ Some strings stay in one language regardless (see Known limitations). |

![Darkstar in the light theme](https://raw.githubusercontent.com/tsarkr/darkstar/main/wiki/images/en/35-light-theme.png)
*The light theme (Dark Mode unchecked).*

### Reasoner Rules group

Six checkboxes, all on by default. Turning one off disables that family of OWL 2 RL rules; if **Auto-Reasoning** is on, Darkstar re-runs reasoning right away so you see the effect in the status bar's inferred count.

| Toggle | Rule family |
|---|---|
| **Enable Equality Rules** | `owl:sameAs` / `owl:differentFrom` reasoning (e.g. the sample's same-registration-number merge). |
| **Enable Property Chains** | `owl:propertyChainAxiom` (e.g. `worksAt ∘ employs → hasColleague`). |
| **Enable Class Expressions** | Intersection, union, restrictions, equivalent classes (e.g. `Founder`, `PatriotWorker`). |
| **Enable Cardinality & Restrictions** | Cardinality and related restriction rules. |
| **Enable Datatype Semantics** | Datatype reasoning and keys (`owl:hasKey`). |
| **Enable Schema Reasoning** | Subclass/subproperty/domain/range schema rules. |

Leave them all on unless you are debugging *why* something was inferred — disabling families one at a time is a good bisection tool. See [Reasoning-and-Rules](Reasoning-and-Rules).

### What else is stored

The settings file (`settings.json` in the config directory) also remembers your **5 recent files** and your **custom rules text and enabled state**, so rules survive restarts. Those are not editable in this window. If the settings file is missing or corrupted, Darkstar starts with defaults (English, dark theme) and shows the first-run language chooser again.

Click **Close** when done.

---

## 6. The Help window (Help → Help)

**Help → Help** opens a static, scrollable help window covering File operations, Reasoning, Graph View focus/expansion, and the Window menu.

![Help window](https://raw.githubusercontent.com/tsarkr/darkstar/main/wiki/images/en/36-help-window.png)
*The in-app Help window.*

⚠ Known inaccuracies in v0.3.1 — trust this wiki over the Help window where they disagree:

- The body text is **English-only**, even in Korean mode (only the window/group titles switch language).
- It says files are saved as Turtle only. That is wrong: Darkstar saves Turtle, RDF/XML, OWL/XML, JSON-LD, and N-Triples — see the format table in [Data-Quality-and-IO](Data-Quality-and-IO).
- It does not cover CSV import, SHACL, SPARQL, DL Query, Diff, plugins, or explanations.

---

## 7. Confirmation dialogs

### Delete entity

Triggered by **Edit → Delete** or the 🗑 button in the Property Editor. The dialog shows the entity URI and warns that all associated triples will be removed; buttons are **Confirm** and **Close**.

![Delete confirmation dialog](https://raw.githubusercontent.com/tsarkr/darkstar/main/wiki/images/en/43-delete-dialog.png)
*Delete confirmation, showing the URI that will be deleted.*

- Deleting removes every asserted triple where the entity is **subject or object** (triples where it is the predicate are not removed).
- ⚠ Deleting a class also removes its subclass links and the type declarations pointing at it. Check [Graph-View](Graph-View) focus mode first if you are unsure what depends on it.
- It is undoable: **Edit → Undo** or the History tab.

### Rename Entity (Refactor menu) — sets a label, not the URI

**Refactor → Rename Entity** opens a dialog with `Old URI: …`, a **New Label:** field prefilled with the current label, and **Rename (Apply Label)** / **Close** buttons. (The dialog body is English-only in v0.3.1.)

![Rename Entity dialog](https://raw.githubusercontent.com/tsarkr/darkstar/main/wiki/images/en/44-rename-dialog.png)
*Rename Entity: this changes the label only — the URI stays the same.*

- ⚠ Despite the name, this **does not change the URI**. It deletes **all** existing `rdfs:label` values and adds one new label with no language tag. Multilingual labels (e.g. `"손병희"@ko` + `"Son Byeong-hui"@en`) are lost. An empty label is allowed.
- Use it to give an unlabeled entity a display name (e.g. fixing Health Checker's Missing Labels).
- To change the actual IRI, select the entity and use **✏ Rename IRI** in the Property Editor, which rewrites every use of the IRI in the file and refuses duplicates. See [Workspace-Tabs](Workspace-Tabs).

### Unsaved changes (on quit only)

Quitting with unsaved changes opens **Unsaved Changes** with three buttons:

- **Save and Quit** — saves, then quits. If you cancel the save dialog, the quit is cancelled too (but this dialog closes).
- **Quit Without Saving** — discards changes and quits.
- **Close** — cancels quitting; keep working.

![Unsaved changes dialog](https://raw.githubusercontent.com/tsarkr/darkstar/main/wiki/images/en/45-unsaved-dialog.png)
*Unsaved Changes dialog shown when quitting with unsaved work.*

⚠ This protection applies **only when quitting**. **File → New**, **Open...**, **Open Recent**, and **Revert to Saved** replace your working copy **without asking** about unsaved changes. Save before opening another file if your edits matter. (Revert reloads the file from disk, discarding edits, also with no confirmation.)

---

## 8. Plugin development overview

**Help → Plugin Development Guide** opens an in-app guide (with its own 🇰🇷 한국어 / 🇺🇸 English toggle, independent of the app language) describing how to write a plugin in Rust:

1. Define a struct for your plugin.
2. Implement the `DarkstarPlugin` trait.
3. Register it as a built-in plugin in `src/plugins/mod.rs` (`register_internal` inside `load_all`), then rebuild Darkstar.
4. Tip from the guide: use `handle_event` to react to app events.

![Plugin Development Guide window](https://raw.githubusercontent.com/tsarkr/darkstar/main/wiki/images/en/37-plugin-guide.png)
*The Plugin Development Guide, step 2 expanded.*

⚠ Two caveats for v0.3.1:

- The in-app guide covers **built-in plugins only** (compiled into Darkstar). For external plugins loaded from the `plugins/` folder (§4), see `docs/EXTERNAL_PLUGINS.md` in the repository.
- The guide's trait example is **missing the required `description` method**, so copying it verbatim will not compile. Add a `description` implementation; the example in `docs/EXTERNAL_PLUGINS.md` matches the current trait.

This is developer material — end users only need §1–§4.

---

## 9. FAQ and troubleshooting

### macOS says it could not verify the app / the app can't be opened (Gatekeeper)

Darkstar's macOS build is not notarized, so Gatekeeper warns on first launch. Click **Done**, then go to **System Settings → Privacy & Security** and click **Open Anyway**. On macOS 14 or earlier, right-click (Control-click) the app → **Open** also works. You only need to do this once per downloaded copy.

### A file won't open

- **Manchester / OWL Functional syntax** files are rejected with an explanatory error. Convert to Turtle or RDF/XML first (e.g. open in Protégé and save as Turtle).
- The format is sniffed from file **contents**, so a misnamed extension usually still opens. If loading fails, the status bar shows `Failed to load …`.
- The file opened but looks **empty or missing classes**: check `owl:imports`. An orange `⚠ imports F/N failed` in the status bar means an imported ontology could not be found — click it and fix the path (see [Data-Quality-and-IO](Data-Quality-and-IO) §4). The imports window also opens automatically in this case.
- CSV import fails to load: the file must be **UTF-8**.

### I can't see inferred results

1. Check the status bar: `Triples: A (+I inferred)` — if `I` is 0, reasoning produced nothing (or hasn't run).
2. **Reasoner → Auto-Reasoning** should be checked (default), or run **Reasoner → Start Reasoner** manually. (Start and Synchronize do the same thing in v0.3.1.)
3. In SPARQL, **Include inferences** must be on; in SHACL, **Inferred** must be on; in the Graph View, the **Inferred** filter must be on.
4. In **Preferences → Reasoner Rules**, make sure the relevant rule family is enabled (e.g. Property Chains for `hasColleague`).
5. Remember inferred triples are **not saved** to the file and do not appear in the Source Editor — they show in the Property Editor (green), Graph View, and queries with inferences on. To save them, use **File → Export Inferred Graph...**.

### The graph is empty

- **Focus Mode** (on by default) shows the selected entity and its neighborhood. With nothing selected, the canvas shows a "select an entity" message instead of a graph. Select something in Classes/Individuals, or turn Focus Mode off to see the whole ontology (capped at 500 edges).
- Check the filter checkboxes: **Individuals**, **Schema**, **Inferred** — if all are off, nothing is drawn.
- A search term in the menu-bar search box filters the graph too. Clear it.
- Large ontologies show a warning above 150 nodes with one-click fixes (enable Focus Mode, reduce expansion depth, hide schema or individuals).

### Where did my tab go?

Closed tabs reopen from the **Window** menu (clicking a name activates the tab if it exists, otherwise adds it). ⚠ Exception: the **Source Editor** is missing from that menu in v0.3.1 — if you close it, **Window → Reset Layout** is the only way back, and it also resets your whole layout.

### Undo didn't work with ⌘/Ctrl+Z

There is no global undo shortcut (see the table below). Use **Edit → Undo** or the History tab. ⚠ In the History tab, the button labelled **🗑 🗑 Delete Selected** actually deletes the **entire history** with no confirmation — it does not delete selected entries, and it does not change the ontology.

### Cut / Copy / Paste are greyed out

They are not implemented in v0.3.1. Copying works inside text fields via your OS, and SPARQL/SHACL/Diff results have their own copy buttons.

---

## 10. Keyboard shortcuts

⚠ Darkstar v0.3.1 has **effectively no global shortcuts**. This is the complete list:

| Key | Action | Scope |
|---|---|---|
| ⌘/Ctrl+Enter | Run SPARQL query / execute Update; run SHACL validation; apply custom rules & reason | Only while that tab's editor has focus |
| Enter | Confirm input (annotations, axioms, DL Query, assertion edits, …) | Text fields |
| Esc | Cancel inline assertion editing | Property Editor |

There is no ⌘/Ctrl+Z (undo), ⌘/Ctrl+S (save), ⌘/Ctrl+O (open), or ⌘/Ctrl+F (find), despite occasional in-app messages suggesting ⌘/Ctrl+Z. Use the menus and buttons.

---

## 11. Known limitations (v0.3.1)

- **Tools → Ontology Metrics** does nothing; use Plugins → Entity Statistics.
- **No global keyboard shortcuts** (table above); Cut/Copy/Paste are disabled and unimplemented.
- **New / Open / Open Recent / Revert** discard unsaved changes without asking; only quitting asks.
- **Refactor → Rename Entity** changes only the label and deletes all existing labels; use ✏ Rename IRI in the Property Editor to change an IRI.
- **Source Editor** cannot be reopened from the Window menu once closed (Reset Layout only).
- **Save** writes the format detected at open time, asserted triples only — inferred and imported triples are excluded. Renaming the file extension does not change the saved format.
- Built-in SPARQL/SHACL/Rules examples use `ex:` = `http://example.org/`, which does not match the sample's `http://darkstar.io/demo#`.
- The **Help window** is English-only and wrong about Turtle-only saving; the **Plugin Guide** example does not compile as copied (missing `description`) and omits external plugins.
- **External plugins** load only at startup, fail silently in the UI, and have no signature/sandbox/version checks.
- Mixed localization: some strings are fixed in one language (status-bar `Triples:` and imports text, the Delete dialog's `Confirm`, the Rename dialog body, DL/Rules help in Korean, graph warnings in Korean, the Help body in English).
- Individuals-tab row checkboxes are decorative — multi-select is not implemented. There are no right-click context menus anywhere.
- Result caps: SPARQL 10,000 rows / 30 s; CONSTRUCT subgraph drawing 300 triples; graph focus 300 nodes, unfocused 500 edges (excess silently omitted); Health Checker 500 entries per section.

Related pages: [Home](Home) · [Getting-Started](Getting-Started) · [Menus](Menus) · [Workspace-Tabs](Workspace-Tabs) · [Graph-View](Graph-View) · [Reasoning-and-Rules](Reasoning-and-Rules) · [Queries](Queries) · [Data-Quality-and-IO](Data-Quality-and-IO)
