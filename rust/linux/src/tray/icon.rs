use std::io::Cursor;
use std::sync::OnceLock;

use gtk::gdk_pixbuf::Pixbuf;
use ksni::Icon;

const TRAY_PNG: &[u8] = include_bytes!("../../../../build/icons/tray/tray.png");

#[must_use]
pub fn tray_pixmap() -> Vec<Icon> {
    static PIXMAP: OnceLock<Vec<Icon>> = OnceLock::new();
    PIXMAP
        .get_or_init(|| match icon_from_png(TRAY_PNG) {
            Ok(icon) => vec![icon],
            Err(reason) => {
                eprintln!("tray icon unavailable: {reason}");
                Vec::new()
            }
        })
        .clone()
}

fn icon_from_png(png: &'static [u8]) -> Result<Icon, String> {
    let pixbuf = Pixbuf::from_read(Cursor::new(png)).map_err(|error| error.to_string())?;
    if pixbuf.n_channels() != 4 || !pixbuf.has_alpha() {
        return Err("the tray image is not RGBA".to_owned());
    }
    let width = usize::try_from(pixbuf.width()).map_err(|_| "negative tray width".to_owned())?;
    let height = usize::try_from(pixbuf.height()).map_err(|_| "negative tray height".to_owned())?;
    let rowstride = usize::try_from(pixbuf.rowstride()).unwrap_or(0);
    let pixels = pixbuf.read_pixel_bytes();
    let bytes = pixels.as_ref();
    let mut data = Vec::with_capacity(width * height * 4);
    for row in 0..height {
        let start = row * rowstride;
        let end = start + width * 4;
        let Some(row_bytes) = bytes.get(start..end) else {
            return Err("tray icon rows run past the pixel buffer".to_owned());
        };
        for pixel in row_bytes.as_chunks::<4>().0 {
            data.extend_from_slice(&[pixel[3], pixel[0], pixel[1], pixel[2]]);
        }
    }
    let width = i32::try_from(width).map_err(|_| "tray icon too wide".to_owned())?;
    let height = i32::try_from(height).map_err(|_| "tray icon too tall".to_owned())?;
    Ok(Icon {
        width,
        height,
        data,
    })
}

#[cfg(test)]
#[path = "icon_tests.rs"]
mod tests;
