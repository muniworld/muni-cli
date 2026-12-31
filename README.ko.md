<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/logo-dark.svg">
  <img src="assets/logo.svg" alt="Muni" width="240">
</picture>

### `muni` 명령: 프로그램을 검사하고, 실행하고, 고칩니다

[![CI](https://github.com/muniworld/muni-cli/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/muniworld/muni-cli/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-2b2a63)](LICENSE)
[![Contributions welcome](https://img.shields.io/badge/contributions-welcome-00794a)](CONTRIBUTING.md)

[English](README.md) · **한국어**

</div>

`muni` 명령은 [Muni](https://github.com/muniworld/muni) 프로그램을 검사하고, 실행하고, 편집을 돕습니다. Muni는 직관이 제안하고 증명이 결정하는 에이전트용 언어입니다. 소개는 [muniworld.org](https://muniworld.org/ko/)에 있습니다.

## 설치

Linux와 macOS에서는 다음 명령이 `muni`를 `~/.local/bin`에 넣습니다.

```bash
curl -fsSL https://raw.githubusercontent.com/muniworld/muni-cli/main/install.sh | sh
```

Windows에서는 [최신 릴리스](https://github.com/muniworld/muni-cli/releases/latest)에서 `muni-x86_64-pc-windows-msvc.zip`을 받아, `muni.exe`를 `PATH`에 있는 폴더에 넣으세요.

[Rust](https://rustup.rs) 1.82 이상으로 직접 빌드할 수도 있습니다.

```bash
cargo install --git https://github.com/muniworld/muni-cli
```

## 첫걸음

작은 프로그램을 만들고, 증명하고, 사람이 언제나 가장 곤란한 쪽으로 움직이는 가상 세계에서 실행해 봅니다.

```bash
muni new greeter.muni
```

```bash
muni check greeter.muni --proofs
```

```bash
muni run greeter.muni --world worst --set "distance(self, human)=4m"
```

파일에서 `1.3m`를 `1.2m`로 바꾸고 다시 검사해 보세요. 프로그램이 스스로 정한 규칙을 어기게 되는 상황을 보여 줍니다.

## 명령

| 명령 | 하는 일 |
| :--- | :--- |
| `muni check <파일>...` | 실수를 찾고 불변식을 증명합니다. `--proofs`는 증명한 항목을 모두 보여 줍니다 |
| `muni run <파일>` | 증명된 프로그램을 가상 세계에서 실행합니다 |
| `muni new <파일>` | 시작용 프로그램을 만듭니다 |
| `muni intents` | 모든 의도 상태와 뜻을 보여 줍니다 |
| `muni parts [이름]` | [표준 라이브러리](https://github.com/muniworld/muni/blob/main/spec/standard-library.md)(영어)를 나열하거나, 한 부품의 코드를 보여 줍니다 |
| `muni lsp` | 편집기용 언어 서버입니다. 입력하는 동안 오류와 실패한 증명을 알려 줍니다 |

`muni run`의 옵션은 `muni help`에서 볼 수 있습니다.

## 나만의 직관 엔진 연결하기

[엔진 규약](https://github.com/muniworld/muni/blob/main/spec/engine-protocol.md)을 따르는 프로그램이면 무엇이든 연결할 수 있습니다.

```bash
muni run greeter.muni --engine "python3 my_engine.py"
```

엔진은 제안만 합니다. 틀리거나 느리거나 멈춰도 불변식은 지켜집니다.

## 나만의 시뮬레이터 연결하기

기본 가상 세계는 프로그램이 선언한 그대로 움직입니다. 현실도 그런지 알아보려면 시뮬레이터를 연결하세요. [세계 규약](https://github.com/muniworld/muni/blob/main/spec/world-protocol.md)(영어)을 따르면 어떤 언어로 만들어도 됩니다.

```bash
muni run room.muni --simulator "python3 room.py"
```

실제 물리가 선언과 다르면, 어떤 가정이 깨졌는지 알려 줍니다. 본 저장소의 [bridges](https://github.com/muniworld/muni/tree/main/bridges)에 파이썬 도우미, 가상의 방, MuJoCo 물리 엔진의 수레가 있습니다.

## 팀

파일에 [팀](https://github.com/muniworld/muni/blob/main/spec/language.md#teams)(영어)이 있으면 `muni run`은 구성원을 모두 함께 실행합니다. `--agent <이름>`으로 다른 팀이나 에이전트 하나만 고를 수 있습니다. `--set`에는 구성원 이름을 앞에 붙입니다. 예: `--set left.gap=3m`

## 함께해 주세요

더 친절한 메시지, 있었으면 하는 옵션, 쓰시는 편집기 지원이 첫 기여로 좋습니다. 시작하는 방법은 [CONTRIBUTING](CONTRIBUTING.md)(영어)에 있고, 이슈는 한국어로 쓰셔도 됩니다. 언어 자체에 대한 생각은 [본 저장소](https://github.com/muniworld/muni)에 남겨 주세요.

## 라이선스

[MIT](LICENSE)
