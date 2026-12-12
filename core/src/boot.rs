//! The boot animation: assets/boot.gif, drawn frame by frame.

use std::time::Duration;

use crate::ui::{Canvas, Color, rgb};

static GIF: &[u8] = include_bytes!("../../assets/boot.gif");

pub struct BootAnimation {
    decoder: gif::Decoder<&'static [u8]>,
    palette: Vec<Color>, // for the frames without one of their own
}

impl BootAnimation {
    pub fn new() -> Result<Self, gif::DecodingError> {
        // Ask for palette indexes instead of RGBA: a quarter of the RAM
        let mut options = gif::DecodeOptions::new();
        options.set_color_output(gif::ColorOutput::Indexed);
        let decoder = options.read_info(GIF)?;
        let palette = colors(decoder.global_palette().unwrap_or_default());
        Ok(Self { decoder, palette })
    }

    /// Draws the next frame over the last one. Returns how long to show it, or None after the last frame.
    pub fn next_frame(&mut self, canvas: &mut Canvas) -> Option<Duration> {
        let frame = self.decoder.read_next_frame().ok()??;
        let own_palette = frame.palette.as_deref().map(colors);
        let palette = own_palette.as_ref().unwrap_or(&self.palette);

        let width = frame.width.max(1) as usize;
        for (y, row) in frame.buffer.chunks_exact(width).enumerate() {
            for (x, &index) in row.iter().enumerate() {
                // A frame only stores what changed: the rest is transparent
                if frame.transparent != Some(index)
                    && let Some(&color) = palette.get(index as usize)
                {
                    canvas.pixel(frame.left as i32 + x as i32, frame.top as i32 + y as i32, color);
                }
            }
        }
        Some(Duration::from_millis(frame.delay as u64 * 10))
    }
}

fn colors(palette: &[u8]) -> Vec<Color> {
    palette.chunks_exact(3).map(|c| rgb(u32::from_be_bytes([0, c[0], c[1], c[2]]))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_whole_gif_decodes() {
        let mut canvas = Canvas::new();
        let mut animation = BootAnimation::new().unwrap();
        let mut length = Duration::ZERO;
        while let Some(delay) = animation.next_frame(&mut canvas) {
            length += delay;
        }
        assert!(length > Duration::from_secs(1), "{length:?}");
        assert!(canvas.pixels().iter().any(|&pixel| pixel != crate::ui::BLACK));
    }
}
