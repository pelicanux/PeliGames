//! Where a text gets its ellipsis.
use gpui::{
    Context, IntoElement, Render, StyledText, TestAppContext, TextLayout, Window, div, prelude::*,
    px,
};

struct Narrow {
    layout: Option<TextLayout>,
    width: f32,
    column: bool,
}

impl Render for Narrow {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let text = StyledText::new("Personalizar");
        self.layout = Some(text.layout().clone());
        let text = div().max_w_full().truncate().child(text);
        div().w(px(self.width)).flex().map(|parent| {
            if self.column {
                parent.flex_col().items_center().child(text)
            } else {
                parent.child(div().flex_1().min_w_0().child(text))
            }
        })
    }
}

/// The text that is shown in a box with this width.
fn shown(cx: &mut TestAppContext, width: f32, column: bool) -> String {
    let (view, cx) = cx.add_window_view(|_, _| Narrow { layout: None, width, column });
    cx.run_until_parked();
    view.read_with(cx, |view, _| view.layout.as_ref().unwrap().text())
}

#[gpui::test]
fn a_text_is_only_cut_when_it_does_not_fit(cx: &mut TestAppContext) {
    for column in [false, true] {
        assert_eq!(shown(cx, 600., column), "Personalizar");
        let cut = shown(cx, 80., column);
        assert!(cut.starts_with("Pe") && cut.ends_with('…'), "{column}: {cut}");
    }
}
