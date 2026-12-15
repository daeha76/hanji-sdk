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
    public void 잘못된_파일은_코드_10으로_실패한다()
    {
        var ex = Assert.Throws<HwpSdkException>(() => HwpTemplate.Open("not a hwp"u8));
        Assert.Equal(10, ex.Code);
    }
}
