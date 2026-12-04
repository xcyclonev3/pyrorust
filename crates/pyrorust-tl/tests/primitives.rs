//! TL primitives (port of pyrofork tests/test_tl_primitives.py, in Rust terms).
//!
//! pyrofork reads short data leniently (an int from 1 byte, bytes cut short);
//! pyrorust rejects it with UnexpectedEof instead (PORTING.md decisions log).

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use pyrorust_tl::{Deserializable, DeserializeError, Reader, Serializable, MAX_DEPTH};

fn read<T: Deserializable>(data: &[u8]) -> Result<(T, usize), DeserializeError> {
    let mut reader = Reader::new(data);
    let value = T::deserialize(&mut reader)?;
    Ok((value, reader.position()))
}

#[test]
fn ints_are_little_endian() {
    assert_eq!(read::<i32>(b"\xff\xff\xff\xff"), Ok((-1, 4)));
    assert_eq!(read::<u32>(b"\xff\xff\xff\xff"), Ok((u32::MAX, 4)));
    assert_eq!(read::<i64>(&[0xff; 8]), Ok((-1, 8)));
    assert_eq!(read::<i32>(&[1, 0, 0, 0]), Ok((1, 4)));
    assert_eq!(7i32.to_bytes(), vec![7, 0, 0, 0]);
    assert_eq!(
        (-2i64).to_bytes(),
        vec![0xfe, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff]
    );
    assert_eq!(1.5f64.to_bytes(), 1.5f64.to_le_bytes().to_vec());
}

#[test]
fn short_data_is_an_error_not_a_guess() {
    assert_eq!(read::<i32>(b""), Err(DeserializeError::UnexpectedEof));
    assert_eq!(read::<i32>(b"\x01"), Err(DeserializeError::UnexpectedEof));
    assert_eq!(read::<i64>(b"\x01"), Err(DeserializeError::UnexpectedEof));
    assert_eq!(read::<Vec<u8>>(b""), Err(DeserializeError::UnexpectedEof));
    assert_eq!(
        read::<Vec<u8>>(b"\x02a"),
        Err(DeserializeError::UnexpectedEof)
    );
    assert_eq!(read::<Vec<i32>>(b""), Err(DeserializeError::UnexpectedEof));
}

#[test]
fn bytes_short_and_long_forms_with_padding() {
    assert_eq!(read::<Vec<u8>>(b"\x02ab\x00"), Ok((b"ab".to_vec(), 4)));
    assert_eq!(
        read::<Vec<u8>>(b"\xfe\x01\x00\x00a\x00\x00\x00"),
        Ok((b"a".to_vec(), 8))
    );
    assert_eq!(b"ab".to_vec().to_bytes(), b"\x02ab\x00");
    assert_eq!(Vec::<u8>::new().to_bytes(), b"\x00\x00\x00\x00");
    for len in [0usize, 1, 3, 4, 253, 254, 255, 256, 1000, 70000] {
        let data: Vec<u8> = (0..len).map(|i| i as u8).collect();
        let encoded = data.to_bytes();
        assert_eq!(encoded.len() % 4, 0, "len {len}");
        assert_eq!(
            read::<Vec<u8>>(&encoded),
            Ok((data, encoded.len())),
            "len {len}"
        );
    }
}

#[test]
fn strings_replace_invalid_utf8_like_pyrofork() {
    assert_eq!(
        read::<String>(b"\x02\xff\xfe\x00"),
        Ok(("\u{fffd}\u{fffd}".to_string(), 4))
    );
    let encoded = "héllo".to_string().to_bytes();
    assert_eq!(read::<String>(&encoded).unwrap().0, "héllo");
}

#[test]
fn bool_accepts_only_its_two_constructors() {
    assert_eq!(true.to_bytes(), 0x997275b5u32.to_le_bytes());
    assert_eq!(false.to_bytes(), 0xbc799737u32.to_le_bytes());
    assert_eq!(read::<bool>(&0x997275b5u32.to_le_bytes()), Ok((true, 4)));
    assert_eq!(read::<bool>(&0xbc799737u32.to_le_bytes()), Ok((false, 4)));
    assert_eq!(
        read::<bool>(&[1, 0, 0, 0]),
        Err(DeserializeError::UnexpectedConstructor { id: 1 })
    );
}

#[test]
fn vectors_are_boxed_and_typed() {
    let ints = vec![1i32, 2, 3];
    let encoded = ints.to_bytes();
    assert_eq!(&encoded[..4], &0x1cb5c415u32.to_le_bytes());
    assert_eq!(read::<Vec<i32>>(&encoded), Ok((ints, 20)));
    // Three-letter strings are 4 bytes each, like ints: typed reading tells them apart.
    let strings = vec!["USD".to_string(), "EUR".to_string()];
    assert_eq!(read::<Vec<String>>(&strings.to_bytes()).unwrap().0, strings);
}

#[test]
fn an_empty_vector_stops_right_after_its_count() {
    let mut data = Vec::<i64>::new().to_bytes();
    data.extend_from_slice(b"rest");
    let mut reader = Reader::new(&data);
    assert_eq!(Vec::<i64>::deserialize(&mut reader), Ok(vec![]));
    assert_eq!(reader.remaining(), b"rest");
}

#[test]
fn hostile_vector_counts_fail_without_allocating() {
    let mut negative = 0x1cb5c415u32.to_le_bytes().to_vec();
    negative.extend_from_slice(&(-1i32).to_le_bytes());
    assert_eq!(
        read::<Vec<i32>>(&negative),
        Err(DeserializeError::InvalidLength { len: -1 })
    );

    let mut huge = 0x1cb5c415u32.to_le_bytes().to_vec();
    huge.extend_from_slice(&i32::MAX.to_le_bytes());
    assert_eq!(
        read::<Vec<i64>>(&huge),
        Err(DeserializeError::UnexpectedEof)
    );
}

#[test]
fn nesting_is_limited() {
    let mut reader = Reader::new(&[]);
    fn dive(reader: &mut Reader<'_>, left: u32) -> Result<(), DeserializeError> {
        if left == 0 {
            return Ok(());
        }
        reader.nested(|r| dive(r, left - 1))
    }
    assert_eq!(dive(&mut reader, MAX_DEPTH), Ok(()));
    assert_eq!(
        dive(&mut reader, MAX_DEPTH + 1),
        Err(DeserializeError::TooDeep)
    );
}
