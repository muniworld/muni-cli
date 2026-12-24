# muni-cli

`muni` 명령은 [Muni](https://github.com/softkid/muni) 프로그램을 검사하고, 실행하고, 편집을 돕습니다. Muni는 직관이 제안하고 증명이 결정하는 에이전트용 언어입니다.

[English](README.md)

## 설치

[Rust](https://rustup.rs) 1.82 이상이 필요합니다.

```bash
cargo install --git https://github.com/softkid/muni-cli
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
| `muni parts [이름]` | [표준 라이브러리](https://github.com/softkid/muni/blob/main/spec/standard-library.md)(영어)를 나열하거나, 한 부품의 코드를 보여 줍니다 |
| `muni lsp` | 편집기용 언어 서버입니다. 입력하는 동안 오류와 실패한 증명을 알려 줍니다 |

`muni run`의 옵션은 `muni help`에서 볼 수 있습니다.

## 나만의 직관 엔진 연결하기

[엔진 규약](https://github.com/softkid/muni/blob/main/spec/engine-protocol.md)을 따르는 프로그램이면 무엇이든 연결할 수 있습니다.

```bash
muni run greeter.muni --engine "python3 my_engine.py"
```

엔진은 제안만 합니다. 틀리거나 느리거나 멈춰도 불변식은 지켜집니다.

## 라이선스

[MIT](LICENSE)
