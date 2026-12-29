// 견적서 서식을 채워 HWPX와 PDF로 저장하는 가장 짧은 예제.
//
//   dotnet run --project examples/dotnet/Quickstart
using Hantarae.Hwp;

var 품목 = new[]
{
    new { 품명 = "문서 서버", 규격 = "4코어", 수량 = 1, 단가 = 3_000_000 },
    new { 품명 = "서식 제작", 규격 = "A4", 수량 = 5, 단가 = 200_000 },
    new { 품명 = "유지 보수", 규격 = "12개월", 수량 = 12, 단가 = 100_000 },
};

using var tpl = HwpTemplate.Open(Path.Combine(AppContext.BaseDirectory, "견적서.hwpx"));

// 속성 이름 = 서식의 셀(누름틀) 이름. 객체 배열은 표 반복 행이 돼요.
var report = tpl.Fill(new
{
    거래처 = "동일상사",
    견적번호 = "Q-2026-001",
    견적일 = "2026년 12월 29일",
    담당자 = "김도윤",
    공급자_등록번호 = "123-45-67890",
    공급자_상호 = "㈜예시소프트",
    공급자_대표자 = "이서준",
    공급자_전화 = "02-1234-5678",
    품목 = 품목.Select(i => new { i.품명, i.규격, i.수량, 단가 = $"{i.단가:N0}", 금액 = $"{i.수량 * i.단가:N0}" }),
    합계금액 = $"{품목.Sum(i => i.수량 * i.단가):N0}",
});

// 오타를 바로 잡아 주는 보고서
Console.WriteLine($"채움 {report.Filled}개, 서식에 없는 키 [{string.Join(", ", report.UnknownKeys)}], 안 채운 칸 [{string.Join(", ", report.UnfilledFields)}]");

tpl.Save("견적서-동일상사.hwpx");
tpl.Save("견적서-동일상사.pdf");
Console.WriteLine($"저장: {Path.GetFullPath("견적서-동일상사.hwpx")} (.pdf도 함께)");
