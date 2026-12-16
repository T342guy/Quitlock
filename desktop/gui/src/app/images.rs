//! The logo and other PNG images built into the program, decoded for egui.

use std::collections::HashMap;

use eframe::egui;

/// Image loading for the logo (PNG bytes built into the program).
pub(super) fn egui_extras_install(ctx: &egui::Context) {
    if !ctx.is_loader_installed(PngLoader::ID) {
        ctx.add_image_loader(std::sync::Arc::new(PngLoader::default()));
    }
}

/// Decodes the PNG files built into the program.
#[derive(Default)]
struct PngLoader {
    cache: std::sync::Mutex<HashMap<String, std::sync::Arc<egui::ColorImage>>>,
}

impl PngLoader {
    const ID: &'static str = "quitlock::png";
}

impl egui::load::ImageLoader for PngLoader {
    fn id(&self) -> &str {
        Self::ID
    }

    fn load(
        &self,
        ctx: &egui::Context,
        uri: &str,
        _: egui::SizeHint,
    ) -> egui::load::ImageLoadResult {
        let mut cache = self.cache.lock().expect("not poisoned");
        if let Some(image) = cache.get(uri) {
            return Ok(egui::load::ImagePoll::Ready {
                image: image.clone(),
            });
        }
        let Ok(egui::load::BytesPoll::Ready { bytes, .. }) = ctx.try_load_bytes(uri) else {
            return Err(egui::load::LoadError::NotSupported);
        };
        let decoded = image::load_from_memory(&bytes)
            .map_err(|e| egui::load::LoadError::Loading(e.to_string()))?
            .to_rgba8();
        let size = [decoded.width() as usize, decoded.height() as usize];
        let image = std::sync::Arc::new(egui::ColorImage::from_rgba_unmultiplied(
            size,
            decoded.as_raw(),
        ));
        cache.insert(uri.to_string(), image.clone());
        Ok(egui::load::ImagePoll::Ready { image })
    }

    fn forget(&self, uri: &str) {
        self.cache.lock().expect("not poisoned").remove(uri);
    }

    fn forget_all(&self) {
        self.cache.lock().expect("not poisoned").clear();
    }

    fn byte_size(&self) -> usize {
        0
    }
}
