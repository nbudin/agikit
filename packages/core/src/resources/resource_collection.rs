use std::io::{Read, Seek, SeekFrom};

use bitfield_struct::bitfield;

use crate::{
    compression::lzw::agi_lzw_decompress,
    data_encoding::ReadHeterogeneousData,
    resources::{
        ResourceNumber, ResourceType,
        decode::DecodingError,
        dirs::{DirEntry, ResourceDirs},
        file_provider::FileProvider,
    },
};

pub struct ResourceReadResult {
    pub data: Vec<u8>,
    pub is_compressed_pic: bool,
    /// Whether the resource was LZW compressed in its volume (`data` is already decompressed)
    pub is_compressed: bool,
}

pub const RESOURCE_SIGNATURE: u16 = 0x1234;

pub fn read_v2_resource<P: FileProvider>(
    file_provider: &P,
    dir_entry: &DirEntry,
) -> Result<ResourceReadResult, DecodingError> {
    let filename = format!("VOL.{}", dir_entry.volume_number);
    let mut file = file_provider.open_file(filename.as_str())?;
    file.seek(SeekFrom::Start(dir_entry.offset as u64))?;

    let signature = file.read_u16_be()?;
    if signature != RESOURCE_SIGNATURE {
        return Err(DecodingError::InvalidResourceSignature(signature));
    }

    let resource_vol_number = file.read_u8()?;
    if resource_vol_number != dir_entry.volume_number {
        return Err(DecodingError::VolumeNumberMismatch {
            expected: dir_entry.volume_number,
            actual: resource_vol_number,
        });
    }

    let length = file.read_u16_le()?;
    let mut data = vec![0; length as usize];
    file.read_exact(&mut data)?;
    Ok(ResourceReadResult {
        data,
        is_compressed_pic: false,
        is_compressed: false,
    })
}

#[bitfield(u8)]
pub struct AGIV3ResourceVolNumberWithPicFlag {
    #[bits(7)]
    pub volume_number: u8,
    pub is_compressed_pic: bool,
}

pub fn read_v3_resource<P: FileProvider>(
    file_provider: &P,
    dir_entry: &DirEntry,
    game_id: &str,
) -> Result<ResourceReadResult, DecodingError> {
    let filename = format!("{}VOL.{}", game_id, dir_entry.volume_number);
    let mut file = file_provider.open_file(filename.as_str())?;
    file.seek(SeekFrom::Start(dir_entry.offset as u64))?;

    let signature = file.read_u16_be()?;
    if signature != RESOURCE_SIGNATURE {
        return Err(DecodingError::InvalidResourceSignature(signature));
    }

    let resource_vol_number_with_pic_flag =
        AGIV3ResourceVolNumberWithPicFlag::from(file.read_u8()?);
    if resource_vol_number_with_pic_flag.volume_number() != dir_entry.volume_number {
        return Err(DecodingError::VolumeNumberMismatch {
            expected: dir_entry.volume_number,
            actual: resource_vol_number_with_pic_flag.volume_number(),
        });
    }

    let uncompressed_length = file.read_u16_le()?;
    let compressed_length = file.read_u16_le()?;

    let mut data = vec![0; compressed_length as usize];
    file.read_exact(&mut data)?;

    if resource_vol_number_with_pic_flag.is_compressed_pic()
        || uncompressed_length == compressed_length
    {
        Ok(ResourceReadResult {
            data,
            is_compressed_pic: resource_vol_number_with_pic_flag.is_compressed_pic(),
            is_compressed: false,
        })
    } else {
        agi_lzw_decompress(&data)
            .map(|data| ResourceReadResult {
                data,
                is_compressed_pic: false,
                is_compressed: true,
            })
            .map_err(|e| e.into())
    }
}

pub enum ResourceCollectionVersionData {
    AGI2,
    AGI3(String),
}

pub struct ResourceCollection<P: FileProvider> {
    pub version_data: ResourceCollectionVersionData,
    pub file_provider: P,
    pub dirs: ResourceDirs,
}

impl<P: FileProvider> ResourceCollection<P> {
    pub fn new(
        version_data: ResourceCollectionVersionData,
        file_provider: P,
        dirs: ResourceDirs,
    ) -> Self {
        Self {
            version_data,
            file_provider,
            dirs,
        }
    }

    pub fn read_resource_data(
        &self,
        resource_type: ResourceType,
        resource_number: ResourceNumber,
    ) -> Result<ResourceReadResult, DecodingError> {
        let Some(entry) = self.dirs.get_entry(resource_type, resource_number) else {
            return Err(DecodingError::ResourceNotFound {
                resource_type,
                resource_number,
            });
        };

        match &self.version_data {
            ResourceCollectionVersionData::AGI2 => read_v2_resource(&self.file_provider, entry),
            ResourceCollectionVersionData::AGI3(game_id) => {
                read_v3_resource(&self.file_provider, entry, game_id)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_data::{kq4demo_resources, uriquest_resources};

    #[test]
    fn test_resource_collection_read_v2() {
        let collection = uriquest_resources();

        let logic0 = collection
            .read_resource_data(ResourceType::LOGIC, 0)
            .expect("Failed to read logic resource 0");
        assert!(
            !logic0.data.is_empty(),
            "Logic resource 0 should not be empty"
        );
    }

    #[test]
    fn test_resource_collection_read_v3() {
        let collection = kq4demo_resources();

        let logic0 = collection
            .read_resource_data(ResourceType::LOGIC, 0)
            .expect("Failed to read logic resource 0");
        assert!(
            !logic0.data.is_empty(),
            "Logic resource 0 should not be empty"
        );
    }
}

#[cfg(feature = "js")]
pub mod js {
    use wasm_bindgen::{JsValue, prelude::wasm_bindgen};

    use crate::{
        buffer::Buffer,
        resources::js_file_provider::{JsFileProvider, JsFileSystem},
        resources::{
            ResourceNumber, ResourceType,
            dirs::DirEntry,
            resource_collection::{read_v2_resource, read_v3_resource},
        },
    };

    #[wasm_bindgen]
    pub struct JSReadResourceResult {
        #[wasm_bindgen(skip)]
        pub resource_type: ResourceType,
        pub number: ResourceNumber,
        #[wasm_bindgen(js_name = "isCompressed")]
        pub is_compressed: bool,
        #[wasm_bindgen(getter_with_clone)]
        pub data: Buffer,
    }

    #[wasm_bindgen]
    impl JSReadResourceResult {
        #[wasm_bindgen(getter, js_name = "type")]
        pub fn resource_type(&self) -> String {
            self.resource_type.as_ref().to_string()
        }
    }

    #[wasm_bindgen(js_name = "readV2Resource")]
    pub fn js_read_v2_resource(
        #[wasm_bindgen(js_name = "fileSystem")] file_system: &JsFileSystem,
        #[wasm_bindgen(js_name = "basePath")] base_path: String,
        #[wasm_bindgen(js_name = "dirEntry")] dir_entry: DirEntry,
    ) -> Result<JSReadResourceResult, JsValue> {
        let data = read_v2_resource(&JsFileProvider::new(file_system, &base_path), &dir_entry)
            .map_err(|e| JsValue::from_str(&e.to_string()))?;
        let is_compressed = data.is_compressed;
        let data_buffer = Buffer::from(data.data);
        Ok(JSReadResourceResult {
            resource_type: dir_entry.resource_type,
            number: dir_entry.resource_number,
            is_compressed,
            data: data_buffer,
        })
    }

    #[wasm_bindgen(js_name = "readV3Resource")]
    pub fn js_read_v3_resource(
        #[wasm_bindgen(js_name = "fileSystem")] file_system: &JsFileSystem,
        #[wasm_bindgen(js_name = "basePath")] base_path: String,
        #[wasm_bindgen(js_name = "dirEntry")] dir_entry: DirEntry,
        #[wasm_bindgen(js_name = "gameId")] game_id: String,
    ) -> Result<JSReadResourceResult, JsValue> {
        let data = read_v3_resource(
            &JsFileProvider::new(file_system, &base_path),
            &dir_entry,
            &game_id,
        )
        .map_err(|e| JsValue::from_str(&e.to_string()))?;
        let is_compressed = data.is_compressed;
        let data_buffer = Buffer::from(data.data);
        Ok(JSReadResourceResult {
            resource_type: dir_entry.resource_type,
            number: dir_entry.resource_number,
            is_compressed,
            data: data_buffer,
        })
    }
}
