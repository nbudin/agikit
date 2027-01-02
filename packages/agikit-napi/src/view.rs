//! View resources, as the plain objects that the TypeScript version of agikit used.

use std::io::Cursor;

use agikit_core::{
    color_palettes::ColorPalette,
    resources::{decode::Decode, encode::Encode},
    views::{
        AGIView, ViewLoop,
        cel::{MirroredViewCelData, NonMirroredViewCelData, ViewCel, ViewCelData, render_view_cel},
    },
};
use napi::bindgen_prelude::Uint8Array;
use napi_derive::napi;

#[napi(object, js_name = "RawViewCel")]
pub struct JsViewCel {
    pub cel_number: u8,
    pub width: u8,
    pub height: u8,
    pub transparent_color: u8,
    pub mirrored: bool,
    /// Only for mirrored cels
    pub mirrored_from_loop_number: Option<u8>,
    /// One color number per pixel; only for cels that are not mirrored
    pub buffer: Option<Uint8Array>,
}

#[napi(object, js_name = "RawViewLoop")]
pub struct JsViewLoop {
    pub loop_number: u8,
    pub cels: Vec<JsViewCel>,
}

#[napi(object, js_name = "RawView")]
pub struct JsView {
    pub loops: Vec<JsViewLoop>,
    pub description: Option<String>,
}

impl From<ViewCel> for JsViewCel {
    fn from(cel: ViewCel) -> Self {
        let mirrored_from_loop_number = cel.mirrored_from_loop_number();
        JsViewCel {
            cel_number: cel.cel_number,
            width: cel.width,
            height: cel.height,
            transparent_color: cel.transparent_color,
            mirrored: cel.is_mirrored(),
            mirrored_from_loop_number,
            buffer: match cel.data {
                ViewCelData::NonMirrored(data) => Some(data.data.into()),
                ViewCelData::Mirrored(_) => None,
            },
        }
    }
}

impl TryFrom<JsViewCel> for ViewCel {
    type Error = napi::Error;

    fn try_from(cel: JsViewCel) -> napi::Result<Self> {
        let invalid =
            |problem: &str| napi::Error::from_reason(format!("Cel {} {problem}", cel.cel_number));
        let data = if cel.mirrored {
            let loop_number = cel
                .mirrored_from_loop_number
                .ok_or_else(|| invalid("is mirrored, but not from any loop"))?;
            ViewCelData::Mirrored(MirroredViewCelData { loop_number })
        } else {
            let pixels = cel
                .buffer
                .as_ref()
                .ok_or_else(|| invalid("has no pixels"))?;
            if pixels.len() != usize::from(cel.width) * usize::from(cel.height) {
                return Err(invalid("has the wrong number of pixels for its size"));
            }
            ViewCelData::NonMirrored(NonMirroredViewCelData {
                data: pixels.to_vec(),
            })
        };

        Ok(ViewCel {
            cel_number: cel.cel_number,
            width: cel.width,
            height: cel.height,
            transparent_color: cel.transparent_color,
            data,
        })
    }
}

#[napi(js_name = "readViewResource", catch_unwind)]
pub fn js_read_view_resource(data: Uint8Array) -> napi::Result<JsView> {
    let view = AGIView::decode(&mut Cursor::new(data.to_vec()), ())
        .map_err(|error| napi::Error::from_reason(error.to_string()))?;

    Ok(JsView {
        description: view.description,
        loops: view
            .loops
            .into_iter()
            .map(|view_loop| JsViewLoop {
                loop_number: view_loop.loop_number,
                cels: view_loop.cels.into_iter().map(JsViewCel::from).collect(),
            })
            .collect(),
    })
}

#[napi(js_name = "buildView", catch_unwind)]
pub fn js_build_view(view: JsView) -> napi::Result<Uint8Array> {
    let view = AGIView {
        description: view.description,
        loops: view
            .loops
            .into_iter()
            .map(|view_loop| {
                Ok(ViewLoop {
                    loop_number: view_loop.loop_number,
                    cels: view_loop
                        .cels
                        .into_iter()
                        .map(ViewCel::try_from)
                        .collect::<napi::Result<_>>()?,
                })
            })
            .collect::<napi::Result<_>>()?,
    };

    view.encode_to_vec(())
        .map(Uint8Array::from)
        .map_err(|error| napi::Error::from_reason(error.to_string()))
}

/// Renders color numbers to RGBA, leaving the transparent color clear
#[napi(js_name = "renderViewCel", catch_unwind)]
pub fn js_render_view_cel(
    buffer: Uint8Array,
    transparent_color: u8,
    colors: Vec<Vec<u8>>,
) -> napi::Result<Uint8Array> {
    let colors = colors
        .into_iter()
        .map(<[u8; 4]>::try_from)
        .collect::<Result<Vec<_>, _>>()
        .ok()
        .and_then(|colors| <[[u8; 4]; 16]>::try_from(colors).ok())
        .ok_or_else(|| napi::Error::from_reason("A palette has 16 colors of 4 bytes each"))?;
    let palette = ColorPalette {
        name: String::new(),
        colors,
    };
    if buffer
        .iter()
        .any(|color| usize::from(*color) >= palette.colors.len())
    {
        return Err(napi::Error::from_reason("Color numbers go up to 15"));
    }

    Ok(render_view_cel(buffer.iter().copied(), transparent_color, &palette).into())
}
