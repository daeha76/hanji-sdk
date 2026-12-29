using System.Text.Json;
using System.Text.Json.Serialization;

namespace Hantarae.Hwp;

/// <summary>저장 형식</summary>
public enum HwpOutputFormat { Hwpx = 0, Hwp = 1, Pdf = 2 }

/// <summary>서식 안의 누름틀 하나</summary>
public sealed record HwpField(
    [property: JsonPropertyName("name")] string Name,
    [property: JsonPropertyName("occurrence")] int Occurrence,
    [property: JsonPropertyName("value")] string Value,
    [property: JsonPropertyName("guide")] string Guide,
    [property: JsonPropertyName("cell")] bool Cell);

/// <summary>채우기 결과</summary>
public sealed record FillReport(
    [property: JsonPropertyName("filled")] int Filled,
    [property: JsonPropertyName("unknown_keys")] IReadOnlyList<string> UnknownKeys,
    [property: JsonPropertyName("unfilled_fields")] IReadOnlyList<string> UnfilledFields,
    [property: JsonPropertyName("overflow")] IReadOnlyDictionary<string, int> Overflow,
    [property: JsonPropertyName("tables")] IReadOnlyDictionary<string, RowsReport>? Tables,
    [property: JsonPropertyName("images")] IReadOnlyDictionary<string, int>? Images,
    [property: JsonPropertyName("replaced")] int Replaced = 0);

/// <summary>셀 그림 옵션. 크기를 안 주면 셀 안쪽에 비율을 지켜 맞춰요. 한쪽만 주면 다른 쪽은 그림 비율로 정해요.</summary>
public sealed record ImageOptions
{
    [JsonPropertyName("width_mm")] public double? WidthMm { get; init; }
    [JsonPropertyName("height_mm")] public double? HeightMm { get; init; }
    /// <summary>셀 글자를 지우지 않고 그림을 얹어요 (예: 이름 위에 도장)</summary>
    [JsonPropertyName("keep_text")] public bool KeepText { get; init; }
}

/// <summary>표 반복 행 채우기 결과</summary>
public sealed record RowsReport(
    [property: JsonPropertyName("rows")] int Rows,
    [property: JsonPropertyName("template_rows")] int TemplateRows,
    [property: JsonPropertyName("added")] int Added,
    [property: JsonPropertyName("removed")] int Removed,
    [property: JsonPropertyName("filled")] int Filled,
    [property: JsonPropertyName("unknown_keys")] IReadOnlyList<string> UnknownKeys);

/// <summary>표 셀 하나. <see cref="VisibleCol"/>는 폭 0인 보이지 않는 격자 칸을 뺀 열 번호예요.</summary>
public sealed record HwpTableCell(
    [property: JsonPropertyName("row")] int Row,
    [property: JsonPropertyName("col")] int Col,
    [property: JsonPropertyName("visible_col")] int VisibleCol,
    [property: JsonPropertyName("row_span")] int RowSpan,
    [property: JsonPropertyName("col_span")] int ColSpan,
    [property: JsonPropertyName("name")] string? Name,
    [property: JsonPropertyName("text")] string Text,
    [property: JsonPropertyName("pictures")] int Pictures);

/// <summary>서식 안의 표 하나 (문서 순서)</summary>
public sealed record HwpTable(
    [property: JsonPropertyName("rows")] int Rows,
    [property: JsonPropertyName("cols")] int Cols,
    [property: JsonPropertyName("visible_cols")] int VisibleCols,
    [property: JsonPropertyName("cells")] IReadOnlyList<HwpTableCell> Cells);

/// <summary>
/// PDF 저장 옵션. 한글 글꼴이 없는 서버(특히 리눅스)에서는 <see cref="FontDirs"/>에 글꼴 폴더를 지정하세요.
/// 탐색 순서: FontDirs → 환경변수 RHWP_FONT_PATH → 시스템 글꼴.
/// </summary>
public sealed record PdfOptions
{
    [JsonPropertyName("font_dirs")] public IReadOnlyList<string> FontDirs { get; init; } = [];
    /// <summary>문서 글꼴이 없을 때 쓸 명조 계열 (예: "NanumMyeongjo")</summary>
    [JsonPropertyName("fallback_serif")] public string? FallbackSerif { get; init; }
    /// <summary>문서 글꼴이 없을 때 쓸 고딕 계열 (예: "NanumGothic")</summary>
    [JsonPropertyName("fallback_sans")] public string? FallbackSans { get; init; }
    [JsonPropertyName("fallback_mono")] public string? FallbackMono { get; init; }
    /// <summary>false면 메모리를 덜 쓰지만 PDF에서 글자 선택·검색이 안 돼요.</summary>
    [JsonPropertyName("embed_text")] public bool EmbedText { get; init; } = true;
}

/// <summary>
/// PDF 글꼴 대체 보고서. 서버에 문서 글꼴이 없으면 <see cref="MissingFonts"/>에 이름이 들어가요.
/// PDF와 같은 글자 배치로 만든 실제 사용 결과예요.
/// </summary>
public sealed record PdfFontReport(
    [property: JsonPropertyName("fonts")] IReadOnlyList<PdfFontUse> Fonts,
    [property: JsonPropertyName("missing_fonts")] IReadOnlyList<string> MissingFonts,
    [property: JsonPropertyName("missing_glyphs")] int MissingGlyphs,
    [property: JsonPropertyName("missing_chars")] string MissingChars,
    [property: JsonPropertyName("fallback_fonts")] IReadOnlyDictionary<string, string>? FallbackFonts)
{
    /// <summary>모든 문서 글꼴이 서버에 있고 빈 네모(□)로 찍힌 글자도 없으면 true</summary>
    [JsonIgnore] public bool IsClean => MissingFonts.Count == 0 && MissingGlyphs == 0;
}

/// <summary>문서 글꼴 하나의 사용 결과. <see cref="Used"/>는 실제로 찍은 글꼴(많이 쓴 순).</summary>
public sealed record PdfFontUse(
    [property: JsonPropertyName("requested")] string Requested,
    [property: JsonPropertyName("found")] bool Found,
    [property: JsonPropertyName("glyphs")] int Glyphs,
    [property: JsonPropertyName("substituted_glyphs")] int SubstitutedGlyphs,
    [property: JsonPropertyName("used")] IReadOnlyList<PdfUsedFace> Used,
    [property: JsonPropertyName("pages")] IReadOnlyList<int> Pages);

/// <summary>실제로 찍은 글꼴과 글자 수</summary>
public sealed record PdfUsedFace(
    [property: JsonPropertyName("family")] string Family,
    [property: JsonPropertyName("glyphs")] int Glyphs);

/// <summary>오류 종류. 값은 C ABI 오류 코드와 같아요.</summary>
public enum HwpErrorKind
{
    /// <summary>SDK에 넘긴 인자가 잘못됨</summary>
    Argument = 1,
    /// <summary>엔진 내부 오류. 서식 파일과 함께 이슈로 알려 주세요.</summary>
    Internal = 2,
    /// <summary>HWP/HWPX가 아니거나 열 수 없는 파일 (사용자가 올린 파일이면 여기로 와요)</summary>
    Open = 10,
    /// <summary>채울 데이터의 형식이 잘못됨</summary>
    Data = 20,
    /// <summary>값을 서식에 넣지 못함</summary>
    Fill = 30,
    /// <summary>저장 실패</summary>
    Save = 40,
    /// <summary>저장본을 다시 열어 비교했더니 내용이 다름</summary>
    Verify = 50,
}

/// <summary>SDK 오류. <see cref="Kind"/>로 종류를 갈라 처리하세요.</summary>
public sealed class HwpSdkException(int code, string message) : Exception(message)
{
    /// <summary>C ABI 오류 코드</summary>
    public int Code { get; } = code;
    /// <summary>오류 종류</summary>
    public HwpErrorKind Kind => (HwpErrorKind)Code;
}

/// <summary>
/// HWP/HWPX 서식 하나. 누름틀 이름 = 데이터 키.
/// <code>
/// using var tpl = HwpTemplate.Open("견적서.hwpx");
/// tpl.Fill(new { 거래처 = "동일", 합계 = 1200000 });
/// tpl.Save("out.pdf");
/// </code>
/// 한 인스턴스를 여러 스레드에서 동시에 쓰지 마세요.
/// </summary>
public sealed class HwpTemplate : IDisposable
{
    private IntPtr _handle;

    private HwpTemplate(IntPtr handle) => _handle = handle;

    /// <summary>네이티브 SDK 버전</summary>
    public static string NativeVersion =>
        System.Runtime.InteropServices.Marshal.PtrToStringUTF8(Native.Version()) ?? "";

    /// <summary>파일에서 서식을 연다 (.hwp·.hwpx, 확장자가 아니라 내용으로 구분).</summary>
    /// <exception cref="HwpSdkException">HWP/HWPX가 아니거나 열 수 없음 (<see cref="HwpErrorKind.Open"/>)</exception>
    public static HwpTemplate Open(string path) => Open(File.ReadAllBytes(path));

    /// <summary>스트림의 현재 위치부터 끝까지 읽어 서식을 연다 (업로드 파일, 포함 리소스 등). 스트림은 닫지 않는다.</summary>
    /// <exception cref="HwpSdkException">HWP/HWPX가 아니거나 열 수 없음 (<see cref="HwpErrorKind.Open"/>)</exception>
    public static HwpTemplate Open(Stream stream)
    {
        using var buffer = new MemoryStream();
        stream.CopyTo(buffer);
        return Open(buffer.GetBuffer().AsSpan(0, (int)buffer.Length));
    }

    /// <summary>바이트에서 서식을 연다. 같은 서식을 여러 번 채울 때는 바이트를 메모리에 두고 매번 여세요.</summary>
    /// <exception cref="HwpSdkException">HWP/HWPX가 아니거나 열 수 없음 (<see cref="HwpErrorKind.Open"/>)</exception>
    /// <exception cref="PlatformNotSupportedException">이 OS·CPU용 네이티브 라이브러리가 없음</exception>
    public static unsafe HwpTemplate Open(ReadOnlySpan<byte> data)
    {
        fixed (byte* p = data)
        {
            int code;
            IntPtr handle, err;
            try
            {
                code = Native.Open(p, (nuint)data.Length, out handle, out err);
            }
            catch (DllNotFoundException e)
            {
                throw new PlatformNotSupportedException(
                    $"네이티브 라이브러리(hantarae_sdk)를 불러오지 못했어요. 현재 환경: {System.Runtime.InteropServices.RuntimeInformation.RuntimeIdentifier}. " +
                    "지원: win-x64, linux-x64, linux-arm64(glibc 2.35 이상, Alpine 제외), osx-arm64, osx-x64.", e);
            }
            Check(code, err);
            return new HwpTemplate(handle);
        }
    }

    /// <summary>지금 내용으로 조판한 쪽수</summary>
    public int PageCount => (int)Native.PageCount(Handle);

    /// <summary>누름틀 목록 (문서 순서)</summary>
    public IReadOnlyList<HwpField> Fields
    {
        get
        {
            Check(Native.Fields(Handle, out var json, out var err), err);
            return JsonSerializer.Deserialize<List<HwpField>>(Native.TakeString(json) ?? "[]")!;
        }
    }

    /// <summary>
    /// 객체·딕셔너리로 채운다. 값이 배열이면 같은 이름의 누름틀에 문서 순서대로 하나씩 넣는다.
    /// 값이 객체 배열이면 표 반복 행으로 채운다(<see cref="FillTable"/> 참고).
    /// </summary>
    public FillReport Fill(object data) => FillJson(JsonSerializer.Serialize(data));

    /// <summary>표 목록 (문서 순서, 표 안 표 포함). 셀 이름과 글자를 준다.</summary>
    public IReadOnlyList<HwpTable> Tables
    {
        get
        {
            Check(Native.Tables(Handle, out var json, out var err), err);
            return JsonSerializer.Deserialize<List<HwpTable>>(Native.TakeString(json) ?? "[]")!;
        }
    }

    /// <summary>
    /// 표 반복 행을 채운다. 각 행 객체의 속성 이름 = 셀 이름(한글: 셀 속성 → 필드 이름) 또는 셀 안 누름틀 이름.
    /// 데이터가 많으면 마지막 반복 행을 복제해 늘리고, 적으면 남는 행을 지운다(<paramref name="keepExtraRows"/>면 비워 둔다).
    /// <code>tpl.FillTable("품목", items.Select(i => new { 품명 = i.Name, 수량 = i.Qty }));</code>
    /// </summary>
    /// <param name="label">보고서에 쓰는 이름표</param>
    /// <param name="rows">행 객체들. 하나가 표 한 행이다.</param>
    /// <param name="keepExtraRows">데이터보다 서식 행이 많을 때 지우지 않고 비워 둔다 (줄 수가 정해진 인쇄 서식용)</param>
    /// <returns>결과. 셀 이름이 어느 표에도 없으면 null.</returns>
    public RowsReport? FillTable(string label, IEnumerable<object> rows, bool keepExtraRows = false)
    {
        var payload = new Dictionary<string, object>
        {
            [label] = new Dictionary<string, object> { ["rows"] = rows.ToList(), ["keep_extra_rows"] = keepExtraRows },
        };
        var report = FillJson(JsonSerializer.Serialize(payload));
        return report.Tables is { } t && t.TryGetValue(label, out var r) ? r : null;
    }

    /// <summary>
    /// 이름이 <paramref name="cellName"/>인 모든 셀에 그림(PNG·JPEG·GIF·BMP)을 넣는다. 도장·서명·로고·사진용.
    /// </summary>
    /// <returns>그림을 넣은 셀 수 (그 이름의 셀이 없으면 0)</returns>
    public int SetCellImage(string cellName, ReadOnlySpan<byte> image, ImageOptions? options = null)
    {
        var spec = new Dictionary<string, object?>
        {
            ["image"] = Convert.ToBase64String(image),
            ["width_mm"] = options?.WidthMm,
            ["height_mm"] = options?.HeightMm,
            ["keep_text"] = options?.KeepText ?? false,
        };
        var report = FillJson(JsonSerializer.Serialize(new Dictionary<string, object> { [cellName] = spec }));
        return report.Images is { } m && m.TryGetValue(cellName, out var n) ? n : 0;
    }

    /// <summary>
    /// 서식 준비: 누름틀·셀 이름이 없는 서식(관공서 별지 서식 등)의 빈 칸에 셀 이름을 붙인다.
    /// 한 번 붙여 <see cref="Save(string, PdfOptions?)"/>로 저장해 두면 그다음부터는 <see cref="Fill"/>로 이름만 써서 채운다.
    /// 바깥 키 = 표를 찾는 말(그 글자가 든 첫 표, 또는 "#번호"), 안쪽 = 셀 이름 → [행, 열] 또는 [[행, 열], ...].
    /// 행·열은 <see cref="Tables"/>의 Row·Col 이에요.
    /// <code>
    /// tpl.NameCells(new Dictionary&lt;string, object&gt; {
    ///     ["감리자지정 신청서"] = new Dictionary&lt;string, int[][]&gt; { ["사업주체_상호"] = [[4, 3]] } });
    /// </code>
    /// </summary>
    /// <returns>이름을 붙인 칸 수</returns>
    public int NameCells(object map) => NameCellsJson(JsonSerializer.Serialize(map));

    /// <summary><see cref="NameCells"/>와 같고, 지도를 JSON 글자로 받는다 (예: 파일에서 읽은 셀 지도).</summary>
    public int NameCellsJson(string json)
    {
        Check(Native.NameCells(Handle, json, out var n, out var err), err);
        return (int)n;
    }

    /// <summary>
    /// 문장 속 글자 자리를 바꾼다(예: "년    월    일" → "2026년 12월 16일"). 누름틀을 둘 수 없는 자리용.
    /// <paramref name="table"/>을 주면 그 표 안에서만 바꾼다. 글자 모양은 지운 글자를 잇는다.
    /// </summary>
    /// <returns>바꾼 수</returns>
    public int ReplaceText(string find, string with, string? table = null)
    {
        var item = new Dictionary<string, string> { ["find"] = find, ["with"] = with };
        if (table is not null) item["table"] = table;
        var payload = new Dictionary<string, object> { ["$replace"] = new[] { item } };
        return FillJson(JsonSerializer.Serialize(payload)).Replaced;
    }

    /// <summary><see cref="Fill"/>과 같고, 데이터를 JSON 글자로 받는다. 형식은 명령줄 도구의 data.json과 같다.</summary>
    public FillReport FillJson(string json)
    {
        Check(Native.Fill(Handle, json, out var report, out var err), err);
        return JsonSerializer.Deserialize<FillReport>(Native.TakeString(report) ?? "{}")!;
    }

    /// <summary>저장한 바이트. HWP/HWPX는 다시 열어 검증한 결과만 돌려준다.</summary>
    public byte[] Save(HwpOutputFormat format)
    {
        Check(Native.Save(Handle, (int)format, out var p, out var len, out var err), err);
        return TakeBytes(p, len);
    }

    /// <summary>저장한 바이트를 스트림에 쓴다. 스트림은 닫지 않는다.</summary>
    public void Save(Stream stream, HwpOutputFormat format) => stream.Write(Save(format));

    private static byte[] TakeBytes(IntPtr p, nuint len)
    {
        try
        {
            var bytes = new byte[(int)len];
            System.Runtime.InteropServices.Marshal.Copy(p, bytes, 0, bytes.Length);
            return bytes;
        }
        finally { Native.BytesFree(p, len); }
    }

    /// <summary>옵션을 주어 PDF로 저장한다.</summary>
    public byte[] SavePdf(PdfOptions? options = null)
    {
        var json = options is null ? null : JsonSerializer.Serialize(options);
        Check(Native.SavePdf(Handle, json, out var p, out var len, out var err), err);
        return TakeBytes(p, len);
    }

    /// <summary>
    /// PDF로 저장하고 글꼴 대체 보고서를 함께 돌려준다. 보고서 때문에 <see cref="SavePdf"/>보다 시간이 더 든다.
    /// <code>
    /// var (pdf, fonts) = tpl.SavePdfWithReport(new PdfOptions { FontDirs = ["/opt/fonts"] });
    /// if (!fonts.IsClean) log.Warn($"글꼴 대체: {string.Join(", ", fonts.MissingFonts)}");
    /// </code>
    /// </summary>
    public (byte[] Pdf, PdfFontReport Fonts) SavePdfWithReport(PdfOptions? options = null)
    {
        var json = options is null ? null : JsonSerializer.Serialize(options);
        Check(Native.SavePdfReport(Handle, json, out var p, out var len, out var report, out var err), err);
        var bytes = TakeBytes(p, len);
        return (bytes, JsonSerializer.Deserialize<PdfFontReport>(Native.TakeString(report) ?? "{}")!);
    }

    /// <summary>PDF를 만들지 않고 글꼴 대체 보고서만 만든다 (서버 글꼴 점검용).</summary>
    public PdfFontReport PdfFontReport(PdfOptions? options = null)
    {
        var json = options is null ? null : JsonSerializer.Serialize(options);
        Check(Native.PdfFontReport(Handle, json, out var report, out var err), err);
        return JsonSerializer.Deserialize<PdfFontReport>(Native.TakeString(report) ?? "{}")!;
    }

    /// <summary>확장자(.hwpx·.hwp·.pdf)로 형식을 골라 파일에 저장한다.</summary>
    public void Save(string path, PdfOptions? pdfOptions = null)
    {
        if (pdfOptions is not null && Path.GetExtension(path).Equals(".pdf", StringComparison.OrdinalIgnoreCase))
        {
            File.WriteAllBytes(path, SavePdf(pdfOptions));
            return;
        }
        var format = Path.GetExtension(path).ToLowerInvariant() switch
        {
            ".hwpx" => HwpOutputFormat.Hwpx,
            ".hwp" => HwpOutputFormat.Hwp,
            ".pdf" => HwpOutputFormat.Pdf,
            var ext => throw new ArgumentException($"지원하지 않는 확장자: {ext}", nameof(path)),
        };
        File.WriteAllBytes(path, Save(format));
    }

    /// <summary>네이티브 메모리를 돌려준다. <c>using</c>으로 쓰면 저절로 불린다.</summary>
    public void Dispose()
    {
        if (_handle != IntPtr.Zero)
        {
            Native.Close(_handle);
            _handle = IntPtr.Zero;
        }
        GC.SuppressFinalize(this);
    }

    ~HwpTemplate() => Dispose();

    private IntPtr Handle => _handle != IntPtr.Zero ? _handle : throw new ObjectDisposedException(nameof(HwpTemplate));

    private static void Check(int code, IntPtr err)
    {
        var message = Native.TakeString(err);
        if (code != 0) throw new HwpSdkException(code, message ?? $"오류 코드 {code}");
    }
}
