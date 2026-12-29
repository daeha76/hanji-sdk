# NOTICE — 서드파티 고지

hantarae-sdk는 아래 오픈소스를 **활용**하는 독립 프로젝트예요. 업스트림을 포크하거나 수정하지 않고,
정해진 버전을 의존성으로 받아 써요.

## rhwp (문서 엔진)

- 저장소: https://github.com/edwardkim/rhwp
- 사용 버전: 0.9.2 (`Cargo.toml`의 `workspace.dependencies`에 고정, 한타래 맥 앱과 같은 버전)
- 라이선스: MIT — Copyright (c) 2025-2026 Edward Kim
- 배포하는 네이티브 라이브러리·NuGet 패키지에는 rhwp의 `LICENSE`와 `THIRD_PARTY_LICENSES.md`를 함께 넣어요
  ([`licenses/rhwp`](licenses/rhwp), rhwp 버전을 올릴 때 같이 바꿔요).

## 테스트 샘플

[`tests/fixtures/NOTICE.md`](tests/fixtures/NOTICE.md)를 보세요.

## 상표

"한글", "한컴", "HWP", "HWPX"는 주식회사 한글과컴퓨터의 등록 상표예요.
hantarae-sdk는 한글과컴퓨터와 관련이 없고, 보증이나 후원을 받지 않는 독립 프로젝트예요.
