# Darkstar — OWL 2 RL Ontology Editor & Reasoner

<p align="center">
  <img src="assets/logo.png" width="260" alt="Darkstar logo">
</p>

<p align="center">
  <b>A native, Rust-powered ontology editor with explainable reasoning, SPARQL 1.1, SHACL validation, custom rules, and graph visualization.</b><br>
  <a href="https://github.com/tsarkr/darkstar/releases">Download</a> ·
  <a href="https://tsar.kr/darkstar/">Website</a> ·
  <a href="samples/README.md">10-minute tour</a> ·
  <a href="#한국어">한국어</a>
</p>

<p align="center">
  <img src="docs/assets/screenshot-graph.png" width="820" alt="Darkstar graph view">
</p>

---

## Quick start

```bash
git clone https://github.com/tsarkr/darkstar.git
cd darkstar
cargo run --release
```

Then **File → Open** [`samples/darkstar_showcase.ttl`](samples/darkstar_showcase.ttl) and follow the [sample walkthrough](samples/README.md). It covers reasoning, explanations, SHACL, custom rules, CSV import, queries, pathfinding and diff in about ten minutes.

Prebuilt binaries for macOS (Apple Silicon), Windows and Linux are on the [Releases](https://github.com/tsarkr/darkstar/releases) page.

---

## Features

### 🧠 Reasoning you can explain
- **Parallel OWL 2 RL forward chaining** ([Rayon](https://github.com/rayon-rs/rayon)): class & property hierarchies, domain/range, inverse, transitive, property chains, `owl:hasKey`, `owl:sameAs` equality, `intersectionOf` / `unionOf`, `someValuesFrom` / `allValuesFrom`, disjointness, and asymmetric/irreflexive checks.
- **Explanations**: every inferred triple has a proof tree that shows the rule and premises, all the way down to asserted axioms.
- **Custom SWRL / Datalog rules** *(new)*: write rules like `ex:Person(?x) ^ ex:age(?x, ?a) ^ ?a >= 19 -> ex:Adult(?x)`. They reach a joint fixpoint with OWL 2 RL, and explanations cover both.

### ✅ Data quality
- **SHACL Core validator** *(new)*: node and property shapes; cardinality, datatype, range, pattern, `sh:in`, `sh:closed`; logical constraints (`and`/`or`/`not`/`xone`); qualified shapes; and complex property paths. Results show up as Violation, Warning or Info, offending nodes are highlighted in the graph, and reports export to TSV or Turtle.
- **Shape generator**: drafts SHACL shapes from your ontology's domains, ranges and datatypes.
- **Consistency checks**: `owl:Nothing`, disjoint classes, `owl:differentFrom` clashes.

### 🔍 Query
- **SPARQL 1.1** (Oxigraph `spargebra` + `spareval`): SELECT / ASK / CONSTRUCT / DESCRIBE.
- **SPARQL Update** *(new)*: INSERT DATA, DELETE DATA, DELETE/INSERT WHERE and CLEAR, with a **Dry Run** preview. Each update is one undoable step. Results export to CSV, TSV or JSON.
- **DL Query** in Manchester syntax: `worksAt some Organization`, `Person and not Activist`, with sub-, super- and equivalent classes.

### 🌌 Graph
- Six layouts (force-directed, hierarchical, radial, circular, concentric, grid) with collision-free physics and curved bidirectional edges.
- **Shortest-path finder** *(new)*: search between any two nodes by IRI, local name or label.
- **Export** *(new)*: SVG, GraphML (Gephi, yEd), Cytoscape JSON, and PNG screenshots.

### 📂 Data in, data out
- **Formats**: Turtle, RDF/XML (`.owl`/`.rdf`), N-Triples, **OWL/XML** (`.owx`) *(new)*, **JSON-LD** *(new)*.
- **CSV/TSV → RDF wizard** *(new)*: detects delimiters and column types, maps columns to predicates, splits multi-value cells, and handles quoted fields. The whole import is a single undoable batch.
- **Semantic Diff & Merge** *(new)*: compare against the saved file, Git `HEAD`, or any external file. Blank-node restrictions are canonicalized, so re-serializing produces zero false diffs. You can revert or cherry-pick individual axioms.
- `owl:imports` resolution (local, remote, catalog), plus undo/redo with a history timeline.

### 🖥️ Workspace
- Dockable tabs (Classes, Properties, Individuals, Graph, Source, SPARQL, DL Query, SHACL, Rules, Diff, History) via `egui_dock`.
- Integrated Turtle source editor with live validation.
- Native plugins loaded at runtime (`.dylib` / `.so` / `.dll`). See the [plugin guide](docs/EXTERNAL_PLUGINS.md).
- Dark and light themes, UI scaling, and a bilingual interface (English / 한국어).

---

## Samples

| File | What it demonstrates |
|---|---|
| [`samples/darkstar_showcase.ttl`](samples/darkstar_showcase.ttl) | OWL 2 RL inferences (8 rule families), `hasKey` → `sameAs`, plus 3 planted data errors |
| [`samples/showcase.swrl`](samples/showcase.swrl) | Custom rules that chain with OWL reasoning |
| [`samples/showcase.shacl.ttl`](samples/showcase.shacl.ttl) | SHACL shapes that catch exactly the planted errors |
| [`samples/showcase_people.csv`](samples/showcase_people.csv) | CSV import that links new rows into the existing graph |

Every result in the walkthrough is checked by `cargo test samples_tests`.

---

## Development

```bash
cargo test            # unit + sample regression tests
cargo run --release -- --bench path/to/file.ttl   # headless parse + reasoning benchmark
./package.sh          # build installers (.dmg/.app, AppImage/.deb, .msi) via cargo-packager
```

**Stack:** Rust 2021 · [egui](https://github.com/emilk/egui) / eframe / egui_dock · [Sophia](https://github.com/pchampin/sophia_rs) · [Oxigraph](https://github.com/oxigraph/oxigraph) `spargebra` / `spareval` / `oxrdf` · Rayon · Tokio · libloading

---

<a name="한국어"></a>
## 한국어

**Darkstar**는 Rust로 만든 네이티브 OWL 2 RL 온톨로지 편집기이자 추론기입니다. 설명 가능한 추론, SPARQL 1.1, SHACL 검증, 커스텀 규칙, 그래프 시각화를 한 앱에서 제공합니다.

### 빠른 시작

```bash
git clone https://github.com/tsarkr/darkstar.git && cd darkstar
cargo run --release
```

**File → Open**으로 [`samples/darkstar_showcase.ttl`](samples/darkstar_showcase.ttl)을 연 뒤 [샘플 둘러보기](samples/README.md)를 따라가세요. 약 10분이면 모든 기능을 확인할 수 있습니다.

### 주요 기능

| 영역 | 기능 |
|---|---|
| 🧠 추론 | Rayon 병렬 OWL 2 RL 전방 추론, 모든 추론 결과의 **증명 트리(설명)**, **커스텀 SWRL/Datalog 규칙**(OWL 추론과 함께 고정점까지 반복) |
| ✅ 품질 | **SHACL Core 검증**(카디널리티, 데이터타입, 패턴, 논리·한정 제약, 복합 경로), 스키마 기반 Shape 자동 생성, 일관성 검사 |
| 🔍 쿼리 | SPARQL 1.1 SELECT/ASK/CONSTRUCT/DESCRIBE, **SPARQL Update + Dry Run 미리보기**(실행 취소 가능), Manchester 구문 DL Query |
| 🌌 그래프 | 6가지 레이아웃, 충돌 방지 물리 시뮬레이션, **최단 경로 탐색**, **SVG/GraphML/Cytoscape 내보내기** |
| 📂 입출력 | Turtle, RDF/XML, N-Triples, **OWL/XML**, **JSON-LD**, **CSV/TSV → RDF 일괄 변환 마법사**, **의미론적 Diff & Merge**(저장본, Git HEAD, 외부 파일 대비), `owl:imports` |
| 🖥️ 작업 환경 | 도킹 탭 UI, Turtle 소스 편집기, 런타임 네이티브 플러그인, 다크/라이트 테마, 한/영 UI |

### 개발

```bash
cargo test     # 단위 테스트 + 샘플 회귀 테스트
./package.sh   # 설치 파일 생성 (cargo-packager)
```

---

## License

TBD

## Author

**Gyungmin** ([@tsarkr](https://github.com/tsarkr)). Issues and pull requests are welcome.
