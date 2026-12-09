use std::io::{self, Read, Write};

pub(crate) fn read(input: &mut impl Read, maximum: usize) -> io::Result<(u8, Vec<u8>)> {
    let mut header = [0; 5];
    input.read_exact(&mut header)?;
    let length = u32::from_be_bytes(header[1..].try_into().unwrap()) as usize;
    if length > maximum {
        return Err(io::Error::other("tablet message exceeds limit"));
    }
    let mut data = vec![0; length];
    input.read_exact(&mut data)?;
    Ok((header[0], data))
}

pub(crate) fn write(output: &mut impl Write, kind: u8, data: &[u8]) -> io::Result<()> {
    let length = u32::try_from(data.len()).map_err(io::Error::other)?;
    output.write_all(&[kind])?;
    output.write_all(&length.to_be_bytes())?;
    output.write_all(data)?;
    output.flush()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounded_packets_reject_truncation_and_oversized_lengths() {
        let mut bytes = Vec::new();
        write(&mut bytes, 2, b"sample").unwrap();
        assert_eq!(
            read(&mut bytes.as_slice(), 6).unwrap(),
            (2, b"sample".to_vec())
        );
        assert!(read(&mut bytes.as_slice(), 5).is_err());
        assert!(read(&mut &bytes[..7], 10).is_err());
        assert!(read(&mut &[1, 255, 255, 255, 255][..], 64).is_err());
    }
}
