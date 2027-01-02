<h1 align="center">Ukishima 浮島</h1>
<p align="center"><b>Windows 11 的浮動工具列。</b><br>音樂、歌詞、計時器、待辦和行事曆，都收在中間的一顆膠囊裡。</p>
<p align="center">
  <a href="https://github.com/LAI-GUAN-TING/ukishima/releases/latest"><b>下載</b></a> ·
  <a href="#安裝">安裝</a> ·
  <a href="SAFE.md">安全說明</a> ·
  <a href="#english">English</a>
</p>

![桌面底部的浮動工具列，上方開著歌詞和選歌面板](docs/images/desktop.jpg)

## 音樂直接在背景播

點一下就播你在 YouTube Music 的歌單和合輯，**不會跳出視窗**。歌詞跟著走，點哪一句就跳到哪一句。睡前可以定時，最後一分鐘漸漸小聲。

![膠囊的幾種樣子：歌曲、專注計時、充電、耳機、行程、通知](docs/images/pill.jpg)

膠囊平常顯示正在播的歌，有事時換成計時、充電、耳機電量、行程或通知。

## 專心的時候

![首頁的計時器與專注聲音、待辦事項、行事曆](docs/images/focus.jpg)

| | |
|---|---|
| **專注計時** | 記錄每天專注多久，可以配 Lo-fi、漂流、雨聲、海浪、爐火或蟲鳴 |
| **待辦** | 再長也會完整顯示 |
| **行事曆** | 接 Google 日曆或 iCloud 的公開行事曆，行程開始前提醒你 |

## 順手的小工具

![顯示卡用量、虛擬桌面選單、可以複製文字的截圖](docs/images/tools.jpg)

| | |
|---|---|
| **複製圖片裡的文字** | 截圖後按一下，在這台電腦上辨識 |
| **剪貼簿紀錄** | 文字、圖片、檔案都留著，加密存檔 |
| **用量、虛擬桌面** | 在工具列上切換桌面；CPU、記憶體和顯示卡用量可以到設定 → 工具列打開 |
| **傳到手機** | 用 [LocalSend](https://localsend.org) |

也有淺色主題：

![淺色主題的天氣、快速設定和開始功能表](docs/images/light.jpg)

<sub>圖片用示範資料繪製。</sub>

## 資料留在你手上

- 只能連到[固定的幾個網址](SAFE.md#能連的地方)，沒有遙測。
- 剪貼簿和行事曆加密後才存檔。
- 更新要你按下按鈕，而且只收有簽章的檔案。
- 接管按鍵、讀通知或剪貼簿的功能，你按下才會打開。

## 安裝

需要 x64 的 Windows 11。

1. 下載 [`Ukishima.zip`](https://github.com/LAI-GUAN-TING/ukishima/releases/latest)，解壓縮到一個**之後不會搬動**的資料夾。
2. 打開 `ukishima.exe`。程式沒有 Windows 認得的簽章，可能會顯示「Windows 已保護您的電腦」；確定檔案是從這裡下載的，再按「其他資訊」→「仍要執行」。
3. 按「一次設定好」，或按「我自己選」逐項決定。

設定時會帶你用 Edge 登入 [YouTube Music](https://music.youtube.com) 並裝成應用程式，之後按工具列上的 ♪ 就能放歌。

> 只想先看看：執行 `ukishima.exe --try`，它不會動到原本的工作列。

<details>
<summary><b>「一次設定好」會做什麼</b></summary>

- 取代工作列並移到螢幕底部，接管 Win、Alt+Tab、Win+V 和音量鍵
- 讀取剪貼簿、通知和訊息裡的驗證碼，內容只留在這台電腦
- 向 [lrclib.net](https://lrclib.net) 查歌詞
- 開機時自動啟動

選「我自己選」時這些會維持關閉。兩種都會每天問 GitHub 有沒有新版（可以關掉），也都能隨時在設定裡改。接著設定音樂和 Edge 擴充功能，再來可以加上天氣、行事曆和 AI 額度，最後挑工具列要放哪些區塊。每一步都能跳過。

通知功能需要 Windows 同意；如果沒有出現，到設定 → 通知按「開啟設定」。
</details>

<details>
<summary><b>讓音樂更順</b></summary>

- **把 YouTube Music 裝成應用程式**：Edge 右上角「⋯」→「更多工具」→「應用程式」→「將此網站安裝為應用程式」。音樂和你看的其他影片會分開。
- **裝 Edge 擴充功能**：到設定 → 首頁打開「Edge 擴充功能」，再到 [Edge 商店](https://microsoftedge.microsoft.com/addons/detail/emhignkaafkefcaelbmkhbdpkoplhdff)按「取得」。之後換歌單會直接在同一個視窗裡換，也能切換隨機和循環。它只能存取 `music.youtube.com`，見[隱私權說明](docs/EXTENSION-PRIVACY.md)。以前從資料夾載入過的，請在 `edge://extensions` 移除舊的那個。
- **找別的歌**：選歌面板右下角的放大鏡會打開 YouTube Music；選好歌它就自己收進膠囊。
- 按 ■ 停止音樂；YouTube Music 留在背景，下一個歌單馬上就能開始，結束 Ukishima 時才關閉。
- 看不到 ♪：設定 → 工具列 → 打開「音樂」。看不到歌詞：設定 → 首頁 →「歌詞」。
</details>

<details>
<summary><b>更新</b></summary>

有新版時膠囊會通知，按「立即更新」就好，設定和正在跑的計時器會保留。新版開不起來會自動換回舊版。檢查新版可以在設定 → 關於關掉。做法見 [SAFE.md](SAFE.md#更新怎麼確認是真的)。

1.2 以前的版本要手動更新一次：執行 `restore.bat` 關閉，用新檔案覆蓋舊的，再打開 `ukishima.exe`。
</details>

<details>
<summary><b>關閉、移除與遇到問題</b></summary>

- 暫時關掉，回到原本的工作列：`restore.bat`。
- 移除：`uninstall.bat`，它會問你要不要連設定一起刪，之後刪掉整個資料夾。擴充功能到 `edge://extensions` 移除。
- 12 月到 2 月工具列會積雪，12 月還有小燈和聖誕帽。不想要就到設定 → 外觀 → 季節裝飾關掉。
- 工具列不見了：執行 `restore.bat`，再打開 `ukishima.exe`。
- 找不到某個設定：設定左上角可以搜尋。設定存在 `%LOCALAPPDATA%\Ukishima`。
- 回報問題：設定 → 關於 →「回報問題」，或直接到 [Issues](https://github.com/LAI-GUAN-TING/ukishima/issues)，中英文都可以。
</details>

<details>
<summary><b>自己編譯</b></summary>

需要 [Rust](https://rustup.rs) 和 Visual Studio 的 C++ 工具。

```
cargo build --release -p smooth-shell
```

產生 `target\release\ukishima.exe`。
</details>

## 來源與授權

以 [GPL-3.0](LICENSE) 授權。Ukishima 是 [Smooth](https://github.com/fursonek/smooth) 0.6.0 的修改版（2026-12-29 起），介面設計和大部分程式碼來自原作；不是官方版本，與原作者無關。改了什麼見 [SAFE.md](SAFE.md)。

`motion`、`shapes`、`compose` 三個 crate 依原作另以 MIT 或 Apache 2.0 授權。天氣資料來自 [Open-Meteo](https://open-meteo.com)（CC BY 4.0）。與 Microsoft、Google、YouTube 無關；Windows 是 Microsoft 的商標，YouTube Music 是 Google 的商標。

---

## English

**A floating bar for Windows 11.** One pill in the middle holds music, synced lyrics, a timer, to-dos and the calendar. It can take the place of the taskbar and the Start menu.

- **Music in the background.** Pick a playlist or mix of YouTube Music without a window coming up. Click a line of the lyrics to jump there.
- **Focus.** A timer with statistics and six sounds to work by, all made on your computer.
- **Handy.** Text out of pictures, an encrypted clipboard history, calendar reminders, graphics card, virtual desktops.
- **Private.** A fixed list of addresses, no telemetry, signed updates that only come when you press the button.

**Install.** Get `Ukishima.zip` from [Releases](https://github.com/LAI-GUAN-TING/ukishima/releases/latest), unpack it into a folder that stays where it is, and open `ukishima.exe`. Windows may warn, as it does not know the publisher. "Set it all up" replaces the taskbar, takes the Windows key, Alt+Tab, Win+V and the volume keys, reads the clipboard and notifications (they stay on this PC), asks lrclib.net for lyrics, and starts with Windows. With "Let me choose" all of that stays off. Either way it asks GitHub once a day for the newest version number, which can be turned off.

**Music.** Sign in to [YouTube Music](https://music.youtube.com) in Edge, best installed as an app, then press ♪. The optional [Edge extension](https://microsoftedge.microsoft.com/addons/detail/emhignkaafkefcaelbmkhbdpkoplhdff) changes playlists in the window that is already open; turn it on under Settings → Home panel, too.

**Remove.** Run `uninstall.bat`, then delete the folder. `restore.bat` only closes it and gives the taskbar back.

What Ukishima added is in English and Chinese; the other 14 languages show those texts in English. Licensed under [GPL-3.0](LICENSE), a modified version (since 2026-12-29) of [Smooth](https://github.com/fursonek/smooth) 0.6.0, which the design and most of the code come from. Not an official version and not affiliated with its author.
