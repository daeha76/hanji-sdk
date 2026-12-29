/* hantarae-sdk C ABI. 규칙은 crates/ffi/src/lib.rs 머리말을 보세요. */
#ifndef HANTARAE_SDK_H
#define HANTARAE_SDK_H
#include <stddef.h>
#include <stdint.h>
#ifdef __cplusplus
extern "C" {
#endif

#define HANTARAE_OK 0
#define HANTARAE_ERR_ARGUMENT 1
#define HANTARAE_ERR_PANIC 2
/* 10 열기, 20 데이터, 30 채우기, 40 저장, 50 검증 */

#define HANTARAE_FORMAT_HWPX 0
#define HANTARAE_FORMAT_HWP 1
#define HANTARAE_FORMAT_PDF 2

typedef struct HantaraeTemplate HantaraeTemplate;

const char *hantarae_version(void);
int32_t hantarae_open(const uint8_t *data, size_t len, HantaraeTemplate **out, char **out_err);
void hantarae_close(HantaraeTemplate *t);
uint32_t hantarae_page_count(const HantaraeTemplate *t);
int32_t hantarae_fields(const HantaraeTemplate *t, char **out_json, char **out_err);
/* 표 목록 JSON: [{"addr":{...},"rows":6,"cols":4,"visible_cols":4,"cells":[{"row","col","visible_col","row_span","col_span","name","text"}]}] */
int32_t hantarae_tables(const HantaraeTemplate *t, char **out_json, char **out_err);
/* json 값이 객체 배열이면 표 반복 행: {"품목":[{"품명":"A","수량":1}]} 또는 {"품목":{"rows":[...],"keep_extra_rows":true}}
   값이 {"image":"<base64>"}이면 그 이름의 셀 모두에 그림: {"도장":{"image":"...","width_mm":20,"height_mm":null,"keep_text":false}} */
int32_t hantarae_fill(HantaraeTemplate *t, const char *json, char **out_report, char **out_err);
int32_t hantarae_name_cells(HantaraeTemplate *t, const char *json, uint32_t *out_count, char **out_err);
int32_t hantarae_save(const HantaraeTemplate *t, int32_t format, uint8_t **out, size_t *out_len, char **out_err);
/* options_json: NULL 이면 기본값. {"font_dirs":[...],"fallback_sans":"...","fallback_serif":"...","fallback_mono":"...","embed_text":true} */
int32_t hantarae_save_pdf(const HantaraeTemplate *t, const char *options_json, uint8_t **out, size_t *out_len, char **out_err);
/* PDF + 글꼴 대체 보고서 JSON. out_report 는 NULL 허용.
   {"fonts":[{"requested","found","glyphs","substituted_glyphs","used":[{"family","glyphs"}],"pages"}],"missing_fonts":[],"missing_glyphs":0,"missing_chars":"","fallback_fonts":{"serif":"..."}} */
int32_t hantarae_save_pdf_report(const HantaraeTemplate *t, const char *options_json, uint8_t **out, size_t *out_len, char **out_report, char **out_err);
/* PDF 없이 글꼴 대체 보고서만 (서버 글꼴 점검용) */
int32_t hantarae_pdf_font_report(const HantaraeTemplate *t, const char *options_json, char **out_json, char **out_err);
void hantarae_string_free(char *s);
void hantarae_bytes_free(uint8_t *p, size_t len);

#ifdef __cplusplus
}
#endif
#endif
