# ovl

Win+G로 여는 단일 게임 오버레이. Game Bar를 대체한다.

## 기능

- Win+G 토글: HUD(34px) ↔ 카드(436px), 클릭통과 기본
- 기본 재생/녹음 장치 전환, 볼륨·음소거
- CPU/GPU 점유율, RTSS 공유 메모리 기반 FPS
- 사용자 커스텀 런처 위젯 (URI/exe, 아이콘, 관리자 실행)
- 테두리 없는 전체화면 게임에서만 HUD 표시
- 관리자 권한 게임 대응 (수동 승급)

## 요구사항

- Windows 11 (x64)
- 선택: RTSS (FPS 표시용)

## 빌드

로컬에 MSVC 링커가 없으므로 빌드는 GitHub Actions에서 수행한다.

```
gh workflow run build.yml
gh run watch
gh run download -n ovl-x64 -D dist
```

## 설정

`%APPDATA%\ovl\config.json` — 런처 항목, 표시 정책, 승급 여부.

## 라이선스

- 코드: MIT
- Pretendard: SIL Open Font License 1.1
- Fluent UI System Icons: MIT (Microsoft)
