//! What "New" creates on Linux. On Windows that menu is the system's.

use std::{
    fs,
    io::{self, Write},
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
};

use crate::i18n::tr;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    Text,
    Markdown,
    /// OpenDocument: text, spreadsheet and presentation.
    Writer,
    Sheet,
    Slides,
    Shell,
    Python,
    Html,
    /// A copy of a file of the "Templates" folder.
    Copy(PathBuf),
}

impl Kind {
    /// What the menu says.
    pub fn label(&self) -> String {
        match self {
            Kind::Text => tr("Text document", "Documento de texto").into(),
            Kind::Markdown => tr("Markdown document", "Documento Markdown").into(),
            Kind::Writer => tr("Writer document", "Documento de Writer").into(),
            Kind::Sheet => tr("Spreadsheet", "Hoja de cálculo").into(),
            Kind::Slides => tr("Presentation", "Presentación").into(),
            Kind::Shell => tr("Terminal script", "Script de terminal").into(),
            Kind::Python => tr("Python script", "Script de Python").into(),
            Kind::Html => tr("Web page", "Página web").into(),
            Kind::Copy(file) => file.file_stem().unwrap_or_default().to_string_lossy().into_owned(),
        }
    }

    /// The name the file is born with.
    pub fn file_name(&self) -> String {
        let (name, ext) = match self {
            Kind::Text => (tr("New document", "Nuevo documento"), "txt"),
            Kind::Markdown => (tr("New document", "Nuevo documento"), "md"),
            Kind::Writer => (tr("New document", "Nuevo documento"), "odt"),
            Kind::Sheet => (tr("New spreadsheet", "Nueva hoja de cálculo"), "ods"),
            Kind::Slides => (tr("New presentation", "Nueva presentación"), "odp"),
            Kind::Shell => (tr("New script", "Nuevo script"), "sh"),
            Kind::Python => (tr("New script", "Nuevo script"), "py"),
            Kind::Html => (tr("New page", "Nueva página"), "html"),
            Kind::Copy(file) => return file.file_name().unwrap_or_default().to_string_lossy().into_owned(),
        };
        format!("{name}.{ext}")
    }

    /// Creates it at `path`, never over a file that is there.
    pub fn create(&self, path: &Path) -> io::Result<()> {
        let mut to = fs::File::create_new(path)?;
        match self {
            Kind::Text | Kind::Markdown => Ok(()),
            Kind::Writer => open_document(to, "text", "<office:text><text:p/></office:text>"),
            Kind::Sheet => open_document(to, "spreadsheet", "<office:spreadsheet><table:table table:name=\"1\"><table:table-column/><table:table-row><table:table-cell/></table:table-row></table:table></office:spreadsheet>"),
            Kind::Slides => open_document(to, "presentation", "<office:presentation><draw:page draw:name=\"1\"/></office:presentation>"),
            Kind::Shell | Kind::Python => {
                let first: &[u8] = if *self == Kind::Shell { b"#!/bin/sh\n" } else { b"#!/usr/bin/env python3\n" };
                to.write_all(first)?;
                to.set_permissions(fs::Permissions::from_mode(0o755))
            }
            Kind::Html => to.write_all(b"<!DOCTYPE html>\n<html>\n<head>\n  <meta charset=\"utf-8\">\n  <title></title>\n</head>\n<body>\n</body>\n</html>\n"),
            Kind::Copy(from) => io::copy(&mut fs::File::open(from)?, &mut to).map(drop),
        }
    }
}

/// The smallest OpenDocument file of a kind: the type, stored first and as it is, the list of parts and the content.
fn open_document(to: fs::File, kind: &str, body: &str) -> io::Result<()> {
    let mime = format!("application/vnd.oasis.opendocument.{kind}");
    let mut zip = zip::ZipWriter::new(to);
    let plain = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    zip.start_file("mimetype", plain)?;
    zip.write_all(mime.as_bytes())?;
    zip.start_file("META-INF/manifest.xml", plain)?;
    write!(zip, r#"<?xml version="1.0" encoding="UTF-8"?><manifest:manifest xmlns:manifest="urn:oasis:names:tc:opendocument:xmlns:manifest:1.0" manifest:version="1.2"><manifest:file-entry manifest:full-path="/" manifest:media-type="{mime}"/><manifest:file-entry manifest:full-path="content.xml" manifest:media-type="text/xml"/></manifest:manifest>"#)?;
    zip.start_file("content.xml", plain)?;
    write!(zip, r#"<?xml version="1.0" encoding="UTF-8"?><office:document-content xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0" xmlns:table="urn:oasis:names:tc:opendocument:xmlns:table:1.0" xmlns:draw="urn:oasis:names:tc:opendocument:xmlns:drawing:1.0" office:version="1.2"><office:body>{body}</office:body></office:document-content>"#)?;
    zip.finish()?;
    Ok(())
}

/// Is there a program here that opens OpenDocument files? Without one they are not offered.
pub fn has_office() -> bool {
    static FOUND: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *FOUND.get_or_init(|| {
        let path = std::env::var_os("PATH").unwrap_or_default();
        let in_path = std::env::split_paths(&path).any(|dir| ["soffice", "libreoffice", "onlyoffice-desktopeditors"].iter().any(|p| dir.join(p).is_file()));
        in_path || Path::new("/var/lib/flatpak/exports/bin/org.libreoffice.LibreOffice").exists()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_is_created_and_never_over_a_file() {
        let dir = std::env::temp_dir().join(format!("talis-new-kinds-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        for kind in [Kind::Text, Kind::Markdown, Kind::Writer, Kind::Sheet, Kind::Slides, Kind::Shell, Kind::Python, Kind::Html] {
            let path = dir.join(kind.file_name());
            let path = if path.exists() { dir.join(format!("2 {}", kind.file_name())) } else { path };
            kind.create(&path).unwrap();
            assert!(kind.create(&path).is_err());
        }
        if let Some(out) = std::env::var_os("TALIS_KEEP_NEW") {
            for file in fs::read_dir(&dir).unwrap().flatten() {
                fs::copy(file.path(), Path::new(&out).join(file.file_name())).unwrap();
            }
        }
        fs::remove_dir_all(dir).unwrap();
    }
}
