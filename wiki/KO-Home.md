> 🇬🇧 [Read in English](Home)

# Darkstar 위키

**Darkstar**는 OWL/RDF 온톨로지를 만들고, 탐색하고, 검사하는 데스크톱 온톨로지 편집기입니다. 클래스·속성·개체 작업 공간, 시각적 그래프, 근거 설명이 붙는 OWL 2 RL 추론기, SPARQL·DL 쿼리, SHACL 검증, SWRL 스타일 커스텀 규칙, CSV/TSV 가져오기, 의미론적 Diff까지 한 창에 담았고, 인터페이스는 한국어와 영어를 모두 지원합니다.

> 이 위키는 **Darkstar v0.3.1** 기준입니다. 스크린샷은 함께 제공되는 샘플 온톨로지 `samples/darkstar_showcase.ttl`(1919년 3·1운동을 다룬 작은 온톨로지)로 찍었으므로, 모든 예시를 직접 따라 해 볼 수 있습니다.

![포커스 모드의 그래프 뷰](https://raw.githubusercontent.com/tsarkr/darkstar/main/wiki/images/ko/21-graph-focus.png)
*개체 하나에 포커스한 그래프 뷰. 추론된 관계는 초록색으로 표시됩니다.*

## Darkstar 받기

- ⬇️ **다운로드:** [GitHub Releases](https://github.com/tsarkr/darkstar/releases) — macOS(`Darkstar.app` zip), Windows(zip), Linux(tar.gz)
- 🌐 **홈페이지:** [tsar.kr/darkstar](https://tsar.kr/darkstar/)
- 💻 **소스 코드:** [github.com/tsarkr/darkstar](https://github.com/tsarkr/darkstar)

처음 오셨다면 [시작하기](KO-Getting-Started)부터 보세요. 설치, 첫 실행, 샘플 파일 열기까지 약 5분이면 됩니다.

## Darkstar로 할 수 있는 일

- **온톨로지를 시각적으로 편집** — 왼쪽에 클래스·객체 속성·데이터 속성 계층, 가운데 아래에 개체 목록, 오른쪽 속성 편집기에서 라벨·주석·공리(Manchester 문법)·어설션을 편집합니다. [작업 공간 탭](KO-Workspace-Tabs)을 보세요.
- **그래프로 보기** — 배치 알고리즘 6종, 선택한 엔티티 중심의 포커스 모드, 개체/스키마/추론 필터, 최단 경로 탐색, SVG·GraphML·Cytoscape JSON·PNG 내보내기를 지원합니다. [그래프 뷰](KO-Graph-View)를 보세요.
- **추론하고 "왜?"라고 묻기** — 편집하는 동안 OWL 2 RL 추론이 자동으로 돌아갑니다. 추론된 사실마다 근거 공리와 유도 과정을 보여 주는 설명(Explanation) 창을 열 수 있고, SWRL 스타일 커스텀 규칙도 내장 규칙과 함께 실행됩니다. [추론과 규칙](KO-Reasoning-and-Rules)을 보세요.
- **데이터에 질의하기** — SPARQL SELECT/ASK/CONSTRUCT/DESCRIBE와 미리보기(Dry Run)가 있는 SPARQL Update, 그리고 Manchester 문법의 DL Query(`worksAt some Organization`)를 지원합니다. [쿼리](KO-Queries)를 보세요.
- **데이터 품질 검사** — 심각도 필터와 그래프 하이라이트가 있는 SHACL 검증, 매핑 위저드로 하는 CSV/TSV 가져오기, 저장된 파일·Git HEAD·다른 파일과 비교하는 의미론적 Diff를 제공합니다. [데이터 품질과 입출력](KO-Data-Quality-and-IO)을 보세요.
- **확장하기** — 내장 엔티티 통계·건강검진 플러그인, 외부 플러그인 로딩, 환경설정(테마·UI 크기·언어·추론기 규칙 토글), 앱 내 도움말을 제공합니다. [플러그인·설정·도움말](KO-Plugins-Settings-and-Help)을 보세요.
- **익숙한 형식으로 작업** — Turtle, RDF/XML, OWL/XML, JSON-LD, N-Triples를 열 수 있고(파일 내용으로 형식 감지), 다섯 형식 모두로 저장할 수 있으며, 추론된 그래프는 따로 내보낼 수 있습니다. `owl:imports`는 추론과 탐색에 반영됩니다.

## 문서 목차

| 페이지 | 다루는 내용 |
|---|---|
| [시작하기](KO-Getting-Started) | macOS/Windows/Linux 설치, 첫 실행 언어 선택, 샘플 열기, 메인 창 구성, 전역 검색, 상태바 읽는 법, 파일 형식 |
| [메뉴](KO-Menus) | 최상위 메뉴 9개(파일/편집/보기/추론기/리팩터링/도구/창/플러그인/도움말)의 모든 항목을 스크린샷과 함께 설명 |
| [작업 공간 탭](KO-Workspace-Tabs) | 클래스, 객체/데이터 속성, 개체, 속성 편집기, 소스 편집기, 히스토리 |
| [그래프 뷰](KO-Graph-View) | 배치, 포커스 모드, 필터, 경로 탐색, 그래프 내보내기 |
| [추론과 규칙](KO-Reasoning-and-Rules) | OWL 2 RL 추론, 추론 근거 설명, 모순 처리, 커스텀 SWRL 규칙 |
| [쿼리](KO-Queries) | SPARQL(Update 미리보기 포함)과 DL Query |
| [데이터 품질과 입출력](KO-Data-Quality-and-IO) | SHACL 검증, CSV/TSV 가져오기 위저드, 의미론적 Diff, imports |
| [플러그인·설정·도움말](KO-Plugins-Settings-and-Help) | 내장·외부 플러그인, 환경설정, 도움말 창, 알려진 제한 |

## 10분 투어

저장소의 `samples/` 폴더에 있는 샘플 파일로 프로그램 전체를 순서대로 체험할 수 있습니다. 단계끼리 이어지므로 1 → 7 순서로 진행하세요.

1. **추론과 설명** — `darkstar_showcase.ttl`을 엽니다. 추론이 자동으로 실행되니 상태바에서 트리플 수와 초록색 `● 정상` 배지를 확인하세요. **손병희**를 선택해 속성 편집기의 추론된 타입을 보고, 추론된 사실 옆 `?`를 눌러 *왜* 도출됐는지 확인하세요. ([추론과 규칙](KO-Reasoning-and-Rules))
2. **커스텀 규칙** — 커스텀 규칙 탭에서 `showcase.swrl`을 불러와 적용합니다. `hasUncle`, `hasRelative`, `Adult`, `YouthActivist` 같은 새 사실이 생깁니다. ([추론과 규칙](KO-Reasoning-and-Rules))
3. **SHACL 검증** — SHACL 검증 탭에서 `showcase.shacl.ttl`을 불러옵니다. 검증이 자동으로 실행되어 의도적으로 넣어 둔 오류 3건을 보고하고, 그래프에도 하이라이트됩니다. ([데이터 품질과 입출력](KO-Data-Quality-and-IO))
4. **쿼리** — DL Query `worksAt some Organization`, `hasColleague`에 대한 SPARQL SELECT, 그리고 적용 전에 미리보기(Dry Run)로 확인하는 SPARQL Update를 해 보세요. ([쿼리](KO-Queries))
5. **CSV 가져오기** — CSV 위저드로 `showcase_people.csv`를 가져옵니다(기본 네임스페이스 설정, 대상 클래스 `Activist`, `role`을 `;`로 분할). 네 명이 온톨로지에 합류하고 2단계 규칙으로 분류됩니다. ([데이터 품질과 입출력](KO-Data-Quality-and-IO))
6. **그래프** — 경로 탐색으로 두 사람 사이의 최단 경로를 찾고, 현재 화면을 SVG로 내보내 보세요. ([그래프 뷰](KO-Graph-View))
7. **Diff** — 복사본을 저장한 뒤 무언가 수정하고, Diff 탭에서 저장된 파일과 비교해 변경을 하나씩 되돌려 보세요. ([데이터 품질과 입출력](KO-Data-Quality-and-IO))

## 솔직한 안내

이 위키는 v0.3.1에서 Darkstar가 실제로 동작하는 모습을 그대로 적습니다. 아직 구현되지 않은 부분 — 예를 들어 Ctrl+Z 같은 전역 단축키가 없고, 편집 → 잘라내기/복사/붙여넣기가 비활성화돼 있는 점 — 은 있는 척하지 않고 각 페이지에 "현재 버전에서는"이라고 분명히 밝혀 둡니다.
