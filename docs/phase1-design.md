# 1단계 설계: HWPX/PDF 생성 SDK (C안)

작성 2026-12-15 · 결정: C안(Rust 코어 공유 + .NET/웹 바인딩) · 저장소: hantarae-sdk (별도)

## 목표
ERP 서버·데스크톱이 "서식 파일 + 데이터 → HWPX/HWP/PDF"를 한 줄로 만들게 한다. 편집 UI는 1단계 범위 밖.

## rhwp 0.9.2에서 이미 되는 것 (crate 소스로 확인)
| 필요 기능 | rhwp API |
| --- | --- |
| 열기 (HWP/HWPX) | `DocumentCore::from_bytes`, `from_bytes_with_password` |
| 누름틀 목록 | `collect_all_fields`, `get_field_list_json` |
| 누름틀 채우기 (같은 이름 N번째 포함) | `set_field_value_by_name`, `set_field_value_by_name_at` |
| 표 행 추가 | `insert_table_row_native`, `insert_table_row_by_path_native` |
| 저장 | `export_hwpx_native`, `export_hwp_native`, 암호 저장 변형 |
| 쪽 렌더 / PDF | `render_page_svg_native` → `renderer::pdf::svgs_to_pdf` |

결론: 1단계 핵심은 새 엔진이 아니라 **안전한 래퍼 + 바인딩 + 템플릿 규칙**이다.

## 구조
```
crates/
  hwpgen-core   Rust. rhwp 감싸기. Template 열기 → fill(JSON) → save(hwpx|hwp|pdf). 저장 후 재열기 검증(hantarae core 방식 재사용)
  hwpgen-ffi    C ABI (cdylib). 핸들 + UTF-8 JSON in/out + 오류 코드. panic은 catch_unwind
bindings/
  dotnet/       Hantarae.Hwp NuGet. P/Invoke(LibraryImport), runtimes/{win-x64,osx-arm64,linux-x64}/native
  (이후) java/, python/, wasm/
cli/            hwpgen fill template.hwpx data.json -o out.pdf   (서버·CI·테스트용)
tests/fixtures  ERP 서식 샘플 + 기대 결과(쪽수·텍스트 지문)
```

## .NET API 초안
```csharp
using var tpl = HwpTemplate.Open("견적서.hwpx");
tpl.Fields;                                  // 이름, 위치, 반복 횟수
tpl.Fill(new { 거래처 = "동일", 합계 = "1,200,000" });
tpl.FillTable("품목표", rows);               // 표 반복 행 (구현됨: 셀 이름으로 행 찾기)
tpl.Tables;                                  // 표·셀 이름·보이는 열 번호 (다른 표 참조 기능의 바탕)
tpl.Save("out.hwpx");  tpl.SavePdf("out.pdf");
```
데이터는 내부적으로 JSON 한 덩어리로 FFI를 넘긴다(호출 횟수 최소화, 다른 언어 바인딩 재사용).

## 템플릿 규칙 (ERP 쪽 약속)
- 값 자리 = 한글의 누름틀, 이름 = 데이터 키
- 반복 표 = 표 이름(또는 첫 행 누름틀 접두어 `행.`)으로 지정, 마지막 데이터 행을 복제

## 1단계 완료 관문
1. 실제 ERP 서식 10종(견적서, 거래명세서, 기안문 등) 채우기 → 한글에서 열었을 때 깨짐 없음
2. 같은 결과를 win-x64 / osx-arm64 / linux-x64 NuGet에서 재현
3. PDF는 글꼴 대체 경고를 리포트로 돌려줌 → `PdfFontReport`(`fonts.rs`): PDF와 같은 SVG·글꼴 DB로 usvg 배치를 다시 돌려 글자별 실제 글꼴을 모음

## 열린 질문
- rhwp 버전 고정(=0.9.2, hantarae와 동일) 후 올리는 주기
- ~~표 반복 행: rhwp 행 복제 시 셀 누름틀 이름 유지 여부~~ → 해결(2026-12-15). rhwp `insert_row`는 새 셀을 빈 셀로 만들고 이름을 잇지 않으며, 템플릿으로 아래 행(합계 행일 수 있음)을 먼저 쓴다. 그래서 SDK가 모델에서 행을 넣은 뒤 반복 구간 마지막 행의 셀을 통째로 복제(셀 이름·문단·테두리, 누름틀 아이디는 새로 매김)하고 문서를 한 번 재구성한다. 구현: `crates/core/src/table.rs`
- 표 반복 행 속도: 값마다 rhwp `set_field_value_by_name_at`이 문서 전체 필드 수집·구역 재조판을 해서 행 수의 제곱으로 늘어난다. release(LTO 끔) 실측 100행 0.13초, 300행 1.1초(`cargo test --release --test table -- --ignored 속도`). 견적·명세서 규모엔 충분, 수천 행이 필요해지면 셀 글자를 모델에 직접 넣고 한 번만 재조판하도록 개선
- NuGet 배포: `.github/workflows/release.yml`(수동 실행 또는 v* 태그). win-x64·linux-x64·linux-arm64(glibc 2.35, ubuntu-22.04)·osx-arm64·osx-x64 네이티브 → 패키지 → 4개 OS에서 실제 설치 점검(bindings/dotnet/PackageSmoke). nuget.org 업로드는 태그 + `NUGET_API_KEY` 비밀값이 있을 때만
- 표 셀 위치: 한글·한타래에서 셀 크기를 조절한 서식에는 폭 0인 보이지 않는 격자 칸이 남을 수 있음(hantarae fc49586, 패치 0009). 반복 행·셀 지정은 격자 열 번호가 아니라 셀 누름틀 이름으로 찾고, 열 번호가 꼭 필요하면 폭 0 칸을 빼고 센다. 이런 서식을 테스트 샘플에 넣는다
- PDF 글꼴: 서버 환경(리눅스)에 한글 글꼴이 없으면 rhwp가 Noto CJK 대체 글꼴을 찾다가 경고 후 글자가 빈칸이 될 수 있음(2026-12-15 컨테이너에서 확인). 동봉 범위(OFL만)와 글꼴 경로 지정 API 필요
- 셀 그림(2026-12-15 구현, `crates/core/src/image.rs`): 이름 붙은 셀 문단 안에 그림을 넣는다(rhwp `insert_picture_in_cell_native`, 한글에서 셀 커서로 넣은 것과 같은 구조라 행·쪽과 함께 움직임). 저장된 셀 높이는 최소값이라 조판된 셀 상자 높이와 비교해 맞춤. 누름틀 자리(본문) 그림은 아직 없음
