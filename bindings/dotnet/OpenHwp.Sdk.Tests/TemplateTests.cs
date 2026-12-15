using OpenHwp.Sdk;
using Xunit;

public class TemplateTests
{
    private static string Fixture(string name) => Path.Combine(AppContext.BaseDirectory, "fixtures", name);

    [Fact]
    public void 누름틀_목록을_읽는다()
    {
        using var t = HwpTemplate.Open(Fixture("field-01.hwp"));
        Assert.NotEmpty(t.Fields);
        Assert.True(t.PageCount > 0);
    }

    [Fact]
    public void 채우고_HWPX로_저장하면_다시_열어도_값이_남는다()
    {
        using var t = HwpTemplate.Open(Fixture("field-01.hwp"));
        var name = t.Fields[0].Name;
        var report = t.Fill(new Dictionary<string, object> { [name] = "오픈HWP 테스트", ["없는키"] = 1 });
        Assert.True(report.Filled > 0);
        Assert.Contains("없는키", report.UnknownKeys);

        var bytes = t.Save(HwpOutputFormat.Hwpx);
        using var again = HwpTemplate.Open(bytes);
        Assert.Contains(again.Fields, f => f.Name == name && f.Value == "오픈HWP 테스트");
    }

    [Fact]
    public void PDF로_저장한다()
    {
        using var t = HwpTemplate.Open(Fixture("field-01.hwp"));
        var pdf = t.Save(HwpOutputFormat.Pdf);
        Assert.Equal("%PDF"u8.ToArray(), pdf[..4]);
    }

    [Fact]
    public void PDF_옵션으로_저장한다()
    {
        using var t = HwpTemplate.Open(Fixture("field-01.hwp"));
        var pdf = t.SavePdf(new PdfOptions { EmbedText = false });
        Assert.Equal("%PDF"u8.ToArray(), pdf[..4]);
    }

    [Fact]
    public void PDF_글꼴_보고서를_함께_돌려준다()
    {
        using var t = HwpTemplate.Open(Fixture("field-01.hwp"));
        var (pdf, fonts) = t.SavePdfWithReport();
        Assert.Equal("%PDF"u8.ToArray(), pdf[..4]);
        Assert.NotEmpty(fonts.Fonts);
        foreach (var f in fonts.Fonts)
        {
            Assert.Equal(f.Glyphs, f.Used.Sum(u => u.Glyphs));
            Assert.Equal(!f.Found, fonts.MissingFonts.Contains(f.Requested));
        }
        var only = t.PdfFontReport();
        Assert.Equal(fonts.MissingFonts, only.MissingFonts);
    }

    [Fact]
    public void 잘못된_파일은_코드_10으로_실패한다()
    {
        var ex = Assert.Throws<HwpSdkException>(() => HwpTemplate.Open("not a hwp"u8));
        Assert.Equal(10, ex.Code);
    }

    [Fact]
    public void 표_반복_행을_채운다()
    {
        using var t = HwpTemplate.Open(Fixture("Table.hwpx"));
        var rows = Enumerable.Range(0, 10).Select(i => new { name = $"학생{i}", kor = 90, eng = i, math = "-" });
        var r = t.FillTable("성적", rows);
        Assert.NotNull(r);
        Assert.Equal(4, r!.TemplateRows);
        Assert.Equal(6, r.Added);
        Assert.Empty(r.UnknownKeys);

        using var again = HwpTemplate.Open(t.Save(HwpOutputFormat.Hwpx));
        var table = again.Tables.Single(x => x.Cells.Any(c => c.Name == "kor"));
        Assert.Equal(12, table.Rows);
        Assert.Equal("학생9", table.Cells.Single(c => c.Row == 10 && c.Col == 0).Text);
        Assert.Equal("합계", table.Cells.Single(c => c.Row == 11 && c.Col == 0).Text);
    }

    [Fact]
    public void 셀_이름이_없으면_null()
    {
        using var t = HwpTemplate.Open(Fixture("Table.hwpx"));
        Assert.Null(t.FillTable("없음", [new { zzz = 1 }]));
    }

    [Fact]
    public void 셀에_그림을_넣는다()
    {
        var png = Convert.FromBase64String("iVBORw0KGgoAAAANSUhEUgAAAAQAAAACCAIAAADwyuo0AAAAEElEQVR4nGP4z8AARwzIHABvqgf5gNwAKAAAAABJRU5ErkJggg==");
        using var t = HwpTemplate.Open(Fixture("Table.hwpx"));
        Assert.Equal(1, t.SetCellImage("표1", png, new ImageOptions { WidthMm = 10 }));
        Assert.Equal(0, t.SetCellImage("없는셀", png));
        using var again = HwpTemplate.Open(t.Save(HwpOutputFormat.Hwp));
        Assert.Equal(1, again.Tables[0].Cells.Single(c => c.Row == 0 && c.Col == 0).Pictures);
    }
}
