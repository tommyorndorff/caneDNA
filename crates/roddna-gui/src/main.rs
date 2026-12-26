//! RodDNA GUI — browse and compare bamboo rod tapers.
//!
//! Multi-select the tapers from the library, overlay their profiles on a
//! single plot to compare patterns, and inspect specs. Foundation for the taper
//! explorer (travel rods, spey rods, etc.).

use eframe::egui;
use egui_plot::{Bar, BarChart, Legend, Line, Plot, PlotPoint, PlotPoints, Text, VLine};
use roddna_core::{
    CastingInput, CastingKb, DeflectionParams, GuideSpacingParams, Library, ModalParams, SolveParams, Taper,
};
use roddna_core::{parse_design_request, ActionClass, DesignRequest};

// Bundle the data into the binary so the app is a single self-contained file.
const TAPERS_JSON: &str = include_str!("../../../data/tapers.json");
const CASTING_JSON: &str = include_str!("../../../data/kb/casting_kb.json");

const CHANGELOG_URL: &str = "https://github.com/tommyorndorff/caneDNA/blob/main/CHANGELOG.md";

// Palette — "the bench at dusk": warm charcoal, flamed-cane honey, nickel-silver
// steel. Two accents (warm primary + cool structure) keep it off the usual
// single-accent look, and the dark ground makes the overlaid taper plots glow.
mod palette {
    use eframe::egui::Color32;
    pub const INK: Color32 = Color32::from_rgb(0xE8, 0xE2, 0xD6); // warm parchment text
    pub const MUTED: Color32 = Color32::from_rgb(0x9A, 0x95, 0x8B);
    pub const BG: Color32 = Color32::from_rgb(0x1B, 0x1E, 0x22); // central / window
    pub const PANEL: Color32 = Color32::from_rgb(0x23, 0x27, 0x2C); // side panel
    pub const CARD: Color32 = Color32::from_rgb(0x2B, 0x30, 0x36); // widgets
    pub const CARD_HOVER: Color32 = Color32::from_rgb(0x35, 0x3B, 0x42);
    pub const HAIRLINE: Color32 = Color32::from_rgb(0x3A, 0x3F, 0x45);
    pub const HONEY: Color32 = Color32::from_rgb(0xD9, 0xA4, 0x41); // flamed cane
    pub const STEEL: Color32 = Color32::from_rgb(0x7F, 0xB0, 0xC4); // nickel silver
}

/// Apply the caneDNA theme: warm-charcoal dark visuals, two-tone accents,
/// roomier spacing, and a readable type scale. Called once at startup.
fn apply_theme(ctx: &egui::Context) {
    use egui::{Color32, FontFamily, FontId, Rounding, Stroke, TextStyle};
    use palette::*;

    // The palette is dark only; without this egui follows a light system theme
    // and drops the style set below.
    ctx.set_theme(egui::Theme::Dark);
    let mut style = (*ctx.style()).clone();
    let mut v = egui::Visuals::dark();
    let r = Rounding::same(6.0);

    v.panel_fill = PANEL;
    v.window_fill = BG;
    v.extreme_bg_color = BG; // text edits, scroll troughs, plot ground
    v.faint_bg_color = Color32::from_rgb(0x25, 0x29, 0x2E); // striping
    v.window_stroke = Stroke::new(1.0, HAIRLINE);
    v.window_rounding = Rounding::same(8.0);
    v.hyperlink_color = STEEL;
    v.selection.bg_fill = Color32::from_rgba_unmultiplied(0xD9, 0xA4, 0x41, 0x3D);
    v.selection.stroke = Stroke::new(1.0, HONEY);

    // Resting widgets / default text.
    v.widgets.noninteractive.bg_fill = PANEL;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, HAIRLINE);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, INK);
    v.widgets.noninteractive.rounding = r;

    v.widgets.inactive.bg_fill = CARD;
    v.widgets.inactive.weak_bg_fill = CARD;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, HAIRLINE);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, INK);
    v.widgets.inactive.rounding = r;

    v.widgets.hovered.bg_fill = CARD_HOVER;
    v.widgets.hovered.weak_bg_fill = CARD_HOVER;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, STEEL);
    v.widgets.hovered.fg_stroke = Stroke::new(1.2, INK);
    v.widgets.hovered.rounding = r;

    // Pressed / on — the flamed-cane accent.
    v.widgets.active.bg_fill = HONEY;
    v.widgets.active.weak_bg_fill = CARD_HOVER;
    v.widgets.active.bg_stroke = Stroke::new(1.0, HONEY);
    // egui also draws all `.strong()` text in this color, so it must stay light.
    v.widgets.active.fg_stroke = Stroke::new(1.3, INK);
    v.widgets.active.rounding = r;

    v.widgets.open.bg_fill = CARD;
    v.widgets.open.bg_stroke = Stroke::new(1.0, HAIRLINE);
    v.widgets.open.rounding = r;

    style.visuals = v;
    style.text_styles = [
        (TextStyle::Heading, FontId::new(19.0, FontFamily::Proportional)),
        (TextStyle::Body, FontId::new(14.5, FontFamily::Proportional)),
        (TextStyle::Button, FontId::new(14.0, FontFamily::Proportional)),
        (TextStyle::Small, FontId::new(11.5, FontFamily::Proportional)),
        (TextStyle::Monospace, FontId::new(13.0, FontFamily::Monospace)),
    ]
    .into();
    style.spacing.item_spacing = egui::vec2(8.0, 7.0);
    style.spacing.button_padding = egui::vec2(9.0, 4.0);
    style.spacing.window_margin = egui::Margin::same(10.0);

    ctx.set_style(style);
}

/// The two-tone "caneDNA" wordmark as a single tight label — honey "cane",
/// steel "DNA". The app's signature mark.
fn wordmark(size: f32) -> egui::text::LayoutJob {
    use egui::{FontId, TextFormat};
    let mut job = egui::text::LayoutJob::default();
    let fmt = |color| TextFormat {
        font_id: FontId::proportional(size),
        color,
        ..Default::default()
    };
    job.append("cane", 0.0, fmt(palette::HONEY));
    job.append("DNA", 0.0, fmt(palette::STEEL));
    job
}

/// Native desktop entry point.
#[cfg(not(target_arch = "wasm32"))]
fn main() -> eframe::Result<()> {
    let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1100.0, 720.0])
            .with_title("caneDNA — Taper Explorer"),
        ..Default::default()
    };
    eframe::run_native(
        "canedna",
        native_options,
        Box::new(|cc| {
            apply_theme(&cc.egui_ctx);
            Ok(Box::new(App::new()))
        }),
    )
}

/// Web (WASM) entry point — mounts the same App onto a browser canvas.
#[cfg(target_arch = "wasm32")]
fn main() {
    use eframe::wasm_bindgen::JsCast as _;

    eframe::WebLogger::init(log::LevelFilter::Debug).ok();
    let web_options = eframe::WebOptions::default();

    wasm_bindgen_futures::spawn_local(async {
        let document = web_sys::window()
            .expect("no window")
            .document()
            .expect("no document");
        let canvas = document
            .get_element_by_id("canedna_canvas")
            .expect("missing canvas element")
            .dyn_into::<web_sys::HtmlCanvasElement>()
            .expect("element is not a canvas");

        let result = eframe::WebRunner::new()
            .start(
                canvas,
                web_options,
                Box::new(|cc| {
                    apply_theme(&cc.egui_ctx);
                    Ok(Box::new(App::new()))
                }),
            )
            .await;

        // Remove the loading text once running (or show an error).
        if let Some(el) = document.get_element_by_id("loading_text") {
            match result {
                Ok(_) => el.remove(),
                Err(e) => {
                    el.set_inner_html(&format!("<p style='color:#b00'>Failed to start: {e:?}</p>"))
                }
            }
        }
    });
}

/// Which central-panel view is active for the current selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PanelView {
    Chart,
    Rod,
    StationData,
    MillSettings,
    DeltaChart,
    Stress,
    Modal,
    Deflection,
    Action,
    PlaningForm,
    GuideSpacing,
    AnvilLayout,
}

/// Which view is active while editing a taper in design mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DesignView {
    Editor,
    Rod,
    Profile,
    Stress,
    DeltaChart,
    MillSettings,
}

/// An in-memory, unsaved taper edit session: a seed taper (cloned so the
/// original library record is untouched) plus the scale/insert-station
/// controls used to reshape it. Nothing here persists past the app session —
/// export (a later roadmap item) is how a design leaves the app.
struct DesignState {
    taper: Taper,
    /// Name of the library rod this design started from, for display only.
    seed_name: String,
    view: DesignView,
    scale_multiplier: f64,
    scale_bias: f64,
    /// Pending station value for the "insert station" control.
    new_station: f64,
    /// Target stress (oz/in²) for the "solve to flat stress" control (stage B).
    solve_target_stress: f64,
    /// Design-assistant rationale (stage D), shown atop the editor when this
    /// session was created by `Library::design`.
    rationale: Option<String>,
}

impl DesignState {
    fn new(seed: &Taper) -> Self {
        Self {
            taper: seed.clone(),
            seed_name: seed.name.clone().unwrap_or_else(|| "(unnamed)".to_string()),
            view: DesignView::Editor,
            scale_multiplier: 1.0,
            scale_bias: 0.0,
            new_station: 0.0,
            solve_target_stress: 180_000.0,
            rationale: None,
        }
    }
}

struct App {
    lib: Library,
    kb: CastingKb,
    search: String,
    /// Filter by rod type; empty string == "All".
    type_filter: String,
    /// Filter by provenance source group (see `Taper::source_group`); empty
    /// string == "All".
    source_filter: String,
    line_weight_filter: Option<f64>,
    pieces_filter: Option<f64>,
    /// Selected rods, in click order (drives legend/color stability).
    selected: Vec<usize>,
    rod_types: Vec<String>,
    sources: Vec<String>,
    line_weights: Vec<f64>,
    piece_counts: Vec<f64>,
    view: PanelView,
    rough_oversize: f64,
    finish_oversize: f64,
    split_by_piece: bool,
    /// How many times thicker than life the Rod tab draws rods.
    rod_thickness: f64,
    guide_spacing_params: GuideSpacingParams,
    /// Bamboo modulus / density inputs for the A2 modal analysis (Modal tab).
    modal_params: ModalParams,
    /// Modulus / load inputs for the A2b deflection analysis (Deflection tab).
    deflection_params: DeflectionParams,
    /// Design-assistant (stage D) form inputs.
    assist_line_weight: f64,
    assist_len_ft: f64,
    assist_len_in: f64,
    assist_pieces: f64,
    assist_action: ActionClass,
    /// Free-text design description (offline intent parser feeds the form).
    assist_text: String,
    /// Seed-name filter inferred from `assist_text` (e.g. "spey"), if any.
    assist_seed: Option<String>,
    /// Parser feedback shown under the text box (what was understood / errors).
    assist_msg: Option<String>,
    /// Active taper design/edit session, if any. When set, the central panel
    /// shows the design UI instead of the browse/compare view.
    design: Option<DesignState>,
}

impl App {
    fn new() -> Self {
        let lib = Library::from_json(TAPERS_JSON).expect("bundled tapers.json is valid");
        let kb = CastingKb::from_json(CASTING_JSON).expect("bundled casting_kb.json is valid");
        let rod_types = lib.rod_types();
        let sources = lib.source_groups();
        let line_weights = distinct(lib.models.iter().filter_map(|m| m.line_weight));
        let piece_counts = distinct(lib.models.iter().filter_map(|m| m.pieces));
        Self {
            lib,
            kb,
            search: String::new(),
            type_filter: String::new(),
            source_filter: String::new(),
            line_weight_filter: None,
            pieces_filter: None,
            selected: Vec::new(),
            rod_types,
            sources,
            line_weights,
            piece_counts,
            view: PanelView::Chart,
            rough_oversize: 0.07,
            finish_oversize: 0.03,
            split_by_piece: false,
            rod_thickness: 8.0,
            guide_spacing_params: GuideSpacingParams::default(),
            modal_params: ModalParams::default(),
            deflection_params: DeflectionParams::default(),
            assist_line_weight: 5.0,
            assist_len_ft: 7.0,
            assist_len_in: 6.0,
            assist_pieces: 2.0,
            assist_action: ActionClass::Medium,
            assist_text: String::new(),
            assist_seed: None,
            assist_msg: None,
            design: None,
        }
    }

    /// Parse the free-text description, fill the form fields, and (on success)
    /// run the design straight into design mode. Feedback goes to `assist_msg`.
    fn generate_from_text(&mut self) {
        let text = self.assist_text.clone();
        let Some(p) = parse_design_request(&text) else {
            self.assist_seed = None;
            self.assist_msg = Some(
                "Couldn't read that. Try e.g. \"a soft 5-wt 7'6\\\" 2-piece\" \
                 or \"trout spey for dries and wets\"."
                    .to_string(),
            );
            return;
        };

        // Mirror the parse into the manual controls so it's editable.
        self.assist_line_weight = p.request.line_weight;
        self.assist_len_ft = (p.request.length_in / 12.0).floor();
        self.assist_len_in = p.request.length_in - self.assist_len_ft * 12.0;
        self.assist_pieces = p.request.pieces;
        self.assist_action = p.request.action;
        self.assist_seed = p.seed_contains.clone();

        let ft = (p.request.length_in / 12.0).floor() as i64;
        let rem = p.request.length_in - (ft as f64) * 12.0;
        let len = if rem.abs() < 0.05 {
            format!("{ft}'")
        } else {
            format!("{ft}'{rem:.0}\"")
        };
        let mut msg = format!(
            "Understood: {:.0}-wt, {len}, {:.0}-piece, {}",
            p.request.line_weight,
            p.request.pieces,
            p.request.action.label()
        );
        if let Some(seed) = &p.seed_contains {
            msg.push_str(&format!("; seeds: {seed}"));
        }
        if !p.notes.is_empty() {
            msg.push_str(&format!(" ({})", p.notes.join(", ")));
        }

        match self
            .lib
            .design_filtered(&p.request, p.seed_contains.as_deref(), &self.modal_params)
        {
            Some(result) => {
                let mut ds = DesignState::new(&result.taper);
                ds.seed_name = result.seed_name;
                ds.rationale = Some(result.rationale);
                self.design = Some(ds);
                self.assist_msg = Some(msg);
            }
            None => {
                msg.push_str(" — but no matching seed was found. Adjust and try Design →.");
                self.assist_msg = Some(msg);
            }
        }
    }

    fn matches(&self, t: &Taper) -> bool {
        if !self.search.is_empty() {
            let q = self.search.to_lowercase();
            let name = t.name.as_deref().unwrap_or("").to_lowercase();
            if !name.contains(&q) {
                return false;
            }
        }
        if !self.type_filter.is_empty() && t.rod_type.as_deref() != Some(&self.type_filter) {
            return false;
        }
        if !self.source_filter.is_empty() && t.source_group().as_deref() != Some(&self.source_filter)
        {
            return false;
        }
        if let Some(lw) = self.line_weight_filter {
            if t.line_weight != Some(lw) {
                return false;
            }
        }
        if let Some(p) = self.pieces_filter {
            if t.pieces != Some(p) {
                return false;
            }
        }
        true
    }

    /// Render cited casting feedback for a taper (model-level if available, else
    /// maker-level), with action tags, if the KB has any.
    fn casting_notes(&self, ui: &mut egui::Ui, taper: &Taper) {
        let Some((label, mc)) = self.kb.for_taper(taper) else {
            return;
        };
        ui.separator();
        egui::CollapsingHeader::new(format!(
            "Casting notes — {label} ({} mentions)",
            mc.mentions_with_casting
        ))
        .default_open(true)
        .show(ui, |ui| {
            ui.label(
                egui::RichText::new(format!(
                    "How “{label}” is described in the Rodmakers listserv \
                     (1995–2004). Showing {} of {} casting mentions.",
                    mc.snippets_shown, mc.mentions_with_casting
                ))
                .weak()
                .small(),
            );
            // Action summary as chips (most common first).
            if !mc.action_counts.is_empty() {
                let mut actions: Vec<(&String, &u64)> = mc.action_counts.iter().collect();
                actions.sort_by(|a, b| b.1.cmp(a.1));
                ui.horizontal_wrapped(|ui| {
                    ui.label(egui::RichText::new("Action:").small().weak());
                    for (tag, n) in actions {
                        action_chip(ui, &format!("{tag} {n}"));
                    }
                });
            }
            ui.add_space(4.0);
            for s in &mc.snippets {
                ui.label(egui::RichText::new(format!("“{}”", s.quote)).italics());
                ui.horizontal_wrapped(|ui| {
                    let who = s.author.as_deref().unwrap_or("unknown");
                    let year = s.year.map(|y| y.to_string()).unwrap_or_default();
                    ui.label(
                        egui::RichText::new(format!("— {who}, {year}"))
                            .weak()
                            .small(),
                    );
                    for tag in &s.actions {
                        action_chip(ui, tag);
                    }
                });
                ui.add_space(6.0);
            }
        });
    }

    /// Render ferrule size/type/location info for a taper, if it has any
    /// (unused ferrule slots are placeholder `0.0`/`"None"` and are skipped
    /// by `Taper::ferrules()`).
    fn ferrules_section(&self, ui: &mut egui::Ui, taper: &Taper) {
        let ferrules = taper.ferrules();
        if ferrules.is_empty() {
            return;
        }
        ui.separator();
        ui.label(egui::RichText::new("Ferrules").strong());
        for f in ferrules {
            let mut line = format!(
                "Ferrule {}: {}, {} @ {:.2}\" from tip — rod {:.3}\" ({})",
                f.index,
                f.size,
                f.ferrule_type.as_deref().unwrap_or("unknown type"),
                f.location,
                f.dimension_at_location,
                format_64ths(f.dimension_at_location),
            );
            if let Some(od) = f.outside_diameter_apexes {
                line.push_str(&format!(
                    ", OD around apexes {:.3}\" ({})",
                    od,
                    format_64ths(od)
                ));
            }
            ui.label(line);
        }
    }

    /// Toggle a rod in/out of the selection, preserving click order.
    fn toggle(&mut self, i: usize) {
        if let Some(pos) = self.selected.iter().position(|&x| x == i) {
            self.selected.remove(pos);
        } else {
            self.selected.push(i);
        }
    }

    /// Renders the taper design/edit session in place of the browse view.
    fn design_panel(&mut self, ui: &mut egui::Ui) {
        let mut discard = false;
        if let Some(design) = self.design.as_mut() {
            ui.horizontal(|ui| {
                ui.heading(format!("Designing (seed: {})", design.seed_name));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Discard design").clicked() {
                        discard = true;
                    }
                });
            });
            ui.horizontal(|ui| {
                ui.label("Name:");
                ui.text_edit_singleline(design.taper.name.get_or_insert_with(String::new));
            });
            if let Some(rationale) = &design.rationale {
                ui.label(egui::RichText::new(format!("🛈 {rationale}")).weak());
            }
            export_buttons(ui, &design.taper);
            ui.separator();

            ui.horizontal(|ui| {
                ui.selectable_value(&mut design.view, DesignView::Editor, "Station Editor");
                ui.selectable_value(&mut design.view, DesignView::Rod, "Rod");
                ui.selectable_value(&mut design.view, DesignView::Profile, "Profile");
                ui.selectable_value(&mut design.view, DesignView::Stress, "Stress");
                ui.selectable_value(&mut design.view, DesignView::DeltaChart, "Dimension Changes");
                ui.selectable_value(&mut design.view, DesignView::MillSettings, "Mill Settings");
            });
            ui.add_space(4.0);

            match design.view {
                DesignView::Editor => design_editor(ui, design),
                DesignView::Rod => rod_view(ui, &[&design.taper], &mut self.rod_thickness),
                DesignView::Profile => {
                    let points: PlotPoints = design.taper.profile().into_iter().collect();
                    Plot::new("design_profile")
                        .x_axis_label("Station (in from tip)")
                        .y_axis_label("Flat-to-flat (in)")
                        .height(ui.available_height() * 0.7)
                        .show(ui, |plot_ui| {
                            plot_ui.line(Line::new(points).name("Design"));
                        });
                }
                DesignView::Stress => {
                    let curve = design.taper.stress_curve();
                    if curve.is_empty() {
                        ui.label(
                            egui::RichText::new(
                                "No stress curve — this design needs a line weight (1–13) and a \
                                 taper with no zero dimensions.",
                            )
                            .weak(),
                        );
                        ui.add_space(4.0);
                    } else {
                        assumption_notes(ui, [&design.taper], true);
                    }
                    let points: PlotPoints = curve.into_iter().collect();
                    Plot::new("design_stress")
                        .x_axis_label("Station (in from tip)")
                        .y_axis_label("Stress (oz/in²)")
                        .height(ui.available_height() * 0.7)
                        .show(ui, |plot_ui| {
                            plot_ui.line(Line::new(points).name("Design"));
                        });
                }
                DesignView::DeltaChart => {
                    let deltas = design.taper.dimension_deltas();
                    let bars: Vec<Bar> = deltas
                        .iter()
                        .map(|d| Bar::new(d.station, d.delta))
                        .collect();
                    let line_points: PlotPoints =
                        deltas.iter().map(|d| [d.station, d.delta]).collect();
                    let ferrule_locations: Vec<f64> =
                        design.taper.ferrules().iter().map(|f| f.location).collect();
                    Plot::new("design_delta")
                        .x_axis_label("Station (in from tip)")
                        .y_axis_label("Dimension change (in)")
                        .height(ui.available_height() * 0.7)
                        .show(ui, |plot_ui| {
                            plot_ui.bar_chart(BarChart::new(bars).name("Δ dimension").width(4.0));
                            plot_ui.line(Line::new(line_points).name("Δ dimension"));
                            for loc in ferrule_locations {
                                plot_ui.vline(
                                    VLine::new(loc)
                                        .name("Ferrule")
                                        .color(egui::Color32::from_rgb(200, 80, 80)),
                                );
                            }
                        });
                }
                DesignView::MillSettings => {
                    egui::ScrollArea::vertical()
                        .id_salt("design_mill_settings_scroll")
                        .max_height(ui.available_height() * 0.7)
                        .show(ui, |ui| {
                            mill_settings_grid(
                                ui,
                                "design_mill_settings",
                                &design
                                    .taper
                                    .mill_settings(self.rough_oversize, self.finish_oversize),
                            );
                        });
                }
            }
        }
        if discard {
            self.design = None;
        }
    }
}

/// Linear blend from `a` to `b`; `t` is clamped to 0–1.
fn blend(a: egui::Color32, b: egui::Color32, t: f32) -> egui::Color32 {
    let t = t.clamp(0.0, 1.0);
    let mix = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    egui::Color32::from_rgb(mix(a.r(), b.r()), mix(a.g(), b.g()), mix(a.b(), b.b()))
}

/// Value of a `[station, value]` curve at `x`, held flat past either end.
fn sample(curve: &[[f64; 2]], x: f64) -> Option<f64> {
    let i = curve.partition_point(|p| p[0] < x);
    let (Some(b), Some(a)) = (curve.get(i), curve.get(i.saturating_sub(1))) else {
        return curve.last().map(|p| p[1]);
    };
    let span = b[0] - a[0];
    Some(if span > 0.0 { a[1] + (b[1] - a[1]) * (x - a[0]) / span } else { b[1] })
}

/// Side view of each rod on one shared ruler, tip at the left. Length is to
/// scale and thickness is multiplied by `thickness`, the same for every rod, so
/// they compare fairly. The cane is shaded by casting stress; the grip and reel
/// seat are generic shapes that mark where the hand goes.
fn rod_view(ui: &mut egui::Ui, tapers: &[&Taper], thickness: &mut f64) {
    use egui::{Align2, Color32, FontId, Mesh, Shape};
    const CORK: Color32 = Color32::from_rgb(0xB8, 0x95, 0x68);
    const SEAT: Color32 = Color32::from_rgb(0x5A, 0x3D, 0x30);
    const FERRULE: Color32 = Color32::from_rgb(0xC4, 0xCC, 0xD2);
    const ROW_GAP_IN: f64 = 5.0; // space above each rod for its name

    struct Row<'a> {
        name: &'a str,
        outline: roddna_core::RodOutline,
        stress: Vec<[f64; 2]>,
        center: f64,
    }

    let mut rows: Vec<Row> = Vec::new();
    let mut missing: Vec<&str> = Vec::new();
    for t in tapers {
        let name = t.name.as_deref().unwrap_or("(unnamed)");
        match t.outline() {
            Some(outline) => rows.push(Row { name, outline, stress: t.stress_curve(), center: 0.0 }),
            None => missing.push(name),
        }
    }

    // One stress scale across all rods. The 0" station is skipped: it carries
    // almost no load, and would wash out the rest of the scale.
    let (lo, hi) = rows
        .iter()
        .flat_map(|r| {
            r.stress.iter().filter(|p| p[0] > 0.0 && p[0] <= r.outline.grip_start).map(|p| p[1])
        })
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), s| (lo.min(s), hi.max(s)));

    ui.horizontal(|ui| {
        ui.label("Thickness ×:");
        ui.add(egui::Slider::new(thickness, 1.0..=20.0).fixed_decimals(0));
        if lo <= hi {
            ui.separator();
            ui.label(egui::RichText::new(format!("{:.0}k", lo / 1000.0)).color(palette::STEEL));
            let (rect, _) = ui.allocate_exact_size(egui::vec2(90.0, 10.0), egui::Sense::hover());
            let mut mesh = Mesh::default();
            for (x, color) in [(rect.left(), palette::STEEL), (rect.right(), palette::HONEY)] {
                mesh.colored_vertex(egui::pos2(x, rect.top()), color);
                mesh.colored_vertex(egui::pos2(x, rect.bottom()), color);
            }
            mesh.add_triangle(0, 1, 2);
            mesh.add_triangle(1, 2, 3);
            ui.painter().add(Shape::mesh(mesh));
            ui.label(egui::RichText::new(format!("{:.0}k", hi / 1000.0)).color(palette::HONEY));
            ui.label("stress (oz/in²)");
        }
    });
    if !missing.is_empty() {
        ui.label(
            egui::RichText::new(format!("No taper to draw for: {}", missing.join(", "))).weak(),
        );
    }
    // One line per kind of gap, however many rods share it.
    let note = |what: &str, applies: &dyn Fn(&roddna_core::RodOutline) -> bool| {
        let names: Vec<&str> =
            rows.iter().filter(|r| applies(&r.outline)).map(|r| r.name).collect();
        (!names.is_empty()).then(|| format!("{what}: {}", names.join(", ")))
    };
    for line in [
        note("Grip length not recorded, drawn as 10\"", &|o| o.grip_assumed),
        note("Ferrules not recorded, drawn evenly spaced", &|o| o.ferrules_assumed),
        note("Dimensions stop short of the grip", &|o| {
            o.blank.last().is_some_and(|p| p[0] < o.grip_start - 0.5)
        }),
    ]
    .into_iter()
    .flatten()
    {
        ui.label(egui::RichText::new(line).weak());
    }
    if rows.is_empty() {
        return;
    }

    let scale = *thickness;
    let mut y = 0.0;
    for r in &mut rows {
        let half = r.outline.blank.iter().map(|p| p[1]).fold(0.0, f64::max) * scale / 2.0;
        r.center = y - ROW_GAP_IN - half;
        y = r.center - half;
    }
    let longest = rows.iter().map(|r| r.outline.length).fold(0.0, f64::max);

    // The plot supplies the ruler, zoom and pan. The rods are painted over it
    // as meshes, because plot polygons can't take a color gradient.
    let plot = Plot::new("rod_view")
        .x_axis_label("Station (in from tip)")
        .show_axes([true, false])
        .show_grid([true, false])
        .show_x(false)
        .show_y(false)
        .data_aspect(1.0)
        .include_x(0.0)
        .include_x(longest)
        .include_y(0.0)
        .include_y(y - 1.0)
        .height(ui.available_height() * 0.7)
        .show(ui, |_| {});
    let painter = ui.painter().with_clip_rect(plot.response.rect);
    let at = |x: f64, y: f64| plot.transform.position_from_point(&PlotPoint::new(x, y));

    // A strip through `[station, drawn width]` points, colored at each point.
    let strip = |center: f64, points: &[([f64; 2], Color32)]| {
        let mut mesh = Mesh::default();
        for (i, &([x, width], color)) in points.iter().enumerate() {
            mesh.colored_vertex(at(x, center + width / 2.0), color);
            mesh.colored_vertex(at(x, center - width / 2.0), color);
            if i > 0 {
                let k = 2 * i as u32;
                mesh.add_triangle(k - 2, k - 1, k);
                mesh.add_triangle(k - 1, k, k + 1);
            }
        }
        painter.add(Shape::mesh(mesh));
    };

    for r in &rows {
        let o = &r.outline;
        let cane: Vec<_> = o
            .blank
            .iter()
            .map(|&[x, d]| {
                let color = match sample(&r.stress, x) {
                    Some(s) if hi > lo => {
                        blend(palette::STEEL, palette::HONEY, ((s - lo) / (hi - lo)) as f32)
                    }
                    _ => palette::HONEY,
                };
                ([x, d * scale], color)
            })
            .collect();
        strip(r.center, &cane);
        for &[x, d] in &o.ferrules {
            let w = d * scale * 1.25;
            strip(r.center, &[([x - 0.4, w], FERRULE), ([x + 0.4, w], FERRULE)]);
        }

        // Cork over the front 60% of the handle, reel seat behind it.
        let butt = o.blank.last().map_or(0.0, |p| p[1]) * scale;
        let handle = o.length - o.grip_start;
        let seat_start = o.grip_start + handle * 0.6;
        let cork: Vec<_> = [(0.0, 1.05), (0.12, 1.25), (0.5, 1.35), (0.88, 1.25), (1.0, 1.15)]
            .iter()
            .map(|&(f, w)| ([o.grip_start + (seat_start - o.grip_start) * f, butt * w], CORK))
            .collect();
        strip(r.center, &cork);
        strip(r.center, &[([seat_start, butt * 1.1], SEAT), ([o.length, butt * 1.1], SEAT)]);
        for x in [seat_start, o.length - 0.5] {
            strip(r.center, &[([x, butt * 1.2], FERRULE), ([x + 0.5, butt * 1.2], FERRULE)]);
        }

        let widest = o.blank.iter().map(|p| p[1]).fold(0.0, f64::max) * scale;
        painter.text(
            at(0.0, r.center + widest / 2.0) - egui::vec2(0.0, 4.0),
            Align2::LEFT_BOTTOM,
            r.name,
            FontId::proportional(13.0),
            palette::INK,
        );
    }

    if let Some(pos) = plot.response.hover_pos() {
        let p = plot.transform.value_from_position(pos);
        let nearest = rows
            .iter()
            .min_by(|a, b| (a.center - p.y).abs().total_cmp(&(b.center - p.y).abs()));
        if let Some(r) = nearest {
            let on_cane = r.outline.blank.first().zip(r.outline.blank.last());
            if on_cane.is_some_and(|(a, b)| (a[0]..=b[0]).contains(&p.x)) {
                let mut text = format!("{}\n{:.1}\" from tip", r.name, p.x);
                if let Some(d) = sample(&r.outline.blank, p.x) {
                    text.push_str(&format!("\n{d:.4}\" flat to flat"));
                }
                if let Some(s) = sample(&r.stress, p.x) {
                    text.push_str(&format!("\n{:.0}k oz/in²", s / 1000.0));
                }
                // Shown at once: `on_hover_text` waits for the pointer to rest,
                // which is no good for reading along the rod.
                egui::show_tooltip_at_pointer(
                    ui.ctx(),
                    ui.layer_id(),
                    egui::Id::new("rod_readout"),
                    |ui| ui.label(text),
                );
            }
        }
    }
    ui.label(
        egui::RichText::new(
            "Length is to scale; thickness is exaggerated equally for every rod. The grip and \
             reel seat are generic. Drag to pan, Ctrl/⌘ + scroll to zoom, double-click to reset.",
        )
        .weak(),
    );
}

/// One weak line per rod whose stress/deflection plot rests on assumed inputs.
fn assumption_notes<'a>(
    ui: &mut egui::Ui,
    tapers: impl IntoIterator<Item = &'a Taper>,
    uses_impact_factor: bool,
) {
    for t in tapers {
        let assumed: Vec<String> = t
            .casting_assumptions()
            .into_iter()
            .filter(|a| uses_impact_factor || a.input != CastingInput::ImpactFactor)
            .map(|a| a.value)
            .collect();
        if assumed.is_empty() {
            continue;
        }
        let name = t.name.as_deref().unwrap_or("(unnamed)");
        ui.label(
            egui::RichText::new(format!(
                "{name}: not in source, assumed {}.",
                assumed.join(", ")
            ))
            .weak(),
        );
    }
}

/// The Station Editor tab body: scale/insert-station controls, ferrule
/// slots, and an editable station/dimension grid.
fn design_editor(ui: &mut egui::Ui, design: &mut DesignState) {
    ui.horizontal(|ui| {
        ui.label("Scale multiplier:");
        ui.add(
            egui::DragValue::new(&mut design.scale_multiplier)
                .speed(0.01)
                .range(0.1..=5.0),
        );
        ui.label("bias:");
        ui.add(
            egui::DragValue::new(&mut design.scale_bias)
                .speed(0.001)
                .fixed_decimals(4),
        );
        if ui.button("Apply scale").clicked() {
            design.taper = design.taper.scaled(design.scale_multiplier, design.scale_bias);
            design.scale_multiplier = 1.0;
            design.scale_bias = 0.0;
        }
    });
    ui.horizontal(|ui| {
        ui.label("Insert station at:");
        ui.add(
            egui::DragValue::new(&mut design.new_station)
                .speed(0.5)
                .fixed_decimals(2),
        );
        if ui.button("Insert").clicked() {
            design.taper.insert_station(design.new_station);
        }
    });
    // Stage B: inverse design. Reshape the current taper so its stress curve
    // is flat at the target — the classic Garrison move, run automatically.
    ui.horizontal(|ui| {
        ui.label("Solve to flat stress (oz/in²):");
        ui.add(
            egui::DragValue::new(&mut design.solve_target_stress)
                .speed(1000.0)
                .range(50_000.0..=400_000.0),
        );
        let solvable = !design.taper.stress_curve().is_empty();
        if ui
            .add_enabled(solvable, egui::Button::new("Solve"))
            .on_hover_text(
                "Flatten the Garrison stress curve to this value by reshaping station \
                 dimensions (monotonic tip→butt). See the Stress tab for the result.",
            )
            .clicked()
        {
            if let Some(solved) = design
                .taper
                .solve_to_stress(design.solve_target_stress, &SolveParams::default())
            {
                design.taper = solved;
            }
        }
        if !solvable {
            ui.label(
                egui::RichText::new("(needs a line weight and a valid taper)").weak(),
            );
        }
    });
    ui.horizontal(|ui| {
        ui.label("Pieces:");
        let mut pieces = design.taper.pieces.unwrap_or(1.0);
        if ui
            .add(egui::DragValue::new(&mut pieces).range(1.0..=6.0))
            .changed()
        {
            design.taper.pieces = Some(pieces);
        }
    });

    ui.add_space(4.0);
    ui.label(egui::RichText::new("Ferrules (location 0 = none)").strong());
    ferrule_row(ui, &mut design.taper, 1);
    ferrule_row(ui, &mut design.taper, 2);
    ferrule_row(ui, &mut design.taper, 3);

    ui.add_space(8.0);
    ui.label(egui::RichText::new("Stations").strong());
    egui::ScrollArea::vertical()
        .id_salt("design_editor_scroll")
        .max_height(ui.available_height())
        .show(ui, |ui| {
            egui::Grid::new("design_editor_grid")
                .striped(true)
                .num_columns(2)
                .show(ui, |ui| {
                    for h in ["Station (in)", "Dimension (in)"] {
                        ui.label(egui::RichText::new(h).strong());
                    }
                    ui.end_row();
                    // Clamp each station between its neighbors so an edit can't
                    // reorder the profile — `Taper::profile` zips stations and
                    // dimensions in stored order, so out-of-order stations
                    // would silently corrupt every derived view (stress, mill,
                    // delta, guide spacing) via `interpolate`.
                    let n = design.taper.stations.len();
                    for i in 0..n {
                        let lo = if i == 0 {
                            f64::NEG_INFINITY
                        } else {
                            design.taper.stations[i - 1]
                        };
                        let hi = if i + 1 >= n {
                            f64::INFINITY
                        } else {
                            design.taper.stations[i + 1]
                        };
                        ui.add(
                            egui::DragValue::new(&mut design.taper.stations[i])
                                .speed(0.5)
                                .fixed_decimals(2)
                                .range(lo..=hi),
                        );
                        ui.add(
                            egui::DragValue::new(&mut design.taper.dimensions[i])
                                .speed(0.001)
                                .fixed_decimals(4)
                                .range(0.0..=f64::INFINITY),
                        );
                        ui.end_row();
                    }
                });
        });
}

/// One editable ferrule slot: location, size, and a button to carve out an
/// explicit profile point there via `Taper::insert_station`. Reads/writes the
/// taper's fields by value around the UI closure (rather than holding field
/// borrows) so `insert_station`'s `&mut self` can still be called at the end.
fn ferrule_row(ui: &mut egui::Ui, taper: &mut Taper, index: usize) {
    let (mut loc_val, mut size_val) = match index {
        1 => (
            taper.ferrule1_loc.unwrap_or(0.0),
            taper.ferrule1_size.clone().unwrap_or_default(),
        ),
        2 => (
            taper.ferrule2_loc.unwrap_or(0.0),
            taper.ferrule2_size.clone().unwrap_or_default(),
        ),
        _ => (
            taper.ferrule3_loc.unwrap_or(0.0),
            taper.ferrule3_size.clone().unwrap_or_default(),
        ),
    };

    let (mut loc_changed, mut size_changed, mut insert_clicked) = (false, false, false);
    ui.horizontal(|ui| {
        ui.label(format!("Ferrule {index}:"));
        loc_changed = ui
            .add(
                egui::DragValue::new(&mut loc_val)
                    .speed(0.5)
                    .fixed_decimals(2),
            )
            .changed();
        size_changed = ui.text_edit_singleline(&mut size_val).changed();
        insert_clicked = loc_val != 0.0 && ui.button("Insert station here").clicked();
    });

    if loc_changed {
        match index {
            1 => taper.ferrule1_loc = Some(loc_val),
            2 => taper.ferrule2_loc = Some(loc_val),
            _ => taper.ferrule3_loc = Some(loc_val),
        }
    }
    if size_changed {
        match index {
            1 => taper.ferrule1_size = Some(size_val),
            2 => taper.ferrule2_size = Some(size_val),
            _ => taper.ferrule3_size = Some(size_val),
        }
    }
    if insert_clicked {
        taper.insert_station(loc_val);
    }
}

/// Distinct, sorted values from an iterator of f64.
fn distinct(iter: impl Iterator<Item = f64>) -> Vec<f64> {
    let mut v: Vec<f64> = iter.collect();
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v.dedup();
    v
}

/// Colored action-class chip: fast (warm) → full-flex (cool).
fn action_colored(class: ActionClass) -> egui::RichText {
    let color = match class {
        ActionClass::Fast => egui::Color32::from_rgb(0xE0, 0x6C, 0x3B),
        ActionClass::Medium => egui::Color32::from_rgb(0xC9, 0xA2, 0x27),
        ActionClass::Full => egui::Color32::from_rgb(0x3B, 0x8C, 0xC0),
    };
    egui::RichText::new(class.label()).color(color).strong()
}

/// The KB's top action tags for a taper (maker/model), e.g.
/// "parabolic·26, progressive·1 (Payne Parabolic)", or a dash if none.
fn kb_action_summary(kb: &CastingKb, taper: &Taper) -> String {
    let Some((label, casting)) = kb.for_taper(taper) else {
        return "—".into();
    };
    if casting.action_counts.is_empty() {
        return "—".into();
    }
    let mut tags: Vec<(&String, &u64)> = casting.action_counts.iter().collect();
    tags.sort_by(|a, b| b.1.cmp(a.1));
    let top: Vec<String> = tags
        .iter()
        .take(3)
        .map(|(k, c)| format!("{k}·{c}"))
        .collect();
    format!("{} ({})", top.join(", "), label)
}

fn fmt_len(inches: Option<f64>) -> String {
    match inches {
        Some(i) => {
            let ft = (i / 12.0).floor() as i64;
            let rem = i - (ft as f64) * 12.0;
            format!("{}' {:.0}\"", ft, rem)
        }
        None => "—".into(),
    }
}

/// Format inches as a 64ths-of-an-inch fraction, e.g. 0.208 -> "13.3/64".
fn format_64ths(inches: f64) -> String {
    format!("{:.1}/64", inches * 64.0)
}

/// A filesystem/URL-safe stem for an export filename, derived from the
/// taper's name (or a fallback for unnamed tapers).
fn export_filename_stem(taper: &Taper) -> String {
    let name = taper.name.as_deref().unwrap_or("taper");
    let stem: String = name
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { '_' })
        .collect();
    if stem.is_empty() {
        "taper".to_string()
    } else {
        stem
    }
}

/// Saves `contents` to disk via a native save-file dialog. Silently does
/// nothing if the user cancels the dialog.
#[cfg(not(target_arch = "wasm32"))]
fn save_export(filename: &str, contents: &str) {
    if let Some(path) = rfd::FileDialog::new().set_file_name(filename).save_file() {
        if let Err(e) = std::fs::write(&path, contents) {
            eprintln!("failed to write {path:?}: {e}");
        }
    }
}

/// Triggers a browser download of `contents` via a Blob + temporary anchor
/// click, the standard way to save a file client-side with no backend.
#[cfg(target_arch = "wasm32")]
fn save_export(filename: &str, contents: &str) {
    use eframe::wasm_bindgen::{JsCast, JsValue};
    use web_sys::{Blob, BlobPropertyBag, HtmlAnchorElement, Url};

    let parts = js_sys::Array::new();
    parts.push(&JsValue::from_str(contents));
    let opts = BlobPropertyBag::new();
    opts.set_type("text/plain");
    let Ok(blob) = Blob::new_with_str_sequence_and_options(&parts, &opts) else {
        return;
    };
    let Ok(url) = Url::create_object_url_with_blob(&blob) else {
        return;
    };
    if let Some(document) = web_sys::window().and_then(|w| w.document()) {
        if let Ok(el) = document.create_element("a") {
            if let Ok(anchor) = el.dyn_into::<HtmlAnchorElement>() {
                anchor.set_href(&url);
                anchor.set_download(filename);
                anchor.click();
            }
        }
    }
    let _ = Url::revoke_object_url(&url);
}

/// Export buttons for a taper (library rod or design-mode edit), shared by
/// both the browse detail view and the design panel.
fn export_buttons(ui: &mut egui::Ui, taper: &Taper) {
    let stem = export_filename_stem(taper);
    ui.horizontal(|ui| {
        if ui.button("Export CSV").clicked() {
            save_export(&format!("{stem}.csv"), &taper.to_csv());
        }
        if ui.button("Export station file").clicked() {
            save_export(&format!("{stem}_stations.txt"), &taper.to_station_file());
        }
    });
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Left panel: filters + list.
        egui::SidePanel::left("list")
            .resizable(true)
            .default_width(360.0)
            .show(ctx, |ui| {
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.add(egui::Label::new(wordmark(26.0)).selectable(false));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.hyperlink_to(
                            egui::RichText::new(format!("v{}", env!("CARGO_PKG_VERSION")))
                                .monospace()
                                .small()
                                .color(palette::STEEL),
                            CHANGELOG_URL,
                        );
                    });
                });
                ui.label(
                    egui::RichText::new("Bamboo rod taper explorer")
                        .small()
                        .color(palette::MUTED),
                );
                ui.add_space(8.0);
                ui.separator();
                ui.add_space(2.0);

                ui.horizontal(|ui| {
                    ui.label("Search");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.search)
                            .hint_text("name…")
                            .desired_width(f32::INFINITY),
                    );
                });

                egui::ComboBox::from_label("Type")
                    .selected_text(if self.type_filter.is_empty() {
                        "All".to_string()
                    } else {
                        self.type_filter.clone()
                    })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.type_filter, String::new(), "All");
                        for t in &self.rod_types {
                            ui.selectable_value(&mut self.type_filter, t.clone(), t);
                        }
                    });

                egui::ComboBox::from_label("Source")
                    .selected_text(if self.source_filter.is_empty() {
                        "All".to_string()
                    } else {
                        self.source_filter.clone()
                    })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.source_filter, String::new(), "All");
                        for s in &self.sources {
                            ui.selectable_value(&mut self.source_filter, s.clone(), s);
                        }
                    });

                ui.horizontal(|ui| {
                    combo_opt(
                        ui,
                        "Line wt",
                        &mut self.line_weight_filter,
                        &self.line_weights,
                    );
                    combo_opt(ui, "Pieces", &mut self.pieces_filter, &self.piece_counts);
                });

                ui.separator();

                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(
                            self.selected.len() == 1,
                            egui::Button::new("New design from selection"),
                        )
                        .clicked()
                    {
                        self.design = Some(DesignState::new(&self.lib.models[self.selected[0]]));
                    }
                    // Seed preset for the decided first spey design target
                    // (docs/SPEY_DESIGN.md): an 11' 5/6 4-piece switch spey.
                    if let Some(seed) = self
                        .lib
                        .models
                        .iter()
                        .find(|m| m.name.as_deref() == Some("Zeitner T.M. 61105/6-4 Switch Spey"))
                    {
                        if ui.button("New: 11' 5/6 spey seed").clicked() {
                            self.design = Some(DesignState::new(seed));
                        }
                    }
                });

                // Stage D: design a taper from a spec. Picks the closest
                // library seed, adapts it, and opens it in design mode.
                egui::CollapsingHeader::new("Design assistant")
                    .default_open(false)
                    .show(ui, |ui| {
                        // Free-text intent: an offline parser (roddna-core) fills
                        // the form below and runs the design in one step. No
                        // network — works the same native and on the web build.
                        ui.label(
                            egui::RichText::new("Describe the rod you want")
                                .color(palette::MUTED),
                        );
                        ui.add(
                            egui::TextEdit::multiline(&mut self.assist_text)
                                .desired_rows(2)
                                .desired_width(f32::INFINITY)
                                .hint_text(
                                    "e.g. a trout spey for dries and wets, not streamers",
                                ),
                        );
                        if ui.button("Generate from description").clicked() {
                            self.generate_from_text();
                        }
                        if let Some(msg) = &self.assist_msg {
                            ui.add_space(2.0);
                            ui.label(egui::RichText::new(msg).small().color(palette::STEEL));
                        }
                        ui.add_space(4.0);
                        ui.separator();
                        ui.label(
                            egui::RichText::new("…or set it by hand").color(palette::MUTED),
                        );
                        egui::Grid::new("assist_grid").num_columns(2).show(ui, |ui| {
                            ui.label("Line wt:");
                            ui.add(
                                egui::DragValue::new(&mut self.assist_line_weight)
                                    .range(1.0..=14.0),
                            );
                            ui.end_row();
                            ui.label("Length:");
                            ui.horizontal(|ui| {
                                ui.add(
                                    egui::DragValue::new(&mut self.assist_len_ft)
                                        .range(5.0..=15.0),
                                );
                                ui.label("ft");
                                ui.add(
                                    egui::DragValue::new(&mut self.assist_len_in)
                                        .range(0.0..=11.5),
                                );
                                ui.label("in");
                            });
                            ui.end_row();
                            ui.label("Pieces:");
                            ui.add(egui::DragValue::new(&mut self.assist_pieces).range(1.0..=6.0));
                            ui.end_row();
                            ui.label("Action:");
                            egui::ComboBox::from_id_salt("assist_action")
                                .selected_text(self.assist_action.label())
                                .show_ui(ui, |ui| {
                                    for a in
                                        [ActionClass::Fast, ActionClass::Medium, ActionClass::Full]
                                    {
                                        ui.selectable_value(&mut self.assist_action, a, a.label());
                                    }
                                });
                            ui.end_row();
                        });
                        if ui.button("Design →").clicked() {
                            let req = DesignRequest {
                                line_weight: self.assist_line_weight,
                                length_in: self.assist_len_ft * 12.0 + self.assist_len_in,
                                pieces: self.assist_pieces,
                                action: self.assist_action,
                            };
                            let seed = self.assist_seed.clone();
                            if let Some(result) =
                                self.lib
                                    .design_filtered(&req, seed.as_deref(), &self.modal_params)
                            {
                                let mut ds = DesignState::new(&result.taper);
                                ds.seed_name = result.seed_name;
                                ds.rationale = Some(result.rationale);
                                self.design = Some(ds);
                            }
                        }
                    });

                ui.separator();

                let indices: Vec<usize> = self
                    .lib
                    .models
                    .iter()
                    .enumerate()
                    .filter(|(_, t)| self.matches(t))
                    .map(|(i, _)| i)
                    .collect();

                ui.add_space(2.0);
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(format!(
                            "{} of {} rods",
                            indices.len(),
                            self.lib.models.len()
                        ))
                        .monospace()
                        .small()
                        .color(palette::MUTED),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if !self.selected.is_empty() {
                            if ui.small_button("Clear").clicked() {
                                self.selected.clear();
                            }
                            ui.label(
                                egui::RichText::new(format!("{} selected", self.selected.len()))
                                    .small()
                                    .color(palette::HONEY),
                            );
                        }
                    });
                });
                ui.add_space(2.0);

                egui::ScrollArea::vertical().show(ui, |ui| {
                    for i in indices {
                        let name = self.lib.models[i]
                            .name
                            .clone()
                            .unwrap_or_else(|| format!("model {i}"));
                        let selected = self.selected.contains(&i);
                        if ui.selectable_label(selected, name).clicked() {
                            self.toggle(i);
                        }
                    }
                });
            });

        // Central panel: comparison table + overlaid taper plot.
        egui::CentralPanel::default().show(ctx, |ui| {
            if self.design.is_some() {
                self.design_panel(ui);
                return;
            }

            if self.selected.is_empty() {
                ui.centered_and_justified(|ui| {
                    ui.vertical_centered(|ui| {
                        ui.add(egui::Label::new(wordmark(40.0)).selectable(false));
                        ui.add_space(10.0);
                        ui.label(
                            egui::RichText::new("Pick a taper to see its profile.")
                                .size(15.0)
                                .color(palette::INK),
                        );
                        ui.label(
                            egui::RichText::new("Select several to overlay and compare.")
                                .size(15.0)
                                .color(palette::MUTED),
                        );
                    });
                });
                return;
            }

            ui.heading(if self.selected.len() == 1 {
                "Taper".to_string()
            } else {
                format!("Comparing {} tapers", self.selected.len())
            });

            // Compact spec table for the current selection.
            egui::Grid::new("specs")
                .striped(true)
                .num_columns(6)
                .show(ui, |ui| {
                    for h in ["Rod", "Type", "Const", "Length", "Line", "Pieces"] {
                        ui.label(egui::RichText::new(h).strong());
                    }
                    ui.end_row();
                    for &i in &self.selected {
                        let t = &self.lib.models[i];
                        ui.label(t.name.as_deref().unwrap_or("(unnamed)"));
                        ui.label(t.rod_type.as_deref().unwrap_or("—"));
                        ui.label(t.const_type.as_deref().unwrap_or("—"));
                        ui.label(fmt_len(t.length));
                        ui.label(opt_num(t.line_weight));
                        ui.label(opt_num(t.pieces));
                        ui.end_row();
                    }
                });

            ui.separator();

            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.view, PanelView::Chart, "Chart");
                ui.selectable_value(&mut self.view, PanelView::Rod, "Rod");
                ui.selectable_value(&mut self.view, PanelView::StationData, "Station Data");
                ui.selectable_value(&mut self.view, PanelView::MillSettings, "Mill Settings");
                ui.selectable_value(&mut self.view, PanelView::DeltaChart, "Dimension Changes");
                ui.selectable_value(&mut self.view, PanelView::Stress, "Stress");
                ui.selectable_value(&mut self.view, PanelView::Modal, "Modal");
                ui.selectable_value(&mut self.view, PanelView::Deflection, "Deflection");
                ui.selectable_value(&mut self.view, PanelView::Action, "Action");
                ui.selectable_value(&mut self.view, PanelView::PlaningForm, "Planing Form");
                ui.selectable_value(&mut self.view, PanelView::GuideSpacing, "Guide Spacing");
                ui.selectable_value(&mut self.view, PanelView::AnvilLayout, "Anvil Layout");
            });
            ui.add_space(4.0);

            match self.view {
                PanelView::Chart => {
                    // Overlaid taper profiles. egui_plot auto-assigns a stable
                    // color per named line, and the legend lets you toggle
                    // individual rods.
                    Plot::new("taper")
                        .legend(Legend::default())
                        .x_axis_label("Station (in from tip)")
                        .y_axis_label("Flat-to-flat (in)")
                        .height(ui.available_height() * 0.7)
                        .show(ui, |plot_ui| {
                            for &i in &self.selected {
                                let t = &self.lib.models[i];
                                let name = t.name.clone().unwrap_or_else(|| format!("model {i}"));
                                let points: PlotPoints = t.profile().into_iter().collect();
                                plot_ui.line(Line::new(points).name(name).width(2.0));
                            }
                        });
                }
                PanelView::Rod => {
                    let rods: Vec<&Taper> =
                        self.selected.iter().map(|&i| &self.lib.models[i]).collect();
                    rod_view(ui, &rods, &mut self.rod_thickness);
                }
                PanelView::StationData => {
                    if self.selected.len() != 1 {
                        ui.label("Select exactly one rod to view its station data.");
                    } else {
                        let t = &self.lib.models[self.selected[0]];
                        egui::ScrollArea::vertical()
                            .id_salt("station_data_scroll")
                            .max_height(ui.available_height() * 0.7)
                            .show(ui, |ui| {
                                egui::Grid::new("station_data")
                                    .striped(true)
                                    .num_columns(2)
                                    .show(ui, |ui| {
                                        for h in ["Station (in)", "Dimension (in)"] {
                                            ui.label(egui::RichText::new(h).strong());
                                        }
                                        ui.end_row();
                                        for [station, dimension] in t.profile() {
                                            ui.label(format!("{station:.2}"));
                                            ui.label(format!("{dimension:.4}"));
                                            ui.end_row();
                                        }
                                    });
                            });
                    }
                }
                PanelView::MillSettings => {
                    if self.selected.len() != 1 {
                        ui.label("Select exactly one rod to view Morgan Hand Mill settings.");
                    } else {
                        let t = &self.lib.models[self.selected[0]];
                        let multi_piece = t.pieces.unwrap_or(1.0) > 1.0;
                        ui.horizontal(|ui| {
                            ui.label("Rough oversize:");
                            ui.add(
                                egui::DragValue::new(&mut self.rough_oversize)
                                    .speed(0.001)
                                    .fixed_decimals(3),
                            );
                            ui.label("Finish oversize:");
                            ui.add(
                                egui::DragValue::new(&mut self.finish_oversize)
                                    .speed(0.001)
                                    .fixed_decimals(3),
                            );
                            if multi_piece {
                                ui.checkbox(&mut self.split_by_piece, "Split by piece");
                            }
                        });
                        ui.add_space(4.0);
                        egui::ScrollArea::vertical()
                            .id_salt("mill_settings_scroll")
                            .max_height(ui.available_height() * 0.7)
                            .show(ui, |ui| {
                                if multi_piece && self.split_by_piece {
                                    for (k, section) in t
                                        .mill_sections(self.rough_oversize, self.finish_oversize)
                                        .into_iter()
                                        .enumerate()
                                    {
                                        let mut heading = section.label.clone();
                                        if section.approximate {
                                            heading.push_str(
                                                " (approx. split — no ferrule location on record)",
                                            );
                                        }
                                        ui.label(egui::RichText::new(heading).strong());
                                        mill_settings_grid(
                                            ui,
                                            &format!("mill_{k}"),
                                            &section.settings,
                                        );
                                        ui.add_space(8.0);
                                    }
                                } else {
                                    mill_settings_grid(
                                        ui,
                                        "mill_settings",
                                        &t.mill_settings(self.rough_oversize, self.finish_oversize),
                                    );
                                }
                            });
                    }
                }
                PanelView::DeltaChart => {
                    if self.selected.len() != 1 {
                        ui.label(
                            "Select exactly one rod to view station-to-station dimension changes.",
                        );
                    } else {
                        let t = &self.lib.models[self.selected[0]];
                        let deltas = t.dimension_deltas();
                        let bars: Vec<Bar> = deltas
                            .iter()
                            .map(|d| Bar::new(d.station, d.delta).name(format!("{:.2}\"", d.station)))
                            .collect();
                        let line_points: PlotPoints =
                            deltas.iter().map(|d| [d.station, d.delta]).collect();
                        let ferrule_locations: Vec<f64> =
                            t.ferrules().iter().map(|f| f.location).collect();
                        Plot::new("delta")
                            .legend(Legend::default())
                            .x_axis_label("Station (in from tip)")
                            .y_axis_label("Dimension change (in)")
                            .height(ui.available_height() * 0.7)
                            .show(ui, |plot_ui| {
                                plot_ui.bar_chart(BarChart::new(bars).name("Δ dimension").width(4.0));
                                plot_ui.line(Line::new(line_points).name("Δ dimension"));
                                for d in &deltas {
                                    plot_ui.text(Text::new(
                                        PlotPoint::new(d.station, d.delta),
                                        format!("{:.3}", d.delta),
                                    ));
                                }
                                for loc in ferrule_locations {
                                    plot_ui.vline(
                                        VLine::new(loc)
                                            .name("Ferrule")
                                            .color(egui::Color32::from_rgb(200, 80, 80)),
                                    );
                                }
                            });
                    }
                }
                PanelView::Stress => {
                    // Overlaid Garrison stress curves, same idiom as the
                    // Chart tab. Rods without a usable line weight or profile
                    // contribute no line — flag them explicitly so an empty
                    // plot doesn't look broken.
                    let missing: Vec<&str> = self
                        .selected
                        .iter()
                        .map(|&i| &self.lib.models[i])
                        .filter(|t| t.stress_curve().is_empty())
                        .map(|t| t.name.as_deref().unwrap_or("(unnamed)"))
                        .collect();
                    if !missing.is_empty() {
                        ui.label(
                            egui::RichText::new(format!(
                                "No stress curve for: {} — the source gives no usable line weight \
                                 (1–13) or taper, and those can't be assumed.",
                                missing.join(", ")
                            ))
                            .weak(),
                        );
                        ui.add_space(4.0);
                    }
                    assumption_notes(
                        ui,
                        self.selected
                            .iter()
                            .map(|&i| &self.lib.models[i])
                            .filter(|t| !t.stress_curve().is_empty()),
                        true,
                    );
                    Plot::new("stress")
                        .legend(Legend::default())
                        .x_axis_label("Station (in from tip)")
                        .y_axis_label("Stress (oz/in²)")
                        .height(ui.available_height() * 0.7)
                        .show(ui, |plot_ui| {
                            for &i in &self.selected {
                                let t = &self.lib.models[i];
                                let curve = t.stress_curve();
                                if curve.is_empty() {
                                    continue;
                                }
                                let name = t.name.clone().unwrap_or_else(|| format!("model {i}"));
                                let points: PlotPoints = curve.into_iter().collect();
                                plot_ui.line(Line::new(points).name(name));
                            }
                        });
                }
                PanelView::Modal => {
                    // A2 dynamic/modal analysis: fundamental bending frequency
                    // (fast vs. slow action) and the equivalent tip mass/
                    // stiffness, one row per selected rod. Young's modulus is
                    // shared across rods (bamboo varies, but comparisons only
                    // make sense at a common E); density comes from each rod.
                    ui.horizontal(|ui| {
                        ui.label("Young's modulus (psi):");
                        ui.add(
                            egui::DragValue::new(&mut self.modal_params.youngs_modulus_psi)
                                .speed(1.0e4)
                                .range(5.0e5..=6.0e6),
                        );
                        ui.label(
                            egui::RichText::new(
                                "split-cane is ~2–4M psi along the fiber; comparisons assume \
                                 a common modulus",
                            )
                            .weak(),
                        );
                    });
                    ui.add_space(4.0);
                    if self.selected.is_empty() {
                        ui.label("Select one or more rods to compare their modal action.");
                    } else {
                        egui::ScrollArea::vertical()
                            .id_salt("modal_scroll")
                            .max_height(ui.available_height() * 0.7)
                            .show(ui, |ui| {
                                egui::Grid::new("modal")
                                    .striped(true)
                                    .num_columns(5)
                                    .show(ui, |ui| {
                                        for h in [
                                            "Rod",
                                            "Frequency (Hz)",
                                            "Period (ms)",
                                            "Eff. tip mass (oz)",
                                            "Tip stiffness (lb/in)",
                                        ] {
                                            ui.label(egui::RichText::new(h).strong());
                                        }
                                        ui.end_row();
                                        for &i in &self.selected {
                                            let t = &self.lib.models[i];
                                            let name = t
                                                .name
                                                .clone()
                                                .unwrap_or_else(|| format!("model {i}"));
                                            match t.modal_analysis(&self.modal_params) {
                                                Some(m) => {
                                                    ui.label(name);
                                                    ui.label(format!("{:.2}", m.frequency_hz));
                                                    ui.label(format!("{:.1}", m.period_ms));
                                                    ui.label(format!("{:.3}", m.effective_mass_oz));
                                                    ui.label(format!(
                                                        "{:.3}",
                                                        m.effective_stiffness_lb_in
                                                    ));
                                                }
                                                None => {
                                                    ui.label(name);
                                                    ui.label(
                                                        egui::RichText::new("no taper geometry")
                                                            .weak(),
                                                    );
                                                    ui.label("");
                                                    ui.label("");
                                                    ui.label("");
                                                }
                                            }
                                            ui.end_row();
                                        }
                                    });
                            });
                        ui.add_space(6.0);
                        ui.label(
                            egui::RichText::new(
                                "Euler–Bernoulli cantilever, Rayleigh estimate of the first \
                                 bending mode (see docs/DESIGN_ENGINE.md, stage A2). Higher \
                                 frequency = faster action / quicker recovery. Estimate for \
                                 ranking tapers, not a full FE modal solve.",
                            )
                            .weak(),
                        );
                    }
                }
                PanelView::Deflection => {
                    // A2b casting-deflection: the bent-rod shape under load.
                    // Plot each selected rod's deflected profile (butt at the
                    // origin, tip curling up); equal aspect so it reads as a
                    // real rod, not a stretched graph.
                    ui.horizontal(|ui| {
                        ui.label("Young's modulus (psi):");
                        ui.add(
                            egui::DragValue::new(
                                &mut self.deflection_params.youngs_modulus_psi,
                            )
                            .speed(1.0e4)
                            .range(5.0e5..=6.0e6),
                        );
                        ui.separator();
                        ui.label("Load ×:");
                        ui.add(
                            egui::DragValue::new(&mut self.deflection_params.impact_factor)
                                .speed(0.05)
                                .range(0.25..=5.0),
                        );
                        ui.label(
                            egui::RichText::new(
                                "1.0 = static hold; higher = harder, dynamically loaded cast",
                            )
                            .weak(),
                        );
                    });
                    ui.add_space(4.0);
                    let missing: Vec<&str> = self
                        .selected
                        .iter()
                        .map(|&i| &self.lib.models[i])
                        .filter(|t| t.casting_deflection(&self.deflection_params).is_empty())
                        .map(|t| t.name.as_deref().unwrap_or("(unnamed)"))
                        .collect();
                    if !missing.is_empty() {
                        ui.label(
                            egui::RichText::new(format!(
                                "No deflection for: {} — the source gives no usable line weight \
                                 (1–13) or taper, and those can't be assumed.",
                                missing.join(", ")
                            ))
                            .weak(),
                        );
                        ui.add_space(4.0);
                    }
                    // Load × above replaces the impact factor here.
                    assumption_notes(
                        ui,
                        self.selected.iter().map(|&i| &self.lib.models[i]).filter(|t| {
                            !t.casting_deflection(&self.deflection_params).is_empty()
                        }),
                        false,
                    );
                    Plot::new("deflection")
                        .legend(Legend::default())
                        .x_axis_label("Along rod (in from butt)")
                        .y_axis_label("Deflection (in)")
                        .data_aspect(1.0)
                        .height(ui.available_height() * 0.7)
                        .show(ui, |plot_ui| {
                            for &i in &self.selected {
                                let t = &self.lib.models[i];
                                let stations = t.casting_deflection(&self.deflection_params);
                                if stations.is_empty() {
                                    continue;
                                }
                                let name =
                                    t.name.clone().unwrap_or_else(|| format!("model {i}"));
                                // Butt (origin) first, then out to the tip.
                                let mut pts: Vec<[f64; 2]> = vec![[0.0, 0.0]];
                                pts.extend(
                                    stations
                                        .iter()
                                        .rev()
                                        .map(|s| [s.horizontal_in, s.vertical_in]),
                                );
                                let points: PlotPoints = pts.into_iter().collect();
                                plot_ui.line(Line::new(points).name(name));
                            }
                        });
                    ui.add_space(6.0);
                    ui.label(
                        egui::RichText::new(
                            "Static Euler–Bernoulli deflected shape: curvature M/(EI) from the \
                             casting-load model, integrated butt→tip (see docs/DESIGN_ENGINE.md, \
                             A2b). A design/ranking estimate, not an FE solve.",
                        )
                        .weak(),
                    );
                }
                PanelView::Action => {
                    // Stage C: physics-derived action class (from where the
                    // stress curve peaks) with the KB's crowd feedback beside
                    // it for corroboration — not as ground truth.
                    if self.selected.is_empty() {
                        ui.label("Select one or more rods to classify their action.");
                    } else {
                        assumption_notes(
                            ui,
                            self.selected
                                .iter()
                                .map(|&i| &self.lib.models[i])
                                .filter(|t| t.action_profile(&self.modal_params).is_some()),
                            true,
                        );
                        egui::ScrollArea::vertical()
                            .id_salt("action_scroll")
                            .max_height(ui.available_height() * 0.7)
                            .show(ui, |ui| {
                                egui::Grid::new("action")
                                    .striped(true)
                                    .num_columns(5)
                                    .show(ui, |ui| {
                                        for h in [
                                            "Rod",
                                            "Action (physics)",
                                            "Peak stress @",
                                            "Freq (Hz)",
                                            "KB feedback (maker/model)",
                                        ] {
                                            ui.label(egui::RichText::new(h).strong());
                                        }
                                        ui.end_row();
                                        for &i in &self.selected {
                                            let t = &self.lib.models[i];
                                            let name = t
                                                .name
                                                .clone()
                                                .unwrap_or_else(|| format!("model {i}"));
                                            match t.action_profile(&self.modal_params) {
                                                Some(ap) => {
                                                    ui.label(name);
                                                    ui.label(action_colored(ap.class));
                                                    ui.label(format!(
                                                        "{:.0}\" ({:.0}% from tip)",
                                                        ap.peak_station_in,
                                                        ap.peak_fraction * 100.0
                                                    ));
                                                    ui.label(
                                                        ap.frequency_hz
                                                            .map(|f| format!("{f:.2}"))
                                                            .unwrap_or_else(|| "—".into()),
                                                    );
                                                    ui.label(kb_action_summary(&self.kb, t));
                                                }
                                                None => {
                                                    ui.label(name);
                                                    ui.label(
                                                        egui::RichText::new("no stress inputs")
                                                            .weak(),
                                                    );
                                                    ui.label("");
                                                    ui.label("");
                                                    ui.label(kb_action_summary(&self.kb, t));
                                                }
                                            }
                                            ui.end_row();
                                        }
                                    });
                            });
                        ui.add_space(6.0);
                        ui.label(
                            egui::RichText::new(
                                "Action class is where the Garrison stress curve peaks (tip = \
                                 fast, mid/butt = full-flex), thresholds calibrated on the KB's \
                                 fast/slow split — see docs/DESIGN_ENGINE.md, stage C. KB feedback \
                                 is crowd description of the maker/model, shown for corroboration, \
                                 not as ground truth.",
                            )
                            .weak(),
                        );
                    }
                }
                PanelView::PlaningForm => {
                    if self.selected.len() != 1 {
                        ui.label("Select exactly one rod to view planing-form settings.");
                    } else {
                        let t = &self.lib.models[self.selected[0]];
                        let settings = t.planing_form_depths();
                        if settings.is_empty() {
                            ui.label(
                                egui::RichText::new(
                                    "No planing-form settings — RodDNA only supports Hex, Quad, \
                                     and Penta geometries for this report.",
                                )
                                .weak(),
                            );
                        } else {
                            egui::ScrollArea::vertical()
                                .id_salt("planing_form_scroll")
                                .max_height(ui.available_height() * 0.7)
                                .show(ui, |ui| {
                                    egui::Grid::new("planing_form")
                                        .striped(true)
                                        .num_columns(3)
                                        .show(ui, |ui| {
                                            for h in ["Station (in)", "Dimension (in)", "Form depth (in)"]
                                            {
                                                ui.label(egui::RichText::new(h).strong());
                                            }
                                            ui.end_row();
                                            for s in &settings {
                                                ui.label(format!("{:.2}", s.station));
                                                ui.label(format!("{:.4}", s.dimension));
                                                ui.label(format!("{:.4}", s.depth));
                                                ui.end_row();
                                            }
                                        });
                                });
                        }
                    }
                }
                PanelView::GuideSpacing => {
                    if self.selected.len() != 1 {
                        ui.label("Select exactly one rod to view guide spacing.");
                    } else {
                        let t = &self.lib.models[self.selected[0]];
                        ui.horizontal(|ui| {
                            ui.label("Modulus (psi):");
                            ui.add(
                                egui::DragValue::new(&mut self.guide_spacing_params.modulus_psi)
                                    .speed(50_000.0)
                                    .range(1_000_000.0..=8_000_000.0),
                            );
                            ui.label("Max sag (in):");
                            ui.add(
                                egui::DragValue::new(&mut self.guide_spacing_params.max_sag_in)
                                    .speed(0.005)
                                    .range(0.01..=1.0)
                                    .fixed_decimals(3),
                            );
                        });
                        ui.label(
                            egui::RichText::new(
                                "Static-deflection calculator (an original caneDNA tool, not a \
                                 RodDNA port — see Taper::guide_spacing's doc comment): each span \
                                 is the longest run that keeps the rod's own self-weight sag under \
                                 the limit above, so spacing grows toward the stiffer butt.",
                            )
                            .weak()
                            .small(),
                        );
                        ui.add_space(4.0);
                        let placements = t.guide_spacing(&self.guide_spacing_params);
                        if placements.is_empty() {
                            ui.label("No guide spacing — this rod has no taper profile.");
                        } else {
                            egui::ScrollArea::vertical()
                                .id_salt("guide_spacing_scroll")
                                .max_height(ui.available_height() * 0.7)
                                .show(ui, |ui| {
                                    egui::Grid::new("guide_spacing")
                                        .striped(true)
                                        .num_columns(3)
                                        .show(ui, |ui| {
                                            for h in ["Guide #", "Station (in)", "Span from previous (in)"]
                                            {
                                                ui.label(egui::RichText::new(h).strong());
                                            }
                                            ui.end_row();
                                            for (i, p) in placements.iter().enumerate() {
                                                ui.label(format!("{i}"));
                                                ui.label(format!("{:.2}", p.station));
                                                ui.label(format!("{:.2}", p.span_from_previous));
                                                ui.end_row();
                                            }
                                        });
                                });
                            if !t.guide_spacings.is_empty() {
                                ui.add_space(6.0);
                                ui.label(
                                    egui::RichText::new(format!(
                                        "This record's own stored guide spacings: {:?}",
                                        t.guide_spacings
                                    ))
                                    .weak()
                                    .small(),
                                );
                            }
                        }
                    }
                }
                PanelView::AnvilLayout => {
                    if self.selected.len() != 1 {
                        ui.label("Select exactly one rod to view its Morgan Hand Mill anvil layout.");
                    } else {
                        let t = &self.lib.models[self.selected[0]];
                        anvil_layout_view(ui, &t.mill_bed_layouts(self.rough_oversize, self.finish_oversize));
                    }
                }
            }

            // Notes + casting feedback only make sense for a single rod.
            if self.selected.len() == 1 {
                let taper = &self.lib.models[self.selected[0]];
                egui::ScrollArea::vertical()
                    .id_salt("notes_scroll")
                    .show(ui, |ui| {
                        if let Some(notes) = taper.notes.as_deref() {
                            if !notes.is_empty() {
                                ui.separator();
                                ui.label(egui::RichText::new("Notes").strong());
                                ui.label(notes);
                            }
                        }
                        self.ferrules_section(ui, taper);
                        self.casting_notes(ui, taper);
                        ui.separator();
                        export_buttons(ui, taper);
                    });
            }
        });
    }
}

fn opt_num(v: Option<f64>) -> String {
    match v {
        Some(x) if x.fract() == 0.0 => format!("{}", x as i64),
        Some(x) => format!("{x}"),
        None => "—".into(),
    }
}

/// A small pill rendering an action tag.
fn action_chip(ui: &mut egui::Ui, text: &str) {
    egui::Frame::none()
        .fill(ui.visuals().faint_bg_color)
        .rounding(6.0)
        .inner_margin(egui::Margin::symmetric(5.0, 1.0))
        .show(ui, |ui| {
            ui.label(egui::RichText::new(text).small());
        });
}

/// Render the Morgan Hand Mill anvil-layout view: which bed stations each rod
/// section registers on, the suggested A-K hold-down/mill-stop letter, and a
/// schematic of the bed. See `roddna_core::Taper::mill_bed_layouts` / `docs/MHM.md`.
fn anvil_layout_view(ui: &mut egui::Ui, layouts: &[roddna_core::MillBedLayout]) {
    ui.label(
        egui::RichText::new(
            "Morgan Hand Mill bed: 14 stations (#0 butt … #13 tip) on 5-inch centers. \
             Each section's ferrule/tiptop registers at station #12, with the strip \
             overhanging ~3 in toward the tip. The A–K letter is the hold-down / mill-stop \
             position to start at.",
        )
        .small(),
    );
    ui.label(
        egui::RichText::new(
            "The A–K letters are start / mill-stop positions at 2.5\" pitch near the tip (the \
             odd letters sit on the numbered taper stations 1–6). You screw the strip into the \
             lowest letter that gives enough anvil space: a section needing all 13 stations \
             starts at A, and shorter sections step up the letters (a 7 ft 2-piece tip ≈ D).",
        )
        .weak()
        .small(),
    );
    ui.add_space(4.0);

    if layouts.is_empty() {
        ui.label("No anvil layout — this rod has no taper profile.");
        return;
    }

    egui::Grid::new("anvil_layout_grid")
        .striped(true)
        .num_columns(6)
        .show(ui, |ui| {
            for h in [
                "Section",
                "Length (in)",
                "Stations",
                "Tiptop @",
                "Butt @",
                "Start letter",
            ] {
                ui.label(egui::RichText::new(h).strong());
            }
            ui.end_row();
            for l in layouts {
                ui.label(&l.label);
                ui.label(format!("{:.1}", l.section_length_in));
                ui.label(format!("{}", l.station_span));
                ui.label(format!("#{}", l.tiptop_station));
                if l.fits_standard_bed {
                    ui.label(format!("#{}", l.butt_station));
                } else {
                    ui.label(
                        egui::RichText::new("extension bed").color(egui::Color32::from_rgb(200, 120, 40)),
                    );
                }
                ui.label(egui::RichText::new(format!("{}", l.letter)).strong());
                ui.end_row();
            }
        });

    ui.add_space(8.0);
    anvil_bed_schematic(ui, layouts);
}

/// A horizontal schematic of the mill bed (#0 butt on the left → #13 tip on the
/// right) with each section drawn as a band from its butt station to the tiptop
/// station (#12), plus its ~3 in overhang toward #13 and its start letter.
fn anvil_bed_schematic(ui: &mut egui::Ui, layouts: &[roddna_core::MillBedLayout]) {
    let tiptop = 12.0_f64;
    let tip_end = 13.0_f64;
    let n = layouts.len().max(1);
    Plot::new("anvil_bed_schematic")
        .height(28.0 * n as f32 + 40.0)
        .show_axes([false, false])
        .show_grid(false)
        .allow_drag(false)
        .allow_zoom(false)
        .allow_scroll(false)
        .show_x(false)
        .show_y(false)
        .include_x(-1.0)
        .include_x(14.0)
        .include_y(-0.5)
        .include_y(n as f64)
        .show(ui, |plot_ui| {
            // Station gridlines #0..#13 with numeric labels along the top.
            for s in 0..=13 {
                plot_ui.vline(VLine::new(s as f64).color(egui::Color32::from_gray(80)).width(0.5));
                plot_ui.text(
                    Text::new(
                        egui_plot::PlotPoint::new(s as f64, n as f64 - 0.35),
                        format!("#{s}"),
                    )
                    .color(egui::Color32::from_gray(140)),
                );
            }
            // A-K start / mill-stop letters at 2.5" pitch near the tip (A at #13),
            // drawn along the bottom; letters used by a section are highlighted.
            for i in 0..11u8 {
                let letter = (b'A' + i) as char;
                let x = 13.0 - i as f64 * 0.5; // 2.5" pitch = half a 5" station
                let hot = layouts.iter().any(|l| l.letter == letter);
                plot_ui.text(
                    Text::new(
                        egui_plot::PlotPoint::new(x, -0.3),
                        letter.to_string(),
                    )
                    .color(if hot {
                        egui::Color32::from_rgb(70, 140, 220)
                    } else {
                        egui::Color32::from_gray(130)
                    }),
                );
            }
            for (i, l) in layouts.iter().enumerate() {
                let y = (n - 1 - i) as f64; // Tip section on top
                let butt_x = if l.fits_standard_bed { l.butt_station as f64 } else { 0.0 };
                let color = if l.fits_standard_bed {
                    egui::Color32::from_rgb(70, 140, 220)
                } else {
                    egui::Color32::from_rgb(200, 120, 40)
                };
                // The taper band from butt station to the tiptop (#12).
                plot_ui.line(
                    Line::new(PlotPoints::from(vec![[butt_x, y], [tiptop, y]]))
                        .color(color)
                        .width(6.0),
                );
                // The ~3 in overhang from #12 toward the tip end (#13), thinner.
                plot_ui.line(
                    Line::new(PlotPoints::from(vec![[tiptop, y], [tip_end, y]]))
                        .color(color.gamma_multiply(0.5))
                        .width(2.5),
                );
                // Section label + start letter at the butt end.
                plot_ui.text(
                    Text::new(
                        egui_plot::PlotPoint::new(butt_x, y + 0.28),
                        format!("{} · start {}", l.label, l.letter),
                    )
                    .anchor(egui::Align2::LEFT_CENTER)
                    .color(color),
                );
            }
        });
    ui.label(
        egui::RichText::new("Blue = fits the standard bed · orange = needs the extension bed. Left = butt (#0), right = tip (#13).")
            .weak()
            .small(),
    );
}

/// Render one Morgan Hand Mill settings table.
fn mill_settings_grid(ui: &mut egui::Ui, grid_id: &str, settings: &[roddna_core::MillSetting]) {
    egui::Grid::new(grid_id)
        .striped(true)
        .num_columns(8)
        .show(ui, |ui| {
            for h in [
                "Station",
                "Anvil #",
                "Dimension",
                "Strip Depth",
                "Rough Oversize",
                "Finish Oversize",
                "Finish+Enamel",
                "Total Increase",
            ] {
                ui.label(egui::RichText::new(h).strong());
            }
            ui.end_row();
            for m in settings {
                ui.label(format!("{:.2}", m.station));
                ui.label(format!("#{}", m.anvil_number));
                ui.label(format!("{:.4}", m.dimension));
                ui.label(format!("{:.4}", m.strip_depth));
                ui.label(format!("{:.4}", m.rough_oversize));
                ui.label(format!("{:.4}", m.finish_oversize));
                ui.label(format!("{:.4}", m.finish_enamel));
                ui.label(format!("{:.4}", m.total_increase));
                ui.end_row();
            }
        });
}

/// A combo box over an Option<f64> filter with an "Any" entry.
fn combo_opt(ui: &mut egui::Ui, label: &str, sel: &mut Option<f64>, values: &[f64]) {
    let text = match sel {
        Some(v) => opt_num(Some(*v)),
        None => "Any".to_string(),
    };
    egui::ComboBox::from_label(label)
        .selected_text(text)
        .show_ui(ui, |ui| {
            ui.selectable_value(sel, None, "Any");
            for &v in values {
                ui.selectable_value(sel, Some(v), opt_num(Some(v)));
            }
        });
}
