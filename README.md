# motogp-onboard

MotoGP 무젤로(Autodromo Internazionale del Mugello) 한 바퀴를 라이더 1인칭 온보드 시점으로 렌더링하는 Rust 프로젝트. 영상과 사운드를 전부 코드로 생성한다.

## 버전

| 디렉터리 | 내용 | 결과물 |
|---|---|---|
| `v1-pseudo3d/` | 외부 크레이트 없는 CPU 의사 3D(스캔라인) 렌더러. 근사 트랙 레이아웃, 속도/린 물리, 콕핏·대시·HUD, 라이벌 3대, 합성 엔진음. | `v1-pseudo3d/output/mugello_onboard_v1.mp4` (1280x720, 30fps, 1:51) |
| `v2-photoreal/` | 실제 지형·트랙 데이터 기반 GPU PBR 렌더러 (진행 중) | - |

## v1 실행

요구사항: Rust(cargo), `ffmpeg`(libx264, aac)가 PATH에 있어야 한다.

```sh
cd v1-pseudo3d
cargo run --release -- mugello_onboard.mp4
```

M3 Max 기준 약 1분 만에 3,343프레임을 렌더링하고 인코딩한다.

![v1 contact sheet](v1-pseudo3d/output/frames/contact_sheet.jpg)
