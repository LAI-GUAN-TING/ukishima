# Ukishima（浮島）1.1：安全與改動

以 [fursonek/smooth](https://github.com/fursonek/smooth) 0.6.0（commit f8599a8）修改，2026-12-29。授權同原作：GPL-3.0。與原作者無關，不是官方版本。

## 改寫的部分

| 項目 | 原版 | 這個版本 |
|---|---|---|
| 連網 | 任何 https 網址 | 只有下面幾個，其他在連線前就擋下；不跟隨轉址、不送 cookie、不登入（`crates/core/src/allow.rs`） |
| 自動更新 | 詢問 GitHub，可下載並替換程式 | 整段拿掉 |
| 行事曆 | 任何 .ics 網址，明文存檔 | 只收 Google 日曆；網址和內容加密後才存檔 |
| 剪貼簿清單 | 明文存檔 | 加密後才存檔（圖片除外，因為要能拖出去用） |
| 剪貼簿保留多久 | 一直留著（文字 150 筆、圖片 60 張） | 數量相同，但重新開機後清空，釘選的除外 |
| 天氣座標 | 小數三位 | 小數兩位（約一公里） |
| 自動定位 | 沒有 | 可選。由 Windows 定位並徵求同意，模糊到約 11 公里才送出，座標不寫進檔案（`crates/platform/src/place.rs`） |
| AI 用量來源 | 檔案或網址 | 只收這台電腦上的檔案 |
| Win 鍵、Alt+Tab、音量鍵、Win+V、通知、驗證碼、截圖、剪貼簿、取代工作列 | 預設開 | 預設關 |

加密用的是 Windows 的 DPAPI：檔案被複製到別處或被別的使用者拿到時打不開。它擋不住以你的身分執行的惡意程式。

另外修了一個原版的問題：列的視窗若被別的程式縮到最小，現在會自己恢復，不會整條不見。

## 能連的地方（設定了才會連）

- `api.open-meteo.com/v1/forecast`、`geocoding-api.open-meteo.com/v1/search`：天氣。對方看得到你的 IP、搜尋的地名和城鎮座標。
- `github.com/users/<名稱>/contributions`：公開的活動格子。不需要密碼或金鑰。
- `calendar.google.com/calendar/ical/….ics`：Google 日曆，只能讀，不能改。
- `lrclib.net/api/get`、`/api/search`：歌詞，預設關。送出歌名、歌手和長度，對方看得到你的 IP。瀏覽器裡播的東西，只有開著 YouTube Music 視窗時才會查。
- `www.youtube.com/oembed`：貼上歌單連結、又沒有自己取名時，問它叫什麼名字。送出那個歌單或歌曲的編號。

「用 LocalSend 傳到手機」只是把檔案路徑交給另外安裝的 LocalSend；Ukishima 本身不接受任何連線。

## 要知道的

- 打開 Win 鍵或 Alt+Tab 時，會安裝鍵盤掛鉤，按鍵都會先經過它（`crates/platform/src/keys.rs`）。它只判斷快捷鍵，不記錄。
- Google 的私人網址等於鑰匙，拿到的人就看得到整份行事曆。外流時到 Google 日曆的設定按「重設」。
- 沒有自動更新，原作修正的問題要自己合併。

## 檔案

`start.bat` 啟動（也會換上 `ukishima-new.exe`），`restore.bat` 關閉並還原 Windows 工作列。改了什麼可以和原作 0.6.0 的 commit 比較：`git diff f8599a8`。

自己編譯：Rust 加 Visual Studio 的 C++ 工具，`cargo build --release`。附上的 `ukishima.exe` 是在 Linux 上用 `x86_64-pc-windows-gnu` 和 LLVM 的 lld 編譯的；不要用 GNU ld 2.41.90，它會寫錯重新定位，在 Windows 上一啟動就當掉。

## 測試版 14：改名

- 改名為 Ukishima（浮島）。第一次啟動時把 `%LOCALAPPDATA%\Smooth` 的設定複製到 `%LOCALAPPDATA%\Ukishima`，舊資料夾原封不動；開機自動啟動也改指向新程式。
- 音樂列更嚴格：瀏覽器播放的內容要有專輯資訊，或歌名出現在 YouTube Music 的視窗標題，或沒有開著一般 YouTube 視窗，才算音樂。裝了 YouTube Music 應用程式時，瀏覽器只認有專輯資訊的。
- 指著縮圖時預覽整個視窗（設定可關）。用的是 Windows 工作列自己的功能（dwmapi 第 113 號），微軟沒有公開說明；若更新後消失，只是沒有預覽，不影響其他功能。

## 測試版 15

- 點歌時不再跳出視窗。YouTube Music 的視窗先設成透明、點不到，開始播放約 3 秒後縮到最小並恢復原狀；12 秒內沒有開始播放就直接顯示。只動這裡打開的那一個視窗。
- 選歌面板的封面來自 Windows 播放時提供的圖，沒有另外連線。每個歌單最多留 4 張，用 DPAPI 加密放在 `%LOCALAPPDATA%\Ukishima\covers`，移除歌單時一起刪掉。

## 測試版 16

- 選歌面板第一次啟動時加入 YouTube Music 的五個個人合輯。網址對所有人都一樣，內容由你在瀏覽器裡的登入決定；這個程式讀不到你的帳號和聆聽紀錄。
- 睡眠定時、面板音量、工具列歌詞都在本機完成，沒有新的連線。

## 測試版 17

- 電源與藍牙提示只讀 Windows 已有的電量和已連線裝置名稱，不掃描、不連線其他裝置。可在設定的「通知」關閉。
- 專注紀錄只有每天的秒數和次數，存在本機的 `focus.json`，保留 400 天。
- 睡眠定時最後 30 秒會把系統音量慢慢調低，停止播放後恢復原來的音量。

## 測試版 18

- 切換歌單時，YouTube Music 的視窗在螢幕右下角外開啟，播放後位置恢復到工具列上方。只動由面板打開的視窗；若你自己打開時它落在角落，會自動移回來。

## 1.0

- 可以不開新視窗就換歌單，要自己打開：設定 → 首頁 →「Edge 擴充功能」。需要把 `ukishima-edge` 資料夾載入 Edge。沒有載入時照舊開新視窗。
- 擴充功能只能存取 `music.youtube.com`。Ukishima 傳給它歌單或歌曲的編號，它回報有沒有開始播放，沒有別的內容；它讀不到密碼，也不連任何其他地方。原始碼在 `crates/platform/src/edge/background.js`。
- 兩邊用 Edge 官方的 native messaging 溝通：Edge 啟動另一份 `ukishima.exe`，再用只有你的 Windows 帳號能開的具名管道傳給正在執行的這份，兩端都確認對方是同一個程式。沒有開網路連接埠。
- 打開時會寫入 `HKCU\Software\Microsoft\Edge\NativeMessagingHosts\com.ukishima.music`、`%LOCALAPPDATA%\Ukishima\edge-host.json` 和程式旁的 `ukishima-edge`。關掉時刪除前兩項；擴充功能要自己在 Edge 移除。
- YouTube Music 暫停很久又縮到最小時，Edge 會讓頁面休眠。換歌單時會先把那個視窗在看不見的狀態下叫醒，開始播放後再縮回去。只動 YouTube Music 應用程式的視窗，不動一般的 Edge 視窗。
- 關掉 YouTube Music 後第一次選歌：新視窗出現前，先用那塊畫面的截圖蓋住約 0.4 秒。截圖只在記憶體裡，蓋完就丟。

## 1.1

- 移除程式時，一併刪除 Edge 擴充功能的登記（`HKCU\Software\Microsoft\Edge\NativeMessagingHosts\com.ukishima.music`）。1.0 會漏掉。
- 沒有新的連線，也沒有新的權限。
