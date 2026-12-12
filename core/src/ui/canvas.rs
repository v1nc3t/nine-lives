use std::convert::Infallible;

use embedded_graphics::mono_font::ascii::{FONT_6X10, FONT_7X13, FONT_7X13_BOLD, FONT_9X15, FONT_9X15_BOLD, FONT_10X20};
use embedded_graphics::mono_font::{MonoFont, MonoTextStyle};
use embedded_graphics::pixelcolor::Rgb565;
use embedded_graphics::pixelcolor::raw::RawU16;
use embedded_graphics::prelude::*;
use embedded_graphics::primitives::{Circle, Line, PrimitiveStyle, Rectangle};
use embedded_graphics::text::{Alignment, Baseline, Text, TextStyleBuilder};

pub const WIDTH: i32 = 240;
pub const HEIGHT: i32 = 135;

pub type Color = Rgb565;

const fn raw(value: u16) -> Color {
    Rgb565::new((value >> 11) as u8, (value >> 5 & 0x3F) as u8, (value & 0x1F) as u8)
}

pub const BLACK: Color = raw(0x0000);
pub const WHITE: Color = raw(0xFFFF);
pub const RED: Color = raw(0xF800);
pub const GREEN: Color = raw(0x07E0);
pub const LIGHT_GREY: Color = raw(0xD69A);
pub const GREY: Color = raw(0x7BEF);
pub const DARK_GREY: Color = raw(0x2104);

/// Turns 0xRRGGBB into a screen color, which has 5 bits of red, 6 of green and 5 of blue.
pub const fn rgb(color: u32) -> Color {
    Rgb565::new((color >> 19 & 0x1F) as u8, (color >> 10 & 0x3F) as u8, (color >> 3 & 0x1F) as u8)
}

/// A rectangle on the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Area {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Area {
    pub const fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self { x, y, w, h }
    }

    pub const fn right(&self) -> i32 {
        self.x + self.w
    }

    pub const fn bottom(&self) -> i32 {
        self.y + self.h
    }

    pub const fn center_x(&self) -> i32 {
        self.x + self.w / 2
    }

    pub const fn center_y(&self) -> i32 {
        self.y + self.h / 2
    }

    fn rectangle(&self) -> Rectangle {
        Rectangle::new(Point::new(self.x, self.y), Size::new(self.w.max(0) as u32, self.h.max(0) as u32))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Font {
    /// Hints and file previews, 6 pixels per character.
    Small,
    /// Status bar and page bar, 7 pixels.
    Medium,
    MediumBold,
    /// Rows and popup titles, 9 pixels.
    Normal,
    /// The page name on the home screen, 18 pixels.
    Title,
    /// The clock while asleep, 40 pixels.
    Huge,
}

impl Font {
    /// The font, and how many times bigger to draw it.
    fn parts(self) -> (&'static MonoFont<'static>, i32) {
        match self {
            Font::Small => (&FONT_6X10, 1),
            Font::Medium => (&FONT_7X13, 1),
            Font::MediumBold => (&FONT_7X13_BOLD, 1),
            Font::Normal => (&FONT_9X15, 1),
            Font::Title => (&FONT_9X15_BOLD, 2),
            Font::Huge => (&FONT_10X20, 4),
        }
    }

    /// Width of one character. Every character of a font is as wide as the next.
    pub fn char_width(self) -> i32 {
        let (font, scale) = self.parts();
        font.character_size.width as i32 * scale
    }

    pub fn width(self, text: &str) -> i32 {
        text.chars().count() as i32 * self.char_width()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
    Right,
}

/// The picture of the whole screen, in RAM (64 KB). Views draw here, and [`Canvas::flush`] sends it to the screen in one go,
/// so nothing flickers however much is redrawn.
pub struct Canvas {
    pixels: Vec<Color>,
    sent: Vec<Option<u32>>, // a hash of each row as the screen shows it; None: not known
    /// The theme color, for frames, selections and cursors.
    pub accent: Color,
}

impl Default for Canvas {
    fn default() -> Self {
        Self::new()
    }
}

impl Canvas {
    pub fn new() -> Self {
        Self { pixels: vec![BLACK; (WIDTH * HEIGHT) as usize], sent: vec![None; HEIGHT as usize], accent: WHITE }
    }

    pub fn clear(&mut self) {
        self.pixels.fill(BLACK);
    }

    pub fn pixels(&self) -> &[Color] {
        &self.pixels
    }

    pub fn pixel(&mut self, x: i32, y: i32, color: Color) {
        if (0..WIDTH).contains(&x) && (0..HEIGHT).contains(&y) {
            self.pixels[(y * WIDTH + x) as usize] = color;
        }
    }

    pub fn fill(&mut self, area: Area, color: Color) {
        let left = area.x.clamp(0, WIDTH) as usize;
        let right = area.right().clamp(0, WIDTH) as usize;
        for y in area.y.max(0)..area.bottom().min(HEIGHT) {
            let row = y as usize * WIDTH as usize;
            if left < right {
                self.pixels[row + left..row + right].fill(color);
            }
        }
    }

    /// The outline of a rectangle, 1 pixel wide.
    pub fn outline(&mut self, area: Area, color: Color) {
        let style = PrimitiveStyle::with_stroke(color, 1);
        let Ok(()) = area.rectangle().into_styled(style).draw(self);
    }

    pub fn line(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, color: Color) {
        let style = PrimitiveStyle::with_stroke(color, 1);
        let Ok(()) = Line::new(Point::new(x0, y0), Point::new(x1, y1)).into_styled(style).draw(self);
    }

    pub fn disc(&mut self, x: i32, y: i32, radius: i32, color: Color) {
        let circle = Circle::with_center(Point::new(x, y), (radius * 2 + 1) as u32);
        let Ok(()) = circle.into_styled(PrimitiveStyle::with_fill(color)).draw(self);
    }

    /// One line of text. `y` is the middle of the line; `x` is its left end, middle or right end, depending on `align`.
    pub fn text(&mut self, text: &str, x: i32, y: i32, font: Font, align: Align, color: Color) {
        let (mono, scale) = font.parts();
        let alignment = match align {
            Align::Left => Alignment::Left,
            Align::Center => Alignment::Center,
            Align::Right => Alignment::Right,
        };
        let style = TextStyleBuilder::new().alignment(alignment).baseline(Baseline::Middle).build();
        let origin = Point::new(x, y);
        let text = Text::with_text_style(text, origin, MonoTextStyle::new(mono, color), style);
        let Ok(_) = text.draw(&mut Scaled { canvas: self, origin, scale });
    }

    /// Sends the rows that changed since the last time to the screen.
    pub fn flush<D: DrawTarget<Color = Color>>(&mut self, screen: &mut D) -> Result<(), D::Error> {
        let width = WIDTH as usize;
        let mut changed: Option<usize> = None; // first row of the run of changed rows that is being collected
        for y in 0..=HEIGHT as usize {
            let is_changed = y < HEIGHT as usize && {
                let hash = row_hash(&self.pixels[y * width..(y + 1) * width]);
                self.sent[y].replace(hash) != Some(hash)
            };
            match (changed, is_changed) {
                (None, true) => changed = Some(y),
                (Some(first), false) => {
                    let area = Area::new(0, first as i32, WIDTH, (y - first) as i32);
                    let pixels = self.pixels[first * width..y * width].iter().copied();
                    screen.fill_contiguous(&area.rectangle(), pixels)?;
                    changed = None;
                }
                _ => {}
            }
        }
        Ok(())
    }

    /// Forgets what the screen shows, so the next [`flush`](Self::flush) sends everything.
    pub fn forget_screen(&mut self) {
        self.sent.fill(None);
    }
}

/// FNV-1a: tells two different rows apart without keeping a second copy of the screen.
fn row_hash(row: &[Color]) -> u32 {
    row.iter().fold(0x811C_9DC5, |hash, &pixel| (hash ^ RawU16::from(pixel).into_inner() as u32).wrapping_mul(0x0100_0193))
}

impl OriginDimensions for Canvas {
    fn size(&self) -> Size {
        Size::new(WIDTH as u32, HEIGHT as u32)
    }
}

impl DrawTarget for Canvas {
    type Color = Color;
    type Error = Infallible; // drawing into RAM can't fail

    fn draw_iter<I: IntoIterator<Item = Pixel<Color>>>(&mut self, pixels: I) -> Result<(), Infallible> {
        for Pixel(point, color) in pixels {
            self.pixel(point.x, point.y, color);
        }
        Ok(())
    }
}

/// Draws every pixel as a square of `scale` x `scale`, growing away from `origin`.
struct Scaled<'a> {
    canvas: &'a mut Canvas,
    origin: Point,
    scale: i32,
}

impl OriginDimensions for Scaled<'_> {
    fn size(&self) -> Size {
        self.canvas.size()
    }
}

impl DrawTarget for Scaled<'_> {
    type Color = Color;
    type Error = Infallible;

    fn draw_iter<I: IntoIterator<Item = Pixel<Color>>>(&mut self, pixels: I) -> Result<(), Infallible> {
        for Pixel(point, color) in pixels {
            let at = self.origin + (point - self.origin) * self.scale;
            self.canvas.fill(Area::new(at.x, at.y, self.scale, self.scale), color);
        }
        Ok(())
    }
}
