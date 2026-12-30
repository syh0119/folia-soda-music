# 可选 Rust 绑定

入口为 bindings/lyrics.cjs，使用 Node.js 22。将 FOLIA_LYRICS_MODE 设为 shadow 或 new 可选择其他模式。构建后保留 rust/folia-lyrics/index.cjs 与同目录的 folia_lyrics.node。遇到孤立代理项、超长数字或扩展加载失败时走原路径。

宿主入口保持不变。默认 old 使用原实现。shadow 同时计算并返回原结果，new 优先使用 Rust。库缺失时回退到原实现。撤销开关并重启即可恢复默认行为。

## 构建和单测

已验证 Rust 1.99.0 与 rust-anything 6.3.0。

~~~sh
cargo test --locked --manifest-path rust/folia-lyrics/Cargo.toml
rust-anything build rust/folia-lyrics
~~~

## 本地验收

| 单元 | 导出 | 精确回放 | gate | 含桥接倍率 |
|---|---:|---:|---|---:|
| folia-lyrics | 6 | 1632/1632 | 通过 | 0.681× |

倍率是桌面微基准中原实现耗时除以含桥接的 Rust 耗时。小于 1 表示该组更慢。应用端到端性能未测。原始录制与编译产物保存在本地交付包。
