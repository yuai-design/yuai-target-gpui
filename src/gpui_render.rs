//! GPUI `Render` view mapping Yuai's `RenderedNode` tree directly to GPUI `div()` / flex elements.
//! Compiled when `--features gpui` is enabled inside a GPUI application workspace.

use crate::{parse_px, GpuiDriver, RenderedNode, RgbaColor};
use gpui::{
    div, px, rgb, AnyElement, App, Context, InteractiveElement, IntoElement, ParentElement, Render,
    SharedString, StatefulInteractiveElement, Styled, Window,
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
            RenderedNode::Text { text, .. } => div().child(SharedString::from(text.clone())).into_any_element(),
            RenderedNode::Element {
                id,
                tag,
                attrs,
                events,
                children,
                ..
            } => {
                let style = self.driver.styles.resolve_node(node);

                if let Some(widget_fn) = self.widgets.get(tag) {
                    return widget_fn(node, &style, window, cx);
                }

                let node_id = *id;
                let has_click = events.iter().any(|e| e == "click");

                let mut el = div().id(node_id as usize);

                match tag.as_str() {
                    "Row" => el = el.flex().flex_row(),
                    "Column" | "List" | "Form" => el = el.flex().flex_col(),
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

                if let Some(p) = style.get("padding").and_then(|v| parse_px(v)) {
                    el = el.p(px(p));
                }
                if let Some(g) = style.get("gap").and_then(|v| parse_px(v)) {
                    el = el.gap(px(g));
                }
                if let Some(r) = style
                    .get("border-radius")
                    .or_else(|| style.get("corner-radius"))
                    .and_then(|v| parse_px(v))
                {
                    el = el.rounded(px(r));
                }
                if let Some(bg) = style.get("background").and_then(|v| RgbaColor::parse(v)) {
                    el = el.bg(rgb(bg.to_u32_rgb()));
                }
                if let Some(fg) = style.get("color").and_then(|v| RgbaColor::parse(v)) {
                    el = el.text_color(rgb(fg.to_u32_rgb()));
                }
                if style.get("flex-grow").map(String::as_str) == Some("1") {
                    el = el.flex_grow();
                }

                if has_click {
                    el = el.cursor_pointer().on_click(cx.listener(move |view, _ev, _win, cx| {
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

impl Render for YuaiGpuiView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut root = div().flex().flex_col().size_full();
        for node in self.driver.host.rendered() {
            root = root.child(self.render_node(node, window, cx));
        }
        root
    }
}
