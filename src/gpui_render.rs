//! GPUI `Render` view mapping Yuai's `RenderedNode` tree directly to GPUI `div()` / flex elements.
//! Compiled when `--features gpui` is enabled inside a GPUI application workspace.

use crate::{parse_px, GpuiDriver, RenderedNode, RgbaColor};
use gpui::{
    div, px, rgba, AnyElement, App, Context, InteractiveElement, IntoElement, ParentElement,
    Render, SharedString, StatefulInteractiveElement, StyleRefinement, Styled, Window,
};
use std::collections::BTreeMap;

pub type WidgetRenderer = Box<
    dyn Fn(&RenderedNode, &BTreeMap<String, String>, &mut Window, &mut App) -> AnyElement,
>;

pub struct YuaiGpuiView {
    pub driver: GpuiDriver,
    pub widgets: BTreeMap<String, WidgetRenderer>,
}

impl YuaiGpuiView {
    pub fn new(driver: GpuiDriver) -> Self {
        Self {
            driver,
            widgets: BTreeMap::new(),
        }
    }

    pub fn register_widget<F>(&mut self, name: impl Into<String>, renderer: F)
    where
        F: Fn(&RenderedNode, &BTreeMap<String, String>, &mut Window, &mut App) -> AnyElement
            + 'static,
    {
        self.widgets.insert(name.into(), Box::new(renderer));
    }

    fn render_node(
        &self,
        node: &RenderedNode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        match node {
            RenderedNode::Text { text, .. } => {
                div().child(SharedString::from(text.clone())).into_any_element()
            }
            RenderedNode::Element {
                id,
                tag,
                attrs,
                events,
                children,
                ..
            } => {
                if tag == "Host" {
                    return div().into_any_element();
                }

                let style = self.driver.styles.resolve_node(node);
                if style.get("display").map(String::as_str) == Some("none") {
                    return div().into_any_element();
                }

                if let Some(widget_fn) = self.widgets.get(tag) {
                    return widget_fn(node, &style, window, cx);
                }

                let node_id = *id;
                let has_click = events.iter().any(|e| e == "click");
                let mut el = div().id(node_id as usize);

                match tag.as_str() {
                    "Row" => el = el.flex().flex_row(),
                    "Column" | "List" | "Form" => el = el.flex().flex_col(),
                    "ScrollView" | "VirtualList" => el = el.flex().flex_col().overflow_y_scroll(),
                    "Spacer" => el = el.flex_grow(),
                    "Button" => {
                        el = el
                            .flex()
                            .items_center()
                            .justify_center()
                            .px(px(12.0))
                            .py(px(6.0))
                            .rounded(px(6.0))
                            .cursor_pointer();
                    }
                    "Layer" => {
                        el = el.absolute();
                        if let Some(x) = attrs.get("x").and_then(|v| parse_px(v)) {
                            el = el.left(px(x));
                        }
                        if let Some(y) = attrs.get("y").and_then(|v| parse_px(v)) {
                            el = el.top(px(y));
                        }
                    }
                    _ => el = el.flex().flex_col(),
                }

                apply_style_props(el.style(), &style);

                let hover = self.driver.styles.resolve_node_state(node, "hover");
                if !hover.is_empty() {
                    el = el.hover(move |mut s| {
                        apply_style_props(&mut s, &hover);
                        s
                    });
                }
                let active = self.driver.styles.resolve_node_state(node, "active");
                if !active.is_empty() {
                    el = el.active(move |mut s| {
                        apply_style_props(&mut s, &active);
                        s
                    });
                }

                if has_click {
                    el = el
                        .cursor_pointer()
                        .on_click(cx.listener(move |view, _ev, _win, cx| {
                            view.driver.click(node_id);
                            cx.notify();
                        }));
                }

                for child in children {
                    el = el.child(self.render_node(child, window, cx));
                }

                el.into_any_element()
            }
        }
    }
}

fn apply_style_props(s: &mut StyleRefinement, props: &BTreeMap<String, String>) {
    // 1. Shorthands first (before axis/side longhands)
    if let Some(p) = props.get("padding").and_then(|v| parse_px(v)) {
        s.padding = gpui::EdgesRefinement::all(px(p).into());
    }
    if let Some(px_v) = props.get("padding-x").and_then(|v| parse_px(v)) {
        s.padding.left = Some(px(px_v).into());
        s.padding.right = Some(px(px_v).into());
    }
    if let Some(py_v) = props.get("padding-y").and_then(|v| parse_px(v)) {
        s.padding.top = Some(px(py_v).into());
        s.padding.bottom = Some(px(py_v).into());
    }
    if let Some(v) = props.get("padding-top").and_then(|v| parse_px(v)) { s.padding.top = Some(px(v).into()); }
    if let Some(v) = props.get("padding-right").and_then(|v| parse_px(v)) { s.padding.right = Some(px(v).into()); }
    if let Some(v) = props.get("padding-bottom").and_then(|v| parse_px(v)) { s.padding.bottom = Some(px(v).into()); }
    if let Some(v) = props.get("padding-left").and_then(|v| parse_px(v)) { s.padding.left = Some(px(v).into()); }

    if let Some(m) = props.get("margin").and_then(|v| parse_px(v)) {
        s.margin = gpui::EdgesRefinement::all(px(m).into());
    }
    if let Some(v) = props.get("margin-top").and_then(|v| parse_px(v)) { s.margin.top = Some(px(v).into()); }
    if let Some(v) = props.get("margin-right").and_then(|v| parse_px(v)) { s.margin.right = Some(px(v).into()); }
    if let Some(v) = props.get("margin-bottom").and_then(|v| parse_px(v)) { s.margin.bottom = Some(px(v).into()); }
    if let Some(v) = props.get("margin-left").and_then(|v| parse_px(v)) { s.margin.left = Some(px(v).into()); }

    if let Some(g) = props.get("gap").and_then(|v| parse_px(v)) {
        s.gap.width = Some(px(g).into());
        s.gap.height = Some(px(g).into());
    }
    if let Some(g) = props.get("column-gap").and_then(|v| parse_px(v)) { s.gap.width = Some(px(g).into()); }
    if let Some(g) = props.get("row-gap").and_then(|v| parse_px(v)) { s.gap.height = Some(px(g).into()); }

    if let Some(r) = props
        .get("border-radius")
        .or_else(|| props.get("corner-radius"))
        .and_then(|v| parse_px(v))
    {
        s.corner_radii = gpui::CornersRefinement::all(px(r).into());
    }

    if let Some(raw_border) = props.get("border").map(String::as_str) {
        if raw_border != "none" && raw_border != "0" {
            for tok in raw_border.split_whitespace() {
                if let Some(w) = parse_px(tok) {
                    s.border_widths = gpui::EdgesRefinement::all(px(w).into());
                } else if let Some(c) = RgbaColor::parse(tok) {
                    s.border_color = Some(rgba(c.to_u32_rgba()).into());
                }
            }
        }
    }
    if let Some(w) = props.get("border-width").and_then(|v| parse_px(v)) {
        s.border_widths = gpui::EdgesRefinement::all(px(w).into());
    }
    if let Some(c) = props.get("border-color").and_then(|v| RgbaColor::parse(v)) {
        s.border_color = Some(rgba(c.to_u32_rgba()).into());
    }

    if let Some(bg) = props
        .get("background")
        .or_else(|| props.get("background-color"))
        .and_then(|v| RgbaColor::parse(v))
    {
        s.background = Some(rgba(bg.to_u32_rgba()).into());
    }
    if let Some(fg) = props.get("color").and_then(|v| RgbaColor::parse(v)) {
        s.text.color = Some(rgba(fg.to_u32_rgba()).into());
    }
    if let Some(fs) = props.get("font-size").and_then(|v| parse_px(v)) {
        s.text.font_size = Some(px(fs).into());
    }
    if let Some(op) = props.get("opacity").and_then(|v| v.parse::<f32>().ok()) {
        s.opacity = Some(op.clamp(0.0, 1.0));
    }
    if let Some(w) = props.get("width").and_then(|v| parse_px(v)) { s.size.width = Some(px(w).into()); }
    if let Some(h) = props.get("height").and_then(|v| parse_px(v)) { s.size.height = Some(px(h).into()); }
    if let Some(w) = props.get("min-width").and_then(|v| parse_px(v)) { s.min_size.width = Some(px(w).into()); }
    if let Some(h) = props.get("min-height").and_then(|v| parse_px(v)) { s.min_size.height = Some(px(h).into()); }
    if let Some(w) = props.get("max-width").and_then(|v| parse_px(v)) { s.max_size.width = Some(px(w).into()); }
    if let Some(h) = props.get("max-height").and_then(|v| parse_px(v)) { s.max_size.height = Some(px(h).into()); }
    if let Some(grow) = props.get("flex-grow").and_then(|v| v.parse::<f32>().ok()) {
        s.flex_grow = Some(grow);
    }
    if let Some(shrink) = props.get("flex-shrink").and_then(|v| v.parse::<f32>().ok()) {
        s.flex_shrink = Some(shrink);
    }
}

impl Render for YuaiGpuiView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut root = div().flex().flex_col().size_full();
        for node in self.driver.host.rendered() {
            root = root.child(self.render_node(node, window, cx));
        }
        root
    }
}
