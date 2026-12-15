#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod packing;

use std::collections::{HashMap, hash_map::Entry};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

use eframe::egui;
use image::{DynamicImage, ImageReader};
use packing::{Layout, PackingConfig, plan_layout, should_rotate_photo};

const MAX_PAGE_PIXELS: u64 = 100_000_000;

#[derive(Clone)]
struct Photo {
    path: PathBuf,
    name: String,
    width: u32,
    height: u32,
    copies: u32,
}

struct PhotoMosaicApp {
    photos: Vec<Photo>,
    page_width_mm: f64,
    page_height_mm: f64,
    photo_width_mm: f64,
    photo_height_mm: f64,
    margin_mm: f64,
    gap_mm: f64,
    dpi: u32,
    quality: u8,
    rotate: bool,
    layout: Option<Layout>,
    notice: String,
    worker: Option<Receiver<WorkerMessage>>,
    progress: Option<(f32, String)>,
}

enum WorkerMessage {
    Progress(f32, String),
    Imported(Vec<Photo>, String),
    Arranged(Result<Layout, String>),
    Exported(Result<String, String>),
}

impl Default for PhotoMosaicApp {
    fn default() -> Self {
        Self {
            photos: Vec::new(),
            page_width_mm: 210.0,
            page_height_mm: 297.0,
            photo_width_mm: 50.0,
            photo_height_mm: 50.0,
            margin_mm: 5.0,
            gap_mm: 3.0,
            dpi: 300,
            quality: 95,
            rotate: true,
            layout: None,
            notice: "Add photos to get started.".to_owned(),
            worker: None,
            progress: None,
        }
    }
}

impl PhotoMosaicApp {
    fn start_import(&mut self, paths: Vec<PathBuf>, ctx: &egui::Context) {
        let existing: Vec<PathBuf> = self.photos.iter().map(|photo| photo.path.clone()).collect();
        self.start_worker("Importing photos...", ctx, move |sender| {
            let total = paths.len().max(1);
            let mut photos = Vec::new();
            let mut notice = String::new();
            for (index, path) in paths.into_iter().enumerate() {
                let Some(extension) = path.extension().and_then(|value| value.to_str()) else {
                    continue;
                };
                if !["jpg", "jpeg", "png", "webp", "tif", "tiff"]
                    .iter()
                    .any(|supported| extension.eq_ignore_ascii_case(supported))
                {
                    continue;
                }
                if existing.iter().any(|existing| existing == &path) {
                    continue;
                }
                let name = path
                    .file_name()
                    .and_then(|value| value.to_str())
                    .unwrap_or("Image")
                    .to_owned();
                match ImageReader::open(&path).and_then(|reader| {
                    reader
                        .with_guessed_format()
                        .map_err(std::io::Error::other)?
                        .decode()
                        .map_err(std::io::Error::other)
                }) {
                    Ok(image) => photos.push(Photo {
                        path,
                        name,
                        width: image.width(),
                        height: image.height(),
                        copies: 1,
                    }),
                    Err(error) => notice = format!("Could not open {name}: {error}"),
                }
                let _ = sender.send(WorkerMessage::Progress(
                    (index + 1) as f32 / total as f32,
                    format!("Importing photos... {}/{}", index + 1, total),
                ));
            }
            let _ = sender.send(WorkerMessage::Imported(photos, notice));
        });
    }

    fn start_arrange(&mut self, ctx: &egui::Context) {
        let photos = self.photos.clone();
        let page_width_mm = self.page_width_mm;
        let page_height_mm = self.page_height_mm;
        let photo_width_mm = self.photo_width_mm;
        let photo_height_mm = self.photo_height_mm;
        let margin_mm = self.margin_mm;
        let gap_mm = self.gap_mm;
        let rotate = self.rotate;
        self.start_worker("Arranging photos...", ctx, move |sender| {
            let items: Vec<u32> = photos.iter().map(|photo| photo.copies).collect();
            let config = PackingConfig {
                page_width: page_width_mm,
                page_height: page_height_mm,
                photo_width: photo_width_mm,
                photo_height: photo_height_mm,
                margin: margin_mm,
                gap: gap_mm,
            };
            let rotations: Vec<bool> = photos
                .iter()
                .map(|photo| {
                    rotate
                        && should_rotate_photo(
                            photo.width,
                            photo.height,
                            photo_width_mm,
                            photo_height_mm,
                        )
                })
                .collect();
            let _ = sender.send(WorkerMessage::Progress(
                0.5,
                "Arranging photos...".to_owned(),
            ));
            let result = plan_layout(&items, &rotations, config);
            let _ = sender.send(WorkerMessage::Arranged(result));
        });
    }

    fn start_worker(
        &mut self,
        message: &str,
        ctx: &egui::Context,
        work: impl FnOnce(Sender<WorkerMessage>) + Send + 'static,
    ) {
        let (sender, receiver) = mpsc::channel();
        self.notice = message.to_owned();
        self.progress = Some((0.0, message.to_owned()));
        self.worker = Some(receiver);
        let ctx = ctx.clone();
        thread::spawn(move || {
            work(sender);
            ctx.request_repaint();
        });
    }

    fn poll_worker(&mut self, ctx: &egui::Context) {
        let Some(receiver) = &self.worker else { return };
        let mut finished = false;
        while let Ok(message) = receiver.try_recv() {
            match message {
                WorkerMessage::Progress(value, label) => self.progress = Some((value, label)),
                WorkerMessage::Imported(mut photos, notice) => {
                    self.photos.append(&mut photos);
                    self.layout = None;
                    if !notice.is_empty() {
                        self.notice = notice;
                    }
                    finished = true;
                }
                WorkerMessage::Arranged(result) => {
                    match result {
                        Ok(layout) if !layout.placements.is_empty() => {
                            self.notice = format!(
                                "{} copies arranged across {} page(s), {} per page.",
                                layout.placements.len(),
                                layout.page_count,
                                layout.per_page
                            );
                            self.layout = Some(layout);
                        }
                        Ok(_) => {
                            self.notice =
                                "Add at least one photo and set copies above zero.".to_owned();
                            self.layout = None;
                        }
                        Err(error) => {
                            self.notice = error;
                            self.layout = None;
                        }
                    }
                    finished = true;
                }
                WorkerMessage::Exported(result) => {
                    self.notice = result.unwrap_or_else(|error| format!("Export failed: {error}"));
                    finished = true;
                }
            }
        }
        if finished {
            self.worker = None;
            self.progress = None;
        } else if self.worker.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
        }
    }

    fn export(&mut self, ctx: &egui::Context) {
        let Some(layout) = self.layout.clone() else {
            self.notice = "Create a layout before exporting.".to_owned();
            return;
        };
        let Some(directory) = rfd::FileDialog::new().pick_folder() else {
            return;
        };

        let photos = self.photos.clone();
        let settings = ExportSettings {
            page_width_mm: self.page_width_mm,
            page_height_mm: self.page_height_mm,
            margin_mm: self.margin_mm,
            dpi: self.dpi,
            quality: self.quality,
        };
        let page_count = layout.page_count;
        let directory_text = directory.display().to_string();
        self.start_worker("Exporting pages...", ctx, move |sender| {
            let progress_sender = sender.clone();
            let result = export_pages(&photos, &layout, &directory, settings, |page, total| {
                let _ = progress_sender.send(WorkerMessage::Progress(
                    page as f32 / total as f32,
                    format!("Exporting page {page}/{total}..."),
                ));
            });
            let result =
                result.map(|()| format!("Exported {page_count} JPG page(s) to {directory_text}."));
            let _ = sender.send(WorkerMessage::Exported(result));
        });
    }
}

impl eframe::App for PhotoMosaicApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_worker(ctx);
        let dropped = ctx.input(|input| {
            input
                .raw
                .dropped_files
                .iter()
                .filter_map(|file| file.path.clone())
                .collect::<Vec<_>>()
        });
        if !dropped.is_empty() {
            if self.worker.is_none() {
                self.start_import(dropped, ctx);
            }
        }

        egui::TopBottomPanel::top("toolbar").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.heading("PhotoMosaic");
                ui.separator();
                if ui
                    .add_enabled(self.worker.is_none(), egui::Button::new("Add photos"))
                    .clicked()
                    && let Some(paths) = rfd::FileDialog::new()
                        .add_filter("Photos", &["jpg", "jpeg", "png", "webp", "tif", "tiff"])
                        .pick_files()
                {
                    self.start_import(paths, ctx);
                }
                if ui
                    .add_enabled(self.worker.is_none(), egui::Button::new("Arrange"))
                    .clicked()
                {
                    self.start_arrange(ctx);
                }
                if ui
                    .add_enabled(
                        self.layout.is_some() && self.worker.is_none(),
                        egui::Button::new("Export JPG pages"),
                    )
                    .clicked()
                {
                    self.export(ctx);
                }
            });
            if let Some((progress, label)) = &self.progress {
                ui.add(
                    egui::ProgressBar::new(*progress)
                        .show_percentage()
                        .text(label),
                );
            }
        });

        egui::SidePanel::left("settings")
            .resizable(true)
            .default_width(260.0)
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    let mut changed = false;
                    ui.heading("Page (mm)");
                    changed |= ui
                        .add(
                            egui::DragValue::new(&mut self.page_width_mm)
                                .prefix("Width ")
                                .speed(0.5),
                        )
                        .changed();
                    changed |= ui
                        .add(
                            egui::DragValue::new(&mut self.page_height_mm)
                                .prefix("Height ")
                                .speed(0.5),
                        )
                        .changed();
                    ui.separator();
                    ui.heading("Photo (mm)");
                    changed |= ui
                        .add(
                            egui::DragValue::new(&mut self.photo_width_mm)
                                .prefix("Width ")
                                .speed(0.5),
                        )
                        .changed();
                    changed |= ui
                        .add(
                            egui::DragValue::new(&mut self.photo_height_mm)
                                .prefix("Height ")
                                .speed(0.5),
                        )
                        .changed();
                    changed |= ui
                        .add(
                            egui::DragValue::new(&mut self.margin_mm)
                                .prefix("Margin ")
                                .speed(0.5),
                        )
                        .changed();
                    changed |= ui
                        .add(
                            egui::DragValue::new(&mut self.gap_mm)
                                .prefix("Gap ")
                                .speed(0.5),
                        )
                        .changed();
                    changed |= ui
                        .checkbox(&mut self.rotate, "Rotate to match target orientation")
                        .changed();
                    ui.separator();
                    ui.heading("Export");
                    changed |= ui
                        .add(
                            egui::DragValue::new(&mut self.dpi)
                                .range(72..=1200)
                                .prefix("DPI "),
                        )
                        .changed();
                    changed |= ui
                        .add(egui::Slider::new(&mut self.quality, 1..=100).text("JPEG quality"))
                        .changed();
                    if changed {
                        self.layout = None;
                        self.notice = "Settings changed. Arrange the photos again.".to_owned();
                    }
                    ui.separator();
                    ui.label(&self.notice);
                });
            });

        egui::CentralPanel::default().show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.heading(format!("Photos ({})", self.photos.len()));
                ui.label("Drop photos anywhere in the window, or use Add photos.");
                ui.separator();
                {
                    let mut remove = None;
                    let mut copies_changed = false;
                    for (index, photo) in self.photos.iter_mut().enumerate() {
                        ui.horizontal(|ui| {
                            ui.label(&photo.name);
                            copies_changed |= ui
                                .add(
                                    egui::DragValue::new(&mut photo.copies)
                                        .range(0..=999)
                                        .prefix("Copies "),
                                )
                                .changed();
                            if ui.small_button("Remove").clicked() {
                                remove = Some(index);
                            }
                        });
                    }
                    if let Some(index) = remove {
                        self.photos.remove(index);
                        self.layout = None;
                    }
                    if copies_changed {
                        self.layout = None;
                    }
                }

                if let Some(layout) = &self.layout {
                    ui.separator();
                    ui.heading("Layout preview");
                    ui.label(format!(
                        "{} page(s), {} slots per page",
                        layout.page_count, layout.per_page
                    ));
                    let available = ui.available_width().max(80.0);
                    let preview_width = available.min(300.0);
                    let preview_height =
                        preview_width * (self.page_height_mm / self.page_width_mm) as f32;
                    let (rect, _) = ui.allocate_exact_size(
                        egui::vec2(preview_width, preview_height),
                        egui::Sense::hover(),
                    );
                    ui.painter().rect_filled(rect, 2.0, egui::Color32::WHITE);
                    ui.painter().rect_stroke(
                        rect,
                        2.0,
                        egui::Stroke::new(1.0_f32, egui::Color32::DARK_GRAY),
                        egui::StrokeKind::Inside,
                    );
                    let scale_x = rect.width() / self.page_width_mm as f32;
                    let scale_y = rect.height() / self.page_height_mm as f32;
                    let printable = egui::Rect::from_min_size(
                        rect.min
                            + egui::vec2(
                                self.margin_mm as f32 * scale_x,
                                self.margin_mm as f32 * scale_y,
                            ),
                        egui::vec2(
                            (self.page_width_mm - self.margin_mm * 2.0) as f32 * scale_x,
                            (self.page_height_mm - self.margin_mm * 2.0) as f32 * scale_y,
                        ),
                    );
                    ui.painter().rect_stroke(
                        printable,
                        0.0,
                        egui::Stroke::new(0.5_f32, egui::Color32::LIGHT_GRAY),
                        egui::StrokeKind::Inside,
                    );
                    for placement in layout.placements.iter().take(layout.per_page) {
                        let slot = egui::Rect::from_min_size(
                            rect.min
                                + egui::vec2(
                                    (self.margin_mm + placement.x) as f32 * scale_x,
                                    (self.margin_mm + placement.y) as f32 * scale_y,
                                ),
                            egui::vec2(
                                placement.width as f32 * scale_x,
                                placement.height as f32 * scale_y,
                            ),
                        );
                        ui.painter()
                            .rect_filled(slot, 0.0, egui::Color32::from_rgb(157, 184, 190));
                        ui.painter().rect_stroke(
                            slot,
                            0.0,
                            egui::Stroke::new(0.5_f32, egui::Color32::from_rgb(55, 80, 85)),
                            egui::StrokeKind::Inside,
                        );
                    }
                }
            });
        });
    }
}

struct ExportSettings {
    page_width_mm: f64,
    page_height_mm: f64,
    margin_mm: f64,
    dpi: u32,
    quality: u8,
}

fn export_pages(
    photos: &[Photo],
    layout: &Layout,
    directory: &std::path::Path,
    settings: ExportSettings,
    mut on_progress: impl FnMut(usize, usize),
) -> Result<(), String> {
    let page_width = mm_to_pixels(settings.page_width_mm, settings.dpi)?;
    let page_height = mm_to_pixels(settings.page_height_mm, settings.dpi)?;
    if u64::from(page_width) * u64::from(page_height) > MAX_PAGE_PIXELS {
        return Err("Page resolution is too large; lower the DPI or page dimensions.".to_owned());
    }
    let slots_per_page = layout.per_page;

    for page in 0..layout.page_count {
        on_progress(page + 1, layout.page_count);
        let mut canvas =
            image::RgbImage::from_pixel(page_width, page_height, image::Rgb([255, 255, 255]));
        let mut source_cache = HashMap::new();
        let start = page * slots_per_page;
        let end = (start + slots_per_page).min(layout.placements.len());
        for placement in &layout.placements[start..end] {
            let photo_index = placement.photo_index;
            if let Entry::Vacant(entry) = source_cache.entry(photo_index) {
                let source = ImageReader::open(&photos[photo_index].path)
                    .map_err(|error| error.to_string())?
                    .decode()
                    .map_err(|error| error.to_string())?;
                entry.insert(source);
            }
            let source = &source_cache[&photo_index];
            let cell_width = mm_to_pixels(placement.width, settings.dpi)?;
            let cell_height = mm_to_pixels(placement.height, settings.dpi)?;
            let fitted = if placement.rotated {
                fit_image(&source.rotate90(), cell_width, cell_height)
            } else {
                fit_image(source, cell_width, cell_height)
            };
            let x = mm_to_pixels(settings.margin_mm + placement.x, settings.dpi)?;
            let y = mm_to_pixels(settings.margin_mm + placement.y, settings.dpi)?;
            image::imageops::overlay(&mut canvas, &fitted, i64::from(x), i64::from(y));
        }
        let path = directory.join(format!("page-{:03}.jpg", page + 1));
        let file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)
            .map_err(|error| {
                if error.kind() == std::io::ErrorKind::AlreadyExists {
                    format!(
                        "page-{:03}.jpg already exists; choose an empty folder.",
                        page + 1
                    )
                } else {
                    error.to_string()
                }
            })?;
        let mut encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(
            std::io::BufWriter::new(file),
            settings.quality,
        );
        encoder.set_pixel_density(image::codecs::jpeg::PixelDensity::dpi(
            settings.dpi.min(u32::from(u16::MAX)) as u16,
        ));
        DynamicImage::ImageRgb8(canvas)
            .write_with_encoder(encoder)
            .map_err(|error| error.to_string())?;
    }
    Ok(())
}

fn fit_image(source: &DynamicImage, width: u32, height: u32) -> image::RgbImage {
    let fitted = source
        .resize_to_fill(width, height, image::imageops::FilterType::Lanczos3)
        .into_rgba8();
    image::RgbImage::from_fn(width, height, |x, y| {
        let pixel = fitted.get_pixel(x, y);
        let alpha = u32::from(pixel[3]);
        image::Rgb(std::array::from_fn(|channel| {
            let foreground = u32::from(pixel[channel]);
            ((foreground * alpha + 255 * (255 - alpha) + 127) / 255) as u8
        }))
    })
}

fn mm_to_pixels(mm: f64, dpi: u32) -> Result<u32, String> {
    if !mm.is_finite() || mm < 0.0 {
        return Err("Dimensions must be finite and non-negative.".to_owned());
    }
    let pixels = (mm * f64::from(dpi) / 25.4).round();
    if pixels > f64::from(u32::MAX) {
        return Err("Dimensions are outside the supported range.".to_owned());
    }
    Ok(pixels as u32)
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1080.0, 720.0])
            .with_min_inner_size([760.0, 520.0])
            .with_drag_and_drop(true),
        ..Default::default()
    };
    eframe::run_native(
        "PhotoMosaic",
        options,
        Box::new(|_| Ok(Box::<PhotoMosaicApp>::default())),
    )
}
