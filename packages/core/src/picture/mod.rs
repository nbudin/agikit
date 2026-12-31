pub mod decode;
pub mod encode;
mod picture;
pub mod render;

pub use picture::*;

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use bitstream_io::{BigEndian, BitReader, BitWriter};
    use similar_asserts::assert_eq;

    use crate::{
        compression::bitstreams::{DecodeBitstream, EncodeBitstream},
        picture::Picture,
        resources::ResourceType,
        test_data::{kq4demo, uriquest},
    };

    #[test]
    fn loads_the_format_written_by_the_typescript_version() {
        let picture: Picture = serde_json::from_str(
            r#"{"commands": [
                {"type": "ChangePen", "settings": {"splatter": true, "shape": "rectangle", "size": 5}},
                {"type": "DrawXCorner", "startPosition": {"x": 1, "y": 2},
                 "steps": [{"axis": "x", "position": 3}, {"axis": "y", "position": 4}]},
                {"type": "RelativeLine", "startPosition": {"x": 10, "y": 20},
                 "relativePoints": [{"x": 3, "y": -2}, {"x": -7, "y": 7}]}
            ]}"#,
        )
        .unwrap();

        let mut encoded = vec![];
        picture
            .encode_bitstream(&mut BitWriter::endian(&mut encoded, BigEndian), false)
            .unwrap();

        assert_eq!(
            encoded,
            vec![0xf9, 0x35, 0xf5, 1, 2, 3, 4, 0xf7, 10, 20, 0x3a, 0xf7, 0xff]
        );

        // and the current format still loads
        let reloaded: Picture =
            serde_json::from_str(&serde_json::to_string(&picture).unwrap()).unwrap();
        let mut reencoded = vec![];
        reloaded
            .encode_bitstream(&mut BitWriter::endian(&mut reencoded, BigEndian), false)
            .unwrap();
        assert_eq!(reencoded, encoded);
    }

    #[test]
    fn rejects_out_of_range_values() {
        for command in [
            r#"{"type": "ChangePen", "settings": {"splatter": false, "shape": "circle", "size": 8}}"#,
            r#"{"type": "RelativeLine", "startPosition": {"x": 0, "y": 0}, "relativePoints": [{"x": 8, "y": 0}]}"#,
        ] {
            let json = format!(r#"{{"commands": [{command}]}}"#);
            assert!(serde_json::from_str::<Picture>(&json).is_err(), "{json}");
        }
    }

    #[test]
    fn reads_binary_and_json_sources() {
        // the two AGI versions store color numbers differently
        for (compress_color_numbers, binary) in [
            (false, vec![0xf0, 0x04, 0xf6, 10, 20, 30, 40, 0xff]),
            (true, vec![0xf0, 0x4f, 0x60, 0xa1, 0x41, 0xe2, 0x8f, 0xf0]),
        ] {
            let picture = Picture::from_source(&binary, compress_color_numbers).unwrap();
            let json = serde_json::to_vec(&picture).unwrap();

            for source in [&binary, &json] {
                let mut encoded = vec![];
                Picture::from_source(source, compress_color_numbers)
                    .unwrap()
                    .encode_bitstream(
                        &mut BitWriter::endian(&mut encoded, BigEndian),
                        compress_color_numbers,
                    )
                    .unwrap();
                assert_eq!(encoded, binary);
            }
        }
    }

    #[test]
    fn rejects_a_truncated_binary_source() {
        assert!(Picture::from_source(&[0xf0], false).is_err());
    }

    #[test]
    fn smoke_test_agiv2() {
        let pic_data = uriquest()
            .read_resource_data(ResourceType::PIC, 10)
            .unwrap();
        let mut cursor = Cursor::new(&pic_data.data);
        let pic = Picture::decode_bitstream(
            &mut BitReader::endian(&mut cursor, BigEndian),
            pic_data.is_compressed_pic,
        )
        .unwrap();

        let mut reencoded_data: Vec<u8> = vec![];
        let mut cursor = Cursor::new(&mut reencoded_data);
        pic.encode_bitstream(
            &mut BitWriter::endian(&mut cursor, BigEndian),
            pic_data.is_compressed_pic,
        )
        .unwrap();

        assert_eq!(pic_data.data, reencoded_data);
    }

    #[test]
    fn smoke_test_agiv3() {
        let pic_data = kq4demo().read_resource_data(ResourceType::PIC, 1).unwrap();
        let mut cursor = Cursor::new(&pic_data.data);
        let pic = Picture::decode_bitstream(
            &mut BitReader::endian(&mut cursor, BigEndian),
            pic_data.is_compressed_pic,
        )
        .unwrap();

        let mut reencoded_data: Vec<u8> = vec![];
        let mut cursor = Cursor::new(&mut reencoded_data);
        pic.encode_bitstream(
            &mut BitWriter::endian(&mut cursor, BigEndian),
            pic_data.is_compressed_pic,
        )
        .unwrap();

        assert_eq!(pic_data.data, reencoded_data);
    }
}
