use std::path::Path;

use gtk::prelude::*;

fn child_chain(root: &impl IsA<gtk::Widget>) -> Vec<gtk::Widget> {
    let mut children = Vec::new();
    let mut child = root.first_child();
    while let Some(widget) = child {
        child = widget.next_sibling();
        children.push(widget);
    }
    children
}

pub fn capture_window(window: &impl IsA<gtk::Window>, file: &Path) -> Result<(), String> {
    let window = window.as_ref();
    let snapshot = gtk::Snapshot::new();
    let children = child_chain(window);
    if children.is_empty() {
        return Err(format!("{} has no children to snapshot", file.display()));
    }
    for child in &children {
        window.snapshot_child(child, &snapshot);
    }
    let Some(node) = snapshot.to_node() else {
        return Err(format!(
            "{} snapshot produced no render node",
            file.display()
        ));
    };
    let allocation = window.allocation();
    let width = f32::from(u16::try_from(allocation.width().max(0)).unwrap_or(u16::MAX));
    let height = f32::from(u16::try_from(allocation.height().max(0)).unwrap_or(u16::MAX));
    let viewport = gtk::graphene::Rect::new(0.0, 0.0, width, height);
    let Some(renderer) = window.renderer() else {
        return Err(format!("{} has no renderer yet", file.display()));
    };
    let texture = renderer.render_texture(&node, Some(&viewport));
    texture.save_to_png(file).map_err(|error| error.to_string())
}
