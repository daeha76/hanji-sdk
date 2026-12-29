// 웹 서버에서 한글 문서를 만들어 내려주는 예제 (ASP.NET Core).
//
//   dotnet run --project examples/dotnet/WebApi --urls http://localhost:5080
//   curl -d @examples/templates/견적서.json -H 'Content-Type: application/json' 'http://localhost:5080/quotes?format=hwpx' -o 견적서.hwpx
using System.Text.Json;
using Hantarae.Hwp;

var app = WebApplication.CreateBuilder(args).Build();

// 서식은 시작할 때 한 번만 읽어 두고, 요청마다 새로 연다.
// HwpTemplate 하나를 여러 요청이 함께 쓰면 안 된다.
var template = File.ReadAllBytes(Path.Combine(AppContext.BaseDirectory, "견적서.hwpx"));

app.MapPost("/quotes", (JsonElement data, string format = "hwpx") =>
{
    (HwpOutputFormat Format, string Mime)? output = format.ToLowerInvariant() switch
    {
        "hwpx" => (HwpOutputFormat.Hwpx, "application/hwp+zip"),
        "hwp" => (HwpOutputFormat.Hwp, "application/x-hwp"),
        "pdf" => (HwpOutputFormat.Pdf, "application/pdf"),
        _ => null,
    };
    if (output is not var (outputFormat, mime))
        return Results.Problem("format은 hwpx, hwp, pdf 중 하나예요", statusCode: 400);

    try
    {
        using var tpl = HwpTemplate.Open(template);
        var report = tpl.FillJson(data.GetRawText());
        if (report.UnknownKeys.Count > 0)
            app.Logger.LogWarning("서식에 없는 키: {Keys}", string.Join(", ", report.UnknownKeys));
        return Results.File(tpl.Save(outputFormat), mime, $"견적서.{format.ToLowerInvariant()}");
    }
    catch (HwpSdkException e) when (e.Kind == HwpErrorKind.Data)
    {
        return Results.Problem(e.Message, statusCode: 400); // 보낸 데이터가 잘못됨
    }
});

app.Run();
