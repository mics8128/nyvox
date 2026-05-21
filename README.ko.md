<div align="center">

# 🎙️ Nyvox

### 단축키를 누르고 → 말하면 → 그 자리, 커서 위치에 텍스트가 입력됩니다. 어떤 앱에서든.

**빠르고, 프라이빗하며, 타협 없는 데스크톱 전체용 음성-텍스트 레이어.**

[English](./README.md) · [繁體中文](./README.zh-TW.md) · [简体中文](./README.zh-CN.md) · [日本語](./README.ja.md) · 한국어 · [Español](./README.es.md)

![status](https://img.shields.io/badge/status-MVP-orange)
![platform](https://img.shields.io/badge/platform-macOS%20primary%20%7C%20Windows%20in%20progress-000000)
![Tauri](https://img.shields.io/badge/Tauri-2-24C8DB?logo=tauri&logoColor=white)
![Rust](https://img.shields.io/badge/Rust-1.85+-CE412B?logo=rust&logoColor=white)
![React](https://img.shields.io/badge/React-19-61DAFB?logo=react&logoColor=white)
![license](https://img.shields.io/badge/license-MIT-green)

</div>

---

## Nyvox란

Nyvox는 **데스크톱 어디에서나** 음성을 텍스트로 바꿔 줍니다. 단축키를 누른 채 말하면 인식된 텍스트가 커서가 있는 입력란에 그대로 입력됩니다 — 에디터, 브라우저, 채팅 앱, 터미널 어디서든. 창을 전환할 필요도, 복사-붙여넣기를 반복할 필요도 없습니다.

Nyvox는 **CJK 우선**으로 만들어졌습니다: 대부분의 받아쓰기 도구가 중국어/일본어/한국어를 부차적으로 취급하는 반면, Nyvox는 중국어-영어 혼용(中英混打) 받아쓰기를 일급의, 그리고 *충실한* 경험으로 만듭니다 — 그리고 당신이 실제로 말한 단어를 절대 고쳐 쓰지 않습니다.

내부는 장난감이 아니라 제대로 된 도구로 설계되어 있습니다: **Rust 코어**에 **Tauri + React** 셸을 얹었고, 인식, 음성 활동 감지(VAD), 텍스트 삽입, 설정 저장이 모두 교체 가능한 trait로 되어 있습니다. 코어를 건드리지 않고도 인식 엔진을 바꾸거나 새 플랫폼을 추가할 수 있습니다.

- ⚡ **즉시** — 말하는 동안 스트리밍 partial이 표시되고, 말을 멈추는 순간 텍스트가 입력됩니다.
- 🀄 **충실한 CJK / 中英混打** — 자동 번체⇄간체 정규화(자형만 변환 — 軟件는 軟件 그대로), 중국어와 라틴 문자/숫자 사이의 깔끔한 띄어쓰기(`82% 中文`), 선택적 전각 문장 부호. 고치는 것은 띄어쓰기와 자형이지, 당신의 표현이 아닙니다.
- 🛟 **단어를 절대 잃지 않음** — 인식된 텍스트는 *절대* 조용히 사라지지 않습니다. 삽입에 실패하면 텍스트가 보존되어 한 번의 탭으로 복사/다시 시도할 수 있습니다.
- 🎯 **원하는 곳에 입력** — 키보드 이벤트로 커서 위치에 직접 삽입하며, 자신의 설정 창에는 절대 입력하지 않습니다.
- 🔒 **기본적으로 프라이빗** — API 키는 macOS Keychain에 저장되고, 인식 엔드포인트는 당신이 선택하며, 원본 음성은 인식 후 폐기됩니다.
- 🌍 **당신의 언어로** — 전체 인터페이스가 **English, 繁體中文, 简体中文, 日本語, 한국어, Español**로 현지화되어 있으며, 시스템 언어를 따르되 수동으로 바꿀 수 있습니다.
- 🪶 **방해하지 않음** — 플로팅 HUD는 음성 세션 중에만 나타나고, 그 외에는 Nyvox가 메뉴 막대에 조용히 머뭅니다.

## CJK를 위해 설계됨 · 中英混打

이것이 Nyvox의 차별점입니다. 영어 문장을 전제로 한 받아쓰기 도구는 code-switching을 잘 처리하지 못합니다: 中文와 영어 사이의 공백을 빠뜨리고, 중국어 문장에 반각 문장 부호를 남기거나, "친절하게" 당신의 어휘를 지역 변형으로 바꿔 버립니다. Nyvox는 충실한 CJK 출력을 일급의 작업으로 다룹니다:

- **충실한 번체 ⇄ 간체** — OpenCC 기반의 자형 정규화와 올바른 모호성 해소(头发 → 頭髮 vs 发现 → 發現). 바꾸는 것은 *자형*이지 *단어*가 아닙니다: 軟件라고 말하면 번체 모드에서도 軟件를 얻습니다 — Nyvox는 당신 모르게 軟件/視頻를 軟體/影片로 바꾸지 않습니다.
- **CJK ↔ 라틴 문자 띄어쓰기** — 손으로 직접 넣었을 공백을 자동으로 삽입합니다: `用了 GPT 之後`, `82% 中文`, `C++ 很快`.
- **전각 문장 부호(선택)** — 중국어 문맥에서만 `,。?`를 전각 형태로 변환하고, `3.14`, `12:30`, `Backbone.js`는 그대로 둡니다.
- **출력 자형은 설정 항목** — 끄기 / 번체 / 간체. UI 로케일별로 기본값이 정해지며, 인식 언어와는 독립적입니다.
- **CJK 우선이지, 중국어 전용이 아님** — 중국어에는 오늘 이러한 내장 규칙이 적용됩니다. 일본어와 한국어는 일급의 UI/인식 로케일이지만, 원어민이 검토한 규칙이 추가되기 전까지는 **그대로 통과**합니다(자형/띄어쓰기/경어 추측에 의한 고쳐 쓰기 없음).

> 핵심 원칙: **음성 입력은 충실하게.** Nyvox는 띄어쓰기, 자형, 문장 부호 너비를 고칠 뿐, 당신이 말한 단어를 조용히 고쳐 쓰는 일은 결코 없습니다.

## 작동 방식

```mermaid
flowchart LR
    HK([전역 단축키]) --> CAP[마이크 캡처<br/>cpal · VAD]
    CAP --> ENG[OpenAI-compatible<br/>인식 엔진<br/>SSE 스트리밍 / batch]
    ENG --> POST[후처리<br/>문장 부호 · 언어]
    POST --> OUT{출력}
    OUT -->|auto-insert primary| CG[CGEvent / native input<br/>커서 위치에 삽입]
    OUT -->|explicit recovery| CB[복사 / retry paste<br/>클립보드 복구]
    CAP -. 음량/상태 .-> HUD[[플로팅 HUD]]
    ENG -. partial .-> HUD
```

## 주요 특징

| | |
|---|---|
| 🧩 **모듈식 코어** | 인식 엔진, VAD, 텍스트 삽입, 설정 저장이 모두 교체 가능한 trait이며, 플랫폼 비의존 로직은 `nyvox-core`에 모여 있습니다. |
| 🔌 **교체 가능한 인식** | MVP는 OpenAI 호환 클라우드 인식(SSE streaming, SSE가 약하면 batch로 자동 폴백)을 사용합니다. 온디바이스 인식(Whisper.cpp 등)은 예정된 트랙입니다. |
| ⌨️ **유연한 단축키** | 모든 플랫폼에서 조합 키를 지원하며, macOS에서는 단독 **오른쪽 Command / 오른쪽 Option / 오른쪽 Control**을 누르고 말하기 키로 사용할 수 있습니다. 캡처 시 검증으로 안전하지 않거나 실수하기 쉬운 바인딩을 차단합니다. |
| 🖥️ **플랫폼 adapter** | macOS는 Accessibility / CGEvent 직접 삽입을, Windows는 SendInput Unicode 경로(진행 중)를 사용합니다. |
| 🛡️ **페일세이프** | 보안 입력 감지나 삽입 실패 시 텍스트를 보존하고 HUD 복구 카드(복사 / ⌘V 다시 시도, 클립보드 저장-복원 격리 포함)로 안내합니다. |
| 🪟 **플로팅 HUD** | 테두리 없이 항상 위에 떠 있는 창으로, 세션 중에만 나타나 실시간 음량과 인식 텍스트를 표시합니다. |
| 🀄 **충실한 CJK 출력** | OpenCC 번체⇄간체(자형만, 표현은 그대로), CJK↔라틴 자동 띄어쓰기, 선택적 중국어 문맥 전각 문장 부호 — 대부분의 받아쓰기 도구가 놓치는 中英混打 차별점입니다. |
| 🌍 **6개 언어 UI** | English, 繁體中文, 简体中文, 日本語, 한국어, Español — 메뉴 막대 항목까지 현지화되어 있으며, OS 로케일을 따르되 수동으로 바꿀 수 있습니다. |
| 🧭 **안내형 권한** | 대화형 온보딩이 시스템 프롬프트를 띄우고, Nyvox를 목록에 추가하며, 알맞은 개인정보 보호 패널로 바로 이동합니다. |

## 아키텍처

```
nyvox/
├── crates/
│   ├── nyvox-core/            # 플랫폼 비의존 코어: audio, VAD, engine trait, insertion, session, settings, post-processing
│   ├── nyvox-engine-openai/   # OpenAI 호환 인식 엔진 (SSE streaming + batch fallback)
│   └── nyvox-platform-macos/  # macOS adapter: CGEvent 삽입, 권한 확인/요청, 클립보드 격리, 마이크
├── src-tauri/                 # Tauri 셸: IPC 명령, capture runtime, HUD 수명 주기, 전역 단축키, 메뉴 막대
├── ui/                        # React 19 프런트엔드: 플로팅 HUD + 사이드바 설정 + 온보딩 마법사 + i18n catalog
└── openspec/                  # spec-driven 단일 진실 공급원: capability 동작 계약과 변경
```

**스택:** Rust 1.85 · Tauri 2 · React 19 · TypeScript · Vite · cpal(음성) · reqwest(HTTP/SSE)

## 시작하기

### 요구 사항

- macOS(Apple Silicon 또는 Intel) + Xcode Command Line Tools
- Rust ≥ 1.85 · Node ≥ 20(24 권장) · pnpm ≥ 10
- **CMake**(빌드 머신에만 필요) — Ogg/Opus 업로드 인코딩에 쓰이는 정적 링크된 libopus를 vendored 빌드합니다. 최종 사용자는 아무것도 설치하지 않으며, 코덱은 앱에 링크됩니다. (`brew install cmake`)

### 설치 및 실행

```bash
pnpm install          # @tauri-apps/cli 및 프런트엔드 의존성 설치 (workspace)
pnpm tauri dev        # Nyvox 실행 (프런트엔드 HMR + Rust 자동 재빌드)
```

### 패키징

```bash
pnpm tauri build      # src-tauri/target/release/bundle/ 에 .app / .dmg 생성
```

### 검증

```bash
cargo test --workspace        # Rust 테스트
cargo clippy --workspace      # lint (warning 없어야 함)
pnpm --dir ui build           # 프런트엔드 타입 검사 + 빌드
openspec validate --strict    # spec 계약 검증
```

## macOS 권한

| 권한 | 용도 | 필요성 |
|------|------|--------|
| **Microphone** | 음성 캡처 | 필수 |
| **Accessibility** | CGEvent로 활성 앱에 텍스트 삽입 | auto-insert에 필수(clipboard-only에는 불필요) |
| **Input Monitoring** | 저수준 단축키(예: 단독 오른쪽 수정자 키 활성화) | 저수준 바인딩에만 필요 |

앱 내 온보딩이 권한 부여를 안내합니다: 버튼이 시스템 프롬프트를 띄우고 **Nyvox를 목록에 자동으로 추가**하므로, 스위치만 켜면 됩니다(최신 macOS에서는 드래그 앤 드롭 불필요).

> **개발 팁:** `tauri dev`는 ad-hoc 서명된 바이너리를 실행하므로 Accessibility 권한이 재빌드할 때마다 초기화됩니다. 가장 쉬운 방법은 **터미널**을 Accessibility에 추가하고 거기서 `pnpm tauri dev`를 실행하는 것입니다(자식 프로세스가 터미널의 안정적인 권한을 상속합니다). Nyvox의 기본 동작은 auto-insert first이며, 클립보드는 명시적인 copy/retry 복구에만 사용됩니다.

## 개인정보 보호

- API 키는 **macOS Keychain**(release) / 로컬 파일(dev)에 저장되며, 일반 설정 파일에 평문으로 기록되지 않습니다.
- 음성은 **당신이 설정한** OpenAI 호환 엔드포인트로 전송되어 인식되며, UI는 항상 새니타이즈된 엔드포인트 호스트를 표시합니다.
- 원본 음성은 기본적으로 **보관되지 않습니다.** 진단에는 원본 음성, API 키, 대상 앱 내용이 전혀 포함되지 않습니다.

## 프로젝트 상태

MVP 핵심 경로(단축키 → 녹음 → 스트리밍 인식 → 커서 위치에 삽입)는 **macOS**를 주요 릴리스 플랫폼으로 삼습니다. Windows는 일부 adapter/runtime 지원을 갖췄지만 아직 호환성 게이트가 필요합니다. **Non-goals(이번 단계):** InputMethodKit, 온디바이스 인식, preview-first 편집, 멀티 세그먼트 삽입.

## Spec-driven 개발

동작의 단일 진실 공급원은 `openspec/`입니다. 모든 capability에는 동작 계약(spec)이 있으며, 모든 변경은 proposal → design → tasks → specs delta 흐름을 따르고 병합 후 `openspec/specs/`에 아카이브됩니다.

## 문서

- [아키텍처](./ARCHITECTURE.md)
- [로드맵](./ROADMAP.md)
- [OpenSpec capability 계약 및 변경](./openspec/)

## 라이선스

[MIT](./Cargo.toml)
