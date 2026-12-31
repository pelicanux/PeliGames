//! What goes with the screen that is about to be shared: the sound and the quality.
use super::{call::CallAsk, *};
use peligames_desktop::matrix::{ShareAudio, ShareQuality};

impl Social {
    pub(super) fn share_options(&self, s: &Shell, look: Look, cx: &Context<Self>) -> Div {
        let shared = |key| s.i18n.section("ui-matrix-share-button", key);
        let sharing = &s.community.sharing;
        let sound = |id: String, label: String, audio: ShareAudio| {
            let chosen = sharing.share_audio == audio;
            Self::asks_call(look.option(id, label, chosen), CallAsk::ShareAudio(audio), cx)
        };
        let apps = sharing.audio_apps.iter().enumerate().map(|(index, app)| {
            let audio = ShareAudio::App { key: app.key.clone() };
            sound(format!("social-share-app-{index}"), app.name.clone(), audio)
        });
        let refresh = look
            .icon_button("social-share-refresh", "repair", look.text(s, "refresh_apps"))
            .when(sharing.audio_apps_loading, |d| d.opacity(0.45));
        let quality = sharing.share_quality;
        let choice = |id: &'static str, label: String, to: ShareQuality| {
            let option = look.option(id, label, to == quality).flex_1();
            Self::asks_call(option, CallAsk::ShareQuality(to), cx)
        };
        let fixed = |height, fps| ShareQuality { auto: false, height, fps };
        let automatic = ShareQuality { auto: true, height: 1080, fps: 30 };
        let sizes = look
            .row(4.)
            .child(choice("social-share-auto", shared("automatic"), automatic))
            .children([("social-share-720", 720), ("social-share-1080", 1080)].map(
                |(id, height)| {
                    // The mark is of the size, whatever the frames are.
                    let chosen = !quality.auto && quality.height == height;
                    let option = look.option(id, format!("{height}p"), chosen).flex_1();
                    Self::asks_call(option, CallAsk::ShareQuality(fixed(height, quality.fps)), cx)
                },
            ));
        let frames = (!quality.auto).then(|| {
            look.row(4.).children(
                [("social-share-30", 30), ("social-share-60", 60)]
                    .map(|(id, fps)| choice(id, format!("{fps} fps"), fixed(quality.height, fps))),
            )
        });
        let start = look
            .button("social-share-start", "matrix-screen", shared("choose_screen_and_share"), true)
            .justify_center()
            .on_click(cx.listener(|s, _, _, cx| {
                s.call_options = None;
                cx.emit(Event::Call(CallAsk::Share));
                cx.notify();
            }));
        div()
            .flex()
            .flex_col()
            .gap(look.px(3.))
            .child(
                look.row(6.)
                    .justify_between()
                    .child(look.note(look.text(s, "share_sound")))
                    .child(refresh),
            )
            .child(sound("social-share-all".into(), shared("all_pc_sound"), ShareAudio::All))
            .child(sound("social-share-none".into(), shared("no_sound"), ShareAudio::None))
            .children(apps)
            .child(look.note(look.text(s, "share_quality")).pt(look.px(6.)))
            .child(sizes)
            .children(frames)
            .child(div().pt(look.px(8.)).flex().flex_col().child(start))
    }
}
