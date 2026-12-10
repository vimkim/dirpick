<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="./assets/readme/hero-dark.svg">
    <source media="(prefers-color-scheme: light)" srcset="./assets/readme/hero-light.svg">
    <img src="./assets/readme/hero-light.svg" width="100%" alt="dirpick: 파일과 텍스트를 찾아 소스를 미리 보고 결과를 에디터로 여는 Rust 터미널 도구">
  </picture>
</p>

<p align="center"><a href="./README.md">English</a> · <strong>한국어</strong></p>

Dirpick은 키보드로 다루는 Rust 터미널 파일 탐색 도구입니다. 파일, 디렉터리,
텍스트를 찾고 소스를 구문 색상으로 미리 보여 주고 고른 결과를 에디터로 엽니다.
Linux와 SSH 환경에서 돌아갑니다. 외부 `rg` 명령이나 별도 서비스는 필요 없습니다.

## 동작 방식

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="./assets/readme/how-it-works-dark.svg">
    <source media="(prefers-color-scheme: light)" srcset="./assets/readme/how-it-works-light.svg">
    <img src="./assets/readme/how-it-works-light.svg" width="100%" alt="Dirpick 구조: 터미널 키 입력이 Workbench로 가면 Workbench가 SearchSession에 Command를 보냅니다. SearchSession은 검색 워커와 미리보기 워커에 요청을 보내고 두 워커는 파일 시스템을 읽어 결과를 돌려줍니다. SearchSession은 에디터 열기, 터미널로 OSC 52 복사, Nushell dp 래퍼용 cd JSON 출력도 맡습니다.">
  </picture>
</p>

메인 루프가 터미널에서 키를 읽으면 Workbench가 키마다 `SearchSession` 명령으로
바꿉니다. 세션은 검색 워커와 미리보기 워커에 요청을 보냅니다. 워커는 각자 스레드에서
돌며 가장 최근 요청 하나만 처리합니다. 세션은 이전 검색 세대에서 온 이벤트를 버립니다.

`Enter`를 누르면 터미널을 에디터에 넘깁니다. `Ctrl-Y`는 OSC 52 복사 시퀀스를
터미널에 씁니다. Nushell `dp` 래퍼로 실행했다면 `Ctrl-G`가 stdout에 `cd` 레코드를
찍고 종료합니다. 그러면 래퍼가 셸의 디렉터리를 바꿉니다.

## 빠른 시작

```sh
git clone https://github.com/vimkim/dirpick.git && cd dirpick
cargo install --locked --path .
dirpick
```

Cargo는 `~/.cargo/bin`에 설치하므로 이 디렉터리가 `PATH`에 있어야 합니다. 설치 없이
체크아웃을 바로 써 보려면 `cargo run --locked`를 실행하세요.
[Just](https://github.com/casey/just)를 쓴다면 `just sync`가 `~/.local/bin`에 설치합니다.
`just --choose`로는 프로젝트 작업 전체를 골라 실행할 수 있습니다.

Git 작업 트리 안에서 실행하면 그 Project root를 검색합니다. Git 밖에서는 실행한
디렉터리에서 시작합니다. Git은 선택 사항이며 Project root를 찾을 때만 씁니다.

## 스크린샷

![Files 모드의 Dirpick: src 퍼지 검색어, 경로 필터, 일치하는 Rust 파일 목록, src/main.rs 구문 강조 미리보기.](assets/readme/files.png)

입력하는 대로 검색하고 결과를 오가며 옆에서 소스를 읽습니다. 검색어, 경로 필터,
검색 범위는 작업 내내 화면에 남아 있습니다. 스크린샷은 모두 PTY에서 실제 앱을
띄워 찍었습니다. 다시 찍는 방법은 [개발과 라이선스](#개발과-라이선스)에
있습니다.

## 파일, 디렉터리, 내용 검색

Dirpick은 **Navigate (`NAV`)** 모드로 열리므로 방향키나 `hjkl`로 바로 결과를 훑을 수
있습니다. `f`(Files)나 `c`(Contents)를 누르면 모드를 바꾸고 바로 입력할 수 있습니다.
`d`는 yazi 방식의 Directories 탐색, `/`는 현재 검색어 편집입니다. `Esc`를 누르면
`NAV`로 돌아갑니다. `↓`, `↑`로 입력 칸 사이를 오가고 결과 목록으로 내려갑니다.
`Tab`이나 `F1`–`F3`는 어디서든 검색 모드를 바꿉니다. 검색어, 필터, 포커스는 그대로
둡니다.

| 모드 | 찾는 대상 | 결과에서 할 일 |
| --- | --- | --- |
| Files | `src main`처럼 경로 조각을 퍼지 검색 | `Enter`로 파일을 에디터에서 엶 |
| Directories | 검색어가 비면 바로 아래 하위 디렉터리, 입력하면 퍼지 경로 | `→`/`l`이나 `Enter`로 들어가고 `←`/`h`로 올라가며 다시 선택 |
| Contents | 리터럴 텍스트, `Ctrl-R`(`Space r`)로 정규식 | `Enter`로 일치한 줄을 Vim이나 Neovim에서 엶 |

`Path +`(Include)와 `Path -`(Exclude)는 모든 모드에서 상대 경로를 정규식으로
거릅니다. 빈 칸에는 예시 힌트가 보입니다. 검색어 라벨은 모드에 따라 `File`, `Dir`,
`Text`로 바뀝니다. 검색어나 필터에 대문자가 있으면 대소문자를 구분합니다.
`Space h`는 숨김 항목을 보여 주고 `Space i`는 무시된 경로까지 포함합니다. 두 단축키
모두 `NAV` 모드에서 동작합니다.

### 결과를 문맥과 함께 읽기

Contents 모드는 일치한 줄을 파일별로 묶어 보여 줍니다. 결과를 고르면 주변 소스가
구문 색상과 함께 나오고 일치한 부분이 강조됩니다.

![src에서 cancelled를 찾는 Contents 모드: 왼쪽은 파일별로 묶인 일치 줄, 오른쪽은 선택한 줄이 강조된 Rust 소스 미리보기.](assets/readme/contents.png)

`PageUp`, `PageDown`은 결과 목록은 그대로 두고 미리보기만 스크롤합니다. 에디터는
`VISUAL`, `EDITOR`, `nvim` 순서로 고릅니다. 내용 검색 결과를 정확한 줄에서 열려면
Vim이나 Neovim이 있어야 합니다.

### 검색을 유지한 채 탐색하기

Directories 모드는 검색어가 비어 있으면 바로 아래 하위 디렉터리를 나열합니다.
검색어나 `Path +` 필터를 입력하면 재귀 검색으로 바뀌고 선택한 디렉터리의 바로 아래
항목을 미리 보여 줍니다. `→`, `l`, `Enter`로 안에 들어갑니다. `NAV`에서 `←`나 `h`를
누르면 부모로 올라가며 방금 나온 디렉터리를 다시 선택합니다. `Backspace`, `u`, `[`는
범위 기록에서 뒤로, `]`는 앞으로 이동합니다.

![src를 선택한 Directories 모드: 왼쪽은 디렉터리 결과, 오른쪽은 src 안의 Rust 파일과 terminal 하위 디렉터리.](assets/readme/directories.png)

`Ctrl-Y`(`NAV`에서는 `Space y`)는 Copy 메뉴를 엽니다. 선택한 절대 경로(`p`,
`Enter`, `Ctrl-Y`), Contents 모드의 `path:line`(`l`), 디렉터리 경로(`d`)를 OSC 52로
보내고 검색 화면은 그대로 둡니다. 클립보드가 실제로 받는지는 터미널과 SSH 클라이언트에
달려 있습니다.

## 키보드만으로 다루기

Dirpick은 Results에 포커스를 둔 **Navigate (`NAV`)** 모드로 시작합니다. `NAV`에서
`Space`를 누르면 단축키 전체가 나옵니다.

| 키 | 동작 |
| --- | --- |
| `NAV`에서 `f` / `c` | Files / Contents로 바꾸고 Query 편집 시작 |
| `NAV`에서 `d` | yazi 방식 Directories 탐색으로 전환 |
| `Tab` / `Shift-Tab` 또는 `F1`–`F3` | 어디서든 Files / Directories / Contents 전환 |
| `EDIT`에서 `↓` / `↑` | Query, `Path +`, `Path -`, Results 사이 이동 |
| `Esc` | `NAV`로 돌아가거나 도움말 / 팝업 닫기 |
| `NAV`에서 `←` / `→` 또는 `h` / `l` | 부모 디렉터리(나온 디렉터리 다시 선택) / 디렉터리 안으로 |
| `NAV`에서 `Backspace` / `u` / `[`, `]` | 범위 기록 Back / Forward |
| `Ctrl-P` / `Ctrl-N` | `EDIT`를 벗어나지 않고 결과 선택 |
| `Enter` | 파일 열기, 디렉터리 탐색, `Scope` 적용 |
| `NAV`에서 `Space s` | Project root와 실행 CWD 사이 전환 |
| `NAV`에서 `Space ?` 또는 `?` | 키 도움말과 전체 상태 표시 |
| 어디서든 `Ctrl-C`, `NAV`에서 `q` | 종료 |

터미널은 최소 **70열 × 18행**이어야 합니다. 100열 이상이면 Results와 Preview가
나란히 놓입니다. 더 좁은 터미널에서는 `NAV`에서 `Space p`로 창을 바꿉니다.
`NO_COLOR`를 설정하면 터미널 기본 색을 씁니다.

입력 칸 편집, 범위 기록, 필터, 터미널 동작은 [키와 검색 레퍼런스](docs/usage.md)에
정리돼 있습니다.

## Nushell에서 디렉터리 이동

번들된 래퍼를 만들고 `dp` 명령을 불러옵니다.

```nu
dirpick --print-nu-wrapper | save -f ~/.config/nushell/dirpick.nu
use ~/.config/nushell/dirpick.nu dp
dp
```

디렉터리를 고르고 `Ctrl-G`를 누르면 셸의 디렉터리를 바꾸고 종료합니다. `Enter`는
Dirpick 안에서 계속 탐색합니다. 새 셸에서도 `dp`를 쓰려면 `use` 줄을 Nu 설정에
넣으세요.

Dirpick은 셸 설정 파일을 건드리지 않습니다. JSON 연동 규약은
[Nushell 레퍼런스](docs/usage.md#nushell-setup)에 있습니다.

## 개발과 라이선스

검색은 심볼릭 링크로 연결된 파일과 디렉터리를 따라가되 순환 링크와 끊긴 링크는
건너뜁니다. 기본으로 ignore 파일을 따르며 한도에 닿으면 부분 결과라고 알려 줍니다.
내용 검색과 미리보기는 2 MiB 이하의 UTF-8 텍스트 파일을 읽습니다.

모든 작업은 `just`로 돌립니다. `just --choose`를 실행하면 목록에서 골라 실행할 수
있습니다.

```sh
just check               # cargo fmt --check, clippy -D warnings, tests, notice check
just install-check       # install into a temporary root and test that binary
just readme-screenshots  # recapture assets/readme/*.png from the real app in a PTY
just readme-diagrams     # rebuild the How it works SVGs (needs the archify skill)
```

PTY 테스트에는 Python 3가, Nu 연동 테스트에는 Nushell이 필요합니다.

- [빌드, 테스트, 설치 점검](docs/development.md)
- [검색 동작, 한도, 터미널 세부 사항](docs/usage.md)
- [릴리스 인수 기록](docs/reviews/first-release-acceptance.md)
- [서드파티 고지](THIRD_PARTY_NOTICES.txt)와 [의존성 목록](docs/dependency-notices.json)

Dirpick 자체 코드의 라이선스는 아직 정하지 않았습니다. 의존성 고지는 서드파티
라이선스만 다룹니다.
