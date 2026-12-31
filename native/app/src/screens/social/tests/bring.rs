//! Files that are pasted or dropped over the panel.
use super::*;
use gpui::{ClipboardItem, ExternalPaths, FileDropEvent, Image, ImageFormat};

/// A picture and a text, in the folder of the test.
fn files(window: &Window) -> [PathBuf; 2] {
    let root = window.shell.read_with(window.cx, |shell, _| shell.services.root().to_owned());
    ["foto da tela.png", "notas.txt"].map(|name| {
        let path = root.join(name);
        std::fs::write(&path, "x").unwrap();
        path
    })
}

fn paste(window: &mut Window, item: ClipboardItem) {
    window.cx.write_to_clipboard(item);
    window.press("ctrl-v");
}

fn drop_over(window: &mut Window, id: &'static str, paths: &[PathBuf]) {
    let position = window.cx.debug_bounds(id).unwrap().center();
    let paths = ExternalPaths(paths.iter().cloned().collect());
    window.cx.simulate_event(FileDropEvent::Entered { position, paths });
    window.cx.simulate_event(FileDropEvent::Submit { position });
    window.cx.run_until_parked();
}

fn written(window: &mut Window) -> (Vec<PathBuf>, String) {
    window.social(|s, cx| (s.draft.files.clone(), s.text.read(cx).content.to_string()))
}

#[gpui::test]
fn a_pasted_picture_goes_with_the_post(cx: &mut TestAppContext) {
    let mut window = window("social-paste", cx);
    window.click("social");
    window.click("social-text");
    let picture = Image::from_bytes(ImageFormat::Png, vec![1, 2, 3]);
    paste(&mut window, ClipboardItem::new_image(&picture));
    let (files_, text) = written(&mut window);
    assert_eq!((files_.len(), text.as_str()), (1, ""));
    assert_eq!(std::fs::read(&files_[0]).unwrap(), [1, 2, 3]);

    // As the file manager copies it.
    let [photo, _] = files(&window);
    let address = format!("file://{}", photo.display()).replace(' ', "%20");
    paste(&mut window, ClipboardItem::new_string(address));
    assert_eq!(written(&mut window).0.last(), Some(&photo));

    paste(&mut window, ClipboardItem::new_string("só texto".into()));
    let (files_, text) = written(&mut window);
    assert_eq!((files_.len(), text.as_str()), (2, "só texto"));
}

#[gpui::test]
fn a_picture_dropped_over_the_posts_goes_with_a_new_one(cx: &mut TestAppContext) {
    let mut window = window("social-drop", cx);
    window.click("social");
    let both = files(&window);
    drop_over(&mut window, "social-panel", &both[1..]);
    assert!(written(&mut window).0.is_empty(), "a text is of no post");
    drop_over(&mut window, "social-panel", &both);
    assert!(window.shows("social-text"));
    assert_eq!(written(&mut window).0, both[..1]);
    window.shell.read_with(window.cx, |shell, _| {
        assert!(shell.drop_import.is_none(), "it is not a game to install");
    });
}

#[gpui::test]
fn a_conversation_takes_any_file(cx: &mut TestAppContext) {
    let mut window = window("chat-drop", cx);
    chat::open(&mut window);
    let both = files(&window);
    drop_over(&mut window, "social-chat-write", &both);
    assert_eq!(window.social(|s, _| s.chat.files.clone()), both);
    window.click("social-chat-write");
    let picture = Image::from_bytes(ImageFormat::Png, vec![1]);
    paste(&mut window, ClipboardItem::new_image(&picture));
    assert_eq!(window.social(|s, _| s.chat.files.len()), 3);
}
