# 명령줄 도구와 다른 언어에서 쓰기

`hantarae-gen`은 .NET 없이 도는 실행 파일 하나예요. 아직 바인딩이 없는 언어(Java·Node·Python 등)는 이 도구를 불러 쓰세요.
[GitHub Releases](https://github.com/daeha76/hanji-sdk/releases)에서 운영체제에 맞는 파일을 받아 압축을 풀면 돼요.

```sh
hantarae-gen fields 견적서.hwpx                             # 채울 수 있는 이름 목록(JSON)
hantarae-gen tables 견적서.hwpx                             # 표·셀 위치와 이름(JSON)
hantarae-gen fill 견적서.hwpx data.json -o out.hwpx         # 채우기 (.hwpx·.hwp·.pdf)
hantarae-gen fill 견적서.hwpx data.json -o out.pdf --font-dir /opt/fonts
hantarae-gen name-cells 공고문.hwp map.json -o 서식-준비.hwp # 빈 칸에 셀 이름 붙이기
hantarae-gen fonts 견적서.hwpx --font-dir /opt/fonts        # 글꼴 대체 보고서(JSON)
```

성공하면 종료 코드 0, 실패하면 1이고 이유는 표준 오류에 나와요.
서식에 없는 키는 실패가 아니라 표준 오류에 안내로만 나와요.

## Java

```java
var p = new ProcessBuilder("hantarae-gen", "fill", "견적서.hwpx", "data.json", "-o", "out.hwpx")
        .redirectErrorStream(true).start();
var log = new String(p.getInputStream().readAllBytes(), StandardCharsets.UTF_8);
if (p.waitFor() != 0) throw new IOException(log);
```

## Python

```python
subprocess.run(["hantarae-gen", "fill", "견적서.hwpx", "data.json", "-o", "out.hwpx"], check=True)
```

## Node.js

```js
await promisify(execFile)("hantarae-gen", ["fill", "견적서.hwpx", "data.json", "-o", "out.hwpx"]);
```

## C ABI

요청이 많아 프로세스를 매번 띄우기 부담스러우면 `libhantarae_sdk`를 바로 부르세요.
함수 목록은 [include/hantarae_sdk.h](../include/hantarae_sdk.h), 메모리·오류 규칙은 [crates/ffi/src/lib.rs](../crates/ffi/src/lib.rs) 머리말에 있어요.
