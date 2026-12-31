# Ukishima（浮島）2.1：安全與改動

以 [fursonek/smooth](https://github.com/fursonek/smooth) 0.6.0（commit f8599a8）修改，2026-12-29 起；2.0 另外併入原作 0.7 的一部分錯誤修正和功能。授權同原作：GPL-3.0。與原作者無關，不是官方版本。

## 改寫的部分

| 項目 | 原版 | 這個版本 |
|---|---|---|
| 連網 | 任何 https 網址 | 只有下面幾個，其他在連線前就擋下；不跟隨轉址（下載更新時除外）、不送 cookie、不登入（`crates/core/src/allow.rs`） |
| 更新 | 每 6 小時詢問 GitHub，核對 GitHub 提供的雜湊值後替換程式 | 每天檢查一次，可以關掉。按下「立即更新」才下載，而且只收有這個專案簽章的檔案 |
| 行事曆 | 任何 .ics 網址，明文存檔 | 只收 Google 日曆和 iCloud 的公開行事曆；網址和內容加密後才存檔 |
| 剪貼簿清單 | 明文存檔 | 加密後才存檔，圖片也是；你把圖片拖出去、打開、畫圖或傳到手機時，那一張會變回一般檔案 |
| 剪貼簿保留多久 | 一直留著（文字 150 筆、圖片 60 張） | 數量相同，但重新開機後清空，釘選的除外 |
| 天氣座標 | 小數三位 | 小數兩位（約一公里） |
| 自動定位 | 沒有 | 可選。由 Windows 定位並徵求同意，模糊到約 11 公里才送出，座標不寫進檔案（`crates/platform/src/place.rs`） |
| AI 用量來源 | 檔案或網址 | 只收這台電腦上的檔案 |
| Win 鍵、Alt+Tab、音量鍵、Win+V、通知、驗證碼、截圖、剪貼簿、取代工作列 | 預設開 | 預設關；歡迎畫面的「一次設定好」列出內容，按下才一起打開 |
| T3 Code、DuckDuckGo、Bing、Brave 搜尋 | 有 | 拿掉，搜尋網頁用 Google |

加密用的是 Windows 的 DPAPI：檔案被複製到別處或被別的使用者拿到時打不開。它擋不住以你的身分執行的惡意程式。

另外修了一個原版的問題：列的視窗若被別的程式縮到最小，現在會自己恢復，不會整條不見。

## 能連的地方

除了每天檢查新版，其他都是你設定了才會連。

- `api.open-meteo.com/v1/forecast`、`geocoding-api.open-meteo.com/v1/search`：天氣。對方看得到你的 IP、搜尋的地名和城鎮座標。
- `github.com/users/<名稱>/contributions`：公開的活動格子。不需要密碼或金鑰。
- `calendar.google.com/calendar/ical/….ics`：Google 日曆，只能讀，不能改。
- `p<數字>-caldav.icloud.com/published/2/…`（舊網址是 `-calendars`）：你自己在 iCloud 打開「公開行事曆」後給的連結，只能讀。
- `lrclib.net/api/get`、`/api/search`：歌詞，按「一次設定好」或自己打開後才會查。送出歌名、歌手和長度，對方看得到你的 IP。瀏覽器裡播的東西，只有開著 YouTube Music 視窗時才會查。
- `api.github.com/repos/LAI-GUAN-TING/ukishima/releases/latest`：新版通知，預設開，可以在設定 → 關於關掉。從 1.3 以前升級上來時會打開一次並告訴你，之後關掉就不會再自己打開。每天問一次最新的版本號，不送出任何關於你的資料，對方看得到你的 IP 和目前的版本。按「現在檢查」時也會問一次。
- `github.com/LAI-GUAN-TING/ukishima/releases/download/v…/ukishima.exe` 和 `ukishima.sig`：只有按下「立即更新」時。GitHub 會轉到 `release-assets.githubusercontent.com` 或 `objects.githubusercontent.com` 下載，這是唯一會跟隨的轉址。
- `www.youtube.com/oembed`：貼上歌單連結、又沒有自己取名時，問它叫什麼名字。送出那個歌單或歌曲的編號。

「用 LocalSend 傳到手機」只是把檔案路徑交給另外安裝的 LocalSend；Ukishima 本身不接受任何連線。

## 要知道的

- 打開 Win 鍵或 Alt+Tab 時，會安裝鍵盤掛鉤，按鍵都會先經過它（`crates/platform/src/keys.rs`）。它只判斷快捷鍵，不記錄。
- Google 的私人網址等於鑰匙，拿到的人就看得到整份行事曆。外流時到 Google 日曆的設定按「重設」。
- iCloud 沒有這種私人網址，只能用「公開行事曆」：拿到連結的人都看得到那份行事曆，要停用就到 iCloud 關掉它。Ukishima 不會要你的 Apple 帳號或密碼。
- 不會自己更新，要你按下按鈕。原作修正的問題要由這個專案合併後才會有。

## 檔案

打開 `ukishima.exe` 就會啟動；打開放在旁邊的 `ukishima-new.exe`，它會關掉舊的並取代它。`restore.bat` 關閉並還原 Windows 工作列。改了什麼可以和原作 0.6.0 的 commit 比較：`git diff f8599a8`。

自己編譯：Rust 加 Visual Studio 的 C++ 工具，`cargo build --release`。附上的 `ukishima.exe` 是在 Linux 上用 `x86_64-pc-windows-gnu` 和 LLVM 的 lld 編譯的；不要用 GNU ld 2.41.90，它會寫錯重新定位，在 Windows 上一啟動就當掉。

## 更新怎麼確認是真的

- 每個版本用一把 ECDSA P-256 私鑰簽章，內容包含版本號和程式的 SHA-256。私鑰只在發布者的電腦，不在 GitHub；程式裡只有公鑰（`crates/core/src/release-key.txt`）。只拿到 GitHub 帳號的人，發不出能裝進來的檔案。
- 簽章不對、檔案被換過、版本比現在舊，或版本號和公告不同，都不會安裝。驗證用的是 Windows 內建的加密功能。
- 安裝前先讓新版回答自己的版本號，再換檔案。新版啟動失敗，或 20 秒內沒有畫面，就自動換回舊版並告訴你。
- 它擋不住的：發布者的電腦被入侵，或發布者自己簽了有問題的檔案。
- 程式碼在 `crates/shell/src/update.rs`，簽章的腳本在 `packaging/release`。

## 音樂

- 只認音樂：瀏覽器播放的內容要有專輯資訊，或歌名出現在 YouTube Music 的視窗標題，才會顯示。裝了 YouTube Music 應用程式時，瀏覽器只認有專輯資訊的。
- 點歌時，YouTube Music 的視窗先設成透明、點不到，開始播放約 3 秒後縮到最小並恢復原狀；沒有開始播放就在背景重試一次，還是不行只會顯示一則訊息，不會跳出視窗。只動這裡打開的視窗和 YouTube Music 應用程式的視窗，不動一般的 Edge 視窗。
- 按 ■ 會暫停音樂，YouTube Music 自己的視窗留在背景，結束 Ukishima 時才關閉。有裝擴充功能時，會先請頁面不要問「要離開網站嗎」。其他播放器只暫停，不關閉。
- 關掉 YouTube Music 後第一次選歌：新視窗出現前，先用那塊畫面的截圖蓋住約 0.4 秒。截圖只在記憶體裡，蓋完就丟。
- 五個個人合輯的網址對所有人都一樣，內容由你在瀏覽器裡的登入決定；這個程式讀不到你的帳號和聆聽紀錄。
- 封面來自 Windows 播放時提供的圖，沒有另外連線。每個歌單最多留 4 張，用 DPAPI 加密放在 `%LOCALAPPDATA%\Ukishima\covers`，移除歌單時一起刪掉。
- 睡眠定時最後 30 秒會把系統音量慢慢調低，停止播放後恢復原來的音量。

## Edge 擴充功能（可選）

- 要自己打開：設定 → 首頁 →「Edge 擴充功能」，再到 [Edge 商店](https://microsoftedge.microsoft.com/addons/detail/emhignkaafkefcaelbmkhbdpkoplhdff)按「取得」。沒有裝時照舊開新視窗。1.6 以前從資料夾載入的還能用，但請只留一個。
- 它只能存取 `music.youtube.com`。Ukishima 傳給它歌單或歌曲的編號，以及要不要隨機、循環；它回報有沒有開始播放，和目前是不是隨機、循環，沒有別的內容；它讀不到密碼，也不連任何其他地方。原始碼在 `crates/platform/src/edge/background.js`。
- 兩邊用 Edge 官方的 native messaging 溝通：Edge 啟動另一份 `ukishima.exe`，再用只有你的 Windows 帳號能開的具名管道傳給正在執行的這份，兩端都確認對方是同一個程式。只認兩個擴充功能編號：Edge 商店的，和舊版 `ukishima-edge` 資料夾的（`crates/platform/src/edge/ids.txt`），其他擴充功能連不上。沒有開網路連接埠。
- 打開時會寫入 `HKCU\Software\Microsoft\Edge\NativeMessagingHosts\com.ukishima.music`、`%LOCALAPPDATA%\Ukishima\edge-host.json`。程式旁已經有舊的 `ukishima-edge` 資料夾時會更新它，不會再新建。關掉或移除程式時刪除前兩項；擴充功能要自己在 Edge 移除。

## 其他

- 專注聲音（Lo-fi、漂流、雨聲、海浪、爐火、蟲鳴）是程式當場算出來的，沒有連線，也沒有附音檔（`crates/core/src/ambience.rs`）。
- YouTube Music 視窗縮進膠囊的動畫，是用那個視窗當下的截圖畫的。截圖只在記憶體裡，約一秒後就丟。
- 「複製圖片裡的文字」用 Windows 內建的文字辨識，在這台電腦上完成，圖片不會送出（`crates/platform/src/ocr.rs`）。
- 顯示卡用量、溫度和記憶體讀自 Windows 的效能計數器和顯示卡驅動程式，不需要系統管理員權限，不寫入。
- 虛擬桌面的名稱和數目讀自 Windows 自己的登錄檔，切換和新增用的是 Windows 的快捷鍵。
- 行程提醒只看已經抓下來的 Google 日曆和你自己加的行程，不多連線。
- 取代工作列又隨 Windows 啟動時，登出或關機後 Windows 的工作列維持隱藏，縮短下次登入時看到它的時間。`restore.bat`、`uninstall.bat` 和關閉程式都會還原。
- 電源與藍牙提示只讀 Windows 已有的電量和已連線裝置名稱，不掃描、不連線其他裝置。可在設定的「通知」關閉。
- 專注紀錄只有每天的秒數和次數，存在本機的 `focus.json`，保留 400 天。
- 指著縮圖時預覽整個視窗（設定可關），用的是 Windows 工作列自己的功能（dwmapi 第 113 號），微軟沒有公開說明；若 Windows 更新後消失，只是沒有預覽，不影響其他功能。
- 開機啟動指向的程式不見了（例如搬過資料夾），下次執行時改成現在的位置。在工作管理員停用的不會被打開。
- 「回報問題」只是用瀏覽器開啟 GitHub，網址裡只帶版本號。當機紀錄 `crash.txt` 只留在這台電腦，不會自己送出。
- 裝過 Smooth 的話，第一次啟動時把 `%LOCALAPPDATA%\Smooth` 的設定複製到 `%LOCALAPPDATA%\Ukishima`，舊資料夾不動。
