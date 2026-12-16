# openhwp-sdk (베타)

HWP/HWPX **서식에 데이터를 채워 HWPX·HWP·PDF로 저장**하는 SDK예요.
ERP·그룹웨어가 HTML 대신 한글 서식(견적서, 거래명세서, 기안문 등)을 그대로 쓰도록 돕는 게 목표예요.

> 베타예요. API와 출력이 바뀔 수 있어요. 문서 엔진은 [rhwp](https://github.com/edwardkim/rhwp)(MIT)를 활용해요.
> 맥 편집 앱은 [openhwp](https://github.com/daeha76/openhwp)에서 따로 개발해요.

## 이렇게 써요

서식은 한글에서 만들고, 값이 들어갈 자리에 **누름틀**을 넣고 이름을 붙여요. 누름틀 이름 = 데이터 키예요.

### .NET

```csharp
using OpenHwp.Sdk;

using var tpl = HwpTemplate.Open("견적서.hwpx");
var report = tpl.Fill(new { 거래처 = "동일", 합계 = 1_200_000, 품목 = new[] { "A", "B" } });
tpl.Save("견적서-동일.pdf");      // .hwpx · .hwp · .pdf
```

- 값이 배열이면 같은 이름의 누름틀에 문서 순서대로 하나씩 들어가요.
- `report`로 서식에 없는 키(오타)와 안 채운 누름틀을 확인할 수 있어요.
- HWP/HWPX 저장은 다시 열어 검증한 결과만 돌려줘요.

### 표 반복 행 (품목표 등)

한글에서 표의 데이터 행 셀마다 **셀 이름**(셀 속성 → 필드 → 필드 이름)을 붙이세요. 셀 안에 누름틀을 넣어도 돼요.

```csharp
tpl.FillTable("품목", items.Select(i => new { 품명 = i.Name, 수량 = i.Qty, 금액 = i.Amount }));
// 또는 Fill/JSON으로: { "품목": [ { "품명": "A", "수량": 1 }, ... ] }
```

- 셀 이름이 처음 나오는 행부터, 이름 배치가 같은 연속 행이 반복 구간이에요.
- 데이터가 많으면 구간 마지막 행을 (글자 모양·테두리째) 복제해 늘리고, 적으면 남는 행을 지워요.
  줄 수가 정해진 인쇄 서식이면 `keepExtraRows: true`(JSON: `{"품목": {"rows": [...], "keep_extra_rows": true}}`)로 비워 두세요.
- 열 번호가 아니라 이름으로 찾아서, 셀 크기를 조절해 보이지 않는 폭 0 칸이 생긴 서식에서도 맞아요.
- 합계 행처럼 구간 아래에 있는 행은 그대로 아래로 밀려요.
- `tpl.Tables`(명령줄: `openhwp-gen tables`)로 표·셀 이름을 확인할 수 있어요.

### 그림 넣기 (도장·서명·로고·사진)

그림이 들어갈 표 셀에 셀 이름을 붙이세요. PNG·JPEG·GIF·BMP를 넣을 수 있어요.

```csharp
tpl.SetCellImage("도장", File.ReadAllBytes("stamp.png"), new ImageOptions { WidthMm = 20, KeepText = true });
// JSON: { "도장": { "image": "<base64>", "width_mm": 20, "keep_text": true } }
```

- 크기를 안 주면 셀 안쪽에 비율을 지켜 맞춰요. 한쪽만 주면 다른 쪽은 그림 비율로 정해요.
- 같은 이름 셀이 여러 개면(반복 행 포함) 모두에 넣어요. 기본은 셀 글자를 지우고, `KeepText`면 글자 위에 얹어요.

### 서버에서 PDF 만들 때 (글꼴)

한글 글꼴이 없는 리눅스 서버에서는 PDF의 한글이 빈칸이나 다른 글꼴로 나올 수 있어요.
Noto Sans/Serif CJK KR(OFL) 같은 글꼴을 한 폴더에 두고 알려 주세요.

```csharp
tpl.Save("out.pdf", new PdfOptions { FontDirs = ["/opt/fonts"] });
```

환경변수 `RHWP_FONT_PATH=/opt/fonts`로 지정해도 돼요. 문서에 쓰인 글꼴(함초롬, 맑은 고딕 등)이나
Noto CJK KR처럼 엔진이 아는 이름의 글꼴이어야 그 글꼴로 찍혀요.

어떤 글꼴이 바뀌었는지는 **글꼴 대체 보고서**로 확인해요. PDF와 같은 글자 배치로 글자마다 실제로 찍힌 글꼴을 모은 결과예요.

```csharp
var (pdf, fonts) = tpl.SavePdfWithReport(new PdfOptions { FontDirs = ["/opt/fonts"] });
if (!fonts.IsClean)
    log.Warn($"서버에 없는 글꼴: {string.Join(", ", fonts.MissingFonts)}, 빈 네모 {fonts.MissingGlyphs}자");
// fonts.Fonts[i]: Requested(문서 글꼴) · Found · Used(실제 글꼴과 글자 수) · Pages
```

`tpl.PdfFontReport(options)`(명령줄: `openhwp-gen fonts 서식.hwpx --font-dir /opt/fonts`)는 PDF 없이 보고서만 만들어
서버 글꼴 점검에 써요. 보고서를 함께 만들면 PDF 저장 시간이 더 들어요.

문서 글꼴 후보(함초롬·맑은 고딕·Noto CJK KR 등)가 서버에 하나도 없으면, 숫자·영문이 이모지 글꼴로 찍히지 않도록
SDK가 서버에 있는 한글 글꼴(없으면 일반 글꼴)을 대신 써요. 무엇을 썼는지는 보고서의 `fallback_fonts`에 나와요.
이 경우 PDF의 문서 개요(목차 책갈피)는 빠져요. 제대로 된 결과를 원하면 Noto CJK KR을 두세요.

### 누름틀이 없는 서식 (관공서 별지 서식 등)

한글에서 누름틀을 넣기 어려운 서식은 **코드로 한 번 칸에 이름을 붙여** 준비 서식을 만들어 두고, 그다음부터 이름으로 채워요.

```csharp
using (var form = HwpTemplate.Open("공고문.hwp"))
{
    form.NameCells(new Dictionary<string, object> {      // 표를 찾는 말 → 셀 이름 → [행, 열]
        ["감리자지정 신청서"] = new Dictionary<string, int[][]> {
            ["사업주체_상호"] = [[4, 3]],
            ["감리원_성명"]   = [[20, 2], [21, 2], [22, 2]],   // 같은 이름 여러 칸 → 배열 값
        } });
    form.Save("서식-준비.hwp");
}
using var tpl = HwpTemplate.Open("서식-준비.hwp");
tpl.Fill(new { 사업주체_상호 = "㈜디와이종합건설", 감리원_성명 = new[] { "김도윤", "이서준" } });
tpl.ReplaceText("년    월    일", "2026년 12월 16일", table: "감리자지정 신청서");  // 문장 속 자리
```

[행, 열]은 `openhwp-gen tables 공고문.hwp`로 확인해요. 전체 예제: [examples/dotnet/FillGovForm](examples/dotnet/FillGovForm).

### 명령줄

```sh
openhwp-gen fields 견적서.hwpx
openhwp-gen tables 견적서.hwpx
openhwp-gen fill 견적서.hwpx data.json -o out.pdf --font-dir /opt/fonts   # PDF면 글꼴 대체를 경고
openhwp-gen fonts 견적서.hwpx --font-dir /opt/fonts                      # 글꼴 대체 보고서(JSON)
```

## 구조

```
crates/core   Rust. rhwp를 감싼 채우기·저장·검증
crates/ffi    C ABI (libopenhwp_sdk) → .NET·Java·Python 바인딩이 공유
crates/cli    openhwp-gen
bindings/dotnet  OpenHwp.Sdk (NuGet 예정)
docs/         설계 문서
```

## 개발

```sh
cargo test                       # Rust 코어
cargo build --release            # libopenhwp_sdk 만들기
dotnet test bindings/dotnet/OpenHwp.Sdk.Tests
```

NuGet 패키지는 GitHub Actions의 **Release** 워크플로로 만들어요(수동 실행 → `nupkg` 아티팩트).
`v0.1.0-beta.1` 같은 태그를 push하면 같은 과정 뒤에, `NUGET_API_KEY` 비밀값이 있을 때 nuget.org에 올려요.

## 로드맵

1. 생성 SDK: 누름틀 채우기, HWPX/HWP/PDF 저장, PDF 글꼴 폴더 지정·대체 보고서, 표 반복 행 ← 지금
2. NuGet(win-x64·osx-arm64·osx-x64·linux-x64·linux-arm64) 배포 ← 워크플로 준비됨, 셀 그림 넣기 ← 됨
3. 뷰어 컨트롤(WinForms·WPF·Avalonia), 웹 컴포넌트
4. 양식 입력 편집, HwpCtrl 호환 API

자세한 내용은 [docs/phase1-design.md](docs/phase1-design.md)를 보세요.

## 라이선스

MIT. 서드파티 고지는 [NOTICE.md](NOTICE.md).
