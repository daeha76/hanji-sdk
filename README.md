# 한타래 SDK (hantarae-sdk, 베타)

HWP/HWPX **서식에 데이터를 채워 HWPX·HWP·PDF로 저장**하는 SDK예요.
ERP·그룹웨어가 HTML 대신 한글 서식(견적서, 거래명세서, 기안문 등)을 그대로 쓰도록 돕는 게 목표예요.

> 베타예요. API와 출력이 바뀔 수 있어요. 문서 엔진은 [rhwp](https://github.com/edwardkim/rhwp)(MIT)를 활용해요.
> 맥 편집 앱은 [한타래(Hantarae)](https://github.com/daeha76/hanji)에서 따로 개발해요.

```csharp
using Hantarae.Hwp;

using var tpl = HwpTemplate.Open("견적서.hwpx");
var report = tpl.Fill(new
{
    거래처 = "동일상사",
    품목 = items.Select(i => new { 품명 = i.Name, 수량 = i.Qty, 금액 = $"{i.Amount:N0}" }),  // 표 행이 자동으로 늘어나요
});
tpl.Save("견적서-동일상사.hwpx");      // .hwpx · .hwp · .pdf
```

- 서버에 한컴 한글을 설치하지 않아요. 윈도우·리눅스·맥에서 돌아요.
- 서식에 없는 키(오타)와 안 채운 칸을 `report`로 알려줘요.
- HWPX·HWP는 저장한 뒤 다시 열어 내용이 같은지 확인한 결과만 돌려줘요.

## 5분 만에 돌려보기

[.NET 8 SDK](https://dotnet.microsoft.com/download) 이상만 있으면 돼요.

```sh
dotnet new console -n quote && cd quote
dotnet add package Hantarae.Hwp --prerelease
curl -L -o quote.hwpx https://raw.githubusercontent.com/daeha76/hanji-sdk/main/examples/templates/%EA%B2%AC%EC%A0%81%EC%84%9C.hwpx
```

`Program.cs`를 이렇게 바꾸고 `dotnet run`을 실행하면 `out.hwpx`가 생겨요.

```csharp
using Hantarae.Hwp;

using var tpl = HwpTemplate.Open("quote.hwpx");
var report = tpl.Fill(new
{
    거래처 = "동일상사",
    품목 = new[] { new { 품명 = "문서 서버", 수량 = 1 }, new { 품명 = "서식 제작", 수량 = 5 } },
});
tpl.Save("out.hwpx");
Console.WriteLine($"채움 {report.Filled}개, 안 채운 칸: {string.Join(", ", report.UnfilledFields)}");
```

.NET 없이 쓰려면 [Releases](https://github.com/daeha76/hanji-sdk/releases)에서 명령줄 도구 `hantarae-gen`을 받으세요.

## 예제

| 예제 | 내용 |
| --- | --- |
| [Quickstart](examples/dotnet/Quickstart/Program.cs) | 견적서 채워 HWPX·PDF로 저장 |
| [WebApi](examples/dotnet/WebApi/Program.cs) | ASP.NET Core에서 JSON을 받아 문서로 내려주기 |
| [FillGovForm](examples/dotnet/FillGovForm/Program.cs) | 누름틀이 없는 관공서 서식 채우기 |
| [templates](examples/templates) | 견적서 서식과 데이터 |

## 문서

| 문서 | 이럴 때 보세요 |
| --- | --- |
| [서식 만들기와 채우기](docs/templates.md) | 값 규칙, 표 반복 행, 도장·서명 그림, 누름틀 없는 서식 |
| [서버에 올리기](docs/deploy.md) | 지원 환경, 동시 요청, 오류 처리, PDF 글꼴 |
| [명령줄과 다른 언어](docs/cli.md) | Java·Node·Python에서 쓰기, C ABI |
| [설계](docs/phase1-design.md) | 내부 구조와 결정 이유 |

## 구조

```
crates/core      Rust. rhwp를 감싼 채우기·저장·검증
crates/ffi       C ABI (libhantarae_sdk). 모든 언어 바인딩이 공유
crates/cli       hantarae-gen
bindings/dotnet  .NET 패키지
examples/        바로 실행되는 예제와 서식
```

## 개발

[Rust](https://rustup.rs)와 .NET 8 SDK가 필요해요. 저장소의 예제는 네이티브 라이브러리를 먼저 빌드한 뒤 `dotnet run --project examples/dotnet/Quickstart`로 실행해요.

```sh
cargo test                                      # Rust 코어
cargo build -p hantarae-sdk-ffi                 # .NET 테스트가 쓰는 네이티브 라이브러리
dotnet test bindings/dotnet/Hantarae.Hwp.Tests
```

패키지는 GitHub Actions의 **Release** 워크플로로 만들어요. 수동 실행하면 아티팩트로만 남고,
`v0.1.0-beta.1` 같은 태그를 push하면 nuget.org와 GitHub Releases에 올려요.
nuget.org에는 저장된 키 없이 [Trusted Publishing](https://learn.microsoft.com/nuget/nuget-org/trusted-publishing)으로 올려요.

## 로드맵

1. 생성 SDK: 누름틀 채우기, HWPX/HWP/PDF 저장, PDF 글꼴 폴더 지정·대체 보고서, 표 반복 행 ← 지금
2. NuGet(win-x64·osx-arm64·osx-x64·linux-x64·linux-arm64) 배포 ← 0.1.0-beta.1 배포됨, 셀 그림 넣기 ← 됨
3. 뷰어 컨트롤(WinForms·WPF·Avalonia), 웹 컴포넌트
4. 양식 입력 편집, HwpCtrl 호환 API

자세한 내용은 [docs/phase1-design.md](docs/phase1-design.md)를 보세요.

## 라이선스

MIT. 서드파티 고지는 [NOTICE.md](NOTICE.md).
