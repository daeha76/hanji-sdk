# 서버에 올리기

## 지원 환경

| | |
| --- | --- |
| .NET | 8 이상 |
| 윈도우 | x64 |
| 리눅스 | x64·arm64, glibc 2.35 이상 (Ubuntu 22.04, Debian 12부터). Alpine(musl)은 안 돼요 |
| 맥 | Apple Silicon·Intel, macOS 11 이상 |

지원하지 않는 환경에서는 `HwpTemplate.Open`이 `PlatformNotSupportedException`을 던져요. 한컴 한글은 설치하지 않아도 돼요.

## 웹 서버에서 쓸 때

- **서식 바이트는 한 번만 읽어 두고, 요청마다 `HwpTemplate.Open(bytes)`로 새로 여세요.**
  인스턴스 하나를 여러 스레드가 함께 쓰면 안 돼요. 인스턴스가 다르면 동시에 돌려도 돼요.
- `using`으로 닫으세요. 문서는 네이티브 메모리에 있어요.
- PDF는 쪽을 그리고 글꼴을 찾느라 HWPX·HWP보다 훨씬 오래 걸려요. 기본 출력은 HWPX로 두고 PDF는 필요할 때만 만드세요.
- 전체 예제: [examples/dotnet/WebApi](../examples/dotnet/WebApi/Program.cs)

## 오류 처리

SDK 오류는 모두 `HwpSdkException`이고 `Kind`로 갈라요.

| `Kind` | 코드 | 뜻 | 웹 응답 예 |
| --- | --- | --- | --- |
| `Argument` | 1 | SDK에 넘긴 인자가 잘못됨 | 500 |
| `Internal` | 2 | 엔진 내부 오류. 서식과 함께 이슈로 알려 주세요 | 500 |
| `Open` | 10 | HWP/HWPX가 아니거나 열 수 없는 파일 | 사용자가 올린 파일이면 400 |
| `Data` | 20 | 데이터 형식이 잘못됨 | 400 |
| `Fill` | 30 | 값을 넣지 못함 | 500 |
| `Save` | 40 | 저장 실패 | 500 |
| `Verify` | 50 | 저장본을 다시 열어 비교했더니 다름 | 500 |

## 서버에서 PDF 만들 때 (글꼴)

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

`tpl.PdfFontReport(options)`(명령줄: `hantarae-gen fonts 서식.hwpx --font-dir /opt/fonts`)는 PDF 없이 보고서만 만들어
서버 글꼴 점검에 써요. 보고서를 함께 만들면 PDF 저장 시간이 더 들어요.

문서 글꼴 후보(함초롬·맑은 고딕·Noto CJK KR 등)가 서버에 하나도 없으면, 숫자·영문이 이모지 글꼴로 찍히지 않도록
SDK가 서버에 있는 한글 글꼴(없으면 일반 글꼴)을 대신 써요. 무엇을 썼는지는 보고서의 `fallback_fonts`에 나와요.
이 경우 PDF의 문서 개요(목차 책갈피)는 빠져요. 제대로 된 결과를 원하면 Noto CJK KR을 두세요.

Debian·Ubuntu 기반 도커 이미지라면 글꼴은 이렇게 넣어요. HWPX·HWP만 만들면 필요 없어요.

```dockerfile
RUN apt-get update && apt-get install -y --no-install-recommends fonts-noto-cjk && rm -rf /var/lib/apt/lists/*
```
