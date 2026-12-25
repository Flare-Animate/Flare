//! Work on the pixels of bitmaps, on a worker of its own: the Magic Wand's picking and clearing
//! take a quarter of a second on the largest bitmap a document may hold (see PERFORMANCE.md),
//! too long to hold up the window, a Blur, Smudge or Raster Brush drag builds a new bitmap as it
//! goes, and Convert to Bitmap draws the selection and hashes the picture it makes.

use std::sync::Arc;

use emath::Pos2;
use flare_commands::Command;
use flare_core::SceneId;
use flare_document::Document;
use flare_tools::magic_wand::{self, Combine, Mask, Smoothing, WandSelection, WandSettings};
use flare_tools::ops::SpanRef;

use crate::blend::{BlendJob, LiveBlend, run_blend};
use crate::jobs::Done;

/// The longest side of the picture of a wand selection drawn over the stage.
pub const WAND_PREVIEW_SIDE: u32 = 1024;

pub enum PixelJob {
    /// A click of the wand at `point` (in the coordinates of the timeline edited) at `frame`,
    /// combined with `current` as `combine` says.
    WandPick {
        id: u64,
        document: Arc<Document>,
        scene: SceneId,
        frame: u32,
        point: Pos2,
        settings: WandSettings,
        combine: Combine,
        current: Option<WandSelection>,
    },
    /// The commands that clear the pixels of `selection` in `document`.
    WandClear {
        id: u64,
        document: Arc<Document>,
        scene: SceneId,
        selection: WandSelection,
        smoothing: Smoothing,
    },
    /// A Blur, Smudge or Raster Brush drag.
    Blend(BlendJob),
    /// Convert to Bitmap: the edit that turns `selection` into one bitmap named `name`, drawn
    /// `scale` pixels to a stage unit as it shows at `frame`.
    ToBitmap {
        id: u64,
        document: Arc<Document>,
        scene: SceneId,
        frame: u32,
        selection: Vec<SpanRef>,
        scale: u32,
        name: String,
    },
    /// Storing the library's bitmaps as `compression` says (all of them): a JPEG a frame of video
    /// takes about 10 ms to make, so a library of them takes seconds.
    CompressBitmaps {
        id: u64,
        document: Arc<Document>,
        compression: flare_tools::library::Compression,
    },
    /// Freeze Effects for Export (`freeze_effects`): the frames `targets` select, pictures drawn
    /// `scale` pixels to a stage unit and named `name`.
    Freeze {
        id: u64,
        document: Arc<Document>,
        scene: SceneId,
        targets: Vec<flare_tools::freeze::FreezeTarget>,
        scale: u32,
        name: String,
    },
    /// Converting a layer between vector and raster (`convert_layer`), its paintings named `name`.
    ConvertLayer {
        id: u64,
        document: Arc<Document>,
        scene: SceneId,
        layer: flare_core::LayerId,
        raster: bool,
        name: String,
    },
}

/// What a wand click picked, with a picture of it small enough to draw every frame.
#[derive(Debug, Clone, PartialEq)]
pub struct WandPicked {
    pub selection: WandSelection,
    pub preview: Mask,
}

/// What the pixels worker keeps between jobs: the Blur or Smudge stroke being laid.
#[derive(Default)]
pub(crate) struct Pixels {
    blend: Option<LiveBlend>,
}

impl Pixels {
    /// Runs `job`, giving what the window is to hear (a step of a stroke may give nothing).
    pub(crate) fn run(&mut self, job: PixelJob) -> Vec<Done> {
        match job {
            PixelJob::Blend(job) => run_blend(&mut self.blend, job),
            PixelJob::ToBitmap {
                id,
                document,
                scene,
                frame,
                selection,
                scale,
                name,
            } => {
                let result = crate::to_bitmap::convert_to_bitmap(
                    &document, scene, frame, &selection, scale, &name,
                )
                .map_err(|e| e.to_string());
                vec![Done::ToBitmapMade {
                    id,
                    document,
                    result,
                }]
            }
            PixelJob::CompressBitmaps {
                id,
                document,
                compression,
            } => {
                let result =
                    flare_tools::library::set_bitmap_compression(&document, &[], compression)
                        .map_err(|e| e.to_string());
                vec![Done::BitmapsCompressed {
                    id,
                    document,
                    result,
                }]
            }
            PixelJob::Freeze {
                id,
                document,
                scene,
                targets,
                scale,
                name,
            } => {
                let result =
                    crate::freeze::freeze_effects(&document, scene, &targets, scale, &name)
                        .map_err(|e| e.to_string());
                vec![Done::Frozen {
                    id,
                    document,
                    result,
                }]
            }
            PixelJob::ConvertLayer {
                id,
                document,
                scene,
                layer,
                raster,
                name,
            } => {
                let result =
                    crate::layer_convert::convert_layer(&document, scene, layer, raster, &name)
                        .map_err(|e| e.to_string());
                vec![Done::LayerConverted {
                    id,
                    document,
                    result,
                }]
            }
            PixelJob::WandPick {
                id,
                document,
                scene,
                frame,
                point,
                settings,
                combine,
                current,
            } => {
                let result =
                    magic_wand::click(&document, scene, frame, point, &settings, combine, current)
                        .map(|picked| {
                            picked.map(|selection| WandPicked {
                                preview: selection.mask.preview(WAND_PREVIEW_SIDE),
                                selection,
                            })
                        })
                        .map_err(|e| e.to_string());
                vec![Done::WandPicked { id, result }]
            }
            PixelJob::WandClear {
                id,
                document,
                scene,
                selection,
                smoothing,
            } => {
                let result: Result<Vec<Command>, String> =
                    magic_wand::clear(&document, scene, &selection, smoothing)
                        .map_err(|e| e.to_string());
                vec![Done::WandCleared {
                    id,
                    document,
                    result,
                }]
            }
        }
    }
}
