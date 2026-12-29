// 사용법: dotnet run -- <Table.hwpx> <출력 폴더>
using Hantarae.Hwp;

Console.WriteLine($"Hantarae.Hwp 네이티브 {HwpTemplate.NativeVersion}");
using var t = HwpTemplate.Open(args[0]);
var r = t.FillTable("성적", Enumerable.Range(1, 12).Select(i => new { name = $"학생{i}", kor = 90, eng = i, math = "-" }))
    ?? throw new Exception("표를 찾지 못했어요");
if (r.Rows != 12) throw new Exception($"행 수가 달라요: {r.Rows}");
Directory.CreateDirectory(args[1]);
t.Save(Path.Combine(args[1], "smoke.hwpx"));
t.Save(Path.Combine(args[1], "smoke.pdf"));
Console.WriteLine($"통과: {r.Rows}행, {t.PageCount}쪽");
