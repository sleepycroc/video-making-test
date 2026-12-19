# motogp-onboard

MotoGP 무젤로(Autodromo Internazionale del Mugello) 한 바퀴를 라이더 1인칭 온보드 시점으로 렌더링하는 Rust 프로젝트. 영상과 사운드를 전부 코드로 생성한다.

## 버전

| 디렉터리 | 내용 | 결과물 |
|---|---|---|
| `v1-pseudo3d/` | 외부 크레이트 없는 CPU 의사 3D(스캔라인) 렌더러. 근사 트랙 레이아웃, 속도/린 물리, 콕핏·대시·HUD, 라이벌 3대, 합성 엔진음. | `v1-pseudo3d/output/mugello_onboard_v1.mp4` (1280x720, 30fps, 1:51) |
| `v2-photoreal/` | 실제 지형·트랙 데이터 기반 GPU(wgpu/Metal) PBR 렌더러, 랩 시뮬레이션, V4 엔진음 합성 [Release motogp-onboard-v2.0.0 `mugello_onboard_v2.mp4`](https://github.com/sleepycroc/video-making-test/releases/tag/motogp-onboard-v2.0.0) (1920x1080, 60fps, 1:50, 랩 1:46.820, 122 MB라 릴리스 에셋) |

## v2 구조

```
geodata  실제 데이터 -> assets/   OSM 트랙 중심선·건물·배리어, DEM 지형(EU-DEM 교차검증), ESRI 정사영상, 연석·그래블·나무 검출, 레이스 당일 태양 위치
sim      assets/track.json -> assets/telemetry.json   레이싱 라인, 속도 프로파일, 린/피치(다이브·윌리), 기어/rpm, 라이벌 4명과 추월
audio    telemetry -> out/audio.wav   두카티 트윈펄스 V4 점화, 배기 공명, 퀵시프터, 블립, 바람, 라이벌 도플러
models   절차적 메시·텍스처: 콕핏(윈드스크린·TFT·트리플클램프), 바이크, 라이더(행오프/턱), 나무, PBR 텍스처
render   wgpu PBR: 물리 기반 대기 산란 하늘, 캐스케이드 그림자, 정사영상+디테일 지형, 서브프레임 모션블러,
         렌즈 왜곡/색수차/블룸/ACES, 방송 그래픽(타이밍 타워·랩타임·온보드 박스) -> ffmpeg
```

크레이트 간 계약(좌표계·단위·파일 포맷)은 `v2-photoreal/crates/common/src/lib.rs`에 있다.

## 실행

요구사항: Rust(cargo), `ffmpeg`(libx264, aac), macOS(Metal; 다른 플랫폼은 `gpu.rs`의 백엔드 변경 필요), 네트워크(첫 geodata 실행 시 타일 다운로드, 이후 `cache/` 재사용).

```sh
cd v2-photoreal
cargo run --release -p geodata   # 실제 데이터 -> assets/
cargo run --release -p sim       # 랩 텔레메트리
cargo run --release -p audio     # 엔진/바람 사운드 -> out/audio.wav
cargo run --release -p render    # 전체 랩 -> out/mugello_onboard_v2.mp4
cargo run --release -p render -- --still 3,25,70   # 특정 시각 스틸 -> out/stills/
```

데이터 출처: OpenStreetMap(ODbL), Mapzen Terrarium/EU-DEM 고도, Esri World Imagery 정사영상(개인 비상업 용도).

![v2 contact sheet](v2-photoreal/output/contact_sheet_v2.jpg)

### v1 실행

```sh
cd v1-pseudo3d
cargo run --release -- mugello_onboard.mp4
```

![v1 contact sheet](v1-pseudo3d/output/frames/contact_sheet.jpg)
