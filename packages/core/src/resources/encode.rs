use std::{
    fmt::{Debug, Display},
    io::Cursor,
};

use crate::{
    compression::lzw::{CompressionError, agi_lzw_compress},
    data_encoding::WriteHeterogeneousData,
    logic::LogicProgram,
    logic::encode::AssemblyError,
    resources::{
        ResourceType,
        pack::PackingError,
        resource_collection::{AGIV3ResourceVolNumberWithPicFlag, RESOURCE_SIGNATURE},
    },
};

#[derive(Debug)]
pub enum EncodingError {
    InvalidOptions(String),
    UnencodableData(String),
    IoError(std::io::Error),
    AssemblyError(AssemblyError),
    CompressionError(CompressionError),
    PackingError(PackingError),
}

impl From<std::io::Error> for EncodingError {
    fn from(error: std::io::Error) -> Self {
        EncodingError::IoError(error)
    }
}

impl From<AssemblyError> for EncodingError {
    fn from(error: AssemblyError) -> Self {
        EncodingError::AssemblyError(error)
    }
}

impl From<CompressionError> for EncodingError {
    fn from(error: CompressionError) -> Self {
        EncodingError::CompressionError(error)
    }
}

impl From<PackingError> for EncodingError {
    fn from(error: PackingError) -> Self {
        EncodingError::PackingError(error)
    }
}

impl Display for EncodingError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            EncodingError::InvalidOptions(msg) => write!(f, "Invalid options: {}", msg),
            EncodingError::UnencodableData(msg) => write!(f, "Unencodable data: {}", msg),
            EncodingError::IoError(err) => Display::fmt(err, f),
            EncodingError::AssemblyError(err) => Display::fmt(err, f),
            EncodingError::CompressionError(err) => Display::fmt(err, f),
            EncodingError::PackingError(err) => Display::fmt(err, f),
        }
    }
}

pub trait Encode<'opt> {
    type Options: 'opt;

    fn encode<Out: WriteHeterogeneousData>(
        &self,
        out: Out,
        options: Self::Options,
    ) -> Result<(), EncodingError>;
    fn encode_to_vec(&self, options: Self::Options) -> Result<Vec<u8>, EncodingError> {
        let mut data = Vec::new();
        let cursor = Cursor::new(&mut data);
        self.encode(cursor, options)?;
        Ok(data)
    }
}

pub fn write_v2_resource<Out: WriteHeterogeneousData>(
    mut out: Out,
    volume_number: u8,
    data: &[u8],
) -> Result<(), EncodingError> {
    out.write_u16_be(RESOURCE_SIGNATURE)?;
    out.write_u8(volume_number)?;
    out.write_u16_le(data.len() as u16)?;
    out.write(data)?;

    Ok(())
}

/// Writes an AGI3 resource, compressing it if that saves space. Returns whether it was compressed.
pub fn write_v3_resource<Out: WriteHeterogeneousData>(
    mut out: Out,
    volume_number: u8,
    resource_type: ResourceType,
    data: &[u8],
) -> Result<bool, EncodingError> {
    let compressed_data = if resource_type != ResourceType::PIC {
        Some(agi_lzw_compress(data)?).filter(|compressed| compressed.len() < data.len())
    } else {
        None
    };
    let data_to_store = compressed_data.as_deref().unwrap_or(data);

    write_v3_entry(out, volume_number, resource_type, data.len(), data_to_store)?;

    Ok(compressed_data.is_some())
}

/// Writes an AGI3 volume entry, storing the data exactly as given
fn write_v3_entry<Out: WriteHeterogeneousData>(
    mut out: Out,
    volume_number: u8,
    resource_type: ResourceType,
    uncompressed_length: usize,
    stored_data: &[u8],
) -> Result<(), EncodingError> {
    out.write_u16_be(RESOURCE_SIGNATURE)?;
    out.write_u8(
        AGIV3ResourceVolNumberWithPicFlag::new()
            .with_is_compressed_pic(resource_type == ResourceType::PIC)
            .with_volume_number(volume_number)
            .into_bits(),
    )?;
    out.write_u16_le(uncompressed_length as u16)?;
    out.write_u16_le(stored_data.len() as u16)?;
    out.write(stored_data)?;

    Ok(())
}

/// Encodes an AGI3 logic resource. Messages are encrypted only if the resource is stored
/// uncompressed.
pub fn encode_v3_logic_resource(
    logic_program: &LogicProgram,
    volume_number: u8,
) -> Result<Vec<u8>, EncodingError> {
    let mut data = Vec::new();
    if !logic_program.encode_v3_resource(Cursor::new(&mut data), volume_number, false)? {
        // Store the encrypted version without trying to compress it: the decoder would take a
        // compressed resource's messages to be unencrypted
        data.clear();
        let encrypted = logic_program.encode_to_vec(true)?;
        write_v3_entry(
            Cursor::new(&mut data),
            volume_number,
            ResourceType::LOGIC,
            encrypted.len(),
            &encrypted,
        )?;
    }

    Ok(data)
}

pub trait EncodeResource<'encopt>: Encode<'encopt> {
    fn resource_type(&self) -> ResourceType;

    fn encode_v2_resource<Out: WriteHeterogeneousData>(
        &self,
        out: Out,
        volume_number: u8,
        options: <Self as Encode<'encopt>>::Options,
    ) -> Result<(), EncodingError> {
        write_v2_resource(out, volume_number, &self.encode_to_vec(options)?)
    }

    fn encode_v3_resource<Out: WriteHeterogeneousData>(
        &self,
        out: Out,
        volume_number: u8,
        options: <Self as Encode<'encopt>>::Options,
    ) -> Result<bool, EncodingError> {
        write_v3_resource(
            out,
            volume_number,
            self.resource_type(),
            &self.encode_to_vec(options)?,
        )
    }
}

#[cfg(feature = "js")]
mod js {
    use std::io::{Cursor, Write};

    use serde::{Deserialize, Serialize};
    use tsify::Tsify;
    use wasm_bindgen::{JsValue, prelude::wasm_bindgen};

    use crate::{
        logic::LogicProgram,
        picture::Picture,
        resources::{
            ResourceType,
            encode::{EncodeResource, encode_v3_logic_resource},
            pack::EncodedResource,
        },
        sound::ibm_pcjr::sound::IBMPCjrSound,
        views::AGIView,
    };

    #[derive(Debug, Clone, Serialize, Deserialize, Tsify)]
    #[tsify(into_wasm_abi, from_wasm_abi)]
    pub enum JsResource {
        Logic(LogicProgram),
        Picture(Picture),
        IBMPCJrSound(IBMPCjrSound),
        View(AGIView),
    }

    impl JsResource {
        pub fn resource_type(&self) -> ResourceType {
            match self {
                JsResource::Logic(_) => ResourceType::LOGIC,
                JsResource::Picture(_) => ResourceType::PIC,
                JsResource::IBMPCJrSound(_) => ResourceType::SOUND,
                JsResource::View(_) => ResourceType::VIEW,
            }
        }
    }

    #[wasm_bindgen(js_name = "encodeV2Resource")]
    pub fn js_encode_v2_resource(
        volume_number: u8,
        resource_number: u8,
        resource: JsResource,
    ) -> Result<EncodedResource, JsValue> {
        let mut buf: Vec<u8> = vec![];
        let out = Cursor::new(&mut buf);
        let resource_type = match &resource {
            JsResource::Logic(logic_program) => {
                logic_program.encode_v2_resource(out, volume_number, true)
            }
            JsResource::Picture(picture) => picture.encode_v2_resource(out, volume_number, false),
            JsResource::IBMPCJrSound(ibmpcjr_sound) => {
                ibmpcjr_sound.encode_v2_resource(out, volume_number, ())
            }
            JsResource::View(view) => view.encode_v2_resource(out, volume_number, ()),
        }
        .map(|_| resource.resource_type())
        .map_err(|err| JsValue::from_str(format!("{}", err).as_str()))?;

        Ok(EncodedResource {
            resource_type: resource_type,
            resource_number,
            data: buf,
        })
    }

    #[wasm_bindgen(js_name = "encodeV3Resource")]
    pub fn js_encode_v3_resource(
        volume_number: u8,
        resource_number: u8,
        resource: JsResource,
    ) -> Result<EncodedResource, JsValue> {
        let mut buf: Vec<u8> = vec![];
        let mut out = Cursor::new(&mut buf);
        let resource_type = match &resource {
            JsResource::Logic(logic_program) => {
                encode_v3_logic_resource(logic_program, volume_number)
                    .and_then(|data| out.write_all(&data).map_err(|err| err.into()))
                    .map(|_| false)
            }
            JsResource::Picture(picture) => picture.encode_v3_resource(out, volume_number, true),
            JsResource::IBMPCJrSound(ibmpcjr_sound) => {
                ibmpcjr_sound.encode_v3_resource(out, volume_number, ())
            }
            JsResource::View(view) => view.encode_v3_resource(out, volume_number, ()),
        }
        .map(|_| resource.resource_type())
        .map_err(|err| JsValue::from_str(format!("{}", err).as_str()))?;

        Ok(EncodedResource {
            resource_type: resource_type,
            resource_number,
            data: buf,
        })
    }
}
