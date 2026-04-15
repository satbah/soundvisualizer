# soundvisualizer

Rust で作るデスクトップ音響ビジュアライザです。システムが再生している音を取得して FFT 解析し、その結果を複数の抽象ビジュアルへ反映します。描画と解析は共通化し、システム音声キャプチャだけを OS 別バックエンドとして切り分けています。

## 現在の仕様

- デフォルトは windowed 起動。`F11` で fullscreen を切り替え
- Windows では WASAPI loopback によるシステム音声キャプチャ
- 非 Windows 環境、または音声 backend 初期化失敗時は合成オーディオ信号へ自動フォールバック
- ステレオ保持のまま FFT を行い、mono / left / right の各 spectrum と派生特徴量を生成
- 利用中に visualizer を切り替え可能
- in-app の簡易設定パネルに加えて、localhost のブラウザ UI から設定とデバッグ情報を操作可能

## 実装済み機能

- 4 種類の visualizer
	- `Halo Bloom`
	- `Stereo Needles`
	- `Impact Monolith`
	- `Gravity Chamber`
- 音声特徴量
	- `bass`, `mid`, `treble`
	- `energy`, `centroid`
	- `left_energy`, `right_energy`, `stereo_balance`
	- `transient`, `impact`
- visualizer auto rotation
- `Gravity Chamber` 用の live 設定
	- ball count
	- bar impulse
- ブラウザ UI による live 操作
	- active visualizer
	- auto rotate
	- rotate interval
	- low/high band direction
	- debug overlay on/off
	- fullscreen on/off

## 未実装

- macOS: ScreenCaptureKit system audio capture
- Linux: PipeWire monitor capture
- 永続設定保存
- スクリーンセーバーとしての OS 統合

## 起動

Rust toolchain を入れた上で以下を実行します。

```powershell
cargo run
```

アプリ起動後は `S` でブラウザ設定 UI を開きます。ポートは `127.0.0.1:38471..38490` の範囲から自動選択します。

## 操作

- `Esc`: 終了。in-app 設定パネルが開いている場合は先にパネルを閉じる
- `F1`: デバッグ overlay の表示切り替え
- `F2`: in-app 設定パネルの表示切り替え
- `S`: ブラウザ設定 UI を開く
- `Tab` / `Right`: 次の visualizer へ切り替え
- `Left`: 前の visualizer へ切り替え
- `F11`: fullscreen 切り替え

## ブラウザ UI

ブラウザ UI は `src/web_ui.rs` の組み込み HTTP サーバーで提供します。アプリ本体と同じプロセス内で動き、現在の debug 情報と visualizer 設定を共有します。

- ページ: `/settings`
- 状態取得 API: `/api/state`
- 設定反映 API: `/api/settings`

表示される主な debug 情報:

- audio backend 名
- 使用デバイス名
- 現在の visualizer 名
- windowed / fullscreen 状態
- sample rate
- fps
- energy / impact / transient
- 左右チャンネル energy
- bass / mid / treble / stereo balance

## プラグイン仕様

visualizer プラグイン ABI の仕様は [spec_plugins.md](c:/Users/satba/Work/soundvisualizer/spec_plugins.md) にまとめています。

この仕様では、ホスト側が音声サンプリング、FFT 解析、ウィンドウ制御、フレーム提示を担当し、プラグイン側は C ABI 経由で visualizer の更新と描画だけを行います。これにより、プラグインは原則として OS 固有の音声 API やウィンドウ管理から切り離されます。

現在の実装では、プラグインのソースと実行時バイナリを分離しています。

- プラグインのソース: `examples/plugins`
- 実行時にホストが探索するプラグインバイナリ: OS 標準ユーザーデータ配下の `soundvisualizer/plugins`

実行時ディレクトリは `directories::ProjectDirs::data_local_dir().join("plugins")` で解決します。

サンプルプラグイン:

- [examples/plugins/basic_wave_plugin](c:/Users/satba/Work/soundvisualizer/examples/plugins/basic_wave_plugin)
- [examples/plugins/impact_monolith_plugin](c:/Users/satba/Work/soundvisualizer/examples/plugins/impact_monolith_plugin)
- [examples/plugins/stereo_needles_plugin](c:/Users/satba/Work/soundvisualizer/examples/plugins/stereo_needles_plugin)

サンプルプラグインをビルドするには:

```powershell
cargo build -p basic_wave_plugin
```

ビルドした `.dll` / `.so` / `.dylib` を実行時プラグインディレクトリへ配置すると、ブラウザ UI の visualizer 一覧に表示されます。

ブラウザ UI には `Reload Plugins` ボタンがあり、ホスト再起動なしでプラグインディレクトリを再走査できます。

## Visualizer の仕様

`src/visuals.rs` では `VisualizerScene` が全 visualizer の進行管理を担当します。主な関数の役割は次のとおりです。

### `VisualizerScene`

- `active_name()`
	- 現在アクティブな visualizer 名を返す
- `settings_open()`
	- in-app 設定パネルの表示状態を返す
- `close_settings()`
	- in-app 設定パネルを閉じる
- `export_settings()`
	- 現在の visualizer 設定を `VisualizerSceneSettings` として取り出す
	- ブラウザ UI へ渡す設定スナップショットの生成に使う
- `apply_settings(settings)`
	- `VisualizerSceneSettings` を受け取り、active mode・rotation・Gravity Chamber 設定を反映する
	- 値域外の値は内部で clamp する
- `update(delta_seconds, frame)`
	- 時間経過、色相シフト、impact フラッシュ、キーボード操作、mode 切り替え、auto rotate を更新する
	- `Gravity Chamber` が active のときは内部物理も更新する
- `draw(frame)`
	- 背景、現在の visualizer、本体 vignette、必要なら in-app 設定パネルを描画する

### 各 visualizer 描画関数

- `draw_halo_bloom(frame)`
	- 中央の光球レイヤ、リング、軌道粒子を描く
	- 左右スペクトラムは上部の stereo crown に展開する
- `draw_stereo_needles(frame)`
	- 左チャンネルを上向き、右チャンネルを下向きの針群として描く
	- stereo balance は中央リッジの傾きに反映する
- `draw_impact_monolith(frame)`
	- 中央の左右二分割モノリスとパルス状リング、下部スペクトラム柱を描く
	- impact / transient を強めに反映する
- `draw_gravity_chamber(frame)`
	- stereo spectrum 由来の床バーと、重力・衝突・打ち上げを持つ球群を描く
	- low frequency は中央寄り、高 frequency は外側寄りへ割り当てる

### 補助描画関数

- `draw_settings_window()`
	- macroquad の in-app 設定 UI を描画する
- `draw_vignette(width, height, energy)`
	- 周辺減光を重ねて画面全体の輪郭を締める
- `draw_stereo_crown(frame, center, radius)`
	- `Halo Bloom` 用の左右 crown を描く
- `draw_channel_arc(frame, center, radius, left_side)`
	- 片側チャンネルの spectrum を対数周波数マッピングで弧状バーへ変換する

### mode 制御関数

- `set_mode(mode)`
	- visualizer を切り替え、mode 経過時間をリセットする
- `next_mode()`
	- 次の visualizer へ循環切り替えする
- `previous_mode()`
	- 前の visualizer へ循環切り替えする

### `GravityChamberState`

`Gravity Chamber` は専用状態を持ち、描画と簡易物理を分離しています。

- `update(delta_seconds, frame)`
	- バー更新、積分ステップ分割、球同士の衝突解決を行う
- `refresh_bars(frame)`
	- 左右スペクトラムから床バー高さを再構築する
- `integrate(dt, frame)`
	- 重力、横風、壁反射、床との衝突、床からの打ち上げを処理する
- `resolve_ball_collisions(impact)`
	- 球同士の重なり解消と反発を処理する
- `draw(width, height, master_hue, frame)`
	- 床バー、平均床ライン、球本体、影、グローを描画する

## FFT と周波数マッピング

- FFT サイズは `1024`
- 描画に使う上限周波数は `10 kHz`
- `Halo Bloom` の crown と `Gravity Chamber` の床バーは、低域の見分けを強めるため線形ではなく対数寄りの bin マッピングを使う
- `low_band_on_top` を切り替えると、crown の上端側に低域を置くか高域を置くかを反転できる

## 構成

- `src/main.rs`: macroquad エントリポイント
- `src/app.rs`: アプリ本体、入力処理、overlay、Web UI との同期
- `src/plugins.rs`: プラグイン探索、ロード、ABI 呼び出し
- `src/visuals.rs`: visualizer 本体と `Gravity Chamber` の状態更新
- `src/web_ui.rs`: localhost HTTP サーバーとブラウザ設定 UI
- `src/audio/mod.rs`: audio engine と frame 生成
- `src/audio/analyzer.rs`: FFT と特徴量抽出
- `src/audio/system.rs`: OS 別システム音声キャプチャの入口
- `src/audio/synthetic.rs`: 合成入力 backend
- `crates/svz_plugin_api`: ホストと Rust 製プラグインで共有する ABI 定義
- `examples/plugins`: サンプルプラグインのソース置き場

## 実装方針

クロスプラットフォームで共通化しにくいのは「システムが再生している音の取得」です。この部分だけを OS ネイティブ API ごとに分け、解析と描画は完全共通化する方針にしています。

Windows では `cpal` の WASAPI backend を使い、既定の出力デバイスを input stream として開くことで loopback capture を有効にしています。

## HDR / 輝度に関する注意

Windows で HDR やローカルディミングが有効なモニタでは、全画面の平均輝度変動に反応して見え方が変わることがあります。HDR を使っている場合は、まず windowed のまま挙動を比較し、必要なら `設定 > システム > ディスプレイ > HDR > SDR コンテンツの明るさ` を調整してください。外部モニタではモニタ側の dynamic contrast / local dimming も影響します。

