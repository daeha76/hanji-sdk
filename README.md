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

### 명령줄

```sh
openhwp-gen fields 견적서.hwpx
openhwp-gen fill 견적서.hwpx data.json -o out.pdf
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

## 로드맵

1. 생성 SDK: 누름틀 채우기, HWPX/HWP/PDF 저장 ← 지금
2. 표 반복 행, 이미지 넣기, NuGet(win-x64·osx-arm64·linux-x64) 배포
3. 뷰어 컨트롤(WinForms·WPF·Avalonia), 웹 컴포넌트
4. 양식 입력 편집, HwpCtrl 호환 API

자세한 내용은 [docs/phase1-design.md](docs/phase1-design.md)를 보세요.

## 라이선스

MIT. 서드파티 고지는 [NOTICE.md](NOTICE.md).
