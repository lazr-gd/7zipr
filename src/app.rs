//! Estado de la app y lo que hace cada acción.

use std::cell::RefCell;
use std::collections::{BTreeMap, VecDeque};
use std::path::{Path, PathBuf};

use rune::{FileDialogOptions, Image, ImageCache, TextEdit, Tx, Waker, WindowHandle};

use crate::catalog::{COMMANDS, Flag, Kind, find, has};
use crate::form::{Form, Pattern, Role, STATES, Value};
use crate::runner::{self, Event, Job, Launch, Secret};

/// Líneas de salida que se conservan; de una lista enorme se ve el final.
const MAX_LINES: usize = 50_000;

pub struct Run {
    /// Vacío solo en las pantallas de ejemplo.
    pub job: Option<Job>,
    pub title: String,
    pub lines: VecDeque<String>,
    /// Líneas ya descartadas, para que cada una conserve su identidad en pantalla.
    pub dropped: usize,
    pub progress: Option<(u8, String)>,
    pub question: Option<Vec<String>>,
    pub needs_password: bool,
    pub cancelled: bool,
    /// Vacío mientras trabaja; luego, el código de salida.
    pub finished: Option<Option<i32>>,
}

pub struct App {
    pub cmd: &'static str,
    pub group: &'static str,
    pub search: TextEdit,
    pub forms: BTreeMap<&'static str, Form>,
    pub password: TextEdit,
    pub revealed: bool,
    pub program: Option<PathBuf>,
    pub waker: Option<Waker>,
    pub logo: Option<Image>,
    pub run: Option<Run>,
    pub confirm_delete: bool,
    pub closing: bool,
    pub copied: Option<String>,
    pub error: Option<String>,
    /// Texto vacío para los campos que aún no tienen valor.
    pub blank: TextEdit,
}

impl Default for App {
    fn default() -> App {
        App {
            cmd: "a",
            group: "ess",
            search: TextEdit::new(""),
            forms: COMMANDS.iter().map(|c| (c.code, Form::default())).collect(),
            password: secret_field(),
            revealed: false,
            program: runner::find_program(),
            waker: None,
            logo: None,
            run: None,
            confirm_delete: false,
            closing: false,
            copied: None,
            error: None,
            blank: TextEdit::new(""),
        }
    }
}

/// Campo seguro de Rune: sin copiar, cortar, deshacer, IME ni texto para accesibilidad, tampoco
/// cuando se ve. Al soltarlo pone a cero su memoria.
fn secret_field() -> TextEdit { TextEdit::new("").secure() }

thread_local! {
    static WINDOW: RefCell<Option<WindowHandle>> = const { RefCell::new(None) };
}

pub fn keep_window(window: &WindowHandle) { WINDOW.set(Some(window.clone())); }

/// Uno de los campos de texto de una flag.
#[derive(Clone, Copy)]
pub struct Slot {
    pub cmd: &'static str,
    pub id: &'static str,
    pub index: usize,
}

pub const PRESETS: [&str; 4] = ["Copia cifrada", "Máxima compresión", "ZIP compatible", "Partes de 100 MB"];

impl App {
    /// Al abrir la ventana: `waker` avisa de lo que llega de otros hilos.
    pub fn attach(&mut self, waker: Waker) {
        // Son 5 KB: esperar aquí evita que el logo aparezca un instante después que la ventana.
        let logo = ImageCache::new(waker.clone()).load(include_bytes!("../assets/mark.png").as_slice());
        self.logo = logo.wait().is_ok().then_some(logo);
        self.waker = Some(waker);
    }

    pub fn form(&self) -> &Form { &self.forms[self.cmd] }
    pub fn form_mut(&mut self) -> &mut Form { self.forms.entry(self.cmd).or_default() }

    pub fn running(&self) -> bool { self.run.as_ref().is_some_and(|r| r.finished.is_none()) }

    pub fn problem(&self) -> Option<&'static str> {
        if self.program.is_none() {
            return Some("No encuentro 7z.exe.");
        }
        self.form().problem(self.cmd, &self.password.text)
    }

    pub fn select_command(&mut self, cmd: &'static str) {
        if cmd != self.cmd {
            // Una contraseña escrita para un comando no pasa en silencio a otro.
            self.forget_password();
            self.cmd = cmd;
            self.group = "ess";
            self.search = TextEdit::new("");
            self.confirm_delete = false;
        }
    }

    pub fn forget_password(&mut self) {
        self.password = secret_field();
        self.reveal(false);
    }

    pub fn reveal(&mut self, on: bool) {
        if self.revealed != on {
            self.revealed = on;
            // Mientras se ve, la ventana no sale en capturas ni al compartir pantalla.
            WINDOW.with_borrow(|w| {
                if let Some(w) = w {
                    w.set_exclude_from_capture(on);
                }
            });
        }
    }

    pub fn password_changed(&mut self) {
        let wants = !self.password.text.is_empty();
        self.form_mut().wants_password = wants;
    }

    /// Quita una flag del comando.
    pub fn clear_flag(&mut self, id: &'static str) {
        if id == "p" {
            self.form_mut().wants_password = false;
            self.forget_password();
        } else {
            self.form_mut().clear(id);
        }
    }

    pub fn toggle(&mut self, flag: &'static Flag) {
        let form = self.form_mut();
        if form.values.remove(flag.id).is_none() {
            let value = if flag.kind == Kind::Optional { Value::Optional(TextEdit::new("")) } else { Value::On };
            form.values.insert(flag.id, value);
        }
    }

    pub fn choose(&mut self, flag: &'static Flag, option: &'static str) {
        let form = self.form_mut();
        if flag.kind == Kind::Many {
            let Value::Many(on) = form.values.entry(flag.id).or_insert(Value::Many(vec![])) else { return };
            match on.iter().position(|o| *o == option) {
                Some(i) => drop(on.remove(i)),
                None => on.push(option),
            }
            if on.is_empty() {
                form.clear(flag.id);
            }
        } else if option.is_empty() {
            form.clear(flag.id);
        } else {
            form.values.insert(flag.id, Value::One(option));
        }
    }

    pub fn add_item(&mut self, flag: &'static Flag) {
        let form = self.form_mut();
        if flag.kind == Kind::Patterns {
            if let Value::Patterns(v) = form.values.entry(flag.id).or_insert(Value::Patterns(vec![])) {
                v.push(Pattern::default());
            }
        } else if let Value::List(v) = form.values.entry(flag.id).or_insert(Value::List(vec![])) {
            v.push(TextEdit::new(""));
        }
    }

    pub fn remove_item(&mut self, id: &'static str, at: usize) {
        let form = self.form_mut();
        let empty = match form.values.get_mut(id) {
            Some(Value::List(v)) if at < v.len() => (v.remove(at), v.is_empty()).1,
            Some(Value::Patterns(v)) if at < v.len() => (v.remove(at), v.is_empty()).1,
            _ => false,
        };
        if empty {
            form.clear(id);
        }
    }

    pub fn cycle_modifier(&mut self, id: &'static str, at: usize, which: usize) {
        if let Some(Value::Patterns(v)) = self.form_mut().values.get_mut(id)
            && let Some(p) = v.get_mut(at)
        {
            p.mods[which] = (p.mods[which] + 1) % crate::form::MODIFIERS[which].len();
        }
    }

    pub fn set_update(&mut self, preset: &str) {
        let mut actions = [None; STATES.len()];
        for (slot, c) in actions.iter_mut().zip(preset.chars()) {
            *slot = Some(c);
        }
        self.form_mut().values.insert("upd", Value::Update(actions));
        if preset.is_empty() {
            self.form_mut().clear("upd");
        }
    }

    pub fn toggle_update(&mut self, state: usize, action: char) {
        let value = self.form_mut().values.entry("upd").or_insert(Value::Update([None; STATES.len()]));
        if let Value::Update(v) = value {
            v[state] = if v[state] == Some(action) { None } else { Some(action) };
        }
    }

    pub fn preset(&mut self, name: &str) {
        let text = |t: &str| Value::Text(TextEdit::new(t));
        let values = match name {
            "Copia cifrada" => vec![("t", text("7z")), ("mx", Value::One("7")), ("mhe", Value::One("on"))],
            "Máxima compresión" => {
                vec![("t", text("7z")), ("mx", Value::One("9")), ("md", text("256m")), ("mfb", text("273")), ("ms", text("on"))]
            }
            "ZIP compatible" => vec![("t", text("zip")), ("mx", Value::One("5")), ("mm", Value::One("Deflate")), ("mcu", Value::One("on"))],
            _ => vec![("t", text("7z")), ("mx", Value::One("5")), ("v", Value::List(vec![TextEdit::new("100m")]))],
        };
        let encrypts = name == "Copia cifrada";
        let form = self.form_mut();
        form.values = values.into_iter().collect();
        form.wants_password = encrypts;
        if !encrypts {
            self.forget_password();
        }
    }

    /// El texto de una flag, creándolo si aún no existe. El campo de Rune escribe aquí.
    pub fn edit(&mut self, slot: Slot) -> &mut TextEdit {
        let form = self.forms.entry(slot.cmd).or_default();
        match form.values.entry(slot.id).or_insert_with(|| Value::Text(TextEdit::new(""))) {
            Value::Text(t) | Value::Optional(t) => t,
            Value::List(v) if slot.index < v.len() => &mut v[slot.index],
            Value::Patterns(v) if slot.index < v.len() => &mut v[slot.index].text,
            _ => &mut self.blank,
        }
    }

    pub fn dropped(&mut self, paths: &[PathBuf]) {
        let lines: Vec<String> = paths.iter().map(|p| p.display().to_string()).collect();
        if has("a u h", self.cmd) {
            self.add_files(&lines);
        } else if let Some(first) = lines.first()
            && crate::form::has_archive(self.cmd)
        {
            self.form_mut().archive = TextEdit::new(first.clone());
        }
    }

    fn add_files(&mut self, lines: &[String]) {
        let edit = &mut self.form_mut().files;
        let mut all: Vec<&str> = edit.text.lines().filter(|l| !l.trim().is_empty()).collect();
        for l in lines {
            if !all.contains(&l.as_str()) {
                all.push(l);
            }
        }
        *edit = TextEdit::new(all.join("\n"));
    }

    pub fn browse(&mut self, what: Browse, tx: &mut Tx) {
        let options = |title: &str| FileDialogOptions { title: title.into(), ..Default::default() }.add_to_recent(false);
        let cmd = self.cmd;
        fn text(p: &Path) -> TextEdit { TextEdit::new(p.display().to_string()) }
        let set = move |f: fn(&mut Form, TextEdit)| {
            move |s: &mut App, r: rune::FileDialogResult, _: &mut Tx| match r {
                Ok(Some(p)) => f(s.forms.entry(cmd).or_default(), text(&p)),
                Ok(None) => {}
                Err(e) => s.error = Some(e.to_string()),
            }
        };
        match what {
            Browse::Archive if cmd == "a" => tx.save_file(options("Guardar como"), set(|f, t| f.archive = t)),
            Browse::Archive => tx.open_file(options("Archivo comprimido"), set(|f, t| f.archive = t)),
            Browse::Input => tx.open_file(options("Archivo de entrada"), set(|f, t| f.input = t)),
            Browse::Output => tx.save_file(options("Guardar la salida en"), set(|f, t| f.output = t)),
            Browse::Destination => {
                tx.open_folder(options("Carpeta de destino"), set(|f, t| drop(f.values.insert("o", Value::Text(t)))));
            }
            Browse::Files => tx.open_files(options("Añadir archivos"), |s: &mut App, r, _| match r {
                Ok(Some(p)) => s.add_files(&p.iter().map(|p| p.display().to_string()).collect::<Vec<_>>()),
                Ok(None) => {}
                Err(e) => s.error = Some(e.to_string()),
            }),
            Browse::Folder => tx.open_folder(options("Añadir carpeta"), |s: &mut App, r, _| match r {
                Ok(Some(p)) => s.add_files(&[p.display().to_string()]),
                Ok(None) => {}
                Err(e) => s.error = Some(e.to_string()),
            }),
            Browse::Program => tx.open_file(options("Buscar 7z.exe").filter("Programa", &["exe"]), |s: &mut App, r, _| {
                if let Ok(Some(p)) = r {
                    s.program = Some(p);
                }
            }),
        }
    }

    pub fn copy_command(&mut self, tx: &mut Tx) {
        let text = self.form().shell(self.cmd);
        tx.copy(text.clone());
        self.copied = Some(text);
    }

    pub fn execute(&mut self, confirmed: bool) {
        if self.running() || self.problem().is_some() {
            return;
        }
        let Some(mut program) = self.program.clone() else { return };
        let form = &self.forms[self.cmd];
        if form.deletes_sources(self.cmd) && !confirmed {
            self.confirm_delete = true;
            return;
        }
        if form.dialog(self.cmd) {
            // Solo 7zG.exe sabe mostrar el diálogo de -ad.
            program = Some(program.with_file_name("7zG.exe")).filter(|p| p.is_file()).unwrap_or(program);
        }
        let secret = (form.wants_password && find("p").applies(self.cmd, "")).then(|| Secret::new(&self.password.text));
        let launch = Launch {
            program,
            args: form.args(self.cmd),
            folder: form.folder().or_else(|| std::env::var_os("USERPROFILE").map(PathBuf::from)),
            input: form.redirect("si", self.cmd),
            output: form.redirect("so", self.cmd),
            secret,
            blind: form.blind(self.cmd),
        };
        self.confirm_delete = false;
        self.error = None;
        self.reveal(false);
        let waker = self.waker.clone();
        match Job::start(launch, move || if let Some(wake) = &waker { wake() }) {
            Ok(job) => {
                let name = COMMANDS.iter().find(|c| c.code == self.cmd).map_or("", |c| c.name);
                self.run = Some(Run::new(name, Some(job)));
            }
            Err(e) => self.error = Some(e),
        }
    }

    pub fn cancel(&mut self) {
        if let Some(run) = self.run.as_mut().filter(|r| r.finished.is_none() && !r.cancelled) {
            run.cancelled = true;
            run.question = None;
            if let Some(job) = &run.job {
                job.cancel();
            }
        }
    }

    pub fn answer(&mut self, key: char) {
        if let Some(run) = &mut self.run
            && run.question.take().is_some()
            && let Some(job) = &run.job
        {
            job.answer(key);
        }
    }

    /// Recoge lo que ha dicho 7-Zip. Verdadero si hay algo nuevo que pintar.
    pub fn poll(&mut self) -> bool {
        let Some(run) = &mut self.run else { return false };
        let mut changed = false;
        let mut done = None;
        while let Some(Ok(event)) = run.job.as_ref().map(|j| j.events.try_recv()) {
            changed = true;
            match event {
                Event::Line(l) => {
                    run.lines.push_back(l);
                    if run.lines.len() > MAX_LINES {
                        run.lines.pop_front();
                        run.dropped += 1;
                    }
                }
                Event::Progress(n, name) => run.progress = Some((n, name)),
                Event::Question => {
                    // La pregunta ocupa las líneas que van desde «Would you like» hasta aquí.
                    let from = run.lines.iter().rposition(|l| l.starts_with("Would you like")).unwrap_or(run.lines.len());
                    run.question = Some(run.lines.iter().skip(from).map(|l| translate(l)).collect());
                }
                Event::NeedsPassword => run.needs_password = true,
                Event::Finished(code) => {
                    run.finished = Some(code);
                    run.question = None;
                    done = Some(code);
                }
            }
        }
        if let Some(code) = done {
            // Si salió bien ya no hace falta; si falló, se deja tapada para poder corregirla.
            if matches!(code, Some(0 | 1)) {
                self.forget_password();
            }
            if self.closing
                && let Some(w) = WINDOW.with_borrow(|w| w.clone())
            {
                w.close();
            }
        }
        changed
    }
}

fn translate(line: &str) -> String {
    const WORDS: [(&str, &str); 5] = [
        ("Would you like to replace the existing file:", "En la carpeta de destino:"),
        ("with the file from archive:", "En el archivo comprimido:"),
        ("Path:    ", "Ruta:    "),
        ("Size:    ", "Tamaño:  "),
        ("Modified:", "Fecha:   "),
    ];
    WORDS.iter().fold(line.to_owned(), |l, (en, es)| l.replace(en, es))
}

impl Run {
    fn new(title: &str, job: Option<Job>) -> Run {
        Run {
            job,
            title: title.to_owned(),
            lines: VecDeque::new(),
            dropped: 0,
            progress: None,
            question: None,
            needs_password: false,
            cancelled: false,
            finished: None,
        }
    }
}

#[derive(Clone, Copy)]
pub enum Browse {
    Archive,
    Files,
    Folder,
    Input,
    Output,
    Destination,
    Program,
}

/// Pantallas de ejemplo para revisar el diseño sin abrir la ventana (`--snap … --scene …`).
pub const SCENES: &[(&str, fn(&mut App))] = &[
    ("vacia", |_| {}),
    ("comprimir", example),
    ("visible", |s| {
        example(s);
        s.revealed = true;
    }),
    ("formato", |s| {
        example(s);
        s.group = "f";
        for m in ["BCJ2", "LZMA2:d=64m"] {
            s.add_item(find("mch"));
            let index = if m == "BCJ2" { 0 } else { 1 };
            *s.edit(Slot { cmd: "a", id: "mch", index }) = TextEdit::new(m);
        }
    }),
    ("seleccion", |s| {
        example(s);
        s.group = "q";
        s.cycle_modifier("x", 0, 0);
    }),
    ("actualizar", |s| {
        s.select_command("u");
        s.set_update("1021212");
        s.group = "u";
    }),
    ("extraer", |s| {
        s.select_command("x");
        s.form_mut().archive = TextEdit::new(r"D:\Descargas\proyecto.zip");
        s.choose(find("ao"), "u");
    }),
    ("hash", |s| {
        s.select_command("h");
        s.form_mut().files = TextEdit::new(r"D:\Descargas\imagen.iso");
        s.choose(find("scrc"), "SHA256");
    }),
    ("buscar", |s| {
        example(s);
        s.search = TextEdit::new("cifr");
    }),
    ("progreso", |s| {
        example(s);
        let mut run = Run::new("Comprimir", None);
        run.progress = Some((42, r"Viaje a Oaxaca\IMG_2041.jpg".into()));
        run.lines = ["7-Zip 26.02 (x64)", "", "Scanning the drive:", "2 folders, 318 files, 4120338171 bytes (3930 MiB)"].map(String::from).into();
        s.run = Some(run);
    }),
    ("pregunta", |s| {
        s.select_command("x");
        s.form_mut().archive = TextEdit::new(r"D:\Descargas\proyecto.zip");
        let mut run = Run::new("Extraer", None);
        let lines = ["Would you like to replace the existing file:", "  Path:     .\\a.txt", "  Size:     5 bytes (1 KiB)", "with the file from archive:", "  Path:     a.txt", "  Size:     9 bytes (1 KiB)"];
        run.question = Some(lines.map(translate).into());
        s.run = Some(run);
    }),
    ("borrar", |s| {
        example(s);
        s.toggle(find("sdel"));
        s.confirm_delete = true;
    }),
];

fn example(s: &mut App) {
    s.preset("Copia cifrada");
    let form = s.form_mut();
    form.archive = TextEdit::new(r"D:\Copias\fotos-2026.7z");
    form.files = TextEdit::new("D:\\Fotos\\2026\nD:\\Fotos\\Viaje a Oaxaca");
    form.values.insert("x", Value::Patterns(vec![Pattern { mods: [0; 4], text: TextEdit::new("*.tmp") }]));
    s.password = TextEdit::new("ejemplo-1234").secure();
    s.password_changed();
    debug_assert!(s.form().command("a").iter().any(|p| p.role == Role::Flag));
}
