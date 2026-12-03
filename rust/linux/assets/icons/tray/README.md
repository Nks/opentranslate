# Tray icon

`rust/linux/src/tray/icon.rs` embeds `tray.png` through `include_bytes!` and
serves it to the StatusNotifier tray (ksni); the file must stay a full-color
RGBA PNG. It is a 22×22 glyph derived from the brand master icon.
