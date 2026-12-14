> 🇰🇷 [한국어로 보기](KO-Menus)

# Menus

Darkstar **v0.3.1** has nine top menus in the menu bar: **File, Edit, View, Reasoner, Refactor, Tools, Window, Plugins, Help**. This page walks through every item, in menu order, with a screenshot of each menu. The search box at the right end of the menu bar and the status bar are covered in [Getting Started](Getting-Started).

Two things to know before you start:

- ⚠ **There are no global keyboard shortcuts in the current version** — no Ctrl/Cmd+S/O/Z/F. Everything below is done by clicking. (The only shortcut is ⌘/Ctrl+Enter inside the SPARQL, SHACL, and Rules editors.) There are also no right-click context menus anywhere.
- ⚠ A few menu items are placeholders in the current version. They are marked as such below rather than hidden, so you don't waste time wondering why nothing happens.

## File

![The File menu](https://raw.githubusercontent.com/tsarkr/darkstar/main/wiki/images/en/03-menu-file.png)
*The File menu. Preferences sits below Quit, after a separator.*

| Item | What it does | How to use it / watch out |
|---|---|---|
| **New** | Replaces the current ontology with an empty one. | ⚠ No unsaved-changes confirmation in the current version — unsaved edits are discarded immediately. Save first if needed. |
| **Open...** | Opens an ontology file and runs reasoning automatically. | Pick a file in the OS dialog (filter `OWL / RDF / JSON-LD`: `owl, owx, rdf, xml, ttl, n3, nt, jsonld, json`). The format is detected from file content, not the extension. If an `owl:imports` target can't be loaded, the imports window opens automatically. Manchester and OWL Functional syntax files are rejected with an error. ⚠ Like New, this replaces the current ontology without asking about unsaved changes. Example: open `samples/darkstar_showcase.ttl`. |
| **Open Recent ▸** | Reopens one of the last 5 files you opened, shown as full paths. | Hover to expand the submenu, then click a path. If you have never opened a file it shows `No recent files`. ⚠ Entries stay even if the file was moved or deleted (clicking then only shows an error), and reopening does not ask about unsaved changes. See the screenshot below. |
| **Revert to Saved** | Reloads the current file from disk, discarding in-memory edits. | Only shown while a file is open. ⚠ No confirmation dialog in the current version — click it only when you really want to throw your edits away. |
| **Save** | Overwrites the current file. | Saves **asserted triples only**, in the format detected when the file was opened (which may differ from what the extension suggests). Imported axioms and inferred triples are not written. If no file is open yet, Save opens the Save As dialog. A status-bar message confirms the save and the format, e.g. saved as Turtle. |
| **Save As...** | Saves to a new file; the extension you type chooses the format. | `.ttl` Turtle, `.owl`/`.rdf` RDF/XML, `.owx` OWL/XML, `.jsonld` JSON-LD, `.nt` N-Triples; an unknown extension means Turtle. Default name: `ontology.ttl`. Tip: use this first when experimenting on the sample, so the original stays untouched. |
| **📊 Import CSV/TSV to RDF...** | Opens the CSV/TSV mapping import wizard. | Same item as in the Tools menu. The wizard starts with a small built-in sample loaded, so you can try it immediately. Full walkthrough in [Data Quality and IO](Data-Quality-and-IO). |
| **Export Inferred Graph...** | Writes asserted **plus inferred** triples to a separate file (default `inferred.ttl`). | Your working file and recent-files list do not change. Use it to share the reasoner's conclusions with tools that don't reason. |
| **Quit** | Quits Darkstar. | If you have unsaved changes, this is where the confirmation appears: **Save and Quit**, **Quit Without Saving**, or **Close** (cancel quitting). If you cancel the save dialog, quitting is cancelled too. |
| **Preferences...** | Opens the Preferences window (below Quit, after a separator). | Dark mode, UI scale, interface language (English/한국어), and six reasoner rule toggles. Changes save immediately; UI scale needs its **Apply** button (or a restart). Details in [Plugins, Settings and Help](Plugins-Settings-and-Help). |

![The Open Recent submenu](https://raw.githubusercontent.com/tsarkr/darkstar/main/wiki/images/en/12-menu-file-recent.png)
*Open Recent lists up to 5 full paths. Click one to reopen it.*

## Edit

![The Edit menu](https://raw.githubusercontent.com/tsarkr/darkstar/main/wiki/images/en/04-menu-edit.png)
*The Edit menu. Cut/Copy/Paste are greyed out in the current version.*

| Item | What it does | How to use it / watch out |
|---|---|---|
| **Undo** | Undoes the last change to the ontology. | ⚠ No Ctrl/Cmd+Z in the current version — use this menu item or the **History** tab. The item stays enabled even when there is nothing to undo; clicking then does nothing. |
| **Redo** | Re-applies a change you undid. | Same notes as Undo. The History tab shows what is applied and what is redoable. |
| **Cut / Copy / Paste** | — | ⚠ **Not implemented in the current version.** These three items are always disabled. (Text fields still support your OS clipboard shortcuts for typing, as usual.) |
| **Delete** | Deletes the selected entity, after a confirmation window. | Disabled when nothing is selected. The confirmation shows the entity's URI; **Confirm** removes every asserted triple where the entity is subject or object (triples where it is the predicate are not removed). Undo can bring it back. ⚠ Deleting a class also removes its subclass links and type declarations of its individuals — check the URI in the dialog before confirming. |

## View

![The View menu](https://raw.githubusercontent.com/tsarkr/darkstar/main/wiki/images/en/05-menu-view.png)
*The View menu controls Graph View zoom only.*

The View menu only adjusts the **Graph View** zoom. It works even if the Graph View tab isn't currently visible — the new zoom applies when you next look at it. Mouse-wheel zoom in the graph (range 0.05–10) is separate but affects the same view.

| Item | What it does |
|---|---|
| **Zoom In** | Zooms the graph in by ×1.2. |
| **Zoom Out** | Zooms the graph out by ÷1.2. |
| **Reset Zoom** | Returns graph zoom to 1.0. |
| **⛶ Fit** | Fits all currently shown graph nodes into the visible area. Same as the `⛶` button in the Graph View toolbar. |

For layouts, filters, focus mode, and pathfinding, see [Graph View](Graph-View).

## Reasoner

![The Reasoner menu](https://raw.githubusercontent.com/tsarkr/darkstar/main/wiki/images/en/06-menu-reasoner.png)
*The Reasoner menu. Auto-Reasoning is on by default.*

| Item | What it does | How to use it / watch out |
|---|---|---|
| **Start Reasoner** | Runs OWL 2 RL reasoning now, using the rule toggles from Preferences. | You rarely need this with Auto-Reasoning on. After running, check the status bar: `Triples: A (+I inferred)` and the green **● Consistent** badge (or red **● Inconsistent** — click it for details). |
| **Synchronize Reasoner** | Runs reasoning again. | ⚠ In the current version this does exactly the same thing as Start Reasoner — only the name differs. There is no "Stop Reasoner" item. |
| **Auto-Reasoning ☑** | When checked (the default), reasoning re-runs automatically after every edit and after opening a file. | Uncheck it if you are making many edits and want to reason once at the end with Start Reasoner. While it's off, inferred facts on screen may be stale. |
| **⚙ Rules** | Opens/activates the custom Rules tab (SWRL-style rules). | Load `samples/showcase.swrl` there to derive facts like `hasUncle` and `Adult`. See [Reasoning and Rules](Reasoning-and-Rules). |

Example: open `darkstar_showcase.ttl` with Auto-Reasoning on, select SonByeonghui (손병희), and his inferred types (such as Founder) are already there — no button press needed.

## Refactor

![The Refactor menu](https://raw.githubusercontent.com/tsarkr/darkstar/main/wiki/images/en/07-menu-refactor.png)
*The Refactor menu has a single item in the current version.*

| Item | What it does | How to use it / watch out |
|---|---|---|
| **Rename Entity** | Changes the selected entity's **label**. | ⚠ Despite the name, this does **not** change the entity's URI/IRI in the current version. It deletes **all** existing `rdfs:label` values (including labels in other languages) and adds one new label with no language tag. An empty label is allowed. The dialog itself is in English in both language modes. Example: give `SonByeonghui` the label `손병희`. To really change an IRI — updating every use in the file — select the entity and use **✏ Rename IRI** in the Property Editor instead; see [Workspace Tabs](Workspace-Tabs). |

## Tools

![The Tools menu](https://raw.githubusercontent.com/tsarkr/darkstar/main/wiki/images/en/08-menu-tools.png)
*The Tools menu: SHACL, Diff, CSV import — and one placeholder.*

| Item | What it does | How to use it / watch out |
|---|---|---|
| **Ontology Metrics** | — | ⚠ **Does nothing in the current version** (no window opens). For counts of classes, properties, individuals, and triples, use **Plugins → Entity Statistics** instead. |
| **🛡 SHACL** | Opens/activates the SHACL validation tab. | Load `samples/showcase.shacl.ttl` there; validation runs automatically and reports 3 intentional problems. See [Data Quality and IO](Data-Quality-and-IO). |
| **🔀 Diff** | Opens/activates the ontology Diff tab. | Compare your working copy against the saved file, Git HEAD, or an external file, and restore/revert individual axioms. See [Data Quality and IO](Data-Quality-and-IO). |
| **📊 Import CSV/TSV to RDF...** | Opens the CSV/TSV mapping import wizard. | Same as the File menu item. See [Data Quality and IO](Data-Quality-and-IO). |

## Window

![The Window menu](https://raw.githubusercontent.com/tsarkr/darkstar/main/wiki/images/en/09-menu-window.png)
*The Window menu reopens tabs and resets the layout.*

Under the heading `Show/Hide Tabs` (English in both language modes) there is one `👁 <tab name>` item per tab:

**Classes, Object Properties, Data Properties, Individuals, Graph View, Property Editor, History, SPARQL, DL Query, SHACL, Rules (custom rules), Diff.**

| Item | What it does | How to use it / watch out |
|---|---|---|
| **👁 \<tab name\>** | Brings that tab to the front; if the tab was closed, adds it back to the currently focused area. | ⚠ This is **not a toggle** — clicking never hides a tab. To close a tab, use the tab's own close control; reopen it here. ⚠ The **Source Editor is missing from this list** in the current version: if you close it, only **Reset Layout** brings it back. |
| **Reset Layout** | Restores the default layout: Classes left; Graph View/Source Editor/SPARQL/DL Query/SHACL/Rules/Diff center; Individuals/Object Properties/Data Properties/History below center; Property Editor right. | Use this whenever the layout gets tangled — or to recover a closed Source Editor. It does not change your ontology or file. |

Tabs can also be dragged to rearrange or split areas; see [Workspace Tabs](Workspace-Tabs) for what each tab does.

## Plugins

![The Plugins menu](https://raw.githubusercontent.com/tsarkr/darkstar/main/wiki/images/en/10-menu-plugins.png)
*The Plugins menu lists registered plugins by name.*

The Plugins menu lists every registered plugin by name — the two built-ins plus any external plugins loaded at startup. Clicking a name opens that plugin in a new tab. The menu shows names only (no descriptions or versions).

| Item | What it does |
|---|---|
| **Entity Statistics** | Built-in. Counts of total triples, classes, object properties, data properties, and individuals, with a **🔄 Refresh Data** button. Note: only entities with an explicit type declaration are counted, so a class known only through `subClassOf` may be missed. |
| **Health Checker** | Built-in. **🚀 Run Health Scan** reports isolated entities, entities missing labels, and empty classes — a warning list to review, with no automatic fixes. |
| *(external plugins)* | Any external plugins found at startup appear here too and open in their own tab. Loading happens once at startup, so restart Darkstar after installing one. See [Plugins, Settings and Help](Plugins-Settings-and-Help). |

## Help

![The Help menu](https://raw.githubusercontent.com/tsarkr/darkstar/main/wiki/images/en/11-menu-help.png)
*The Help menu: in-app help and the plugin development guide.*

| Item | What it does | How to use it / watch out |
|---|---|---|
| **Help** | Opens the in-app help window: short notes on File, Reasoning, Graph View, and Window. | ⚠ In the current version the help body is **English only** (even in Korean mode, only the window title changes), it doesn't cover CSV/SHACL/SPARQL/DL/Diff/plugins, and its statement that Darkstar saves only as Turtle is outdated — five formats are supported (see [Getting Started](Getting-Started)). This wiki is the complete reference. |
| **Plugin Development Guide** | Opens a guide to writing plugins, with its own 🇰🇷 한국어 / 🇺🇸 English toggle inside the window. | For developers, not everyday use. ⚠ In the current version it only explains built-in plugins, and its code example is missing a required method, so copying it as-is won't compile. External plugin details are in [Plugins, Settings and Help](Plugins-Settings-and-Help). |

There is no About dialog in the current version; version information for this wiki is **v0.3.1** (see the [Home](Home) page for download and homepage links).
