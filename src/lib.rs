use std::collections::BTreeMap;
use yuai::ir::StyleValue;
pub use yuai_source_rust::{
    Bundle, InputEvent, OutputBatch, RenderedNode, Route, SourceBinding, StreamDeliveryOp, Target,
    Value, YuaiHost,
};

#[cfg(feature = "gpui")]
pub mod gpui_render;

pub mod bridge;
pub mod manifest_tags;

/// Bundled `.port.yuai` direct-binding manifest source.
pub const PORT_MANIFEST_YUAI: &str = include_str!("../gpui.port.yuai");

/// Bundled `.port.json` manifest generated from `gpui.port.yuai` for `yuai check --port-manifest`.
pub const PORT_MANIFEST_JSON: &str = include_str!("../gpui.port.json");

/// Build the default GPUI desktop Target descriptor for a given color scheme and window width.
pub fn default_target(scheme: impl Into<String>, width: u32) -> Target {
    Target {
        port: "gpui".into(),
        form: "desktop".into(),
        scheme: scheme.into(),
        width,
        capabilities: vec![
            "hover".into(),
            "pointer".into(),
            "rich_layout".into(),
            "gpu".into(),
            "native_tooltips".into(),
            "keybindings".into(),
        ],
        packs: Vec::new(),
        version: Some("0.2".into()),
        pack_versions: BTreeMap::new(),
    }
}

/// Resolved RGBA color (0..=255) parsed from Yuai hex or named CSS colors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RgbaColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl RgbaColor {
    pub fn to_u32_rgb(self) -> u32 {
        ((self.r as u32) << 16) | ((self.g as u32) << 8) | (self.b as u32)
    }

    pub fn to_u32_rgba(self) -> u32 {
        ((self.r as u32) << 24)
            | ((self.g as u32) << 16)
            | ((self.b as u32) << 8)
            | (self.a as u32)
    }

    pub fn parse(raw: &str) -> Option<Self> {
        let s = raw.trim();
        if let Some(hex) = s.strip_prefix('#') {
            return match hex.len() {
                3 => {
                    let r = u8::from_str_radix(&hex[0..1], 16).ok()? * 17;
                    let g = u8::from_str_radix(&hex[1..2], 16).ok()? * 17;
                    let b = u8::from_str_radix(&hex[2..3], 16).ok()? * 17;
                    Some(Self { r, g, b, a: 255 })
                }
                6 => {
                    let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
                    let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
                    let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
                    Some(Self { r, g, b, a: 255 })
                }
                8 => {
                    let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
                    let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
                    let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
                    let a = u8::from_str_radix(&hex[6..8], 16).ok()?;
                    Some(Self { r, g, b, a })
                }
                _ => None,
            };
        }
        match s.to_ascii_lowercase().as_str() {
            "white" => Some(Self { r: 255, g: 255, b: 255, a: 255 }),
            "black" => Some(Self { r: 0, g: 0, b: 0, a: 255 }),
            "red" => Some(Self { r: 239, g: 68, b: 68, a: 255 }),
            "green" => Some(Self { r: 34, g: 197, b: 94, a: 255 }),
            "blue" => Some(Self { r: 59, g: 130, b: 246, a: 255 }),
            "yellow" => Some(Self { r: 234, g: 179, b: 8, a: 255 }),
            "cyan" => Some(Self { r: 6, g: 182, b: 212, a: 255 }),
            "gray" | "grey" => Some(Self { r: 148, g: 163, b: 184, a: 255 }),
            "transparent" => Some(Self { r: 0, g: 0, b: 0, a: 0 }),
            _ => None,
        }
    }
}

/// Parse a Yuai CSS length (`px` / `rem`) into logical pixels for GPUI layout.
pub fn parse_px(raw: &str) -> Option<f32> {
    let s = raw.trim();
    if let Some(n) = s.strip_suffix("rem") {
        return n.trim().parse::<f32>().ok().map(|v| v * 16.0);
    }
    if let Some(n) = s.strip_suffix("px") {
        return n.trim().parse::<f32>().ok();
    }
    s.parse::<f32>().ok()
}

/// Resolved style sheet snapshot evaluated for the VM's active GPUI Target (`theme` + `styles` + `style_states`).
#[derive(Debug, Clone, Default)]
pub struct ResolvedStyleTable {
    pub theme: BTreeMap<String, String>,
    pub styles: BTreeMap<String, BTreeMap<String, String>>,
    pub style_states: BTreeMap<String, BTreeMap<String, BTreeMap<String, String>>>,
}

impl ResolvedStyleTable {
    pub fn from_host(host: &YuaiHost) -> Self {
        let target = &host.vm.target;
        let named = &host.vm.bundle.targets;
        let mut theme = BTreeMap::new();
        for th in &host.vm.bundle.themes {
            for (k, v) in &th.tokens {
                theme.insert(k.clone(), v.clone());
            }
            for rule in &th.rules {
                if target.matches(&rule.predicate, named) {
                    for (k, v) in &rule.tokens {
                        theme.insert(k.clone(), v.clone());
                    }
                }
            }
        }

        let mut styles = BTreeMap::new();
        let mut style_states = BTreeMap::new();
        let all_styles = host
            .vm
            .bundle
            .styles
            .iter()
            .chain(host.vm.bundle.components.iter().flat_map(|c| c.styles.iter()));

        for sdef in all_styles {
            let mut props = BTreeMap::new();
            for p in &sdef.props {
                if let StyleValue::Static(v) = &p.value {
                    props.insert(p.name.clone(), expand_tokens(v, &theme));
                }
            }
            for rule in &sdef.rules {
                if target.matches(&rule.predicate, named) {
                    for p in &rule.props {
                        if let StyleValue::Static(v) = &p.value {
                            props.insert(p.name.clone(), expand_tokens(v, &theme));
                        }
                    }
                }
            }
            styles.insert(sdef.class_name.clone(), props);

            if !sdef.state_rules.is_empty() {
                let mut smap: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
                for sr in &sdef.state_rules {
                    let entry = smap.entry(sr.state.clone()).or_default();
                    for p in &sr.props {
                        if let StyleValue::Static(v) = &p.value {
                            entry.insert(p.name.clone(), expand_tokens(v, &theme));
                        }
                    }
                }
                style_states.insert(sdef.class_name.clone(), smap);
            }
        }

        Self {
            theme,
            styles,
            style_states,
        }
    }

    /// Resolve the merged style map for a single `RenderedNode` (base + extra classes + dynamic style props).
    pub fn resolve_node(&self, node: &RenderedNode) -> BTreeMap<String, String> {
        let mut merged = BTreeMap::new();
        if let RenderedNode::Element {
            style_id,
            extra_style_ids,
            style_props,
            ..
        } = node
        {
            if let Some(sid) = style_id {
                if let Some(base) = self.styles.get(sid) {
                    merged.extend(base.clone());
                }
            }
            for extra in extra_style_ids {
                if let Some(base) = self.styles.get(extra) {
                    merged.extend(base.clone());
                }
            }
            for (k, v) in style_props {
                let prop_name = k.rsplit("--").next().unwrap_or(k);
                merged.insert(prop_name.to_string(), expand_tokens(v, &self.theme));
            }
        }
        merged
    }

    /// Resolve interactive state overrides (e.g. `"hover"`, `"active"`, `"focus"`) for a node.
    pub fn resolve_node_state(&self, node: &RenderedNode, state: &str) -> BTreeMap<String, String> {
        let mut merged = BTreeMap::new();
        if let RenderedNode::Element {
            style_id,
            extra_style_ids,
            ..
        } = node
        {
            for sid in style_id.iter().chain(extra_style_ids.iter()) {
                if let Some(state_map) = self.style_states.get(sid).and_then(|m| m.get(state)) {
                    merged.extend(state_map.clone());
                }
            }
        }
        merged
    }
}

fn expand_tokens(raw: &str, theme: &BTreeMap<String, String>) -> String {
    if !raw.contains('$') || theme.is_empty() {
        return raw.to_string();
    }
    let mut out = String::with_capacity(raw.len());
    let chars: Vec<char> = raw.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '$' && i + 1 < chars.len() && (chars[i + 1].is_ascii_alphabetic() || chars[i + 1] == '_') {
            let start = i + 1;
            let mut end = start;
            while end < chars.len() && (chars[end].is_ascii_alphanumeric() || chars[end] == '_' || chars[end] == '-') {
                end += 1;
            }
            let name: String = chars[start..end].iter().collect();
            if let Some(val) = theme.get(&name) {
                out.push_str(val);
            } else {
                out.push('$');
                out.push_str(&name);
            }
            i = end;
        } else {
            out.push(chars[i]);
            i += 1;
        }
    }
    out
}

/// Core GPUI target driver coordinating a `YuaiHost`, resolved styles, and keyboard shortcuts.
pub struct GpuiDriver {
    pub host: YuaiHost,
    pub styles: ResolvedStyleTable,
}

impl GpuiDriver {
    pub fn new(host: YuaiHost) -> Self {
        let styles = ResolvedStyleTable::from_host(&host);
        Self { host, styles }
    }

    pub fn sync_styles(&mut self) {
        self.styles = ResolvedStyleTable::from_host(&self.host);
    }

    pub fn set_scheme(&mut self, scheme: impl Into<String>, width: u32) -> OutputBatch {
        let batch = self.host.set_target(default_target(scheme, width));
        self.sync_styles();
        batch
    }

    pub fn click(&mut self, node_id: u32) -> OutputBatch {
        self.host.send_user_event(node_id, "click", Value::Null)
    }

    pub fn input(&mut self, node_id: u32, text: impl Into<String>) -> OutputBatch {
        self.host
            .send_user_event(node_id, "input", Value::String(text.into()))
    }

    pub fn trigger_shortcut(&mut self, spec: &str) -> Option<OutputBatch> {
        let listener_id = self
            .host
            .vm
            .active_listeners
            .iter()
            .find(|(_, l)| l.kind == "shortcut" && l.spec.as_deref() == Some(spec))
            .map(|(id, _)| id.clone())?;
        Some(self.host.send_host_event(listener_id, Value::Null))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gpui_port_manifest_parses_and_driver_resolves_theme_styles_and_events() {
        let loaded = yuai::ports::load_manifest_from_json(PORT_MANIFEST_JSON)
            .expect("gpui.port.json must parse as LoadedManifest");
        let port = loaded.ports.first().expect("gpui port present");
        assert_eq!(port.name, "gpui");
        assert_eq!(port.form, "desktop");
        assert_eq!(port.protocols, vec!["a11y", "tooltip", "focus", "shortcuts"]);
        assert!(port.all_known_styles().contains("flex-direction"));
        assert!(port.widgets.contains("div"));
        assert!(port.widgets.contains("img"));
        assert!(port.widgets.contains("uniform_list"));
        assert!(port.widgets.contains("anchored"));
        assert!(!port.widgets.contains("CommandPalette"));
        let generic_bundle = loaded.bundle.as_ref().expect("embedded generic adapter bundle");
        for name in [
            "generic::Box",
            "generic::Column",
            "generic::Row",
            "generic::Text",
            "generic::Heading",
            "generic::Button",
            "generic::Image",
            "generic::ScrollView",
            "generic::Dialog",
        ] {
            assert!(
                generic_bundle.components.iter().any(|c| c.name == name),
                "missing generic adapter {}",
                name
            );
        }

        let src = r##"
use generic.*

theme {
  surface: "#ffffff"
  accent: "#0ea5e9"
  when target {
    scheme(dark) => { surface: "#0b1120" }
  }
}

component Main {
  signal count : Int = 0

  style panel {
    display: flex;
    flex-direction: column;
    padding: 12px;
    background: $surface;
    when state {
      hover => { border: 1px solid $accent; }
    }
  }

  fun render {
    <Column::panel>
      <Host onShortcut("mod+k")={count = count + 10} />
      <Text>"Count:#{count}"</Text>
      <Button onClick={count = count + 1}>"Inc"</Button>
    </Column>
  }
}
"##;

        let bundle = yuai::compiler::compile(src).expect("compile");
        let host = YuaiHost::new(
            bundle,
            Route::default(),
            default_target("dark", 1440),
            BTreeMap::new(),
        );
        let mut driver = GpuiDriver::new(host);

        let root = &driver.host.rendered()[0];
        let resolved = driver.styles.resolve_node(root);
        assert_eq!(resolved.get("background").map(String::as_str), Some("#0b1120"));
        assert_eq!(parse_px(resolved.get("padding").unwrap()), Some(12.0));
        assert_eq!(
            RgbaColor::parse(resolved.get("background").unwrap()),
            Some(RgbaColor { r: 11, g: 17, b: 32, a: 255 })
        );

        let hover = driver.styles.resolve_node_state(root, "hover");
        assert_eq!(hover.get("border").map(String::as_str), Some("1px solid #0ea5e9"));

        // Switch scheme to light -> theme resolves to #ffffff
        driver.set_scheme("light", 1440);
        let root_light = &driver.host.rendered()[0];
        assert_eq!(
            driver.styles.resolve_node(root_light).get("background").map(String::as_str),
            Some("#ffffff")
        );

        // Trigger ambient shortcut `mod+k` -> count becomes 10
        assert!(driver.trigger_shortcut("mod+k").is_some());
        let html = yuai::html::render_nodes_html(driver.host.rendered());
        assert!(html.contains("Count:10"), "{}", html);
    }

    #[test]
    fn gpui_manifest_enforces_authentic_style_schemas_and_component_scopes() {
        let loaded = yuai::ports::load_manifest_from_json(PORT_MANIFEST_JSON)
            .expect("load gpui.port.json");

        let valid_src = r##"
component Main {
  style box_ok {
    display: grid;
    padding: 1rem;
    width: 50vw;
    border-style: dashed;
    opacity: 0.75;
    overflow: scroll;
  }
  style img_ok {
    object-fit: scale-down;
    width: 120px;
    height: 80px;
  }
  fun render {
    <gpui::div::box_ok id="root" focusable={true}>
      <gpui::img::img_ok src="logo.png" alt="Logo" />
    </gpui::div>
  }
}
"##;
        let diags_ok = yuai::ports::check_source_with_ports(
            valid_src,
            &["gpui".into()],
            &loaded.ports,
        )
        .expect("check valid GPUI app");
        assert!(diags_ok.is_empty(), "expected 0 diags, got {:?}", diags_ok);

        let invalid_src = r##"
component Main {
  style bad_div {
    object-fit: cover;
    border-style: dotted;
    opacity: 1.5;
    padding: 2em;
    display: table;
    overflow: auto;
  }
  fun render {
    <gpui::div::bad_div>"Invalid"</gpui::div>
  }
}
"##;
        let diags_bad = yuai::ports::check_source_with_ports(
            invalid_src,
            &["gpui".into()],
            &loaded.ports,
        )
        .expect("check invalid GPUI app");
        assert!(
            diags_bad.iter().any(|d| d.code == "E0105" && d.prop_name == "object-fit"),
            "expected E0105 for object-fit on gpui::div, got {:?}",
            diags_bad
        );
        for prop in ["border-style", "opacity", "padding", "display", "overflow"] {
            assert!(
                diags_bad.iter().any(|d| d.code == "E0106" && d.prop_name == prop),
                "expected E0106 for '{}' on gpui::div, got {:?}",
                prop,
                diags_bad
            );
        }
    }
}
