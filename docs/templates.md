# 서식 만들기와 채우기

서식은 한글에서 만들고, 값이 들어갈 자리에 **누름틀**이나 **셀 이름**을 붙여요. 그 이름이 데이터 키예요.
완성된 예는 [examples/templates/견적서.hwpx](../examples/templates/견적서.hwpx)와 [견적서.json](../examples/templates/견적서.json)이에요.

## 값 넣기 규칙

| 데이터 값 | 결과 |
| --- | --- |
| 글자·숫자·참/거짓 | 그 이름의 모든 자리에 같은 값. 숫자는 그대로 찍히니 쉼표가 필요하면 `$"{금액:N0}"`처럼 글자로 주세요 |
| 값 배열 `["A", "B"]` | 같은 이름의 자리에 문서 순서대로 하나씩 |
| 객체 배열 `[{"품명": "A"}]` | 표 반복 행 |
| `{"image": "<base64>"}` | 셀 그림 |
| `null` | 건너뜀 |

`Fill`이 돌려주는 보고서를 꼭 확인하세요. 키가 틀려도 오류를 내지 않고 여기에 적어요.

- `UnknownKeys`: 데이터에는 있는데 서식에 없는 키(오타 의심)
- `UnfilledFields`: 서식에는 있는데 값을 안 준 이름
- `Overflow`: 배열이 자리보다 길어서 버린 개수

## 표 반복 행 (품목표 등)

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
- `tpl.Tables`(명령줄: `hantarae-gen tables`)로 표·셀 이름을 확인할 수 있어요.

## 그림 넣기 (도장·서명·로고·사진)

그림이 들어갈 표 셀에 셀 이름을 붙이세요. PNG·JPEG·GIF·BMP를 넣을 수 있어요.

```csharp
tpl.SetCellImage("도장", File.ReadAllBytes("stamp.png"), new ImageOptions { WidthMm = 20, KeepText = true });
// JSON: { "도장": { "image": "<base64>", "width_mm": 20, "keep_text": true } }
```

- 크기를 안 주면 셀 안쪽에 비율을 지켜 맞춰요. 한쪽만 주면 다른 쪽은 그림 비율로 정해요.
- 같은 이름 셀이 여러 개면(반복 행 포함) 모두에 넣어요. 기본은 셀 글자를 지우고, `KeepText`면 글자 위에 얹어요.

## 누름틀이 없는 서식 (관공서 별지 서식 등)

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

[행, 열]은 `hantarae-gen tables 공고문.hwp`로 확인해요. 전체 예제: [examples/dotnet/FillGovForm](../examples/dotnet/FillGovForm).
