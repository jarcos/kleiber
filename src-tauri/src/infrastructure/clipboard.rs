//! AppKit `NSPasteboard` adapter for host clipboard writes (macOS).

use crate::application::ports::ClipboardWriter;

pub struct SystemClipboard;

#[cfg(target_os = "macos")]
fn write_to_pasteboard(pasteboard: &objc2_app_kit::NSPasteboard, text: &str) -> Result<(), String> {
    use objc2_app_kit::NSPasteboardTypeString;
    use objc2_foundation::NSString;

    pasteboard.clearContents();
    let ns_text = NSString::from_str(text);
    // SAFETY: `NSPasteboardTypeString` is a static immutable AppKit symbol valid for the
    // lifetime of the process.
    let pasteboard_type = unsafe { NSPasteboardTypeString };
    if pasteboard.setString_forType(&ns_text, pasteboard_type) {
        Ok(())
    } else {
        Err("macOS pasteboard rejected plain-text write".to_string())
    }
}

impl ClipboardWriter for SystemClipboard {
    #[cfg(target_os = "macos")]
    fn write_text(&self, text: &str) -> Result<(), String> {
        let pasteboard = objc2_app_kit::NSPasteboard::generalPasteboard();
        write_to_pasteboard(&pasteboard, text)
    }

    #[cfg(not(target_os = "macos"))]
    fn write_text(&self, _text: &str) -> Result<(), String> {
        Err("system clipboard adapter is only implemented for macOS".to_string())
    }
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use objc2_app_kit::{NSPasteboard, NSPasteboardTypeString};

    use super::*;

    #[test]
    fn writes_multiline_unicode_and_rtf_prefixed_plain_text_to_isolated_pasteboard() {
        let pasteboard = NSPasteboard::pasteboardWithUniqueName();
        let pasteboard_type = unsafe { NSPasteboardTypeString };

        let multiline = "Línea 1: café 🚀\nLínea 2: niño — 日本語 ✨";
        write_to_pasteboard(&pasteboard, multiline).unwrap();
        let read_back = pasteboard
            .stringForType(pasteboard_type)
            .expect("pasteboard holds UTF-8 string")
            .to_string();
        assert_eq!(read_back, multiline);

        // Unlike `pbcopy`, writing a string starting with `{\rtf` directly as
        // `NSPasteboardTypeString` preserves the literal code snippet verbatim.
        let rtf_like_code = "{\\rtf1\\ansi literal terminal snippet}";
        write_to_pasteboard(&pasteboard, rtf_like_code).unwrap();
        let read_rtf = pasteboard
            .stringForType(pasteboard_type)
            .expect("pasteboard overwrote previous contents cleanly")
            .to_string();
        assert_eq!(read_rtf, rtf_like_code);
        pasteboard.clearContents();
    }
}
