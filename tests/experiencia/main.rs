mod biblioteca;
mod escritorio;
mod estados;
mod lectura;
mod paginas;
mod portadas;

use std::sync::{Mutex, MutexGuard};

use eframe::App;
use egui::{pos2, vec2, Context, Event, PointerButton, Pos2, RawInput, Rect, Shape, Vec2};
use omnibook::library::LibraryState;
use omnibook::model::{
    Block, Book, BookFormat, BookMetadata, Chapter, PageImage, ViewMode, VisualPageRef,
    VisualPageSource,
};
use omnibook::ui::{AppScreen, OmniBookApp};

fn examples<'a>(feature: &'a str, header: &str) -> impl Iterator<Item = Vec<&'a str>> {
    let mut lines = feature.lines().map(str::trim);
    let cells = |row: &'a str| {
        row.trim_matches('|')
            .split('|')
            .map(str::trim)
            .collect::<Vec<_>>()
    };
    let title = header.split(',').collect::<Vec<_>>();
    lines
        .find(|row| row.starts_with('|') && cells(row) == title)
        .expect("Falta la tabla de ejemplos");
    let rows = lines
        .take_while(|l| l.starts_with('|'))
        .map(cells)
        .collect::<Vec<_>>();
    assert!(!rows.is_empty(), "Faltan casos para {header}");
    rows.into_iter()
}

struct LibraryFolder(std::path::PathBuf);
impl Drop for LibraryFolder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

struct Screen {
    app: OmniBookApp,
    ctx: Context,
    size: Vec2,
    labels: Vec<(String, Rect, Rect)>,
    justified: Vec<String>,
    fills: Vec<(Rect, egui::Color32)>,
    images: Vec<Rect>,
    time: f64,
    _storage: LibraryFolder,
    _guard: MutexGuard<'static, ()>,
}

impl Screen {
    fn new(width: f32, height: f32) -> Self {
        Self::with_bars(width, height, 24, 22)
    }

    fn with_bars(width: f32, height: f32, top: u8, bottom: u8) -> Self {
        static LOCK: Mutex<()> = Mutex::new(());
        let guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
        std::env::set_var("OMNIBOOK_INSET_TOP_DP", top.to_string());
        std::env::set_var("OMNIBOOK_INSET_BOTTOM_DP", bottom.to_string());
        let id = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("omnibook-ux-{}-{id}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        std::env::set_var("OMNIBOOK_DATA_DIR", &dir);
        let ctx = Context::default();
        let mut app = OmniBookApp::new(&eframe::CreationContext::_new_kittest(ctx.clone()), None);
        app.library = LibraryState::default();
        Self {
            app,
            ctx,
            size: vec2(width, height),
            labels: vec![],
            justified: vec![],
            fills: vec![],
            images: vec![],
            time: 0.,
            _storage: LibraryFolder(dir),
            _guard: guard,
        }
    }

    fn reader(width: f32, height: f32, mode: ViewMode) -> Self {
        Self::new(width, height).with_book(mode)
    }

    fn with_book(self, mode: ViewMode) -> Self {
        let mut s = self;
        s.app.screen = AppScreen::Reader;
        let path = std::env::temp_dir()
            .join("omnibook-ux-libros")
            .join("El faro.txt");
        s.app.library.record_open(&path, "El faro", "txt");
        s.app.view_mode = mode;
        s.app.book = Some(Book {
            source_path: path,
            format: BookFormat::Txt,
            metadata: BookMetadata {
                title: "El faro".into(),
                ..Default::default()
            },
            chapters: ["La orilla", "El regreso"]
                .into_iter()
                .map(|title| Chapter {
                    title: title.into(),
                    page_index: None,
                    blocks: vec![
                        Block::Heading {
                            level: 1,
                            text: title.into(),
                        },
                        Block::Paragraph("Vera abrió el mapa.".into()),
                        Block::Paragraph("El faro.".into()),
                    ],
                })
                .collect(),
            visual_pages: vec![
                VisualPageRef {
                    label: "Página".into(),
                    source: VisualPageSource::InMemory(PageImage {
                        width: 10,
                        height: 15,
                        rgba: vec![255; 600],
                    })
                };
                3
            ],
            toc: vec![],
            preferred_view: ViewMode::ReflowText,
            warnings: vec![],
        });
        s.rest();
        s
    }

    fn draw(&mut self, events: Vec<Event>) {
        self.input(events, vec![]);
    }

    fn input(&mut self, events: Vec<Event>, dropped_files: Vec<egui::DroppedFile>) {
        self.time += 0.08;
        let inp = RawInput {
            dropped_files,
            time: Some(self.time),
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size)),
            events,
            ..Default::default()
        };
        let out = self.ctx.run(inp, |ctx| {
            self.app.update(ctx, &mut eframe::Frame::_new_kittest())
        });
        self.images = out
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                Shape::Rect(r) if r.brush.is_some() => Some(r.rect),
                Shape::Mesh(m) if m.texture_id != egui::TextureId::default() => {
                    Some(m.calc_bounds())
                }
                _ => None,
            })
            .collect();
        self.fills = out
            .shapes
            .iter()
            .filter_map(|s| {
                if let Shape::Rect(r) = &s.shape {
                    Some((r.rect, r.fill))
                } else {
                    None
                }
            })
            .collect();
        self.justified = out
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                Shape::Text(t) if t.galley.job.justify => Some(t.galley.text().to_owned()),
                _ => None,
            })
            .collect();
        self.labels = out
            .shapes
            .into_iter()
            .filter_map(|s| match s.shape {
                Shape::Text(t) => Some((
                    t.galley.text().to_string(),
                    t.galley.rect.translate(t.pos.to_vec2()),
                    s.clip_rect,
                )),
                _ => None,
            })
            .collect();
    }

    fn rest(&mut self) {
        for _ in 0..3 {
            self.draw(vec![]);
        }
    }

    fn visible(&self, label: &str) -> bool {
        self.labels
            .iter()
            .any(|(l, r, c)| l == label && c.contains(r.center()))
    }

    fn bounds(&self, label: &str) -> Rect {
        let (_, r, clip) = self
            .labels
            .iter()
            .rev()
            .find(|(l, _, _)| l == label)
            .unwrap_or_else(|| {
                panic!(
                    "Falta {label} en {:?}",
                    self.labels.iter().map(|(l, _, _)| l).collect::<Vec<_>>()
                )
            });
        assert!(
            clip.expand(1.).contains_rect(*r),
            "{label} recortado, {r:?} en {clip:?}"
        );
        *r
    }

    fn tap(&mut self, label: &str) {
        self.tap_at(self.bounds(label).center());
    }

    fn tap_at(&mut self, pos: Pos2) {
        for pressed in [true, false] {
            self.draw(vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Default::default(),
                },
            ]);
        }
        self.draw(vec![Event::PointerGone]);
        self.rest();
    }
}

impl Screen {
    fn escape(&mut self) {
        for pressed in [true, false] {
            self.draw(vec![Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers: Default::default(),
            }]);
        }
        self.rest();
    }
}

impl Screen {
    fn wait_for(&mut self, ready: impl Fn(&Self) -> bool) {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(4);
        loop {
            self.draw(vec![]);
            if ready(self) {
                return;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "Faltó feedback al terminar. Se vio {:?}",
                self.labels.iter().map(|(l, _, _)| l).collect::<Vec<_>>()
            );
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }
}
