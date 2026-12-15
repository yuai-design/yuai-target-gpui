# `yuai-target-gpui`

GPUI (Zed's GPU-accelerated Rust UI framework) target driver and port manifest for [Yuai](https://github.com/yuai-design/yuai).

Built on top of [`yuai-source-rust`](https://github.com/yuai-design/yuai-source-rust) — your Rust data sources stay decoupled from GPUI, while `yuai-target-gpui` renders Yuai's `RenderedNode` tree, resolves `theme` tokens and `when state` rules, and dispatches click/input/shortcut events back into the VM.

## Checking `.yuai` views against GPUI

Pass `gpui.port.json` via `--port-manifest` or reference it in `yuai.toml`:

```toml
targets = ["gpui"]
ports = ["../yuai-target-gpui/gpui.port.json"]
```

```bash
yuai check ./src/Main.yuai --port-manifest ../yuai-target-gpui/gpui.port.json --targets gpui
```

## Usage

```toml
[dependencies]
yuai-source-rust = { git = "https://github.com/yuai-design/yuai-source-rust" }
yuai-target-gpui = { git = "https://github.com/yuai-design/yuai-target-gpui", features = ["gpui"] }
```

```rust
use std::collections::BTreeMap;
use yuai_target_gpui::{default_target, GpuiDriver, Route, SourceBinding, YuaiHost};
use yuai_target_gpui::gpui_render::YuaiGpuiView;

let host = YuaiHost::from_bundle_bytes(
    include_bytes!("../app.ybc"),
    Route::default(),
    default_target("dark", 1440),
    BTreeMap::new(),
)?;
let view = YuaiGpuiView::new(GpuiDriver::new(host));
```
