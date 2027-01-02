use bitfield_struct::bitfield;
use num_enum::{IntoPrimitive, TryFromPrimitive};
use serde::{Deserialize, Deserializer, Serialize, de::Error as _};
use strum_macros::AsRefStr;
#[cfg(feature = "js")]
use tsify::Tsify;
#[cfg(feature = "js")]
use wasm_bindgen::prelude::wasm_bindgen;

#[cfg_attr(feature = "js", wasm_bindgen)]
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PictureCoordinate {
    pub x: u8,
    pub y: u8,
}

#[cfg_attr(feature = "js", wasm_bindgen)]
#[derive(Copy, Clone, Debug, Serialize, Deserialize)]
pub enum PictureCornerStepAxis {
    #[serde(alias = "x")]
    X,
    #[serde(alias = "y")]
    Y,
}

#[cfg_attr(feature = "js", wasm_bindgen)]
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PictureCornerStep {
    pub axis: PictureCornerStepAxis,
    pub position: u8,
}

#[cfg_attr(feature = "js", wasm_bindgen)]
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PictureRelativeLineDisplacement {
    #[cfg_attr(feature = "js", wasm_bindgen(js_name = "xDisplacement"))]
    pub x_displacement: u8,
    #[cfg_attr(feature = "js", wasm_bindgen(js_name = "yDisplacement"))]
    pub y_displacement: u8,
}

#[derive(Clone, Debug, Copy, Serialize, Deserialize)]
#[cfg_attr(feature = "js", derive(Tsify))]
#[cfg_attr(feature = "js", tsify(into_wasm_abi, from_wasm_abi))]
#[serde(rename_all = "camelCase")]
pub enum PicturePenShape {
    Rectangle = 1,
    Circle = 0,
}

impl PicturePenShape {
    const fn into_bits(self) -> u8 {
        self as _
    }
    const fn from_bits(value: u8) -> Self {
        match value {
            0 => Self::Circle,
            _ => Self::Rectangle,
        }
    }
}

#[bitfield(u8)]
#[derive(Serialize)]
#[cfg_attr(feature = "js", wasm_bindgen)]
pub struct PicturePenSettings {
    #[bits(3)]
    pub size: u8,
    pub _unused: bool,
    #[bits(1)]
    pub shape: PicturePenShape,
    pub splatter: bool,
    #[bits(2)]
    pub _unused2: u8,
}

/// Pen settings as a packed byte, or as the object written by the TypeScript version of agikit
#[derive(Deserialize)]
#[serde(untagged)]
enum PicturePenSettingsRepr {
    Packed(u8),
    Fields {
        size: u8,
        shape: PicturePenShape,
        splatter: bool,
    },
}

impl<'de> Deserialize<'de> for PicturePenSettings {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Ok(match PicturePenSettingsRepr::deserialize(deserializer)? {
            PicturePenSettingsRepr::Packed(bits) => Self::from_bits(bits),
            PicturePenSettingsRepr::Fields {
                size,
                shape,
                splatter,
            } => {
                if size > 7 {
                    return Err(D::Error::custom(format!(
                        "Invalid pen size {size} (valid sizes are 0 through 7)"
                    )));
                }

                Self::new()
                    .with_size(size)
                    .with_shape(shape)
                    .with_splatter(splatter)
            }
        })
    }
}

#[cfg(feature = "js")]
#[cfg_attr(feature = "js", wasm_bindgen)]
impl PicturePenSettings {
    #[cfg_attr(feature = "js", wasm_bindgen(getter, js_name = "size"))]
    pub fn js_size(&self) -> u8 {
        self.size()
    }

    #[cfg_attr(feature = "js", wasm_bindgen(getter, js_name = "shape"))]
    pub fn js_shape(&self) -> PicturePenShape {
        self.shape()
    }

    #[cfg_attr(feature = "js", wasm_bindgen(getter, js_name = "splatter"))]
    pub fn js_splatter(&self) -> bool {
        self.splatter()
    }
}

#[cfg_attr(feature = "js", wasm_bindgen)]
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PicturePenPlotPoint {
    #[cfg_attr(feature = "js", wasm_bindgen(getter_with_clone))]
    pub position: PictureCoordinate,
    pub texture: Option<u8>,
}

#[cfg_attr(feature = "js", wasm_bindgen(js_name = "PictureCommandOpcodes"))]
#[derive(Clone, Debug, Copy, IntoPrimitive, TryFromPrimitive)]
#[repr(u8)]
pub enum PictureCommandOpcode {
    SetPictureColor = 0xf0,
    DisablePictureDraw = 0xf1,
    SetPriorityColor = 0xf2,
    DisablePriorityDraw = 0xf3,
    DrawYCorner = 0xf4,
    DrawXCorner = 0xf5,
    AbsoluteLine = 0xf6,
    RelativeLine = 0xf7,
    Fill = 0xf8,
    ChangePen = 0xf9,
    PlotWithPen = 0xfa,
    End = 0xff,
}

#[cfg_attr(feature = "js", wasm_bindgen)]
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetPictureColorPictureCommand {
    #[cfg_attr(feature = "js", wasm_bindgen(js_name = "colorNumber"))]
    pub color_number: u8,
}

#[cfg_attr(feature = "js", wasm_bindgen)]
impl SetPictureColorPictureCommand {
    #[cfg_attr(feature = "js", wasm_bindgen(getter))]
    pub fn opcode(&self) -> PictureCommandOpcode {
        PictureCommandOpcode::SetPictureColor
    }
}

#[cfg_attr(feature = "js", wasm_bindgen)]
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DisablePictureDrawPictureCommand;

#[cfg_attr(feature = "js", wasm_bindgen)]
impl DisablePictureDrawPictureCommand {
    #[cfg_attr(feature = "js", wasm_bindgen(getter))]
    pub fn opcode(&self) -> PictureCommandOpcode {
        PictureCommandOpcode::DisablePictureDraw
    }
}

#[cfg_attr(feature = "js", wasm_bindgen)]
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetPriorityColorPictureCommand {
    #[cfg_attr(feature = "js", wasm_bindgen(js_name = "colorNumber"))]
    pub color_number: u8,
}

#[cfg_attr(feature = "js", wasm_bindgen)]
impl SetPriorityColorPictureCommand {
    #[cfg_attr(feature = "js", wasm_bindgen(getter))]
    pub fn opcode(&self) -> PictureCommandOpcode {
        PictureCommandOpcode::SetPriorityColor
    }
}

#[cfg_attr(feature = "js", wasm_bindgen)]
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DisablePriorityDrawPictureCommand;

#[cfg_attr(feature = "js", wasm_bindgen)]
impl DisablePriorityDrawPictureCommand {
    #[cfg_attr(feature = "js", wasm_bindgen(getter))]
    pub fn opcode(&self) -> PictureCommandOpcode {
        PictureCommandOpcode::DisablePriorityDraw
    }
}

#[cfg_attr(feature = "js", wasm_bindgen)]
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DrawYCornerPictureCommand {
    #[cfg_attr(
        feature = "js",
        wasm_bindgen(getter_with_clone, js_name = "startPosition")
    )]
    pub start_position: PictureCoordinate,
    #[cfg_attr(feature = "js", wasm_bindgen(getter_with_clone))]
    pub steps: Vec<PictureCornerStep>,
}

#[cfg_attr(feature = "js", wasm_bindgen)]
impl DrawYCornerPictureCommand {
    #[cfg_attr(feature = "js", wasm_bindgen(getter))]
    pub fn opcode(&self) -> PictureCommandOpcode {
        PictureCommandOpcode::DrawYCorner
    }
}

#[cfg_attr(feature = "js", wasm_bindgen)]
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DrawXCornerPictureCommand {
    #[cfg_attr(
        feature = "js",
        wasm_bindgen(getter_with_clone, js_name = "startPosition")
    )]
    pub start_position: PictureCoordinate,
    #[cfg_attr(feature = "js", wasm_bindgen(getter_with_clone))]
    pub steps: Vec<PictureCornerStep>,
}

#[cfg_attr(feature = "js", wasm_bindgen)]
impl DrawXCornerPictureCommand {
    #[cfg_attr(feature = "js", wasm_bindgen(getter))]
    pub fn opcode(&self) -> PictureCommandOpcode {
        PictureCommandOpcode::DrawXCorner
    }
}

#[cfg_attr(feature = "js", wasm_bindgen)]
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AbsoluteLinePictureCommand {
    #[cfg_attr(feature = "js", wasm_bindgen(getter_with_clone))]
    pub points: Vec<PictureCoordinate>,
}

#[cfg_attr(feature = "js", wasm_bindgen)]
impl AbsoluteLinePictureCommand {
    #[cfg_attr(feature = "js", wasm_bindgen(getter))]
    pub fn opcode(&self) -> PictureCommandOpcode {
        PictureCommandOpcode::AbsoluteLine
    }
}

#[bitfield(u8)]
pub struct SignedDisplacementValue {
    #[bits(3)]
    displacement: u8,
    negative: bool,
    #[bits(4)]
    _padding: u8,
}

impl SignedDisplacementValue {
    pub fn from_value(value: i8) -> SignedDisplacementValue {
        SignedDisplacementValue::new()
            .with_displacement(value.unsigned_abs())
            .with_negative(value < 0)
    }

    pub fn value(&self) -> i8 {
        (self.displacement() as i8) * (if self.negative() { -1 } else { 1 })
    }
}

#[bitfield(u8)]
#[derive(Serialize)]
pub struct RelativeLinePoint {
    #[bits(4)]
    pub y_displacement: SignedDisplacementValue,
    #[bits(4)]
    pub x_displacement: SignedDisplacementValue,
}

/// A point as a packed byte, or as the object written by the TypeScript version of agikit
#[derive(Deserialize)]
#[serde(untagged)]
enum RelativeLinePointRepr {
    Packed(u8),
    Fields { x: i8, y: i8 },
}

impl<'de> Deserialize<'de> for RelativeLinePoint {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Ok(match RelativeLinePointRepr::deserialize(deserializer)? {
            RelativeLinePointRepr::Packed(bits) => Self::from_bits(bits),
            RelativeLinePointRepr::Fields { x, y } => {
                if let Some(value) = [x, y].into_iter().find(|v| !(-7..=7).contains(v)) {
                    return Err(D::Error::custom(format!(
                        "Displacement {value} is out of usable range (which is -7 through 7)"
                    )));
                }

                Self::new()
                    .with_x_displacement(SignedDisplacementValue::from_value(x))
                    .with_y_displacement(SignedDisplacementValue::from_value(y))
            }
        })
    }
}

#[cfg_attr(feature = "js", wasm_bindgen)]
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RelativeLinePictureCommand {
    #[cfg_attr(
        feature = "js",
        wasm_bindgen(getter_with_clone, js_name = "startPosition")
    )]
    pub start_position: PictureCoordinate,
    #[cfg_attr(feature = "js", wasm_bindgen(skip))]
    pub relative_points: Vec<RelativeLinePoint>,
}

#[cfg(feature = "js")]
#[cfg_attr(feature = "js", wasm_bindgen(js_name = "RelativeLinePoint"))]
pub struct JsRelativeLinePoint {
    pub x: i8,
    pub y: i8,
}

#[cfg(feature = "js")]
#[cfg_attr(feature = "js", wasm_bindgen(js_class = "RelativeLinePoint"))]
impl JsRelativeLinePoint {
    #[cfg_attr(feature = "js", wasm_bindgen(constructor))]
    pub fn new(x: i8, y: i8) -> JsRelativeLinePoint {
        JsRelativeLinePoint { x, y }
    }
}

#[cfg_attr(feature = "js", wasm_bindgen)]
impl RelativeLinePictureCommand {
    #[cfg_attr(feature = "js", wasm_bindgen(getter))]
    pub fn opcode(&self) -> PictureCommandOpcode {
        PictureCommandOpcode::RelativeLine
    }

    #[cfg(feature = "js")]
    #[cfg_attr(feature = "js", wasm_bindgen(getter, js_name = "relativePoints"))]
    pub fn js_relative_points(&self) -> Vec<JsRelativeLinePoint> {
        self.relative_points
            .iter()
            .map(|point| JsRelativeLinePoint {
                x: point.x_displacement().value(),
                y: point.y_displacement().value(),
            })
            .collect()
    }
}

#[cfg_attr(feature = "js", wasm_bindgen)]
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FillPictureCommand {
    #[cfg_attr(
        feature = "js",
        wasm_bindgen(getter_with_clone, js_name = "startPositions")
    )]
    pub start_positions: Vec<PictureCoordinate>,
}

#[cfg_attr(feature = "js", wasm_bindgen)]
impl FillPictureCommand {
    #[cfg_attr(feature = "js", wasm_bindgen(getter))]
    pub fn opcode(&self) -> PictureCommandOpcode {
        PictureCommandOpcode::Fill
    }
}

#[cfg_attr(feature = "js", wasm_bindgen)]
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangePenPictureCommand {
    #[cfg_attr(feature = "js", wasm_bindgen(getter_with_clone))]
    pub settings: PicturePenSettings,
}

#[cfg_attr(feature = "js", wasm_bindgen)]
impl ChangePenPictureCommand {
    #[cfg_attr(feature = "js", wasm_bindgen(getter))]
    pub fn opcode(&self) -> PictureCommandOpcode {
        PictureCommandOpcode::ChangePen
    }
}

#[cfg_attr(feature = "js", wasm_bindgen)]
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlotWithPenPictureCommand {
    #[cfg_attr(feature = "js", wasm_bindgen(getter_with_clone))]
    pub points: Vec<PicturePenPlotPoint>,
}

#[cfg_attr(feature = "js", wasm_bindgen)]
impl PlotWithPenPictureCommand {
    #[cfg_attr(feature = "js", wasm_bindgen(getter))]
    pub fn opcode(&self) -> PictureCommandOpcode {
        PictureCommandOpcode::PlotWithPen
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, AsRefStr)]
#[cfg_attr(feature = "js", derive(Tsify))]
#[cfg_attr(feature = "js", tsify(into_wasm_abi, from_wasm_abi))]
#[serde(tag = "type")]
pub enum PictureCommand {
    SetPictureColor(SetPictureColorPictureCommand),
    DisablePictureDraw(DisablePictureDrawPictureCommand),
    SetPriorityColor(SetPriorityColorPictureCommand),
    DisablePriorityDraw(DisablePriorityDrawPictureCommand),
    DrawYCorner(DrawYCornerPictureCommand),
    DrawXCorner(DrawXCornerPictureCommand),
    AbsoluteLine(AbsoluteLinePictureCommand),
    RelativeLine(RelativeLinePictureCommand),
    Fill(FillPictureCommand),
    ChangePen(ChangePenPictureCommand),
    PlotWithPen(PlotWithPenPictureCommand),
    End(EndPictureCommand),
}

#[cfg_attr(feature = "js", wasm_bindgen)]
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EndPictureCommand;

#[cfg_attr(feature = "js", wasm_bindgen)]
impl EndPictureCommand {
    #[cfg_attr(feature = "js", wasm_bindgen(getter))]
    pub fn opcode(&self) -> PictureCommandOpcode {
        PictureCommandOpcode::End
    }
}

impl PictureCommand {
    pub fn opcode(&self) -> PictureCommandOpcode {
        match self {
            PictureCommand::SetPictureColor(set_picture_color_picture_command) => {
                set_picture_color_picture_command.opcode()
            }
            PictureCommand::DisablePictureDraw(disable_picture_draw_picture_command) => {
                disable_picture_draw_picture_command.opcode()
            }
            PictureCommand::SetPriorityColor(set_priority_color_picture_command) => {
                set_priority_color_picture_command.opcode()
            }
            PictureCommand::DisablePriorityDraw(disable_priority_draw_picture_command) => {
                disable_priority_draw_picture_command.opcode()
            }
            PictureCommand::DrawYCorner(draw_ycorner_picture_command) => {
                draw_ycorner_picture_command.opcode()
            }
            PictureCommand::DrawXCorner(draw_xcorner_picture_command) => {
                draw_xcorner_picture_command.opcode()
            }
            PictureCommand::AbsoluteLine(absolute_line_picture_command) => {
                absolute_line_picture_command.opcode()
            }
            PictureCommand::RelativeLine(relative_line_picture_command) => {
                relative_line_picture_command.opcode()
            }
            PictureCommand::Fill(fill_picture_command) => fill_picture_command.opcode(),
            PictureCommand::ChangePen(change_pen_picture_command) => {
                change_pen_picture_command.opcode()
            }
            PictureCommand::PlotWithPen(plot_with_pen_picture_command) => {
                plot_with_pen_picture_command.opcode()
            }
            PictureCommand::End(end_picture_command) => end_picture_command.opcode(),
        }
    }
}

#[cfg_attr(feature = "js", wasm_bindgen)]
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Picture {
    #[cfg_attr(feature = "js", wasm_bindgen(getter_with_clone))]
    pub commands: Vec<PictureCommand>,
}

#[cfg(feature = "js")]
mod js {
    use tsify::serde_wasm_bindgen;
    use wasm_bindgen::{JsValue, prelude::wasm_bindgen};
    use web_sys::js_sys::Object;

    use crate::picture::{
        AbsoluteLinePictureCommand, ChangePenPictureCommand, DisablePictureDrawPictureCommand,
        DisablePriorityDrawPictureCommand, DrawXCornerPictureCommand, DrawYCornerPictureCommand,
        EndPictureCommand, FillPictureCommand, JsRelativeLinePoint, Picture, PictureCommand,
        PictureCoordinate, PictureCornerStep, PictureCornerStepAxis, PicturePenPlotPoint,
        PicturePenSettings, PicturePenShape, PlotWithPenPictureCommand, RelativeLinePictureCommand,
        RelativeLinePoint, SetPictureColorPictureCommand, SetPriorityColorPictureCommand,
        SignedDisplacementValue,
    };

    #[wasm_bindgen(typescript_custom_section)]
    const PICTURE_JSON_TYPES: &'static str = r#"
    export type PictureJSONCommand = Omit<PictureCommand, 'opcode' | 'free'>;
    export type PictureJSON = {
        commands: PictureJSONCommand[];
    };
    export function readPictureJSON(json: PictureJSON): Picture;
    export function buildPictureJSON(picture: Picture): PictureJSON;
    "#;

    #[wasm_bindgen(skip_typescript)]
    pub fn read_picture_json(input: Object) -> Result<Picture, serde_wasm_bindgen::Error> {
        serde_wasm_bindgen::from_value(input.into())
    }

    #[wasm_bindgen(skip_typescript)]
    pub fn build_picture_json(input: Picture) -> Result<JsValue, serde_wasm_bindgen::Error> {
        serde_wasm_bindgen::to_value(&input)
    }

    #[wasm_bindgen]
    impl Picture {
        #[wasm_bindgen(constructor)]
        pub fn new(commands: Vec<PictureCommand>) -> Picture {
            Picture { commands }
        }
    }

    #[wasm_bindgen]
    impl PictureCoordinate {
        #[wasm_bindgen(constructor)]
        pub fn new(x: u8, y: u8) -> PictureCoordinate {
            PictureCoordinate { x, y }
        }
    }

    #[wasm_bindgen]
    impl PictureCornerStep {
        #[wasm_bindgen(constructor)]
        pub fn new(axis: PictureCornerStepAxis, position: u8) -> PictureCornerStep {
            PictureCornerStep { axis, position }
        }
    }

    #[wasm_bindgen]
    impl PicturePenPlotPoint {
        #[wasm_bindgen(constructor)]
        pub fn new(position: PictureCoordinate, texture: Option<u8>) -> PicturePenPlotPoint {
            PicturePenPlotPoint { position, texture }
        }
    }

    #[wasm_bindgen]
    impl PicturePenSettings {
        #[wasm_bindgen(constructor)]
        pub fn js_new(size: u8, shape: PicturePenShape, splatter: bool) -> PicturePenSettings {
            PicturePenSettings::new()
                .with_size(size)
                .with_shape(shape)
                .with_splatter(splatter)
        }
    }

    #[wasm_bindgen]
    impl AbsoluteLinePictureCommand {
        #[wasm_bindgen(constructor)]
        pub fn new(points: Vec<PictureCoordinate>) -> AbsoluteLinePictureCommand {
            AbsoluteLinePictureCommand { points }
        }

        #[wasm_bindgen(js_name = "type", getter, unchecked_return_type = "'AbsoluteLine'")]
        pub fn enum_type(&self) -> String {
            "AbsoluteLine".to_string()
        }

        #[wasm_bindgen(js_name = "toPictureCommand")]
        pub fn to_picture_command(&self) -> PictureCommand {
            PictureCommand::AbsoluteLine(self.clone())
        }
    }

    #[wasm_bindgen]
    impl RelativeLinePictureCommand {
        #[wasm_bindgen(constructor)]
        pub fn new(
            start_position: PictureCoordinate,
            relative_points: Option<Vec<JsRelativeLinePoint>>,
        ) -> RelativeLinePictureCommand {
            let relative_points = relative_points
                .unwrap_or_default()
                .into_iter()
                .map(|p| {
                    RelativeLinePoint::new()
                        .with_x_displacement(SignedDisplacementValue::from_value(p.x))
                        .with_y_displacement(SignedDisplacementValue::from_value(p.y))
                })
                .collect();
            RelativeLinePictureCommand {
                start_position,
                relative_points,
            }
        }

        #[wasm_bindgen(js_name = "type", getter, unchecked_return_type = "'RelativeLine'")]
        pub fn enum_type(&self) -> String {
            "RelativeLine".to_string()
        }

        #[wasm_bindgen(js_name = "toPictureCommand")]
        pub fn to_picture_command(&self) -> PictureCommand {
            PictureCommand::RelativeLine(self.clone())
        }
    }

    #[wasm_bindgen]
    impl DrawXCornerPictureCommand {
        #[wasm_bindgen(constructor)]
        pub fn new(
            start_position: PictureCoordinate,
            steps: Option<Vec<PictureCornerStep>>,
        ) -> DrawXCornerPictureCommand {
            DrawXCornerPictureCommand {
                start_position,
                steps: steps.unwrap_or_default(),
            }
        }

        #[wasm_bindgen(js_name = "type", getter, unchecked_return_type = "'DrawXCorner'")]
        pub fn enum_type(&self) -> String {
            "DrawXCorner".to_string()
        }

        #[wasm_bindgen(js_name = "toPictureCommand")]
        pub fn to_picture_command(&self) -> PictureCommand {
            PictureCommand::DrawXCorner(self.clone())
        }
    }

    #[wasm_bindgen]
    impl DrawYCornerPictureCommand {
        #[wasm_bindgen(constructor)]
        pub fn new(
            start_position: PictureCoordinate,
            steps: Option<Vec<PictureCornerStep>>,
        ) -> DrawYCornerPictureCommand {
            DrawYCornerPictureCommand {
                start_position,
                steps: steps.unwrap_or_default(),
            }
        }

        #[wasm_bindgen(js_name = "type", getter, unchecked_return_type = "'DrawYCorner'")]
        pub fn enum_type(&self) -> String {
            "DrawYCorner".to_string()
        }

        #[wasm_bindgen(js_name = "toPictureCommand")]
        pub fn to_picture_command(&self) -> PictureCommand {
            PictureCommand::DrawYCorner(self.clone())
        }
    }

    #[wasm_bindgen]
    impl FillPictureCommand {
        #[wasm_bindgen(constructor)]
        pub fn new(start_positions: Vec<PictureCoordinate>) -> FillPictureCommand {
            FillPictureCommand { start_positions }
        }

        #[wasm_bindgen(js_name = "type", getter, unchecked_return_type = "'Fill'")]
        pub fn enum_type(&self) -> String {
            "Fill".to_string()
        }

        #[wasm_bindgen(js_name = "toPictureCommand")]
        pub fn to_picture_command(&self) -> PictureCommand {
            PictureCommand::Fill(self.clone())
        }
    }

    #[wasm_bindgen]
    impl PlotWithPenPictureCommand {
        #[wasm_bindgen(constructor)]
        pub fn new(points: Vec<PicturePenPlotPoint>) -> PlotWithPenPictureCommand {
            PlotWithPenPictureCommand { points }
        }

        #[wasm_bindgen(js_name = "type", getter, unchecked_return_type = "'PlotWithPen'")]
        pub fn enum_type(&self) -> String {
            "PlotWithPen".to_string()
        }

        #[wasm_bindgen(js_name = "toPictureCommand")]
        pub fn to_picture_command(&self) -> PictureCommand {
            PictureCommand::PlotWithPen(self.clone())
        }
    }

    #[wasm_bindgen]
    impl DisablePictureDrawPictureCommand {
        #[wasm_bindgen(constructor)]
        pub fn new() -> DisablePictureDrawPictureCommand {
            DisablePictureDrawPictureCommand
        }

        #[wasm_bindgen(
            js_name = "type",
            getter,
            unchecked_return_type = "'DisablePictureDraw'"
        )]
        pub fn enum_type(&self) -> String {
            "DisablePictureDraw".to_string()
        }

        #[wasm_bindgen(js_name = "toPictureCommand")]
        pub fn to_picture_command(&self) -> PictureCommand {
            PictureCommand::DisablePictureDraw(self.clone())
        }
    }

    #[wasm_bindgen]
    impl SetPictureColorPictureCommand {
        #[wasm_bindgen(constructor)]
        pub fn new(color_number: u8) -> SetPictureColorPictureCommand {
            SetPictureColorPictureCommand { color_number }
        }

        #[wasm_bindgen(js_name = "type", getter, unchecked_return_type = "'SetPictureColor'")]
        pub fn enum_type(&self) -> String {
            "SetPictureColor".to_string()
        }

        #[wasm_bindgen(js_name = "toPictureCommand")]
        pub fn to_picture_command(&self) -> PictureCommand {
            PictureCommand::SetPictureColor(self.clone())
        }
    }

    #[wasm_bindgen]
    impl DisablePriorityDrawPictureCommand {
        #[wasm_bindgen(constructor)]
        pub fn new() -> DisablePriorityDrawPictureCommand {
            DisablePriorityDrawPictureCommand
        }

        #[wasm_bindgen(
            js_name = "type",
            getter,
            unchecked_return_type = "'DisablePriorityDraw'"
        )]
        pub fn enum_type(&self) -> String {
            "DisablePriorityDraw".to_string()
        }

        #[wasm_bindgen(js_name = "toPictureCommand")]
        pub fn to_picture_command(&self) -> PictureCommand {
            PictureCommand::DisablePriorityDraw(self.clone())
        }
    }

    #[wasm_bindgen]
    impl SetPriorityColorPictureCommand {
        #[wasm_bindgen(constructor)]
        pub fn new(color_number: u8) -> SetPriorityColorPictureCommand {
            SetPriorityColorPictureCommand { color_number }
        }

        #[wasm_bindgen(js_name = "type", getter, unchecked_return_type = "'SetPriorityColor'")]
        pub fn enum_type(&self) -> String {
            "SetPriorityColor".to_string()
        }

        #[wasm_bindgen(js_name = "toPictureCommand")]
        pub fn to_picture_command(&self) -> PictureCommand {
            PictureCommand::SetPriorityColor(self.clone())
        }
    }

    #[wasm_bindgen]
    impl ChangePenPictureCommand {
        #[wasm_bindgen(constructor)]
        pub fn new(settings: PicturePenSettings) -> ChangePenPictureCommand {
            ChangePenPictureCommand { settings }
        }

        #[wasm_bindgen(js_name = "type", getter, unchecked_return_type = "'ChangePen'")]
        pub fn enum_type(&self) -> String {
            "ChangePen".to_string()
        }

        #[wasm_bindgen(js_name = "toPictureCommand")]
        pub fn to_picture_command(&self) -> PictureCommand {
            PictureCommand::ChangePen(self.clone())
        }
    }

    #[wasm_bindgen]
    impl EndPictureCommand {
        #[wasm_bindgen(constructor)]
        pub fn new() -> EndPictureCommand {
            EndPictureCommand
        }

        #[wasm_bindgen(js_name = "type", getter, unchecked_return_type = "'End'")]
        pub fn enum_type(&self) -> String {
            "End".to_string()
        }

        #[wasm_bindgen(js_name = "toPictureCommand")]
        pub fn to_picture_command(&self) -> PictureCommand {
            PictureCommand::End(self.clone())
        }
    }
}
