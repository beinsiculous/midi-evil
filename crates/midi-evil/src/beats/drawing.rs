use super::keys::KEYS;
use crate::theme;
use eframe::egui::{self, Align2, Color32, FontId, Rect, Stroke, pos2, vec2};
use evil_beats::{KitPad, PAD_COUNT};

/// The gap between two pads.
/// Between two pads, and in a grid too low for that where each pad keeps a finger's height.
const GAP: f32 = 10.0;
const LOW_GAP: f32 = 1.0;
const LOW_GRID: f32 = 4.0 * crate::layout::TOUCH_TARGET + 3.0 * GAP;
/// A pad lower than this has its number and its name on one line each, smaller.
const LOW: f32 = 90.0;

/// Where a pad is drawn on the four by four that fills `grid`, the first at the bottom left.
pub(super) fn pad_rect(grid: Rect, slot: usize) -> Rect {
    let gap = if grid.height() < LOW_GRID {
        LOW_GAP
    } else {
        GAP
    };
    let size = (grid.size() - vec2(gap, gap) * 3.0) / 4.0;
    let from_the_left = (slot % 4) as f32;
    let from_the_top = (3 - slot / 4) as f32;
    Rect::from_min_size(
        grid.min
            + vec2(
                from_the_left * (size.x + gap),
                from_the_top * (size.y + gap),
            ),
        size,
    )
}

pub(super) fn pad_at(grid: Rect, position: egui::Pos2) -> Option<usize> {
    (0..PAD_COUNT).find(|&slot| pad_rect(grid, slot).contains(position))
}

pub(super) fn paint_pad(
    painter: &egui::Painter,
    rect: Rect,
    slot: usize,
    pad: Option<&KitPad>,
    peaks: &[f32],
    selected: bool,
    lit: bool,
) {
    let painter = painter.with_clip_rect(rect.intersect(painter.clip_rect()));
    let color = if pad.is_some_and(|p| p.muted) {
        theme::MUTED
    } else {
        theme::track_color(slot / 4)
    };
    let fill = pad_fill(color, lit);
    let words = theme::words_on(fill);
    painter.rect_filled(rect.translate(vec2(0.0, 3.0)), 5.0, theme::BACKGROUND);
    painter.rect_filled(rect, 5.0, fill);
    painter.rect_stroke(
        rect,
        5.0,
        Stroke::new(
            if selected || lit { 2.0 } else { 1.0 },
            if lit {
                words
            } else if selected {
                color
            } else {
                theme::BORDER
            },
        ),
        egui::StrokeKind::Inside,
    );
    // The number and its key are at the top and the name at the foot, however low the pad is.
    let low = rect.height() < LOW;
    let (edge, top, number, letter) = if low {
        (8.0, 4.0, theme::BODY, theme::CAPTION)
    } else {
        painter.rect_filled(
            Rect::from_min_size(rect.min + vec2(8.0, 7.0), vec2(rect.width() - 16.0, 3.0)),
            1.0,
            if lit {
                words
            } else {
                color.gamma_multiply(0.5)
            },
        );
        (
            14.0,
            17.0,
            if rect.height() < 120.0 {
                theme::TITLE
            } else {
                theme::DISPLAY
            },
            theme::BODY,
        )
    };
    painter.text(
        rect.min + vec2(edge, top),
        Align2::LEFT_TOP,
        format!("{:02}", slot + 1),
        FontId::monospace(number),
        if lit { words } else { theme::text_color(color) },
    );
    painter.text(
        rect.right_top() + vec2(-edge, top + 1.0),
        Align2::RIGHT_TOP,
        KEYS[slot].1,
        FontId::monospace(letter),
        words,
    );
    let name = pad.map_or("Empty pad", |p| p.voice.name.as_str());
    let size = if low {
        theme::CAPTION
    } else if rect.width() < 170.0 {
        theme::BODY
    } else {
        theme::TITLE
    };
    let mut text = egui::text::LayoutJob::single_section(
        name.to_owned(),
        egui::TextFormat::simple(FontId::proportional(size), words),
    );
    text.wrap = egui::text::TextWrapping {
        max_width: rect.width() - 2.0 * edge,
        max_rows: if low { 1 } else { 2 },
        ..Default::default()
    };
    let text = painter.layout_job(text);
    let foot = if low { 4.0 } else { 12.0 };
    painter.galley(
        pos2(rect.left() + edge, rect.bottom() - text.size().y - foot),
        text,
        words,
    );
    if rect.height() > 135.0 && pad.is_some() {
        let wave =
            Rect::from_min_size(rect.min + vec2(14.0, 62.0), vec2(rect.width() - 28.0, 22.0));
        paint_waveform(
            &painter,
            wave,
            peaks,
            if lit { words } else { color }.gamma_multiply(0.5),
        );
    }
    if pad.is_some_and(|p| p.muted) {
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            "MUTED",
            FontId::monospace(theme::CAPTION),
            words,
        );
    }
}

/// A pad's face in its bank's colour: dim, and the colour itself while it sounds.
fn pad_fill(color: Color32, lit: bool) -> Color32 {
    if lit {
        color
    } else {
        Color32::from_rgb(color.r() / 5 + 16, color.g() / 5 + 12, color.b() / 5 + 20)
    }
}

pub(super) fn waveform(ui: &mut egui::Ui, samples: &[f32], height: f32, color: Color32) {
    let (response, painter) =
        ui.allocate_painter(vec2(ui.available_width(), height), egui::Sense::hover());
    painter.rect_filled(response.rect, 3.0, theme::BACKGROUND);
    paint_waveform(&painter, response.rect.shrink(6.0), samples, color);
}

fn paint_waveform(painter: &egui::Painter, rect: Rect, samples: &[f32], color: Color32) {
    let bars = rect.width().min(100.0) as usize;
    if bars == 0 || samples.is_empty() {
        return;
    }
    for bar in 0..bars {
        let start = bar * samples.len() / bars;
        let end = ((bar + 1) * samples.len() / bars)
            .max(start + 1)
            .min(samples.len());
        let peak = samples[start..end]
            .iter()
            .fold(0.0_f32, |p, s| p.max(s.abs()))
            .min(1.0);
        let x = rect.left() + bar as f32 / bars as f32 * rect.width();
        let height = (peak * rect.height() * 0.5).max(0.5);
        painter.line_segment(
            [
                pos2(x, rect.center().y - height),
                pos2(x, rect.center().y + height),
            ],
            Stroke::new(1.0, color),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pads_words_read_on_it_lit_and_unlit_in_every_colour() {
        for color in (0..4).map(theme::track_color).chain([theme::MUTED]) {
            for lit in [false, true] {
                let face = pad_fill(color, lit);
                let words = theme::contrast(theme::words_on(face), face);
                assert!(words >= 4.5, "{color:?}, lit {lit}: {words:.2}");
                let ring = [theme::IVORY, theme::INK].map(|line| theme::contrast(line, face));
                assert!(
                    ring[0].max(ring[1]) >= 3.0,
                    "the ring on {color:?}, lit {lit}"
                );
            }
            let face = pad_fill(color, false);
            let number = theme::contrast(theme::text_color(color), face);
            assert!(number >= 4.5, "the number on {color:?}: {number:.2}");
        }
    }
}
