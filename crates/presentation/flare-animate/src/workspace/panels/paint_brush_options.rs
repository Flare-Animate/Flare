//! The Paint Brush's tool options: its width, how light a touch makes the line, and the tapers at
//! its two ends. The stroke colour and the stabilizer are the tools' shared ones.

use egui::Ui;
use flare_tools::paint_brush::SIZE_RANGE;
use flare_ui::chrome;

use crate::workspace::Workspace;

/// The longest taper the options offer, in stage units, as the Brush's.
const MAX_TAPER_OPTION: f64 = 500.0;

impl Workspace {
    pub(super) fn paint_brush_options(&mut self, ui: &mut Ui) {
        self.art_brush_options(ui);
        let mut options = self.paint_brush;
        let mut size = options.size;
        let label = tr!(self, "opt-size");
        chrome::slider(ui, &label, &mut size, SIZE_RANGE, " px", true);
        options.size = size;
        let mut light = options.light;
        let label = tr!(self, "opt-light-touch");
        chrome::slider(ui, &label, &mut light, 0.0..=1.0, "", false);
        options.light = light;
        let (mut start, mut end) = (options.taper.start(), options.taper.end());
        let label = tr!(self, "opt-taper-start");
        chrome::slider(ui, &label, &mut start, 0.0..=MAX_TAPER_OPTION, " px", false);
        let label = tr!(self, "opt-taper-end");
        chrome::slider(ui, &label, &mut end, 0.0..=MAX_TAPER_OPTION, " px", false);
        options.taper = flare_tools::brush::Taper::new(start, end);
        self.paint_brush = options;
    }
}
