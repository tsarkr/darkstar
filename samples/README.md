# Darkstar Showcase Samples

A 10-minute tour of every Darkstar feature, built on a small ontology of the 1919 Independence Movement in Seoul.
1919년 3·1 운동 소재의 작은 온톨로지로 Darkstar의 모든 기능을 10분 안에 둘러보는 샘플입니다.

| File | 용도 | Used in |
|---|---|---|
| [`darkstar_showcase.ttl`](darkstar_showcase.ttl) | 메인 온톨로지 (T-Box + A-Box + 의도된 오류 데이터) | File → Open |
| [`showcase.swrl`](showcase.swrl) | 커스텀 SWRL 규칙 3개 | **Rules** tab |
| [`showcase.shacl.ttl`](showcase.shacl.ttl) | SHACL Shapes | **SHACL** tab |
| [`showcase_people.csv`](showcase_people.csv) | CSV 일괄 변환 데이터 (따옴표 필드, 다중 값 셀 포함) | File → Import CSV/TSV |

> Every result below is asserted by [`src/samples_tests.rs`](../src/samples_tests.rs) (`cargo test samples_tests`).
> 아래의 모든 결과는 테스트로 검증됩니다.

---

## 1. OWL 2 RL reasoning & explanations · 추론과 설명

Open `darkstar_showcase.ttl`. Reasoning runs automatically.
파일을 열면 추론이 자동 실행됩니다. **Individuals** 탭에서 추론된 트리플을 선택하면 **Explain** 뷰에 증명 트리가 표시됩니다.

| Inferred fact | Rule(s) |
|---|---|
| 손병희 `a` **Founder** | `cls-svf1` + `cax-eqc` (founded *some* Organization) |
| 인력거꾼 김씨 `a` **PatriotWorker** | `cls-int1` (Laborer ⊓ Activist) |
| 인력거꾼 김씨 `owl:sameAs` 김아무개 | `prp-key` (같은 `registrationNumber`) |
| 김아무개 `worksAt` 종로 운수회사 | `eq-rep` (sameAs로 사실 병합) |
| 이철수 `worksAt` 종로 운수회사 | `prp-inv` (employs ⁻¹) |
| 인력거꾼 김씨 `hasColleague` 이철수 | `prp-spo2` (worksAt ∘ employs) |
| 종로 운수회사 `partOf` 조선노동연맹 | `prp-trp` (transitive) |
| 유관순 `a` Person | `cax-sco` (Activist ⊑ Person) |

## 2. Custom SWRL rules · 커스텀 규칙

**Rules** tab → **📂 Load** `showcase.swrl` → **▶ Apply & Reason**.
Custom rules and OWL 2 RL run to a joint fixpoint, and explanations span both.
커스텀 규칙과 OWL 2 RL이 함께 고정점까지 반복되며, 설명 트리도 두 엔진을 넘나듭니다.

| Inferred fact | Chain |
|---|---|
| 유관순 `hasUncle` 유중무 | `[uncle-rule]` |
| 유관순 `hasRelative` 유중무 | `[uncle-rule]` → `prp-spo1` |
| 손병희, 김아무개 `a` **Adult** | `cax-sco` → `[adult-rule]` |
| 유관순 `a` **YouthActivist** | `[youth-activist]` |

## 3. SHACL validation · 데이터 품질 검증

**SHACL** tab → **📂 Load** `showcase.shacl.ttl` → **▶ Validate**.
Exactly the three planted issues are reported (offending nodes are also highlighted in the Graph view):
의도적으로 넣은 오류 3건만 정확히 검출됩니다.

| Focus node | Severity | Issue |
|---|---|---|
| `ex:BrokenRecord` | Violation | `ex:age -3` < `sh:minInclusive 0` |
| `ex:BrokenRecord` | Violation | `"ABC"` ≠ pattern `YYYY-NNN` |
| `ex:UnnamedLaborer` | Warning | missing `rdfs:label` |

Tip: **✨ Generate from Schema** drafts shapes from your own ontology's domains, ranges and datatypes.

## 4. Queries · 쿼리

**DL Query** tab (Manchester syntax):

```
worksAt some Organization
```
→ 인력거꾼 김씨, 김아무개, 이철수, UnnamedLaborer (asserted + inverse + sameAs).

**SPARQL** tab:

```sparql
PREFIX ex: <http://darkstar.io/demo#>
SELECT DISTINCT ?a ?b WHERE { ?a ex:hasColleague ?b FILTER(?a != ?b) } ORDER BY ?a ?b
```

SPARQL Update also works. Use **🔍 Dry Run** to preview the change, then commit it as one undoable step:

```sparql
PREFIX ex: <http://darkstar.io/demo#>
DELETE { ?p ex:age ?a } INSERT { ?p ex:age 30 } WHERE { ?p ex:age ?a FILTER(?a < 0) }
```

## 5. CSV/TSV → RDF bulk import · CSV 일괄 변환

**File → 📊 Import CSV/TSV to RDF…** → load `showcase_people.csv`, then set:

| Setting | Value |
|---|---|
| Base namespace | `http://darkstar.io/demo#` |
| Target class | `Activist` |
| `role` column → split delimiter | `;` |

Columns are auto-detected: `id` → subject IRI, `name` → `rdfs:label`, `age` → `xsd:integer`, `memberOf`/`knows` → object IRIs.
After import (with the step 2 rules loaded), 4 new activists join the graph: 김구 · 안창호 · 이승훈 become **Adult**, and the 16-year-old student becomes **YouthActivist**.
가져온 행은 기존 규칙과 추론에 바로 합류합니다. 따옴표 필드 `"김구, 백범"`도 올바르게 처리됩니다.

## 6. Graph tools · 그래프 도구

- **🧭 Pathfind**: 두 노드 사이 최단 경로를 찾습니다 (IRI, 로컬 이름 또는 라벨로 입력).
  CSV 가져오기 후 예: `P103 → SonByeonghui → Cheondogyo`, `P102 → P101 → Sinminhoe`. 경로가 없으면 '방향 유지'를 끄세요.
- **Export**: SVG, GraphML (Gephi/yEd), Cytoscape JSON.

## 7. Semantic Diff · 의미론적 비교

Save the file, edit something (e.g. delete `ex:Founder`'s restriction), then open the **Diff** tab → **💾 vs Saved File** (or **🌿 vs Git HEAD**).
Blank-node restrictions are compared structurally, so re-serializing produces zero false diffs. Each change can be reverted individually.
blank node 구조를 정규화하여 비교하므로 재저장만으로는 차이가 생기지 않으며, 변경 단위로 되돌릴 수 있습니다.
