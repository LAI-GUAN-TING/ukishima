<h1 align="center">Ukishima 浮島</h1>
<p align="center">Windows 11 的浮動工具列：可以取代工作列和開始功能表，把音樂、歌詞、計時器、待辦和行事曆收進中間的一顆膠囊。</p>
<p align="center"><a href="#english">English</a></p>

![桌面底部的浮動工具列，上方開著選歌面板](docs/images/desktop.jpg)

> 早期作品，目前只在一台 Windows 11 電腦上使用過。先用 `ukishima.exe --try` 試，它不會動到原本的工作列。

## 特色

**安全**
- 只能連到[固定的幾個網址](SAFE.md#能連的地方設定了才會連)，其他在連線前就擋下。沒有遙測，沒有自動更新。
- 剪貼簿、行事曆和網址用 Windows DPAPI 加密後才存檔。
- 會接管系統按鍵、讀通知或讀剪貼簿的功能，預設都是關的。

完整清單和理由在 [SAFE.md](SAFE.md)。

**音樂**
- 選歌面板：點一下就播放你在 YouTube Music 的歌單和個人合輯，不會跳出視窗。
- 工具列和面板顯示同步歌詞（[lrclib.net](https://lrclib.net)，預設關）。
- 只認音樂：Netflix 和一般 YouTube 影片不會跑進來。
- 睡眠定時，最後一分鐘漸漸小聲。
- 可選的 [Edge 擴充功能](#edge-擴充功能)，在同一個視窗裡換歌單。

**其他**
- 專注時間統計、充電和藍牙裝置提示、用 [LocalSend](https://localsend.org) 傳檔案到手機、整窗預覽。

**中間的膠囊**平常顯示正在播放的歌和歌詞，有事時換成計時、充電、耳機、行程或通知。

![膠囊的幾種樣子：歌曲、專注計時、充電、耳機、行程、通知](docs/images/pill.jpg)

點開是首頁：計時與專注統計、剪貼簿、待辦、通知和行事曆。

![首頁的計時器、剪貼簿和待辦事項](docs/images/home.jpg)

也有淺色主題。

![淺色主題的天氣、快速設定和開始功能表](docs/images/light.jpg)

![設定頁](docs/images/settings.jpg)

圖片用示範資料繪製。

## 安裝

1. 到 [Releases](https://github.com/LAI-GUAN-TING/ukishima/releases) 下載 `Ukishima.zip`，解壓縮到一個固定的資料夾。
2. 執行 `start.bat`。程式沒有簽章，Windows 第一次可能會警告。
3. 剛裝好時它浮在螢幕頂端，原本的工作列不變。要放到底部、取代工作列或接管 Win 鍵，到設定裡打開。
4. 要關閉並恢復原本的工作列，執行 `restore.bat`。

需要 x64 的 Windows 11。設定存在 `%LOCALAPPDATA%\Ukishima`。

### 自己編譯

```
cargo build --release -p smooth-shell      產生 target\release\ukishima.exe
```

需要 [Rust](https://rustup.rs) 和 Visual Studio 的 C++ 工具。

## Edge 擴充功能

沒有它也能用，只是每次換歌單都要開一個新視窗再藏起來。裝了之後，會在現有的 YouTube Music 視窗裡直接換。

1. 在 Ukishima 的設定 → 首頁，按「Edge 擴充功能」旁的「開啟資料夾」。
2. 在 Edge 開啟的 `edge://extensions` 頁面打開「開發人員模式」，按「載入解壓縮」，選 `ukishima-edge` 資料夾。

它只能存取 `music.youtube.com`，不蒐集任何資料，見[隱私權說明](docs/EXTENSION-PRIVACY.md)。

## 來源與授權

以 [GPL-3.0](LICENSE) 授權。Ukishima 是 [Smooth](https://github.com/fursonek/smooth) 0.6.0 的修改版（2026-12-29 起），介面設計和大部分程式碼來自原作；不是官方版本，與原作者無關。改了什麼見 [SAFE.md](SAFE.md)。

`motion`、`shapes`、`compose` 三個 crate 依原作另以 MIT 或 Apache 2.0 授權。天氣資料來自 [Open-Meteo](https://open-meteo.com)（CC BY 4.0）。

與 Microsoft、Google、YouTube 無關。Windows 是 Microsoft 的商標，YouTube Music 是 Google 的商標。

---

## English

Ukishima ("floating island") is a floating bar for Windows 11, written in Rust. It can take the place of the taskbar and the Start menu, and one pill in the middle holds music, synced lyrics, a timer, to-dos and the calendar.

The network is limited to a fixed list of addresses, there is no telemetry and no updater, what is stored about you is encrypted with DPAPI, and everything that takes keys or reads notifications and the clipboard is off until you switch it on. There is a song panel for YouTube Music with a sleep timer, and an optional Edge extension that changes playlists in the window that is already open.

Many of the added texts are only in Traditional Chinese for now. Try it with `ukishima.exe --try`, which leaves your taskbar alone.

**Origin and licence.** Licensed under [GPL-3.0](LICENSE). Ukishima is a modified version (since 2026-12-29) of [Smooth](https://github.com/fursonek/smooth) 0.6.0, which the design and most of the code come from. It is not an official version and not affiliated with its author. [SAFE.md](SAFE.md) (in Chinese) lists what was changed.
