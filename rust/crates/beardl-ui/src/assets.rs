use std::sync::{Arc, OnceLock};

const BEAR_LOGO_BYTES: &[u8] =
    include_bytes!("../../../../Nickvision.Parabolic.WinUI/Assets/BearDL-Logo.png");

static BEAR_LOGO_IMAGE: OnceLock<Arc<gpui::Image>> = OnceLock::new();

#[cfg(test)]
pub fn bear_logo_bytes() -> &'static [u8] {
    BEAR_LOGO_BYTES
}

pub fn bear_logo_image() -> Arc<gpui::Image> {
    Arc::clone(BEAR_LOGO_IMAGE.get_or_init(|| {
        Arc::new(gpui::Image::from_bytes(
            gpui::ImageFormat::Png,
            BEAR_LOGO_BYTES.to_vec(),
        ))
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bear_logo_bytes_is_valid_png() {
        let bytes = bear_logo_bytes();
        assert!(bytes.len() > 8);
        assert!(bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]));
    }

    #[test]
    fn bear_logo_image_initializes_and_caches() {
        let first = bear_logo_image();
        let second = bear_logo_image();
        assert_eq!(first.format, gpui::ImageFormat::Png);
        assert_eq!(first.bytes.as_slice(), bear_logo_bytes());
        assert!(Arc::ptr_eq(&first, &second));
    }
}
