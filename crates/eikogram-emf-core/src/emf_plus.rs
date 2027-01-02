//! The EMF+ stream an EMF metafile carries in its `EMR_COMMENT_EMFPLUS`
//! records.
//!
//! EMF+ records are framed strictly, exactly as MS-EMFPLUS section 2.3
//! requires, but their bodies are decoded on demand: [`EmfPlusRecord`] keeps
//! the frame and its bytes, and [`EmfPlusRecord::body`] lends a typed view of
//! the drawing records whose payloads the model knows.

use std::io::{self, Write};

use crate::error::ParseError;
use crate::geom::{PointF, PointR, PointS, RectC, RectF, XForm};
use crate::reader::Reader;
use crate::writer::WriteExt;

/// `EmfPlusHeader`, the first record of an EMF+ stream.
pub const EMF_PLUS_HEADER: u16 = 0x4001;
/// `EmfPlusEndOfFile`, the last record of an EMF+ stream.
pub const EMF_PLUS_END_OF_FILE: u16 = 0x4002;
/// `EmfPlusComment`.
pub const EMF_PLUS_COMMENT: u16 = 0x4003;
/// `EmfPlusGetDC`, which hands playback back to the EMF records.
pub const EMF_PLUS_GET_DC: u16 = 0x4004;
/// `EmfPlusMultiFormatStart`.
pub const EMF_PLUS_MULTI_FORMAT_START: u16 = 0x4005;
/// `EmfPlusMultiFormatSection`.
pub const EMF_PLUS_MULTI_FORMAT_SECTION: u16 = 0x4006;
/// `EmfPlusMultiFormatEnd`.
pub const EMF_PLUS_MULTI_FORMAT_END: u16 = 0x4007;
/// `EmfPlusObject`.
pub const EMF_PLUS_OBJECT: u16 = 0x4008;
/// `EmfPlusClear`.
pub const EMF_PLUS_CLEAR: u16 = 0x4009;
/// `EmfPlusFillRects`.
pub const EMF_PLUS_FILL_RECTS: u16 = 0x400A;
/// `EmfPlusDrawRects`.
pub const EMF_PLUS_DRAW_RECTS: u16 = 0x400B;
/// `EmfPlusFillPolygon`.
pub const EMF_PLUS_FILL_POLYGON: u16 = 0x400C;
/// `EmfPlusDrawLines`.
pub const EMF_PLUS_DRAW_LINES: u16 = 0x400D;
/// `EmfPlusFillEllipse`.
pub const EMF_PLUS_FILL_ELLIPSE: u16 = 0x400E;
/// `EmfPlusDrawEllipse`.
pub const EMF_PLUS_DRAW_ELLIPSE: u16 = 0x400F;
/// `EmfPlusFillPie`.
pub const EMF_PLUS_FILL_PIE: u16 = 0x4010;
/// `EmfPlusDrawPie`.
pub const EMF_PLUS_DRAW_PIE: u16 = 0x4011;
/// `EmfPlusDrawArc`.
pub const EMF_PLUS_DRAW_ARC: u16 = 0x4012;
/// `EmfPlusFillRegion`.
pub const EMF_PLUS_FILL_REGION: u16 = 0x4013;
/// `EmfPlusFillPath`.
pub const EMF_PLUS_FILL_PATH: u16 = 0x4014;
/// `EmfPlusDrawPath`.
pub const EMF_PLUS_DRAW_PATH: u16 = 0x4015;
/// `EmfPlusFillClosedCurve`.
pub const EMF_PLUS_FILL_CLOSED_CURVE: u16 = 0x4016;
/// `EmfPlusDrawClosedCurve`.
pub const EMF_PLUS_DRAW_CLOSED_CURVE: u16 = 0x4017;
/// `EmfPlusDrawCurve`.
pub const EMF_PLUS_DRAW_CURVE: u16 = 0x4018;
/// `EmfPlusDrawBeziers`.
pub const EMF_PLUS_DRAW_BEZIERS: u16 = 0x4019;
/// `EmfPlusDrawImage`.
pub const EMF_PLUS_DRAW_IMAGE: u16 = 0x401A;
/// `EmfPlusDrawImagePoints`.
pub const EMF_PLUS_DRAW_IMAGE_POINTS: u16 = 0x401B;
/// `EmfPlusDrawString`.
pub const EMF_PLUS_DRAW_STRING: u16 = 0x401C;
/// `EmfPlusSetRenderingOrigin`.
pub const EMF_PLUS_SET_RENDERING_ORIGIN: u16 = 0x401D;
/// `EmfPlusSetAntiAliasMode`.
pub const EMF_PLUS_SET_ANTI_ALIAS_MODE: u16 = 0x401E;
/// `EmfPlusSetTextRenderingHint`.
pub const EMF_PLUS_SET_TEXT_RENDERING_HINT: u16 = 0x401F;
/// `EmfPlusSetTextContrast`.
pub const EMF_PLUS_SET_TEXT_CONTRAST: u16 = 0x4020;
/// `EmfPlusSetInterpolationMode`.
pub const EMF_PLUS_SET_INTERPOLATION_MODE: u16 = 0x4021;
/// `EmfPlusSetPixelOffsetMode`.
pub const EMF_PLUS_SET_PIXEL_OFFSET_MODE: u16 = 0x4022;
/// `EmfPlusSetCompositingMode`.
pub const EMF_PLUS_SET_COMPOSITING_MODE: u16 = 0x4023;
/// `EmfPlusSetCompositingQuality`.
pub const EMF_PLUS_SET_COMPOSITING_QUALITY: u16 = 0x4024;
/// `EmfPlusSave`.
pub const EMF_PLUS_SAVE: u16 = 0x4025;
/// `EmfPlusRestore`.
pub const EMF_PLUS_RESTORE: u16 = 0x4026;
/// `EmfPlusBeginContainer`.
pub const EMF_PLUS_BEGIN_CONTAINER: u16 = 0x4027;
/// `EmfPlusBeginContainerNoParams`.
pub const EMF_PLUS_BEGIN_CONTAINER_NO_PARAMS: u16 = 0x4028;
/// `EmfPlusEndContainer`.
pub const EMF_PLUS_END_CONTAINER: u16 = 0x4029;
/// `EmfPlusSetWorldTransform`.
pub const EMF_PLUS_SET_WORLD_TRANSFORM: u16 = 0x402A;
/// `EmfPlusResetWorldTransform`.
pub const EMF_PLUS_RESET_WORLD_TRANSFORM: u16 = 0x402B;
/// `EmfPlusMultiplyWorldTransform`.
pub const EMF_PLUS_MULTIPLY_WORLD_TRANSFORM: u16 = 0x402C;
/// `EmfPlusTranslateWorldTransform`.
pub const EMF_PLUS_TRANSLATE_WORLD_TRANSFORM: u16 = 0x402D;
/// `EmfPlusScaleWorldTransform`.
pub const EMF_PLUS_SCALE_WORLD_TRANSFORM: u16 = 0x402E;
/// `EmfPlusRotateWorldTransform`.
pub const EMF_PLUS_ROTATE_WORLD_TRANSFORM: u16 = 0x402F;
/// `EmfPlusSetPageTransform`.
pub const EMF_PLUS_SET_PAGE_TRANSFORM: u16 = 0x4030;
/// `EmfPlusResetClip`.
pub const EMF_PLUS_RESET_CLIP: u16 = 0x4031;
/// `EmfPlusSetClipRect`.
pub const EMF_PLUS_SET_CLIP_RECT: u16 = 0x4032;
/// `EmfPlusSetClipPath`.
pub const EMF_PLUS_SET_CLIP_PATH: u16 = 0x4033;
/// `EmfPlusSetClipRegion`.
pub const EMF_PLUS_SET_CLIP_REGION: u16 = 0x4034;
/// `EmfPlusOffsetClip`.
pub const EMF_PLUS_OFFSET_CLIP: u16 = 0x4035;
/// `EmfPlusDrawDriverString`.
pub const EMF_PLUS_DRAW_DRIVER_STRING: u16 = 0x4036;
/// `EmfPlusSerializableObject`.
pub const EMF_PLUS_SERIALIZABLE_OBJECT: u16 = 0x4038;
/// `EmfPlusSetTSGraphics`.
pub const EMF_PLUS_SET_TS_GRAPHICS: u16 = 0x4039;
/// `EmfPlusSetTSClip`.
pub const EMF_PLUS_SET_TS_CLIP: u16 = 0x403A;

/// Length of the type, flags, size and data-size fields of every EMF+ record.
pub const RECORD_HEADER_SIZE: usize = 12;

/// `EMF_PLUS_FLAGS_DUAL`: the header's D flag, which marks an EMF+ Dual
/// metafile.
pub const FLAG_DUAL: u16 = 0x0001;
/// The S flag on fills selects an inline solid colour for the BrushId field.
pub const FLAG_SOLID_COLOR: u16 = 0x8000;
/// The C flag, which selects the compressed point and rectangle forms.
pub const FLAG_COMPRESSED: u16 = 0x4000;
/// The P flag, which selects relative point coordinates.
pub const FLAG_RELATIVE: u16 = 0x0800;
/// The low byte of the flags, which holds an object-table index.
pub const FLAG_OBJECT_ID: u16 = 0x00FF;
/// On EmfPlusObject, C indicates that the data starts with TotalObjectSize.
const FLAG_OBJECT_CONTINUED: u16 = 0x8000;

/// Graphics signature an `EmfPlusHeader` version field must carry.
pub const GRAPHICS_SIGNATURE: u32 = 0x0DBC01;

/// The body an EMF+ record type decodes to.
///
/// Non-exhaustive: a later minor version can decode more record types, so a
/// `match` needs a `_` arm.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum EmfPlusBodyKind {
    /// An `EmfPlusHeader` record body.
    Header,
    /// An `EmfPlusGetDC` record, which has no body.
    GetDc,
    /// An `EmfPlusEndOfFile` record, which has no body.
    EndOfFile,
    /// A record type the model names but keeps as raw bytes.
    Undecoded,
    /// An `EmfPlusObject` brush or raw object envelope.
    Object,
    /// An `EmfPlusSerializableObject` body.
    SerializableObject,
    /// An `EmfPlusSetTSGraphics` body.
    SetTsGraphics,
    /// An `EmfPlusSetTSClip` body.
    SetTsClip,
    /// An `EmfPlusClear` body.
    Clear,
    /// A point-array drawing record body.
    Points,
    /// A rectangle-array drawing record body.
    Rects,
    /// An `EmfPlusDrawCurve` record body.
    Curve,
    /// A closed-curve record body, drawn or filled.
    ClosedCurve,
    /// An ellipse record body, drawn or filled.
    Ellipse,
    /// An arc or pie record body, drawn or filled.
    Arc,
    /// An `EmfPlusFillRegion`, `EmfPlusFillPath` or `EmfPlusDrawPath` body.
    BrushId,
    /// An `EmfPlusDrawImage` record body.
    Image,
    /// An `EmfPlusDrawImagePoints` record body.
    ImagePoints,
    /// An `EmfPlusDrawString` record body.
    String,
    /// An `EmfPlusDrawDriverString` record body.
    DriverString,
    /// An `EmfPlusSetRenderingOrigin` body.
    RenderingOrigin,
    /// A body of one 32-bit stack index: `Save`, `Restore`,
    /// `BeginContainerNoParams` or `EndContainer`.
    Stack,
    /// A transform-matrix body: `SetWorldTransform` or
    /// `MultiplyWorldTransform`.
    Matrix,
    /// A translate or scale body, two floats.
    Delta,
    /// An `EmfPlusRotateWorldTransform` body.
    Angle,
    /// An `EmfPlusSetPageTransform` body.
    PageTransform,
    /// An `EmfPlusSetClipRect` body.
    ClipRect,
    /// An `EmfPlusOffsetClip` body.
    OffsetClip,
    /// An `EmfPlusBeginContainer` body.
    BeginContainer,
    /// A state record whose parameters live in the flags field.
    FlagValue,
}

/// One EMF+ record type the model knows by name, and the body it decodes to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EmfPlusRecordType {
    /// The record type code as it appears on the wire.
    pub code: u16,
    /// The record type name as spelled in MS-EMFPLUS.
    pub name: &'static str,
    /// The body the model decodes the record's data into.
    pub body: EmfPlusBodyKind,
}

/// Every EMF+ record type the model knows by name, in ascending type-code
/// order.
///
/// The table is the single description of what the stream decodes:
/// [`EmfPlusRecord::record_type_name`] and [`EmfPlusRecord::body`] both read it,
/// so a record type cannot be named here and forgotten in the decoder, or the
/// other way round.
pub const RECORD_TYPES: &[EmfPlusRecordType] = &[
    EmfPlusRecordType {
        code: EMF_PLUS_HEADER,
        name: "EmfPlusHeader",
        body: EmfPlusBodyKind::Header,
    },
    EmfPlusRecordType {
        code: EMF_PLUS_END_OF_FILE,
        name: "EmfPlusEndOfFile",
        body: EmfPlusBodyKind::EndOfFile,
    },
    EmfPlusRecordType {
        code: EMF_PLUS_COMMENT,
        name: "EmfPlusComment",
        body: EmfPlusBodyKind::Undecoded,
    },
    EmfPlusRecordType {
        code: EMF_PLUS_GET_DC,
        name: "EmfPlusGetDC",
        body: EmfPlusBodyKind::GetDc,
    },
    EmfPlusRecordType {
        code: EMF_PLUS_MULTI_FORMAT_START,
        name: "EmfPlusMultiFormatStart",
        body: EmfPlusBodyKind::Undecoded,
    },
    EmfPlusRecordType {
        code: EMF_PLUS_MULTI_FORMAT_SECTION,
        name: "EmfPlusMultiFormatSection",
        body: EmfPlusBodyKind::Undecoded,
    },
    EmfPlusRecordType {
        code: EMF_PLUS_MULTI_FORMAT_END,
        name: "EmfPlusMultiFormatEnd",
        body: EmfPlusBodyKind::Undecoded,
    },
    EmfPlusRecordType {
        code: EMF_PLUS_OBJECT,
        name: "EmfPlusObject",
        body: EmfPlusBodyKind::Object,
    },
    EmfPlusRecordType {
        code: EMF_PLUS_CLEAR,
        name: "EmfPlusClear",
        body: EmfPlusBodyKind::Clear,
    },
    EmfPlusRecordType {
        code: EMF_PLUS_FILL_RECTS,
        name: "EmfPlusFillRects",
        body: EmfPlusBodyKind::Rects,
    },
    EmfPlusRecordType {
        code: EMF_PLUS_DRAW_RECTS,
        name: "EmfPlusDrawRects",
        body: EmfPlusBodyKind::Rects,
    },
    EmfPlusRecordType {
        code: EMF_PLUS_FILL_POLYGON,
        name: "EmfPlusFillPolygon",
        body: EmfPlusBodyKind::Points,
    },
    EmfPlusRecordType {
        code: EMF_PLUS_DRAW_LINES,
        name: "EmfPlusDrawLines",
        body: EmfPlusBodyKind::Points,
    },
    EmfPlusRecordType {
        code: EMF_PLUS_FILL_ELLIPSE,
        name: "EmfPlusFillEllipse",
        body: EmfPlusBodyKind::Ellipse,
    },
    EmfPlusRecordType {
        code: EMF_PLUS_DRAW_ELLIPSE,
        name: "EmfPlusDrawEllipse",
        body: EmfPlusBodyKind::Ellipse,
    },
    EmfPlusRecordType {
        code: EMF_PLUS_FILL_PIE,
        name: "EmfPlusFillPie",
        body: EmfPlusBodyKind::Arc,
    },
    EmfPlusRecordType {
        code: EMF_PLUS_DRAW_PIE,
        name: "EmfPlusDrawPie",
        body: EmfPlusBodyKind::Arc,
    },
    EmfPlusRecordType {
        code: EMF_PLUS_DRAW_ARC,
        name: "EmfPlusDrawArc",
        body: EmfPlusBodyKind::Arc,
    },
    EmfPlusRecordType {
        code: EMF_PLUS_FILL_REGION,
        name: "EmfPlusFillRegion",
        body: EmfPlusBodyKind::BrushId,
    },
    EmfPlusRecordType {
        code: EMF_PLUS_FILL_PATH,
        name: "EmfPlusFillPath",
        body: EmfPlusBodyKind::BrushId,
    },
    EmfPlusRecordType {
        code: EMF_PLUS_DRAW_PATH,
        name: "EmfPlusDrawPath",
        body: EmfPlusBodyKind::BrushId,
    },
    EmfPlusRecordType {
        code: EMF_PLUS_FILL_CLOSED_CURVE,
        name: "EmfPlusFillClosedCurve",
        body: EmfPlusBodyKind::ClosedCurve,
    },
    EmfPlusRecordType {
        code: EMF_PLUS_DRAW_CLOSED_CURVE,
        name: "EmfPlusDrawClosedCurve",
        body: EmfPlusBodyKind::ClosedCurve,
    },
    EmfPlusRecordType {
        code: EMF_PLUS_DRAW_CURVE,
        name: "EmfPlusDrawCurve",
        body: EmfPlusBodyKind::Curve,
    },
    EmfPlusRecordType {
        code: EMF_PLUS_DRAW_BEZIERS,
        name: "EmfPlusDrawBeziers",
        body: EmfPlusBodyKind::Points,
    },
    EmfPlusRecordType {
        code: EMF_PLUS_DRAW_IMAGE,
        name: "EmfPlusDrawImage",
        body: EmfPlusBodyKind::Image,
    },
    EmfPlusRecordType {
        code: EMF_PLUS_DRAW_IMAGE_POINTS,
        name: "EmfPlusDrawImagePoints",
        body: EmfPlusBodyKind::ImagePoints,
    },
    EmfPlusRecordType {
        code: EMF_PLUS_DRAW_STRING,
        name: "EmfPlusDrawString",
        body: EmfPlusBodyKind::String,
    },
    EmfPlusRecordType {
        code: EMF_PLUS_SET_RENDERING_ORIGIN,
        name: "EmfPlusSetRenderingOrigin",
        body: EmfPlusBodyKind::RenderingOrigin,
    },
    EmfPlusRecordType {
        code: EMF_PLUS_SET_ANTI_ALIAS_MODE,
        name: "EmfPlusSetAntiAliasMode",
        body: EmfPlusBodyKind::FlagValue,
    },
    EmfPlusRecordType {
        code: EMF_PLUS_SET_TEXT_RENDERING_HINT,
        name: "EmfPlusSetTextRenderingHint",
        body: EmfPlusBodyKind::FlagValue,
    },
    EmfPlusRecordType {
        code: EMF_PLUS_SET_TEXT_CONTRAST,
        name: "EmfPlusSetTextContrast",
        body: EmfPlusBodyKind::FlagValue,
    },
    EmfPlusRecordType {
        code: EMF_PLUS_SET_INTERPOLATION_MODE,
        name: "EmfPlusSetInterpolationMode",
        body: EmfPlusBodyKind::FlagValue,
    },
    EmfPlusRecordType {
        code: EMF_PLUS_SET_PIXEL_OFFSET_MODE,
        name: "EmfPlusSetPixelOffsetMode",
        body: EmfPlusBodyKind::FlagValue,
    },
    EmfPlusRecordType {
        code: EMF_PLUS_SET_COMPOSITING_MODE,
        name: "EmfPlusSetCompositingMode",
        body: EmfPlusBodyKind::FlagValue,
    },
    EmfPlusRecordType {
        code: EMF_PLUS_SET_COMPOSITING_QUALITY,
        name: "EmfPlusSetCompositingQuality",
        body: EmfPlusBodyKind::FlagValue,
    },
    EmfPlusRecordType {
        code: EMF_PLUS_SAVE,
        name: "EmfPlusSave",
        body: EmfPlusBodyKind::Stack,
    },
    EmfPlusRecordType {
        code: EMF_PLUS_RESTORE,
        name: "EmfPlusRestore",
        body: EmfPlusBodyKind::Stack,
    },
    EmfPlusRecordType {
        code: EMF_PLUS_BEGIN_CONTAINER,
        name: "EmfPlusBeginContainer",
        body: EmfPlusBodyKind::BeginContainer,
    },
    EmfPlusRecordType {
        code: EMF_PLUS_BEGIN_CONTAINER_NO_PARAMS,
        name: "EmfPlusBeginContainerNoParams",
        body: EmfPlusBodyKind::Stack,
    },
    EmfPlusRecordType {
        code: EMF_PLUS_END_CONTAINER,
        name: "EmfPlusEndContainer",
        body: EmfPlusBodyKind::Stack,
    },
    EmfPlusRecordType {
        code: EMF_PLUS_SET_WORLD_TRANSFORM,
        name: "EmfPlusSetWorldTransform",
        body: EmfPlusBodyKind::Matrix,
    },
    EmfPlusRecordType {
        code: EMF_PLUS_RESET_WORLD_TRANSFORM,
        name: "EmfPlusResetWorldTransform",
        body: EmfPlusBodyKind::FlagValue,
    },
    EmfPlusRecordType {
        code: EMF_PLUS_MULTIPLY_WORLD_TRANSFORM,
        name: "EmfPlusMultiplyWorldTransform",
        body: EmfPlusBodyKind::Matrix,
    },
    EmfPlusRecordType {
        code: EMF_PLUS_TRANSLATE_WORLD_TRANSFORM,
        name: "EmfPlusTranslateWorldTransform",
        body: EmfPlusBodyKind::Delta,
    },
    EmfPlusRecordType {
        code: EMF_PLUS_SCALE_WORLD_TRANSFORM,
        name: "EmfPlusScaleWorldTransform",
        body: EmfPlusBodyKind::Delta,
    },
    EmfPlusRecordType {
        code: EMF_PLUS_ROTATE_WORLD_TRANSFORM,
        name: "EmfPlusRotateWorldTransform",
        body: EmfPlusBodyKind::Angle,
    },
    EmfPlusRecordType {
        code: EMF_PLUS_SET_PAGE_TRANSFORM,
        name: "EmfPlusSetPageTransform",
        body: EmfPlusBodyKind::PageTransform,
    },
    EmfPlusRecordType {
        code: EMF_PLUS_RESET_CLIP,
        name: "EmfPlusResetClip",
        body: EmfPlusBodyKind::FlagValue,
    },
    EmfPlusRecordType {
        code: EMF_PLUS_SET_CLIP_RECT,
        name: "EmfPlusSetClipRect",
        body: EmfPlusBodyKind::ClipRect,
    },
    EmfPlusRecordType {
        code: EMF_PLUS_SET_CLIP_PATH,
        name: "EmfPlusSetClipPath",
        body: EmfPlusBodyKind::FlagValue,
    },
    EmfPlusRecordType {
        code: EMF_PLUS_SET_CLIP_REGION,
        name: "EmfPlusSetClipRegion",
        body: EmfPlusBodyKind::FlagValue,
    },
    EmfPlusRecordType {
        code: EMF_PLUS_OFFSET_CLIP,
        name: "EmfPlusOffsetClip",
        body: EmfPlusBodyKind::OffsetClip,
    },
    EmfPlusRecordType {
        code: EMF_PLUS_DRAW_DRIVER_STRING,
        name: "EmfPlusDrawDriverstring",
        body: EmfPlusBodyKind::DriverString,
    },
    EmfPlusRecordType {
        code: EMF_PLUS_SERIALIZABLE_OBJECT,
        name: "EmfPlusSerializableObject",
        body: EmfPlusBodyKind::SerializableObject,
    },
    EmfPlusRecordType {
        code: EMF_PLUS_SET_TS_GRAPHICS,
        name: "EmfPlusSetTSGraphics",
        body: EmfPlusBodyKind::SetTsGraphics,
    },
    EmfPlusRecordType {
        code: EMF_PLUS_SET_TS_CLIP,
        name: "EmfPlusSetTSClip",
        body: EmfPlusBodyKind::SetTsClip,
    },
];

impl EmfPlusRecordType {
    /// The record type with the given code, when the model knows it.
    pub fn with_code(code: u16) -> Option<Self> {
        RECORD_TYPES
            .iter()
            .copied()
            .find(|record_type| record_type.code == code)
    }
}

/// The `EmfPlusHeader` record body.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct EmfPlusHeader {
    /// Version field, whose high 20 bits hold the graphics signature.
    pub version: u32,
    /// Recording flags; bit 0 marks a video reference device.
    pub emf_plus_flags: u32,
    /// Horizontal resolution the metafile was recorded for, in pixels per inch.
    pub logical_dpi_x: u32,
    /// Vertical resolution the metafile was recorded for, in lines per inch.
    pub logical_dpi_y: u32,
    /// True when the header's D flag marks the metafile as EMF+ Dual.
    pub dual: bool,
}

impl EmfPlusHeader {
    /// The graphics version, from the low 12 bits of the version field.
    pub fn graphics_version(&self) -> u32 {
        self.version & 0x0FFF
    }

    /// The graphics signature, from the high 20 bits of the version field.
    pub fn graphics_signature(&self) -> u32 {
        self.version >> 12
    }

    /// True when the version field carries the signature the format requires.
    pub fn has_valid_signature(&self) -> bool {
        self.graphics_signature() == GRAPHICS_SIGNATURE
    }

    /// True when the metafile was recorded for a video display rather than a
    /// printer.
    pub fn video_display(&self) -> bool {
        self.emf_plus_flags & 0x0000_0001 != 0
    }
}

/// One EMF+ record: its 12-byte frame and the bytes that follow it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmfPlusRecord {
    record_type: u16,
    flags: u16,
    size: u32,
    data_size: u32,
    data: Vec<u8>,
    // A final fragment can have C clear. Only the stream knows its context.
    is_object_tail: bool,
}

impl EmfPlusRecord {
    /// Record type, which includes the record's category in its high bits.
    pub fn record_type(&self) -> u16 {
        self.record_type
    }

    /// Record type name as spelled in MS-EMFPLUS.
    ///
    /// A record type [`RECORD_TYPES`] does not name is reported as
    /// `EmfPlusUnknown`.
    pub fn record_type_name(&self) -> &'static str {
        EmfPlusRecordType::with_code(self.record_type).map_or("EmfPlusUnknown", |t| t.name)
    }

    /// The record's flags field.
    pub fn flags(&self) -> u16 {
        self.flags
    }

    /// Total record size in bytes, including the frame.
    pub fn size(&self) -> u32 {
        self.size
    }

    /// Number of bytes of record-specific data.
    pub fn data_size(&self) -> u32 {
        self.data_size
    }

    /// The record-specific data.
    pub fn data(&self) -> &[u8] {
        &self.data
    }

    /// The object-table index in the low byte of the flags field.
    pub fn object_id(&self) -> u16 {
        self.flags & FLAG_OBJECT_ID
    }

    /// True when the record's C flag selects the compressed coordinate form.
    pub fn compressed(&self) -> bool {
        // In SetTSClip, bit 14 belongs to the rectangle count.
        let mask = if self.record_type == EMF_PLUS_SET_TS_CLIP {
            0x8000
        } else {
            FLAG_COMPRESSED
        };
        self.flags & mask != 0
    }

    /// True when the record's P flag selects relative point coordinates.
    pub fn relative(&self) -> bool {
        self.flags & FLAG_RELATIVE != 0
    }

    /// A typed view of the record's body.
    ///
    /// The body kinds come from [`RECORD_TYPES`]: a record type the table marks
    /// [`EmfPlusBodyKind::Undecoded`], and a record whose frame does not leave
    /// room for the fields its type calls for, both yield
    /// [`EmfPlusBody::Unknown`].
    pub fn body(&self) -> EmfPlusBody {
        let mut reader = Reader::new(&self.data);
        let kind = EmfPlusRecordType::with_code(self.record_type)
            .map_or(EmfPlusBodyKind::Undecoded, |record_type| record_type.body);
        let body = match kind {
            EmfPlusBodyKind::Header => read_header(self, &mut reader).map(EmfPlusBody::Header),
            EmfPlusBodyKind::GetDc => Some(EmfPlusBody::GetDc),
            EmfPlusBodyKind::EndOfFile => Some(EmfPlusBody::EndOfFile),
            EmfPlusBodyKind::Points => read_points(self, &mut reader).map(EmfPlusBody::Points),
            EmfPlusBodyKind::Rects => read_rects(self, &mut reader).map(EmfPlusBody::Rects),
            EmfPlusBodyKind::Curve => read_curve(self, &mut reader).map(EmfPlusBody::Curve),
            EmfPlusBodyKind::ClosedCurve => {
                read_closed_curve(self, &mut reader).map(EmfPlusBody::ClosedCurve)
            }
            EmfPlusBodyKind::Ellipse => read_ellipse(self, &mut reader).map(EmfPlusBody::Ellipse),
            EmfPlusBodyKind::Arc => read_arc(self, &mut reader).map(EmfPlusBody::Arc),
            EmfPlusBodyKind::BrushId => read_brush_id(self, &mut reader).map(|id| match id {
                EmfPlusBrushId::Object(index) => EmfPlusBody::BrushId(index),
                EmfPlusBrushId::SolidColor(color) => EmfPlusBody::SolidColor(color),
            }),
            EmfPlusBodyKind::Image => read_image(self, &mut reader).map(EmfPlusBody::Image),
            EmfPlusBodyKind::ImagePoints => {
                read_image_points(self, &mut reader).map(EmfPlusBody::ImagePoints)
            }
            EmfPlusBodyKind::String => read_string(self, &mut reader).map(EmfPlusBody::String),
            EmfPlusBodyKind::DriverString => {
                read_driver_string(self, &mut reader).map(EmfPlusBody::DriverString)
            }
            EmfPlusBodyKind::Clear => reader.read_u32().ok().map(EmfPlusBody::Clear),
            EmfPlusBodyKind::RenderingOrigin => reader
                .read_i32()
                .ok()
                .zip(reader.read_i32().ok())
                .map(|(x, y)| EmfPlusBody::RenderingOrigin(EmfPlusRenderingOrigin { x, y })),
            EmfPlusBodyKind::Stack => reader.read_u32().ok().map(EmfPlusBody::Stack),
            EmfPlusBodyKind::Matrix => read_xform(&mut reader).map(EmfPlusBody::Matrix),
            EmfPlusBodyKind::Delta => read_delta(&mut reader).map(EmfPlusBody::Delta),
            EmfPlusBodyKind::OffsetClip => read_delta(&mut reader).map(EmfPlusBody::OffsetClip),
            EmfPlusBodyKind::Angle => reader.read_f32().ok().map(EmfPlusBody::Angle),
            EmfPlusBodyKind::PageTransform => reader.read_f32().ok().map(|page_scale| {
                EmfPlusBody::PageTransform(EmfPlusPageTransform {
                    page_unit: (self.flags & 0x00FF) as u8,
                    page_scale,
                })
            }),
            EmfPlusBodyKind::ClipRect => read_rect_f(&mut reader).map(|rect| {
                EmfPlusBody::ClipRect(EmfPlusClipRect {
                    combine_mode: ((self.flags & 0x0F00) >> 8) as u8,
                    rect,
                })
            }),
            EmfPlusBodyKind::BeginContainer => {
                read_begin_container(self, &mut reader).map(EmfPlusBody::BeginContainer)
            }
            EmfPlusBodyKind::Object => read_object(self, &mut reader),
            EmfPlusBodyKind::SerializableObject => {
                read_serializable_object(self, &mut reader).map(EmfPlusBody::SerializableObject)
            }
            EmfPlusBodyKind::SetTsGraphics => {
                read_ts_graphics(self, &mut reader).map(EmfPlusBody::SetTsGraphics)
            }
            EmfPlusBodyKind::SetTsClip => {
                read_ts_clip(self, &mut reader).map(EmfPlusBody::SetTsClip)
            }
            EmfPlusBodyKind::FlagValue => Some(EmfPlusBody::FlagValue(flag_value(self))),
            EmfPlusBodyKind::Undecoded => None,
        };
        body.unwrap_or(EmfPlusBody::Unknown)
    }

    /// Writes the record, including its 12-byte frame.
    pub fn write_to<W: Write>(&self, out: &mut W) -> io::Result<()> {
        out.put_u16(self.record_type)?;
        out.put_u16(self.flags)?;
        out.put_u32(self.size)?;
        out.put_u32(self.data_size)?;
        out.put_bytes(&self.data)
    }
}

/// The decoded body of an EMF+ record.
///
/// Non-exhaustive: a later minor version can decode more record types, so a
/// `match` needs a `_` arm.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum EmfPlusBody {
    /// An `EmfPlusHeader` record.
    Header(EmfPlusHeader),
    /// An `EmfPlusGetDC` record, which has no body.
    GetDc,
    /// An `EmfPlusEndOfFile` record, which has no body.
    EndOfFile,
    /// A point-array drawing record.
    Points(EmfPlusPoints),
    /// A rectangle-array drawing record.
    Rects(EmfPlusRects),
    /// An `EmfPlusDrawCurve` record.
    Curve(EmfPlusCurve),
    /// A closed-curve record, drawn or filled.
    ClosedCurve(EmfPlusClosedCurve),
    /// An ellipse record, drawn or filled.
    Ellipse(EmfPlusEllipse),
    /// An arc or pie record, drawn or filled.
    Arc(EmfPlusArc),
    /// The brush index for `FillRegion` or `FillPath`, or the pen index for `DrawPath`.
    BrushId(u32),
    /// An inline colour for `FillRegion` or `FillPath` with the S flag set.
    SolidColor(EmfPlusArgb),
    /// An `EmfPlusDrawImage` record.
    Image(EmfPlusImage),
    /// An `EmfPlusDrawImagePoints` record.
    ImagePoints(EmfPlusImagePoints),
    /// An `EmfPlusDrawString` record.
    String(EmfPlusString),
    /// An `EmfPlusDrawDriverString` record.
    DriverString(EmfPlusDriverString),
    /// An `EmfPlusClear` record: the colour the canvas is cleared to, as
    /// `ARGB` in the bit layout it is stored in (blue in the low byte).
    Clear(u32),
    /// An `EmfPlusObject` defining a supported brush.
    Brush(EmfPlusBrush),
    /// A raw `EmfPlusObject` envelope, including continued and unsupported brushes.
    Object(EmfPlusObjectBody),
    /// An `EmfPlusSerializableObject` record.
    SerializableObject(EmfPlusSerializableObject),
    /// An `EmfPlusSetTSGraphics` record.
    SetTsGraphics(EmfPlusSetTsGraphics),
    /// An `EmfPlusSetTSClip` record.
    SetTsClip(EmfPlusSetTsClip),
    /// An `EmfPlusSetRenderingOrigin` record.
    RenderingOrigin(EmfPlusRenderingOrigin),
    /// A record that saves, restores or brackets graphics state under a
    /// stack index: `Save`, `Restore`, `BeginContainerNoParams` or
    /// `EndContainer`.
    Stack(u32),
    /// A transform-matrix record: `SetWorldTransform` or
    /// `MultiplyWorldTransform`.
    Matrix(XForm),
    /// A translate or scale transform record.
    Delta(EmfPlusDelta),
    /// An `EmfPlusRotateWorldTransform` record: the rotation in degrees.
    Angle(f32),
    /// An `EmfPlusSetPageTransform` record.
    PageTransform(EmfPlusPageTransform),
    /// An `EmfPlusSetClipRect` record.
    ClipRect(EmfPlusClipRect),
    /// An `EmfPlusOffsetClip` record.
    OffsetClip(EmfPlusDelta),
    /// An `EmfPlusBeginContainer` record.
    BeginContainer(EmfPlusBeginContainer),
    /// A state record whose parameter is carried in the flags field.
    FlagValue(EmfPlusFlagValue),
    /// A record whose body the model does not decode.
    Unknown,
}

/// An EMF+ colour (MS-EMFPLUS 2.2.2.1). The packed value is 0xAARRGGBB.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct EmfPlusArgb {
    /// Blue intensity.
    pub blue: u8,
    /// Green intensity.
    pub green: u8,
    /// Red intensity.
    pub red: u8,
    /// Opacity, from 0 (transparent) to 255 (opaque).
    pub alpha: u8,
}

impl EmfPlusArgb {
    /// Decodes the four bytes in wire order.
    pub const fn from_bgra([blue, green, red, alpha]: [u8; 4]) -> Self {
        Self {
            blue,
            green,
            red,
            alpha,
        }
    }

    fn read(reader: &mut Reader<'_>) -> Option<Self> {
        Some(Self::from_bgra(reader.take(4).ok()?.try_into().ok()?))
    }

    /// Writes the blue, green, red and alpha bytes in wire order.
    pub fn write_to<W: Write>(&self, out: &mut W) -> io::Result<()> {
        out.put_bytes(&[self.blue, self.green, self.red, self.alpha])
    }
}

/// The two meanings of a fill record's BrushId field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EmfPlusBrushId {
    /// An object-table index.
    Object(u32),
    /// An inline colour, selected by the S flag.
    SolidColor(EmfPlusArgb),
}

/// A brush object (MS-EMFPLUS 2.2.1.1). The table index is in
/// [`EmfPlusRecord::object_id`].
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub enum EmfPlusBrush {
    /// A uniform fill.
    SolidColor {
        /// Graphics version.
        version: u32,
        /// Fill colour.
        color: EmfPlusArgb,
    },
    /// A two-colour hatch pattern.
    HatchFill {
        /// Graphics version.
        version: u32,
        /// HatchStyle enumeration value.
        style: u32,
        /// Colour of the hatch lines.
        foreground: EmfPlusArgb,
        /// Colour between the lines.
        background: EmfPlusArgb,
    },
    /// A linear gradient. Optional transforms and blends remain in
    /// [`EmfPlusRecord::data`].
    LinearGradient {
        /// Graphics version.
        version: u32,
        /// BrushData flags.
        flags: u32,
        /// WrapMode enumeration value.
        wrap_mode: i32,
        /// Bounds of the gradient.
        rect: RectF,
        /// Colour at the start of the gradient.
        start_color: EmfPlusArgb,
        /// Colour at the end of the gradient.
        end_color: EmfPlusArgb,
    },
}

/// A record that names a brush and a run of points.
#[derive(Debug, Clone, PartialEq)]
pub struct EmfPlusPoints {
    /// The solid-colour brush or object-table index the record draws with,
    /// when its type opens with a `BrushId` field.
    pub brush_id: Option<EmfPlusBrushId>,
    /// Number of points the record declares.
    pub count: u32,
    /// The points, in whichever of the three wire forms the flags select.
    pub points: EmfPlusPointData,
}

/// A record that names a brush and a run of rectangles.
#[derive(Debug, Clone, PartialEq)]
pub struct EmfPlusRects {
    /// The brush the record fills with, when its type opens with a `BrushId`
    /// field.
    pub brush_id: Option<EmfPlusBrushId>,
    /// Number of rectangles the record declares.
    pub count: u32,
    /// The rectangles, in whichever of the two wire forms the flags select.
    pub rects: EmfPlusRectData,
}

/// An `EmfPlusDrawCurve` record: spline parameters and their points.
#[derive(Debug, Clone, PartialEq)]
pub struct EmfPlusCurve {
    /// How tightly the spline bends.
    pub tension: f32,
    /// Index of the point the spline starts at.
    pub offset: u32,
    /// Number of line segments in the spline.
    pub num_segments: u32,
    /// Number of points in the array.
    pub count: u32,
    /// The points.
    pub points: EmfPlusPointData,
}

/// A closed-curve record: tension, a point count and the points.
#[derive(Debug, Clone, PartialEq)]
pub struct EmfPlusClosedCurve {
    /// The brush a fill draws with, when the record opens with a `BrushId`
    /// field.
    pub brush_id: Option<EmfPlusBrushId>,
    /// How tightly the curve closes.
    pub tension: f32,
    /// Number of points in the array.
    pub count: u32,
    /// The points.
    pub points: EmfPlusPointData,
}

/// An ellipse record: an optional brush and one bounding rectangle.
#[derive(Debug, Clone, PartialEq)]
pub struct EmfPlusEllipse {
    /// The brush a fill draws with, when the record opens with a `BrushId`
    /// field.
    pub brush_id: Option<EmfPlusBrushId>,
    /// The bounding box.
    pub rect: EmfPlusRect,
}

/// An arc or pie record: an optional brush, two angles and one bounding
/// rectangle.
#[derive(Debug, Clone, PartialEq)]
pub struct EmfPlusArc {
    /// The brush a fill draws with, when the record opens with a `BrushId`
    /// field.
    pub brush_id: Option<EmfPlusBrushId>,
    /// Angle between the x-axis and the starting point, in degrees.
    pub start_angle: f32,
    /// Extent of the arc, in degrees.
    pub sweep_angle: f32,
    /// The bounding box.
    pub rect: EmfPlusRect,
}

/// An `EmfPlusDrawImage` record.
#[derive(Debug, Clone, PartialEq)]
pub struct EmfPlusImage {
    /// Object-table index of the image attributes.
    pub image_attributes_id: u32,
    /// Source unit, an enumeration value of `UnitType`.
    pub src_unit: i32,
    /// The rectangle of the source image that is drawn.
    pub src_rect: RectF,
    /// The rectangle the source is drawn into.
    pub destination: EmfPlusRect,
}

/// An `EmfPlusDrawImagePoints` record: an image scaled into a mesh of points.
#[derive(Debug, Clone, PartialEq)]
pub struct EmfPlusImagePoints {
    /// Object-table index of the image attributes.
    pub image_attributes_id: u32,
    /// Source unit, an enumeration value of `UnitType`.
    pub src_unit: i32,
    /// The rectangle of the source image that is drawn.
    pub src_rect: RectF,
    /// Number of points the destination mesh holds.
    pub count: u32,
    /// The points, in whichever of the three wire forms the flags select.
    pub points: EmfPlusPointData,
}

/// An `EmfPlusDrawString` record.
#[derive(Debug, Clone, PartialEq)]
pub struct EmfPlusString {
    /// The brush the string is drawn with.
    pub brush_id: u32,
    /// Object-table index of the string format.
    pub format_id: u32,
    /// Number of characters in the string.
    pub length: u32,
    /// The rectangle the string is laid out in.
    pub layout: RectF,
    /// The string, decoded from its UTF-16 code units with unpaired units
    /// replaced.
    pub text: String,
}

/// An `EmfPlusDrawDriverString` record.
#[derive(Debug, Clone, PartialEq)]
pub struct EmfPlusDriverString {
    /// The brush the glyphs are drawn with.
    pub brush_id: u32,
    /// Driver options, whose bits name CMAP lookup, vertical layout,
    /// realized advance and limit-subpixel behaviour.
    pub options_flags: u32,
    /// True when a transform matrix follows the glyph positions.
    pub matrix_present: u32,
    /// Number of glyphs.
    pub glyph_count: u32,
    /// The glyph indices, or UTF-16 code units under CMAP lookup.
    pub glyphs: Vec<u16>,
    /// One position per glyph.
    pub glyph_positions: Vec<PointF>,
    /// The transform matrix, when `matrix_present` says one follows.
    pub transform: Option<XForm>,
}

/// An `EmfPlusSetRenderingOrigin` record.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct EmfPlusRenderingOrigin {
    /// Horizontal dithering origin, in device units.
    pub x: i32,
    /// Vertical dithering origin, in device units.
    pub y: i32,
}

/// An `EmfPlusObject` envelope: the object's kind and its raw object data.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmfPlusObjectBody {
    /// Object type, the low seven bits of the second flags byte.
    pub object_type: u8,
    /// The wire C flag. A final fragment can have this flag clear.
    pub continued: bool,
    /// Total object size, which only continued objects declare.
    pub total_object_size: Option<u32>,
    /// The object data, which the model keeps as bytes.
    pub data: Vec<u8>,
}

/// An `EmfPlusSerializableObject` record: a GUID-named object and its bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmfPlusSerializableObject {
    /// The GUID that names the object's class.
    pub guid: [u8; 16],
    /// Total size of the serialized object.
    pub total_object_size: u32,
    /// The serialized object data.
    pub data: Vec<u8>,
}

/// Terminal server graphics state (MS-EMFPLUS section 2.3.8.2).
#[derive(Debug, Clone, PartialEq)]
pub struct EmfPlusSetTsGraphics {
    /// Anti-aliasing mode.
    pub anti_alias_mode: u8,
    /// Text rendering hint.
    pub text_render_hint: u8,
    /// Compositing mode.
    pub compositing_mode: u8,
    /// Compositing quality.
    pub compositing_quality: u8,
    /// Horizontal rendering origin.
    pub render_origin_x: i16,
    /// Vertical rendering origin.
    pub render_origin_y: i16,
    /// Text contrast.
    pub text_contrast: u16,
    /// Image interpolation filter.
    pub filter_type: u8,
    /// Pixel offset mode.
    pub pixel_offset: u8,
    /// World-to-device transformation matrix.
    pub world_to_device: XForm,
    /// The V flag indicates a palette of basic VGA colors.
    pub vga_palette: bool,
    /// The palette carried when the T flag is set.
    pub palette: Option<EmfPlusPalette>,
}

/// An `EmfPlusPalette` (MS-EMFPLUS section 2.2.2.28).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmfPlusPalette {
    /// Palette style flags.
    pub style_flags: u32,
    /// ARGB colors in palette order.
    pub entries: Vec<u32>,
}

/// Terminal server clipping rectangles (MS-EMFPLUS section 2.3.8.1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EmfPlusSetTsClip {
    /// Absolute 16-bit rectangles with the C flag clear.
    Rects(Vec<RectC>),
    /// The C flag selects a delta stream whose initial reference is unspecified.
    Compressed {
        /// Number of rectangles in the low 15 flag bits.
        count: u16,
        /// Encoded rectangle bytes in wire order.
        data: Vec<u8>,
    },
}

/// An `EmfPlusSetPageTransform` record.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EmfPlusPageTransform {
    /// Page space unit, the flags' low byte, an enumeration value of
    /// `UnitType`.
    pub page_unit: u8,
    /// Scale between page space and device space.
    pub page_scale: f32,
}

/// An `EmfPlusSetClipRect` record.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EmfPlusClipRect {
    /// How the rectangle combines with the clipping region.
    pub combine_mode: u8,
    /// The rectangle that is combined in.
    pub rect: RectF,
}

/// An `EmfPlusBeginContainer` record.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EmfPlusBeginContainer {
    /// Page space unit, the flags' low byte.
    pub page_unit: u8,
    /// The destination rectangle of the container.
    pub destination: RectF,
    /// The source rectangle of the container.
    pub source: RectF,
    /// The stack index the container is saved under.
    pub stack_index: u32,
}

/// A translate or scale transform, or an `EmfPlusOffsetClip`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct EmfPlusDelta {
    /// The value along the x axis: `DX` for a translate or offset, `SX` for a
    /// scale.
    pub dx: f32,
    /// The value along the y axis: `DY` for a translate or offset, `SY` for a
    /// scale.
    pub dy: f32,
}

/// The parameter a state record carries in its flags field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct EmfPlusFlagValue {
    /// The value, extracted with the record type's own mask.
    pub value: u16,
    /// The mask that extracts it from the flags field.
    pub mask: u16,
}

/// A point array in one of the three forms an EMF+ record can use.
#[derive(Debug, Clone, PartialEq)]
pub enum EmfPlusPointData {
    /// `EmfPlusPointR` pairs, selected by the P flag.
    Relative(Vec<PointR>),
    /// `EmfPlusPoint` pairs, selected by the C flag.
    Compressed(Vec<PointS>),
    /// `EmfPlusPointF` pairs, the uncompressed absolute form.
    Float(Vec<PointF>),
}

/// A rectangle array in one of the two forms an EMF+ record can use.
#[derive(Debug, Clone, PartialEq)]
pub enum EmfPlusRectData {
    /// `EmfPlusRect` values, selected by the C flag.
    Compressed(Vec<RectC>),
    /// `EmfPlusRectF` values, the uncompressed form.
    Float(Vec<RectF>),
}

/// One bounding rectangle in either of the two forms an EMF+ record can use.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum EmfPlusRect {
    /// An `EmfPlusRect`, selected by the C flag.
    Compressed(RectC),
    /// An `EmfPlusRectF`, the uncompressed form.
    Float(RectF),
}

impl EmfPlusRect {
    /// The rectangle as single-precision bounds.
    pub fn to_rect_f(&self) -> RectF {
        match *self {
            Self::Compressed(rect) => RectF {
                x: f32::from(rect.x),
                y: f32::from(rect.y),
                width: f32::from(rect.width),
                height: f32::from(rect.height),
            },
            Self::Float(rect) => rect,
        }
    }
}

/// DrawPath shares the four-byte layout but has a PenId and no S flag.
fn read_brush_id(record: &EmfPlusRecord, reader: &mut Reader<'_>) -> Option<EmfPlusBrushId> {
    if record.data_size < 4 {
        return None;
    }
    if record.record_type != EMF_PLUS_DRAW_PATH && record.flags & FLAG_SOLID_COLOR != 0 {
        EmfPlusArgb::read(reader).map(EmfPlusBrushId::SolidColor)
    } else {
        reader.read_u32().ok().map(EmfPlusBrushId::Object)
    }
}

/// Reads an `EmfPlusHeader` body.
fn read_header(record: &EmfPlusRecord, reader: &mut Reader<'_>) -> Option<EmfPlusHeader> {
    if record.data.len() < 16 {
        return None;
    }
    Some(EmfPlusHeader {
        version: reader.read_u32().ok()?,
        emf_plus_flags: reader.read_u32().ok()?,
        logical_dpi_x: reader.read_u32().ok()?,
        logical_dpi_y: reader.read_u32().ok()?,
        dual: record.flags & FLAG_DUAL != 0,
    })
}

/// Only the fill forms of these shared drawing layouts start with BrushId.
fn read_optional_brush_id(
    record: &EmfPlusRecord,
    reader: &mut Reader<'_>,
) -> Option<Option<EmfPlusBrushId>> {
    if matches!(
        record.record_type,
        EMF_PLUS_FILL_RECTS
            | EMF_PLUS_FILL_POLYGON
            | EMF_PLUS_FILL_ELLIPSE
            | EMF_PLUS_FILL_PIE
            | EMF_PLUS_FILL_CLOSED_CURVE
    ) {
        read_brush_id(record, reader).map(Some)
    } else {
        Some(None)
    }
}

/// Reads the fixed part shared by the point-array records.
fn read_points(record: &EmfPlusRecord, reader: &mut Reader<'_>) -> Option<EmfPlusPoints> {
    let brush_id = read_optional_brush_id(record, reader)?;
    let count = reader.read_u32().ok()?;
    let points = read_point_data(record, reader, count)?;
    Some(EmfPlusPoints {
        brush_id,
        count,
        points,
    })
}

/// Reads a point array in the form the record's flags select.
fn read_point_data(
    record: &EmfPlusRecord,
    reader: &mut Reader<'_>,
    count: u32,
) -> Option<EmfPlusPointData> {
    let count = usize::try_from(count).ok()?;
    if record.relative() {
        read_values(reader, count, PointR::MIN_SIZE, PointR::read).map(EmfPlusPointData::Relative)
    } else if record.compressed() {
        read_values(reader, count, PointS::SIZE, PointS::read).map(EmfPlusPointData::Compressed)
    } else {
        read_values(reader, count, PointF::SIZE, PointF::read).map(EmfPlusPointData::Float)
    }
}

/// Reads the fixed part shared by the rectangle-array records.
fn read_rects(record: &EmfPlusRecord, reader: &mut Reader<'_>) -> Option<EmfPlusRects> {
    let brush_id = read_optional_brush_id(record, reader)?;
    let count = reader.read_u32().ok()?;
    let count_usize = usize::try_from(count).ok()?;
    let rects = if record.compressed() {
        read_values(reader, count_usize, RectC::SIZE, RectC::read)
            .map(EmfPlusRectData::Compressed)?
    } else {
        read_values(reader, count_usize, RectF::SIZE, RectF::read).map(EmfPlusRectData::Float)?
    };
    Some(EmfPlusRects {
        brush_id,
        count,
        rects,
    })
}

/// Reads an `EmfPlusDrawCurve` body.
///
/// MS-EMFPLUS section 2.3.4.5 states the point count after the spline
/// parameters, so the point array is read from that count.
fn read_curve(record: &EmfPlusRecord, reader: &mut Reader<'_>) -> Option<EmfPlusCurve> {
    let tension = reader.read_f32().ok()?;
    let offset = reader.read_u32().ok()?;
    let num_segments = reader.read_u32().ok()?;
    let count = reader.read_u32().ok()?;
    let points = read_point_data(record, reader, count)?;
    Some(EmfPlusCurve {
        tension,
        offset,
        num_segments,
        count,
        points,
    })
}

/// Reads a closed-curve record, drawn or filled.
fn read_closed_curve(
    record: &EmfPlusRecord,
    reader: &mut Reader<'_>,
) -> Option<EmfPlusClosedCurve> {
    let brush_id = read_optional_brush_id(record, reader)?;
    let tension = reader.read_f32().ok()?;
    let count = reader.read_u32().ok()?;
    let points = read_point_data(record, reader, count)?;
    Some(EmfPlusClosedCurve {
        brush_id,
        tension,
        count,
        points,
    })
}

/// Reads a rectangle in the form the record's flags select.
fn read_rect(record: &EmfPlusRecord, reader: &mut Reader<'_>) -> Option<EmfPlusRect> {
    if record.compressed() {
        RectC::read(reader).ok().map(EmfPlusRect::Compressed)
    } else {
        RectF::read(reader).ok().map(EmfPlusRect::Float)
    }
}

/// Reads an `EmfPlusDrawEllipse` or `EmfPlusFillEllipse` body.
fn read_ellipse(record: &EmfPlusRecord, reader: &mut Reader<'_>) -> Option<EmfPlusEllipse> {
    let brush_id = read_optional_brush_id(record, reader)?;
    Some(EmfPlusEllipse {
        brush_id,
        rect: read_rect(record, reader)?,
    })
}

/// Reads an arc or pie body.
fn read_arc(record: &EmfPlusRecord, reader: &mut Reader<'_>) -> Option<EmfPlusArc> {
    let brush_id = read_optional_brush_id(record, reader)?;
    let start_angle = reader.read_f32().ok()?;
    let sweep_angle = reader.read_f32().ok()?;
    Some(EmfPlusArc {
        brush_id,
        start_angle,
        sweep_angle,
        rect: read_rect(record, reader)?,
    })
}

/// Reads an `EmfPlusDrawImage` body.
fn read_image(record: &EmfPlusRecord, reader: &mut Reader<'_>) -> Option<EmfPlusImage> {
    let image_attributes_id = reader.read_u32().ok()?;
    let src_unit = reader.read_i32().ok()?;
    let src_rect = RectF::read(reader).ok()?;
    Some(EmfPlusImage {
        image_attributes_id,
        src_unit,
        src_rect,
        destination: read_rect(record, reader)?,
    })
}

/// Reads an `EmfPlusDrawImagePoints` body.
fn read_image_points(
    record: &EmfPlusRecord,
    reader: &mut Reader<'_>,
) -> Option<EmfPlusImagePoints> {
    let image_attributes_id = reader.read_u32().ok()?;
    let src_unit = reader.read_i32().ok()?;
    let src_rect = RectF::read(reader).ok()?;
    let count = reader.read_u32().ok()?;
    let points = read_point_data(record, reader, count)?;
    Some(EmfPlusImagePoints {
        image_attributes_id,
        src_unit,
        src_rect,
        count,
        points,
    })
}

/// Reads an `EmfPlusDrawString` body.
fn read_string(_record: &EmfPlusRecord, reader: &mut Reader<'_>) -> Option<EmfPlusString> {
    let brush_id = reader.read_u32().ok()?;
    let format_id = reader.read_u32().ok()?;
    let length = reader.read_u32().ok()?;
    let layout = RectF::read(reader).ok()?;
    let units = read_values(reader, usize::try_from(length).ok()?, 2, |reader| {
        reader.read_u16()
    })?;
    Some(EmfPlusString {
        brush_id,
        format_id,
        length,
        layout,
        text: String::from_utf16_lossy(&units),
    })
}

/// Reads an `EmfPlusDrawDriverString` body.
fn read_driver_string(
    _record: &EmfPlusRecord,
    reader: &mut Reader<'_>,
) -> Option<EmfPlusDriverString> {
    let brush_id = reader.read_u32().ok()?;
    let options_flags = reader.read_u32().ok()?;
    let matrix_present = reader.read_u32().ok()?;
    let glyph_count = reader.read_u32().ok()?;
    let count = usize::try_from(glyph_count).ok()?;
    let glyphs = read_values(reader, count, 2, |reader| reader.read_u16())?;
    let glyph_positions = read_values(reader, count, PointF::SIZE, PointF::read)?;
    let transform = if matrix_present == 1 {
        read_xform(reader)
    } else {
        None
    };
    Some(EmfPlusDriverString {
        brush_id,
        options_flags,
        matrix_present,
        glyph_count,
        glyphs,
        glyph_positions,
        transform,
    })
}

/// Reads an `EmfPlusTransformMatrix`.
fn read_xform(reader: &mut Reader<'_>) -> Option<XForm> {
    Some(XForm {
        m11: reader.read_f32().ok()?,
        m12: reader.read_f32().ok()?,
        m21: reader.read_f32().ok()?,
        m22: reader.read_f32().ok()?,
        dx: reader.read_f32().ok()?,
        dy: reader.read_f32().ok()?,
    })
}

/// Reads two floats that move or scale a transform.
fn read_delta(reader: &mut Reader<'_>) -> Option<EmfPlusDelta> {
    Some(EmfPlusDelta {
        dx: reader.read_f32().ok()?,
        dy: reader.read_f32().ok()?,
    })
}

/// Reads an `EmfPlusRectF`.
fn read_rect_f(reader: &mut Reader<'_>) -> Option<RectF> {
    RectF::read(reader).ok()
}

/// Reads an `EmfPlusBeginContainer` body.
fn read_begin_container(
    record: &EmfPlusRecord,
    reader: &mut Reader<'_>,
) -> Option<EmfPlusBeginContainer> {
    Some(EmfPlusBeginContainer {
        page_unit: (record.flags & 0x00FF) as u8,
        destination: read_rect_f(reader)?,
        source: read_rect_f(reader)?,
        stack_index: reader.read_u32().ok()?,
    })
}

/// Reads the fixed brush fields, excluding any record padding.
fn read_brush(data: &[u8]) -> Option<EmfPlusBrush> {
    let mut reader = Reader::new(data);
    let version = reader.read_u32().ok()?;
    match reader.read_u32().ok()? {
        0 if data.len() == 12 => Some(EmfPlusBrush::SolidColor {
            version,
            color: EmfPlusArgb::read(&mut reader)?,
        }),
        1 if data.len() == 20 => Some(EmfPlusBrush::HatchFill {
            version,
            style: reader.read_u32().ok()?,
            foreground: EmfPlusArgb::read(&mut reader)?,
            background: EmfPlusArgb::read(&mut reader)?,
        }),
        4 => {
            let brush = EmfPlusBrush::LinearGradient {
                version,
                flags: reader.read_u32().ok()?,
                wrap_mode: reader.read_i32().ok()?,
                rect: RectF::read(&mut reader).ok()?,
                start_color: EmfPlusArgb::read(&mut reader)?,
                end_color: EmfPlusArgb::read(&mut reader)?,
            };
            reader.take(8).ok()?; // Reserved1 and Reserved2 precede any optional data.
            Some(brush)
        }
        _ => None,
    }
}

/// Keeps the raw envelope for partial, unsupported or truncated objects.
fn read_object(record: &EmfPlusRecord, reader: &mut Reader<'_>) -> Option<EmfPlusBody> {
    let object_type = ((record.flags & 0x7F00) >> 8) as u8;
    let continued = record.flags & FLAG_OBJECT_CONTINUED != 0;
    if object_type == 1 && !continued && !record.is_object_tail {
        if let Some(brush) = read_brush(record.data.get(..record.data_size as usize)?) {
            return Some(EmfPlusBody::Brush(brush));
        }
    }
    let total_object_size = if continued {
        Some(reader.read_u32().ok()?)
    } else {
        None
    };
    Some(EmfPlusBody::Object(EmfPlusObjectBody {
        object_type,
        continued,
        total_object_size,
        data: reader.take(reader.remaining()).ok()?.to_vec(),
    }))
}

/// Reads an `EmfPlusSerializableObject` body.
fn read_serializable_object(
    record: &EmfPlusRecord,
    reader: &mut Reader<'_>,
) -> Option<EmfPlusSerializableObject> {
    if record.data.len() < 20 {
        return None;
    }
    let mut guid = [0; 16];
    guid.copy_from_slice(reader.take(16).ok()?);
    Some(EmfPlusSerializableObject {
        guid,
        total_object_size: reader.read_u32().ok()?,
        data: reader.take(reader.remaining()).ok()?.to_vec(),
    })
}

fn read_ts_graphics(
    record: &EmfPlusRecord,
    reader: &mut Reader<'_>,
) -> Option<EmfPlusSetTsGraphics> {
    if record.data_size as usize != reader.remaining() {
        return None;
    }
    let graphics = EmfPlusSetTsGraphics {
        anti_alias_mode: reader.read_u8().ok()?,
        text_render_hint: reader.read_u8().ok()?,
        compositing_mode: reader.read_u8().ok()?,
        compositing_quality: reader.read_u8().ok()?,
        render_origin_x: reader.read_i16().ok()?,
        render_origin_y: reader.read_i16().ok()?,
        text_contrast: reader.read_u16().ok()?,
        filter_type: reader.read_u8().ok()?,
        pixel_offset: reader.read_u8().ok()?,
        world_to_device: read_xform(reader)?,
        vga_palette: record.flags & 2 != 0,
        palette: if record.flags & 1 != 0 {
            let style_flags = reader.read_u32().ok()?;
            let count = usize::try_from(reader.read_u32().ok()?).ok()?;
            let entries = read_values(reader, count, 4, |r| r.read_u32())?;
            Some(EmfPlusPalette {
                style_flags,
                entries,
            })
        } else {
            None
        },
    };
    (reader.remaining() == 0).then_some(graphics)
}

fn read_ts_clip(record: &EmfPlusRecord, reader: &mut Reader<'_>) -> Option<EmfPlusSetTsClip> {
    let count = record.flags & 0x7FFF;
    let size = record.data_size as usize;
    if record.compressed() {
        // MS-EMFPLUS 2.3.8.1 describes four one- or two-byte deltas per rectangle.
        let deltas = usize::from(count) * 4;
        if !size.is_multiple_of(4) || !(deltas..=2 * deltas).contains(&size) {
            return None;
        }
        Some(EmfPlusSetTsClip::Compressed {
            count,
            data: reader.take(size).ok()?.to_vec(),
        })
    } else {
        if size != usize::from(count) * RectC::SIZE || reader.remaining() != size {
            return None;
        }
        read_values(reader, usize::from(count), RectC::SIZE, RectC::read)
            .map(EmfPlusSetTsClip::Rects)
    }
}

/// The parameter a state record carries in its flags field, with the mask
/// MS-EMFPLUS gives that record type.
fn flag_value(record: &EmfPlusRecord) -> EmfPlusFlagValue {
    let (mask, shift) = match record.record_type() {
        EMF_PLUS_SET_ANTI_ALIAS_MODE => (0x00FE, 1),
        EMF_PLUS_SET_TEXT_RENDERING_HINT
        | EMF_PLUS_SET_INTERPOLATION_MODE
        | EMF_PLUS_SET_PIXEL_OFFSET_MODE
        | EMF_PLUS_SET_COMPOSITING_MODE
        | EMF_PLUS_SET_COMPOSITING_QUALITY => (0x00FF, 0),
        EMF_PLUS_SET_TEXT_CONTRAST => (0x0FFF, 0),
        EMF_PLUS_SET_CLIP_PATH | EMF_PLUS_SET_CLIP_REGION => (0x0F00, 8),
        _ => (0x0000, 0),
    };
    EmfPlusFlagValue {
        value: (record.flags & mask) >> shift,
        mask,
    }
}

/// Reads `count` values of at least `element_size` bytes, bounding the allocation by
/// the bytes that are actually left.
fn read_values<T>(
    reader: &mut Reader<'_>,
    count: usize,
    element_size: usize,
    mut read_one: impl FnMut(&mut Reader<'_>) -> Result<T, ParseError>,
) -> Option<Vec<T>> {
    let needed = count.checked_mul(element_size)?;
    if needed > reader.remaining() {
        return None;
    }
    let mut values = Vec::with_capacity(count);
    for _ in 0..count {
        values.push(read_one(reader).ok()?);
    }
    Some(values)
}

/// An unfinished chain of adjacent EmfPlusObject records (MS-EMFPLUS 2.3.5.1).
#[derive(Debug, Clone, PartialEq, Eq)]
struct PendingObject {
    // The object type and table index together identify the chain.
    identity: u16,
    total: u32,
    remaining: u32,
}

/// The EMF+ records carried by one EMF metafile, in the order the comments
/// that hold them appear.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EmfPlusStream {
    records: Vec<EmfPlusRecord>,
    framed_bytes: usize,
    pending_object: Option<PendingObject>,
}

impl EmfPlusStream {
    /// An empty stream, used while the first comment is being read.
    pub(crate) fn empty() -> Self {
        Self::default()
    }

    /// Track fragments across comment boundaries without assembling the object.
    /// A new identity or an intervening record ends the previous chain.
    fn track_object_fragments(&mut self, record: &mut EmfPlusRecord) {
        let previous = self.pending_object.take();
        if record.record_type != EMF_PLUS_OBJECT {
            return;
        }
        let identity = record.flags & !FLAG_OBJECT_CONTINUED;
        let previous = previous.filter(|part| part.identity == identity);
        if record.flags & FLAG_OBJECT_CONTINUED == 0 {
            record.is_object_tail = previous.is_some();
            return;
        }

        // Count only object bytes, excluding TotalObjectSize and frame padding.
        let Some(length) = record.data_size.checked_sub(4) else {
            return;
        };
        let Ok(total) = crate::reader::peek_u32(&record.data, 0) else {
            return;
        };
        let remaining = previous
            .filter(|part| part.total == total)
            .map_or(total, |part| part.remaining);
        // Some writers set C even on the fragment that completes the object.
        if length < remaining {
            self.pending_object = Some(PendingObject {
                identity,
                total,
                remaining: remaining - length,
            });
        }
    }

    /// Frames the EMF+ records of one `EMR_COMMENT_EMFPLUS` payload.
    ///
    /// A record that runs past the end of its comment is malformed rather than
    /// split, because MS-EMF section 2.3.3.2 requires whole EMF+ records inside
    /// each comment.
    pub(crate) fn extend_from_comment(&mut self, payload: &[u8]) -> Result<(), ParseError> {
        let base = self.framed_bytes;
        let mut offset = 0;
        while offset < payload.len() {
            let remaining = payload.len() - offset;
            if remaining < RECORD_HEADER_SIZE {
                return Err(ParseError::InvalidEmfPlus {
                    offset: base + offset,
                    reason: "the record header needs 12 bytes",
                });
            }
            let record_type = crate::reader::peek_u16(payload, offset)?;
            let flags = crate::reader::peek_u16(payload, offset + 2)?;
            let size = crate::reader::peek_u32(payload, offset + 4)?;
            let data_size = crate::reader::peek_u32(payload, offset + 8)?;
            if size < RECORD_HEADER_SIZE as u32 {
                return Err(ParseError::InvalidEmfPlus {
                    offset: base + offset,
                    reason: "the record size is below 12 bytes",
                });
            }
            if size % 4 != 0 {
                return Err(ParseError::InvalidEmfPlus {
                    offset: base + offset,
                    reason: "the record size is not a multiple of 4",
                });
            }
            if data_size > size - RECORD_HEADER_SIZE as u32 {
                return Err(ParseError::InvalidEmfPlus {
                    offset: base + offset,
                    reason: "the data size exceeds the record size",
                });
            }
            let size = size as usize;
            if size > remaining {
                return Err(ParseError::InvalidEmfPlus {
                    offset: base + offset,
                    reason: "the record runs past the end of its comment",
                });
            }
            let data = payload[offset + RECORD_HEADER_SIZE..offset + size].to_vec();
            let mut record = EmfPlusRecord {
                record_type,
                flags,
                size: size as u32,
                data_size,
                data,
                is_object_tail: false,
            };
            self.track_object_fragments(&mut record);
            self.records.push(record);
            offset += size;
        }
        self.framed_bytes += offset;
        Ok(())
    }

    /// Every framed record, in stream order.
    pub fn records(&self) -> &[EmfPlusRecord] {
        &self.records
    }

    /// Number of framed records.
    pub fn record_count(&self) -> usize {
        self.records.len()
    }

    /// The stream's `EmfPlusHeader`, when the first record is one.
    pub fn header(&self) -> Option<EmfPlusHeader> {
        let first = self.records.first()?;
        if first.record_type != EMF_PLUS_HEADER {
            return None;
        }
        match first.body() {
            EmfPlusBody::Header(header) => Some(header),
            _ => None,
        }
    }

    /// True when the stream's header marks the metafile as EMF+ Dual, which
    /// means the EMF records alone also describe the graphics content.
    pub fn is_dual(&self) -> bool {
        self.header().is_some_and(|header| header.dual)
    }

    /// Concatenates the framed records back into an EMF+ byte stream.
    ///
    /// Writing into a `Vec<u8>` has no error path, and this method has no way
    /// to report one, so the sink's result is dropped deliberately.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut bytes = Vec::new();
        for record in &self.records {
            let _ = record.write_to(&mut bytes);
        }
        bytes
    }
}
