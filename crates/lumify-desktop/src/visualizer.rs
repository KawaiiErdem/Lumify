use iced::mouse;
use iced::widget::canvas::{self, Canvas, Geometry, Path, Program};
use iced::{Length, Point, Rectangle, Renderer, Size, Theme};
use lumify_theme::MaterialScheme;

use crate::style::to_iced;

pub struct WaveVisualizer {
    pub time: f32,
    pub energy: f32,
    pub playing: bool,
    pub scheme: MaterialScheme,
    pub glass_mix: f32,
}

impl<Message> Program<Message> for WaveVisualizer {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let bars = 32usize;
        let gap = 5.0_f32;
        let total_gap = gap * (bars.saturating_sub(1)) as f32;
        let bar_w = ((bounds.width - total_gap) / bars as f32).max(2.0);
        let mid_y = bounds.height * 0.5;

        for i in 0..bars {
            let norm = i as f32 / (bars - 1) as f32;
            let arch = (1.0 - (norm * 2.0 - 1.0).powi(2)).max(0.18);
            let wave = if self.playing {
                let a = (self.time * 4.4 + i as f32 * 0.42).sin().abs();
                let b = (self.time * 7.2 - i as f32 * 0.27).cos().abs();
                (0.20 + (a * 0.55 + b * 0.45) * self.energy.max(0.22)) * arch
            } else {
                0.10 * arch
            };
            let h = (wave * bounds.height * 0.88).max(4.0);
            let x = i as f32 * (bar_w + gap);
            let y = mid_y - h * 0.5;

            let col = self
                .scheme
                .primary
                .lerp(self.scheme.tertiary, norm)
                .with_alpha(0.55 + wave * 0.42 + self.glass_mix * 0.12);

            let rect = Path::rounded_rectangle(Point::new(x, y), Size::new(bar_w, h), (bar_w * 0.5).into());
            frame.fill(&rect, to_iced(col));
        }

        vec![frame.into_geometry()]
    }
}

pub fn visualizer_widget<'a, Message: 'a>(
    time: f32,
    energy: f32,
    playing: bool,
    scheme: MaterialScheme,
    glass_mix: f32,
) -> iced::Element<'a, Message> {
    Canvas::new(WaveVisualizer {
        time,
        energy,
        playing,
        scheme,
        glass_mix,
    })
    .width(Length::Fill)
    .height(Length::Fixed(64.0))
    .into()
}
