<h1 align="center">Ukishima 浮島</h1>
<p align="center">Windows 11 的浮動工具列：可以取代工作列和開始功能表，把音樂、歌詞、計時器、待辦和行事曆收進中間的一顆膠囊。</p>
<p align="center"><a href="#english">English</a></p>

![桌面底部的浮動工具列，上方開著選歌面板](docs/images/desktop.jpg)

> 早期作品，目前只在一台 Windows 11 電腦上使用過。先用 `ukishima.exe --try` 試，它不會動到原本的工作列。

## 特色

**安全**
- 只能連到[固定的幾個網址](SAFE.md#能連的地方)，其他在連線前就擋下。沒有遙測，更新要你按下按鈕才會下載，而且只收有簽章的檔案。
- 剪貼簿、行事曆和網址用 Windows DPAPI 加密後才存檔。
- 會接管系統按鍵、讀通知或讀剪貼簿的功能，在歡迎畫面列清楚，你按下才會打開。

完整清單和理由在 [SAFE.md](SAFE.md)。

**音樂**
- 選歌面板：點一下就播放你在 YouTube Music 的歌單和個人合輯，不會跳出視窗。按 ■ 停止音樂；YouTube Music 留在背景，讓下一個歌單馬上開始，結束 Ukishima 時才關閉。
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

需要 x64 的 Windows 11。

1. 到 [Releases](https://github.com/LAI-GUAN-TING/ukishima/releases/latest) 下載 `Ukishima.zip`，解壓縮到一個**之後不會搬動**的資料夾。
2. 執行 `start.bat`。程式沒有簽章，Windows 可能會顯示「Windows 已保護您的電腦」；確定檔案是從這裡下載的，再按「其他資訊」→「仍要執行」。
3. 按「一次設定好」就能用。它會：
   - 取代工作列並移到螢幕底部，接管 Win、Alt+Tab、Win+V 和音量鍵
   - 讀取剪貼簿、通知和訊息裡的驗證碼，內容只留在這台電腦
   - 向 lrclib.net 查歌詞
   - 開機時自動啟動

   不想全開就按「我自己選」，這些會維持關閉。兩種都會每天問 GitHub 有沒有新版（可以關掉），也都能隨時在設定裡改。

   最後一頁可以順便加上天氣、Google 日曆和 AI 額度，不需要就按「完成」。
   通知功能需要 Windows 同意；如果沒有出現，到設定 → 通知按「開啟設定」。

### 第一次放歌

1. 用 Edge 打開 [YouTube Music](https://music.youtube.com) 並登入你的 Google 帳號。Ukishima 看不到你的密碼。
2. 建議把它裝成應用程式：Edge 右上角「⋯」→「更多工具」→「應用程式」→「將此網站安裝為應用程式」。這樣音樂和你看的其他影片會分開。
3. 按工具列上的 ♪，選一個歌單。還沒登入的話，面板上方有「登入」按鈕。第一次要等 Edge 開啟，會久一點。

看不到 ♪ 的話，到設定 → 工具列 → 打開「音樂」。歌詞在設定 → 首頁 →「歌詞」開關。

想找別的歌，按選歌面板右下角的放大鏡，會打開 YouTube Music 的視窗；選好歌它就自己收起來。它的圖示預設不放在工具列上，要的話到設定 → 首頁打開。

### 更新

「自動檢查新版本」（設定 → 關於）每天問 GitHub 一次最新的版本號。有新版時膠囊會通知，按「立即更新」就會下載、換上新版並重新啟動；設定和正在跑的計時器會保留。這個開關預設是開的，從舊版升級也會打開一次並告訴你，不想要可以關掉；也可以隨時按「現在檢查」。

只收有這個專案簽章的檔案；新版開不起來會自動換回舊版。做法見 [SAFE.md](SAFE.md#更新怎麼確認是真的)。

1.2 以前的版本要手動更新一次：下載新的 zip，執行 `restore.bat` 關閉，用新檔案覆蓋舊的，再執行 `start.bat`。

### 移除

執行 `uninstall.bat`，它會關閉程式、恢復工作列、取消開機啟動，並問你要不要連設定一起刪。完成後刪掉整個資料夾。裝過 Edge 擴充功能的話，再到 `edge://extensions` 移除。

只想暫時關掉，執行 `restore.bat`。設定存在 `%LOCALAPPDATA%\Ukishima`。

### 遇到問題

設定 → 關於 →「回報問題」會在瀏覽器開啟 [GitHub Issues](https://github.com/LAI-GUAN-TING/ukishima/issues)，中文或英文都可以。

- 工具列不見了：再執行一次 `start.bat`。
- 想馬上回到原本的工作列：執行 `restore.bat`。
- 找不到某個設定：設定左上角可以搜尋。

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

The network is limited to a fixed list of addresses, there is no telemetry, updates are signed and only fetched when you press the button, what is stored about you is encrypted with DPAPI, and everything that takes keys or reads notifications and the clipboard is off until you switch it on. There is a song panel for YouTube Music with a sleep timer, and an optional Edge extension that changes playlists in the window that is already open.

**Install.** Get `Ukishima.zip` from [Releases](https://github.com/LAI-GUAN-TING/ukishima/releases/latest), unpack it into a folder that stays where it is, and run `start.bat`. On the welcome, "Set it all up" replaces the taskbar, takes the Windows key, Alt+Tab, Win+V and the volume keys, reads the clipboard and notifications (they stay on this PC), asks lrclib.net for lyrics, and starts with Windows. With "Let me choose" all of that stays off. Either way it asks GitHub once a day for the newest version number, which can be turned off. The last page offers weather, Google Calendar and AI limits. The file is not signed, so Windows may warn about it.

**Music.** Sign in to [YouTube Music](https://music.youtube.com) in Edge, best installed as an app from the menu of Edge. Then press ♪ on the bar and pick a playlist.

**Update.** Press "Update now" when the pill tells about a new version. "Look for new versions" can be turned off under Settings → About. Only files signed with the key of this project are accepted, and the old version comes back if the new one does not start. From 1.2 or older, do it by hand once: close it with `restore.bat`, put the new files over the old ones and run `start.bat`.

**Problems.** Settings → About → Report a problem opens [GitHub Issues](https://github.com/LAI-GUAN-TING/ukishima/issues).

**Remove.** Run `uninstall.bat`, then delete the folder. `restore.bat` only closes it and gives the taskbar back.

The interface speaks 16 languages. What Ukishima added is in English and Chinese; the other languages show those texts in English.

**Origin and licence.** Licensed under [GPL-3.0](LICENSE). Ukishima is a modified version (since 2026-12-29) of [Smooth](https://github.com/fursonek/smooth) 0.6.0, which the design and most of the code come from. It is not an official version and not affiliated with its author. [SAFE.md](SAFE.md) (in Chinese) lists what was changed.
