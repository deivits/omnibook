use std::path::PathBuf;
use std::process::Command;
use std::sync::mpsc;

use crate::formats::scan_books_in_paths;
use crate::model::BookFormat;
use crate::ui::OmniBookApp;

pub(crate) struct ImportBatch {
    pub paths: Vec<PathBuf>,
    pub from_folder: bool,
    pub open_first: bool,
}

impl OmniBookApp {
    pub(crate) fn import_discovered_books(&mut self, batch: ImportBatch) {
        if batch.paths.is_empty() {
            if batch.from_folder {
                self.status_info = Some(
                    "No se encontraron libros compatibles en la carpeta seleccionada.".to_owned(),
                );
            }
            return;
        }
        let total_found = batch.paths.len();
        let added = self.library.import_shelf_paths(&batch.paths);
        for path in &batch.paths {
            let key = path.to_string_lossy().into_owned();
            if self.page_cache.get_cover(&key).is_none() && self.pending_covers.insert(path.clone())
            {
                self.cover_worker.request(path.clone());
            }
        }
        let _ = self.library.save_default();

        if batch.from_folder {
            let skipped = total_found.saturating_sub(added);
            self.status_info = Some(if added == 0 {
                format!("Los {total_found} libros encontrados ya estaban en tu biblioteca.")
            } else if skipped > 0 {
                format!(
                    "Se importaron {added} libros nuevos ({skipped} ya estaban en tu biblioteca)."
                )
            } else if added == 1 {
                "Se importó 1 libro nuevo desde la carpeta.".to_owned()
            } else {
                format!("Se importaron {added} libros nuevos desde la carpeta.")
            });
        }

        if batch.open_first {
            if let Some(first) = batch.paths.first() {
                self.open_book_path(first);
            }
        }
    }

    pub(crate) fn spawn_file_picker(&mut self, ctx: &egui::Context, open_immediately: bool) {
        if self.pending_import_rx.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.pending_import_rx = Some(rx);
        let filter = build_zenity_filter();
        let wake = ctx.clone();
        std::thread::spawn(move || {
            let result = match Command::new("zenity")
                .args([
                    "--file-selection",
                    "--multiple",
                    "--separator=\n",
                    "--title=Abrir libros en OmniBook",
                    &filter,
                    "--file-filter=Todos los archivos | *",
                ])
                .output()
            {
                Ok(out) if out.status.success() => {
                    let raw: Vec<PathBuf> = String::from_utf8_lossy(&out.stdout)
                        .lines()
                        .map(str::trim)
                        .filter(|l| !l.is_empty())
                        .map(PathBuf::from)
                        .collect();
                    let paths = scan_books_in_paths(&raw);
                    Ok(ImportBatch {
                        paths,
                        from_folder: false,
                        open_first: open_immediately,
                    })
                }
                Ok(_) => Ok(ImportBatch {
                    paths: Vec::new(),
                    from_folder: false,
                    open_first: false,
                }),
                Err(err) if err.kind() == std::io::ErrorKind::NotFound => Err(
                    "No se encontró 'zenity'. Escribe la ruta en la barra superior o arrastra archivos o carpetas."
                        .to_owned(),
                ),
                Err(err) => Err(format!("Error al abrir selector de archivos: {err}")),
            };
            let _ = tx.send(result);
            wake.request_repaint();
        });
    }

    pub(crate) fn spawn_folder_picker(&mut self, ctx: &egui::Context) {
        if self.pending_import_rx.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.pending_import_rx = Some(rx);
        let wake = ctx.clone();
        std::thread::spawn(move || {
            let result = match Command::new("zenity")
                .args([
                    "--file-selection",
                    "--directory",
                    "--multiple",
                    "--separator=\n",
                    "--title=Importar carpeta de libros en OmniBook",
                ])
                .output()
            {
                Ok(out) if out.status.success() => {
                    let dirs: Vec<PathBuf> = String::from_utf8_lossy(&out.stdout)
                        .lines()
                        .map(str::trim)
                        .filter(|l| !l.is_empty())
                        .map(PathBuf::from)
                        .collect();
                    let paths = scan_books_in_paths(&dirs);
                    Ok(ImportBatch {
                        paths,
                        from_folder: !dirs.is_empty(),
                        open_first: false,
                    })
                }
                Ok(_) => Ok(ImportBatch {
                    paths: Vec::new(),
                    from_folder: false,
                    open_first: false,
                }),
                Err(err) if err.kind() == std::io::ErrorKind::NotFound => Err(
                    "No se encontró 'zenity'. Arrastra la carpeta directamente sobre la ventana de OmniBook."
                        .to_owned(),
                ),
                Err(err) => Err(format!("Error al abrir selector de carpetas: {err}")),
            };
            let _ = tx.send(result);
            wake.request_repaint();
        });
    }

    pub(crate) fn spawn_dropped_import(
        &mut self,
        ctx: &egui::Context,
        dropped: Vec<PathBuf>,
        open_first: bool,
    ) {
        if dropped.is_empty() {
            return;
        }
        let has_dir = dropped.iter().any(|p| p.is_dir());
        let (tx, rx) = mpsc::channel();
        self.pending_import_rx = Some(rx);
        let wake = ctx.clone();
        std::thread::spawn(move || {
            let paths = scan_books_in_paths(&dropped);
            let _ = tx.send(Ok(ImportBatch {
                paths,
                from_folder: has_dir,
                open_first: open_first && !has_dir,
            }));
            wake.request_repaint();
        });
    }

    pub(crate) fn poll_file_picker(&mut self) {
        let Some(rx) = &self.pending_import_rx else {
            return;
        };
        match rx.try_recv() {
            Ok(Ok(batch)) => {
                self.pending_import_rx = None;
                self.import_discovered_books(batch);
            }
            Ok(Err(msg)) => {
                self.pending_import_rx = None;
                self.status_error = Some(msg);
            }
            Err(mpsc::TryRecvError::Disconnected) => self.pending_import_rx = None,
            Err(mpsc::TryRecvError::Empty) => {}
        }
    }
}

fn build_zenity_filter() -> String {
    let joined = BookFormat::all()
        .iter()
        .map(|spec| format!("*.{}", spec.extension))
        .collect::<Vec<_>>()
        .join(" ");
    format!("--file-filter=Libros ({joined}) | {joined}")
}
