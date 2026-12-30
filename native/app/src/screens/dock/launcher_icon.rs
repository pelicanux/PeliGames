//! Choosing and rendering the launcher icon for entitled accounts.
use super::*;
use crate::widgets::icons::DockBrand;
use std::{cell::OnceCell, sync::Arc};

#[derive(Default)]
pub(super) struct State {
    pub(super) picking: bool,
    image: OnceCell<Option<Arc<RenderImage>>>,
}

pub(super) fn glyph(image: Arc<RenderImage>, extent: f32) -> Img {
    img(image)
        .size(px(extent))
        .object_fit(ObjectFit::Contain)
        .flex_shrink_0()
}

fn render_image(mut image: image::RgbaImage) -> Arc<RenderImage> {
    for pixel in image.pixels_mut() {
        pixel.0.swap(0, 2);
    }
    Arc::new(RenderImage::new(smallvec::smallvec![image::Frame::new(
        image
    )]))
}

impl Shell {
    /// Back to one of the two of PeliGames.
    pub(super) fn set_dock_launcher_icon(&mut self, icon: LauncherIcon, cx: &mut Context<Self>) {
        if !self.dock.icon.picking && self.preferences.dock.launcher_icon != icon {
            self.update_dock(cx, |dock| dock.launcher_icon = icon);
        }
    }

    pub(super) fn dock_brand(&self) -> DockBrand {
        let light = self.can_customize_dock()
            && self.preferences.dock.launcher_icon == LauncherIcon::PeliGamesLight;
        self.custom_dock_icon().map_or(DockBrand::Round { light }, DockBrand::Picture)
    }

    pub(super) fn custom_dock_icon(&self) -> Option<Arc<RenderImage>> {
        if !self.can_customize_dock() || self.preferences.dock.launcher_icon != LauncherIcon::Custom
        {
            return None;
        }
        self.dock
            .icon
            .image
            .get_or_init(|| self.services.load_dock_launcher_icon().map(render_image))
            .clone()
    }

    pub(super) fn pick_dock_launcher_icon(&mut self, cx: &mut Context<Self>) {
        if !self.can_customize_dock() || self.dock.icon.picking {
            return;
        }
        let picker = cx.prompt_for_paths(PathPromptOptions {
            file_filter: Some((
                self.dock_text("Imagens PNG, JPEG e WebP", "PNG, JPEG and WebP images")
                    .into(),
                peligames_desktop::chosen_image::PATTERNS.map(str::to_owned).to_vec(),
            )),
            files: true,
            directories: false,
            multiple: false,
            accept_label: Some(self.dock_text("Usar imagem", "Use image").into()),
            title: Some(
                self.dock_text("Escolher ícone do menu", "Choose menu icon")
                    .into(),
            ),
        });
        self.dock.icon.picking = true;
        cx.spawn(async move |this, cx| {
            let result = match picker.await {
                Ok(Ok(Some(paths))) => {
                    if let Some(path) = paths.into_iter().next() {
                        cx.background_executor().spawn(async move {
                            peligames_desktop::dock::launcher_icon::prepare(&path)
                        }).await.map(Some)
                    } else {
                        Ok(None)
                    }
                }
                Ok(Err(error)) => Err(error.to_string()),
                _ => Ok(None),
            };
            let _ = this.update(cx, |shell, cx| {
                shell.dock.icon.picking = false;
                if shell.can_customize_dock() {
                    let result = result.and_then(|image| {
                        if let Some(image) = image {
                            shell.apply_dock_launcher_icon(image)?;
                        }
                        Ok(())
                    });
                    if let Err(error) = result {
                        shell.push_notice("error", Some("Dock"), error, None, cx);
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn apply_dock_launcher_icon(&mut self, image: image::RgbaImage) -> Result<(), String> {
        self.services.save_dock_launcher_icon(&image)?;
        if self.preferences.dock.launcher_icon != LauncherIcon::Custom {
            let mut preferences = self.preferences.clone();
            preferences.dock.launcher_icon = LauncherIcon::Custom;
            self.services.save_preferences(&preferences)?;
            self.preferences.dock.launcher_icon = LauncherIcon::Custom;
        }
        if let Some(Some(old)) = self.dock.icon.image.take() {
            self.retired_images.push(old);
        }
        let _ = self.dock.icon.image.set(Some(render_image(image)));
        Ok(())
    }
}
