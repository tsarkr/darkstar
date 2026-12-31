> 🇰🇷 [한국어로 보기](KO-Getting-Started)

# Getting Started

This page takes you from downloading Darkstar **v0.3.1** to opening the sample ontology and understanding what every part of the main window does. If you only read one page, read this one; for every menu item in detail, see [Menus](Menus).

## 1. Install

Download the package for your operating system from [GitHub Releases](https://github.com/tsarkr/darkstar/releases).

### macOS

1. Download the macOS zip and unzip it. Inside is **Darkstar.app**.
2. Drag **Darkstar.app** into your **Applications** folder.
3. Open **Darkstar.app**. macOS says it could not verify the app. Click **Done** (not **Move to Trash**).
4. Go to **System Settings → Privacy & Security**, scroll down, and click **Open Anyway** next to the Darkstar message. Confirm with your password or Touch ID, then click **Open**.

On macOS 14 or earlier you can instead right-click (or Control-click) the app and choose **Open**. macOS 15 removed that shortcut.

> ⚠ In the current version the macOS build is **not notarized** by Apple, which is why Gatekeeper warns you on first launch. You only need to allow it once per downloaded version; afterwards Darkstar opens normally.

### Windows

1. Download the Windows zip and unzip it wherever you like (for example, your Documents folder).
2. Run the Darkstar executable inside the unzipped folder.

### Linux

1. Download the Linux `tar.gz` archive.
2. Extract it, for example: `tar -xzf darkstar-*.tar.gz`
3. Run the Darkstar executable inside the extracted folder.

### Build from source (optional)

If you have a Rust toolchain, you can build and run Darkstar from the [source repository](https://github.com/tsarkr/darkstar):

```bash
git clone https://github.com/tsarkr/darkstar
cd darkstar
cargo run --release
```

## 2. First launch: choose your language

1. Launch Darkstar. A splash screen shows for about two seconds.
2. On the very first launch, a **Welcome to Darkstar** screen asks for your interface language. Click **English** or **한국어**.
3. The main window opens immediately, and your choice is saved — you will not be asked again.

![First-launch language choice](https://raw.githubusercontent.com/tsarkr/darkstar/main/wiki/images/en/01-onboarding.png)
*First launch only: pick English or 한국어. You can change it later in File → Preferences.*

Notes:

- To change the language later, use **File → Preferences...** and the **Language** dropdown. The change applies immediately. (Some labels inside individual tabs stay in one language in the current version; the menus and most controls follow your choice.)
- Preferences also hold the dark-mode toggle, UI scale, and reasoner rule switches — see [Plugins, Settings and Help](Plugins-Settings-and-Help).
- There is no built-in tutorial. The fastest way to learn is the sample file in the next section plus the 10-minute tour on the [Home](Home) page.

## 3. Open the sample ontology

The examples in this wiki use `samples/darkstar_showcase.ttl` from the [repository](https://github.com/tsarkr/darkstar) — a small ontology about the 1919 March 1st Movement, with people such as SonByeonghui (손병희) and YuGwansun (유관순). If you don't have the `samples/` folder yet, download it from the repository first.

1. Choose **File → Open...**.
2. In the file dialog, select `darkstar_showcase.ttl` and confirm.
3. Darkstar loads the file and **runs reasoning automatically**. Watch the status bar at the bottom: it shows the file name, the triple count with the number of inferred triples, and a green **● Consistent** badge.
4. In the **Individuals** tab (below the center), expand a type group and click **손병희 (SonByeonghui)**. The Property Editor on the right shows his asserted facts in blue and inferred facts in green italic — for example, inferred types that were never typed into the file.

That's the core loop of Darkstar: open a file, reasoning fills in what follows logically, and you explore the result.

> ⚠ **Save your experiments on a copy.** Before editing the sample, use **File → Save As...** to save it under a new name, so the original stays clean for the next example.
>
> ⚠ **New/Open do not ask about unsaved changes.** In the current version, **File → New**, **File → Open...**, **Open Recent**, and **Revert to Saved** replace the current ontology immediately, even if you have unsaved edits. The "unsaved changes" confirmation only appears when you quit the app. Save first if your edits matter.

## 4. Anatomy of the main window

![The Darkstar main window](https://raw.githubusercontent.com/tsarkr/darkstar/main/wiki/images/en/02-main-window.png)
*The default layout with the sample ontology open.*

From top to bottom, left to right:

- **Menu bar** — nine menus: **File, Edit, View, Reasoner, Refactor, Tools, Window, Plugins, Help**. Every item is documented in [Menus](Menus). At the far right of the menu bar is the **global search** box (section 5 below).
- **Left: Classes** — the class hierarchy tree. Click a leaf class to select it; if a class has children, clicking its name only expands/collapses it, and you select the class itself via the ` (self)` row underneath. This is the single most common beginner confusion — see [Workspace Tabs](Workspace-Tabs).
- **Center: tab group** — **Graph View, Source Editor, SPARQL, DL Query, SHACL, Rules (custom rules), Diff**. Click a tab title to switch.
- **Below the center: Individuals, Object Properties, Data Properties, History** — individuals grouped by type, the two property hierarchies, and the undo/redo history list.
- **Right: Property Editor** — everything about the currently selected entity: its URI, label, annotations, axioms, asserted relations (blue), inferred relations (green), imported axioms (purple, read-only), and incoming relations. If nothing is selected it says "Select an entity to edit".
- **Bottom: status bar** — file state, format, triple counts, and consistency (section 6 below).

Tabs can be dragged to rearrange or split the layout. If you close a tab, reopen it from the **Window** menu. One exception in the current version: the **Source Editor is missing from the Window menu**, so if you close it, use **Window → Reset Layout** to get the default layout (including the Source Editor) back.

> ⚠ **There are almost no keyboard shortcuts in the current version.** Ctrl/Cmd+S, Ctrl/Cmd+O, Ctrl/Cmd+Z, and Ctrl/Cmd+F do nothing. Use the menus; undo/redo live in **Edit** and the **History** tab. The one exception is **⌘/Ctrl+Enter** inside the SPARQL, SHACL, and Rules editors, which runs/validates/applies there. There are also no right-click context menus anywhere in the app.

## 5. Global search

The search box at the right end of the menu bar (hint text `Search:`) filters as you type — no button to press, no separate results list.

![Global search filtering the workspace](https://raw.githubusercontent.com/tsarkr/darkstar/main/wiki/images/en/13-search.png)
*Typing filters the Classes/Properties/Individuals lists and highlights matches in the graph.*

How it works:

1. Click the search box and type part of a name, for example `손병`.
2. The Classes, Object/Data Properties, and Individuals lists shrink to matching entities (plus the path to them in the trees), and matching graph nodes get an orange ring and are shown first.
3. Clear the box to bring everything back.

Matching rules:

- Substring match, case-insensitive. `son` matches `SonByeonghui`.
- It searches the displayed label, the full URI, and **all `rdfs:label` values in any language** — so you can find SonByeonghui by typing `손병` even though his URI is in Latin letters.
- It does **not** search predicates, literal values, or comment text, and there is no regular-expression or Korean initial-consonant (초성) search.
- Avoid leading/trailing spaces: the lists do not trim your input, so ` 손병` may match nothing there.

## 6. Reading the status bar

![The status bar](https://raw.githubusercontent.com/tsarkr/darkstar/main/wiki/images/en/46-status-bar.png)
*Left: file and messages. Right: format, imports, triple counts, consistency.*

**Left side**

- A green `ℹ …` message appears for actions like opening or saving a file, and disappears after about 8 seconds.
- `📄 filename` shows the current file; a trailing `*` means you have unsaved changes.
- With no file open it shows `✨ Ready`.
- If the file changes on disk outside Darkstar, a warning appears: `⚠️ 파일이 외부에서 변경되었습니다!` (this message is Korean in both language modes in the current version) with **새로고침 (다시 로드)** (reload) and **무시** (ignore) buttons. ⚠ Reloading replaces your in-memory ontology **without confirmation** — unsaved edits are lost. When in doubt, save a copy first with Save As, or click ignore.

**Right side**

- The current file format label: `Turtle`, `N-Triples`, `RDF/XML`, `OWL/XML`, or `JSON-LD`.
- If the ontology imports others: `📦 imports N (+M triples)`. If some imports failed, this turns orange: `⚠ imports F/N failed`. Click it to open the imports window and see which IRI failed and why. (This label is English in both modes in the current version.)
- `Triples: A (+I inferred)` — **A** asserted triples you (or the file) stated, **I** additional triples the reasoner derived. If the inferred count is 0 right after opening a file, reasoning may be off — check **Reasoner → Auto-Reasoning**.
- The consistency badge: green **● Consistent** means no logical contradictions were found. Red **● Inconsistent** means there are contradictions; click it to open the Inconsistency window, which lists each violated rule and the conflicting triples. While inconsistent, reasoning results are incomplete until you fix the axioms and re-run.

## 7. File formats: opening and saving

Darkstar opens and saves five RDF formats:

| Format | Typical extensions | Open | Save |
|---|---|---|---|
| Turtle | `.ttl`, `.n3` | ✅ | ✅ |
| RDF/XML | `.owl`, `.rdf`, `.xml` | ✅ | ✅ |
| OWL/XML | `.owx` | ✅ | ✅ |
| JSON-LD | `.jsonld`, `.json` | ✅ | ✅ |
| N-Triples | `.nt` | ✅ | ✅ |

**Opening**

1. **File → Open...** and pick a file. The dialog filter is `OWL / RDF / JSON-LD` (`owl, owx, rdf, xml, ttl, n3, nt, jsonld, json`).
2. Darkstar detects the format from the **file content**, not just the extension, so a Turtle file named `.owl` still opens correctly.
3. Reasoning runs automatically after loading. If `owl:imports` cannot be resolved, the imports window opens so you can see what failed.
4. Manchester syntax and OWL Functional syntax files are **rejected** with an error message in the current version — convert them to one of the five formats first (for example, in Protégé, save as Turtle or RDF/XML).

**Saving**

- **File → Save** overwrites the current file **in the format detected when it was opened** — even if the extension suggests something else. If no file is open yet, Save behaves like Save As.
- **File → Save As...** chooses the format **by the extension you type**: `.ttl` Turtle, `.owl`/`.rdf` RDF/XML, `.owx` OWL/XML, `.jsonld` JSON-LD, `.nt` N-Triples. An unknown extension falls back to Turtle. The default file name is `ontology.ttl`.
- **File → Export Inferred Graph...** writes asserted **plus inferred** triples to a separate file (default `inferred.ttl`) without changing your working file or the recent-files list. Use this when you want to share the reasoner's conclusions.

**What is (and isn't) in the saved file — please read**

- Only **asserted** triples are saved by Save/Save As. Inferred triples are recomputed on load, so they don't need to be stored — but if another tool must see them, use Export Inferred Graph.
- Axioms from **imported** ontologies (`owl:imports`) are used for reasoning and browsing but are **not** copied into your file. The `owl:imports` declaration itself is kept.
- Applying changes in the Source Editor, SPARQL Update, CSV import, etc. changes the in-memory ontology only. **Nothing reaches disk until you Save** — watch for the `*` in the status bar.
- Recently opened files (up to 5) are under **File → Open Recent**. Entries stay in the list even if the file was moved or deleted; clicking one then just shows an error.

## 8. Where to go next

- Every menu item explained: [Menus](Menus)
- Editing classes, properties, individuals, and axioms: [Workspace Tabs](Workspace-Tabs)
- The 10-minute guided tour: [Home](Home)
