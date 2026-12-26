//! What was copied, newest first, kept in `clipboard/` beside the settings: `history.json` and, for each image, a
//! PNG and its thumbnail. Only the user can read them.

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};

/// How many are kept, not counting favorites.
const KEPT: usize = 100;
/// Longer texts and larger images are not noted.
pub const TEXT_LIMIT: usize = 1 << 20;
pub const IMAGE_LIMIT: usize = 30 << 20;
/// The thumbnail fits in this: twice what a row shows, for scaled screens.
const THUMB: (u32, u32) = (800, 180);

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct Item {
    pub id: u64,
    pub favorite: bool,
    pub text: String,
    /// The hash that names its files; empty for a text.
    pub image: String,
    pub width: u32,
    pub height: u32,
}

impl Item {
    pub fn is_image(&self) -> bool {
        !self.image.is_empty()
    }

    /// Whether it is what `typed` looks for. An image has no words: it is found by its kind and size.
    fn matches(&self, typed: &str) -> bool {
        let typed = typed.to_lowercase();
        match self.is_image() {
            true => format!("image imagen {}×{} {}x{}", self.width, self.height, self.width, self.height).contains(&typed),
            false => self.text.to_lowercase().contains(&typed),
        }
    }
}

pub struct History {
    folder: PathBuf,
    pub items: Vec<Item>,
}

/// A file only its owner reads.
fn write_private(path: &Path, data: &[u8]) -> io::Result<()> {
    use io::Write as _;
    let mut options = fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(path)?.write_all(data)
}

impl History {
    pub fn load(folder: PathBuf) -> History {
        let file = folder.join("history.json");
        let items = match fs::read(&file) {
            Ok(data) => serde_json::from_slice(&data).unwrap_or_else(|_| {
                // Set aside, not overwritten.
                let _ = fs::rename(&file, folder.join("history.bad.json"));
                Vec::new()
            }),
            Err(_) => Vec::new(),
        };
        History { folder, items }
    }

    fn save(&self) {
        let _ = self.try_save();
    }

    fn try_save(&self) -> io::Result<()> {
        fs::create_dir_all(&self.folder)?;
        #[cfg(unix)]
        fs::set_permissions(&self.folder, std::os::unix::fs::PermissionsExt::from_mode(0o700))?;
        let temp = self.folder.join("history.tmp");
        write_private(&temp, &serde_json::to_vec(&self.items)?)?;
        fs::rename(temp, self.folder.join("history.json"))
    }

    pub fn image_path(&self, item: &Item) -> PathBuf {
        self.folder.join(format!("{}.png", item.image))
    }

    pub fn thumb_path(&self, item: &Item) -> PathBuf {
        self.folder.join(format!("{}.small.png", item.image))
    }

    pub fn get(&self, id: u64) -> Option<&Item> {
        self.items.iter().find(|i| i.id == id)
    }

    /// Favorites alone, or everything, that have what is typed.
    pub fn find(&self, typed: &str, favorites: bool) -> Vec<u64> {
        self.items.iter().filter(|i| (!favorites || i.favorite) && i.matches(typed)).map(|i| i.id).collect()
    }

    /// Puts `item` first. What was already there comes back to the top, still a favorite if it was.
    fn put(&mut self, mut item: Item) {
        match self.items.iter().position(|i| i.text == item.text && i.image == item.image) {
            Some(at) => item = self.items.remove(at),
            None => item.id = self.items.iter().map(|i| i.id).max().unwrap_or(0) + 1,
        }
        self.items.insert(0, item);
        let mut plain = 0;
        let mut dropped = Vec::new();
        self.items.retain(|i| {
            plain += usize::from(!i.favorite);
            let keep = i.favorite || plain <= KEPT;
            if !keep {
                dropped.push(i.clone());
            }
            keep
        });
        dropped.iter().for_each(|i| self.forget(i));
        self.save();
    }

    pub fn add_text(&mut self, text: String) {
        if text.trim().is_empty() || text.len() > TEXT_LIMIT {
            return;
        }
        self.put(Item { text, ..Item::default() });
    }

    /// An image in any of the formats of the clipboard; it is kept as PNG.
    pub fn add_image(&mut self, data: &[u8]) {
        if data.len() > IMAGE_LIMIT {
            return;
        }
        let hash: String = Sha256::digest(data).iter().take(16).map(|b| format!("{b:02x}")).collect();
        let Ok(picture) = image::load_from_memory(data) else { return };
        let item = Item { image: hash, width: picture.width(), height: picture.height(), ..Item::default() };
        let written = (|| -> io::Result<()> {
            fs::create_dir_all(&self.folder)?;
            let png = |picture: &image::DynamicImage| -> io::Result<Vec<u8>> {
                let mut out = io::Cursor::new(Vec::new());
                picture.write_to(&mut out, image::ImageFormat::Png).map_err(io::Error::other)?;
                Ok(out.into_inner())
            };
            write_private(&self.image_path(&item), &png(&picture)?)?;
            let small = if picture.width() > THUMB.0 || picture.height() > THUMB.1 { picture.thumbnail(THUMB.0, THUMB.1) } else { picture.clone() };
            write_private(&self.thumb_path(&item), &png(&small)?)
        })();
        if written.is_ok() {
            self.put(item);
        }
    }

    fn forget(&self, item: &Item) {
        if item.is_image() {
            let _ = fs::remove_file(self.image_path(item));
            let _ = fs::remove_file(self.thumb_path(item));
        }
    }

    pub fn remove(&mut self, id: u64) {
        if let Some(at) = self.items.iter().position(|i| i.id == id) {
            let item = self.items.remove(at);
            self.forget(&item);
            self.save();
        }
    }

    pub fn edit(&mut self, id: u64, text: String) {
        if text.trim().is_empty() {
            return;
        }
        if let Some(item) = self.items.iter_mut().find(|i| i.id == id && !i.is_image()) {
            item.text = text;
            self.save();
        }
    }

    pub fn toggle_favorite(&mut self, id: u64) {
        if let Some(item) = self.items.iter_mut().find(|i| i.id == id) {
            item.favorite = !item.favorite;
            self.save();
        }
    }

    /// Everything but the favorites.
    pub fn clear(&mut self) {
        let (kept, gone): (Vec<Item>, Vec<Item>) = std::mem::take(&mut self.items).into_iter().partition(|i| i.favorite);
        self.items = kept;
        gone.iter().for_each(|i| self.forget(i));
        self.save();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fresh(name: &str) -> History {
        let folder = std::env::temp_dir().join(format!("talis-clipboard-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        History::load(folder)
    }

    #[test]
    fn copying_again_brings_it_to_the_top_and_keeps_the_star() {
        let mut history = fresh("top");
        history.add_text("one".into());
        history.add_text("two".into());
        let one = history.items[1].id;
        history.toggle_favorite(one);
        history.add_text("one".into());
        history.add_text("  ".into());
        assert_eq!(history.items.len(), 2);
        assert_eq!((history.items[0].id, history.items[0].favorite), (one, true));
        assert_eq!(History::load(history.folder.clone()).items, history.items);
        assert_eq!(history.find("TW", false).len(), 1);
        assert_eq!(history.find("", true), [one]);
        let _ = fs::remove_dir_all(&history.folder);
    }

    #[test]
    fn favorites_outlive_the_limit_and_the_cleaning() {
        let mut history = fresh("limit");
        history.add_text("star".into());
        history.toggle_favorite(history.items[0].id);
        (0..KEPT + 5).for_each(|i| history.add_text(i.to_string()));
        assert_eq!(history.items.len(), KEPT + 1);
        history.clear();
        assert_eq!(history.items.len(), 1);
        assert_eq!(history.items[0].text, "star");
        let _ = fs::remove_dir_all(&history.folder);
    }

    #[test]
    fn an_image_has_its_files_until_removed() {
        let mut history = fresh("image");
        let mut data = io::Cursor::new(Vec::new());
        image::DynamicImage::new_rgba8(1000, 500).write_to(&mut data, image::ImageFormat::Png).unwrap();
        history.add_image(data.get_ref());
        let item = history.items[0].clone();
        assert_eq!((item.width, item.height), (1000, 500));
        assert!(history.image_path(&item).is_file() && history.thumb_path(&item).is_file());
        history.remove(item.id);
        assert!(history.items.is_empty() && !history.image_path(&item).exists() && !history.thumb_path(&item).exists());
        let _ = fs::remove_dir_all(&history.folder);
    }
}
