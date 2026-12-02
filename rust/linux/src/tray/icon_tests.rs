use super::{TRAY_PNG, icon_from_png, tray_pixmap};

#[test]
fn tray_image_decodes_to_full_argb_rows() {
    let icon = icon_from_png(TRAY_PNG).expect("the shipped tray png decodes");
    assert_eq!(icon.width, 22);
    assert_eq!(icon.height, 22);
    assert_eq!(
        icon.data.len(),
        usize::try_from(icon.width).unwrap() * 22 * 4
    );
}

#[test]
fn tray_pixmap_is_cached_and_non_empty() {
    let first = tray_pixmap();
    let second = tray_pixmap();
    assert_eq!(first.len(), 1);
    assert_eq!(first[0].data, second[0].data);
}

#[test]
fn truncated_png_reports_error_instead_of_panicking() {
    let outcome = icon_from_png(&TRAY_PNG[..8]);
    assert!(outcome.is_err());
}
