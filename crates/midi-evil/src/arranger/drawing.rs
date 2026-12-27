//! What the arranger paints: the bar ruler, each track's lane with its parts, and the playhead.
//! Where things are is computed once, in `Layout`, so the painting and the pointer's hit test
//! agree on every rectangle.

use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Stroke, vec2};
use evil_project::{Note, Part, Pattern, Project};

use super::cursor::SongCursor;
use crate::theme;

pub const LABEL_WIDTH: f32 = 148.0;
pub const LANE_HEIGHT: f32 = 94.0;
const LANE_GAP: f32 = 6.0;
/// How far a part, and the marks of a track's own notes, stay from the lane's top and bottom.
const PART_INSET: f32 = 8.0;

/// How much of its track's colour a part is filled with, and the selected one.
const PART: f32 = 0.2;
const SELECTED_PART: f32 = 0.32;

/// The opaque face of a part on a lane, in its track's colour.
fn part_face(color: Color32, selected: bool) -> Color32 {
    theme::BACKGROUND.blend(color.gamma_multiply(if selected { SELECTED_PART } else { PART }))
}

/// Where the lanes and the parts are on the canvas.
#[derive(Debug, Clone, Copy)]
pub struct Layout {
    pub board: Rect,
    pub pixels_per_tick: f32,
}

impl Layout {
    /// The whole row of a track, its label included.
    pub fn track_rect(self, track: usize) -> Rect {
        Rect::from_min_size(
            self.board.min + vec2(0.0, track as f32 * LANE_HEIGHT),
            vec2(self.board.width(), LANE_HEIGHT - LANE_GAP),
        )
    }

    /// The part of a track's row the song's time runs along.
    pub fn lane_rect(self, track: usize) -> Rect {
        let row = self.track_rect(track);
        Rect::from_min_max(row.min + vec2(LABEL_WIDTH, 0.0), row.max)
    }

    pub fn part_rect(self, track: usize, part: Part) -> Rect {
        let lane = self.lane_rect(track);
        Rect::from_min_max(
            lane.min + vec2(part.start_tick as f32 * self.pixels_per_tick, PART_INSET),
            Pos2::new(
                lane.left() + (part.start_tick + part.length_ticks) as f32 * self.pixels_per_tick,
                lane.bottom() - PART_INSET,
            ),
        )
    }

    /// The track and, when the point is on one, the part under it. Of overlapping parts, the
    /// one drawn last — on top — is hit.
    pub fn hit(self, project: &Project, position: Pos2) -> Option<SongCursor> {
        if !self.board.contains(position) {
            return None;
        }
        let track = ((position.y - self.board.top()) / LANE_HEIGHT) as usize;
        let row = project.tracks.get(track)?;
        let part = (0..row.parts.len())
            .rev()
            .find(|&index| self.part_rect(track, row.parts[index]).contains(position));
        Some(SongCursor { track, part })
    }
}

pub fn draw_ruler(
    painter: &egui::Painter,
    ruler: Rect,
    section: (u64, u64),
    bars: u64,
    bar_ticks: u64,
    pixels_per_tick: f32,
    playhead_tick: u64,
) {
    painter.rect_filled(ruler, 2.0, theme::RAISED);
    let x = |tick: u64| ruler.left() + LABEL_WIDTH + tick as f32 * pixels_per_tick;
    let looped = Rect::from_min_max(
        Pos2::new(x(section.0), ruler.top()),
        Pos2::new(x(section.1), ruler.bottom()),
    );
    painter.rect_filled(looped, 2.0, theme::GREEN.gamma_multiply(0.18));
    draw_playhead(painter, ruler, LABEL_WIDTH, playhead_tick, pixels_per_tick);
    painter.text(
        ruler.left_center() + vec2(12.0, 0.0),
        Align2::LEFT_CENTER,
        "BARS / PARTS",
        FontId::monospace(theme::CAPTION),
        theme::MUTED,
    );
    let lane = Rect::from_min_max(
        Pos2::new(ruler.left() + LABEL_WIDTH, ruler.top()),
        ruler.max,
    );
    for index in bars_to_draw(bars, bar_ticks, lane, ruler, pixels_per_tick) {
        painter.text(
            Pos2::new(x(index * bar_ticks) + 6.0, ruler.center().y),
            Align2::LEFT_CENTER,
            format!("{:02}", index + 1),
            FontId::monospace(theme::CAPTION),
            theme::IVORY,
        );
    }
}

/// Every how many bars a bar line and number are drawn, so the numbers never overlap.
pub fn label_stride(bars: u64, lane_width: f32) -> u64 {
    ((bars as f32 * 48.0 / lane_width.max(1.0)).ceil() as u64).max(1)
}

/// The bar lines that reach into the clip, at the labels' stride. Counting them rather than
/// walking every bar keeps a long song's frame bounded by the lane's width, on a 32-bit target too.
fn bars_to_draw(
    bars: u64,
    bar_ticks: u64,
    lane: Rect,
    clip: Rect,
    pixels_per_tick: f32,
) -> impl Iterator<Item = u64> {
    let stride = label_stride(bars, lane.width());
    let valid = bars > 0
        && bar_ticks > 0
        && pixels_per_tick.is_finite()
        && pixels_per_tick > 0.0
        && clip.left() <= lane.right()
        && clip.right() >= lane.left();
    let first_tick = if valid {
        ((clip.left().max(lane.left()) - lane.left()) / pixels_per_tick) as u64
    } else {
        0
    };
    let last_tick = if valid {
        ((clip.right().min(lane.right()) - lane.left()) / pixels_per_tick) as u64
    } else {
        0
    };
    let first = (first_tick / bar_ticks.max(1))
        .div_ceil(stride)
        .saturating_mul(stride);
    let last = if valid {
        (last_tick / bar_ticks).min(bars - 1)
    } else {
        0
    };
    let count = if valid && first <= last {
        (last - first) / stride + 1
    } else {
        0
    };
    (0..count).map(move |index| first + index * stride)
}

/// One track's row: its label, its lane, the bar lines and every part on it.
pub fn draw_track(
    painter: &egui::Painter,
    project: &Project,
    layout: Layout,
    track_index: usize,
    cursor: Option<SongCursor>,
    bars: (u64, u64),
    playhead_tick: u64,
) {
    let track = &project.tracks[track_index];
    let color = if track.muted {
        theme::MUTED
    } else {
        theme::track_color(track_index)
    };
    let rect = layout.track_rect(track_index);
    let on_track = cursor.is_some_and(|cursor| cursor.track == track_index);
    painter.rect_filled(
        rect,
        3.0,
        if on_track {
            theme::RAISED
        } else {
            theme::PANEL
        },
    );
    painter.rect_filled(
        Rect::from_min_size(rect.min, vec2(3.0, rect.height())),
        0.0,
        color,
    );
    let name = theme::cut_to_fit(
        painter,
        format!("{:02}  {}", track_index + 1, track.name),
        FontId::proportional(theme::BODY),
        theme::TEXT,
        layout.lane_rect(track_index).left() - rect.left() - 22.0,
    );
    painter.galley(rect.min + vec2(14.0, 15.0), name, theme::TEXT);
    painter.text(
        rect.min + vec2(14.0, 37.0),
        Align2::LEFT_TOP,
        crate::speech::counted(track.notes.len(), "unique note"),
        FontId::monospace(theme::CAPTION),
        theme::MUTED,
    );
    painter.text(
        rect.min + vec2(14.0, 53.0),
        Align2::LEFT_TOP,
        if track.muted {
            "MUTED".into()
        } else {
            crate::speech::counted(track.parts.len(), "part")
        },
        FontId::proportional(theme::CAPTION),
        theme::text_color(color),
    );
    let lane = layout.lane_rect(track_index);
    painter.rect_filled(lane, 2.0, theme::BACKGROUND);
    let mut note_marks = NoteMarks::new(painter.clip_rect(), painter.pixels_per_point(), color);
    let selected_part = cursor
        .filter(|_| on_track)
        .and_then(|cursor| cursor.part)
        .filter(|part| *part < track.parts.len());
    let drawn = parts_to_draw(
        track
            .parts
            .iter()
            .map(|part| layout.part_rect(track_index, *part)),
        painter.clip_rect(),
        selected_part,
    );
    // The selected part's notes are looked at first, so that it is the last to go unmarked
    // in a lane with more notes than the lane may look at.
    let mut marks_of_selected = selected_part.map(|part_index| {
        let part = track.parts[part_index];
        note_marks.of_part(
            layout.part_rect(track_index, part),
            &project.patterns[part.pattern],
            part,
            layout.pixels_per_tick,
        )
    });
    note_marks.cut_short |= a_part_with_notes_goes_without_detail(
        project,
        track
            .parts
            .iter()
            .map(|part| (layout.part_rect(track_index, *part), *part)),
        painter.clip_rect(),
        &drawn,
    );
    let own_marks = note_marks.of_the_tracks_own_notes(
        lane,
        &track.notes,
        drawn.iter().any(|part| {
            !project.patterns[track.parts[*part].pattern]
                .notes
                .is_empty()
        }),
        layout.pixels_per_tick,
    );
    // Every visible part keeps its fill; only the detailed parts need a shape of their own.
    let fills = part_fills(
        track
            .parts
            .iter()
            .map(|part| layout.part_rect(track_index, *part)),
        painter.clip_rect(),
        &drawn,
        painter.pixels_per_point(),
        part_face(color, false),
    );
    if !fills.is_empty() {
        painter.add(fills);
    }
    // The faces are opaque, so that parts on top of one another are no brighter than one, and
    // are all painted before anything that is to be seen on them.
    for &part_index in &drawn {
        painter.rect_filled(
            layout.part_rect(track_index, track.parts[part_index]),
            3.0,
            part_face(color, selected_part == Some(part_index)),
        );
    }
    if on_track && cursor.is_some_and(|cursor| cursor.part.is_none()) {
        // The cursor on the track's own timeline: the lane itself is what it is on.
        painter.rect_stroke(lane, 2.0, Stroke::new(2.0, color), egui::StrokeKind::Inside);
    }
    draw_playhead(painter, lane, 0.0, playhead_tick, layout.pixels_per_tick);
    let (bar_count, bar_ticks) = bars;
    for index in bars_to_draw(
        bar_count,
        bar_ticks,
        lane,
        painter.clip_rect(),
        layout.pixels_per_tick,
    ) {
        let x = lane.left() + (index * bar_ticks) as f32 * layout.pixels_per_tick;
        painter.line_segment(
            [Pos2::new(x, lane.top()), Pos2::new(x, lane.bottom())],
            Stroke::new(1.0, theme::BORDER),
        );
    }
    if !own_marks.is_empty() {
        painter.add(own_marks);
    }
    for part_index in drawn {
        let part = &track.parts[part_index];
        let pattern = &project.patterns[part.pattern];
        let selected = selected_part == Some(part_index);
        let part_rect = layout.part_rect(track_index, *part);
        painter.rect_stroke(
            part_rect,
            3.0,
            Stroke::new(if selected { 2.0 } else { 1.0 }, color),
            egui::StrokeKind::Inside,
        );
        let label = theme::cut_to_fit(
            painter,
            part_label(&pattern.name, part.pattern),
            FontId::monospace(theme::CAPTION),
            theme::IVORY,
            part_rect.width() - 12.0,
        );
        painter.galley(part_rect.left_top() + vec2(6.0, 5.0), label, theme::IVORY);
        let marks = match marks_of_selected.take_if(|_| selected) {
            Some(marks) => marks,
            None => note_marks.of_part(part_rect, pattern, *part, layout.pixels_per_tick),
        };
        if !marks.is_empty() {
            painter.add(marks);
        }
    }
    if note_marks.cut_short {
        painter.text(
            rect.min + vec2(14.0, 69.0),
            Align2::LEFT_TOP,
            NOT_ALL_NOTES_DRAWN,
            FontId::proportional(theme::CAPTION),
            theme::MUTED,
        );
    }
    if track.parts.is_empty() && track.notes.is_empty() {
        painter.text(
            lane.center(),
            Align2::CENTER_CENTER,
            "Empty · add a pattern part or edit the unique timeline",
            FontId::proportional(theme::CAPTION),
            theme::MUTED,
        );
    }
}

fn draw_playhead(
    painter: &egui::Painter,
    rect: Rect,
    offset: f32,
    playhead_tick: u64,
    pixels_per_tick: f32,
) {
    let x = rect.left() + offset + playhead_tick as f32 * pixels_per_tick;
    painter.line_segment(
        [Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom())],
        Stroke::new(1.5, theme::GREEN),
    );
}

/// The side of a note's mark, in points.
const NOTE_MARK: f32 = 2.0;

/// How many notes one lane looks at in a frame to mark them. A lane of any song a person
/// writes is far inside it — two hundred bars of sixteen notes are 3,232 — and past it the
/// rest of the lane's notes are not marked, so that a file of one long pattern used by
/// thousands of parts, or of one short pattern repeated a billion times, costs a frame no more
/// than this. Fifty thousand keeps the dense browser fixtures at 17 ms in Firefox; two hundred
/// thousand measured 50 ms.
const NOTES_LOOKED_AT_IN_A_LANE: usize = 50_000;

/// How many of those a track's own notes may take while the lane has parts to mark too, so that
/// neither can leave the other unmarked.
const OWN_NOTES_BESIDE_PARTS: usize = NOTES_LOOKED_AT_IN_A_LANE / 2;

/// Under the name of a lane with more notes than it may look at: a gap in its marks may not be
/// a gap in its music.
const NOT_ALL_NOTES_DRAWN: &str = "Not all notes drawn";

/// How many parts of one lane receive strokes, labels and note marks in a frame, besides the
/// selected one. Every other part in view keeps its fill in a shared mesh.
const PARTS_DRAWN_IN_A_LANE: usize = 500;

/// How much of a pattern's name a part shows: a name is as long as its file made it.
const PATTERN_NAME_SHOWN: usize = 64;

/// What a part says of its pattern: the number, which a narrow part keeps, and the name as far as
/// it is shown.
fn part_label(pattern_name: &str, pattern: usize) -> String {
    let name: String = pattern_name.chars().take(PATTERN_NAME_SHOWN).collect();
    format!("P{:03} · {name}", pattern + 1)
}

/// Which of a lane's parts are drawn in one frame, in the order they are drawn: those that
/// reach into the clip, the last [`PARTS_DRAWN_IN_A_LANE`] of them — the last are drawn on top
/// and are what a pointer finds first — and the selected one whatever their number.
fn parts_to_draw(
    parts: impl DoubleEndedIterator<Item = Rect> + ExactSizeIterator,
    clip: Rect,
    selected: Option<usize>,
) -> Vec<usize> {
    let mut left = PARTS_DRAWN_IN_A_LANE;
    let mut drawn: Vec<usize> = parts
        .enumerate()
        .rev()
        .filter(|(_, part)| reach_of(*part).intersects(clip))
        .filter(|(index, _)| {
            let counted = left > 0;
            left = left.saturating_sub(1);
            counted || selected == Some(*index)
        })
        .map(|(index, _)| index)
        .collect();
    drawn.reverse();
    drawn
}

/// Whether a part in view whose pattern holds notes is not among those `drawn` in detail, in the
/// order of their places, and so has no note marked. Whether the part is long enough to reach
/// one of them is not asked: that is a look at every note of the pattern for every such part,
/// and a file may hold a hundred thousand of them.
fn a_part_with_notes_goes_without_detail(
    project: &Project,
    mut parts: impl ExactSizeIterator<Item = (Rect, Part)>,
    clip: Rect,
    drawn: &[usize],
) -> bool {
    if drawn.len() == parts.len() {
        return false;
    }
    let mut index = 0;
    parts.any(|(rect, part)| {
        let is_drawn = drawn.binary_search(&index).is_ok();
        index += 1;
        !is_drawn
            && reach_of(rect).intersects(clip)
            && !project.patterns[part.pattern].notes.is_empty()
    })
}

/// One mesh holding the occupied screen-pixel runs of every part in view that is not drawn in
/// detail, so the detail budget never makes occupied time look empty. A difference array merges
/// any number of overlapping parts into at most one run per visible gap.
fn part_fills(
    parts: impl ExactSizeIterator<Item = Rect>,
    clip: Rect,
    detailed: &[usize],
    pixels_per_point: f32,
    color: Color32,
) -> egui::Mesh {
    let mut is_detailed = vec![false; parts.len()];
    for index in detailed {
        if let Some(flag) = is_detailed.get_mut(*index) {
            *flag = true;
        }
    }
    let first_pixel = (clip.left() * pixels_per_point).floor() as i32;
    let pixel_count = ((clip.right() * pixels_per_point).ceil() as i32 - first_pixel).max(0);
    let mut coverage = vec![0_i64; pixel_count as usize + 1];
    let mut vertical = None;
    for (index, rect) in parts.enumerate() {
        if is_detailed[index] || !rect.intersects(clip) {
            continue;
        }
        vertical.get_or_insert((rect.top(), rect.bottom()));
        let start = ((rect.left().max(clip.left()) * pixels_per_point).floor() as i32
            - first_pixel)
            .clamp(0, pixel_count);
        let end = ((rect.right().min(clip.right()) * pixels_per_point).ceil() as i32 - first_pixel)
            .clamp(0, pixel_count);
        if start < end {
            coverage[start as usize] += 1;
            coverage[end as usize] -= 1;
        }
    }
    let mut fills = egui::Mesh::default();
    let mut active = 0_i64;
    let mut run_start = 0;
    for (pixel, difference) in coverage.iter().enumerate().take(pixel_count as usize) {
        let was_occupied = active > 0;
        active += *difference;
        if !was_occupied && active > 0 {
            run_start = pixel;
        }
        if was_occupied && active == 0 {
            fills.add_colored_rect(
                occupied_rect(first_pixel, run_start, pixel, vertical, pixels_per_point),
                color,
            );
        }
    }
    if active > 0 {
        fills.add_colored_rect(
            occupied_rect(
                first_pixel,
                run_start,
                pixel_count as usize,
                vertical,
                pixels_per_point,
            ),
            color,
        );
    }
    fills
}

fn occupied_rect(
    first_pixel: i32,
    start: usize,
    end: usize,
    vertical: Option<(f32, f32)>,
    pixels_per_point: f32,
) -> Rect {
    let (top, bottom) = vertical.unwrap_or((0.0, 0.0));
    Rect::from_min_max(
        Pos2::new((first_pixel + start as i32) as f32 / pixels_per_point, top),
        Pos2::new((first_pixel + end as i32) as f32 / pixels_per_point, bottom),
    )
}

/// A part's rectangle and the mark of a note at its very end. A short part far along a long
/// song can have a rectangle of no width at all, its two edges being one number, and its
/// notes are marked all the same.
fn reach_of(part: Rect) -> Rect {
    Rect::from_min_max(part.min, Pos2::new(part.right() + NOTE_MARK, part.bottom()))
}

/// The lowest and the highest pitch of some notes, between which their marks are spread.
#[derive(Clone, Copy)]
struct PitchRange {
    low: u8,
    high: u8,
}

impl PitchRange {
    fn of(pitches: impl Iterator<Item = u8>) -> Self {
        pitches.fold(
            Self {
                low: u8::MAX,
                high: u8::MIN,
            },
            |range, pitch| Self {
                low: range.low.min(pitch),
                high: range.high.max(pitch),
            },
        )
    }

    /// How far down `rect` a pitch is marked: the lowest near its foot, and the highest clear of
    /// a part's name at its head.
    fn height_in(self, rect: Rect, pitch: u8) -> f32 {
        rect.bottom()
            - 5.0
            - f32::from(pitch - self.low) / f32::from((self.high - self.low).max(1))
                * (rect.height() - 25.0)
    }
}

/// A pattern as its marks need it: its notes in the order they start, and its range of pitch.
struct MarkedPattern {
    /// Each note's start within the pattern and its pitch.
    notes: Vec<(u64, u8)>,
    range: PitchRange,
}

/// The marks of one part, or of a track's own notes, as they are made: one for each place on the
/// screen's own pixels.
struct Marks<'lane> {
    mesh: egui::Mesh,
    clip: Rect,
    pixels_per_point: f32,
    color: Color32,
    /// The screen pixels that already have a mark.
    marked: &'lane mut std::collections::HashSet<(i32, i32)>,
}

impl Marks<'_> {
    fn add(&mut self, x: f32, y: f32) {
        if x + NOTE_MARK < self.clip.left() || x > self.clip.right() {
            return;
        }
        let pixel = (
            (x * self.pixels_per_point).round() as i32,
            (y * self.pixels_per_point).round() as i32,
        );
        if self.marked.insert(pixel) {
            let corner = Pos2::new(pixel.0 as f32, pixel.1 as f32) / self.pixels_per_point;
            let side = (NOTE_MARK * self.pixels_per_point).round().max(1.0);
            self.mesh.add_colored_rect(
                Rect::from_min_size(corner, vec2(side, side) / self.pixels_per_point),
                self.color,
            );
        }
    }
}

/// The marks of one lane's notes in one frame: a small square for each of the track's own notes
/// and for each note of each repeat of each part's pattern, a part's marks in one mesh. A mark
/// sits on the screen's own pixels and is made once for each place it lands on within its part,
/// however many notes land there: a long part of a short pattern puts most of its notes on top
/// of one another, and painting each of them as a shape of its own was the cost of a whole
/// frame.
struct NoteMarks {
    clip: Rect,
    pixels_per_point: f32,
    color: Color32,
    /// The lane's patterns already looked at, by their place in the project.
    /// `None` for one with more notes than the lane had left to look at.
    patterns: std::collections::HashMap<usize, Option<MarkedPattern>>,
    /// The screen pixels already marked for what is being marked now.
    marked: std::collections::HashSet<(i32, i32)>,
    notes_left: usize,
    /// Whether a note that may be in view went unmarked because the lane had looked at as many
    /// as it may. It can be set for a part too short to reach any of its pattern's notes: to be
    /// sure would take the looks the lane has run out of.
    cut_short: bool,
}

impl NoteMarks {
    fn new(clip: Rect, pixels_per_point: f32, color: Color32) -> Self {
        Self {
            clip,
            pixels_per_point,
            color,
            patterns: std::collections::HashMap::new(),
            marked: std::collections::HashSet::new(),
            notes_left: NOTES_LOOKED_AT_IN_A_LANE,
            cut_short: false,
        }
    }

    /// The marks of the notes a track plays outside its parts, along its whole `lane`. They are
    /// looked at in the order the track holds them, which need not be the order they start in,
    /// so one out of view costs its look too.
    fn of_the_tracks_own_notes(
        &mut self,
        lane: Rect,
        notes: &[Note],
        beside_parts: bool,
        pixels_per_tick: f32,
    ) -> egui::Mesh {
        let may_look_at = if beside_parts {
            OWN_NOTES_BESIDE_PARTS.min(self.notes_left)
        } else {
            self.notes_left
        };
        if notes.is_empty() || !lane.intersects(self.clip) || !pixels_per_tick.is_finite() {
            return egui::Mesh::default();
        }
        let looked_at = &notes[..notes.len().min(may_look_at)];
        self.cut_short |= looked_at.len() < notes.len();
        self.notes_left -= looked_at.len();
        let range = PitchRange::of(looked_at.iter().map(|note| note.pitch));
        // As high in the lane as a part is.
        let rect = lane.shrink2(vec2(0.0, PART_INSET));
        self.marked.clear();
        let mut marks = Marks {
            mesh: egui::Mesh::default(),
            clip: self.clip,
            pixels_per_point: self.pixels_per_point,
            color: self.color,
            marked: &mut self.marked,
        };
        for note in looked_at {
            marks.add(
                rect.left() + note.start_tick as f32 * pixels_per_tick,
                range.height_in(rect, note.pitch),
            );
        }
        marks.mesh
    }

    /// The marks of one part, whose rectangle is `rect`: none for what is outside the clip,
    /// none for a pattern of more notes than the lane has left to look at, and none past the
    /// note at which the lane has looked at as many as it may. A pattern
    /// costs a look at each of its notes the first time the lane meets it, and a part a look
    /// at each note it marks, so a long pattern cut short costs only what is left of it.
    fn of_part(
        &mut self,
        rect: Rect,
        pattern: &Pattern,
        part: Part,
        pixels_per_tick: f32,
    ) -> egui::Mesh {
        let Self {
            clip,
            pixels_per_point,
            color,
            patterns,
            marked,
            notes_left,
            cut_short,
        } = self;
        let mut marks = Marks {
            mesh: egui::Mesh::default(),
            clip: *clip,
            pixels_per_point: *pixels_per_point,
            color: *color,
            marked,
        };
        let repeat_width = pattern.length_ticks as f32 * pixels_per_tick;
        if pattern.notes.is_empty()
            || part.length_ticks == 0
            || !reach_of(rect).intersects(*clip)
            || repeat_width.is_nan()
            || repeat_width <= 0.0
        {
            return marks.mesh;
        }
        if *notes_left == 0 {
            *cut_short = true;
            return marks.mesh;
        }
        let pattern_marked = match patterns.entry(part.pattern) {
            std::collections::hash_map::Entry::Occupied(entry) => entry.into_mut(),
            std::collections::hash_map::Entry::Vacant(entry) => {
                if pattern.notes.len() > *notes_left {
                    // Not marked in this lane, and the lane's other patterns still are.
                    entry.insert(None);
                    *cut_short = true;
                    return marks.mesh;
                }
                *notes_left -= pattern.notes.len();
                let mut notes: Vec<(u64, u8)> = pattern
                    .notes
                    .iter()
                    .map(|note| (note.start_tick, note.pitch))
                    .collect();
                notes.sort_unstable();
                let range = PitchRange::of(notes.iter().map(|(_, pitch)| *pitch));
                entry.insert(Some(MarkedPattern { notes, range }))
            }
        };
        let Some(MarkedPattern { notes, range }) = &*pattern_marked else {
            return marks.mesh;
        };
        // The repeats that can reach into the clip, and one more each side for what the
        // arithmetic of a very long part rounds away.
        let repeats = part.length_ticks.div_ceil(pattern.length_ticks);
        let first_repeat = (((clip.left() - NOTE_MARK - rect.left()) / repeat_width).max(0.0)
            as u64)
            .saturating_sub(1);
        let last_repeat = (((clip.right() - rect.left()) / repeat_width).max(0.0) as u64)
            .saturating_add(1)
            .min(repeats - 1);
        marks.marked.clear();
        'part: for repeat in first_repeat..=last_repeat {
            let repeat_start = repeat.saturating_mul(pattern.length_ticks);
            let in_the_part = notes.partition_point(|(start, _)| {
                repeat_start.saturating_add(*start) < part.length_ticks
            });
            for (start, pitch) in &notes[..in_the_part] {
                if *notes_left == 0 {
                    *cut_short = true;
                    break 'part;
                }
                *notes_left -= 1;
                marks.add(
                    rect.left() + (repeat_start + start) as f32 * pixels_per_tick,
                    range.height_in(rect, *pitch),
                );
            }
        }
        marks.mesh
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pattern_of(notes: &[(u64, u8)], length_ticks: u64) -> Pattern {
        let notes = notes
            .iter()
            .map(|&(start_tick, pitch)| Note {
                start_tick,
                duration_ticks: 120,
                pitch,
                velocity: 100,
            })
            .collect();
        Pattern {
            length_ticks,
            notes,
            ..Pattern::default()
        }
    }

    fn part_of(length_ticks: u64) -> Part {
        Part {
            pattern: 0,
            start_tick: 0,
            length_ticks,
        }
    }

    fn part_at(start_tick: u64, length_ticks: u64) -> Part {
        Part {
            pattern: 0,
            start_tick,
            length_ticks,
        }
    }

    /// The top-left corners of the marks made for a part that fills `rect`.
    fn corners(marks: &mut NoteMarks, rect: Rect, pattern: &Pattern, part: Part) -> Vec<Pos2> {
        let pixels_per_tick = rect.width() / part.length_ticks as f32;
        let mesh = marks.of_part(rect, pattern, part, pixels_per_tick);
        mesh.vertices.chunks(4).map(|quad| quad[0].pos).collect()
    }

    fn lane(clip: Rect) -> NoteMarks {
        NoteMarks::new(clip, 1.0, Color32::WHITE)
    }

    #[test]
    fn a_part_with_room_marks_every_note_of_every_repeat_where_it_is() {
        let pattern = pattern_of(&[(0, 60), (480, 64), (960, 67)], 1_920);
        let rect = Rect::from_min_size(Pos2::new(100.0, 10.0), vec2(768.0, 78.0));
        let made = corners(&mut lane(rect), rect, &pattern, part_of(1_920 * 4));
        // A tenth of a pixel to a tick: a repeat every 192 pixels, a note every 48.
        let expected: Vec<Pos2> = (0..4)
            .flat_map(|repeat| {
                [(0.0, 83.0), (48.0, 53.0), (96.0, 30.0)]
                    .map(|(x, y)| Pos2::new(100.0 + repeat as f32 * 192.0 + x, y))
            })
            .collect();
        assert_eq!(made, expected);
    }

    #[test]
    fn a_part_that_starts_later_is_marked_from_its_own_rectangle() {
        let pattern = pattern_of(&[(0, 60), (960, 67)], 1_920);
        let rect = Rect::from_min_size(Pos2::new(500.0, 10.0), vec2(192.0, 78.0));
        let made = corners(&mut lane(rect), rect, &pattern, part_at(7_680, 1_920));
        assert_eq!(made, vec![Pos2::new(500.0, 83.0), Pos2::new(596.0, 30.0)]);
    }

    #[test]
    fn notes_that_land_on_one_pixel_are_marked_once_and_neighbours_each() {
        // Marks come in the order their notes start. Ticks 0 and 4 land within one pixel at a tenth of a pixel to a tick; tick 10 on the
        // next.
        let pattern = pattern_of(&[(0, 60), (4, 60), (10, 60), (0, 72)], 1_920);
        let rect = Rect::from_min_size(Pos2::new(100.0, 10.0), vec2(192.0, 78.0));
        let made = corners(&mut lane(rect), rect, &pattern, part_of(1_920));
        assert_eq!(
            made,
            vec![
                Pos2::new(100.0, 83.0),
                Pos2::new(100.0, 30.0),
                Pos2::new(101.0, 83.0),
            ]
        );
    }

    #[test]
    fn a_mark_sits_on_the_screens_pixels_at_any_scale() {
        let pattern = pattern_of(&[(3, 60)], 1_920);
        let rect = Rect::from_min_size(Pos2::new(100.0, 10.0), vec2(192.0, 78.0));
        let mut marks = NoteMarks::new(rect, 2.0, Color32::WHITE);
        let mesh = marks.of_part(rect, &pattern, part_of(1_920), 0.1);
        // 100.3 points is 200.6 pixels: the mark starts on pixel 201 and is four pixels wide.
        assert_eq!(mesh.vertices[0].pos, Pos2::new(100.5, 83.0));
        assert_eq!(mesh.vertices[3].pos, Pos2::new(102.5, 85.0));
    }

    #[test]
    fn only_what_is_in_view_is_marked() {
        let pattern = pattern_of(&[(0, 60), (960, 64)], 1_920);
        let rect = Rect::from_min_size(Pos2::new(0.0, 10.0), vec2(4_000.0, 78.0));
        let part = part_of(1_920 * 100);
        assert_eq!(corners(&mut lane(rect), rect, &pattern, part).len(), 200);
        let clip = Rect::from_min_size(Pos2::new(2_000.0, 0.0), vec2(400.0, 100.0));
        let in_view = corners(&mut lane(clip), rect, &pattern, part);
        assert!(
            (20..=22).contains(&in_view.len()),
            "{} marks",
            in_view.len()
        );
        assert!(
            in_view
                .iter()
                .all(|corner| (1_998.0..=2_400.0).contains(&corner.x))
        );
        let elsewhere = Rect::from_min_size(Pos2::new(5_000.0, 0.0), vec2(400.0, 100.0));
        assert!(corners(&mut lane(elsewhere), rect, &pattern, part).is_empty());
    }

    #[test]
    fn a_lane_looks_at_no_more_notes_than_it_may_however_many_parts_use_them() {
        let long: Vec<(u64, u8)> = (0..20_000).map(|step| (step * 3, 60)).collect();
        let pattern = pattern_of(&long, 60_000);
        let rect = Rect::from_min_size(Pos2::new(100.0, 10.0), vec2(800.0, 78.0));
        let mut marks = lane(rect);
        let mut made = 0;
        for _ in 0..20_000 {
            made += corners(&mut marks, rect, &pattern, part_of(60_000)).len();
        }
        // The pattern costs a look at each note once. One whole part and half of another are
        // marked, a mark for each pixel from each marked note's left edge, both ends included.
        assert_eq!(made, 801 + 401);
        assert_eq!(marks.notes_left, 0);
    }

    #[test]
    fn a_part_past_what_the_lane_may_look_at_is_marked_as_far_as_that() {
        // A note a pixel, a hundred to a repeat, and three thousand repeats: the lane looks at
        // the pattern's hundred notes and then at what is left of its budget in the part's.
        let notes: Vec<(u64, u8)> = (0..100).map(|step| (step, 60)).collect();
        let pattern = pattern_of(&notes, 100);
        let rect = Rect::from_min_size(Pos2::new(0.0, 10.0), vec2(300_000.0, 78.0));
        let mut marks = lane(rect);
        let made = marks.of_part(rect, &pattern, part_of(300_000), 1.0);
        assert_eq!(made.vertices.len() / 4, NOTES_LOOKED_AT_IN_A_LANE - 100);
        assert_eq!(marks.notes_left, 0);
    }

    #[test]
    fn a_short_pattern_repeated_past_counting_costs_no_more_than_the_lane_may_look_at() {
        let pattern = pattern_of(&[(0, 60)], 1);
        let rect = Rect::from_min_size(Pos2::new(100.0, 10.0), vec2(800.0, 78.0));
        let mut marks = lane(rect);
        let made = corners(&mut marks, rect, &pattern, part_of(1_000_000_000_000_000));
        // Every repeat it looked at is in the part's first pixel.
        assert_eq!(made, vec![Pos2::new(100.0, 83.0)]);
        assert_eq!(marks.notes_left, 0);
        assert!(corners(&mut marks, rect, &pattern, part_of(1_920)).is_empty());
    }

    #[test]
    fn a_long_pattern_cut_to_a_bar_costs_the_bar_in_each_part_that_uses_it() {
        // Sixty-four bars of sixteen notes, given in no order, each part its first bar.
        let notes: Vec<(u64, u8)> = (0..1_024)
            .rev()
            .map(|step| (step * 120, 60 + (step % 12) as u8))
            .collect();
        let pattern = pattern_of(&notes, 1_024 * 120);
        let mut marks = lane(Rect::from_min_size(Pos2::ZERO, vec2(30_000.0, 100.0)));
        for bar in 0..256 {
            let rect = Rect::from_min_size(Pos2::new(bar as f32 * 100.0, 10.0), vec2(96.0, 78.0));
            let made = marks.of_part(rect, &pattern, part_at(bar * 1_920, 1_920), 0.05);
            assert_eq!(made.vertices.len() / 4, 16, "bar {bar}");
        }
        assert_eq!(
            marks.notes_left,
            NOTES_LOOKED_AT_IN_A_LANE - 1_024 - 256 * 16
        );
    }

    #[test]
    fn a_part_without_time_to_draw_in_or_without_notes_marks_nothing() {
        let rect = Rect::from_min_size(Pos2::new(100.0, 10.0), vec2(0.0, 78.0));
        let pattern = pattern_of(&[(0, 60)], 1_920);
        let mut marks = lane(rect.expand(50.0));
        assert!(
            marks
                .of_part(rect, &pattern, part_of(1_920), 0.0)
                .is_empty()
        );
        assert!(marks.of_part(rect, &pattern, part_of(0), 0.1).is_empty());
        let wide = Rect::from_min_size(Pos2::new(100.0, 10.0), vec2(192.0, 78.0));
        let empty = pattern_of(&[], 1_920);
        assert!(corners(&mut lane(wide), wide, &empty, part_of(1_920)).is_empty());
    }

    #[test]
    fn a_part_whose_rectangle_has_no_width_still_has_its_note_marked() {
        // A part of one tick far along a long song: its two edges are one number.
        let rect = Rect::from_min_size(Pos2::new(947.5, 10.0), vec2(0.0, 78.0));
        let pattern = pattern_of(&[(0, 60)], 1_920);
        let mut marks = lane(Rect::from_min_size(Pos2::ZERO, vec2(1_000.0, 100.0)));
        let made = marks.of_part(rect, &pattern, part_at(16_777_216, 1), 0.000_05);
        assert_eq!(made.vertices.len() / 4, 1);
        assert_eq!(made.vertices[0].pos, Pos2::new(948.0, 83.0));
    }

    #[test]
    fn a_pattern_of_more_notes_than_the_lane_may_look_at_is_not_marked_and_the_rest_are() {
        let long: Vec<(u64, u8)> = (0..250_000).map(|step| (step, 60)).collect();
        let too_long = pattern_of(&long, 250_000);
        let short = pattern_of(&[(0, 60), (960, 67)], 1_920);
        let rect = Rect::from_min_size(Pos2::new(100.0, 10.0), vec2(192.0, 78.0));
        let mut marks = lane(rect);
        let other = Part {
            pattern: 1,
            start_tick: 0,
            length_ticks: 1_920,
        };
        for _ in 0..2 {
            assert!(
                marks
                    .of_part(rect, &too_long, part_of(250_000), 0.000_768)
                    .is_empty()
            );
            assert_eq!(
                marks.of_part(rect, &short, other, 0.1).vertices.len() / 4,
                2
            );
        }
        assert_eq!(marks.notes_left, NOTES_LOOKED_AT_IN_A_LANE - 2 - 2 * 2);
    }

    fn notes_of(notes: &[(u64, u8)]) -> Vec<Note> {
        pattern_of(notes, 1).notes
    }

    fn own_corners(marks: &mut NoteMarks, lane: Rect, notes: &[Note], beside: bool) -> Vec<Pos2> {
        let mesh = marks.of_the_tracks_own_notes(lane, notes, beside, 0.1);
        mesh.vertices.chunks(4).map(|quad| quad[0].pos).collect()
    }

    #[test]
    fn a_tracks_own_notes_are_marked_where_a_part_of_the_same_notes_would_mark_them() {
        let given = [(960, 67), (0, 60), (480, 64)];
        let row = Rect::from_min_size(Pos2::new(100.0, 2.0), vec2(192.0, 94.0));
        let mut own = own_corners(&mut lane(row), row, &notes_of(&given), false);
        let mut part = corners(
            &mut lane(row),
            row.shrink2(vec2(0.0, PART_INSET)),
            &pattern_of(&given, 1_920),
            part_of(1_920),
        );
        assert_eq!(own.len(), 3);
        own.sort_by(|left, right| left.x.total_cmp(&right.x));
        part.sort_by(|left, right| left.x.total_cmp(&right.x));
        assert_eq!(own, part);
    }

    #[test]
    fn a_tracks_own_notes_and_its_parts_leave_each_other_room_to_be_marked() {
        let row = Rect::from_min_size(Pos2::new(0.0, 0.0), vec2(10_000.0, 94.0));
        let many: Vec<(u64, u8)> = (0..60_000).map(|step| (step, 60)).collect();
        let many = notes_of(&many);

        let mut alone = lane(row);
        own_corners(&mut alone, row, &many[..NOTES_LOOKED_AT_IN_A_LANE], false);
        assert_eq!((alone.notes_left, alone.cut_short), (0, false));
        let mut past = lane(row);
        own_corners(
            &mut past,
            row,
            &many[..NOTES_LOOKED_AT_IN_A_LANE + 1],
            false,
        );
        assert_eq!((past.notes_left, past.cut_short), (0, true));

        let mut beside = lane(row);
        own_corners(&mut beside, row, &many[..OWN_NOTES_BESIDE_PARTS], true);
        assert!(!beside.cut_short);
        let short = pattern_of(&[(0, 60), (960, 67)], 1_920);
        let mut crowded = lane(row);
        own_corners(&mut crowded, row, &many, true);
        assert!(crowded.cut_short);
        assert_eq!(crowded.notes_left, OWN_NOTES_BESIDE_PARTS);
        assert_eq!(
            corners(&mut crowded, row, &short, part_of(1_920)).len(),
            2,
            "a part beside more notes than the lane may look at"
        );
    }

    #[test]
    fn a_lane_says_when_a_note_that_may_be_in_view_went_unmarked() {
        let rect = Rect::from_min_size(Pos2::new(100.0, 10.0), vec2(800.0, 78.0));
        let short = pattern_of(&[(0, 60)], 1_920);
        let mut marks = lane(rect);
        corners(&mut marks, rect, &short, part_of(1_920));
        assert!(!marks.cut_short);
        marks.notes_left = 0;
        let out_of_view = rect.translate(vec2(5_000.0, 0.0));
        corners(&mut marks, out_of_view, &short, part_of(1_920));
        assert!(!marks.cut_short, "a part out of view hides nothing");
        corners(&mut marks, rect, &short, part_of(1_920));
        assert!(marks.cut_short);
        let long: Vec<(u64, u8)> = (0..60_000).map(|step| (step, 60)).collect();
        let mut other = lane(rect);
        corners(
            &mut other,
            rect,
            &pattern_of(&long, 60_000),
            part_of(60_000),
        );
        assert!(
            other.cut_short,
            "a pattern of more notes than a lane may look at"
        );
    }

    /// Whether a frame paints any of this lane's own colour inside the lane itself.
    fn paints_marks_in_the_lane(project: &Project) -> bool {
        let layout = Layout {
            board: Rect::from_min_size(Pos2::ZERO, vec2(900.0, 200.0)),
            pixels_per_tick: 0.1,
        };
        let output =
            crate::headless_frame::run(&egui::Context::default(), Default::default(), |ui| {
                draw_track(ui.painter(), project, layout, 0, None, (4, 1_920), 0);
            });
        let lane = layout.lane_rect(0);
        output.shapes.iter().any(|clipped| match &clipped.shape {
            egui::Shape::Mesh(mesh) => mesh
                .vertices
                .iter()
                .any(|vertex| lane.contains(vertex.pos) && vertex.color == theme::track_color(0)),
            _ => false,
        })
    }

    /// What a frame of the first track prints and how many meshes of marks and fills it paints.
    fn frame_of(project: &Project, cursor: Option<SongCursor>) -> (Vec<String>, Vec<usize>) {
        let layout = Layout {
            board: Rect::from_min_size(Pos2::ZERO, vec2(900.0, 200.0)),
            pixels_per_tick: 0.1,
        };
        let output =
            crate::headless_frame::run(&egui::Context::default(), Default::default(), |ui| {
                draw_track(ui.painter(), project, layout, 0, cursor, (4, 1_920), 0);
            });
        let mut words = Vec::new();
        let mut meshes = Vec::new();
        for clipped in output.shapes {
            match clipped.shape {
                egui::Shape::Text(text) => words.push(text.galley.text().to_owned()),
                egui::Shape::Mesh(mesh) => meshes.push(mesh.vertices.len() / 4),
                _ => {}
            }
        }
        (words, meshes)
    }

    fn project_of(own: usize, pattern: Pattern, parts: Vec<Part>) -> Project {
        let own: Vec<(u64, u8)> = (0..own as u64).map(|step| (step % 4_000, 60)).collect();
        Project {
            patterns: vec![pattern],
            tracks: vec![evil_project::Track {
                name: "one".into(),
                notes: notes_of(&own),
                parts,
                ..Default::default()
            }],
            ..Default::default()
        }
    }

    #[test]
    fn a_selected_part_is_marked_however_many_notes_the_track_plays_beside_it() {
        // As many as a part can look at and still mark, in a pattern met for the first time.
        let half = NOTES_LOOKED_AT_IN_A_LANE as u64 / 2;
        let notes: Vec<(u64, u8)> = (0..half).map(|step| (step * 4_000 / half, 60)).collect();
        let project = project_of(
            half as usize,
            pattern_of(&notes, 4_000),
            vec![part_of(4_000)],
        );
        let on = |part| Some(SongCursor { track: 0, part });
        let (_, selected) = frame_of(&project, on(Some(0)));
        assert_eq!(selected.len(), 1, "the selected part's marks: {selected:?}");
        assert!(selected[0] > 300, "marked all along the part: {selected:?}");
        let (words, _) = frame_of(&project, on(Some(0)));
        assert!(words.iter().any(|word| word == NOT_ALL_NOTES_DRAWN));
    }

    #[test]
    fn a_lane_says_when_a_part_that_plays_notes_is_past_the_detail_budget() {
        let parts = |count: usize| (0..count).map(|at| part_at(at as u64 * 10, 10)).collect();
        let says = |count, notes: &[(u64, u8)]| {
            let project = project_of(0, pattern_of(notes, 10), parts(count));
            let (words, _) = frame_of(&project, None);
            words.iter().any(|word| word == NOT_ALL_NOTES_DRAWN)
        };
        assert!(!says(PARTS_DRAWN_IN_A_LANE, &[(0, 60)]));
        assert!(says(PARTS_DRAWN_IN_A_LANE + 1, &[(0, 60)]));
        assert!(!says(PARTS_DRAWN_IN_A_LANE + 1, &[]), "nothing unmarked");
    }

    #[test]
    fn a_part_of_an_empty_pattern_takes_no_room_from_the_tracks_own_notes() {
        let own = OWN_NOTES_BESIDE_PARTS + 1;
        let says = |notes: &[(u64, u8)]| {
            let project = project_of(own, pattern_of(notes, 1_920), vec![part_of(1_920)]);
            let (words, _) = frame_of(&project, None);
            words.iter().any(|word| word == NOT_ALL_NOTES_DRAWN)
        };
        assert!(!says(&[]));
        assert!(says(&[(0, 60)]));
    }

    #[test]
    fn a_parts_name_reads_and_its_notes_are_seen_on_its_fill() {
        for color in (0..6).map(theme::track_color).chain([theme::MUTED]) {
            for selected in [false, true] {
                let face = part_face(color, selected);
                assert!(face.is_opaque(), "parts on top of one another add up");
                let name = theme::contrast(theme::IVORY, face);
                assert!(
                    name >= 4.5,
                    "the name on {color:?}, selected {selected}: {name:.2}"
                );
                let notes = theme::contrast(color, face);
                assert!(
                    notes >= 3.0,
                    "notes on {color:?}, selected {selected}: {notes:.2}"
                );
            }
        }
    }

    #[test]
    fn a_track_with_notes_and_no_parts_does_not_look_empty() {
        let mut project = Project {
            tracks: vec![evil_project::Track {
                name: "one".into(),
                ..Default::default()
            }],
            ..Default::default()
        };
        assert!(!paints_marks_in_the_lane(&project));
        project.tracks[0].notes = notes_of(&[(0, 60), (960, 67)]);
        assert!(paints_marks_in_the_lane(&project));
    }

    #[test]
    fn bar_lines_keep_the_global_stride_and_only_the_visible_ones_are_walked() {
        let lane = Rect::from_min_size(Pos2::ZERO, vec2(800.0, 100.0));
        let all: Vec<u64> = bars_to_draw(1_000, 10, lane, lane, 0.08).collect();
        assert_eq!(all.len(), 17);
        assert_eq!(all.first(), Some(&0));
        assert_eq!(all.last(), Some(&960));
        let clip = Rect::from_min_size(Pos2::new(40.0, 0.0), vec2(40.0, 100.0));
        assert_eq!(
            bars_to_draw(1_000, 10, lane, clip, 0.08).collect::<Vec<_>>(),
            [60]
        );
    }

    #[test]
    fn a_songs_bar_walk_does_not_truncate_its_stride_to_32_bits() {
        let lane = Rect::from_min_size(Pos2::ZERO, vec2(800.0, 100.0));
        let bars = u64::MAX;
        let bar_ticks = 1_920;
        let pixels_per_tick = lane.width() / (bars as f32 * bar_ticks as f32);
        assert!(label_stride(bars, lane.width()) > u32::MAX as u64);
        let drawn: Vec<u64> = bars_to_draw(bars, bar_ticks, lane, lane, pixels_per_tick).collect();
        assert!(drawn.len() <= 18, "{} bar lines", drawn.len());
        assert!(drawn.iter().all(|bar| *bar < bars));
    }

    #[test]
    fn parts_past_the_detail_budget_keep_their_fills_in_one_mesh() {
        let clip = Rect::from_min_size(Pos2::ZERO, vec2(800.0, 100.0));
        let mut parts = vec![Rect::from_min_size(Pos2::ZERO, vec2(200.0, 78.0))];
        parts.extend((0..500).map(|index| {
            Rect::from_min_size(Pos2::new(300.0 + index as f32, 10.0), vec2(1.0, 78.0))
        }));
        let detailed = parts_to_draw(parts.iter().copied(), clip, None);
        assert_eq!(detailed.len(), PARTS_DRAWN_IN_A_LANE);
        let fills = part_fills(parts.iter().copied(), clip, &detailed, 1.0, Color32::WHITE);
        assert_eq!(fills.vertices.len(), 4);
        assert_eq!(fills.vertices[0].pos, Pos2::ZERO);
        assert_eq!(fills.vertices[1].pos, Pos2::new(200.0, 0.0));
        assert_eq!(fills.vertices[2].pos, Pos2::new(0.0, 78.0));

        let merged = part_fills(parts[1..].iter().copied(), clip, &[], 1.0, Color32::WHITE);
        assert_eq!(merged.vertices.len(), 4, "contiguous parts become one run");
        assert_eq!(merged.vertices[0].pos, Pos2::new(300.0, 10.0));
        assert_eq!(merged.vertices[1].pos, Pos2::new(800.0, 10.0));
    }

    #[test]
    fn a_lane_draws_the_last_of_the_parts_in_view_up_to_its_number_and_the_selected_one() {
        let clip = Rect::from_min_size(Pos2::new(100.0, 0.0), vec2(800.0, 100.0));
        let within = Rect::from_min_size(Pos2::new(300.0, 10.0), vec2(50.0, 78.0));
        let before = Rect::from_min_size(Pos2::new(10.0, 10.0), vec2(50.0, 78.0));
        let after = Rect::from_min_size(Pos2::new(950.0, 10.0), vec2(50.0, 78.0));
        let below = Rect::from_min_size(Pos2::new(300.0, 200.0), vec2(50.0, 78.0));
        // The mark of its last note reaches into view.
        let ends_at_the_edge = Rect::from_min_size(Pos2::new(48.5, 10.0), vec2(50.0, 78.0));
        let few = [before, within, after, ends_at_the_edge, below];
        assert_eq!(parts_to_draw(few.into_iter(), clip, None), vec![1, 3]);
        // One out of view is not drawn for being selected.
        assert_eq!(parts_to_draw(few.into_iter(), clip, Some(0)), vec![1, 3]);

        let many = vec![within; PARTS_DRAWN_IN_A_LANE + 5];
        let last: Vec<usize> = (5..PARTS_DRAWN_IN_A_LANE + 5).collect();
        assert_eq!(parts_to_draw(many.iter().copied(), clip, None), last);
        let mut with_the_selected = vec![2];
        with_the_selected.extend(&last);
        assert_eq!(
            parts_to_draw(many.iter().copied(), clip, Some(2)),
            with_the_selected
        );
    }

    #[test]
    fn a_part_shows_as_much_of_its_patterns_name_as_a_label_holds() {
        assert_eq!(part_label("Verse", 6), "P007 · Verse");
        let long = "é".repeat(1_000_000);
        assert_eq!(
            part_label(&long, 0),
            format!("P001 · {}", "é".repeat(PATTERN_NAME_SHOWN))
        );
    }
}
