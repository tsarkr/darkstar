[한국어](KO-Reasoning-and-Rules) · [Home](Home) · [Getting Started](Getting-Started)

# Reasoning and Rules

> Applies to Darkstar **v0.3.1**. Examples use `samples/darkstar_showcase.ttl` and `samples/showcase.swrl`. Open the showcase file with **File → Open...** first; reasoning runs automatically. See [Getting Started](Getting-Started) and [Workspace Tabs](Workspace-Tabs).

## What is reasoning, in plain words?

An ontology file only contains the facts somebody **wrote down**. Those are called **asserted** facts. But written-down facts usually imply more facts that nobody bothered to type:

- The file says 유관순 (Yu Gwan-sun) is an Activist, and Activist is a subclass of Person. Nobody wrote "유관순 is a Person", but it obviously follows.
- The file says 손병희 (Son Byeong-hui) founded 천도교 (Cheondogyo), and Founder is *defined* as "anyone who founded some Organization". So 손병희 is a Founder, even though the file never says so directly.

**Reasoning** is the process of working out those implied facts automatically. The extra facts are called **inferred** facts. In Darkstar you can always tell them apart: inferred facts are shown in **green** (green predicate and italic object in the Property Editor, green arrows in the [Graph View](Graph-View)), and they are **not written into your file** when you save normally. They are recomputed from the asserted facts every time. If you change an asserted fact, the inferred facts change with it — that is the point.

**OWL 2 RL** is the name of the rule set Darkstar uses. OWL is the standard language for ontologies; "2 RL" is a profile (a well-defined subset) designed so that reasoning can be done by applying rules repeatedly until nothing new appears — a *fixpoint*. You do not need to learn the theory to use Darkstar. You only need three habits:

1. Look for green facts — those are the reasoner's conclusions.
2. Click the **?** next to a green fact to see *why* it follows (the Explanation window, below).
3. If a conclusion surprises you, the cause is always some asserted fact or axiom. Fix that, not the green fact (green facts cannot be edited directly).

A note on limits, so you are not misled: OWL 2 RL is deliberately a subset of full OWL. Some things a full OWL DL reasoner (such as HermiT in Protégé) can decide are outside RL, and Darkstar's DL Query tab says so explicitly for complex expressions. For everyday classification, inverse relations, property chains, keys, and similar modelling, RL covers a great deal — as the sample shows.

## Automatic and manual reasoning

By default, reasoning is **automatic**: it runs when you open a file and re-runs after edits, so green facts are always up to date.

Check that it worked:

1. Open `darkstar_showcase.ttl`.
2. Look at the status bar at the bottom. It shows `Triples: A (+I inferred)` — asserted triples plus how many were inferred — and a green **● Consistent** badge.
3. Select 손병희 in the Individuals tab. In the Property Editor, **Founder** appears under Inferred types in green italic.

The **Reasoner** menu controls this:

- **Start Reasoner** — run OWL 2 RL reasoning now (honouring the rule toggles in Preferences, below).
- **Synchronize Reasoner** — in the current version this runs exactly the same reasoning as Start Reasoner. The two names are duplicates; either one works.
- **Auto-Reasoning** (checkbox, on by default) — when on, edits trigger re-reasoning automatically. When off, nothing is recomputed until you run Start/Synchronize Reasoner yourself. Turning it off can help while making many edits to a large ontology, but remember to run the reasoner before trusting green facts or the inferred count in the status bar.
- **⚙ Rules** — opens/activates the custom Rules tab (see [Custom SWRL rules](#custom-swrl-rules) below).

> **In the current version,** there is no "Stop Reasoner" menu item, despite the name existing in the language files. Reasoning runs to completion when triggered; use Auto-Reasoning off if you want control over *when* it runs.

Saving interacts with reasoning in one important way: **File → Save** writes asserted facts only. Inferred facts and imported axioms are not included. If you deliberately want a file containing asserted + inferred facts (for example to hand to a tool without a reasoner), use **File → Export Inferred Graph...**, which writes a separate file (default `inferred.ttl`) and leaves your working file unchanged. See [Data Quality and IO](Data-Quality-and-IO).

## What the reasoner derives from the sample: 8 facts

Open the showcase and you should be able to find all eight of these green facts. They are a good tour of what OWL 2 RL does. Rule IDs such as `cls-svf1` are the standard OWL 2 RL rule names; you will see them again in the Explanation window.

| # | Inferred fact | Why it follows (rule) | Where to see it |
|---|---|---|---|
| 1 | 손병희 `a` **Founder** (창립자) | Founder is defined as "founded *some* Organization" (`cls-svf1` + `cax-eqc`), and 손병희 founded 천도교. | Select 손병희 → Inferred types |
| 2 | 인력거꾼 김씨 `a` **PatriotWorker** (애국 노동자) | PatriotWorker is the intersection Laborer ⊓ Activist (`cls-int1`), and he is stated as both. | Select 인력거꾼 김씨 → Inferred types |
| 3 | 인력거꾼 김씨 `owl:sameAs` 김아무개 | Person has a key: `registrationNumber` (`prp-key`). Both records share `"1919-010"`, so they are the same person under an alias and a real name. | Select either one → Property Assertions (green) |
| 4 | 김아무개 `worksAt` 종로 운수회사 | Once two individuals are `sameAs`, their facts merge (`eq-rep`): the worksAt stated for 인력거꾼 김씨 now also holds for 김아무개. | Select 김아무개 → Property Assertions (green) |
| 5 | 이철수 `worksAt` 종로 운수회사 | `employs` is the inverse of `worksAt` (`prp-inv`), and the file states 종로 운수회사 `employs` 이철수. | Select 이철수 → Property Assertions (green) |
| 6 | 인력거꾼 김씨 `hasColleague` 이철수 | `hasColleague` is a property chain worksAt ∘ employs (`prp-spo2`): he works at a company that employs 이철수. | Select 인력거꾼 김씨 → Property Assertions (green) |
| 7 | 종로 운수회사 `partOf` 조선노동연맹 | `partOf` is transitive (`prp-trp`): 종로 운수회사 partOf 서울 운수조합 partOf 조선노동연맹. | Select 종로 운수회사 → Property Assertions (green) |
| 8 | 유관순 `a` **Person** (인물) | Activist ⊑ Person (`cax-sco`), and 유관순 is stated as an Activist. | Select 유관순 → Inferred types |

Two lessons hide in this table. First, inferred facts can chain: fact 3 (sameAs) feeds fact 4 (merged worksAt), and fact 5 (inverse) feeds fact 6 (colleague chain). The reasoner keeps applying rules until no new fact appears. Second, none of these eight facts is in the file — open the Source Editor and search; you will not find them. They exist only as conclusions.

## The Explanation window: reading a proof

![Explanation window with justification and derivation](https://raw.githubusercontent.com/tsarkr/darkstar/main/wiki/images/en/40-explanation.png)

Every green fact can explain itself. Entry points: the **?** button next to an inferred type/superclass or inferred assertion in the Property Editor, **🔍 Explain** in the Rules tab, **🔍 Explain** on inferred rows in the Diff tab, and **?** in the Inconsistency window. There is no standalone "Explain" button elsewhere.

Try it with the most interesting sample fact:

1. Select **손병희** in the Individuals tab.
2. In the Property Editor, find **Founder** under Inferred types and click its **?**.
3. The Explanation window opens. At the top is the target triple (손병희, type, Founder) and a status line. For an inferred fact it reports how many reasoning steps and how many justification axioms were involved.
4. **Justification** (근거 공리) lists the asserted/imported axioms the proof rests on — here, facts such as 손병희 founded 천도교, 천도교 is an Organization, and the definition of Founder. Icons distinguish axioms from your file (📄) from imported ones (📦). Clicking an axiom's IRI selects that entity.
5. **Derivation** (유도 과정) shows the step-by-step tree: each step names the OWL 2 RL rule used, such as `[cls-svf1]` and `[cax-eqc]`, and hovering a rule shows an explanation tooltip. The tree is collapsible and starts expanded to about 3 levels.

How to read it as a beginner: start from the Justification list. Those are the written-down facts you would have to change if you disagree with the conclusion. Then skim the Derivation from the leaves upward: each step combines facts below it using one named rule, ending at the target fact at the top.

Other status lines you may see: the fact is directly asserted (📄), it comes from an import (📦), it does not hold, or — rarely — the derivation could not be reconstructed (⚠). The window recomputes automatically if the ontology changes while it is open.

> **In the current version,** the explanation shows *one* derivation path. Another path to the same fact may exist; the justification shown is sufficient, not necessarily unique. There is also no copy/export button for explanations.

## The Inconsistency window: when facts contradict each other

![Inconsistency window listing a violated rule](https://raw.githubusercontent.com/tsarkr/darkstar/main/wiki/images/en/41-inconsistency.png)

Sometimes asserted facts contradict the axioms: for example, an individual belonging to two disjoint classes, or being `owl:sameAs` and `owl:differentFrom` the same individual. Darkstar then marks the ontology inconsistent: the status-bar badge turns red (**● Inconsistent**), and reasoning stops producing conclusions from the contradiction — in classical logic, anything follows from a contradiction, so the only useful move is to fix it.

1. Click the red **● Inconsistent** badge in the status bar.
2. The Inconsistency window lists each problem: the violated rule ID (for example `cls-dj` for disjoint classes, `cls-nothing` for an individual of `owl:Nothing`, `prp-irp` for an irreflexive property used on itself, `prp-asyp` for an asymmetric property asserted both ways, `eq-diff1` for sameAs + differentFrom), a description, and the conflicting triples.
3. Click **?** next to a conflicting triple to open its Explanation and see which asserted axioms are responsible.
4. Fix the cause in the Property Editor or Source Editor: remove or correct one of the conflicting asserted facts/axioms. Green facts cannot be edited; always fix the written-down facts underneath.
5. Re-run reasoning (automatically if Auto-Reasoning is on, otherwise Reasoner → Start Reasoner) and confirm the badge is green again.

The showcase file as shipped has no inconsistency, so to practise, work on a **copy**: for example, state that 유관순 is `owl:differentFrom` herself via Same/Different sections after adding a sameAs, or make a class disjoint with Activist and put 유관순 in it. Then watch the badge turn red, open the window, and undo your change from the History tab. If there is no inconsistency, the window simply says so — but note that with a green badge there is effectively no entry point to open it, which is fine: green means nothing to fix.

## Reasoner rule toggles in Preferences

![Preferences window with reasoner rule toggles](https://raw.githubusercontent.com/tsarkr/darkstar/main/wiki/images/en/34-preferences.png)

Open **File → Preferences...**. Under **Reasoner Rules** there are six checkboxes, all on by default:

| Toggle | What it controls |
|---|---|
| Enable Equality Rules | `owl:sameAs` reasoning and fact merging (sample facts 3–4). |
| Enable Property Chains | Property chain axioms such as worksAt ∘ employs → hasColleague (fact 6). |
| Enable Class Expressions | Restrictions, intersections, and equivalent-class definitions (facts 1–2). |
| Enable Cardinality & Restrictions | Cardinality and restriction-related rules. |
| Enable Datatype Semantics | Datatype reasoning (the Korean label also mentions keys). |
| Enable Schema Reasoning | Subclass/subproperty and domain/range schema-level inference (fact 8 and friends). |

How to use them:

1. Uncheck a group only when you have a reason — for example, to test whether a surprising conclusion depends on equality reasoning, or to speed up reasoning on a very large ontology.
2. Changes are saved immediately (there is no OK button). If Auto-Reasoning is on, reasoning re-runs and the graph refreshes; if it is off, run the reasoner manually to see the effect.
3. Watch the status bar inferred count and the green facts change. For instance, turning off Equality Rules makes the sameAs merge (facts 3–4) disappear.
4. Turn everything back on for normal work, so your results match standard OWL 2 RL expectations.

Beginners should normally leave all six on. They exist for diagnosis and performance, not as everyday settings. Other Preferences items (dark mode, UI scale, language) are covered in [Plugins, Settings and Help](Plugins-Settings-and-Help).

## Custom SWRL rules

OWL 2 RL covers standard ontology reasoning, but sometimes your domain has its own rules: "a parent's brother is an uncle", "anyone 19 or older is an Adult". Darkstar lets you add such rules in a SWRL-like syntax in the **Rules** tab (open it via **Reasoner → ⚙ Rules** or the Window menu). Custom rules and OWL 2 RL run together to a joint fixpoint, so each can feed the other, and explanations span both.

![Rules tab with editor, rule list, and inferred facts](https://raw.githubusercontent.com/tsarkr/darkstar/main/wiki/images/en/31-rules.png)

### Syntax

A rule file looks like this (this is the sample `showcase.swrl`, explained below):

```text
@prefix ex: <http://darkstar.io/demo#> .

[uncle-rule]
  ex:hasParent(?x, ?p) ^ ex:hasBrother(?p, ?u) -> ex:hasUncle(?x, ?u) .
```

The pieces:

- `@prefix ex: <...#> .` declares a namespace prefix, like Turtle. Built-in prefixes `rdf:`, `rdfs:`, `owl:`, `xsd:`, `sh:`, and `swrlb:` are available without declaring them.
- `[uncle-rule]` is the rule's name in square brackets. Names appear in the rule list and in explanations, so choose meaningful ones.
- The left side is the **condition** (body): atoms joined by `^` (you may also write `,` or `&&`). Read it as "if all of these hold…".
- `->` separates condition from conclusion (you may also write `=>` or `→`).
- The right side is the **conclusion** (head): what to infer when the condition matches. The rule ends with a `.`.
- **Class atom:** `ex:Person(?x)` means "?x is a Person". **Property atom:** `ex:hasParent(?x, ?p)` means "?x hasParent ?p". Variables start with `?` and must match consistently across the rule.
- **Comparisons:** `?a >= 19`, and string built-ins such as `swrlb:contains`, `swrlb:startsWith`, `swrlb:matches`.
- **Contradiction:** concluding `owl:Nothing(?x)` marks matching individuals as inconsistent — a way to write integrity checks as rules.

> **In the current version,** the Rules tab's built-in examples use `ex:` for `http://example.org/`, which is **not** the sample namespace `http://darkstar.io/demo#`. If you copy an example to use with the showcase, fix the prefix first, or the rule will silently match nothing.

### Worked example: `showcase.swrl`

With the showcase ontology open:

1. Open the **Rules** tab (Reasoner → ⚙ Rules).
2. Click **📂 Load** and choose `samples/showcase.swrl`. Loading activates the rules and applies them automatically.
3. If you edit the text instead, click **▶ Apply & Reason** (or press Ctrl/Cmd+Enter while focused in the editor). Note that Apply & Reason force-enables the whole rule set.
4. Look at **Parsed Rules (3)**: `uncle-rule`, `adult-rule`, and `youth-activist`, each with a checkbox.
5. Look at the table **🧠 Inferred Facts from Custom Rules**. You should see the conclusions below. Facts already asserted in the file are excluded from this table, and the same fact derived by two rules can appear twice.
6. Click **🎯** on a row to focus that entity in the graph, or **🔍 Explain** to open the Explanation window — notice how the proof can mix your rule with OWL 2 RL steps.

The three rules and what they derive:

```text
[uncle-rule]
  ex:hasParent(?x, ?p) ^ ex:hasBrother(?p, ?u) -> ex:hasUncle(?x, ?u) .

[adult-rule]
  ex:Person(?x) ^ ex:age(?x, ?a) ^ ?a >= 19 -> ex:Adult(?x) .

[youth-activist]
  ex:Activist(?x) ^ ex:age(?x, ?a) ^ ?a >= 0 ^ ?a < 19 -> ex:YouthActivist(?x) .
```

| Inferred fact | How |
|---|---|
| 유관순 `hasUncle` 유중무 | `[uncle-rule]`: her parent 유중권 has a brother 유중무. |
| 유관순 `hasRelative` 유중무 | `[uncle-rule]` then OWL `prp-spo1`: `hasUncle` ⊑ `hasRelative`, so the custom conclusion feeds standard reasoning. |
| 손병희 `a` **Adult**; 김아무개 `a` **Adult** | OWL `cax-sco` first derives Person membership, then `[adult-rule]` applies (ages 58 and 25). Standard reasoning feeds the custom rule. |
| 유관순 `a` **YouthActivist** | `[youth-activist]`: Activist, age 17. |

This two-way feeding is the key idea: you do not run "OWL first, then rules" as separate steps. Darkstar alternates until neither engine finds anything new.

Writing your own rule, step by step:

1. In the Rules editor, keep the `@prefix ex: <http://darkstar.io/demo#> .` line for the showcase.
2. Add a named rule, for example: `[knows-activist] ex:knows(?x, ?y) ^ ex:Activist(?y) -> ex:Activist(?x) .` — "anyone who knows an activist is an activist" (a toy rule; it would classify people who merely know 유관순, so treat it as an experiment on a copy).
3. Click **▶ Apply & Reason**.
4. Check the Parsed Rules list and the inferred-facts table, then select an affected individual and look for the new green type. Click **🔍 Explain** to verify the proof uses your rule.
5. If parsing fails, fix the syntax and apply again. Note that in the current version a parse error can leave the previous rule list on screen, so confirm the list actually changed.
6. Use **💾 Save** to write the rules to a file (default `custom_rules.swrl`). Successfully applied rule text and its enabled state are also stored in settings, so they survive restarting Darkstar.

The tab also has an **Examples** combo (family/age classification, colleague `!=`, string tagging with `swrlb:`, integrity contradiction with `owl:Nothing`). Choosing an example replaces the editor buffer without asking and does not apply it automatically — review it, fix prefixes, then Apply & Reason. A grammar help (ⓘ) is available in the tab; in the current version its text is in Korean.

### Turning rules on and off

There are two levels of switch:

- **Whole rule set:** the **Enabled** checkbox ("include in rule engine") at the top of the Rules tab. Uncheck it to reason with OWL 2 RL only; your rule text is kept.
- **Individual rules:** each rule in the Parsed Rules list has its own checkbox. Toggling one re-runs reasoning immediately, so you can watch its conclusions appear and disappear. For example, uncheck `uncle-rule` and both `hasUncle` and the chained `hasRelative` conclusion vanish; check it again and they return.

Remember the interaction with Apply: clicking **▶ Apply & Reason** force-enables the whole set. If you had deliberately disabled rules, re-check the Enabled box and individual checkboxes after applying.

## Common beginner confusions

- **"Green facts are not in my saved file."** Correct: Save writes asserted facts only. Use File → Export Inferred Graph... if you need inferred facts in a file.
- **"I cannot edit or delete a green fact."** It is a conclusion, not stored data. Change the asserted facts/axioms in its Explanation justification.
- **"Start Reasoner and Synchronize Reasoner seem identical."** In the current version they are the same operation.
- **"Nothing re-reasoned after my edit."** Auto-Reasoning is probably off in the Reasoner menu. Turn it on, or run Start Reasoner manually.
- **"My SWRL rule matches nothing."** Check the prefix: examples use `http://example.org/`, the showcase uses `http://darkstar.io/demo#`. Also confirm the rule set is Enabled and the rule's own checkbox is on.
- **"The badge turned red."** Your asserted facts contradict an axiom. Click the badge, read the violated rule, fix an asserted fact, and re-reason.
- **"Functional property did not merge two individuals."** In the current version Functional characteristics are stored but not used by the reasoner. Keys (`owl:hasKey`) do merge, as sample fact 3 shows.

## See also

- [Home](Home) · [Getting Started](Getting-Started) · [Menus](Menus)
- [Workspace Tabs](Workspace-Tabs) — where green facts appear in the Property Editor
- [Graph View](Graph-View) — green inferred edges and focus mode
- [Queries](Queries) · [Data Quality and IO](Data-Quality-and-IO) · [Plugins, Settings and Help](Plugins-Settings-and-Help)
