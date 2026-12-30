//! A text that was copied, which is told for a moment where it was pressed.
use gpui::*;
use std::time::Duration;

const SHOWN: Duration = Duration::from_secs(2);

#[derive(Default)]
pub struct Copied(Option<Task<()>>);

impl Copied {
    pub fn is_shown(&self) -> bool {
        self.0.is_some()
    }

    /// Copies `text` and shows it in the state that `of` finds.
    pub fn copy<T: 'static>(
        view: &mut T,
        text: String,
        of: fn(&mut T) -> &mut Self,
        cx: &mut Context<T>,
    ) {
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        of(view).0 = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SHOWN).await;
            let _ = this.update(cx, |view, cx| {
                of(view).0 = None;
                cx.notify();
            });
        }));
        cx.notify();
    }
}
