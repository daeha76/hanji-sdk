using System.Runtime.InteropServices;

namespace Hantarae.Hwp;

/// <summary>crates/ffi 의 C ABI. 공개 API는 <see cref="HwpTemplate"/>를 쓴다.</summary>
internal static unsafe partial class Native
{
    private const string Lib = "hantarae_sdk";

    [LibraryImport(Lib, EntryPoint = "hantarae_version")]
    internal static partial IntPtr Version();

    [LibraryImport(Lib, EntryPoint = "hantarae_open")]
    internal static partial int Open(byte* data, nuint len, out IntPtr template, out IntPtr err);

    [LibraryImport(Lib, EntryPoint = "hantarae_close")]
    internal static partial void Close(IntPtr template);

    [LibraryImport(Lib, EntryPoint = "hantarae_page_count")]
    internal static partial uint PageCount(IntPtr template);

    [LibraryImport(Lib, EntryPoint = "hantarae_fields")]
    internal static partial int Fields(IntPtr template, out IntPtr json, out IntPtr err);

    [LibraryImport(Lib, EntryPoint = "hantarae_tables")]
    internal static partial int Tables(IntPtr template, out IntPtr json, out IntPtr err);

    [LibraryImport(Lib, EntryPoint = "hantarae_fill", StringMarshalling = StringMarshalling.Utf8)]
    internal static partial int Fill(IntPtr template, string json, out IntPtr report, out IntPtr err);

    [LibraryImport(Lib, EntryPoint = "hantarae_name_cells", StringMarshalling = StringMarshalling.Utf8)]
    internal static partial int NameCells(IntPtr template, string json, out uint count, out IntPtr err);

    [LibraryImport(Lib, EntryPoint = "hantarae_save")]
    internal static partial int Save(IntPtr template, int format, out IntPtr bytes, out nuint len, out IntPtr err);

    [LibraryImport(Lib, EntryPoint = "hantarae_save_pdf", StringMarshalling = StringMarshalling.Utf8)]
    internal static partial int SavePdf(IntPtr template, string? optionsJson, out IntPtr bytes, out nuint len, out IntPtr err);

    [LibraryImport(Lib, EntryPoint = "hantarae_save_pdf_report", StringMarshalling = StringMarshalling.Utf8)]
    internal static partial int SavePdfReport(IntPtr template, string? optionsJson, out IntPtr bytes, out nuint len, out IntPtr report, out IntPtr err);

    [LibraryImport(Lib, EntryPoint = "hantarae_pdf_font_report", StringMarshalling = StringMarshalling.Utf8)]
    internal static partial int PdfFontReport(IntPtr template, string? optionsJson, out IntPtr json, out IntPtr err);

    [LibraryImport(Lib, EntryPoint = "hantarae_string_free")]
    internal static partial void StringFree(IntPtr s);

    [LibraryImport(Lib, EntryPoint = "hantarae_bytes_free")]
    internal static partial void BytesFree(IntPtr p, nuint len);

    /// <summary>Rust 문자열을 읽고 바로 돌려준다.</summary>
    internal static string? TakeString(IntPtr s)
    {
        if (s == IntPtr.Zero) return null;
        try { return Marshal.PtrToStringUTF8(s); }
        finally { StringFree(s); }
    }
}
