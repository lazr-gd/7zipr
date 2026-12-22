//! Ejecuta 7-Zip sin bloquear la ventana, lee su progreso y responde a lo que pregunta.

use std::fs::File;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use zeroize::Zeroizing;

/// La contraseña con su salto de línea final. Se pone a cero al soltarla.
pub struct Secret(Zeroizing<Vec<u8>>);

impl Secret {
    pub fn new(text: &str) -> Secret {
        // Con la capacidad justa el búfer no se mueve, así que no quedan copias atrás.
        let mut bytes = Zeroizing::new(Vec::with_capacity(text.len() + 1));
        bytes.extend_from_slice(text.as_bytes());
        bytes.push(b'\n');
        Secret(bytes)
    }
}

pub struct Launch {
    pub program: PathBuf,
    pub args: Vec<String>,
    pub folder: Option<PathBuf>,
    pub input: Option<PathBuf>,
    pub output: Option<PathBuf>,
    pub secret: Option<Secret>,
    /// Veces que se manda la contraseña sin esperar la pregunta.
    pub blind: usize,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Event {
    Line(String),
    Progress(u8, String),
    /// 7-Zip pregunta si reemplaza un archivo y espera la respuesta.
    Question,
    /// 7-Zip pide una contraseña que no se ha dado.
    NeedsPassword,
    Finished(Option<i32>),
}

struct Input {
    pipe: Option<ChildStdin>,
    secret: Option<Secret>,
}

impl Input {
    fn send(&mut self, bytes: &[u8]) {
        if let Some(pipe) = &mut self.pipe {
            // Si el proceso ya ha terminado, el código de salida lo cuenta mejor que este error.
            let _ = pipe.write_all(bytes).and_then(|()| pipe.flush());
        }
    }
    /// Falso si no hay contraseña que mandar; entonces cierra la entrada y 7-Zip se detiene.
    fn send_secret(&mut self) -> bool {
        match self.secret.take() {
            Some(secret) => {
                self.send(&secret.0);
                self.secret = Some(secret);
                true
            }
            None => {
                self.pipe = None;
                false
            }
        }
    }
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> { m.lock().unwrap_or_else(PoisonError::into_inner) }

pub struct Job {
    pub events: Receiver<Event>,
    input: Arc<Mutex<Input>>,
    child: Arc<Mutex<Child>>,
}

impl Job {
    /// `wake` avisa a la ventana de que hay algo nuevo en `events`.
    pub fn start(launch: Launch, wake: impl Fn() + Send + Sync + 'static) -> Result<Job, String> {
        let mut c = Command::new(&launch.program);
        c.args(&launch.args).stderr(Stdio::piped());
        c.stdin(match &launch.input {
            Some(p) => Stdio::from(File::open(p).map_err(|e| format!("No se puede abrir {}: {e}", p.display()))?),
            None => Stdio::piped(),
        });
        c.stdout(match &launch.output {
            Some(p) => Stdio::from(File::create_new(p).map_err(|e| format!("No se puede crear {}: {e}", p.display()))?),
            None => Stdio::piped(),
        });
        if let Some(folder) = &launch.folder {
            c.current_dir(folder);
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            c.creation_flags(CREATE_NO_WINDOW);
        }
        let mut child = c.spawn().map_err(|e| format!("No se puede iniciar {}: {e}", launch.program.display()))?;

        let mut input = Input { pipe: child.stdin.take(), secret: launch.secret };
        if launch.blind > 0 {
            for _ in 0..launch.blind {
                input.send_secret();
            }
            // Nadie vería otra pregunta: sin entrada, 7-Zip se detiene en lugar de esperar.
            input.pipe = None;
        }
        let input = Arc::new(Mutex::new(input));
        let (tx, events) = channel();
        let wake = Arc::new(wake);
        let streams: [Option<Box<dyn Read + Send>>; 2] =
            [child.stdout.take().map(|s| Box::new(s) as _), child.stderr.take().map(|s| Box::new(s) as _)];
        let child = Arc::new(Mutex::new(child));
        let readers: Vec<_> = streams
            .into_iter()
            .flatten()
            .map(|s| {
                let (tx, input, wake) = (tx.clone(), input.clone(), wake.clone());
                std::thread::spawn(move || read(s, &tx, &input, &*wake))
            })
            .collect();
        let (waited, held) = (child.clone(), input.clone());
        std::thread::spawn(move || {
            for r in readers {
                let _ = r.join();
            }
            let status = lock(&waited).wait();
            // La contraseña no sobrevive al proceso.
            lock(&held).secret = None;
            let _ = tx.send(Event::Finished(status.ok().and_then(|s| s.code())));
            wake();
        });
        Ok(Job { events, input, child })
    }

    pub fn answer(&self, key: char) { lock(&self.input).send(format!("{key}\n").as_bytes()); }

    /// Pide a 7-Zip que pare, como Ctrl+Break, para que borre su archivo temporal; si no responde
    /// en unos segundos, lo cierra.
    pub fn cancel(&self) {
        let child = self.child.clone();
        std::thread::spawn(move || {
            // El hilo que espera solo toma el proceso cuando ya ha terminado.
            let pid = lock(&child).id();
            interrupt(pid);
            let end = Instant::now() + Duration::from_secs(4);
            while Instant::now() < end {
                if !matches!(lock(&child).try_wait(), Ok(None)) {
                    return;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            let _ = lock(&child).kill();
        });
    }
}

/// Argumento con el que la app se llama a sí misma para interrumpir a 7-Zip.
pub const INTERRUPT: &str = "--interrumpir";

fn interrupt(pid: u32) {
    // Mandar Ctrl+Break exige unirse a la consola oculta de 7-Zip. Se hace desde otro proceso para no
    // tocar la de la app.
    if let Ok(exe) = std::env::current_exe() {
        let mut c = Command::new(exe);
        c.arg(INTERRUPT).arg(pid.to_string());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const DETACHED_PROCESS: u32 = 0x0000_0008;
            c.creation_flags(DETACHED_PROCESS);
        }
        let _ = c.status();
    }
}

#[cfg(windows)]
pub fn send_break(pid: u32) -> bool {
    use windows_sys::Win32::System::Console::{AttachConsole, CTRL_BREAK_EVENT, FreeConsole, GenerateConsoleCtrlEvent};
    // Ctrl+Break y no Ctrl+C, que un proceso puede heredar desactivado. También termina este
    // proceso, que ya no tiene nada más que hacer.
    // SAFETY: funciones de consola que solo reciben números.
    unsafe {
        FreeConsole();
        AttachConsole(pid) != 0 && GenerateConsoleCtrlEvent(CTRL_BREAK_EVENT, 0) != 0
    }
}

fn read(mut stream: impl Read, tx: &Sender<Event>, input: &Mutex<Input>, wake: &dyn Fn()) {
    let mut parser = Parser::default();
    let mut buffer = [0u8; 8192];
    while let Ok(n @ 1..) = stream.read(&mut buffer) {
        for event in parser.feed(&buffer[..n]) {
            let event = match event {
                Parsed::Event(e) => e,
                Parsed::Password if lock(input).send_secret() => continue,
                Parsed::Password => Event::NeedsPassword,
            };
            let _ = tx.send(event);
        }
        wake();
    }
    for event in parser.finish() {
        let _ = tx.send(event);
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Parsed {
    Event(Event),
    Password,
}

/// Separa la salida de 7-Zip en líneas, progreso y preguntas. El progreso se reescribe sobre la
/// misma línea con retornos de carro o retrocesos.
#[derive(Default)]
struct Parser {
    line: Vec<u8>,
    cr: bool,
    last: Option<(u8, String)>,
}

fn progress(line: &str) -> Option<(u8, String)> {
    let (number, rest) = line.trim().split_once('%')?;
    let percent = number.parse::<u8>().ok().filter(|p| *p <= 100)?;
    // `37% 4 + carpeta\archivo`: cuántos lleva, qué hace y con cuál.
    let rest = rest.trim();
    let name = rest.split_once(' ').filter(|(n, _)| n.bytes().all(|b| b.is_ascii_digit())).map_or(rest, |(_, r)| r);
    let name = name.trim_start_matches(['+', '-', '.', 'U', 'T', '=', 'R', 'D']).trim();
    Some((percent, name.to_owned()))
}

impl Parser {
    fn text(&self) -> String { String::from_utf8_lossy(&self.line).into_owned() }

    fn step(&mut self, out: &mut Vec<Parsed>) -> bool {
        let Some(now) = progress(&self.text()) else { return false };
        if self.last.as_ref() != Some(&now) {
            out.push(Parsed::Event(Event::Progress(now.0, now.1.clone())));
            self.last = Some(now);
        }
        true
    }

    fn feed(&mut self, bytes: &[u8]) -> Vec<Parsed> {
        let mut out = Vec::new();
        for &b in bytes {
            if self.cr && b != b'\n' {
                // Un retorno de carro suelto: lo que había se va a sobrescribir.
                self.step(&mut out);
                self.line.clear();
            }
            self.cr = false;
            match b {
                b'\r' => self.cr = true,
                8 => {
                    self.step(&mut out);
                    self.line.clear();
                }
                b'\n' => {
                    if !self.step(&mut out) {
                        out.push(Parsed::Event(Event::Line(self.text().trim_end().to_owned())));
                    }
                    self.line.clear();
                }
                _ => self.line.push(b),
            }
        }
        // Las preguntas no terminan en salto de línea: se quedan esperando.
        let pending = self.text();
        if pending.starts_with("Enter password") && pending.trim_end().ends_with(':') {
            self.line.clear();
            out.push(Parsed::Password);
        } else if pending.trim_end().ends_with("(Q)uit?") {
            self.line.clear();
            out.push(Parsed::Event(Event::Question));
        } else if !pending.is_empty() {
            self.step(&mut out);
        }
        out
    }

    fn finish(&mut self) -> Vec<Event> {
        let text = self.text();
        if text.trim().is_empty() || progress(&text).is_some() { vec![] } else { vec![Event::Line(text.trim_end().to_owned())] }
    }
}

/// Busca 7z.exe. `scoop` va antes que el PATH porque allí solo hay un lanzador que arranca otro
/// proceso, y cancelar tiene que llegar al de verdad.
pub fn find_program() -> Option<PathBuf> {
    let var = |name: &str| std::env::var_os(name).map(PathBuf::from);
    let fixed = [
        var("ZIPR_7Z"),
        var("ProgramFiles").map(|p| p.join(r"7-Zip\7z.exe")),
        var("ProgramFiles(x86)").map(|p| p.join(r"7-Zip\7z.exe")),
        var("SCOOP").map(|p| p.join(r"apps\7zip\current\7z.exe")),
        var("USERPROFILE").map(|p| p.join(r"scoop\apps\7zip\current\7z.exe")),
    ];
    let path = std::env::var_os("PATH").unwrap_or_default();
    let on_path = std::env::split_paths(&path).filter(|d| d.is_absolute()).map(|d| d.join("7z.exe"));
    fixed.into_iter().flatten().chain(on_path).find(|p| p.is_file())
}

pub fn meaning(code: Option<i32>) -> &'static str {
    match code {
        Some(0) => "Terminado",
        Some(1) => "Terminado con avisos",
        Some(2) => "Error grave",
        Some(7) => "7-Zip no acepta esta combinación de opciones",
        Some(8) => "No hay memoria suficiente",
        Some(255) => "Detenido",
        _ => "7-Zip se cerró de forma inesperada",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn events(chunks: &[&str]) -> Vec<Parsed> {
        let mut p = Parser::default();
        chunks.iter().flat_map(|c| p.feed(c.as_bytes())).collect()
    }

    #[test]
    fn lineas_progreso_y_preguntas() {
        use Event::*;
        let e = |e| Parsed::Event(e);
        assert_eq!(events(&["Creating\r\n  3% 1 + big.bin\r             \r 14", "% 1 + big.bin\r      \rEverything is Ok\r\n"]), [
            e(Line("Creating".into())),
            e(Progress(3, "big.bin".into())),
            e(Progress(14, "".into())),
            e(Progress(14, "big.bin".into())),
            e(Line("Everything is Ok".into())),
        ][..].iter().filter(|x| **x != e(Progress(14, "".into()))).map(clone).collect::<Vec<_>>());
        assert_eq!(events(&["\r\nEnter password (will not be echoed):"]), [e(Line("".into())), Parsed::Password]);
        assert_eq!(events(&["? (Y)es / (N)o / (A)lways / (S)kip all / A(u)to rename all / (Q)uit? "]), [e(Question)]);
        // Un acento partido entre dos lecturas no se rompe.
        let mut p = Parser::default();
        let bytes = "ñandú\n".as_bytes();
        let got: Vec<_> = p.feed(&bytes[..1]).into_iter().chain(p.feed(&bytes[1..])).collect();
        assert_eq!(got, [e(Line("ñandú".into()))]);
    }

    fn clone(p: &Parsed) -> Parsed {
        match p {
            Parsed::Event(Event::Line(l)) => Parsed::Event(Event::Line(l.clone())),
            Parsed::Event(Event::Progress(n, s)) => Parsed::Event(Event::Progress(*n, s.clone())),
            _ => unreachable!(),
        }
    }
}
