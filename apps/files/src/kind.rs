//! What a file is, from its name alone (nothing read from the file while a folder
//! lists): its type from shared-mime-info's globs (`mp_ui::open::mime`), which falls
//! into one of a few kinds, each drawn with its Boxicon.

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kind {
    Folder,
    Text,
    Code,
    Image,
    Audio,
    Video,
    Archive,
    Book,
    Package,
    File,
}

pub const KINDS: [Kind; 10] = [Kind::Folder, Kind::Text, Kind::Code, Kind::Image, Kind::Audio, Kind::Video, Kind::Archive, Kind::Book, Kind::Package, Kind::File];

pub fn of(name: &str, folder: bool) -> Kind {
    if folder {
        return Kind::Folder;
    }
    mp_ui::open::mime(name).map(from_mime).unwrap_or(Kind::File)
}

fn from_mime(m: &str) -> Kind {
    let (top, sub) = m.split_once('/').unwrap_or((m, ""));
    match top {
        "image" => return Kind::Image,
        "audio" => return Kind::Audio,
        "video" => return Kind::Video,
        _ => {}
    }
    if ["zip", "tar", "compressed", "rar", "archive", "gzip", "bzip", "xz", "zstd", "lzma", "lz4", "lzip", "cpio"].iter().any(|w| sub.contains(w)) && !sub.contains("officedocument") && !sub.contains("opendocument") {
        return Kind::Archive;
    }
    if sub == "pdf" || sub.contains("epub") || sub.contains("djvu") {
        return Kind::Book;
    }
    if ["executable", "sharedlib", "package", "rpm", "appimage", "msdownload", "iso9660", "disk-image", "flatpak", "deb"].iter().any(|w| sub.contains(w)) {
        return Kind::Package;
    }
    if m == "text/plain" || m == "text/markdown" || m == "text/csv" || sub.contains("opendocument") || sub.contains("officedocument") || sub == "msword" || sub == "rtf" {
        return Kind::Text;
    }
    if top == "text" || ["javascript", "json", "xml", "shellscript", "perl", "ruby", "php", "toml", "yaml", "sql", "python", "x-desktop"].iter().any(|w| sub.contains(w)) {
        return Kind::Code;
    }
    Kind::File
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds_by_name() {
        assert_eq!(of("notes.md", false), Kind::Text);
        assert_eq!(of("main.rs", false), Kind::Code);
        assert_eq!(of("song.opus", false), Kind::Audio);
        assert_eq!(of("noend", false), Kind::File);
    }
}
