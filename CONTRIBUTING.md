# 修改 Ukishima

先看 [SAFE.md](SAFE.md)（這個版本的安全規則）和 [docs/DESIGN.md](docs/DESIGN.md)（原作的架構說明，更新機制那一節在這裡不適用）。

送出修改前：

```
cargo fmt --all
cargo clippy --workspace --all-targets
cargo test --workspace
```

- 新的網址要加進 `crates/core/src/allow.rs` 並附測試，也要寫進 SAFE.md。
- 會讀取使用者資料或接管按鍵的功能，預設要是關的。
- 開發時用 `ukishima.exe --try`，不會動到工作列。

不屬於這個修改版的問題，請回報給[原作](https://github.com/fursonek/smooth)。
