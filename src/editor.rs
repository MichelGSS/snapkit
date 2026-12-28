//! Annotation editor: toolbar, drawing canvas and history.

use ab_glyph::FontArc;
use eframe::egui;
use egui::{Color32, Pos2, Rect, Sense, Stroke, StrokeKind, TextureHandle, TextureOptions, Vec2};
use image::RgbaImage;

use crate::icons::{self, Icon};
use crate::render::{self, CalloutStyle, Handle, Op, Point, Rgba, Stamp, StepGlyph, StepShape};
use crate::{theme, ui as kit};

fn cmd_key(key: &str) -> String {
    if cfg!(target_os = "macos") { format!("⌘{key}") } else { format!("Ctrl {key}") }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Tool {
    /// Picks an existing annotation to move, resize, change or delete.
    Select,
    Arrow,
    Line,
    Rect,
    Ellipse,
    Pen,
    Highlight,
    Text,
    Pixelate,
    /// Brings back the original capture wherever it passes, erasing what was drawn there.
    Erase,
    /// What looks like a strong blur, an alternative to pixelation.
    Blur,
    /// Smart eraser: covers the area with the background around it.
    Patch,
    /// Darkens everything except the dragged area.
    Spotlight,
    /// Ready-made symbols (check, cross, warning…), one per click.
    Stamp,
    /// Magnifier: copies the dragged region and shows the copy enlarged next to it.
    Magnify,
    /// Speech balloon: drag from the target to where the box goes, then type the text.
    Callout,
    Crop,
    /// Removes a strip from the middle of the image and joins the two parts.
    CutOut,
    /// Doesn't change the image: marks an area to have its text recognized (OCR).
    GrabText,
    /// Numbered markers in sequence (1, 2, 3…), one per click.
    Step,
}

/// Each tool with its name in Portuguese and in English.
const TOOLS: [(Tool, &str, &str); 20] = [
    (Tool::Select, "Selecionar", "Select"),
    (Tool::Erase, "Borracha", "Eraser"),
    (Tool::Arrow, "Seta", "Arrow"),
    (Tool::Line, "Linha", "Line"),
    (Tool::Rect, "Retângulo", "Rectangle"),
    (Tool::Ellipse, "Elipse", "Ellipse"),
    (Tool::Pen, "Caneta", "Pen"),
    (Tool::Highlight, "Marca-texto", "Highlighter"),
    (Tool::Text, "Texto", "Text"),
    (Tool::Callout, "Balão", "Callout"),
    (Tool::Pixelate, "Pixelizar", "Pixelate"),
    (Tool::Blur, "Desfocar", "Blur"),
    (Tool::Patch, "Borracha inteligente", "Smart eraser"),
    (Tool::Magnify, "Lupa", "Magnifier"),
    (Tool::Spotlight, "Holofote", "Spotlight"),
    (Tool::Stamp, "Carimbo", "Stamp"),
    (Tool::Crop, "Recortar", "Crop"),
    (Tool::CutOut, "Cortar faixa", "Cut out"),
    (Tool::GrabText, "Extrair texto", "Grab text"),
    (Tool::Step, "Passo", "Step"),
];

/// Alignment and distribution modes for two or more selected annotations.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AlignMode {
    Left,
    CenterH,
    Right,
    Top,
    CenterV,
    Bottom,
    DistributeH,
    DistributeV,
}

/// A tool and options combination kept for reuse with one click.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Style {
    pub name: String,
    tool: Tool,
    color: Rgba,
    width: f32,
    filled: bool,
    boxed: bool,
    dashed: bool,
    double: bool,
    stamp: Stamp,
    step_shape: StepShape,
    step_glyph: StepGlyph,
    callout_style: CalloutStyle,
    #[serde(default)]
    rect_radius: f32,
}

/// Tools in the compact quick annotation bar, over the screen.
const QUICK_TOOLS: [Tool; 9] = [
    Tool::Select,
    Tool::Arrow,
    Tool::Rect,
    Tool::Pen,
    Tool::Highlight,
    Tool::Text,
    Tool::Step,
    Tool::Pixelate,
    Tool::Blur,
];

/// Tools in the order and groups in which they appear in the left column.
const TOOL_GROUPS: [(&str, &str, &[Tool]); 6] = [
    ("Editar", "Edit", &[Tool::Select, Tool::Erase]),
    ("Desenhar", "Draw", &[Tool::Arrow, Tool::Line, Tool::Rect, Tool::Ellipse, Tool::Pen]),
    ("Explicar", "Explain", &[Tool::Text, Tool::Callout, Tool::Step, Tool::Stamp]),
    ("Destacar", "Highlight", &[Tool::Highlight, Tool::Spotlight, Tool::Magnify]),
    ("Ocultar", "Hide", &[Tool::Pixelate, Tool::Blur, Tool::Patch]),
    ("Imagem", "Image", &[Tool::Crop, Tool::CutOut, Tool::GrabText]),
];

/// The name in Portuguese or in English, depending on the interface language.
fn pick(pt: &'static str, en: &'static str) -> &'static str {
    if crate::i18n::english() { en } else { pt }
}

fn tool_label(tool: Tool) -> &'static str {
    TOOLS.iter().find(|(t, _, _)| *t == tool).map_or("", |(_, pt, en)| pick(pt, en))
}

/// How to use the tool, in one line.
fn tool_hint(tool: Tool) -> &'static str {
    match tool {
        Tool::Select => t!(
            "Clique em uma anotação para mover, redimensionar, mudar ou apagar",
            "Click an annotation to move, resize, change or delete it"
        ),
        Tool::Erase => t!(
            "Passe sobre uma anotação para apagar só esse trecho e mostrar a captura de novo",
            "Pass over an annotation to erase just that part and show the capture again"
        ),
        Tool::Text => t!(
            "Clique onde o texto começa  •  Enter confirma  •  Shift+Enter abre outra linha",
            "Click where the text starts  •  Enter confirms  •  Shift+Enter starts a new line"
        ),
        Tool::Callout => t!(
            "Arraste do ponto a apontar até onde o balão fica, depois digite",
            "Drag from the point to show to where the callout goes, then type"
        ),
        Tool::Step => t!("Cada clique coloca o próximo da sequência", "Each click places the next one in the sequence"),
        Tool::Stamp => t!("Cada clique coloca o símbolo escolhido", "Each click places the chosen symbol"),
        Tool::Magnify => t!(
            "Arraste sobre o trecho a ampliar; depois leve a cópia para onde quiser",
            "Drag over the part to enlarge; then move the copy wherever you like"
        ),
        Tool::Spotlight => t!("Arraste sobre a área que deve continuar clara", "Drag over the area that should stay bright"),
        Tool::Pixelate | Tool::Blur => t!("Arraste sobre o que deve ficar ilegível", "Drag over what should become unreadable"),
        Tool::Patch => t!(
            "Arraste sobre o que deve sumir; o fundo em volta continua por cima",
            "Drag over what should disappear; the background around it continues over it"
        ),
        Tool::Crop => t!("Arraste sobre a parte da imagem que fica", "Drag over the part of the image to keep"),
        Tool::CutOut => t!(
            "Arraste para baixo para tirar uma faixa horizontal, ou para o lado para tirar uma vertical",
            "Drag down to remove a horizontal strip, or sideways to remove a vertical one"
        ),
        Tool::GrabText => t!("Arraste sobre o texto a reconhecer e copiar", "Drag over the text to recognize and copy"),
        Tool::Arrow | Tool::Line | Tool::Rect | Tool::Ellipse | Tool::Pen | Tool::Highlight => {
            t!("Arraste sobre a imagem", "Drag over the image")
        }
    }
}

/// Tool that creates the `op` object type.
fn tool_for(op: &Op) -> Tool {
    match op {
        Op::Arrow { .. } => Tool::Arrow,
        Op::Line { .. } => Tool::Line,
        Op::Rect { .. } => Tool::Rect,
        Op::Ellipse { .. } => Tool::Ellipse,
        Op::Pen { .. } => Tool::Pen,
        Op::Erase { .. } => Tool::Erase,
        Op::Highlight { .. } => Tool::Highlight,
        Op::Text { .. } => Tool::Text,
        Op::Callout { .. } => Tool::Callout,
        Op::Step { .. } => Tool::Step,
        Op::Stamp { .. } => Tool::Stamp,
        Op::Sticker { .. } => Tool::Select,
        Op::Spotlight { .. } => Tool::Spotlight,
        Op::Pixelate { .. } => Tool::Pixelate,
        Op::Blur { .. } => Tool::Blur,
        Op::Patch { .. } => Tool::Patch,
        Op::Magnify { .. } => Tool::Magnify,
        Op::Crop { .. }
        | Op::Rotate { .. }
        | Op::Flip { .. }
        | Op::Resize { .. }
        | Op::Border { .. }
        | Op::Shadow { .. }
        | Op::Beautify { .. }
        | Op::CutOut { .. } => Tool::Crop,
    }
}

/// Which options make sense in the bar, depending on the tool or the selected object.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
struct Relevant {
    color: bool,
    /// Name of the slider, if it applies: stroke width, size or magnification.
    thickness: Option<&'static str>,
    filled: bool,
    dashed: bool,
    double: bool,
    boxed: bool,
    corner_radius: bool,
    step: bool,
    callout: bool,
    stamp: bool,
}

impl Relevant {
    fn for_tool(tool: Tool) -> Self {
        let stroke = Self { color: true, thickness: Some(t!("Espessura", "Thickness")), ..Self::default() };
        let sized = Self { color: true, thickness: Some(t!("Tamanho", "Size")), ..Self::default() };
        match tool {
            Tool::Arrow => Self { dashed: true, double: true, ..stroke },
            Tool::Line => Self { dashed: true, ..stroke },
            Tool::Rect => Self { filled: true, dashed: true, corner_radius: true, ..stroke },
            Tool::Ellipse => Self { filled: true, dashed: true, ..stroke },
            Tool::Pen => stroke,
            Tool::Erase => Self { thickness: Some(t!("Espessura", "Thickness")), ..Self::default() },
            Tool::Text => Self { boxed: true, ..sized },
            Tool::Callout => Self { callout: true, ..sized },
            Tool::Step => Self { step: true, ..sized },
            Tool::Stamp => Self { stamp: true, ..sized },
            Tool::Magnify => Self { thickness: Some(t!("Ampliação", "Zoom")), ..Self::default() },
            Tool::Select
            | Tool::Highlight
            | Tool::Spotlight
            | Tool::Pixelate
            | Tool::Blur
            | Tool::Patch
            | Tool::Crop
            | Tool::CutOut
            | Tool::GrabText => Self::default(),
        }
    }

    fn for_op(op: &Op) -> Self {
        // A finished highlight can change color, although the tool always starts in yellow.
        Self { color: op.color().is_some(), ..Self::for_tool(tool_for(op)) }
    }
}

const PALETTE: [Color32; 6] = [
    Color32::from_rgb(235, 64, 52),
    Color32::from_rgb(255, 138, 76),
    Color32::from_rgb(255, 214, 10),
    Color32::from_rgb(52, 199, 89),
    Color32::from_rgb(10, 132, 255),
    Color32::from_rgb(20, 20, 20),
];

const HIGHLIGHT_COLOR: Rgba = [255, 235, 60, 255];

/// egui's default font, reused to draw text on the image.
pub fn default_font() -> FontArc {
    let defs = egui::FontDefinitions::default();
    let name = defs
        .families
        .get(&egui::FontFamily::Proportional)
        .and_then(|names| names.first())
        .expect("egui without a default proportional font");
    let data = &defs.font_data[name];
    FontArc::try_from_vec((*data.font).as_ref().to_vec()).expect("invalid egui default font")
}

/// Editing history, kept apart from the interface so it can be tested.
///
/// Annotations are stored as a list of objects, and the image is redrawn from the original capture.
/// That's why an object can be changed or deleted after it's done. Undo takes the whole list back
/// to an earlier state.
pub struct History {
    original: RgbaImage,
    ops: Vec<Op>,
    undo: Vec<Vec<Op>>,
    redo: Vec<Vec<Op>>,
    current: RgbaImage,
    font: FontArc,
}

impl History {
    pub fn new(original: RgbaImage, font: FontArc) -> Self {
        Self { current: original.clone(), original, ops: Vec::new(), undo: Vec::new(), redo: Vec::new(), font }
    }

    /// Restores history from a base image and an existing list of operations, without undo/redo entries.
    pub fn from_parts(original: RgbaImage, ops: Vec<Op>, font: FontArc) -> Self {
        let current = render::render_all(&original, &ops, &font);
        Self { original, ops, undo: Vec::new(), redo: Vec::new(), current, font }
    }

    pub fn image(&self) -> &RgbaImage {
        &self.current
    }

    pub fn ops(&self) -> &[Op] {
        &self.ops
    }

    pub fn font(&self) -> &FontArc {
        &self.font
    }

    /// Index of the first object that can still be selected. Whatever came before the last crop is
    /// in another coordinate system and stays fixed in the image.
    pub fn first_object(&self) -> usize {
        self.ops.iter().rposition(|op| !op.is_object()).map_or(0, |i| i + 1)
    }

    /// Saves the current state as a point that Undo goes back to.
    pub fn checkpoint(&mut self) {
        self.undo.push(self.ops.clone());
        self.redo.clear();
    }

    pub fn push(&mut self, op: Op) {
        self.checkpoint();
        // The eraser depends on the original capture, so the whole image is rebuilt.
        if matches!(op, Op::Erase { .. }) {
            self.ops.push(op);
            self.rerender();
            return;
        }
        render::apply(&mut self.current, &op, &self.font);
        self.ops.push(op);
    }

    /// Replaces an object without creating an undo point: the caller uses [`Self::checkpoint`] once
    /// at the start of the gesture, so a whole drag is undone at once.
    pub fn set(&mut self, index: usize, op: Op) {
        if let Some(slot) = self.ops.get_mut(index) {
            *slot = op;
            self.rerender();
        }
    }

    pub fn remove(&mut self, index: usize) {
        if index < self.ops.len() {
            self.checkpoint();
            self.ops.remove(index);
            self.rerender();
        }
    }

    /// Appends multiple operations as a single undo step.
    pub fn push_batch(&mut self, new_ops: Vec<Op>) {
        if new_ops.is_empty() {
            return;
        }
        self.checkpoint();
        let has_erase = new_ops.iter().any(|op| matches!(op, Op::Erase { .. }));
        for op in new_ops {
            if !has_erase {
                render::apply(&mut self.current, &op, &self.font);
            }
            self.ops.push(op);
        }
        if has_erase {
            self.rerender();
        }
    }

    /// Removes multiple editable objects at once as a single undo step.
    pub fn remove_many(&mut self, indices: &[usize]) -> bool {
        let first = self.first_object();
        let mut valid: Vec<usize> = indices
            .iter()
            .copied()
            .filter(|&i| i >= first && i < self.ops.len())
            .collect();
        valid.sort_unstable();
        valid.dedup();
        if valid.is_empty() {
            return false;
        }
        self.checkpoint();
        for i in valid.into_iter().rev() {
            self.ops.remove(i);
        }
        self.rerender();
        true
    }

    /// Aligns or evenly distributes two or more editable objects in a single undo step.
    pub fn align_objects(&mut self, indices: &[usize], mode: AlignMode) -> bool {
        let first = self.first_object();
        let mut valid: Vec<usize> = indices
            .iter()
            .copied()
            .filter(|&i| i >= first && i < self.ops.len())
            .collect();
        valid.sort_unstable();
        valid.dedup();
        let min_count = if matches!(mode, AlignMode::DistributeH | AlignMode::DistributeV) { 3 } else { 2 };
        if valid.len() < min_count {
            return false;
        }
        let mut items: Vec<(usize, Point, Point)> = valid
            .into_iter()
            .filter_map(|i| {
                let (min, max) = self.ops[i].bounds(&self.font)?;
                Some((i, min, max))
            })
            .collect();
        if items.len() < min_count {
            return false;
        }

        let g_min_x = items.iter().map(|(_, min, _)| min.0).fold(f32::INFINITY, f32::min);
        let g_min_y = items.iter().map(|(_, min, _)| min.1).fold(f32::INFINITY, f32::min);
        let g_max_x = items.iter().map(|(_, _, max)| max.0).fold(f32::NEG_INFINITY, f32::max);
        let g_max_y = items.iter().map(|(_, _, max)| max.1).fold(f32::NEG_INFINITY, f32::max);

        let mut shifts: Vec<(usize, f32, f32)> = Vec::with_capacity(items.len());
        match mode {
            AlignMode::Left => {
                for &(i, min, _) in &items {
                    shifts.push((i, g_min_x - min.0, 0.0));
                }
            }
            AlignMode::CenterH => {
                let cx = (g_min_x + g_max_x) * 0.5;
                for &(i, min, max) in &items {
                    shifts.push((i, cx - (min.0 + max.0) * 0.5, 0.0));
                }
            }
            AlignMode::Right => {
                for &(i, _, max) in &items {
                    shifts.push((i, g_max_x - max.0, 0.0));
                }
            }
            AlignMode::Top => {
                for &(i, min, _) in &items {
                    shifts.push((i, 0.0, g_min_y - min.1));
                }
            }
            AlignMode::CenterV => {
                let cy = (g_min_y + g_max_y) * 0.5;
                for &(i, min, max) in &items {
                    shifts.push((i, 0.0, cy - (min.1 + max.1) * 0.5));
                }
            }
            AlignMode::Bottom => {
                for &(i, _, max) in &items {
                    shifts.push((i, 0.0, g_max_y - max.1));
                }
            }
            AlignMode::DistributeH => {
                items.sort_by(|a, b| ((a.1.0 + a.2.0) * 0.5).total_cmp(&((b.1.0 + b.2.0) * 0.5)));
                let first_min = items.first().unwrap().1.0;
                let last_max = items.last().unwrap().2.0;
                let total_w: f32 = items.iter().map(|(_, min, max)| max.0 - min.0).sum();
                let span = last_max - first_min;
                if span > total_w {
                    let gap = (span - total_w) / (items.len() - 1) as f32;
                    let mut cursor = first_min;
                    for &(i, min, max) in &items {
                        shifts.push((i, cursor - min.0, 0.0));
                        cursor += (max.0 - min.0) + gap;
                    }
                } else {
                    let c0 = (items.first().unwrap().1.0 + items.first().unwrap().2.0) * 0.5;
                    let c1 = (items.last().unwrap().1.0 + items.last().unwrap().2.0) * 0.5;
                    let step = (c1 - c0) / (items.len() - 1) as f32;
                    for (k, &(i, min, max)) in items.iter().enumerate() {
                        let target_cx = c0 + step * k as f32;
                        shifts.push((i, target_cx - (min.0 + max.0) * 0.5, 0.0));
                    }
                }
            }
            AlignMode::DistributeV => {
                items.sort_by(|a, b| ((a.1.1 + a.2.1) * 0.5).total_cmp(&((b.1.1 + b.2.1) * 0.5)));
                let first_min = items.first().unwrap().1.1;
                let last_max = items.last().unwrap().2.1;
                let total_h: f32 = items.iter().map(|(_, min, max)| max.1 - min.1).sum();
                let span = last_max - first_min;
                if span > total_h {
                    let gap = (span - total_h) / (items.len() - 1) as f32;
                    let mut cursor = first_min;
                    for &(i, min, max) in &items {
                        shifts.push((i, 0.0, cursor - min.1));
                        cursor += (max.1 - min.1) + gap;
                    }
                } else {
                    let c0 = (items.first().unwrap().1.1 + items.first().unwrap().2.1) * 0.5;
                    let c1 = (items.last().unwrap().1.1 + items.last().unwrap().2.1) * 0.5;
                    let step = (c1 - c0) / (items.len() - 1) as f32;
                    for (k, &(i, min, max)) in items.iter().enumerate() {
                        let target_cy = c0 + step * k as f32;
                        shifts.push((i, 0.0, target_cy - (min.1 + max.1) * 0.5));
                    }
                }
            }
        }

        if shifts.iter().all(|&(_, dx, dy)| dx.abs() < 0.05 && dy.abs() < 0.05) {
            return false;
        }
        self.checkpoint();
        for (i, dx, dy) in shifts {
            if let Some(op) = self.ops.get_mut(i) {
                op.translate(dx, dy);
            }
        }
        self.rerender();
        true
    }

    /// Moves an editable object backward or forward in the Z-order within `first_object()..ops.len()`.
    pub fn reorder_object(&mut self, idx: usize, to_front: bool, all_the_way: bool, font: &FontArc) -> Option<usize> {
        let first = self.first_object();
        if idx < first || idx >= self.ops.len() {
            return None;
        }
        let last = self.ops.len() - 1;
        let target = match (to_front, all_the_way) {
            (true, true) => last,
            (true, false) => (idx + 1).min(last),
            (false, true) => first,
            (false, false) => idx.saturating_sub(1).max(first),
        };
        if target == idx {
            return Some(idx);
        }
        self.checkpoint();
        let op = self.ops.remove(idx);
        self.ops.insert(target, op);
        self.current = render::render_all(&self.original, &self.ops, font);
        Some(target)
    }

    fn rerender(&mut self) {
        self.current = render::render_all(&self.original, &self.ops, &self.font);
    }

    /// Replaces the original capture and shifts every object (including the ones kept for undo and
    /// redo) by `(dx, dy)` pixels.
    pub fn rebase(&mut self, original: RgbaImage, dx: f32, dy: f32) {
        self.original = original;
        if dx != 0.0 || dy != 0.0 {
            let shift_list = |list: &mut [Op]| {
                for op in list {
                    op.rebase_translate(dx, dy);
                    // Operations after a crop or whole-image transform are already in the
                    // coordinate system of that transform, not the original capture's.
                    if matches!(
                        op,
                        Op::Crop { .. }
                            | Op::Rotate { .. }
                            | Op::Flip { .. }
                            | Op::Resize { .. }
                            | Op::Beautify { .. }
                    ) {
                        break;
                    }
                }
            };
            shift_list(&mut self.ops);
            for saved in self.undo.iter_mut().chain(self.redo.iter_mut()) {
                shift_list(saved);
            }
        }
        self.rerender();
    }

    /// Number of the next step marker: one more than the largest in the image. Undoing a marker
    /// gives its number back.
    pub fn next_step(&self) -> u32 {
        let highest = self.ops.iter().filter_map(|op| match op {
            Op::Step { number, .. } => Some(*number),
            _ => None,
        });
        highest.max().unwrap_or(0) + 1
    }

    /// Forgets the undo and redo steps; the current state becomes the starting point.
    pub fn forget_undo(&mut self) {
        self.undo.clear();
        self.redo.clear();
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn undo(&mut self) -> bool {
        let Some(previous) = self.undo.pop() else { return false };
        self.redo.push(std::mem::replace(&mut self.ops, previous));
        self.rerender();
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(next) = self.redo.pop() else { return false };
        self.undo.push(std::mem::replace(&mut self.ops, next));
        self.rerender();
        true
    }
}

struct PendingText {
    pos: Point,
    text: String,
    focused: bool,
    /// Index of the text being rewritten; `None` for a new text.
    edit: Option<usize>,
    /// Text of a new callout: where the tail points. `pos` is then the center of the box.
    callout_tip: Option<Point>,
}

/// Dragging a selected object: the whole object or one of its control points.
struct ObjDrag {
    index: usize,
    handle: Option<Handle>,
    start: Point,
    orig: Op,
    current: Op,
}

/// Dragging multiple selected objects together.
struct GroupDrag {
    start: Point,
    originals: Vec<(usize, Op)>,
}

/// Above this size, the image is redrawn only when the mouse is released; during the drag only the
/// outline shows. Redrawing a huge scrolling capture every frame would stall.
const LIVE_PIXELS: u64 = 12_000_000;

pub struct Editor {
    history: History,
    texture: TextureHandle,
    /// Largest texture side the graphics card accepts (see [`texture_image`]).
    max_texture: usize,
    /// Accent color of the current theme (outlines and control points).
    accent: Color32,
    tool: Tool,
    color: Color32,
    width: f32,
    /// Rectangles and ellipses come out filled instead of just outlined.
    filled: bool,
    /// Texts come out with a background box.
    boxed: bool,
    /// Arrows, lines and outlines come out dashed.
    dashed: bool,
    /// Arrows come out with a head on both ends.
    double: bool,
    /// Corner radius for rectangles (`0.0` = sharp corners).
    rect_radius: f32,
    /// Symbol that the Stamp tool places.
    stamp: Stamp,
    step_shape: StepShape,
    step_glyph: StepGlyph,
    callout_style: CalloutStyle,
    /// Name typed in the Styles menu for the next style to save.
    style_name: String,
    /// Fixed rectangle in which to draw the image this frame (quick annotation); `None` in the
    /// regular editor.
    fixed_rect: Option<Rect>,
    /// Image menu: the image size when the fields were filled in, and the requested size.
    resize_from: (u32, u32),
    resize_to: (u32, u32),
    resize_lock: bool,
    /// Border width in the Image menu, in pixels.
    border_px: u32,
    /// Beautifier mockup settings in the Image menu.
    beautify_preset: u8,
    beautify_padding: u32,
    beautify_radius: u32,
    beautify_shadow: u32,
    /// Eyedropper mode: next click on the image picks its pixel color.
    eyedropper: bool,
    /// Active smart alignment guides while dragging an object: `(true, x_px)` for vertical, `(false, y_px)` for horizontal.
    smart_guides: Vec<(bool, f32)>,
    drag_start: Option<Point>,
    pen_points: Vec<Point>,
    pending_text: Option<PendingText>,
    /// Area marked with the Grab text tool, waiting for whoever runs the OCR.
    text_request: Option<(Point, Point)>,
    /// Requested automatic sensitive-data redaction pass via OCR.
    redact_request: bool,
    /// Grows with every change to the image; whoever saves compares it with the last saved value.
    revision: u64,
    changed_at: std::time::Instant,
    /// Index, in the history list, of the single object selected with the Select tool.
    selected: Option<usize>,
    /// Indices of two or more objects selected simultaneously (`Ctrl+Click`, `Ctrl+A`, or marquee).
    multi_selected: Vec<usize>,
    /// Active rubber-band marquee selection rectangle `(origin, current)` in image coordinates.
    marquee: Option<(Point, Point)>,
    drag: Option<ObjDrag>,
    group_drag: Option<GroupDrag>,
    /// There's already an undo point for the gesture in progress.
    gesture_open: bool,
    /// Zoom chosen by the user; `None` fits the whole image in the window.
    zoom: Option<f32>,
    /// Offset of the image center from the center of the drawing area, in screen points.
    pan: Vec2,
    /// Scale used in the last frame (screen points per image pixel).
    view_scale: f32,
}

const ZOOM_MIN: f32 = 0.05;
const ZOOM_MAX: f32 = 16.0;
const ZOOM_STEP: f32 = 1.25;

impl Editor {
    fn with_history(ctx: &egui::Context, history: History, accent: Color32) -> Self {
        let max_texture = ctx.input(|i| i.max_texture_side);
        let texture = ctx.load_texture("editing", texture_image(history.image(), max_texture), TextureOptions::LINEAR);
        Self {
            history,
            texture,
            max_texture,
            accent,
            tool: Tool::Arrow,
            color: PALETTE[0],
            width: 4.0,
            filled: false,
            boxed: false,
            dashed: false,
            double: false,
            rect_radius: 0.0,
            stamp: Stamp::Check,
            step_shape: StepShape::Circle,
            step_glyph: StepGlyph::Number,
            callout_style: CalloutStyle::Rounded,
            style_name: String::new(),
            fixed_rect: None,
            resize_from: (0, 0),
            resize_to: (0, 0),
            resize_lock: true,
            border_px: 4,
            beautify_preset: 0,
            beautify_padding: 48,
            beautify_radius: 12,
            beautify_shadow: 24,
            eyedropper: false,
            smart_guides: Vec::new(),
            drag_start: None,
            pen_points: Vec::new(),
            pending_text: None,
            text_request: None,
            redact_request: false,
            revision: 0,
            changed_at: std::time::Instant::now(),
            selected: None,
            multi_selected: Vec::new(),
            marquee: None,
            drag: None,
            group_drag: None,
            gesture_open: false,
            zoom: None,
            pan: Vec2::ZERO,
            view_scale: 1.0,
        }
    }

    pub fn new(ctx: &egui::Context, image: RgbaImage, accent: Color32) -> Self {
        Self::with_history(ctx, History::new(image, default_font()), accent)
    }

    /// Restores an editor from a saved base image and annotation operations.
    pub fn from_parts(ctx: &egui::Context, base: RgbaImage, ops: Vec<render::Op>, accent: Color32) -> Self {
        let mut editor = Self::with_history(ctx, History::from_parts(base, ops, default_font()), accent);
        if !editor.is_blank() {
            editor.tool = Tool::Select;
        }
        editor
    }

    /// Changes the accent color (outlines and control points) when the theme changes.
    pub fn set_accent(&mut self, accent: Color32) {
        self.accent = accent;
    }

    /// Nothing has been annotated yet.
    pub fn is_blank(&self) -> bool {
        self.history.ops().is_empty()
    }

    /// Only the annotations, on a transparent background: what follows the cursor while the quick
    /// annotation area is moved, with the live screen underneath.
    pub fn annotations_image(&self) -> egui::ColorImage {
        let (w, h) = self.history.image().dimensions();
        let clear = RgbaImage::new(w, h);
        texture_image(&render::render_all(&clear, self.history.ops(), self.history.font()), self.max_texture)
    }

    /// Replaces the photo underneath (the quick annotation area was moved or resized) and keeps the
    /// annotations, shifted by `(dx, dy)` pixels, along with undo and redo.
    pub fn rebase(&mut self, image: RgbaImage, dx: f32, dy: f32) {
        self.commit_pending_text();
        self.history.rebase(image, dx, dy);
        self.drag_start = None;
        self.pen_points.clear();
        self.pending_text = None;
        self.text_request = None;
        self.redact_request = false;
        self.marquee = None;
        self.drag = None;
        self.group_drag = None;
        self.gesture_open = false;
        self.zoom = None;
        self.pan = Vec2::ZERO;
        self.refresh_texture();
    }

    /// Editor that opens with ready-made annotations on the image, still movable and editable.
    pub fn with_ops(ctx: &egui::Context, image: RgbaImage, ops: Vec<Op>, accent: Color32) -> Self {
        let mut editor = Self::new(ctx, image, accent);
        for op in ops {
            editor.history.push(op);
        }
        // Opening doesn't count as an edit: Undo must not remove what came ready-made.
        editor.history.forget_undo();
        editor.refresh_texture();
        editor.tool = Tool::Select;
        editor
    }

    /// Final image, with every annotation applied.
    pub fn image(&self) -> &RgbaImage {
        self.history.image()
    }

    /// Original unannotated base image.
    pub fn base_image(&self) -> &RgbaImage {
        &self.history.original
    }

    /// Current list of operations applied on top of [`Self::base_image`].
    pub fn ops(&self) -> &[render::Op] {
        self.history.ops()
    }

    /// The part of the image marked with Grab text, if there's a pending request.
    pub fn take_text_request(&mut self) -> Option<RgbaImage> {
        let (a, b) = self.text_request.take()?;
        self.commit_pending_text();
        crate::capture::crop(self.history.image(), a.0, a.1, b.0, b.1)
    }

    /// Returns `true` once if the user requested an automatic OCR sensitive-data redaction pass.
    pub fn take_redact_request(&mut self) -> bool {
        if self.redact_request {
            self.redact_request = false;
            self.commit_pending_text();
            true
        } else {
            false
        }
    }

    /// Pastes an RGBA image onto the center of the canvas as a movable, resizable, rotatable
    /// [`Op::Sticker`] layer and selects it.
    pub fn paste_image(&mut self, img: RgbaImage) {
        if img.width() == 0 || img.height() == 0 {
            return;
        }
        self.commit_pending_text();
        let (cw, ch) = (self.history.image().width() as f32, self.history.image().height() as f32);
        let (sw, sh) = (img.width() as f32, img.height() as f32);
        let max_w = (cw * 0.8).max(32.0);
        let max_h = (ch * 0.8).max(32.0);
        let fit = (max_w / sw).min(max_h / sh).min(1.0);
        let (dw, dh) = (sw * fit, sh * fit);
        let ax = ((cw - dw) * 0.5).max(0.0);
        let ay = ((ch - dh) * 0.5).max(0.0);
        let op = Op::Sticker {
            a: (ax, ay),
            b: (ax + dw, ay + dh),
            angle: 0.0,
            image: render::StickerData::new(img),
        };
        self.commit(op);
        self.tool = Tool::Select;
        self.multi_selected.clear();
        self.select(self.history.ops().len() - 1);
    }

    /// Covers a batch of `(x1, y1, x2, y2)` regions with `Op::Blur`, whatever the active tool, in a
    /// single undo step, and selects them. They can be moved, resized, and deleted like any other.
    /// The corners go out to whole pixels, so that no edge of the text is left outside.
    pub fn apply_redactions(&mut self, boxes: &[(f32, f32, f32, f32)]) -> usize {
        if boxes.is_empty() {
            return 0;
        }
        self.commit_pending_text();
        let ops: Vec<Op> = boxes
            .iter()
            .map(|&(x1, y1, x2, y2)| Op::Blur { a: (x1.floor(), y1.floor()), b: (x2.ceil(), y2.ceil()) })
            .collect();
        let count = ops.len();
        let start_idx = self.history.ops().len();
        self.gesture_open = false;
        self.history.push_batch(ops);
        self.refresh_texture();
        self.tool = Tool::Select;
        self.drag = None;
        self.group_drag = None;
        if count == 1 {
            self.multi_selected.clear();
            self.select(start_idx);
        } else {
            self.selected = None;
            self.multi_selected = (start_idx..start_idx + count).collect();
        }
        count
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Time since the last change to the image.
    pub fn idle_time(&self) -> std::time::Duration {
        self.changed_at.elapsed()
    }

    /// Every change to the image goes through here.
    fn refresh_texture(&mut self) {
        self.texture.set(texture_image(self.history.image(), self.max_texture), TextureOptions::LINEAR);
        self.revision += 1;
        self.changed_at = std::time::Instant::now();
    }

    fn commit(&mut self, op: Op) {
        self.gesture_open = false;
        self.history.push(op);
        self.refresh_texture();
    }

    fn clear_selection(&mut self) {
        self.selected = None;
        self.multi_selected.clear();
        self.marquee = None;
        self.drag = None;
        self.group_drag = None;
    }

    fn undo(&mut self) {
        self.pending_text = None;
        self.clear_selection();
        self.gesture_open = false;
        if self.history.undo() {
            self.refresh_texture();
        }
    }

    fn redo(&mut self) {
        self.pending_text = None;
        self.clear_selection();
        self.gesture_open = false;
        if self.history.redo() {
            self.refresh_texture();
        }
    }

    /// Changes the zoom while keeping in place whatever is at the center of the drawing area.
    fn set_zoom(&mut self, zoom: f32) {
        let zoom = zoom.clamp(ZOOM_MIN, ZOOM_MAX);
        self.pan *= zoom / self.view_scale;
        self.zoom = Some(zoom);
    }

    /// Shows the whole image in the window again.
    fn zoom_to_fit(&mut self) {
        self.zoom = None;
        self.pan = Vec2::ZERO;
    }

    fn rgba(&self) -> Rgba {
        self.color.to_array()
    }

    /// Radius of the step marker, in image pixels.
    fn step_radius(&self) -> f32 {
        render::step_radius_for(self.width)
    }

    fn text_size(&self) -> f32 {
        render::text_size_for(self.width)
    }

    /// Tool column, rendered as a compact icon rail (default) or expanded icon + label list.
    pub fn tools_ui(&mut self, ui: &mut egui::Ui, expanded: &mut bool) {
        let pal = theme::current_palette(ui.ctx());
        let total = ui.available_rect_before_wrap();
        let footer_h = 34.0;
        let scroll_rect = Rect::from_min_max(
            total.min,
            Pos2::new(total.max.x, (total.max.y - footer_h).max(total.min.y + 40.0)),
        );
        let footer_rect = Rect::from_min_max(
            Pos2::new(total.min.x, scroll_rect.max.y),
            total.max,
        );

        ui.scope_builder(egui::UiBuilder::new().max_rect(scroll_rect), |ui| {
            egui::ScrollArea::vertical()
                .id_salt("tools_scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 3.0;
                    for (idx, (pt, en, tools)) in TOOL_GROUPS.iter().enumerate() {
                        if *expanded {
                            if idx > 0 {
                                ui.add_space(6.0);
                            }
                            ui.label(
                                kit::semibold(pick(pt, en).to_uppercase())
                                    .size(10.0)
                                    .color(pal.text_muted),
                            );
                        } else if idx > 0 {
                            let (div_rect, _) =
                                ui.allocate_exact_size(Vec2::new(38.0, 8.0), Sense::hover());
                            let y = div_rect.center().y;
                            ui.painter().line_segment(
                                [
                                    Pos2::new(div_rect.center().x - 10.0, y),
                                    Pos2::new(div_rect.center().x + 10.0, y),
                                ],
                                Stroke::new(1.0, pal.border_subtle),
                            );
                        }
                        for tool in *tools {
                            let resp = kit::rail_tool_button(
                                ui,
                                icons::for_tool(*tool),
                                tool_label(*tool),
                                tool_hint(*tool),
                                self.tool == *tool,
                                *expanded,
                            );
                            if resp.clicked() {
                                self.commit_pending_text();
                                self.tool = *tool;
                                self.clear_selection();
                            }
                        }
                    }
                });
        });

        ui.scope_builder(egui::UiBuilder::new().max_rect(footer_rect), |ui| {
            ui.painter().line_segment(
                [
                    Pos2::new(footer_rect.min.x, footer_rect.min.y),
                    Pos2::new(footer_rect.max.x, footer_rect.min.y),
                ],
                Stroke::new(1.0, pal.border_subtle),
            );
            ui.add_space(4.0);
            if *expanded {
                if kit::ghost_button(
                    ui,
                    Some(Icon::PanelLeft),
                    t!("Recolher", "Collapse"),
                    false,
                )
                .on_hover_text(t!(
                    "Mostrar só os ícones das ferramentas",
                    "Show only tool icons"
                ))
                .clicked()
                {
                    *expanded = false;
                }
            } else {
                ui.with_layout(egui::Layout::top_down(egui::Align::Center), |ui| {
                    if kit::icon_button(ui, Icon::PanelLeft, false, 28.0)
                        .on_hover_text(t!(
                            "Expandir nomes das ferramentas",
                            "Expand tool names"
                        ))
                        .clicked()
                    {
                        *expanded = true;
                    }
                });
            }
        });
    }

    /// Zoom controls, for the bottom bar. The caller uses a right-to-left layout.
    pub fn zoom_ui(&mut self, ui: &mut egui::Ui) {
        let pal = theme::current_palette(ui.ctx());
        egui::Frame::NONE
            .fill(pal.bg_surface)
            .stroke(Stroke::new(1.0, pal.border_subtle))
            .corner_radius(egui::CornerRadius::same(6))
            .inner_margin(egui::Margin::symmetric(4, 1))
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                if kit::small_ghost_button(ui, None, "100%", false)
                    .on_hover_text(tf!("Tamanho real ({})", "Actual size ({})", cmd_key("1")))
                    .clicked()
                {
                    self.set_zoom(1.0);
                }
                if kit::small_ghost_button(ui, None, t!("Ajustar", "Fit"), self.zoom.is_none())
                    .on_hover_text(tf!(
                        "Imagem inteira na janela ({})",
                        "Whole image in the window ({})",
                        cmd_key("0")
                    ))
                    .clicked()
                {
                    self.zoom_to_fit();
                }
                if kit::small_ghost_button(ui, None, "+", false)
                    .on_hover_text(tf!(
                        "Aumentar ({} ou {} e a roda do mouse)",
                        "Zoom in ({} or {} and the mouse wheel)",
                        cmd_key("+"),
                        if cfg!(target_os = "macos") { "⌘" } else { "Ctrl" }
                    ))
                    .clicked()
                {
                    self.set_zoom(self.view_scale * ZOOM_STEP);
                }
                ui.label(
                    egui::RichText::new(format!("{:.0}%", self.view_scale * 100.0))
                        .size(11.5)
                        .color(pal.text_primary),
                );
                if kit::small_ghost_button(ui, None, "−", false)
                    .on_hover_text(tf!("Diminuir ({})", "Zoom out ({})", cmd_key("-")))
                    .clicked()
                {
                    self.set_zoom(self.view_scale / ZOOM_STEP);
                }
            });
        ui.add_space(6.0);
        let img = self.history.image();
        ui.label(
            egui::RichText::new(format!("{} × {} px", img.width(), img.height()))
                .size(11.5)
                .color(pal.text_muted),
        );
    }

    /// Current tool and options as a style. With an object selected, its type applies.
    fn current_style(&self, name: String) -> Style {
        let tool = self.selection().map_or(self.tool, |i| tool_for(&self.history.ops()[i]));
        Style {
            name,
            tool,
            color: self.rgba(),
            width: self.width,
            filled: self.filled,
            boxed: self.boxed,
            dashed: self.dashed,
            double: self.double,
            stamp: self.stamp,
            step_shape: self.step_shape,
            step_glyph: self.step_glyph,
            callout_style: self.callout_style,
            rect_radius: self.rect_radius,
        }
    }

    /// Switches to the style's tool, with its options already set.
    fn apply_style(&mut self, style: &Style) {
        self.commit_pending_text();
        let [r, g, b, a] = style.color;
        self.tool = style.tool;
        self.color = Color32::from_rgba_unmultiplied(r, g, b, a);
        self.width = style.width.clamp(1.0, 24.0);
        (self.filled, self.boxed, self.dashed, self.double) = (style.filled, style.boxed, style.dashed, style.double);
        self.rect_radius = style.rect_radius.clamp(0.0, 64.0);
        (self.stamp, self.step_shape, self.step_glyph) = (style.stamp, style.step_shape, style.step_glyph);
        self.callout_style = style.callout_style;
        self.clear_selection();
    }

    /// Styles menu: apply, save the current one or delete. Returns `true` if the list changed.
    fn styles_menu(&mut self, ui: &mut egui::Ui, styles: &mut Vec<Style>) -> bool {
        let mut changed = false;
        kit::ghost_menu_button(ui, Some(Icon::Styles), t!("Estilos", "Styles"), |ui| {
            ui.set_min_width(240.0);
            if styles.is_empty() {
                ui.weak(t!("Nenhum estilo salvo ainda.", "No saved style yet."));
            }
            let (mut apply, mut remove) = (None, None);
            for (i, style) in styles.iter().enumerate() {
                ui.horizontal(|ui| {
                    let [r, g, b, a] = style.color;
                    let (swatch, _) = ui.allocate_exact_size(Vec2::splat(12.0), Sense::hover());
                    ui.painter().circle_filled(swatch.center(), 5.5, Color32::from_rgba_unmultiplied(r, g, b, a));
                    if ui.button(&style.name).on_hover_text(tool_label(style.tool)).clicked() {
                        apply = Some(i);
                    }
                    if ui.small_button("×").on_hover_text(t!("Apagar este estilo", "Delete this style")).clicked() {
                        remove = Some(i);
                    }
                });
            }
            ui.separator();
            ui.weak(t!("Guardar a ferramenta e as opções de agora", "Save the current tool and options"));
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut self.style_name).hint_text(t!("Nome (opcional)", "Name (optional)")).desired_width(130.0));
                if ui.button(t!("Salvar", "Save")).clicked() {
                    let typed = self.style_name.trim().to_owned();
                    let mut style = self.current_style(typed);
                    if style.name.is_empty() {
                        style.name = format!("{} {}", tool_label(style.tool), styles.len() + 1);
                    }
                    styles.push(style);
                    self.style_name.clear();
                    changed = true;
                }
            });
            if let Some(i) = apply {
                let style = styles[i].clone();
                self.apply_style(&style);
                ui.close();
            }
            if let Some(i) = remove {
                styles.remove(i);
                changed = true;
            }
        });
        changed
    }

    /// Image menu: changes that apply to the whole image.
    fn image_menu(&mut self, ui: &mut egui::Ui) {
        let (iw, ih) = (self.history.image().width(), self.history.image().height());
        // The size fields follow the image whenever it changes.
        if self.resize_from != (iw, ih) {
            self.resize_from = (iw, ih);
            self.resize_to = (iw, ih);
        }
        let mut op = None;
        let mut paste_clip = false;
        let mut auto_redact = false;
        kit::ghost_menu_button(ui, Some(Icon::ImageOps), t!("Imagem", "Image"), |ui| {
            ui.set_min_width(250.0);
            if ui
                .button(tf!("Colar imagem como camada ({})", "Paste image as layer ({})", cmd_key("V")))
                .on_hover_text(t!(
                    "Cola a imagem da área de transferência sobre o quadro atual como um objeto editável.",
                    "Pastes the clipboard image onto the canvas as an editable object."
                ))
                .clicked()
            {
                paste_clip = true;
                ui.close();
            }
            if ui
                .button(t!("Ocultar dados sensíveis (OCR)", "Auto-redact sensitive data (OCR)"))
                .on_hover_text(t!(
                    "Detecta e-mails, CPFs, cartões, telefones, IPs e chaves de API na imagem e cobre cada um com um desfoque forte e editável.",
                    "Detects emails, IDs, cards, phones, IPs, and API keys in the image and covers each one with a strong, editable blur."
                ))
                .clicked()
            {
                auto_redact = true;
                ui.close();
            }
            ui.separator();
            if ui.button(t!("Girar para a esquerda", "Rotate left")).clicked() {
                op = Some(Op::Rotate { clockwise: false });
            }
            if ui.button(t!("Girar para a direita", "Rotate right")).clicked() {
                op = Some(Op::Rotate { clockwise: true });
            }
            if ui.button(t!("Espelhar na horizontal", "Flip horizontally")).clicked() {
                op = Some(Op::Flip { horizontal: true });
            }
            if ui.button(t!("Espelhar na vertical", "Flip vertically")).clicked() {
                op = Some(Op::Flip { horizontal: false });
            }
            ui.separator();
            ui.weak(t!("Tamanho", "Size"));
            ui.horizontal(|ui| {
                let (mut w, mut h) = self.resize_to;
                let w_changed = ui.add(egui::DragValue::new(&mut w).range(1..=20000).suffix(" px")).changed();
                ui.label("×");
                let h_changed = ui.add(egui::DragValue::new(&mut h).range(1..=20000).suffix(" px")).changed();
                if self.resize_lock {
                    if w_changed {
                        h = scaled_side(w, iw, ih);
                        if h > 20_000 {
                            h = 20_000;
                            w = scaled_side(h, ih, iw).min(20_000);
                        }
                    } else if h_changed {
                        w = scaled_side(h, ih, iw);
                        if w > 20_000 {
                            w = 20_000;
                            h = scaled_side(w, iw, ih).min(20_000);
                        }
                    }
                }
                self.resize_to = (w, h);
            });
            ui.checkbox(&mut self.resize_lock, t!("Manter proporção", "Keep proportions"));
            let (width, height) = self.resize_to;
            if ui.add_enabled((width, height) != (iw, ih), egui::Button::new(t!("Aplicar tamanho", "Apply size"))).clicked() {
                op = Some(Op::Resize { width, height });
            }
            ui.separator();
            ui.weak(t!("Moldura", "Frame"));
            ui.horizontal(|ui| {
                ui.add(egui::DragValue::new(&mut self.border_px).range(1..=200).suffix(" px"));
                if ui.button(t!("Borda na cor atual", "Border in the current color")).clicked() {
                    op = Some(Op::Border { width: self.border_px, color: self.rgba() });
                }
            });
            if ui
                .button(t!("Sombra", "Shadow"))
                .on_hover_text(t!("Margem branca com sombra, para colar em documentos", "White margin with a shadow, for pasting into documents"))
                .clicked()
            {
                op = Some(Op::Shadow { size: 24 });
            }
            ui.separator();
            ui.weak(t!("Plano de fundo (mockup)", "Background mockup"));
            let preset_idx = (self.beautify_preset as usize).min(render::BEAUTIFY_PRESETS.len() - 1);
            let (_, _, pt_name, en_name) = render::BEAUTIFY_PRESETS[preset_idx];
            egui::ComboBox::from_id_salt("beautify_preset")
                .selected_text(pick(pt_name, en_name))
                .show_ui(ui, |ui| {
                    for (idx, (ca, cb, pt, en)) in render::BEAUTIFY_PRESETS.iter().enumerate() {
                        ui.horizontal(|ui| {
                            let (swatch, _) = ui.allocate_exact_size(Vec2::new(20.0, 12.0), Sense::hover());
                            let left = Rect::from_min_max(swatch.min, Pos2::new(swatch.center().x, swatch.max.y));
                            let right = Rect::from_min_max(Pos2::new(swatch.center().x, swatch.min.y), swatch.max);
                            ui.painter().rect_filled(left, 2.0, Color32::from_rgba_unmultiplied(ca[0], ca[1], ca[2], ca[3]));
                            ui.painter().rect_filled(right, 2.0, Color32::from_rgba_unmultiplied(cb[0], cb[1], cb[2], cb[3]));
                            ui.selectable_value(&mut self.beautify_preset, idx as u8, pick(pt, en));
                        });
                    }
                });
            ui.horizontal(|ui| {
                ui.label(t!("Margem", "Padding"));
                ui.add(egui::DragValue::new(&mut self.beautify_padding).range(8..=200).suffix(" px"));
            });
            ui.horizontal(|ui| {
                ui.label(t!("Cantos", "Corners"));
                ui.add(egui::DragValue::new(&mut self.beautify_radius).range(0..=64).suffix(" px"));
            });
            ui.horizontal(|ui| {
                ui.label(t!("Sombra", "Shadow"));
                ui.add(egui::DragValue::new(&mut self.beautify_shadow).range(0..=64).suffix(" px"));
            });
            if ui.button(t!("Aplicar plano de fundo", "Apply background")).clicked() {
                op = Some(Op::Beautify {
                    preset: self.beautify_preset,
                    padding: self.beautify_padding,
                    radius: self.beautify_radius,
                    shadow: self.beautify_shadow,
                });
            }
        });
        if paste_clip
            && let Ok(mut cb) = arboard::Clipboard::new()
            && let Ok(img) = cb.get_image()
            && let Some(rgba) = RgbaImage::from_raw(img.width as u32, img.height as u32, img.bytes.into_owned())
        {
            self.paste_image(rgba);
        }
        if auto_redact {
            self.redact_request = true;
        }
        if let Some(op) = op {
            self.commit_pending_text();
            self.clear_selection();
            self.commit(op);
        }
    }

    fn color_ui(&mut self, ui: &mut egui::Ui) {
        ui.spacing_mut().item_spacing.x = 3.0;
        for c in PALETTE {
            if kit::color_dot(ui, c, self.color == c, 17.0).clicked() {
                self.color = c;
                self.eyedropper = false;
            }
        }
        ui.add_space(2.0);
        ui.color_edit_button_srgba(&mut self.color).on_hover_text(t!("Outra cor", "Other color"));
        if kit::icon_button(ui, Icon::Eyedropper, self.eyedropper, 25.0)
            .on_hover_text(t!(
                "Conta-gotas: clique em qualquer ponto da imagem para copiar a cor (I)",
                "Eyedropper: click anywhere on the image to pick its color (I)"
            ))
            .clicked()
        {
            self.eyedropper = !self.eyedropper;
        }
    }

    fn prune_multi_selection(&mut self) {
        let first = self.history.first_object();
        let len = self.history.ops().len();
        self.multi_selected.retain(|&i| i >= first && i < len);
        self.multi_selected.sort_unstable();
        self.multi_selected.dedup();
        if self.multi_selected.len() == 1 {
            let only = self.multi_selected.pop().unwrap();
            self.select(only);
        }
    }

    /// Options bar: shows only what applies to the active tool or the selected object. `styles` is
    /// the list of saved styles; the return value says whether it changed and needs to be saved.
    pub fn options_ui(&mut self, ui: &mut egui::Ui, styles: &mut Vec<Style>) -> bool {
        let mut styles_changed = false;
        self.prune_multi_selection();
        let multi_count = self.multi_selected.len();
        let before = (
            self.color,
            self.width,
            self.filled,
            self.boxed,
            self.dashed,
            self.double,
            self.stamp,
            self.rect_radius,
        );
        let before_style = (self.step_shape, self.step_glyph, self.callout_style);
        let selection = if multi_count >= 2 { None } else { self.selection() };
        let selected_op = selection.map(|i| self.history.ops()[i].clone());
        let show = if multi_count >= 2 {
            Relevant { color: true, ..Relevant::default() }
        } else {
            match &selected_op {
                Some(op) => Relevant::for_op(op),
                None => Relevant::for_tool(self.tool),
            }
        };
        let mut align_req: Option<AlignMode> = None;
        let mut multi_dup = false;
        let mut multi_del = false;
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled_ui(self.history.can_undo(), |ui| kit::icon_button(ui, Icon::Undo, false, 26.0))
                .inner
                .on_hover_text(tf!("Desfazer ({})", "Undo ({})", cmd_key("Z")))
                .clicked()
            {
                self.undo();
            }
            if ui
                .add_enabled_ui(self.history.can_redo(), |ui| kit::icon_button(ui, Icon::Redo, false, 26.0))
                .inner
                .on_hover_text(tf!("Refazer ({})", "Redo ({})", cmd_key("Y")))
                .clicked()
            {
                self.redo();
            }
            styles_changed = self.styles_menu(ui, styles);
            self.image_menu(ui);
            kit::divider_v(ui, 18.0);
            let pal = theme::current_palette(ui.ctx());
            if multi_count >= 2 {
                egui::Frame::NONE
                    .fill(pal.bg_elevated)
                    .stroke(Stroke::new(1.0, pal.border_subtle))
                    .corner_radius(egui::CornerRadius::same(6))
                    .inner_margin(egui::Margin::symmetric(8, 3))
                    .show(ui, |ui| {
                        ui.label(
                            kit::semibold(tf!("Selecionados: {multi_count}", "Selected: {multi_count}"))
                                .size(12.0)
                                .color(pal.text_primary),
                        );
                    });
            } else {
                let (badge_icon, badge_text): (Icon, String) = match &selected_op {
                    Some(Op::Sticker { .. }) => (Icon::ImageOps, t!("Selecionado: Camada", "Selected: Layer").to_owned()),
                    Some(op) => (
                        icons::for_tool(tool_for(op)),
                        tf!("Selecionado: {}", "Selected: {}", tool_label(tool_for(op))),
                    ),
                    None => (icons::for_tool(self.tool), tool_label(self.tool).to_owned()),
                };
                egui::Frame::NONE
                    .fill(pal.bg_elevated)
                    .stroke(Stroke::new(1.0, pal.border_subtle))
                    .corner_radius(egui::CornerRadius::same(6))
                    .inner_margin(egui::Margin::symmetric(7, 3))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 5.0;
                            let (icon_slot, _) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                            icons::paint(ui.painter(), ui.ctx(), badge_icon, icon_slot.center(), 14.0, pal.accent);
                            ui.label(kit::semibold(badge_text).size(12.0).color(pal.text_primary));
                        });
                    });
            }
            if show.color {
                kit::divider_v(ui, 18.0);
                self.color_ui(ui);
            }
            if let Some(label) = show.thickness {
                kit::divider_v(ui, 18.0);
                ui.label(egui::RichText::new(label).size(12.0).color(pal.text_secondary));
                ui.add(egui::Slider::new(&mut self.width, 1.0..=24.0).fixed_decimals(0));
            }
            if show.filled
                && kit::pill_toggle(ui, None, t!("Preencher", "Fill"), self.filled)
                    .on_hover_text(t!("Forma cheia em vez de só o contorno", "Solid shape instead of just the outline"))
                    .clicked()
            {
                self.filled = !self.filled;
            }
            if show.dashed
                && kit::pill_toggle(ui, None, t!("Tracejado", "Dashed"), self.dashed).clicked()
            {
                self.dashed = !self.dashed;
            }
            if show.corner_radius {
                ui.label(egui::RichText::new(t!("Cantos", "Corners")).size(12.0).color(pal.text_secondary));
                ui.add(egui::DragValue::new(&mut self.rect_radius).range(0.0..=64.0).speed(0.5).suffix(" px"));
            }
            if show.double
                && kit::pill_toggle(ui, None, t!("Duas pontas", "Two heads"), self.double).clicked()
            {
                self.double = !self.double;
            }
            if show.boxed
                && kit::pill_toggle(ui, None, t!("Fundo", "Background"), self.boxed)
                    .on_hover_text(t!("Caixa de fundo atrás do texto", "Box behind the text"))
                    .clicked()
            {
                self.boxed = !self.boxed;
            }
            if show.step {
                ui.label(egui::RichText::new(t!("Formato", "Shape")).size(12.0).color(pal.text_secondary));
                combo(ui, "step_shape", &mut self.step_shape, &StepShape::ALL);
                combo(ui, "step_label", &mut self.step_glyph, &StepGlyph::ALL);
            }
            if show.callout {
                ui.label(egui::RichText::new(t!("Estilo", "Style")).size(12.0).color(pal.text_secondary));
                combo(ui, "callout_style", &mut self.callout_style, &CalloutStyle::ALL);
            }
            if show.stamp {
                ui.label(egui::RichText::new(t!("Símbolo", "Symbol")).size(12.0).color(pal.text_secondary));
                combo(ui, "stamp", &mut self.stamp, &Stamp::ALL);
            }
            kit::divider_v(ui, 18.0);
            if multi_count >= 2 {
                for (mode, icon, pt_tip, en_tip) in [
                    (AlignMode::Left, Icon::AlignLeft, "Alinhar à esquerda", "Align left"),
                    (AlignMode::CenterH, Icon::AlignCenterH, "Centralizar na horizontal", "Align horizontal center"),
                    (AlignMode::Right, Icon::AlignRight, "Alinhar à direita", "Align right"),
                    (AlignMode::Top, Icon::AlignTop, "Alinhar ao topo", "Align top"),
                    (AlignMode::CenterV, Icon::AlignCenterV, "Centralizar na vertical", "Align vertical middle"),
                    (AlignMode::Bottom, Icon::AlignBottom, "Alinhar à base", "Align bottom"),
                ] {
                    if kit::icon_button(ui, icon, false, 25.0).on_hover_text(pick(pt_tip, en_tip)).clicked() {
                        align_req = Some(mode);
                    }
                }
                if multi_count >= 3 {
                    if kit::icon_button(ui, Icon::DistributeH, false, 25.0)
                        .on_hover_text(t!("Distribuir na horizontal", "Distribute horizontally"))
                        .clicked()
                    {
                        align_req = Some(AlignMode::DistributeH);
                    }
                    if kit::icon_button(ui, Icon::DistributeV, false, 25.0)
                        .on_hover_text(t!("Distribuir na vertical", "Distribute vertically"))
                        .clicked()
                    {
                        align_req = Some(AlignMode::DistributeV);
                    }
                }
                if kit::small_ghost_button(ui, Some(Icon::Duplicate), t!("Duplicar", "Duplicate"), false)
                    .on_hover_text(cmd_key("D"))
                    .clicked()
                {
                    multi_dup = true;
                }
                if kit::small_ghost_button(ui, Some(Icon::Trash), t!("Apagar", "Delete"), false)
                    .on_hover_text("Delete")
                    .clicked()
                {
                    multi_del = true;
                }
            } else {
                match selection {
                    Some(i) => {
                        if let Op::Step { number, .. } = self.history.ops()[i] {
                            let mut n = number;
                            ui.label(t!("Nº", "No."));
                            if ui.add(egui::DragValue::new(&mut n).range(1..=999)).changed() {
                                let mut op = self.history.ops()[i].clone();
                                if let Op::Step { number, .. } = &mut op {
                                    *number = n;
                                }
                                self.change(i, op);
                            }
                        }
                        let angle = self.history.ops()[i].angle();
                        if angle.abs() > 0.01 {
                            ui.label(format!("{:.0}°", angle.to_degrees()));
                            if kit::small_ghost_button(ui, None, "0°", false)
                                .on_hover_text(t!("Redefinir rotação", "Reset rotation"))
                                .clicked()
                            {
                                let mut op = self.history.ops()[i].clone();
                                op.set_angle(0.0);
                                self.gesture_open = false;
                                self.change(i, op);
                                self.gesture_open = false;
                            }
                        }
                        if kit::icon_button(ui, Icon::BringForward, false, 25.0)
                            .on_hover_text(t!("Trazer para a frente (])", "Bring forward (])"))
                            .clicked()
                        {
                            self.reorder(i, true, false);
                        }
                        if kit::icon_button(ui, Icon::SendBackward, false, 25.0)
                            .on_hover_text(t!("Enviar para trás ([)", "Send backward ([)"))
                            .clicked()
                        {
                            self.reorder(i, false, false);
                        }
                        if kit::icon_button(ui, Icon::BringToFront, false, 25.0)
                            .on_hover_text(t!("Trazer para o topo (Shift ])", "Bring to front (Shift ])"))
                            .clicked()
                        {
                            self.reorder(i, true, true);
                        }
                        if kit::icon_button(ui, Icon::SendToBack, false, 25.0)
                            .on_hover_text(t!("Enviar para o fundo (Shift [)", "Send to back (Shift [)"))
                            .clicked()
                        {
                            self.reorder(i, false, true);
                        }
                        if kit::small_ghost_button(ui, Some(Icon::Duplicate), t!("Duplicar", "Duplicate"), false)
                            .on_hover_text(cmd_key("D"))
                            .clicked()
                        {
                            let ctx = ui.ctx().clone();
                            self.duplicate_selected(&ctx);
                        }
                        if kit::small_ghost_button(ui, Some(Icon::Trash), t!("Apagar", "Delete"), false)
                            .on_hover_text("Delete")
                            .clicked()
                        {
                            self.delete(i);
                        }
                    }
                    None => {
                        ui.label(
                            egui::RichText::new(tool_hint(self.tool))
                                .size(11.5)
                                .color(pal.text_muted),
                        );
                    }
                }
            }
        });
        if let Some(mode) = align_req {
            let indices = self.multi_selected.clone();
            if self.history.align_objects(&indices, mode) {
                self.gesture_open = false;
                self.refresh_texture();
            }
        }
        if multi_dup {
            let ctx = ui.ctx().clone();
            self.duplicate_selected(&ctx);
        }
        if multi_del {
            self.delete_multi();
        }
        if self.multi_selected.len() >= 2 && self.color != before.0 {
            if !self.gesture_open {
                self.history.checkpoint();
                self.gesture_open = true;
            }
            let rgba = self.rgba();
            let indices = self.multi_selected.clone();
            for i in indices {
                if let Some(mut op) = self.history.ops().get(i).cloned() {
                    op.set_color(rgba);
                    self.history.set(i, op);
                }
            }
            self.refresh_texture();
        }
        // Color and width changed while an object is selected apply to it.
        if let Some(i) = self.selection() {
            let mut op = self.history.ops()[i].clone();
            if self.color != before.0 {
                op.set_color(self.rgba());
            }
            if self.width != before.1 {
                op.set_thickness(self.width);
            }
            if self.filled != before.2
                && let Op::Rect { filled, .. } | Op::Ellipse { filled, .. } = &mut op
            {
                *filled = self.filled;
            }
            if self.boxed != before.3
                && let Op::Text { boxed, .. } = &mut op
            {
                *boxed = self.boxed;
            }
            if self.dashed != before.4
                && let Op::Arrow { dashed, .. }
                | Op::Line { dashed, .. }
                | Op::Rect { dashed, .. }
                | Op::Ellipse { dashed, .. } = &mut op
            {
                *dashed = self.dashed;
            }
            if self.double != before.5
                && let Op::Arrow { double, .. } = &mut op
            {
                *double = self.double;
            }
            if self.stamp != before.6
                && let Op::Stamp { kind, .. } = &mut op
            {
                *kind = self.stamp;
            }
            if (self.rect_radius - before.7).abs() > 1e-4
                && let Op::Rect { radius, .. } = &mut op
            {
                *radius = self.rect_radius;
            }
            if (self.step_shape, self.step_glyph, self.callout_style) != before_style {
                match &mut op {
                    Op::Step { shape, glyph, .. } => (*shape, *glyph) = (self.step_shape, self.step_glyph),
                    Op::Callout { style, .. } => *style = self.callout_style,
                    _ => {}
                }
            }
            self.change(i, op);
        }
        styles_changed
    }

    /// Draws the image exactly in `rect`, without zoom or offset. Used in quick annotation, where
    /// the capture stays in the same place on the screen it came from.
    pub fn canvas_at(&mut self, ui: &mut egui::Ui, rect: Rect) {
        self.fixed_rect = Some(rect);
        self.canvas_ui(ui);
        self.fixed_rect = None;
    }

    /// A text is being typed over the image.
    pub fn is_typing(&self) -> bool {
        self.pending_text.is_some()
    }

    /// Alias for [`Self::is_typing`]: whether a text annotation is currently being edited.
    #[allow(dead_code)]
    pub fn is_editing_text(&self) -> bool {
        self.pending_text.is_some()
    }

    /// An annotation is selected with the Select tool.
    pub fn has_selection(&self) -> bool {
        self.selection().is_some() || self.multi_selected.len() >= 2
    }

    /// Compact quick annotation bar: the most used tools, colors and width.
    pub fn quick_toolbar_ui(&mut self, ui: &mut egui::Ui) {
        let before = (self.color, self.width);
        ui.spacing_mut().item_spacing.x = 3.0;
        for tool in QUICK_TOOLS {
            let label = tool_label(tool);
            let hint = tool_hint(tool);
            if kit::icon_button(ui, icons::for_tool(tool), self.tool == tool, 26.0)
                .on_hover_ui(|ui| {
                    ui.label(kit::semibold(label));
                    ui.weak(hint);
                })
                .clicked()
            {
                self.commit_pending_text();
                self.tool = tool;
                self.clear_selection();
            }
        }
        kit::divider_v(ui, 18.0);
        for c in PALETTE {
            if kit::color_dot(ui, c, self.color == c, 15.0).clicked() {
                self.color = c;
                self.eyedropper = false;
            }
        }
        if kit::icon_button(ui, Icon::Eyedropper, self.eyedropper, 25.0)
            .on_hover_text(t!(
                "Conta-gotas: clique em qualquer ponto da imagem para copiar a cor (I)",
                "Eyedropper: click anywhere on the image to pick its color (I)"
            ))
            .clicked()
        {
            self.eyedropper = !self.eyedropper;
        }
        ui.spacing_mut().slider_width = 68.0;
        ui.add(egui::Slider::new(&mut self.width, 1.0..=24.0).show_value(false))
            .on_hover_text(t!("Espessura ou tamanho", "Thickness or size"));
        if ui
            .add_enabled_ui(self.history.can_undo(), |ui| kit::icon_button(ui, Icon::Undo, false, 25.0))
            .inner
            .on_hover_text(tf!("Desfazer ({})", "Undo ({})", cmd_key("Z")))
            .clicked()
        {
            self.undo();
        }
        // Color and width changed while an object is selected apply to it.
        if let Some(i) = self.selection() {
            let mut op = self.history.ops()[i].clone();
            if self.color != before.0 {
                op.set_color(self.rgba());
            }
            if self.width != before.1 {
                op.set_thickness(self.width);
            }
            self.change(i, op);
        }
    }

    pub fn canvas_ui(&mut self, ui: &mut egui::Ui) {
        self.canvas_inner(ui);
        // With the mouse released the gesture is over: the next change creates another Undo step.
        if !ui.ctx().input(|i| i.pointer.any_down()) {
            self.gesture_open = false;
        }
    }

    fn canvas_inner(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        // Shortcuts only apply when no text field is being edited.
        if self.pending_text.is_none() && !ctx.egui_wants_keyboard_input() {
            let (undo, redo, toggle_eyedropper, cancel_eyedropper, paste_layer) = ctx.input_mut(|i| {
                let redo = i.consume_key(egui::Modifiers::COMMAND, egui::Key::Y)
                    || i.consume_key(egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, egui::Key::Z);
                let toggle_eyedropper = i.consume_key(egui::Modifiers::NONE, egui::Key::I);
                let cancel_eyedropper = self.eyedropper && i.consume_key(egui::Modifiers::NONE, egui::Key::Escape);
                let paste_ev = i.events.iter().any(|e| matches!(e, egui::Event::Paste(_)));
                let paste_key = i.consume_key(egui::Modifiers::COMMAND, egui::Key::V) || paste_ev;
                (
                    i.consume_key(egui::Modifiers::COMMAND, egui::Key::Z),
                    redo,
                    toggle_eyedropper,
                    cancel_eyedropper,
                    paste_key && self.fixed_rect.is_none(),
                )
            });
            if paste_layer
                && let Ok(mut cb) = arboard::Clipboard::new()
                && let Ok(img) = cb.get_image()
                && let Some(rgba) = RgbaImage::from_raw(img.width as u32, img.height as u32, img.bytes.into_owned())
            {
                self.paste_image(rgba);
            }
            if toggle_eyedropper {
                self.eyedropper = !self.eyedropper;
            } else if cancel_eyedropper {
                self.eyedropper = false;
            }
            let zoom_keys = self.fixed_rect.is_none();
            let (fit, actual, zoom_in, zoom_out) = ctx.input_mut(|i| {
                if !zoom_keys {
                    return (false, false, false, false);
                }
                let cmd = egui::Modifiers::COMMAND;
                (
                    i.consume_key(cmd, egui::Key::Num0),
                    i.consume_key(cmd, egui::Key::Num1),
                    i.consume_key(cmd, egui::Key::Plus) || i.consume_key(cmd, egui::Key::Equals),
                    i.consume_key(cmd, egui::Key::Minus),
                )
            });
            if fit {
                self.zoom_to_fit();
            } else if actual {
                self.set_zoom(1.0);
            } else if zoom_in {
                self.set_zoom(self.view_scale * ZOOM_STEP);
            } else if zoom_out {
                self.set_zoom(self.view_scale / ZOOM_STEP);
            }
            if undo {
                self.undo();
            }
            if redo {
                self.redo();
            }
        }

        let panel_rect = ui.available_rect_before_wrap();
        if self.fixed_rect.is_none() {
            let pal = theme::current_palette(&ctx);
            let dot_tex = canvas_dot_texture(&ctx);
            let bg_painter = ui.painter_at(panel_rect);
            let tile_uv = Rect::from_min_max(
                Pos2::ZERO,
                Pos2::new(panel_rect.width() / 20.0, panel_rect.height() / 20.0),
            );
            let dot_tint = if pal.dark {
                Color32::from_white_alpha(14)
            } else {
                Color32::from_black_alpha(18)
            };
            bg_painter.image(dot_tex.id(), panel_rect, tile_uv, dot_tint);
        }

        let img = self.history.image();
        let img_size = Vec2::new(img.width() as f32, img.height() as f32);
        let (avail, scale, img_rect) = match self.fixed_rect {
            // Quick annotation: the image fills exactly the given rectangle.
            Some(r) => (r, r.width() / img_size.x.max(1.0), r),
            None => self.layout_view(ui, &ctx, img_size),
        };
        self.view_scale = scale;
        let interact_rect = self.fixed_rect.map_or(avail, |r| r.intersect(avail));
        let response = ui.allocate_rect(interact_rect, Sense::click_and_drag());
        let painter = ui.painter_at(avail.expand(8.0));
        self.canvas_body(&ctx, response, painter, img_rect, img_size, scale);
    }

    /// Position and scale of the image in the regular editor, with zoom and offset.
    fn layout_view(&mut self, ui: &egui::Ui, ctx: &egui::Context, img_size: Vec2) -> (Rect, f32, Rect) {
        let avail = ui.available_rect_before_wrap().shrink(8.0);
        let fit = (avail.width() / img_size.x).min(avail.height() / img_size.y).clamp(0.01, 1.0);
        let mut scale = self.zoom.unwrap_or(fit);
        // Ctrl + wheel zooms at the point under the cursor; the wheel alone or the middle button
        // pans.
        if let Some(cursor) = ctx.input(|i| i.pointer.hover_pos()).filter(|p| avail.contains(*p)) {
            let (factor, scroll, middle) = ctx.input(|i| {
                let middle = if i.pointer.middle_down() { i.pointer.delta() } else { Vec2::ZERO };
                (i.zoom_delta(), i.smooth_scroll_delta, middle)
            });
            if factor != 1.0 {
                let new = (scale * factor).clamp(ZOOM_MIN, ZOOM_MAX);
                let center = avail.center() + self.pan;
                self.pan = cursor + (center - cursor) * (new / scale) - avail.center();
                scale = new;
                self.zoom = Some(new);
            }
            self.pan += scroll + middle;
        }
        // The image only pans where it doesn't fit the area; what fits stays centered.
        let slack = ((img_size * scale - avail.size()) / 2.0).max(Vec2::ZERO);
        self.pan = self.pan.clamp(-slack, slack);
        let img_rect = Rect::from_center_size(avail.center() + self.pan, img_size * scale);
        (avail, scale, img_rect)
    }

    /// Draws the image and handles the active tool.
    fn canvas_body(
        &mut self,
        ctx: &egui::Context,
        response: egui::Response,
        painter: egui::Painter,
        img_rect: Rect,
        img_size: Vec2,
        scale: f32,
    ) {
        let ctx = ctx.clone();

        if self.fixed_rect.is_none() {
            let pal = theme::current_palette(&ctx);
            painter.add(
                egui::Shadow {
                    offset: [0, 8],
                    blur: 26,
                    spread: 0,
                    color: pal.shadow_color,
                }
                .as_shape(img_rect, 2.0),
            );
        }

        let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
        painter.image(self.texture.id(), img_rect, uv, Color32::WHITE);

        if self.fixed_rect.is_none() {
            let pal = theme::current_palette(&ctx);
            painter.rect_stroke(img_rect, 0.0, Stroke::new(1.0, pal.border_subtle), StrokeKind::Outside);
        }

        let to_img = |p: Pos2| -> Point {
            let v = (p - img_rect.min) / scale;
            (v.x.clamp(0.0, img_size.x), v.y.clamp(0.0, img_size.y))
        };
        let to_screen = |p: Point| img_rect.min + Vec2::new(p.0, p.1) * scale;

        if self.eyedropper {
            if response.hovered() {
                ctx.set_cursor_icon(egui::CursorIcon::Crosshair);
            }
            let sample_pos = response.hover_pos().or_else(|| response.interact_pointer_pos());
            if let Some(p) = sample_pos
                && img_rect.contains(p)
            {
                let (w, h) = self.history.current.dimensions();
                if w > 0 && h > 0 {
                    let (ix, iy) = to_img(p);
                    let px = (ix.floor() as u32).min(w - 1);
                    let py = (iy.floor() as u32).min(h - 1);
                    let rgba = self.history.current.get_pixel(px, py).0;
                    let [r, g, b, a] = rgba;
                    let picked = Color32::from_rgba_unmultiplied(r, g, b, a);
                    let hex = format!("#{r:02X}{g:02X}{b:02X}");

                    let pill_pos = p + Vec2::new(16.0, -28.0);
                    let pill_rect = Rect::from_min_size(pill_pos, Vec2::new(92.0, 24.0));
                    painter.rect_filled(pill_rect, 6.0, Color32::from_black_alpha(210));
                    painter.rect_stroke(pill_rect, 6.0, Stroke::new(1.0, Color32::from_white_alpha(80)), StrokeKind::Middle);
                    let swatch = Rect::from_min_size(pill_rect.min + Vec2::new(6.0, 4.0), Vec2::splat(16.0));
                    painter.rect_filled(swatch, 3.0, picked);
                    painter.rect_stroke(swatch, 3.0, Stroke::new(1.0, Color32::WHITE), StrokeKind::Middle);
                    painter.text(
                        Pos2::new(swatch.max.x + 6.0, pill_rect.center().y),
                        egui::Align2::LEFT_CENTER,
                        hex,
                        egui::FontId::monospace(12.0),
                        Color32::WHITE,
                    );

                    if response.clicked() || response.drag_started() {
                        self.color = picked;
                        if let Some(idx) = self.selection() {
                            let mut op = self.history.ops()[idx].clone();
                            op.set_color(rgba);
                            self.gesture_open = false;
                            self.change(idx, op);
                            self.gesture_open = false;
                        }
                        self.eyedropper = false;
                    }
                }
            }
            return;
        }

        if self.tool == Tool::Select {
            // Not clamped to the image: an object can be dragged partly outside it.
            let free = |p: Pos2| -> Point {
                let v = (p - img_rect.min) / scale;
                (v.x, v.y)
            };
            self.pending_text_ui(&ctx, to_screen, scale);
            self.select_ui(&ctx, &response, &painter, free, to_screen, scale);
            for &(vertical, px) in &self.smart_guides {
                let guide_color = Color32::from_rgb(0, 210, 255);
                let stroke = Stroke::new(1.5, guide_color);
                let (start, end) = if vertical {
                    let x = to_screen((px, 0.0)).x;
                    (Pos2::new(x, img_rect.min.y), Pos2::new(x, img_rect.max.y))
                } else {
                    let y = to_screen((0.0, px)).y;
                    (Pos2::new(img_rect.min.x, y), Pos2::new(img_rect.max.x, y))
                };
                draw_dashed_line(&painter, start, end, stroke, 6.0, 4.0);
            }
            return;
        }

        if response.hovered() {
            ctx.set_cursor_icon(if self.tool == Tool::Text {
                egui::CursorIcon::Text
            } else {
                egui::CursorIcon::Crosshair
            });
        }

        if self.tool == Tool::Stamp {
            let radius = self.step_radius();
            if let Some(p) = response.hover_pos() {
                painter.circle_stroke(p, radius * scale, Stroke::new(2.0, self.color));
            }
            if response.clicked()
                && let Some(p) = response.interact_pointer_pos()
            {
                let color = self.rgba();
                self.commit(Op::Stamp { kind: self.stamp, center: to_img(p), radius, color, angle: 0.0 });
            }
            return;
        }

        if self.tool == Tool::Step {
            let (number, radius) = (self.history.next_step(), self.step_radius());
            // Preview under the cursor, already showing the number that will be used.
            if let Some(p) = response.hover_pos() {
                painter.circle_filled(p, radius * scale, self.color.gamma_multiply(0.55));
                let [r, g, b, _] = render::step_text_color(self.rgba());
                let label = render::step_label(number, self.step_glyph);
                let font_size = render::step_label_size(&label, radius) * scale;
                painter.text(
                    p,
                    egui::Align2::CENTER_CENTER,
                    label,
                    egui::FontId::proportional(font_size),
                    Color32::from_rgb(r, g, b),
                );
            }
            if response.clicked()
                && let Some(p) = response.interact_pointer_pos()
            {
                let color = self.rgba();
                let (shape, glyph) = (self.step_shape, self.step_glyph);
                self.commit(Op::Step { center: to_img(p), number, color, radius, shape, glyph, angle: 0.0 });
            }
            return;
        }

        if self.tool == Tool::Text {
            if response.clicked() {
                self.commit_pending_text();
                if let Some(p) = response.interact_pointer_pos() {
                    self.pending_text = Some(PendingText { pos: to_img(p), text: String::new(), focused: false, edit: None, callout_tip: None });
                }
            }
            self.pending_text_ui(&ctx, to_screen, scale);
            return;
        }

        let pointer = response.interact_pointer_pos().map(to_img);
        if response.drag_started() {
            // From where the button went down: a drag is only recognized after a few pixels, and a
            // cover that starts late leaves the first letter showing.
            self.drag_start = ctx.input(|i| i.pointer.press_origin()).map(to_img).or(pointer);
            self.pen_points.clear();
            self.pen_points.extend(self.drag_start.filter(|_| matches!(self.tool, Tool::Pen | Tool::Erase)));
        }
        if let (Some(start), Some(cur)) = (self.drag_start, pointer) {
            if matches!(self.tool, Tool::Pen | Tool::Erase) && self.pen_points.last() != Some(&cur) {
                self.pen_points.push(cur);
            }
            self.preview(&painter, start, cur, to_screen, scale, img_rect);
            if response.drag_stopped() {
                if self.tool == Tool::GrabText {
                    self.text_request = Some((start, cur));
                } else if self.tool == Tool::Callout {
                    if render::distance(start, cur) >= 3.0 {
                        self.pending_text =
                            Some(PendingText { pos: cur, text: String::new(), focused: false, edit: None, callout_tip: Some(start) });
                    }
                } else if let Some(op) = self.build_op(start, cur) {
                    self.commit(op);
                    // The magnifier comes out already selected, so the copy can be taken to the
                    // place and size you want.
                    if self.tool == Tool::Magnify {
                        self.tool = Tool::Select;
                        self.select(self.history.ops().len() - 1);
                    }
                }
            }
        }
        if !response.dragged() {
            self.drag_start = None;
        }
        if self.tool == Tool::Callout {
            self.pending_text_ui(&ctx, to_screen, scale);
        }
    }

    /// Selected object, if the index is still valid.
    fn selection(&self) -> Option<usize> {
        self.selected.filter(|&i| i >= self.history.first_object() && i < self.history.ops().len())
    }

    /// Selects the object and shows its color and width in the bar.
    fn select(&mut self, index: usize) {
        self.multi_selected.clear();
        self.selected = Some(index);
        let Some(op) = self.history.ops().get(index) else { return };
        if let Some([r, g, b, a]) = op.color() {
            self.color = Color32::from_rgba_unmultiplied(r, g, b, a);
        }
        if let Some(t) = op.thickness() {
            self.width = t.clamp(1.0, 24.0);
        }
        match op {
            Op::Rect { filled, dashed, radius, .. } => {
                self.filled = *filled;
                self.dashed = *dashed;
                self.rect_radius = *radius;
            }
            Op::Ellipse { filled, dashed, .. } => {
                self.filled = *filled;
                self.dashed = *dashed;
            }
            Op::Arrow { dashed, double, .. } => {
                self.dashed = *dashed;
                self.double = *double;
            }
            Op::Line { dashed, .. } => self.dashed = *dashed,
            Op::Stamp { kind, .. } => self.stamp = *kind,
            Op::Step { shape, glyph, .. } => (self.step_shape, self.step_glyph) = (*shape, *glyph),
            Op::Callout { style, .. } => self.callout_style = *style,
            Op::Text { boxed, .. } => self.boxed = *boxed,
            _ => {}
        }
    }

    /// Toggles `index` inside the active selection (`Ctrl+Click` or `Shift+Click`).
    fn toggle_in_selection(&mut self, index: usize) {
        let mut set = if !self.multi_selected.is_empty() {
            self.multi_selected.clone()
        } else if let Some(cur) = self.selection() {
            vec![cur]
        } else {
            Vec::new()
        };
        if let Some(pos) = set.iter().position(|&i| i == index) {
            set.remove(pos);
        } else {
            set.push(index);
        }
        set.sort_unstable();
        set.dedup();
        match set.as_slice() {
            [] => self.clear_selection(),
            [only] => self.select(*only),
            _ => {
                self.selected = None;
                self.multi_selected = set;
            }
        }
    }

    /// Topmost object under the point `p`. If nothing was hit, the surrounding rectangle or ellipse
    /// counts.
    fn pick(&self, p: Point, tol: f32) -> Option<usize> {
        let (ops, font) = (self.history.ops(), self.history.font());
        let candidates = || (self.history.first_object()..ops.len()).rev();
        candidates().find(|&i| ops[i].hit(p, tol, font)).or_else(|| candidates().find(|&i| ops[i].encloses(p)))
    }

    /// Changes an object. The changes from one gesture (a drag, a slide of the control) become a
    /// single Undo step.
    fn change(&mut self, index: usize, op: Op) {
        if self.history.ops().get(index) == Some(&op) {
            return;
        }
        if !self.gesture_open {
            self.history.checkpoint();
            self.gesture_open = true;
        }
        self.history.set(index, op);
        self.refresh_texture();
    }

    fn delete(&mut self, index: usize) {
        self.pending_text = None;
        self.gesture_open = false;
        self.history.remove(index);
        self.clear_selection();
        self.smart_guides.clear();
        self.refresh_texture();
    }

    fn delete_multi(&mut self) {
        let indices = self.multi_selected.clone();
        self.pending_text = None;
        self.gesture_open = false;
        if self.history.remove_many(&indices) {
            self.clear_selection();
            self.smart_guides.clear();
            self.refresh_texture();
        }
    }

    fn reorder(&mut self, idx: usize, to_front: bool, all_the_way: bool) {
        let font = self.history.font().clone();
        if let Some(new_idx) = self.history.reorder_object(idx, to_front, all_the_way, &font)
            && new_idx != idx
        {
            self.selected = Some(new_idx);
            self.drag = None;
            self.gesture_open = false;
            self.refresh_texture();
        }
    }

    /// Duplicates the currently selected annotation(s), offsetting by `(16, 16)` (clamped to the
    /// image bounds) and selecting the new copy/copies.
    pub fn duplicate_selected(&mut self, _ctx: &egui::Context) -> bool {
        if self.multi_selected.len() >= 2 {
            let indices = self.multi_selected.clone();
            let (iw, ih) = (self.history.image().width() as f32, self.history.image().height() as f32);
            let mut next_step_num = self.history.next_step();
            let mut copies = Vec::with_capacity(indices.len());
            for i in indices {
                let Some(mut op) = self.history.ops().get(i).cloned() else { continue };
                let (mut dx, mut dy) = (16.0, 16.0);
                if let Some((_min, max)) = op.bounds(self.history.font()) {
                    if max.0 + dx > iw {
                        dx = (iw - max.0).max(0.0);
                    }
                    if max.1 + dy > ih {
                        dy = (ih - max.1).max(0.0);
                    }
                }
                op.translate(dx, dy);
                if let Op::Step { number, .. } = &mut op {
                    *number = next_step_num;
                    next_step_num += 1;
                }
                copies.push(op);
            }
            if copies.is_empty() {
                return false;
            }
            let start = self.history.ops().len();
            let count = copies.len();
            self.gesture_open = false;
            self.history.push_batch(copies);
            self.refresh_texture();
            self.selected = None;
            self.multi_selected = (start..start + count).collect();
            return true;
        }
        let Some(index) = self.selection() else { return false };
        self.duplicate(index);
        true
    }

    fn duplicate(&mut self, index: usize) {
        let Some(mut op) = self.history.ops().get(index).cloned() else { return };
        let (mut dx, mut dy) = (16.0, 16.0);
        let (iw, ih) = (self.history.image().width() as f32, self.history.image().height() as f32);
        if let Some((_min, max)) = op.bounds(self.history.font()) {
            if max.0 + dx > iw {
                dx = (iw - max.0).max(0.0);
            }
            if max.1 + dy > ih {
                dy = (ih - max.1).max(0.0);
            }
        }
        op.translate(dx, dy);
        if let Op::Step { number, .. } = &mut op {
            *number = self.history.next_step();
        }
        self.commit(op);
        self.select(self.history.ops().len() - 1);
    }

    /// Select tool: clicking picks an object (`Ctrl+Click` toggles multi-select), dragging empty
    /// space draws a marquee box, dragging a selected object moves it (or the whole group), and
    /// double-clicking a text rewrites it.
    fn select_ui(
        &mut self,
        ctx: &egui::Context,
        response: &egui::Response,
        painter: &egui::Painter,
        to_img: impl Fn(Pos2) -> Point,
        to_screen: impl Fn(Point) -> Pos2,
        scale: f32,
    ) {
        let font = self.history.font().clone();
        let tol = 6.0 / scale;
        let grip = 9.0 / scale;
        self.prune_multi_selection();
        if self.selection().is_none() {
            self.selected = None;
        }
        let handle_at = |ed: &Self, p: Point| {
            let i = ed.selection()?;
            let (h, _) = ed.history.ops()[i].handles(&font).into_iter().find(|(_, hp)| render::distance(*hp, p) <= grip)?;
            Some((i, h))
        };

        // Ctrl+A selects every editable annotation after the last whole-image transform.
        if self.pending_text.is_none()
            && !ctx.egui_wants_keyboard_input()
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::A))
        {
            let first = self.history.first_object();
            let len = self.history.ops().len();
            if len > first + 1 {
                self.selected = None;
                self.multi_selected = (first..len).collect();
            } else if len == first + 1 {
                self.select(first);
            }
        }

        if response.drag_started() {
            self.commit_pending_text();
            let origin = ctx.input(|i| i.pointer.press_origin()).or(response.interact_pointer_pos()).map(&to_img);
            let add_mod = ctx.input(|i| i.modifiers.command || i.modifiers.ctrl || i.modifiers.shift);
            if let Some(o) = origin {
                if let Some((i, h)) = handle_at(self, o) {
                    let orig = self.history.ops()[i].clone();
                    self.select(i);
                    self.drag = Some(ObjDrag { index: i, handle: Some(h), start: o, current: orig.clone(), orig });
                } else if let Some(hit_idx) = self.pick(o, tol) {
                    if self.multi_selected.len() >= 2 && self.multi_selected.contains(&hit_idx) {
                        let originals = self
                            .multi_selected
                            .iter()
                            .filter_map(|&idx| Some((idx, self.history.ops().get(idx)?.clone())))
                            .collect();
                        self.group_drag = Some(GroupDrag { start: o, originals });
                    } else if add_mod {
                        self.toggle_in_selection(hit_idx);
                        if self.multi_selected.len() >= 2 {
                            let originals = self
                                .multi_selected
                                .iter()
                                .filter_map(|&idx| Some((idx, self.history.ops().get(idx)?.clone())))
                                .collect();
                            self.group_drag = Some(GroupDrag { start: o, originals });
                        }
                    } else {
                        let orig = self.history.ops()[hit_idx].clone();
                        self.select(hit_idx);
                        self.drag = Some(ObjDrag { index: hit_idx, handle: None, start: o, current: orig.clone(), orig });
                    }
                } else {
                    if !add_mod {
                        self.clear_selection();
                    }
                    self.marquee = Some((o, o));
                }
            }
        }

        if let Some(gd) = self.group_drag.take() {
            self.smart_guides.clear();
            let stop = response.drag_stopped();
            if let Some(cur) = response.interact_pointer_pos().map(&to_img) {
                let (dx, dy) = (cur.0 - gd.start.0, cur.1 - gd.start.1);
                let img = self.history.image();
                let live = img.width() as u64 * img.height() as u64 <= LIVE_PIXELS;
                if (live || stop) && (dx.abs() > 0.1 || dy.abs() > 0.1) {
                    if !self.gesture_open {
                        self.history.checkpoint();
                        self.gesture_open = true;
                    }
                    for &(idx, ref orig) in &gd.originals {
                        let mut moved = orig.clone();
                        moved.translate(dx, dy);
                        self.history.set(idx, moved);
                    }
                    self.refresh_texture();
                }
            }
            if response.dragged() && !stop {
                self.group_drag = Some(gd);
            }
        } else if let Some((origin, _)) = self.marquee.take() {
            let cur = response.interact_pointer_pos().map(&to_img).unwrap_or(origin);
            let stop = response.drag_stopped();
            if stop {
                let min_x = origin.0.min(cur.0);
                let min_y = origin.1.min(cur.1);
                let max_x = origin.0.max(cur.0);
                let max_y = origin.1.max(cur.1);
                if (max_x - min_x) >= 3.0 || (max_y - min_y) >= 3.0 {
                    let first = self.history.first_object();
                    let mut hits: Vec<usize> = self.multi_selected.clone();
                    if let Some(cur_sel) = self.selection() {
                        hits.push(cur_sel);
                    }
                    for (idx, op) in self.history.ops().iter().enumerate().skip(first) {
                        if let Some((bmin, bmax)) = op.bounds(&font)
                            && bmin.0 <= max_x
                            && bmax.0 >= min_x
                            && bmin.1 <= max_y
                            && bmax.1 >= min_y
                        {
                            hits.push(idx);
                        }
                    }
                    hits.sort_unstable();
                    hits.dedup();
                    match hits.as_slice() {
                        [] => self.clear_selection(),
                        [only] => self.select(*only),
                        _ => {
                            self.selected = None;
                            self.multi_selected = hits;
                        }
                    }
                }
            } else if response.dragged() {
                self.marquee = Some((origin, cur));
            }
        } else if let Some(mut d) = self.drag.take() {
            self.smart_guides.clear();
            if let Some(cur) = response.interact_pointer_pos().map(&to_img) {
                d.current = match d.handle {
                    Some(h) => d.orig.with_handle(h, cur, &font),
                    None => {
                        let mut op = d.orig.clone();
                        op.translate(cur.0 - d.start.0, cur.1 - d.start.1);
                        if !ctx.input(|i| i.modifiers.alt)
                            && let Some((min, max)) = op.bounds(&font)
                        {
                            let cand_x = [min.0, (min.0 + max.0) * 0.5, max.0];
                            let cand_y = [min.1, (min.1 + max.1) * 0.5, max.1];
                            let (iw, ih) = (
                                self.history.image().width() as f32,
                                self.history.image().height() as f32,
                            );
                            let mut targets_x = vec![iw * 0.5];
                            let mut targets_y = vec![ih * 0.5];
                            let first = self.history.first_object();
                            for (idx, other) in self.history.ops().iter().enumerate().skip(first) {
                                if idx == d.index {
                                    continue;
                                }
                                if let Some((omin, omax)) = other.bounds(&font) {
                                    targets_x.extend([omin.0, (omin.0 + omax.0) * 0.5, omax.0]);
                                    targets_y.extend([omin.1, (omin.1 + omax.1) * 0.5, omax.1]);
                                }
                            }
                            let snap_tol = 5.0_f32;
                            let mut best_x: Option<(f32, f32)> = None;
                            for cx in cand_x {
                                for &tx in &targets_x {
                                    let diff = tx - cx;
                                    if diff.abs() <= snap_tol
                                        && best_x.is_none_or(|(bd, _)| diff.abs() < bd.abs())
                                    {
                                        best_x = Some((diff, tx));
                                    }
                                }
                            }
                            let mut best_y: Option<(f32, f32)> = None;
                            for cy in cand_y {
                                for &ty in &targets_y {
                                    let diff = ty - cy;
                                    if diff.abs() <= snap_tol
                                        && best_y.is_none_or(|(bd, _)| diff.abs() < bd.abs())
                                    {
                                        best_y = Some((diff, ty));
                                    }
                                }
                            }
                            let snap_dx = best_x.map_or(0.0, |(dx, _)| dx);
                            let snap_dy = best_y.map_or(0.0, |(dy, _)| dy);
                            if snap_dx != 0.0 || snap_dy != 0.0 {
                                op.translate(snap_dx, snap_dy);
                            }
                            if let Some((_, tx)) = best_x {
                                self.smart_guides.push((true, tx));
                            }
                            if let Some((_, ty)) = best_y {
                                self.smart_guides.push((false, ty));
                            }
                        }
                        op
                    }
                };
            }
            let stop = response.drag_stopped();
            let img = self.history.image();
            let live = img.width() as u64 * img.height() as u64 <= LIVE_PIXELS;
            if live || stop {
                self.change(d.index, d.current.clone());
                if d.handle.is_some()
                    && let Some(t) = d.current.thickness()
                {
                    self.width = t.clamp(1.0, 24.0);
                }
            }
            if response.dragged() && !stop {
                self.drag = Some(d);
            } else {
                self.smart_guides.clear();
            }
        } else {
            self.smart_guides.clear();
        }

        let click_pos = response.interact_pointer_pos().map(&to_img);
        if response.double_clicked() {
            self.commit_pending_text();
            if let Some(i) = click_pos.and_then(|p| self.pick(p, tol)) {
                let editable = match &self.history.ops()[i] {
                    Op::Text { pos, text, .. } => Some((*pos, text.clone(), None)),
                    Op::Callout { tip, pos, text, size, .. } => {
                        let pad = render::callout_pad(*size);
                        Some(((pos.0 + pad, pos.1 + pad), text.clone(), Some(*tip)))
                    }
                    _ => None,
                };
                if let Some((pos, text, callout_tip)) = editable {
                    self.pending_text = Some(PendingText { pos, text, focused: false, edit: Some(i), callout_tip });
                }
            }
        } else if response.clicked() {
            self.commit_pending_text();
            let add_mod = ctx.input(|i| i.modifiers.command || i.modifiers.ctrl || i.modifiers.shift);
            match click_pos.and_then(|p| self.pick(p, tol)) {
                Some(i) if add_mod => self.toggle_in_selection(i),
                Some(i) => self.select(i),
                None if !add_mod => self.clear_selection(),
                None => {}
            }
        }

        if self.pending_text.is_none() && !ctx.egui_wants_keyboard_input() {
            if self.multi_selected.len() >= 2 {
                let (delete, escape, duplicate, dx, dy) = ctx.input_mut(|inp| {
                    let step = if inp.modifiers.shift { 10.0 } else { 1.0 };
                    let axis = |neg: egui::Key, pos: egui::Key| {
                        step * (inp.key_pressed(pos) as i32 - inp.key_pressed(neg) as i32) as f32
                    };
                    let (dx, dy) = (
                        axis(egui::Key::ArrowLeft, egui::Key::ArrowRight),
                        axis(egui::Key::ArrowUp, egui::Key::ArrowDown),
                    );
                    (
                        inp.key_pressed(egui::Key::Delete) || inp.key_pressed(egui::Key::Backspace),
                        inp.key_pressed(egui::Key::Escape),
                        inp.consume_key(egui::Modifiers::COMMAND, egui::Key::D),
                        dx,
                        dy,
                    )
                });
                if delete {
                    self.delete_multi();
                } else if escape {
                    self.clear_selection();
                } else if duplicate {
                    self.duplicate_selected(ctx);
                } else if dx != 0.0 || dy != 0.0 {
                    if !self.gesture_open {
                        self.history.checkpoint();
                        self.gesture_open = true;
                    }
                    let indices = self.multi_selected.clone();
                    for idx in indices {
                        if let Some(mut op) = self.history.ops().get(idx).cloned() {
                            op.translate(dx, dy);
                            self.history.set(idx, op);
                        }
                    }
                    self.refresh_texture();
                }
            } else if let Some(i) = self.selection() {
                let (delete, escape, duplicate, send_back, bring_front, shift, dx, dy) = ctx.input_mut(|inp| {
                    let shift = inp.modifiers.shift;
                    let step = if shift { 10.0 } else { 1.0 };
                    let axis = |neg: egui::Key, pos: egui::Key| {
                        step * (inp.key_pressed(pos) as i32 - inp.key_pressed(neg) as i32) as f32
                    };
                    let (dx, dy) = (
                        axis(egui::Key::ArrowLeft, egui::Key::ArrowRight),
                        axis(egui::Key::ArrowUp, egui::Key::ArrowDown),
                    );
                    (
                        inp.key_pressed(egui::Key::Delete) || inp.key_pressed(egui::Key::Backspace),
                        inp.key_pressed(egui::Key::Escape),
                        inp.consume_key(egui::Modifiers::COMMAND, egui::Key::D),
                        inp.key_pressed(egui::Key::OpenBracket),
                        inp.key_pressed(egui::Key::CloseBracket),
                        shift,
                        dx,
                        dy,
                    )
                });
                if delete {
                    self.delete(i);
                } else if escape {
                    self.clear_selection();
                } else if duplicate {
                    self.duplicate_selected(ctx);
                } else if bring_front {
                    self.reorder(i, true, shift);
                } else if send_back {
                    self.reorder(i, false, shift);
                } else if dx != 0.0 || dy != 0.0 {
                    let mut op = self.history.ops()[i].clone();
                    op.translate(dx, dy);
                    self.change(i, op);
                }
            }
        }

        if self.drag.as_ref().is_some_and(|d| d.handle == Some(Handle::Rotate)) {
            ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
        } else if let Some(p) = response.hover_pos().map(&to_img) {
            ctx.set_cursor_icon(match handle_at(self, p) {
                Some((_, Handle::Rotate)) => egui::CursorIcon::Grab,
                Some((_, _)) => egui::CursorIcon::Crosshair,
                None if self.drag.is_some() || self.group_drag.is_some() || self.pick(p, tol).is_some() => egui::CursorIcon::Move,
                None => egui::CursorIcon::Default,
            });
        }

        if let Some((ma, mb)) = self.marquee {
            let mrect = Rect::from_two_pos(to_screen(ma), to_screen(mb));
            painter.rect_filled(mrect, 2.0, self.accent.gamma_multiply(0.14));
            painter.rect_stroke(mrect, 2.0, Stroke::new(1.5, self.accent), StrokeKind::Middle);
        }

        if self.multi_selected.len() >= 2 {
            let mut umin = (f32::INFINITY, f32::INFINITY);
            let mut umax = (f32::NEG_INFINITY, f32::NEG_INFINITY);
            for &idx in &self.multi_selected {
                if let Some(op) = self.history.ops().get(idx)
                    && let Some((min, max)) = op.bounds(&font)
                {
                    let frame = Rect::from_min_max(to_screen(min), to_screen(max)).expand(2.5);
                    painter.rect_stroke(frame, 2.0, Stroke::new(1.5, self.accent), StrokeKind::Middle);
                    umin = (umin.0.min(min.0), umin.1.min(min.1));
                    umax = (umax.0.max(max.0), umax.1.max(max.1));
                }
            }
            if umin.0 <= umax.0 && umin.1 <= umax.1 {
                let group_frame = Rect::from_min_max(to_screen(umin), to_screen(umax)).expand(6.0);
                let dashed_stroke = Stroke::new(1.0, self.accent.gamma_multiply(0.75));
                draw_dashed_line(painter, group_frame.left_top(), group_frame.right_top(), dashed_stroke, 5.0, 4.0);
                draw_dashed_line(painter, group_frame.right_top(), group_frame.right_bottom(), dashed_stroke, 5.0, 4.0);
                draw_dashed_line(painter, group_frame.right_bottom(), group_frame.left_bottom(), dashed_stroke, 5.0, 4.0);
                draw_dashed_line(painter, group_frame.left_bottom(), group_frame.left_top(), dashed_stroke, 5.0, 4.0);
            }
            return;
        }

        // Outline and control points of the selected object.
        let shown = match &self.drag {
            Some(d) => Some(d.current.clone()),
            None => self.selection().map(|i| self.history.ops()[i].clone()),
        };
        if let Some(op) = shown {
            if !matches!(op, Op::Arrow { .. } | Op::Line { .. })
                && let Some((min, max)) = op.bounds(&font)
            {
                let frame = Rect::from_min_max(to_screen(min), to_screen(max)).expand(3.0);
                painter.rect_stroke(frame, 2.0, Stroke::new(1.5, self.accent), StrokeKind::Middle);
            }
            if let Some((stem_start, knob_pos)) = op.rotation_handle(&font) {
                let stem_screen = to_screen(stem_start);
                let knob_screen = to_screen(knob_pos);
                painter.line_segment([stem_screen, knob_screen], Stroke::new(1.5, self.accent));
                painter.circle_filled(knob_screen, 6.5, Color32::WHITE);
                painter.circle_stroke(knob_screen, 6.5, Stroke::new(1.5, self.accent));
            }
            for (h, hp) in op.handles(&font) {
                if h == Handle::Rotate {
                    continue;
                }
                let knob = Rect::from_center_size(to_screen(hp), Vec2::splat(9.0));
                painter.rect_filled(knob, 2.0, Color32::WHITE);
                painter.rect_stroke(knob, 2.0, Stroke::new(1.5, self.accent), StrokeKind::Middle);
            }
        }
    }

    /// Builds the final operation of the drag; ignores gestures that are too small.
    fn build_op(&mut self, a: Point, b: Point) -> Option<Op> {
        let (color, width) = (self.rgba(), self.width);
        let dist = ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt();
        let area_ok = (b.0 - a.0).abs() >= 3.0 && (b.1 - a.1).abs() >= 3.0;
        match self.tool {
            Tool::Arrow => {
                (dist >= 3.0).then_some(Op::Arrow { from: a, to: b, color, width, dashed: self.dashed, double: self.double })
            }
            Tool::Line => (dist >= 3.0).then_some(Op::Line { from: a, to: b, color, width, dashed: self.dashed }),
            Tool::Rect => area_ok.then_some(Op::Rect {
                a,
                b,
                color,
                width,
                filled: self.filled,
                dashed: self.dashed,
                angle: 0.0,
                radius: self.rect_radius,
            }),
            Tool::Ellipse => area_ok.then_some(Op::Ellipse { a, b, color, width, filled: self.filled, dashed: self.dashed, angle: 0.0 }),
            Tool::Pen => {
                let points = std::mem::take(&mut self.pen_points);
                (points.len() >= 2).then_some(Op::Pen { points, color, width })
            }
            Tool::Erase => {
                let points = std::mem::take(&mut self.pen_points);
                (points.len() >= 2).then_some(Op::Erase { points, width })
            }
            Tool::Highlight => area_ok.then_some(Op::Highlight { a, b, color: HIGHLIGHT_COLOR, angle: 0.0 }),
            Tool::Pixelate => area_ok.then_some(Op::Pixelate { a, b }),
            Tool::Blur => area_ok.then_some(Op::Blur { a, b }),
            Tool::Patch => area_ok.then_some(Op::Patch { a, b }),
            Tool::Spotlight => area_ok.then_some(Op::Spotlight { a, b }),
            Tool::Magnify => area_ok.then(|| {
                let img = self.history.image();
                let size = (img.width() as f32, img.height() as f32);
                let (da, db) = render::magnify_dest(a, b, render::magnify_zoom_for(width), size);
                Op::Magnify { src: (a, b), a: da, b: db }
            }),
            Tool::Crop => {
                let img = self.history.image();
                (area_ok && render::has_crop(img, a, b)).then_some(Op::Crop { a, b })
            }
            Tool::CutOut => {
                // The direction of the drag says which strip goes: downward, rows; sideways,
                // columns.
                let (dx, dy) = ((b.0 - a.0).abs(), (b.1 - a.1).abs());
                let rows = dy >= dx;
                let img = self.history.image();
                (dx.max(dy) >= 3.0 && render::cut_out_range(img, a, b, rows).is_some())
                    .then_some(Op::CutOut { from: a, to: b, rows })
            }
            Tool::Text | Tool::GrabText | Tool::Step | Tool::Select | Tool::Callout | Tool::Stamp => None,
        }
    }

    /// Draws the shape in progress over the image, at screen scale.
    fn preview(
        &self,
        painter: &egui::Painter,
        a: Point,
        b: Point,
        to_screen: impl Fn(Point) -> Pos2,
        scale: f32,
        img_rect: Rect,
    ) {
        let (sa, sb) = (to_screen(a), to_screen(b));
        let stroke = Stroke::new((self.width * scale).max(1.0), self.color);
        let rect = Rect::from_two_pos(sa, sb);
        match self.tool {
            Tool::Arrow => {
                let dir = sb - sa;
                let len = dir.length();
                if len > 1.0 {
                    let u = dir / len;
                    let head = (render::arrow_head_len(self.width) * scale).min(if self.double { len / 2.0 } else { len });
                    let end = sb - u * head;
                    let start = if self.double { sa + u * head } else { sa };
                    let n = Vec2::new(-u.y, u.x) * head * 0.45;
                    painter.line_segment([start, end], stroke);
                    painter.add(egui::Shape::convex_polygon(
                        vec![sb, end + n, end - n],
                        self.color,
                        Stroke::NONE,
                    ));
                    if self.double {
                        painter.add(egui::Shape::convex_polygon(
                            vec![sa, start - n, start + n],
                            self.color,
                            Stroke::NONE,
                        ));
                    }
                }
            }
            Tool::Line => {
                painter.line_segment([sa, sb], stroke);
            }
            Tool::Rect if self.filled => {
                painter.rect_filled(rect, self.rect_radius * scale, self.color);
            }
            Tool::Rect => {
                painter.rect_stroke(rect, self.rect_radius * scale, stroke, StrokeKind::Middle);
            }
            Tool::Ellipse if self.filled => {
                painter.add(egui::Shape::ellipse_filled(rect.center(), rect.size() / 2.0, self.color));
            }
            Tool::Ellipse => {
                painter.add(egui::Shape::ellipse_stroke(rect.center(), rect.size() / 2.0, stroke));
            }
            Tool::Magnify => {
                // The marked region and, next to it, where the enlarged copy will appear.
                let size = img_rect.size() / scale;
                let (min, max) = render::magnify_dest(a, b, render::magnify_zoom_for(self.width), (size.x, size.y));
                painter.rect_stroke(rect, 0.0, Stroke::new(1.5, Color32::WHITE), StrokeKind::Middle);
                let dest = Rect::from_min_max(to_screen(min), to_screen(max));
                painter.rect_filled(dest, 0.0, Color32::from_rgba_unmultiplied(self.accent.r(), self.accent.g(), self.accent.b(), 40));
                painter.rect_stroke(dest, 0.0, Stroke::new(2.0, self.accent), StrokeKind::Middle);
            }
            Tool::Callout => {
                // Line from the target to the point where the callout box will go.
                painter.line_segment([sa, sb], Stroke::new(2.0, self.color));
                painter.rect_filled(Rect::from_center_size(sb, Vec2::new(96.0, 36.0)), 8.0, self.color);
            }
            Tool::Pen => {
                let pts: Vec<Pos2> = self.pen_points.iter().map(|p| to_screen(*p)).collect();
                painter.add(egui::Shape::line(pts, stroke));
            }
            Tool::Erase => {
                let pts: Vec<Pos2> = self.pen_points.iter().map(|p| to_screen(*p)).collect();
                let trail = Stroke::new((self.width * scale).max(1.0), Color32::from_white_alpha(150));
                painter.add(egui::Shape::line(pts, trail));
            }
            Tool::Highlight => {
                painter.rect_filled(rect, 0.0, Color32::from_rgba_unmultiplied(255, 235, 60, 110));
            }
            Tool::Pixelate | Tool::Blur | Tool::Patch => {
                painter.rect_filled(rect, 0.0, Color32::from_rgba_unmultiplied(128, 128, 128, 140));
                painter.rect_stroke(rect, 0.0, Stroke::new(1.0, Color32::WHITE), StrokeKind::Middle);
            }
            Tool::CutOut => {
                // The strip that will be removed, from one edge of the image to the other.
                let band = if rect.height() >= rect.width() {
                    Rect::from_min_max(Pos2::new(img_rect.min.x, rect.min.y), Pos2::new(img_rect.max.x, rect.max.y))
                } else {
                    Rect::from_min_max(Pos2::new(rect.min.x, img_rect.min.y), Pos2::new(rect.max.x, img_rect.max.y))
                };
                painter.rect_filled(band, 0.0, Color32::from_rgba_unmultiplied(235, 64, 52, 90));
                painter.rect_stroke(band, 0.0, Stroke::new(1.5, Color32::WHITE), StrokeKind::Middle);
            }
            Tool::Crop | Tool::Spotlight => {
                let dim = Color32::from_black_alpha(140);
                for r in [
                    Rect::from_min_max(img_rect.min, Pos2::new(img_rect.max.x, rect.min.y)),
                    Rect::from_min_max(Pos2::new(img_rect.min.x, rect.max.y), img_rect.max),
                    Rect::from_min_max(Pos2::new(img_rect.min.x, rect.min.y), Pos2::new(rect.min.x, rect.max.y)),
                    Rect::from_min_max(Pos2::new(rect.max.x, rect.min.y), Pos2::new(img_rect.max.x, rect.max.y)),
                ] {
                    painter.rect_filled(r, 0.0, dim);
                }
                painter.rect_stroke(rect, 0.0, Stroke::new(1.5, Color32::WHITE), StrokeKind::Middle);
            }
            Tool::GrabText => {
                painter.rect_filled(rect, 0.0, self.accent.gamma_multiply(0.16));
                painter.rect_stroke(rect, 0.0, Stroke::new(1.5, self.accent), StrokeKind::Middle);
            }
            Tool::Text | Tool::Step | Tool::Select | Tool::Stamp => {}
        }
    }

    pub fn commit_pending_text(&mut self) {
        let Some(p) = self.pending_text.take() else { return };
        match p.edit {
            Some(i) => {
                let Some(mut op) = self.history.ops().get(i).cloned() else { return };
                if p.text.trim().is_empty() {
                    self.delete(i);
                } else if let Op::Text { text, .. } | Op::Callout { text, .. } = &mut op {
                    *text = p.text;
                    self.change(i, op);
                }
            }
            None if p.text.trim().is_empty() => {}
            None => {
                let (color, size) = (self.rgba(), self.text_size());
                let op = match p.callout_tip {
                    Some(tip) => {
                        // The callout is centered where the drag ended.
                        let (_, (w, h)) = render::callout_box((0.0, 0.0), &p.text, size, self.history.font());
                        Op::Callout { tip, pos: (p.pos.0 - w / 2.0, p.pos.1 - h / 2.0), text: p.text, color, size, style: self.callout_style }
                    }
                    None => Op::Text { pos: p.pos, text: p.text, color, size, boxed: self.boxed, angle: 0.0 },
                };
                self.commit(op);
            }
        }
    }

    /// Floating text field over the image. Enter confirms, Shift+Enter starts a new line, Esc
    /// cancels.
    fn pending_text_ui(&mut self, ctx: &egui::Context, to_screen: impl Fn(Point) -> Pos2, scale: f32) {
        let Some(p) = &self.pending_text else { return };
        // A text being rewritten keeps the size and color it already had. In a callout the color is
        // the box's, so the field uses the interface's normal text color.
        let (size, color) = match p.edit.and_then(|i| self.history.ops().get(i)) {
            Some(Op::Text { size, color: [r, g, b, a], .. }) => {
                (*size, Some(Color32::from_rgba_unmultiplied(*r, *g, *b, *a)))
            }
            Some(Op::Callout { size, .. }) => (*size, None),
            _ if p.callout_tip.is_some() => (self.text_size(), None),
            _ => (self.text_size(), Some(self.color)),
        };
        let pivot = if p.callout_tip.is_some() && p.edit.is_none() {
            egui::Align2::CENTER_CENTER
        } else {
            egui::Align2::LEFT_TOP
        };
        let font_px = (size * scale).max(8.0);
        let enter = ctx.input_mut(|i| !i.modifiers.shift && i.consume_key(egui::Modifiers::NONE, egui::Key::Enter));
        let Some(pending) = &mut self.pending_text else { return };
        let mut done = false;
        let mut cancel = false;
        egui::Area::new(egui::Id::unique("pending_text"))
            .order(egui::Order::Foreground)
            .pivot(pivot)
            .fixed_pos(to_screen(pending.pos))
            .show(ctx, |ui| {
                let mut edit = egui::TextEdit::multiline(&mut pending.text)
                    .font(egui::FontId::proportional(font_px))
                    .desired_rows(1)
                    .desired_width(font_px * 10.0)
                    .hint_text(t!("Digite e Enter", "Type, then Enter"));
                if let Some(c) = color {
                    edit = edit.text_color(c);
                }
                let resp = ui.add(edit);
                if !pending.focused {
                    resp.request_focus();
                    pending.focused = true;
                }
                if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    cancel = true;
                } else if enter || resp.lost_focus() {
                    done = true;
                }
            });
        if cancel {
            self.pending_text = None;
        } else if done {
            self.commit_pending_text();
        }
    }
}

/// Draws a crisp dashed line segment on the screen painter.
fn draw_dashed_line(painter: &egui::Painter, start: Pos2, end: Pos2, stroke: Stroke, dash: f32, gap: f32) {
    let dir = end - start;
    let total = dir.length();
    if total <= 0.0 {
        return;
    }
    let u = dir / total;
    let step = (dash + gap).max(1.0);
    let mut t = 0.0;
    while t < total {
        let t_end = (t + dash).min(total);
        painter.line_segment([start + u * t, start + u * t_end], stroke);
        t += step;
    }
}

/// Side that keeps the aspect ratio: `side` is to `from` as the result is to `other`.
fn scaled_side(side: u32, from: u32, other: u32) -> u32 {
    ((side as f64 * other as f64 / from.max(1) as f64).round() as u32).max(1)
}

/// Drop-down list to pick one of the options in `all`. Each value in `all` comes with its name in
/// Portuguese and in English.
fn combo<T: Copy + PartialEq>(ui: &mut egui::Ui, id: &str, current: &mut T, all: &[(T, &'static str, &'static str)]) {
    let label = all.iter().find(|(value, _, _)| value == current).map_or("", |(_, pt, en)| pick(pt, en));
    egui::ComboBox::from_id_salt(id).selected_text(label).show_ui(ui, |ui| {
        for (value, pt, en) in all {
            ui.selectable_value(current, *value, pick(pt, en));
        }
    });
}

fn to_color_image(img: &RgbaImage) -> egui::ColorImage {
    egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw())
}

/// The image as a texture for the screen. Graphics cards accept textures only up to a size per
/// side (16 384 or 32 768 px, depending on the card), and a larger one stops the program, which
/// a long scrolling capture can reach. A larger image is shown reduced; the image itself, and
/// everything copied or saved from it, keeps its full size.
pub fn texture_image(img: &RgbaImage, max_side: usize) -> egui::ColorImage {
    let max = max_side.clamp(1, u32::MAX as usize) as u32;
    let (w, h) = img.dimensions();
    if w <= max && h <= max {
        return to_color_image(img);
    }
    let scale = max as f64 / w.max(h) as f64;
    let fit = |side: u32| ((side as f64 * scale).floor() as u32).clamp(1, max);
    to_color_image(&image::imageops::resize(img, fit(w), fit(h), image::imageops::FilterType::Triangle))
}

fn canvas_dot_texture(ctx: &egui::Context) -> TextureHandle {
    let id = egui::Id::unique("snapkit_canvas_dot_tex");
    if let Some(tex) = ctx.data(|d| d.get_temp::<TextureHandle>(id)) {
        return tex;
    }
    const TILE: usize = 20;
    let mut pixels = vec![Color32::TRANSPARENT; TILE * TILE];
    pixels[10 * TILE + 10] = Color32::WHITE;
    let img = egui::ColorImage {
        size: [TILE, TILE],
        source_size: Vec2::splat(TILE as f32),
        pixels,
    };
    let tex = ctx.load_texture("canvas_dot_grid", img, TextureOptions::NEAREST_REPEAT);
    ctx.data_mut(|d| d.insert_temp(id, tex.clone()));
    tex
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn textures_never_exceed_the_cards_limit() {
        let tall = RgbaImage::new(400, 33_000);
        let tex = texture_image(&tall, 16_384);
        assert!(tex.size[0] <= 16_384 && tex.size[1] <= 16_384, "{:?}", tex.size);
        assert_eq!(tex.size[1], 16_384, "the long side fills the limit");
        assert_eq!(tex.size[0], 198, "the proportions are kept");
        let small = RgbaImage::new(800, 600);
        assert_eq!(texture_image(&small, 16_384).size, [800, 600], "small images are untouched");
    }

    const RED: Rgba = [255, 0, 0, 255];
    const WHITE: [u8; 4] = [255, 255, 255, 255];

    fn history() -> History {
        let img = RgbaImage::from_pixel(100, 100, image::Rgba(WHITE));
        History::new(img, default_font())
    }

    fn line() -> Op {
        Op::Line { from: (10.0, 50.0), to: (90.0, 50.0), color: RED, width: 6.0, dashed: false }
    }

    #[test]
    fn undo_and_redo_restore_pixels() {
        let mut h = history();
        h.push(line());
        assert_eq!(h.image().get_pixel(50, 50).0, RED);
        assert!(h.undo());
        assert_eq!(h.image().get_pixel(50, 50).0, WHITE);
        assert!(h.redo());
        assert_eq!(h.image().get_pixel(50, 50).0, RED);
    }

    #[test]
    fn rebase_swaps_the_photo_and_shifts_every_object() {
        let mut h = history();
        h.push(line());
        h.push(Op::Pixelate { a: (0.0, 0.0), b: (20.0, 20.0) });
        let gray = [90, 90, 90, 255];
        h.rebase(RgbaImage::from_pixel(120, 120, image::Rgba(gray)), 0.0, 10.0);
        assert_eq!((h.image().width(), h.image().height()), (120, 120), "a foto nova vale");
        assert_eq!(h.image().get_pixel(50, 60).0, RED, "the line moved down 10 pixels");
        assert_eq!(h.image().get_pixel(50, 50).0, gray);
        assert!(h.undo(), "the undo is still there");
        assert!(h.undo());
        assert!(h.redo());
        assert_eq!(h.image().get_pixel(50, 60).0, RED, "what was stored also moved");
    }

    #[test]
    fn undo_restores_size_after_crop() {
        let mut h = history();
        h.push(Op::Crop { a: (0.0, 0.0), b: (40.0, 30.0) });
        assert_eq!((h.image().width(), h.image().height()), (40, 30));
        h.undo();
        assert_eq!((h.image().width(), h.image().height()), (100, 100));
    }

    #[test]
    fn new_edit_discards_redo() {
        let mut h = history();
        h.push(line());
        h.undo();
        h.push(Op::Pixelate { a: (0.0, 0.0), b: (20.0, 20.0) });
        assert!(!h.can_redo());
        assert!(!h.redo());
    }

    #[test]
    fn step_numbers_follow_the_markers_on_the_image() {
        let mut h = history();
        let step = |n| Op::Step { center: (20.0 * n as f32, 20.0), number: n, color: RED, radius: 8.0, shape: StepShape::Circle, glyph: StepGlyph::Number, angle: 0.0 };
        assert_eq!(h.next_step(), 1);
        h.push(step(1));
        h.push(line()); // other annotations don't count
        h.push(step(2));
        assert_eq!(h.next_step(), 3);
        h.undo();
        assert_eq!(h.next_step(), 2, "undo gives the number back");
        h.redo();
        assert_eq!(h.next_step(), 3);
    }

    #[test]
    fn moving_an_object_is_one_undo_step() {
        let mut h = history();
        h.push(line());
        // One drag: one undo point, several intermediate positions.
        h.checkpoint();
        for dy in [5.0, 12.0, 30.0] {
            let mut op = line();
            op.translate(0.0, dy);
            h.set(0, op);
        }
        assert_eq!(h.image().get_pixel(50, 80).0, RED);
        assert_eq!(h.image().get_pixel(50, 50).0, WHITE, "the old position is gone");
        assert!(h.undo());
        assert_eq!(h.image().get_pixel(50, 50).0, RED, "goes back to where it was before the drag");
        assert!(h.redo());
        assert_eq!(h.image().get_pixel(50, 80).0, RED);
    }

    #[test]
    fn removing_an_object_can_be_undone() {
        let mut h = history();
        h.push(line());
        h.push(Op::Pixelate { a: (0.0, 0.0), b: (20.0, 20.0) });
        h.remove(0);
        assert_eq!(h.ops().len(), 1);
        assert_eq!(h.image().get_pixel(50, 50).0, WHITE);
        h.undo();
        assert_eq!(h.ops().len(), 2);
        assert_eq!(h.image().get_pixel(50, 50).0, RED);
    }

    #[test]
    fn objects_before_a_crop_are_not_selectable() {
        let mut h = history();
        h.push(line());
        assert_eq!(h.first_object(), 0);
        h.push(Op::Crop { a: (0.0, 0.0), b: (60.0, 60.0) });
        assert_eq!(h.first_object(), 2);
        h.push(line());
        assert_eq!(h.first_object(), 2);
    }

    #[test]
    fn next_step_skips_past_the_highest_number() {
        let mut h = history();
        let step = |n| Op::Step { center: (20.0, 20.0), number: n, color: RED, radius: 8.0, shape: StepShape::Circle, glyph: StepGlyph::Number, angle: 0.0 };
        h.push(step(1));
        h.push(step(2));
        h.push(step(3));
        h.remove(1);
        assert_eq!(h.next_step(), 4, "deleting 2 doesn't make the next one repeat 3");
    }

    #[test]
    fn every_tool_is_in_exactly_one_group_and_has_a_name() {
        let grouped: Vec<Tool> = TOOL_GROUPS.iter().flat_map(|(_, _, tools)| tools.iter().copied()).collect();
        assert_eq!(grouped.len(), TOOLS.len());
        for (tool, label, en) in TOOLS {
            assert_eq!(grouped.iter().filter(|t| **t == tool).count(), 1, "{label}");
            assert!(!tool_label(tool).is_empty() && !tool_hint(tool).is_empty());
            assert!(!en.is_empty(), "{label} has no English name");
        }
        crate::i18n::set(crate::i18n::Lang::English);
        assert_eq!(tool_label(Tool::Highlight), "Highlighter");
        assert_eq!(tool_hint(Tool::Crop), "Drag over the part of the image to keep");
        crate::i18n::set(crate::i18n::Lang::Portuguese);
    }

    #[test]
    fn options_bar_only_offers_what_applies() {
        let arrow = Relevant::for_tool(Tool::Arrow);
        assert!(arrow.color && arrow.dashed && arrow.double && !arrow.filled && !arrow.boxed);
        assert_eq!(arrow.thickness, Some("Espessura"));
        assert_eq!(Relevant::for_tool(Tool::Pixelate), Relevant::default());
        assert_eq!(Relevant::for_tool(Tool::Magnify).thickness, Some("Ampliação"));
        assert!(Relevant::for_tool(Tool::Text).boxed && !Relevant::for_tool(Tool::Callout).boxed);
        // A selected object shows the options of the tool that created it.
        assert_eq!(Relevant::for_op(&line()), Relevant::for_tool(Tool::Line));
        let highlight = Op::Highlight { a: (0.0, 0.0), b: (9.0, 9.0), color: RED, angle: 0.0 };
        assert!(Relevant::for_op(&highlight).color && !Relevant::for_tool(Tool::Highlight).color);
    }

    #[test]
    fn eraser_stroke_can_be_undone() {
        let mut h = history();
        h.push(line());
        h.push(Op::Erase { points: vec![(50.0, 30.0), (50.0, 70.0)], width: 12.0 });
        assert_eq!(h.image().get_pixel(50, 50).0, WHITE, "the eraser shows the original capture");
        assert_eq!(h.image().get_pixel(20, 50).0, RED);
        h.undo();
        assert_eq!(h.image().get_pixel(50, 50).0, RED);
    }

    #[test]
    fn styles_survive_being_saved_and_loaded() {
        let style = Style {
            name: "Warning arrow".into(),
            tool: Tool::Arrow,
            color: RED,
            width: 6.0,
            filled: false,
            boxed: false,
            dashed: true,
            double: true,
            stamp: Stamp::Warning,
            step_shape: StepShape::Pin,
            step_glyph: StepGlyph::Upper,
            callout_style: CalloutStyle::Outline,
            rect_radius: 8.0,
        };
        let text = serde_json::to_string(&style).unwrap();
        assert_eq!(serde_json::from_str::<Style>(&text).unwrap(), style);
    }

    #[test]
    fn turning_the_image_can_be_undone_and_fixes_earlier_objects() {
        let mut h = history();
        h.push(line());
        h.push(Op::Resize { width: 50, height: 25 });
        assert_eq!((h.image().width(), h.image().height()), (50, 25));
        assert_eq!(h.first_object(), 2, "what came before stays fixed in the image");
        h.undo();
        assert_eq!((h.image().width(), h.image().height()), (100, 100));
        assert_eq!(h.first_object(), 0);
        assert_eq!(scaled_side(50, 100, 60), 30);
        assert_eq!(scaled_side(1, 1000, 3), 1, "nunca chega a zero");
    }

    #[test]
    fn undo_on_empty_history_is_noop() {
        let mut h = history();
        assert!(!h.can_undo());
        assert!(!h.undo());
    }

    #[test]
    fn rebase_shifts_magnify_source_and_preserves_post_crop_coords() {
        let mut h = history();
        h.push(Op::Magnify { src: ((10.0, 10.0), (30.0, 30.0)), a: (50.0, 50.0), b: (90.0, 90.0) });
        h.rebase(RgbaImage::from_pixel(120, 120, image::Rgba(WHITE)), 10.0, 20.0);
        assert_eq!(
            h.ops()[0],
            Op::Magnify { src: ((20.0, 30.0), (40.0, 50.0)), a: (60.0, 70.0), b: (100.0, 110.0) }
        );

        let mut h = history();
        h.push(Op::Crop { a: (10.0, 10.0), b: (50.0, 50.0) });
        h.push(Op::Line { from: (5.0, 20.0), to: (35.0, 20.0), color: RED, width: 6.0, dashed: false });
        h.rebase(RgbaImage::from_pixel(120, 120, image::Rgba(WHITE)), 10.0, 10.0);
        assert_eq!(h.ops()[0], Op::Crop { a: (20.0, 20.0), b: (60.0, 60.0) });
        assert_eq!(
            h.ops()[1],
            Op::Line { from: (5.0, 20.0), to: (35.0, 20.0), color: RED, width: 6.0, dashed: false }
        );
        assert_eq!(h.image().get_pixel(20, 20).0, RED);
    }

    #[test]
    fn noop_cut_out_or_crop_is_not_built() {
        let ctx = egui::Context::default();
        let img = RgbaImage::from_pixel(100, 100, image::Rgba(WHITE));
        let mut ed = Editor::new(&ctx, img, Color32::WHITE);
        ed.tool = Tool::CutOut;
        assert!(ed.build_op((0.0, 0.0), (0.0, 100.0)).is_none(), "removing the whole height is rejected");
        assert!(ed.build_op((0.0, 10.0), (0.0, 40.0)).is_some());
        ed.tool = Tool::Crop;
        assert!(ed.build_op((0.0, 0.0), (100.0, 100.0)).is_none(), "cropping the whole image is a no-op");
        assert!(ed.build_op((10.0, 10.0), (80.0, 80.0)).is_some());
    }

    #[test]
    fn op_serde_roundtrip() {
        let ops = vec![
            Op::Arrow { from: (1.0, 2.0), to: (30.0, 40.0), color: RED, width: 4.0, dashed: true, double: true },
            Op::Line { from: (0.0, 5.0), to: (10.0, 5.0), color: RED, width: 2.0, dashed: false },
            Op::Rect { a: (5.0, 5.0), b: (25.0, 25.0), color: RED, width: 3.0, filled: true, dashed: false, angle: 0.0, radius: 6.0 },
            Op::Ellipse { a: (10.0, 10.0), b: (20.0, 30.0), color: RED, width: 2.0, filled: false, dashed: true, angle: 0.0 },
            Op::Pen { points: vec![(1.0, 1.0), (5.0, 8.0)], color: RED, width: 3.0 },
            Op::Erase { points: vec![(2.0, 2.0), (6.0, 6.0)], width: 10.0 },
            Op::Highlight { a: (0.0, 0.0), b: (20.0, 10.0), color: [255, 255, 0, 128], angle: 0.0 },
            Op::Text { pos: (12.0, 15.0), text: "Hello".into(), color: RED, size: 18.0, boxed: true, angle: 0.0 },
            Op::Callout { tip: (5.0, 5.0), pos: (20.0, 20.0), text: "Note".into(), color: RED, size: 16.0, style: CalloutStyle::Outline },
            Op::Step { center: (15.0, 15.0), number: 3, color: RED, radius: 14.0, shape: StepShape::Pin, glyph: StepGlyph::Upper, angle: 0.0 },
            Op::Stamp { kind: Stamp::Check, center: (40.0, 40.0), radius: 16.0, color: RED, angle: 0.0 },
            Op::Spotlight { a: (10.0, 10.0), b: (50.0, 50.0) },
            Op::Pixelate { a: (0.0, 0.0), b: (20.0, 20.0) },
            Op::Blur { a: (20.0, 20.0), b: (40.0, 40.0) },
            Op::Magnify { src: ((0.0, 0.0), (10.0, 10.0)), a: (30.0, 30.0), b: (50.0, 50.0) },
            Op::Crop { a: (2.0, 2.0), b: (90.0, 90.0) },
            Op::Rotate { clockwise: true },
            Op::Flip { horizontal: true },
            Op::Resize { width: 80, height: 60 },
            Op::Border { width: 4, color: RED },
            Op::Shadow { size: 12 },
            Op::Beautify { preset: 1, padding: 32, radius: 12, shadow: 16 },
            Op::CutOut { from: (0.0, 10.0), to: (0.0, 20.0), rows: true },
        ];
        let json = serde_json::to_string(&ops).unwrap();
        let decoded: Vec<Op> = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded, ops);
    }

    #[test]
    fn editor_from_parts_restores_objects_and_next_step() {
        let ctx = egui::Context::default();
        let base = RgbaImage::from_pixel(100, 100, image::Rgba(WHITE));
        let ops = vec![
            line(),
            Op::Step {
                center: (20.0, 20.0),
                number: 3,
                color: RED,
                radius: 10.0,
                shape: StepShape::Circle,
                glyph: StepGlyph::Number,
                angle: 0.0,
            },
        ];
        let mut ed = Editor::from_parts(&ctx, base.clone(), ops.clone(), Color32::WHITE);
        assert_eq!(ed.base_image(), &base);
        assert_eq!(ed.ops(), ops.as_slice());
        assert_eq!(ed.image().get_pixel(50, 50).0, RED);
        assert!(!ed.history.can_undo());
        assert_eq!(ed.history.next_step(), 4);
        assert_eq!(ed.tool, Tool::Select);

        // Restored objects remain editable and undoable.
        ed.history.remove(0);
        assert_eq!(ed.ops().len(), 1);
        assert_eq!(ed.image().get_pixel(50, 50).0, WHITE);
        assert!(ed.history.undo());
        assert_eq!(ed.ops().len(), 2);
        assert_eq!(ed.image().get_pixel(50, 50).0, RED);
    }

    #[test]
    fn reorder_object_respects_first_object_and_rerenders() {
        let mut h = history();
        let font = h.font().clone();
        let blue: Rgba = [0, 0, 255, 255];
        let r1 = Op::Rect { a: (10.0, 10.0), b: (60.0, 60.0), color: RED, width: 2.0, filled: true, dashed: false, angle: 0.0, radius: 0.0 };
        let r2 = Op::Rect { a: (10.0, 10.0), b: (60.0, 60.0), color: blue, width: 2.0, filled: true, dashed: false, angle: 0.0, radius: 0.0 };
        h.push(r1);
        h.push(r2);
        assert_eq!(h.image().get_pixel(30, 30).0, blue);
        assert_eq!(h.reorder_object(1, false, false, &font), Some(0));
        assert_eq!(h.image().get_pixel(30, 30).0, RED);
        assert!(h.undo());
        assert_eq!(h.image().get_pixel(30, 30).0, blue);
    }

    #[test]
    fn align_distribute_and_batch_remove_work_in_single_undo_steps() {
        let mut h = history();
        let font = h.font().clone();
        h.push(Op::Pixelate { a: (5.0, 10.0), b: (15.0, 20.0) });
        h.push(Op::Pixelate { a: (25.0, 40.0), b: (35.0, 50.0) });
        h.push(Op::Pixelate { a: (85.0, 70.0), b: (95.0, 80.0) });

        // Align Left -> all left edges become 5.0
        assert!(h.align_objects(&[0, 1, 2], AlignMode::Left));
        for idx in 0..3 {
            let (min, _) = h.ops()[idx].bounds(&font).unwrap();
            assert!((min.0 - 5.0).abs() < 0.01, "obj {idx} min={min:?}");
        }
        assert!(h.undo(), "alignment is undone in a single step");

        // Distribute Horizontally -> middle box (width 10) moves midway between x=5..15 and x=85..95 -> x=45..55
        assert!(h.align_objects(&[0, 1, 2], AlignMode::DistributeH));
        let (mid_min, mid_max) = h.ops()[1].bounds(&font).unwrap();
        assert!((mid_min.0 - 45.0).abs() < 0.1 && (mid_max.0 - 55.0).abs() < 0.1, "{mid_min:?}..{mid_max:?}");

        // Batch remove deletes 0 and 2 in one undo step
        assert!(h.remove_many(&[0, 2]));
        assert_eq!(h.ops().len(), 1);
        assert!(h.undo());
        assert_eq!(h.ops().len(), 3);
    }

    #[test]
    fn paste_image_and_auto_redactions_select_new_layers_and_undo_atomically() {
        let ctx = egui::Context::default();
        let base = RgbaImage::from_pixel(200, 120, image::Rgba(WHITE));
        let mut ed = Editor::new(&ctx, base, Color32::WHITE);

        let sticker = RgbaImage::from_pixel(40, 30, image::Rgba([10, 200, 80, 255]));
        ed.paste_image(sticker);
        assert_eq!(ed.ops().len(), 1);
        assert!(matches!(ed.ops()[0], Op::Sticker { .. }));
        assert_eq!(ed.selection(), Some(0));

        let n = ed.apply_redactions(&[(10.0, 10.0, 60.0, 30.0), (80.0, 10.0, 140.0, 30.0)]);
        assert_eq!(n, 2);
        assert_eq!(ed.ops().len(), 3);
        assert_eq!(ed.multi_selected, vec![1, 2]);
        // One undo removes both auto-redactions together!
        ed.undo();
        assert_eq!(ed.ops().len(), 1);
    }

    #[test]
    fn auto_redaction_keeps_nothing_of_the_area_with_any_tool() {
        let ctx = egui::Context::default();
        // Noise in every channel, taller than the 8191 px tiles that tiny-skia splits large images in.
        let mut seed = 7u32;
        let noise = RgbaImage::from_fn(90, 8300, |_, _| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let [r, g, b, _] = seed.to_be_bytes();
            image::Rgba([r, g, b, 255])
        });
        let boxes = [
            (10.3, 12.7, 40.6, 25.2),
            (50.5, 0.0, 90.0, 9.5),
            (0.0, 40.01, 7.99, 44.99),
            (20.9, 8180.4, 61.1, 8200.6),
        ];
        let covered = |x: u32, y: u32| {
            boxes.iter().any(|&(x1, y1, x2, y2): &(f32, f32, f32, f32)| {
                (x1.floor()..x2.ceil()).contains(&(x as f32)) && (y1.floor()..y2.ceil()).contains(&(y as f32))
            })
        };
        // The same capture with other content under the boxes: the result must be the same image.
        let mut other = noise.clone();
        for (x, y, p) in other.enumerate_pixels_mut() {
            if covered(x, y) {
                p.0 = [255 - p.0[0], 255 - p.0[1], 255 - p.0[2], 255];
            }
        }
        for tool in [Tool::Select, Tool::Blur, Tool::Pixelate, Tool::Rect, Tool::Arrow] {
            let mut ed = Editor::new(&ctx, noise.clone(), Color32::WHITE);
            ed.tool = tool;
            (ed.dashed, ed.filled, ed.rect_radius) = (true, false, 24.0);
            assert_eq!(ed.apply_redactions(&boxes), boxes.len());
            for op in ed.ops() {
                assert!(matches!(op, Op::Blur { .. }), "{op:?}");
            }
            for (x, y, p) in ed.image().enumerate_pixels() {
                assert!(covered(x, y) || p == noise.get_pixel(x, y), "pixel ({x}, {y}), tool {tool:?}");
            }
            let mut twin = Editor::new(&ctx, other.clone(), Color32::WHITE);
            twin.apply_redactions(&boxes);
            assert!(twin.image() == ed.image(), "the covered content shows, tool {tool:?}");
            // The library reopens the annotations from JSON: same image.
            let json = serde_json::to_string(ed.ops()).unwrap();
            let reopened = History::from_parts(noise.clone(), serde_json::from_str(&json).unwrap(), default_font());
            assert_eq!(reopened.image().as_raw(), ed.image().as_raw());
        }
    }

    #[test]
    fn a_single_auto_redaction_is_selected_and_stays_editable() {
        let ctx = egui::Context::default();
        let mut ed = Editor::new(&ctx, RgbaImage::from_pixel(200, 120, image::Rgba(WHITE)), Color32::WHITE);
        ed.apply_redactions(&[(10.2, 10.2, 60.0, 30.0)]);
        assert_eq!((ed.selection(), ed.tool), (Some(0), Tool::Select));
        let mut moved = ed.ops()[0].clone();
        moved.translate(100.0, 50.0);
        ed.change(0, moved);
        assert_eq!(ed.image().get_pixel(30, 20).0, WHITE);
        assert_ne!(ed.image().get_pixel(130, 70).0, WHITE);
        ed.undo();
        assert_ne!(ed.image().get_pixel(30, 20).0, WHITE);
        ed.undo();
        assert!(ed.is_blank());
    }
}
