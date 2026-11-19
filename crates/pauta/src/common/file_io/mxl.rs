//! Port of `src/Common/FileIO/Mxl.ts` (OSMD 1.9.7), on the `zip` crate. Synchronous here;
//! `MXLtoIXmlElement` is left out (OSMD's load path goes through the string).

use std::io::{Cursor, Read};

/// `MXLHelper.MXLtoXMLstring`: the score XML inside an .mxl archive.
pub fn mxl_to_xml_string(data: &[u8]) -> Result<String, String> {
    let mut zip = zip::ZipArchive::new(Cursor::new(data)).map_err(|e| e.to_string())?;
    let container_bytes = read_entry(&mut zip, "META-INF/container.xml")?;
    let container = decode_like_jszip(&container_bytes);
    let doc = roxmltree::Document::parse_with_options(
        &container,
        roxmltree::ParsingOptions { allow_dtd: true, ..Default::default() },
    )
    .map_err(|e| e.to_string())?;
    let root_file = doc
        .descendants()
        .find(|n| n.has_tag_name("rootfile"))
        .and_then(|n| n.attribute("full-path"))
        .ok_or("container.xml: no rootfile")?
        .to_string();
    let xml_bytes = read_entry(&mut zip, &root_file)?;
    Ok(decode_like_jszip(&xml_bytes))
}

/// JSZip's `async("text")` decodes UTF-8; OSMD falls back to UTF-16 when the result does
/// not start with `<`.
fn decode_like_jszip(bytes: &[u8]) -> String {
    let text = String::from_utf8_lossy(bytes).into_owned();
    if text.starts_with('<') {
        return text;
    }
    decode_utf16(bytes)
}

/// `new TextDecoder("utf-16")`: little-endian unless a big-endian BOM says otherwise.
fn decode_utf16(bytes: &[u8]) -> String {
    let (big_endian, body) = match bytes {
        [0xFE, 0xFF, rest @ ..] => (true, rest),
        [0xFF, 0xFE, rest @ ..] => (false, rest),
        _ => (false, bytes),
    };
    let units: Vec<u16> = body
        .as_chunks::<2>()
        .0
        .iter()
        .map(|c| if big_endian { u16::from_be_bytes([c[0], c[1]]) } else { u16::from_le_bytes([c[0], c[1]]) })
        .collect();
    String::from_utf16_lossy(&units)
}

fn read_entry(zip: &mut zip::ZipArchive<Cursor<&[u8]>>, name: &str) -> Result<Vec<u8>, String> {
    let mut file = zip.by_name(name).map_err(|e| format!("{name}: {e}"))?;
    let mut buf = Vec::new();
    file.read_to_end(&mut buf).map_err(|e| e.to_string())?;
    Ok(buf)
}
