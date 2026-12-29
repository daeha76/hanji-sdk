# 한타래 SDK (베타)

HWP/HWPX 서식에 데이터를 채워 HWPX·HWP·PDF로 저장해요. 한컴 한글을 설치하지 않아도 돼요.

```csharp
using Hantarae.Hwp;

using var tpl = HwpTemplate.Open("견적서.hwpx");
var report = tpl.Fill(new
{
    거래처 = "동일상사",                                            // 누름틀·셀 이름 = 속성 이름
    품목 = items.Select(i => new { 품명 = i.Name, 수량 = i.Qty }),  // 표 반복 행
});
tpl.Save("견적서-동일상사.hwpx");                                    // .hwpx · .hwp · .pdf
```

`report.UnknownKeys`(서식에 없는 키)와 `report.UnfilledFields`(안 채운 칸)로 오타를 확인하세요.

지원: .NET 8 이상, win-x64 · linux-x64 · linux-arm64(glibc 2.35 이상) · osx-arm64 · osx-x64

- [서식 만들기와 채우기](https://github.com/daeha76/hanji-sdk/blob/main/docs/templates.md)
- [서버에 올리기: 동시 요청, 오류 처리, PDF 글꼴](https://github.com/daeha76/hanji-sdk/blob/main/docs/deploy.md)
- [예제](https://github.com/daeha76/hanji-sdk/blob/main/README.md#예제)

MIT. 문서 엔진은 [rhwp](https://github.com/edwardkim/rhwp)(MIT)를 활용해요.
