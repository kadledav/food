//! Photos: two JPEGs that the browser has already made small. The server
//! does not decode them; it only checks their structure and drops metadata.

use sha2::{Digest, Sha256};

use crate::error::AppError;

/// Most bytes and the longest side of the photo and of its thumbnail.
const LARGE: Bounds = Bounds {
    bytes: 600 * 1024,
    side: 1600,
};
const SMALL: Bounds = Bounds {
    bytes: 40 * 1024,
    side: 480,
};
pub const MAX_BYTES: usize = LARGE.bytes + SMALL.bytes;

struct Bounds {
    bytes: usize,
    side: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Size {
    Small,
    Large,
}

#[derive(Debug)]
pub struct Photo {
    pub small: Vec<u8>,
    pub large: Vec<u8>,
}

impl Photo {
    /// Reads an upload: the thumbnail, `small` bytes long, and right after it
    /// the photo.
    pub fn from_upload(upload: &[u8], small: usize) -> Result<Self, AppError> {
        let (small, large) = upload
            .split_at_checked(small)
            .ok_or_else(|| AppError::invalid("Fotka nedorazila celá. Zkus to znovu."))?;
        Self::from_parts(small, large)
    }

    pub fn from_parts(small: &[u8], large: &[u8]) -> Result<Self, AppError> {
        Ok(Self {
            small: SMALL.checked(small)?,
            large: LARGE.checked(large)?,
        })
    }

    /// Equal for the same photo, whatever its thumbnail and metadata were.
    pub fn fingerprint(&self) -> String {
        hex::encode(&Sha256::digest(&self.large)[..16])
    }

    /// Different for different photos, equal for equal ones.
    pub fn version(&self) -> String {
        let mut hash = Sha256::new();
        hash.update(&self.small);
        hash.update(&self.large);
        hex::encode(&hash.finalize()[..8])
    }
}

/// A photo as it is sent to the model, when it was not uploaded.
#[cfg(test)]
pub fn without_metadata(photo: &[u8]) -> Result<Vec<u8>, AppError> {
    LARGE.checked(photo)
}

impl Bounds {
    /// The JPEG without its metadata.
    fn checked(&self, bytes: &[u8]) -> Result<Vec<u8>, AppError> {
        if bytes.len() > self.bytes {
            return Err(AppError::invalid("Fotka je příliš velká."));
        }
        let jpeg = strip(bytes)
            .ok_or_else(|| AppError::invalid("Fotka není v pořádku, čeká se celý JPEG."))?;
        if jpeg.longest_side > self.side {
            return Err(AppError::invalid("Fotka má příliš velké rozměry."));
        }
        Ok(jpeg.bytes)
    }
}

struct Jpeg {
    bytes: Vec<u8>,
    longest_side: u16,
}

/// Copies a JPEG without comments, application data (Exif, GPS, XMP) and
/// anything after its end. `None` when it is not a whole JPEG.
fn strip(source: &[u8]) -> Option<Jpeg> {
    let mut out = Vec::with_capacity(source.len());
    let mut rest = source.strip_prefix(&[0xff, 0xd8])?;
    out.extend([0xff, 0xd8]);
    let mut longest_side = 0;
    let mut scans = 0;
    loop {
        // A marker may have any number of 0xff before it.
        rest = rest.strip_prefix(&[0xff])?;
        while let Some(shorter) = rest.strip_prefix(&[0xff]) {
            rest = shorter;
        }
        let (&marker, after) = rest.split_first()?;
        if marker == 0xd9 {
            out.extend([0xff, marker]);
            break;
        }
        // Markers without a content do not belong between segments.
        if matches!(marker, 0x00..=0x01 | 0xd0..=0xd8) {
            return None;
        }
        let length = usize::from(u16::from_be_bytes(*after.first_chunk()?));
        let (segment, after) = after.split_at_checked(length)?;
        let content = segment.get(2..)?;
        let keep = match marker {
            0xe0 => content.starts_with(b"JFIF\0"),
            // How the colours are coded.
            0xee => content.starts_with(b"Adobe"),
            0xe1..=0xef | 0xfe => false,
            _ => true,
        };
        if keep {
            out.extend([0xff, marker]);
            out.extend(segment);
        }
        // Start of a frame: precision, height, width.
        if matches!(marker, 0xc0..=0xc3 | 0xc5..=0xc7 | 0xc9..=0xcb | 0xcd..=0xcf) {
            let height = u16::from_be_bytes(*content.get(1..)?.first_chunk()?);
            let width = u16::from_be_bytes(*content.get(3..)?.first_chunk()?);
            if height == 0 || width == 0 {
                return None;
            }
            longest_side = longest_side.max(height).max(width);
        }
        rest = after;
        if marker == 0xda {
            scans += 1;
            let end = scan_length(rest)?;
            let (scan, after) = rest.split_at(end);
            out.extend(scan);
            rest = after;
        }
    }
    (scans > 0 && longest_side > 0).then_some(Jpeg {
        bytes: out,
        longest_side,
    })
}

/// Compressed data go on to the first marker that is neither a restart nor
/// an escaped 0xff.
fn scan_length(data: &[u8]) -> Option<usize> {
    data.windows(2)
        .position(|pair| pair[0] == 0xff && !matches!(pair[1], 0x00 | 0xd0..=0xd7 | 0xff))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn segment(marker: u8, content: &[u8]) -> Vec<u8> {
        let length = u16::try_from(content.len() + 2).expect("short");
        [&[0xff, marker], &length.to_be_bytes()[..], content].concat()
    }

    fn jpeg(side: u16, extra: &[Vec<u8>]) -> Vec<u8> {
        let [high, low] = side.to_be_bytes();
        [
            vec![0xff, 0xd8],
            segment(0xe0, b"JFIF\0rest"),
            extra.concat(),
            segment(0xc0, &[8, 0, 9, high, low, 1, 1, 0x11, 0]),
            segment(0xda, &[1, 1, 0, 0, 63, 0]),
            vec![1, 2, 0xff, 0x00, 3, 0xff, 0xd0, 4],
            vec![0xff, 0xd9],
        ]
        .concat()
    }

    #[test]
    fn metadata_goes_and_the_picture_stays() {
        let private = [
            segment(0xe1, b"Exif\0\0 GPS 50.1 N"),
            segment(0xe0, b"JFXX\0thumbnail"),
            segment(0xfe, b"a comment"),
            segment(0xed, b"Photoshop"),
        ];
        let mut upload = jpeg(16, &private);
        upload.extend(b"a video after the end");
        let clean = strip(&upload).expect("a JPEG");
        assert_eq!(clean.bytes, jpeg(16, &[]));
        assert_eq!(clean.longest_side, 16);
    }

    #[test]
    fn broken_files_are_refused() {
        let whole = jpeg(16, &[]);
        for end in 0..whole.len() {
            assert!(strip(&whole[..end]).is_none(), "{end} bytes");
        }
        assert!(strip(b"\x89PNG\r\n\x1a\n").is_none());
        assert!(strip(&[0xff, 0xd8, 0xff, 0xd9]).is_none());
        assert!(strip(&[0xff, 0xd8, 0xff, 0xe1, 0, 0, 0xff, 0xd9]).is_none());
    }

    #[test]
    fn sizes_have_limits() {
        let (small, large) = (jpeg(480, &[]), jpeg(1600, &[]));
        let upload = [small.clone(), large].concat();
        assert!(Photo::from_upload(&upload, small.len()).is_ok());
        assert!(Photo::from_upload(&upload, upload.len() + 1).is_err());
        let wide = [small.clone(), jpeg(1601, &[])].concat();
        assert!(Photo::from_upload(&wide, small.len()).is_err());
        let heavy = segment(0xdb, &vec![0; 60_000]);
        let heavy = [small.clone(), jpeg(16, &vec![heavy; 11])].concat();
        assert!(Photo::from_upload(&heavy, small.len()).is_err());
    }
}
