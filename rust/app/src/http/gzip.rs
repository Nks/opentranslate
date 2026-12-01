pub(crate) fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFF_u32;
    for byte in data {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = if crc & 1 == 1 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

pub(crate) fn gzip_stored(payload: &[u8]) -> Vec<u8> {
    let mut out: Vec<u8> = vec![0x1F, 0x8B, 0x08, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xFF];
    if payload.is_empty() {
        out.extend_from_slice(&[0x01, 0x00, 0x00, 0xFF, 0xFF]);
    } else {
        let mut blocks = payload.chunks(65_535).peekable();
        while let Some(block) = blocks.next() {
            let length = u16::try_from(block.len()).unwrap();
            let final_block = u8::from(blocks.peek().is_none());
            out.push(final_block);
            out.extend_from_slice(&length.to_le_bytes());
            out.extend_from_slice(&(!length).to_le_bytes());
            out.extend_from_slice(block);
        }
    }
    out.extend_from_slice(&crc32(payload).to_le_bytes());
    let isize = u32::try_from(payload.len()).unwrap();
    out.extend_from_slice(&isize.to_le_bytes());
    out
}

#[cfg(test)]
mod tests {
    use super::{crc32, gzip_stored};

    #[test]
    fn crc32_matches_known_vectors() {
        assert_eq!(crc32(b""), 0x0000_0000);
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
    }

    #[test]
    fn gzip_stored_frames_payload_with_checksum() {
        let payload = b"{\"ok\":true}".to_vec();
        let compressed = gzip_stored(&payload);
        assert_eq!(&compressed[0..3], &[0x1F, 0x8B, 0x08]);
        assert_eq!(compressed[10], 0x01);
        let tail = &compressed[compressed.len() - 8..];
        assert_eq!(&tail[0..4], crc32(&payload).to_le_bytes());
        assert_eq!(
            &tail[4..8],
            u32::try_from(payload.len()).unwrap().to_le_bytes()
        );
    }
}
