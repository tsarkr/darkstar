[한국어](KO-Workspace-Tabs) · [Home](Home) · [Getting Started](Getting-Started)

# Workspace Tabs

> Applies to Darkstar **v0.3.1**. Examples use `samples/darkstar_showcase.ttl`, a small ontology about the 1919 Independence Movement. Open it first with **File → Open...**; reasoning runs automatically when the file opens. See [Getting Started](Getting-Started) if you have not opened a sample yet.

Darkstar's main window is made of **dockable tabs**. By default:

- **Left:** Classes
- **Centre:** Graph View, Source Editor, SPARQL, DL Query, SHACL, Rules, and Diff; below them, Individuals, Object Properties, Data Properties, and History
- **Right:** Property Editor (the entity editing panel)

The idea for beginners is simple:

1. **Find** an entity in Classes, Object Properties, Data Properties, or Individuals (or in the [Graph View](Graph-View)).
2. **Select** it with one click.
3. **Edit** it in the Property Editor on the right. Everything you change there is applied to the ontology in memory right away; use **File → Save** when you want to write it to disk.

There is no right-click (context) menu anywhere in Darkstar v0.3.1, and there are almost no global keyboard shortcuts — in particular, **Ctrl/Cmd+Z does not undo**. Use **Edit → Undo** or the History tab instead. See [Menus](Menus).

## Classes

![Classes tab with the class hierarchy expanded](https://raw.githubusercontent.com/tsarkr/darkstar/main/wiki/images/en/14-classes.png)

The Classes tab shows the heading **Class Hierarchy** and a tree built from `subClassOf` links and class declarations. Classes are sorted by URI. If A ⊑ B, B ⊑ C, and A ⊑ C are all stated, the tree hides the redundant A → C edge (transitive reduction), so you see the shortest hierarchy, not every stated link.

### Selecting a class — the `(self)` row

This is the single most confusing point for new users, so read it carefully:

- Clicking the **name of a class that has children only expands or collapses** it. It does **not** select the class.
- To select such a class, click the **` (self)`** row that appears directly under its name when it is expanded.
- A **leaf class** (no children) is selected by clicking its name directly.

Try it with the sample:

1. In Classes, click **Person** (인물) to expand it. You should see Activist (독립운동가), Laborer (노동자), Adult (성인), and a ` (self)` row.
2. Click the **` (self)`** row under Person. The Property Editor on the right now shows Person, with its full URI at the top.
3. Click **Laborer** (노동자), a leaf class, and check that the Property Editor switches to Laborer. Then expand **Activist** and use its ` (self)` row — Activist has the subclass YouthActivist, so clicking its name only expands it.

The same `(self)` rule applies in the Object Properties and Data Properties trees described below.

### Searching

Type in the search box at the top-right of the menu bar (hint text `Search:`). The list tabs are filtered as you type:

1. Type `손병` — only entities whose label, URI, or any `rdfs:label` value contains that text remain. Labels are searched in every language, so you can find 손병희 even though his URI is `SonByeonghui`.
2. In the Classes tree, matches and their ancestor paths stay visible, and the matching entries are shown in bold orange.
3. Clear the search box to bring everything back.

Matching is a case-insensitive substring match. Regular expressions are not supported, and predicates, literal values, and comment text are not searched. Note that the list tabs do not trim leading/trailing spaces, so a stray space can hide everything.

### Adding a subclass

1. (Optional) Select the parent class first, using its `(self)` row if needed.
2. Click **✚ Add Subclass**.
3. A new class with a generated unique URI (based on `NewClass`) is created, linked under the selected entity if there was one, and selected for you.
4. There is no name prompt. Give it a human-readable name in the Property Editor: add an `rdfs:label` annotation, and/or change its IRI with **✏ Rename IRI** (see [Property Editor](#property-editor)).

> **In the current version,** Add Subclass does not check that the selected entity really is a class. If you had an individual selected, the new class is still linked under it. Select a class first to avoid surprises, and use **Edit → Undo** if you create one in the wrong place.

## Object Properties

![Object Properties tab](https://raw.githubusercontent.com/tsarkr/darkstar/main/wiki/images/en/15-object-properties.png)

Object properties are relations between entities — for example `worksAt` (근무처, "works at"), `hasParent` (부모), `founded` (창립), and `partOf` (상위 조직) in the sample. This tab shows them as a tree built from `subPropertyOf` links, with the same transitive reduction, URI ordering, search highlighting, and `(self)` selection rule as Classes. A property that is mentioned as the target of a `subPropertyOf` link is shown even if its own type declaration is missing.

1. Expand the tree and select `hasParent` (use its `(self)` row if it has children).
2. Click **✚ Add Subproperty** to create a new property underneath it. It is selected automatically.
3. Name it and set its domain and range in the Property Editor (see below). This tab itself has no domain/range/inverse/characteristic editing — that all lives in the Property Editor's description area.

## Data Properties

![Data Properties tab](https://raw.githubusercontent.com/tsarkr/darkstar/main/wiki/images/en/16-data-properties.png)

Data properties attach literal values — numbers, strings, dates — to entities. In the sample these are `age` (나이(1919년)) and `registrationNumber` (등록번호). The tree, search, and `(self)` selection work exactly as in Classes and Object Properties.

1. Select `age`.
2. Look at the Property Editor: its **Ranges** section shows `xsd:integer`, which is why ages are stored as integers.

> **In the current version,** the button in this tab is labelled **✚ Add Sibling Property**, but it actually creates a **sub-property of the selected property**, just like Add Subproperty in Object Properties. The label is misleading; the behaviour is "add child". If you wanted a top-level property, add it and then remove its `SubProperty Of` entry in the Property Editor, or undo and start from a different selection.

## Individuals

![Individuals tab grouped by type](https://raw.githubusercontent.com/tsarkr/darkstar/main/wiki/images/en/17-individuals.png)

Individuals are the concrete things in your ontology: 손병희 (Son Byeong-hui), 유관순 (Yu Gwan-sun), 천도교 (Cheondogyo), and so on. They are grouped under collapsible headers such as **Type: Activist (n)**.

How the list behaves:

- Grouping is by stated (`rdf:type`) type. An individual with two stated types appears in both groups.
- An individual with **no stated type does not appear at all** in this tab.
- Clicking a group header only collapses/expands the group. Clicking an individual's **name selects it** and loads it into the Property Editor.
- Searching filters the individuals and updates the counts in the headers.
- The list uses virtual scrolling, so long lists stay responsive.

Try it:

1. Expand the **Type: Activist** group (독립운동가).
2. Click **유관순**. The Property Editor shows her URI, label, type, age 17, and her other facts.

### Adding an individual

1. Click **✚ New Individual** (this button is labelled in English even in Korean mode).
2. A new individual with a generated unique URI is created and selected.
3. In the Property Editor, add a label (Annotations) and, importantly, a type in the **Types** section. Until you give it a type, it will not show up in the Individuals list — that is expected, not a bug.
4. Optionally rename its IRI with **✏ Rename IRI** so the URI is meaningful.

> **In the current version,** the empty checkbox at the start of each Individuals row does nothing. It does not multi-select, and it does not change what is being edited. Ignore it and click names instead.

## Property Editor

![Property Editor showing asserted and inferred facts](https://raw.githubusercontent.com/tsarkr/darkstar/main/wiki/images/en/18-property-editor.png)

The Property Editor is where you actually edit. Its tab title is "Property Editor" even though it edits every kind of entity — classes, properties, and individuals alike. With nothing selected it just says **Select an entity to edit**.

From top to bottom, for a selected entity you will see:

1. The full **URI** in grey monospace text.
2. The **label** and a **🗑** delete button (tooltip: Delete Entity). Deleting asks for confirmation and removes every triple where the entity is subject or object; it can be undone. Be careful with classes: deleting one also removes subclass links and type declarations that mention it.
3. The **description area** (kind, IRI rename, annotations, characteristics, axioms, inferred facts).
4. **Add Relation**.
5. **Property Assertions** — the facts about this entity — followed by imported axioms and incoming relations.

### Description area

**Kind label.** A line such as Class, Object property, Data property, Annotation property, Datatype, Individual, or Entity tells you what Darkstar thinks the selected thing is. (Note the wording here is "Object property", while the tab is called "Object Properties" — same thing.)

**✏ Rename IRI.** This is the real way to change an entity's identifier:

1. Click **✏ Rename IRI**.
2. Type the new IRI. Every use of the old IRI in the file is updated together.
3. Click **Apply**, or **Cancel** to back out.

If the new IRI is already in use, the rename is refused with a message suggesting `owl:sameAs` if you meant to merge. If the entity is also defined in an imported ontology, you are warned that the imported file itself will not change. Do not confuse this with **Refactor → Rename Entity** in the menu bar, which only replaces the `rdfs:label` (and deletes all existing labels, including other languages) without touching the URI. See [Menus](Menus).

**Annotations.** Labels and comments live here.

1. Existing annotations are listed, each with an **✖** that deletes it immediately.
2. To add one, pick a property from the combo box (common choices are pre-filled: `rdfs:label`, `rdfs:comment`, `rdfs:seeAlso`, `rdfs:isDefinedBy`, `owl:versionInfo`, `skos:prefLabel`, `skos:altLabel`, `skos:definition`, `dcterms:source`, `dcterms:date`, plus any annotation properties declared in your ontology), type the value, optionally type a language tag such as `ko` or `en`, and click **➕** (or press Enter).
3. For `rdfs:seeAlso`, `rdfs:isDefinedBy`, and `dcterms:source`, a value starting with `http://` or `https://` is stored as an IRI rather than text.

Example: select the class you created earlier, add `rdfs:label` = `새 클래스` with language `ko`, then add `rdfs:label` = `New class` with language `en`. The trees will now show a readable name.

**Characteristics** (properties only). Checkboxes toggle property characteristics immediately: object properties offer Functional, Inverse functional, Transitive, Symmetric, Asymmetric, Reflexive, and Irreflexive; data properties offer Functional only.

> **In the current version,** the reasoner actually uses Transitive and Symmetric (via inverse relations), plus Irreflexive/Asymmetric for inconsistency checking. The Functional family is stored in the file but is not used by reasoning. The panel itself tells you this; do not expect Functional to merge individuals the way a full OWL DL reasoner would.

**Axiom sections.** Depending on the kind of entity, you get editable sections, each listing existing values with an **✖** to remove that axiom, plus a Manchester-syntax input box with **➕** (Enter also works):

| Entity kind | Sections |
|---|---|
| Class | SubClass Of, Equivalent To, Disjoint With (class expressions allowed, e.g. `Person and P14_carried_out_by some E39_Actor`) |
| Object property | Domains, Ranges (expressions allowed); Inverse Of, SubProperty Of, Equivalent To (single names only) |
| Data property | Domains (expression); Ranges, SubProperty Of (single names only, e.g. `xsd:integer`) |
| Individual / unknown | Types (expressions allowed); Same Individual As, Different Individuals (single names only) |
| Annotation property / Datatype | No axiom sections |

Notes for beginners:

- Clicking a value in these lists jumps to that entity; hovering shows its full IRI. Values that are complex expressions (blank nodes) cannot be clicked.
- Equivalent To and Disjoint With also show the reverse declaration made from the other side, so you may see an entry you did not type here.
- If you type a complex expression into a "single name only" section, you get an error asking for one name, and your input is kept so you can fix it. A parse error is shown in red and likewise keeps your input.
- There is no autocomplete in these boxes. Names are resolved against the ontology; when in doubt, copy the local name from the tree tabs.
- Each section shows at most 200 rows.

Example: select `hasParent`, and in **Domains** type `Person`, then in **Ranges** type `Person`. You have just stated that parents and children in this ontology are people.

**Inferred superclasses / Inferred types.** When reasoning has derived extra class memberships, they appear here in green italic — for a class as "Inferred superclasses", for an individual as "Inferred types" (at most 100 rows). Each row has a **?** button that opens the Explanation window showing *why* the fact was derived. For example, select 손병희: **Founder** (창립자) appears as an inferred type even though the file only says he is an Activist who founded 천도교. Click its **?** to see the proof. See [Reasoning and Rules](Reasoning-and-Rules).

### Add Relation

Below the description area, **Add Relation** has two inputs (Predicate, Object) and an **✚ Add** button. It adds a triple with the selected entity as subject, and re-runs reasoning if auto-reasoning is on.

> **In the current version,** Add Relation has no autocomplete and no format hint, and it expects internal representations or full IRIs. If you type only a local name, that string itself becomes the IRI, which is almost never what you want. **Beginners should prefer the description-area sections above** (Types, Domains, SubClass Of, annotations, and so on), which understand plain names and Manchester expressions. Use Add Relation only when you know exactly which full IRI you are entering.

### Property Assertions

This section lists the facts about the selected entity:

- **Asserted facts** (blue predicate): written in the file as `predicate ➔ object`. The **✏** button edits the fact inline — **💾** or Enter saves, **❌** or Esc cancels. The **x** button deletes it immediately, with no confirmation (undo is available via Edit → Undo or History).
- **Inferred facts** (green predicate, italic object): derived by the reasoner. They cannot be edited or deleted here, because they are not stored in the file — change the underlying asserted facts or axioms instead. Their **?** button opens the Explanation window.
- **Imported axioms** (purple predicate, heading shown in Korean even in English mode): triples coming from `owl:imports` ontologies. Read-only, at most 200 rows.
- **Incoming Relations (as Object)**: facts where other entities point *at* this one, shown as `subject (predicate) ➔ [Self]`. Asserted, inferred, and imported facts are combined without labelling or de-duplication, and rows are not clickable.

Sections show 200 rows at a time with a "show 200 more" button when there are more.

Try it:

1. Select **유관순** in Individuals.
2. In Property Assertions, find her asserted type Activist and age 17.
3. Find the inferred type **Person** (인물, green) — derived because Activist ⊑ Person — and click its **?** to see the explanation.
4. Scroll to Incoming Relations to see who points at her (for example, 손병희 `knows` 유관순).

## Source Editor

![Source Editor showing Turtle source](https://raw.githubusercontent.com/tsarkr/darkstar/main/wiki/images/en/19-source-editor.png)

The Source Editor shows the whole ontology as Turtle text in a fixed-width editor, whatever format the file was originally in. It has two buttons:

- **Sync from Graph** — re-serializes the current ontology into the text buffer.
- **Apply Changes** — parses the entire buffer as Turtle and replaces the ontology with the result.

Step-by-step, on a **copy** of the sample so you cannot damage the original:

1. Open your copy and go to the Source Editor tab. The buffer is synchronized from the graph when you enter the tab.
2. Find 유관순's block and change `ex:age 17` to `ex:age 18`.
3. Click **Apply Changes**. A success message confirms the source was applied; a parse problem is reported as `Parse Error: …` and nothing is replaced.
4. Select 유관순 in Individuals and confirm the age is now 18. Check the History tab — the apply is one undoable step.
5. Remember: applying changes memory only. **File → Save** is still needed to write the file.

Important behaviour to know:

- Apply is a **whole-buffer replacement**, not a patch. Deleting a line deletes that axiom.
- **Sync from Graph overwrites unapplied edits without asking**, and entering the tab can trigger the same synchronization. If you have typed changes you care about, apply them before leaving and coming back, or copy them somewhere safe.
- There is no find/replace, no line numbers, and no formatting command in the current version.
- For very large ontologies (more than 50,000 asserted triples), the tab shows a read-only preview of the first 500 lines with a warning, and Apply is disabled. A button lets you open the full source for editing anyway, with a "may be slow" warning. In the preview, datatypes and language tags may not be shown.

## History

![History tab with applied and undone changes](https://raw.githubusercontent.com/tsarkr/darkstar/main/wiki/images/en/20-history.png)

The History tab is your safety net. Every edit — from the Property Editor, Source Editor, SPARQL Update, CSV import, and so on — is recorded here.

- **⟲ Undo** and **⟳ Redo** step backward and forward. They are enabled only when there is something to undo or redo. **Edit → Undo/Redo** in the menu bar do the same thing. There is no keyboard shortcut in the current version.
- **Applied Changes** lists what is currently in effect (numbered, green ✓). **Undone Changes (Redoable)** lists what you undid (numbered, grey ⟳). With no changes at all it says **No history available.**
- Each row reads like `Add: subject ➔ predicate ➔ object` or `Remove: …`. Bulk operations appear as a collapsible **Batch Action (N items)** (at most 200 inner rows shown, then `… (+N)`).
- There is no search, no timestamps, and no "jump to this point" — you undo one step at a time.

Try it:

1. Make any small edit, for example change 유관순's age in the Property Editor.
2. Open History and find the new entry under Applied Changes.
3. Click **⟲ Undo** — the entry moves to Undone Changes and the age reverts.
4. Click **⟳ Redo** to re-apply it.

> **Warning — in the current version,** the button labelled **🗑 🗑 Delete Selected** (note the doubled icon) does **not** delete a selected entry. It **clears the entire history, with no confirmation**. The ontology itself is not reverted; you simply lose the ability to undo past changes. Only click it when you are sure you no longer need undo.

## Arranging tabs: docking, closing, and recovery

Tabs can be dragged to rearrange them, split the window into areas, or move a tab to a different area (this is the egui_dock docking system). Nothing about your ontology changes when you rearrange tabs; it is purely a view setting.

If you close a tab, bring it back from the **Window** menu:

1. Open **Window**. Under the heading **Show/Hide Tabs** there is a `👁 <tab name>` entry for each of 12 tabs: Classes, Object Properties, Data Properties, Individuals, Graph View, Property Editor, History, SPARQL, DL Query, SHACL, Rules, and Diff.
2. Click the entry. If the tab already exists somewhere, it is activated; if not, it is added to the currently focused area.
3. Despite the "Show/Hide" heading, this is **not a toggle** — clicking never hides a tab. To hide one, close the tab itself.

> **In the current version,** the **Source Editor is missing from the Window menu**. If you close the Source Editor tab, the only way to get it back is **Window → Reset Layout**, which restores the default arrangement described at the top of this page (and undoes your other rearrangements). Keep this in mind before closing it.

**Window → Reset Layout** is also the general escape hatch: whenever the workspace becomes confusing, reset it and start from the known default.

## Common beginner confusions

- **"I clicked Person but nothing was selected."** You expanded it. Click the ` (self)` row under it to select it. Same in the property trees.
- **"My new individual is not in the Individuals list."** It has no type yet. Add one in the Property Editor's **Types** section.
- **"The checkbox next to an individual does nothing."** Correct in the current version; it is an unused control. Click the name.
- **"Add Sibling Property created a child."** Correct in the current version; the Data Properties button always adds a sub-property.
- **"Ctrl+Z does not undo."** There are no global shortcuts in the current version. Use Edit → Undo or History.
- **"I renamed an entity but its URI did not change."** Refactor → Rename Entity only changes the label. Use **✏ Rename IRI** in the Property Editor to change the URI.
- **"I closed the Source Editor and cannot find it."** Use Window → Reset Layout; it is not in the Window menu list in the current version.
- **"Green facts will not let me edit them."** They are inferred, not stored. Edit the asserted facts or axioms they came from, or click **?** to see the derivation. See [Reasoning and Rules](Reasoning-and-Rules).
- **"Add Relation created a weird IRI."** It needs a full IRI, not a local name. Prefer the description-area sections, and undo the bad triple from History.

## See also

- [Home](Home) · [Getting Started](Getting-Started) · [Menus](Menus)
- [Graph View](Graph-View) — the same entities as a picture
- [Reasoning and Rules](Reasoning-and-Rules) — where inferred (green) facts come from
- [Queries](Queries) · [Data Quality and IO](Data-Quality-and-IO) · [Plugins, Settings and Help](Plugins-Settings-and-Help)
