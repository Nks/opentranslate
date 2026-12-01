use std::path::Path;

use gtk::gio;
use gtk::gio::prelude::*;

pub trait FolderRevealer {
    fn reveal_folder(&self, file_path: &str) -> Result<(), String>;
}

pub struct GioFolderRevealer;

impl FolderRevealer for GioFolderRevealer {
    fn reveal_folder(&self, file_path: &str) -> Result<(), String> {
        let folder = Path::new(file_path)
            .parent()
            .ok_or_else(|| "translated file has no containing folder".to_owned())?;
        let uri = gio::File::for_path(folder).uri().to_string();
        gio::AppInfo::launch_default_for_uri(&uri, None::<&gio::AppLaunchContext>)
            .map_err(|error| error.to_string())
    }
}
