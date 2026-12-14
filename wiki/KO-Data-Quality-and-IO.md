> 🌐 [View in English](Data-Quality-and-IO)

# 데이터 품질과 가져오기/내보내기

이 페이지는 Darkstar v0.3.1의 네 가지를 다룹니다: **SHACL**로 데이터 검증하기, **의미론적 Diff**로 변경 검토하기, **CSV/TSV 마법사**로 스프레드시트 가져오기, 그리고 데이터 입출력(**owl:imports**, 추론 그래프 내보내기, 파일 형식 표).

예시는 번들 샘플 `samples/darkstar_showcase.ttl`, `samples/showcase.shacl.ttl`, `samples/showcase_people.csv`를 사용합니다. 먼저 쇼케이스 온톨로지를 열어 두세요(**파일 → 열기...**).

> ⚠ SHACL 탭의 내장 예제는 `ex:` = `http://example.org/`를 쓰지만, 샘플 온톨로지는 `ex:` = `http://darkstar.io/demo#`입니다. 내장 예제를 샘플에 실행하기 전에 접두어 줄을 고치지 않으면 아무것도 매칭되지 않습니다. SPARQL·규칙 예제도 마찬가지입니다 — [KO-Queries](KO-Queries)를 보세요.

---

## 1. SHACL 검증

SHACL Shape는 좋은 데이터의 조건을 기술합니다("모든 Person은 라벨이 있어야 한다", "나이는 0–130 사이여야 한다"). **SHACL 검증** 탭은 온톨로지를 Shape와 대조해 위반을 모두 나열합니다. **도구 → SHACL 검증** 또는 **창** 메뉴에서 여세요.

### 도구 모음

| 컨트롤 | 동작 |
|---|---|
| **📝 Shapes 편집기** | Shapes 편집기를 표시/숨깁니다(기본 표시). |
| **예제 Shapes** 콤보 | 내장 Shape 예제 4개 중 하나를 편집기에 불러옵니다. ⚠ 고르면 **확인 없이 편집기 내용이 교체**되며 자동 검증은 되지 않습니다. |
| **✨ 스키마에서 자동 생성** | 클래스·정의역·치역·함수형 속성에서 시작용 Shape를 만듭니다. ⚠ 역시 확인 없이 편집기를 교체합니다. |
| **📂 불러오기** | Shapes 파일(`.ttl`, `.shacl`, `.rdf`, `.owl`, `.nt`)을 불러오고 **불러온 직후 자동으로 검증**합니다. |
| **💾 저장** | 편집기 내용을 Shapes로 저장합니다(기본 `shapes.shacl.ttl`). |
| **추론 포함** 체크박스 (켜짐) | 선언 트리플만이 아니라 추론 트리플까지 검증합니다. |
| **온톨로지 내장 Shapes** 체크박스 (켜짐) | 온톨로지 안에 이미 들어 있는 Shape도 함께 사용합니다. |
| **▶ 검증 실행 (⌘/Ctrl+Enter)** | 검증을 실행합니다. 단축키는 편집기에 포커스가 있을 때 동작합니다. |

### 샘플로 단계별 실행

1. `darkstar_showcase.ttl`을 여세요.
2. **SHACL 검증** 탭을 여세요(**도구 → SHACL 검증**).
3. **📂 불러오기**를 클릭해 `samples/showcase.shacl.ttl`을 고르세요. 검증이 자동으로 실행됩니다.
4. 배너를 읽으세요: **❌ 부적합 (Non-conformant)**과 함께 활성 Shape 수, 검증 노드 수, 소요 시간이 표시됩니다.
5. 결과 표를 보세요. 샘플에는 일부러 넣은 오류가 정확히 **3건** 있습니다.

| # | 심각도 | 대상 노드 | 경로 | 문제 |
|---|---|---|---|---|
| 1 | 🔴 위반 | `ex:BrokenRecord` | `ex:age` | 나이가 `-3`으로 허용 최소값 0보다 작음 |
| 2 | 🔴 위반 | `ex:BrokenRecord` | `ex:registrationNumber` | `"ABC"`가 패턴 `^[0-9]{4}-[0-9]{3}$`(YYYY-NNN)와 불일치 |
| 3 | 🟡 경고 | `ex:UnnamedLaborer` | `rdfs:label` | 라벨 없음 (Shape가 라벨 누락에 `sh:severity sh:Warning` 지정) |

![샘플에 대한 SHACL 검증 결과](https://raw.githubusercontent.com/tsarkr/darkstar/main/wiki/images/ko/30-shacl.png)
*`showcase.shacl.ttl`을 불러온 SHACL 검증 탭: 부적합 배너, 심각도 필터, 의도된 오류 3건.*

이 오류를 잡는 Shape를 읽어볼 가치가 있습니다. `showcase.shacl.ttl`의 핵심입니다.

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

`sh:targetClass ex:Person`은 **추론 포함**이 켜져 있어 *추론된* Person(독립운동가·노동자)까지 포함합니다. 끄면 명시적으로 Person 타입이 선언된 개체만 검사하므로, 노동자인 `ex:UnnamedLaborer`가 결과에서 빠집니다.

### 결과 읽기와 필터

- **심각도 필터 체크박스** — `🔴 위반: N`, `🟡 경고: N`, `🔵 정보: N`. 심각도를 해제하면 해당 행이 숨겨집니다.
- **텍스트 필터** — 입력한 텍스트로 행을 거릅니다(`결과 필터...`).
- **표 열** — 심각도 / 대상 노드 (Focus) / 경로 (Path) / 값 (Value) / 제약조건 / Shape / 메시지.
- **🎯 버튼** — [KO-Graph-View](KO-Graph-View)의 해당 노드로 이동해 포커스합니다. 라벨 클릭은 선택만 합니다. 값과 Shape IRI도 클릭할 수 있습니다.
- 문제 노드에는 그래프에 **심각도 링**(빨강/주황/파랑)이 표시됩니다. **🧹 하이라이트 해제**로 지웁니다.
- 결과 0건이면 표 대신 축하 문구가 나옵니다. *필터* 때문에 다 숨겨진 경우엔 빈 표만 보이니 심각도 체크박스를 확인하세요.

### 리포트 내보내기

- **📋 TSV 복사** — 결과를 탭 구분 값으로 복사해 스프레드시트에 붙여넣을 수 있습니다.
- **📄 리포트(.ttl) 저장** — 표준 W3C `sh:ValidationReport` Turtle 파일(기본 `validation_report.ttl`)로 저장합니다. 다른 SHACL 도구에서도 읽을 수 있습니다.

⚠ 내보낸 리포트에는 화면의 심각도/텍스트 필터와 무관하게 항상 **전체 보고서**가 들어갑니다. 필터로 숨긴 항목도 파일에는 남아 있습니다.

### 샘플 고치고 다시 검증하기

1. **SPARQL** 탭에서 [KO-Queries](KO-Queries) §6의 나이 수정(Dry Run 먼저)을 실행하세요. 음수 나이가 30이 되고 위반 하나가 사라집니다.
2. `ex:UnnamedLaborer`를 선택해 속성 편집기에서 라벨을 붙이세요. 경고가 사라집니다.
3. **▶ 검증 실행**을 다시 클릭하세요. 등록번호 패턴 위반만 남습니다. `"ABC"`를 `"1919-100"` 같은 값으로 고치면 배너가 **✅ 적합 (Conforms)**으로 바뀝니다.

### 내장 예제와 자동 생성

**예제 Shapes** 콤보에는 라벨 필수, 카디널리티·데이터타입·정규식, 닫힌 Shape & `sh:in`, 프로퍼티 경로 & `sh:or`의 4종이 있습니다. 좋은 템플릿이지만 `ex:`가 `http://example.org/`라는 점과, 고르면 묻지 않고 편집기가 교체된다는 점을 기억하세요.

Shape가 아직 없다면 **✨ 스키마에서 자동 생성**이 클래스·속성 정의역/치역·함수형 속성에서 Shape 초안을 만듭니다. 완성된 규칙이 아니라 고쳐 쓸 시작 템플릿으로 취급하고, 더 실험하기 전에 **💾 저장**으로 저장해 두세요(자동 생성은 편집기를 덮어씁니다).

지원하는 제약 계열에는 SHACL Core가 포함됩니다: 카디널리티, 데이터타입, 값 범위, `sh:pattern`, `sh:in`, `sh:closed`, `sh:and`/`or`/`not`/`xone`, qualified shape, 복합 프로퍼티 경로.

---

## 2. 의미론적 Diff: 무엇이 바뀌었나?

**온톨로지 Diff** 탭(내부 제목 **🔀 온톨로지 Diff**)은 현재 작업본을 기준본과 비교해 공리 단위 변경(추가·삭제된 트리플)을 분류하고, 행별로 되돌릴 수 있게 나열합니다. **도구 → 온톨로지 Diff** 또는 **창** 메뉴에서 여세요. 의미론적 비교라 클래스 제약 같은 빈 노드 구조는 정규화됩니다. 파일을 다시 저장만 해서는 차이가 **0건**입니다.

### 기준 선택

| 버튼 | 기준 |
|---|---|
| **💾 저장된 파일 대비** | 디스크에 마지막으로 저장된 파일. "저장 이후 무엇을 바꿨나?"의 고전적인 질문입니다. |
| **🌿 Git HEAD 대비** | Git에 커밋된 버전. 열린 파일이 Git 저장소 안에 있을 때만 활성화됩니다. |
| **📂 외부 파일 비교...** | 직접 고른 다른 파일(`.ttl`, `.owl`, `.rdf`, `.xml`, `.nt`, `.n3`). |

선택한 뒤에는 **🔄 새로고침**으로 다시 비교합니다. **🧠 추론 영향 비교** 체크박스(기본 켜짐)는 변경의 추론 결과까지 비교하며, 토글하면 자동으로 다시 비교합니다.

### 샘플로 해보기

1. `darkstar_showcase.ttl`을 열고 편집할 복사본을 저장하세요(**파일 → 다른 이름으로 저장...**).
2. 작은 것을 하나 바꾸세요. 예: `ex:Founder` 동등 클래스 제약 삭제, 또는 유관순 나이를 17에서 18로 변경.
3. **온톨로지 Diff** 탭을 열고 **💾 저장된 파일 대비**를 클릭하세요.
4. 머리줄에 `기준 ➡ 현재 작업본`과 소요 시간, 엔티티 요약(`Classes +N/-M · Props … · Indivs …`), 일관성이 바뀌었으면 경고가 표시됩니다.
5. **🧠 추론 영향 비교**가 켜져 있으면 파급 효과도 보입니다. 예: Founder 제약을 지우면 "손병희 a Founder"가 삭제된 추론으로 나타납니다.

![추가·삭제 행이 있는 의미론적 Diff](https://raw.githubusercontent.com/tsarkr/darkstar/main/wiki/images/ko/32-diff.png)
*의미론적 Diff: 추가(`+ ADD`)·삭제(`− DEL`) 공리와 행별 작업 버튼.*

### 필터와 행별 작업

- 필터 체크박스: **🟢 + 추가: N**, **🔴 − 삭제: N**, 분류 4개(Schema / Individual / Annotation / Inferred), 텍스트 필터(`공리 검색...`).
- 열: 변화 / 분류 / 주어 (Subject) / 서술어 (Predicate) / 목적어·논리식 (Object) / 작업. 행은 `+ ADD` 또는 `− DEL`로 표시됩니다.
- **🎯**는 그래프에서 엔티티를 포커스하고, 라벨 클릭은 선택합니다. Manchester 식 목적어는 노란 모노 글씨로 표시되며 클릭할 수 없습니다.
- **↩ 되돌리기**(추가된 공리)는 그 공리를 다시 제거합니다. **➕ 복원**(삭제된 공리)은 되살립니다. 확인 창은 없지만 모든 작업은 **편집 → 실행 취소** / 히스토리로 취소할 수 있습니다.
- **📥 삭제된 공리 전체 복원 (N)**은 삭제된 공리를 *전부* 한 번에, 실행 취소 가능한 일괄 작업으로 복원합니다. 삭제 공리가 있을 때만 나타납니다.
- 추론 행: 추가된 추론에는 유도 과정을 보여주는 **🔍 증명** 버튼이 있습니다. 삭제된 추론은 직접 복원할 수 없습니다. 원인이 된 선언 공리를 복원하면 재추론과 함께 추론도 돌아옵니다.
- 차이가 없으면 `✨ 두 온톨로지가 의미론적으로 완전히 동일합니다…`가 표시됩니다.

### Diff 내보내기

- **📋 Markdown 복사** — Markdown 리포트를 클립보드에 복사합니다. 커밋 메시지나 리뷰 메모에 유용합니다.
- **💾 리포트(.md) 저장** — 파일로 저장합니다(기본 `ontology_diff.md`).

⚠ 두 내보내기 모두 화면 필터와 무관하게 **전체 보고서**를 담습니다.

---

## 3. CSV/TSV 가져오기 마법사

**파일 → 📊 CSV/TSV → RDF 가져오기...**(**도구** 메뉴에도 있습니다)를 열면 매핑 마법사가 뜹니다. 스프레드시트 행을 개체로 바꿔줍니다. 마법사는 작은 내장 샘플(손병희·유관순·안창호 3행)이 이미 로드된 상태로 열리므로, 바로 가져오기를 눌러 동작을 볼 수도 있고 자기 파일을 불러올 수도 있습니다. **🧪 샘플 로드**는 언제든 그 내장 샘플을 다시 불러옵니다.

### 단계별 사용법

1. **파일 열기** — **📂 CSV/TSV 파일 열기...**(`.csv`, `.tsv`, `.txt`). 파일은 **UTF-8**이어야 합니다. 다른 인코딩은 오류 메시지와 함께 실패합니다.
2. **구분자와 헤더** — 쉼표 / 탭 / 세미콜론(자동 감지), **첫 줄 헤더**(기본 켜짐).
3. **기본 네임스페이스** — 새 개체의 IRI 접두어(기본 `http://example.org/data/`). **대상 클래스** — 각 행이 될 클래스(기본 `Person`. **선택** 콤보로 기존 클래스를 고를 수 있습니다).
4. **개체 ID 컬럼** — 개체 IRI가 될 열, 또는 `<Auto Row Number: row_1…>`. **ID 접두어 / 스키마**와 **Class/Property 선언 생성**(클래스·속성 선언도 함께 생성)은 선택 사항입니다.
5. **컬럼 → RDF 프로퍼티 매핑** — 열마다 한 행: **사용** 체크박스, 컬럼명, 1행 샘플 값, **서술어**(편집 가능), **데이터타입·참조**(`xsd:string`, `다국어 문자열`, `xsd:integer`, `xsd:decimal`, `xsd:boolean`, `xsd:date`, 또는 다른 개체 참조인 `객체 참조`), **Lang/Split**(다국어 문자열의 언어 태그, 그리고/또는 다중 값 셀의 `분할:` 구분자).
6. **미리보기** — **🔍 생성될 RDF 트리플 미리보기 (상위 3행 샘플)**가 생성될 Turtle을 보여줍니다(상위 3행, 최대 14줄). 가져오기 전에 확인하세요.
7. **가져오기** — **🚀 온톨로지로 가져오기 (N행 변환 · Undo 지원)**가 트리플을 추가하고 마법사를 닫으며 상태바에 완료 메시지를 표시합니다. **닫기**는 취소입니다.

가져오기는 메모리상의 현재 온톨로지에 트리플을 추가할 뿐 파일을 저장하지 않습니다. 중복 트리플은 제외되고 새 트리플 수만 집계됩니다. 가져오기 전체가 **히스토리 한 단계**이므로 **편집 → 실행 취소**나 히스토리 탭으로 취소할 수 있습니다. ⚠ v0.3.1에는 완료 메시지에 언급되더라도 ⌘/Ctrl+Z 단축키가 없습니다.

> ⚠ **순서가 중요합니다:** 구분자나 헤더 설정을 바꾸면 컬럼 매핑이 재추론되어 **수동 매핑 편집이 초기화**됩니다(기본 네임스페이스와 대상 클래스만 유지). 그러니 구분자/헤더를 먼저 확정하고, *그다음* 매핑을 편집하세요.

### 워크스루: `showcase_people.csv`

`darkstar_showcase.ttl`을 연 상태에서 마법사에 `samples/showcase_people.csv`를 불러오고 다음을 설정하세요.

| 설정 | 값 |
|---|---|
| 기본 네임스페이스 | `http://darkstar.io/demo#` |
| 대상 클래스 | `Activist` |
| `role` 컬럼 → 분할 구분자 | `;` |

분할 구분자는 자동이 **아닙니다**. 불러온 뒤 `role` 행의 Lang/Split 칸에 `;`를 직접 입력해야 합니다. 나머지는 자동 감지됩니다: `id`가 주어 IRI(`P101`–`P104`), `name`이 `rdfs:label`, `age`가 `xsd:integer`, `memberOf` / `knows`가 객체 참조가 됩니다(셀에 이미 `http://darkstar.io/demo#Sinminhoe` 같은 전체 IRI가 들어 있기 때문입니다).

![매핑이 설정된 CSV 가져오기 마법사](https://raw.githubusercontent.com/tsarkr/darkstar/main/wiki/images/ko/33-csv-wizard.png)
*CSV/TSV 매핑 마법사: 컬럼 매핑, 데이터타입·참조, Turtle 미리보기.*

**🚀 온톨로지로 가져오기**를 클릭하세요. 새 독립운동가 4명이 그래프에 합류합니다: 안창호, 김구(백범 — 쉼표가 든 따옴표 필드가 올바르게 처리됩니다), 이승훈, 무명 학생. 앞서 샘플 SWRL 규칙을 불러왔다면([KO-Reasoning-and-Rules](KO-Reasoning-and-Rules)) 추론이 김구·안창호·이승훈을 **Adult**로, 16세 학생을 **YouthActivist**로 즉시 분류합니다. [KO-Graph-View](KO-Graph-View)에서 `P103 → SonByeonghui → Cheondogyo` 같은 경로 탐색도 이제 동작합니다.

---

## 4. owl:imports: 다른 온톨로지를 포함하는 온톨로지

파일이 `owl:imports`를 선언하면 Darkstar는 가져온 온톨로지를 함께 불러옵니다. 상태바에 `📦 imports N (+M triples)`가, 일부를 불러오지 못하면 주황색 `⚠ imports F/N failed`가 표시됩니다. **그 상태바 항목을 클릭**하면 **가져온 온톨로지** 창이 열립니다. import가 실패한 파일을 열면 자동으로 열리기도 합니다. Protégé 파일이 "비어 보이는" 흔한 원인이 import 실패이니 여기부터 확인하세요.

![가져온 온톨로지 창](https://raw.githubusercontent.com/tsarkr/darkstar/main/wiki/images/ko/42-imports.png)
*imports 창: 성공(`✔`)과 실패(`✖`)한 import의 출처와 오류.*

- 트리는 깊이별로 import를 보여줍니다: 성공은 초록 `✔` + IRI + 출처와 트리플 수, 실패는 빨강 `✖` + 오류.
- **탐색 순서:** 파일 옆 `catalog-v001.xml` → `file:` IRI → 같은 폴더의 동명 파일 → 웹 다운로드.
- **🔄 다시 불러오기**는 import를 다시 불러오고 추론을 다시 실행합니다. 경로를 고치거나 빠진 파일을 추가한 뒤 사용하세요.
- 가져온 공리는 추론과 탐색에 참여하지만(속성 편집기에 읽기 전용 "가져온 공리"로 표시) **저장할 때 파일에 기록되지 않습니다**. 파일에는 자기 선언 트리플과 `owl:imports` 선언만 남습니다.

---

## 5. 추론 그래프 내보내기

**파일 → 추론된 그래프 내보내기...**는 선언 트리플에 추론 트리플까지 **합쳐** 별도 파일(기본 `inferred.ttl`)로 씁니다. 추론기가 없는 도구에 결과를 넘기거나, 추론기가 도출한 전부를 살펴볼 때 쓰세요.

- 작업 파일과 최근 파일 목록은 바뀌지 **않습니다**.
- ⚠ 내보낸 파일에서는 추론 트리플이 일반 선언 트리플이 됩니다. 나중에 Darkstar에서 그 파일을 열어 편집하면, 근거 공리가 바뀌어도 그 사실들은 더 이상 갱신되지 않습니다. 원본을 진실의 원천으로 유지하세요.
- *부분* 결과(쿼리 하나 분량)라면 SPARQL 탭의 CONSTRUCT + **Turtle 저장**이 보통 낫습니다 — [KO-Queries](KO-Queries) §4를 보세요.

일반 **저장**은 추론·가져온 트리플을 절대 포함하지 않습니다. 선언 트리플만, 파일을 열 때 감지된 형식으로 씁니다(아래 표 참고).

---

## 6. 파일 형식 총괄

### 열기

형식은 확장자만이 아니라 **파일 내용으로 먼저 감지**합니다. 지원: Turtle, N-Triples, RDF/XML, OWL/XML, JSON-LD, N3(Turtle 파서로 읽음). 열기 창 필터는 `.owl`, `.owx`, `.rdf`, `.xml`, `.ttl`, `.n3`, `.nt`, `.jsonld`, `.json`입니다. Manchester 구문과 OWL Functional 구문 파일은 설명 오류와 함께 거부됩니다. 먼저 Turtle이나 RDF/XML로 변환하세요(예: Protégé에서).

### 저장

| 동작 | 형식 규칙 |
|---|---|
| **저장** | **파일을 열 때 감지된 형식**으로 덮어씁니다. 확장자가 달라도 마찬가지입니다. ⚠ `ontology.ttl`을 `ontology.owl`로 이름만 바꿔도 저장 형식은 바뀌지 않습니다. |
| **다른 이름으로 저장...** | **고른 확장자**가 형식을 정합니다: `.ttl` Turtle, `.owl`/`.rdf`/`.xml` RDF/XML, `.owx` OWL/XML, `.jsonld`/`.json` JSON-LD, `.nt` N-Triples. 모르는 확장자는 Turtle. 기본 이름 `ontology.ttl`. |
| **추론된 그래프 내보내기...** | 선언 + 추론을 새 파일로(기본 `inferred.ttl`). |

저장과 다른 이름으로 저장은 **선언 트리플만** 씁니다. 추론 트리플도, 가져온 공리도 포함하지 않습니다.

### 탭별 내보내기

| 위치 | 내보내기 |
|---|---|
| SPARQL 결과 | CSV, SPARQL JSON, TSV 복사; CONSTRUCT/DESCRIBE는 Turtle도 |
| SHACL 검증 | 검증 리포트 Turtle(`sh:ValidationReport`), TSV 복사; Shapes 파일 저장 |
| 의미론적 Diff | Markdown 리포트(복사 또는 `.md` 파일) |
| 그래프 뷰 | SVG, GraphML, Cytoscape JSON, PNG 스크린샷(현재 필터·포커스된 부분 그래프만 — [KO-Graph-View](KO-Graph-View) 참고) |
| 커스텀 규칙 | 규칙 파일 저장(`.swrl`) |

---

## 7. 실제로 통하는 데이터 품질 루틴

1. 대량 편집이나 가져오기 뒤에는 SHACL로 **검증**하고, 🔴 위반부터, 그다음 🟡 경고를 고치세요.
2. 저장 전에 **저장된 파일 대비 Diff**를 보고 추론 행을 읽으세요. 의도하지 않은 파급 효과가 거기 보입니다.
3. CSV는 **복사본에 가져오거나**(또는 한 단계 가져오기를 실행 취소할 준비를 하고), 생성 트리플을 미리 본 뒤, 가져온 후 다시 검증하세요.
4. 선언 데이터를 **저장**하고, 추론 그래프는 산출물로만 내보내세요. 계속 편집하는 파일로 삼지 마세요.

관련 페이지: [KO-Home](KO-Home) · [KO-Getting-Started](KO-Getting-Started) · [KO-Menus](KO-Menus) · [KO-Workspace-Tabs](KO-Workspace-Tabs) · [KO-Graph-View](KO-Graph-View) · [KO-Reasoning-and-Rules](KO-Reasoning-and-Rules) · [KO-Queries](KO-Queries) · [KO-Plugins-Settings-and-Help](KO-Plugins-Settings-and-Help)
