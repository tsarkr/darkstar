> 🌐 [View in English](Queries)

# 쿼리: SPARQL과 DL Query

Darkstar v0.3.1에는 쿼리 탭이 두 개 있습니다.

- **SPARQL** — SELECT, ASK, CONSTRUCT, DESCRIBE로 트리플에 질문하고, SPARQL Update로 데이터를 바꿉니다.
- **DL Query** — Manchester 문법 클래스 식(예: `Activist and age some xsd:integer[< 19]`)을 입력하면 해당 개체와 관련 클래스를 보여줍니다. SPARQL을 몰라도 됩니다.

이 페이지는 번들 샘플 온톨로지 `samples/darkstar_showcase.ttl`(1919년 독립운동)을 기준으로 합니다. 먼저 **파일 → 열기...**로 열어 두세요. 파일을 열면 추론이 자동으로 실행됩니다. SPARQL이나 DL Query 탭이 안 보이면 **창** 메뉴에서 여세요. [KO-Getting-Started](KO-Getting-Started)와 [KO-Menus](KO-Menus)를 참고하세요.

> ⚠ **접두어 주의 — 먼저 읽어주세요.** 샘플 파일에서 `ex:`는 `http://darkstar.io/demo#`입니다. 그런데 SPARQL·SHACL·규칙 탭의 내장 예제에서는 `ex:`가 `http://example.org/`입니다. 내장 예제를 복사해 샘플에 실행하면 접두어 줄을 고치기 전까지 아무것도 매칭되지 않습니다. 이 페이지의 쿼리는 모두 샘플 네임스페이스를 사용합니다.

`rdf:`, `rdfs:`, `owl:`, `xsd:`, `sh:` 접두어는 선언 없이 쓸 수 있습니다. `ex:`를 비롯한 다른 접두어는 `PREFIX` 줄로 선언해야 합니다.

---

## 1. SPARQL 탭 한눈에 보기

| 컨트롤 | 동작 |
|---|---|
| **예제 쿼리 / Update** 콤보 | 내장 예제 7개 중 하나를 편집기에 불러옵니다. 예제를 고르면 **확인 없이 편집기 내용이 즉시 교체**되며 자동 실행은 되지 않습니다. 직접 쓴 쿼리는 예제를 고르기 전에 안전한 곳에 복사해 두세요. |
| **추론 결과 포함** 체크박스 (기본 켜짐) | 켜면 추론된 트리플도 매칭합니다(예: `Activist ⊑ Person`이라 유관순이 `Person`인 것). 끄면 직접 선언(asserted) 트리플만 매칭합니다. |
| **▶ 실행 (⌘/Ctrl+Enter)** | SELECT / ASK / CONSTRUCT / DESCRIBE 쿼리를 실행합니다. |
| **⚡ UPDATE** 배지와 **🔍 미리보기 (Dry Run)** | 편집기에 Update문이 있을 때 나타납니다. Dry Run은 적용하지 않고 변경 내용을 미리 보여줍니다(§6). |
| **⚡ Update 실행 (⌘/Ctrl+Enter)** | Update를 **확인 창 없이 즉시 적용**합니다. 항상 Dry Run을 먼저 하세요. |

제한: 결과는 최대 **10,000행**, 쿼리는 **30초**에서 타임아웃됩니다. 결과가 잘리면 결과 위에 경고 줄이 표시됩니다.

![Darkstar의 SPARQL SELECT 결과](https://raw.githubusercontent.com/tsarkr/darkstar/main/wiki/images/ko/26-sparql-select.png)
*샘플 온톨로지에 SELECT 쿼리를 실행한 SPARQL 탭.*

---

## 2. SELECT: 표로 답 받기

SELECT는 변수 바인딩 행을 표로 보여줍니다.

1. **SPARQL** 탭을 여세요.
2. 아래 쿼리를 편집기에 붙여넣으세요.
3. **추론 결과 포함**은 켜진 상태로 두세요.
4. **▶ 실행**을 클릭하세요(편집기에 포커스가 있을 때 ⌘/Ctrl+Enter도 됩니다).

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

유관순(17세)과 손병희(58세)가 보여야 합니다. 인력거꾼 김씨도 독립운동가이지만 선언 데이터에 `ex:age`가 없어 나타나지 않습니다. `WHERE`의 모든 패턴이 매칭되어야 행이 나옵니다.

결과 표에서 할 수 있는 것:

- **IRI 셀 클릭** — 해당 엔티티가 선택되고 그래프 뷰와 속성 편집기가 따라갑니다. 탭이 자동으로 바뀌지는 않습니다.
- **IRI 셀 호버** — 전체 IRI를 보여줍니다.
- 머리줄에 행 수와 소요 시간이 표시됩니다(예: `2행 · 3ms`).

### 추론 토글 실험해 보기

아래 쿼리를 **추론 결과 포함**을 켜고 한 번, 끄고 한 번 실행해 보세요.

```sparql
PREFIX ex: <http://darkstar.io/demo#>

SELECT ?person WHERE {
  ?person a ex:Person .
}
```

추론을 켜면 `Person`으로 *추론된* 사람들(독립운동가·노동자, 하위 클래스 추론)까지 나오고, 끄면 `ex:Person`으로 명시 선언된 개체만 나옵니다. 쿼리 결과가 "더 나와야 하는데" 싶을 때 가장 먼저 확인할 것이 이 토글입니다. [KO-Reasoning-and-Rules](KO-Reasoning-and-Rules)를 참고하세요.

### 추론이 있어야만 동작하는 쿼리

샘플은 `ex:hasColleague`(동료)를 속성 체인(`worksAt ∘ employs`)으로 정의하므로, 동료 연결은 추론 트리플로만 존재합니다.

```sparql
PREFIX ex: <http://darkstar.io/demo#>
PREFIX rdfs: <http://www.w3.org/2000/01/rdf-schema#>

SELECT ?a ?b WHERE {
  ?a ex:hasColleague ?b .
}
```

**추론 결과 포함**을 켜면 인력거꾼 김씨 `hasColleague` 이철수가 나옵니다. 끄면 결과가 비는데, 이는 버그가 아니라 정상입니다.

---

## 3. ASK: 예/아니오로 답 받기

ASK는 큰 글씨 `true` 또는 `false` 하나를 반환합니다.

```sparql
PREFIX ex: <http://darkstar.io/demo#>

ASK {
  ex:SonByeonghui ex:founded ex:Cheondogyo .
}
```

`true`가 반환됩니다. 큰 쿼리나 Update를 쓰기 전 빠른 확인에 유용합니다.

---

## 4. CONSTRUCT와 DESCRIBE: 서브그래프 받기

CONSTRUCT는 템플릿으로 새 트리플 집합을 만들고, DESCRIBE는 리소스에 관한 트리플을 반환합니다. 둘 다 두 가지 보기로 볼 수 있습니다.

- **🕸 서브그래프 뷰** — 미니 그래프 캔버스. 드래그로 이동, 스크롤로 확대/축소(0.2–3.5), **⛶ 화면 맞춤**, **⟲ 재배치**. 노드 클릭은 선택, 더블클릭은 메인 [KO-Graph-View](KO-Graph-View)에서 포커스합니다. 처음 **300개 트리플**까지만 그려지며, 더 있으면 경고가 표시됩니다.
- **📋 테이블 뷰** — 같은 트리플을 `subject / predicate / object` 행으로 보여줍니다.

결과 그래프 전체에 작용하는 버튼 두 개:

- **➕ 온톨로지에 병합** — 결과 트리플을 온톨로지에 추가합니다. 실제로 새로운 트리플만 추가되며 상태 메시지로 알려줍니다. 작업본이 바뀌므로 파일 저장은 직접 하셔야 합니다.
- **💾 Turtle(.ttl) 저장** — 온톨로지를 건드리지 않고 결과를 Turtle 파일로 저장합니다(기본 이름 `constructed_subgraph.ttl`).

예시 — 클래스 계층을 서브그래프로 만들기:

```sparql
PREFIX ex: <http://darkstar.io/demo#>
PREFIX rdfs: <http://www.w3.org/2000/01/rdf-schema#>

CONSTRUCT { ?sub rdfs:subClassOf ?super }
WHERE     { ?sub rdfs:subClassOf ?super }
```

예시 — 손병희와 직접 연결된 모든 것:

```sparql
PREFIX ex: <http://darkstar.io/demo#>

DESCRIBE ex:SonByeonghui
```

![서브그래프 뷰로 표시된 CONSTRUCT 결과](https://raw.githubusercontent.com/tsarkr/darkstar/main/wiki/images/ko/28-sparql-construct.png)
*서브그래프 뷰의 CONSTRUCT 결과. 병합과 Turtle 저장 버튼이 보입니다.*

> ⚠ **추론 결과 포함**을 켠 상태로 계산한 CONSTRUCT 결과를 병합하면 추론 트리플이 선언 트리플로 파일에 기록됩니다. 의도한 경우(결과 구체화)도 있지만 나중에 헷갈릴 수 있습니다. 결과를 공유만 하려면 **Turtle 저장**을 쓰세요. 추론 그래프 전체 내보내기는 [KO-Data-Quality-and-IO](KO-Data-Quality-and-IO)를 보세요.

---

## 5. 결과 내보내기: CSV, JSON, TSV

모든 결과 위에 내보내기 컨트롤 세 개가 있습니다.

| 버튼 | 출력 |
|---|---|
| **📋 TSV 복사** | 결과를 탭 구분 값으로 클립보드에 복사합니다. 스프레드시트에 바로 붙여넣을 수 있습니다. |
| **💾 CSV 저장** | CSV 파일로 저장합니다(기본 `sparql_results.csv`). |
| **💾 JSON 저장** | SPARQL JSON 결과로 저장합니다(기본 `sparql_results.srj.json`). |

⚠ 저장 후 **성공/실패 피드백이 없습니다**. 파일이 쓰였는지 확실하지 않으면 선택한 폴더를 확인하세요. 내보내기는 화면에 보이는 내용이므로 10,000행 상한이 그대로 적용됩니다.

---

## 6. SPARQL Update: Dry Run으로 안전하게 데이터 바꾸기

Update문(`INSERT DATA`, `DELETE/INSERT ... WHERE` 등)은 메모리상의 온톨로지를 수정합니다. 탭이 자동으로 감지해 노란 **⚡ UPDATE** 배지가 나타나고, 실행 버튼이 **⚡ Update 실행**으로 바뀌며, **🔍 미리보기 (Dry Run)** 버튼이 생깁니다.

> ⚠ **Update 실행은 확인 창 없이 즉시 적용됩니다.** Dry Run을 습관으로 만드세요: 먼저 미리 보고, 미리보기에서 적용하세요.

### 단계별 사용법

1. Update를 편집기에 붙여넣으세요(아래 예시).
2. **🔍 미리보기 (Dry Run)**를 클릭하세요. 아직 아무것도 바뀌지 않습니다. `🔍 미리보기 (미적용): +N 추가 예정 · -M 삭제 예정` 줄과 정확한 트리플 표(`− DELETE` 행 먼저, 그다음 `+ INSERT`)가 나타납니다.
3. 표를 읽어보세요. 의도한 대로면 미리보기의 **✅ 변경사항 적용**을 클릭하세요(**⚡ Update 실행**을 눌러도 되지만 안전장치를 건너뛰는 것입니다).
4. 적용 후 결과 줄에 `✅ 적용됨: +N 추가 · -M 삭제`와 **↩ 실행 취소 (Undo)** 버튼이 표시됩니다.
5. 되돌리려면 **↩ 실행 취소 (Undo)**를 클릭하거나 **편집 → 실행 취소** / 히스토리 탭을 쓰세요. Update 하나가 히스토리 한 단계입니다.
6. 변경은 메모리에만 있습니다. **파일 → 저장**으로 디스크에 쓰세요.

![SPARQL Update Dry Run 미리보기](https://raw.githubusercontent.com/tsarkr/darkstar/main/wiki/images/ko/27-sparql-update-dryrun.png)
*Dry Run 미리보기: 적용 전에 추가·삭제될 트리플을 보여줍니다.*

### 예시 1: 연결 추가하기

샘플에는 이미 손병희가 유관순을 `knows`(교류)합니다. 반대 방향 연결을 추가해 보세요.

```sparql
PREFIX ex: <http://darkstar.io/demo#>

INSERT DATA {
  ex:YuGwansun ex:knows ex:SonByeonghui .
}
```

Dry Run에 `+1 추가 예정 · -0 삭제 예정`이 보여야 합니다. 적용한 뒤 속성 편집기에서 유관순을 확인하고, **↩ 실행 취소 (Undo)**로 다시 지워 보세요.

### 예시 2: DELETE/INSERT WHERE로 잘못된 데이터 고치기

샘플에는 일부러 `ex:age -3`인 오류 기록이 들어 있습니다. 음수 나이를 고쳐 보세요.

```sparql
PREFIX ex: <http://darkstar.io/demo#>

DELETE { ?person ex:age ?age }
INSERT { ?person ex:age 30 }
WHERE  { ?person ex:age ?age . FILTER(?age < 0) }
```

Dry Run에는 `− DELETE`(나이 -3) 하나와 `+ INSERT`(나이 30) 하나가 보입니다. 샘플 워크스루에서 쓰는 바로 그 수정이며, 적용하면 SHACL 위반이 줄어듭니다([KO-Data-Quality-and-IO](KO-Data-Quality-and-IO) 참고). 실행 취소하면 -3으로 돌아갑니다.

### Update 규칙과 제한

- **선언(asserted) 트리플만 삭제할 수 있습니다.** 추론 트리플과 `owl:imports`에서 온 트리플은 삭제에서 제외되며, 미리보기가 그 사실을 알려줍니다. 추론 사실을 없애려면 그 근거가 되는 선언 공리를 삭제하세요.
- `WHERE` 매칭은 **추론 결과 포함** 토글을 따릅니다. 즉 추론 트리플을 거쳐 패턴이 매칭될 수 있지만, 삭제되는 것은 선언 트리플뿐입니다.
- ⚠ Dry Run 뒤에 쿼리나 온톨로지를 바꿔도 미리보기가 **자동으로 무효화되지 않습니다**. 적용 전에 Dry Run을 다시 실행해 미리보기가 현재 상태와 맞는지 확인하세요.
- ⚠ 완료 메시지에 ⌘/Ctrl+Z가 언급될 수 있지만 v0.3.1에는 **전역 실행 취소 단축키가 없습니다**. **↩ 실행 취소 (Undo)** 버튼, **편집 → 실행 취소**, 히스토리 탭을 쓰세요. 전체 단축키 표는 [KO-Plugins-Settings-and-Help](KO-Plugins-Settings-and-Help)에 있습니다.

---

## 7. 내장 예제

**예제 쿼리 / Update** 콤보에는 예제 7개가 들어 있습니다(이름은 한·영 병기).

1. 클래스별 개체 수 (편집기의 초기 내용이기도 합니다)
2. 라벨로 찾기 (`강명하` 검색)
3. 클래스 계층 CONSTRUCT
4. 개체 주변 CONSTRUCT
5. INSERT DATA (`ex:SamplePerson`)
6. DELETE/INSERT WHERE 리팩터링
7. 라벨 없는 개체 찾기

템플릿으로 쓰세요: 하나를 고른 뒤 고쳐 쓰면 됩니다. §1의 두 가지 주의를 기억하세요. 예제를 고르면 **확인 없이 편집기가 교체**되고, 예제의 `ex:`는 샘플의 `http://darkstar.io/demo#`가 아닌 `http://example.org/`입니다. 샘플에 실행하기 전에 `PREFIX ex:` 줄을 바꾸지 않으면 쿼리가 조용히 빈 결과를 반환합니다.

---

## 8. 복사해 바로 쓰는 샘플 쿼리

아래 쿼리는 모두 `darkstar_showcase.ttl`에 그대로 동작합니다.

단체를 창립한 사람은?

```sparql
PREFIX ex: <http://darkstar.io/demo#>
PREFIX rdfs: <http://www.w3.org/2000/01/rdf-schema#>

SELECT ?person ?org WHERE {
  ?person ex:founded ?org .
}
```

등록번호가 있는 모든 사람, 정렬해서:

```sparql
PREFIX ex: <http://darkstar.io/demo#>

SELECT ?person ?number WHERE {
  ?person ex:registrationNumber ?number .
}
ORDER BY ?number
```

단체와 그 전이적 상위 조직 (**추론 결과 포함** 필요 — `ex:partOf`가 전이 속성이기 때문입니다):

```sparql
PREFIX ex: <http://darkstar.io/demo#>

SELECT ?org ?parent WHERE {
  ?org ex:partOf ?parent .
}
```

한국어 라벨이 없는 사람 (데이터 품질 점검; [KO-Data-Quality-and-IO](KO-Data-Quality-and-IO)의 SHACL과 비교해 보세요):

```sparql
PREFIX ex: <http://darkstar.io/demo#>
PREFIX rdfs: <http://www.w3.org/2000/01/rdf-schema#>

SELECT ?person WHERE {
  ?person a ex:Person .
  FILTER NOT EXISTS { ?person rdfs:label ?label . FILTER(LANG(?label) = "ko") }
}
```

---

## 9. DL Query: SPARQL 없이 클래스 식으로 묻기

**DL Query** 탭은 "19세 미만인 독립운동가는 누구인가?" 같은 질문에 Manchester 문법 클래스 식을 온톨로지에 평가해 답합니다(추론 포함, 이 탭에는 끄는 토글이 없습니다).

### 실행 방법

1. **DL Query** 탭을 여세요(숨겨져 있으면 창 메뉴).
2. 한 줄 입력란에 식을 입력하세요. 예: `ex:Activist`
3. 체크박스로 표시할 결과 섹션을 고르세요: **개체**, **상위 클래스**, **동등 클래스**, **하위 클래스** (기본 전부 켜짐).
4. **▶ 실행**을 클릭하거나 Enter를 누르세요.
5. 결과는 상위 클래스 → 동등 클래스 → 하위 클래스 → 개체 순의 접이식 섹션으로, 개수와 함께 나타납니다. 항목을 클릭하면 해당 엔티티가 선택됩니다.

탭 제목 옆 `ⓘ` 아이콘에 호버하면 문법 도움말이 뜹니다(⚠ v0.3.1에서는 영어 모드에서도 이 도움말은 한국어 고정입니다). 이 탭에는 내보내기와 내장 예제가 없습니다.

![DL Query 결과](https://raw.githubusercontent.com/tsarkr/darkstar/main/wiki/images/ko/29-dl-query.png)
*`ex:Activist`에 대한 DL Query. 상위·하위 클래스와 개체가 보입니다.*

### Manchester 문법 표

| 패턴 | 의미 | 샘플 예시 |
|---|---|---|
| `A and B` | 교집합 (둘 다) | `ex:Activist and ex:Laborer` |
| `A or B` | 합집합 (어느 하나) | `ex:Activist or ex:Laborer` |
| `not A` | 여집합 | `ex:Person and not ex:Activist` |
| `A that ...` | `and`와 같음, 제약에 사용 | `ex:Person that ex:worksAt some ex:Organization` |
| `( ... )` | 그룹핑 | `(ex:Activist or ex:Laborer) and ex:Person` |
| `{a, b}` | 개체 열거 | `{ex:SonByeonghui, ex:YuGwansun}` |
| `p some C` | `C`에 속하는 `p` 값이 최소 하나 | `ex:founded some ex:Organization` |
| `p only C` | 모든 `p` 값이 `C`에 속함 | `ex:memberOf only ex:Organization` |
| `p value a` | `p` 값이 특정 개체 `a` | `ex:memberOf value ex:Sinminhoe` |
| `p min n C` / `p max n C` / `p exactly n C` | 카디널리티 | `ex:knows min 1 ex:Person` |
| `inverse p some C` | `p`를 거꾸로 따라감 | `inverse ex:hasParent some ex:Person` |
| `p Self` | `p`로 자기 자신과 연결 | `ex:knows Self` |
| `p some xsd:integer[>= 1900, < 1946]` | 데이터 범위 패싯 | `ex:age some xsd:integer[< 19]` |

이름은 로컬명(`Activist`), 접두어 이름(`ex:Activist`, `crm:E5_Event`), 꺾쇠 안 전체 IRI(`<http://darkstar.io/demo#Activist>`), 따옴표 라벨(`'독립운동가'`)로 쓸 수 있습니다.

### 예시와 기대 결과 (샘플 온톨로지)

| 식 | 나와야 할 개체 |
|---|---|
| `ex:Activist` | 손병희, 유관순, 인력거꾼 김씨. 상위 클래스에 `Person`, 하위 클래스에 `YouthActivist` 포함 |
| `ex:worksAt some ex:Organization` | 인력거꾼 김씨, 김아무개(`owl:sameAs` 병합 경유), 이철수(역관계 `employs` 경유), UnnamedLaborer |
| `ex:Activist and ex:age some xsd:integer[< 19]` | 유관순 (17세) |
| `ex:founded some ex:Organization` | 손병희 — 그를 추론된 `Founder`로 만드는 바로 그 조건 |

### ⚠ 닫힌 세계 주의

Darkstar의 DL Query는 가진 트리플(선언 + 추론)에 대해 식을 평가합니다. `not`, `only`, `max`, `exactly`에서는 "값을 못 찾음"을 "값이 없음"으로 취급하는 **닫힌 세계** 해석을 씁니다. 완전한 OWL DL 추론기(Protégé의 HermiT 등)는 열린 세계 의미론을 쓰므로 이 구문들에서 답이 다를 수 있습니다. 탭에도 이 경고가 표시됩니다. `not`/`only`/`max`/`exactly` 결과는 논리적 귀결이 아니라 "현재 데이터에서 참"으로 받아들이세요.

제한 하나 더: **복합 식**(이름 있는 클래스보다 복잡한 식)에서는 개체는 계산되지만 상위·동등·하위 클래스는 OWL DL 추론기가 필요해 지원하지 않는다는 안내가 표시됩니다. 계층 섹션이 필요하면 `ex:Activist` 같은 이름 있는 클래스를 조회하세요.

---

## 10. 문제 해결

- **오류 없이 빈 결과.** 먼저 `ex:` 접두어(내장 예제는 `http://example.org/`)를, 그다음 **추론 결과 포함** 토글을, 그다음 `WHERE`의 모든 패턴이 매칭 가능한지 확인하세요(인력거꾼 김씨의 나이처럼 속성 하나가 없으면 행 전체가 사라집니다).
- **Update가 예상보다 적게 삭제함.** 추론·가져온 트리플은 삭제할 수 없으며 미리보기가 알려줍니다. 대신 근거가 되는 선언 공리를 삭제하세요.
- **⌘/Ctrl+Enter가 동작 안 함.** 단축키는 쿼리 편집기에 포커스가 있을 때만 동작합니다. 먼저 편집기를 클릭하세요.
- **결과가 잘린 것 같음.** 10,000행 상한과 30초 타임아웃이 적용됩니다. `LIMIT`, 필터, 더 좁은 패턴을 추가하세요.

관련 페이지: [KO-Home](KO-Home) · [KO-Getting-Started](KO-Getting-Started) · [KO-Menus](KO-Menus) · [KO-Workspace-Tabs](KO-Workspace-Tabs) · [KO-Graph-View](KO-Graph-View) · [KO-Reasoning-and-Rules](KO-Reasoning-and-Rules) · [KO-Data-Quality-and-IO](KO-Data-Quality-and-IO)
