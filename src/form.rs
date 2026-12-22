//! Lo que se ha elegido para un comando y cómo se convierte en argumentos de 7-Zip.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use rune::TextEdit;

use crate::catalog::{FLAGS, Flag, Kind, WRITE, find, has};

/// Modificadores de `-i`, `-x`, `-ai` y `-ax`: (valor, etiqueta). El primero es el inicial.
pub const RECURSE: &[(&str, &str)] = &[("", "Subcarpetas: auto"), ("r", "Subcarpetas: sí"), ("r-", "Subcarpetas: no"), ("r0", "Subcarpetas: comodines")];
pub const SLASH: &[(&str, &str)] = &[("", "Barra: auto"), ("m", "Barra: sí"), ("m2", "Barra: comodines"), ("m-", "Barra: no")];
pub const WILDCARD: &[(&str, &str)] = &[("", "Comodines: auto"), ("w", "Comodines: sí"), ("w-", "Comodines: no")];
pub const SOURCE: &[(&str, &str)] = &[("!", "Patrón"), ("@", "Lista")];
pub const MODIFIERS: [&[(&str, &str)]; 4] = [RECURSE, SLASH, WILDCARD, SOURCE];

/// Estados de `-u`, en el orden en que se escriben.
pub const STATES: [(char, &str); 7] = [
    ('p', "Está en el archivo, fuera de tu selección"),
    ('q', "Está en el archivo, ya no en el disco"),
    ('r', "Está en el disco, no en el archivo"),
    ('x', "El del archivo es más nuevo"),
    ('y', "El del archivo es más viejo"),
    ('z', "Son iguales"),
    ('w', "No se sabe cuál es más nuevo"),
];
pub const ACTIONS: [(char, &str); 4] = [('0', "Omitir"), ('1', "Conservar"), ('2', "Comprimir"), ('3', "Anti-elemento")];
pub const UPDATE_PRESETS: [(&str, &str); 5] =
    [("Regla del comando", ""), ("Añadir", "1122222"), ("Actualizar", "1121212"), ("Solo existentes", "1101212"), ("Sincronizar", "1021212")];

#[derive(Default)]
pub struct Pattern {
    /// Posición elegida en cada lista de [`MODIFIERS`].
    pub mods: [usize; 4],
    pub text: TextEdit,
}

pub enum Value {
    On,
    One(&'static str),
    Many(Vec<&'static str>),
    Text(TextEdit),
    Optional(TextEdit),
    List(Vec<TextEdit>),
    Patterns(Vec<Pattern>),
    Update([Option<char>; 7]),
}

#[derive(Default)]
pub struct Form {
    pub archive: TextEdit,
    pub files: TextEdit,
    /// Archivo que se manda por la entrada estándar con `-si`.
    pub input: TextEdit,
    /// Archivo donde se guarda la salida estándar con `-so`.
    pub output: TextEdit,
    pub values: BTreeMap<&'static str, Value>,
    /// Este comando lleva contraseña. Sigue activo cuando la app la borra, para no comprimir
    /// después sin cifrar por descuido.
    pub wants_password: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Role {
    Program,
    Flag,
    Path,
    /// La añade la app para poder leer a 7-Zip; no hace falta en una consola.
    Auto,
    /// Recordatorio en pantalla: no se escribe en ningún comando.
    Note,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Piece {
    pub text: String,
    pub role: Role,
    /// Flag de la que sale, para poder quitarla con un clic.
    pub id: Option<&'static str>,
}

/// Las comillas no pueden formar parte de un nombre en Windows y 7-Zip no sabe escaparlas.
fn clean(text: &str) -> String { text.trim().replace('"', "") }

fn tokens(flag: &Flag, value: &Value) -> Vec<String> {
    let p = flag.prefix;
    match value {
        Value::On => vec![p.to_owned()],
        Value::One("") => vec![],
        Value::One("+") => vec![p.to_owned()],
        Value::One(v) => vec![format!("{p}{v}")],
        Value::Many(v) => v.iter().map(|x| format!("{p}{x}")).collect(),
        Value::Text(t) => Some(clean(&t.text)).filter(|t| !t.is_empty()).map(|t| format!("{p}{t}")).into_iter().collect(),
        Value::Optional(t) => vec![format!("{p}{}", clean(&t.text))],
        Value::List(v) => {
            let texts = v.iter().map(|t| clean(&t.text)).filter(|t| !t.is_empty());
            if flag.kind == Kind::Chain {
                texts.enumerate().map(|(i, t)| format!("{p}{i}={t}")).collect()
            } else {
                texts.map(|t| format!("{p}{t}")).collect()
            }
        }
        Value::Patterns(v) => v
            .iter()
            .filter(|x| !clean(&x.text.text).is_empty())
            .map(|x| {
                let mods: String = MODIFIERS.iter().zip(x.mods).map(|(list, at)| list[at].0).collect();
                format!("{p}{mods}{}", clean(&x.text.text))
            })
            .collect(),
        Value::Update(v) if v.iter().all(Option::is_none) => vec![],
        Value::Update(v) => vec![format!("{p}{}", STATES.iter().zip(v).filter_map(|((s, _), a)| a.map(|a| format!("{s}{a}"))).collect::<String>())],
    }
}

/// Si el comando trabaja sobre un archivo comprimido.
pub fn has_archive(cmd: &str) -> bool { !has("h b i", cmd) }

impl Form {
    pub fn text(&self, id: &str) -> String {
        match self.values.get(id) {
            Some(Value::Text(t) | Value::Optional(t)) => clean(&t.text),
            Some(Value::One(v)) => (*v).to_owned(),
            _ => String::new(),
        }
    }

    /// Cuántas piezas del comando salen de esta flag.
    pub fn used(&self, flag: &Flag) -> usize {
        if flag.id == "p" { self.wants_password as usize } else { self.values.get(flag.id).map_or(0, |v| tokens(flag, v).len()) }
    }

    fn on(&self, id: &str, cmd: &str) -> bool {
        let f = find(id);
        f.applies(cmd, &self.format()) && self.used(f) > 0
    }

    /// Formato con el que se decide qué opciones sirven: el elegido o el de la extensión.
    pub fn format(&self) -> String {
        let chosen = self.text("t").to_lowercase();
        if !chosen.is_empty() {
            return chosen;
        }
        let archive = clean(&self.archive.text).to_lowercase();
        let ext = Path::new(&archive).extension().and_then(|e| e.to_str()).unwrap_or("");
        match ext {
            "zip" | "tar" | "xz" | "wim" => ext,
            "gz" | "tgz" => "gzip",
            "bz2" | "tbz2" => "bzip2",
            "txz" => "xz",
            _ => "7z",
        }
        .to_owned()
    }

    pub fn lines(&self) -> Vec<String> { self.files.text.lines().map(clean).filter(|l| !l.is_empty()).collect() }

    /// El comando completo, pieza a pieza y en el orden que exige 7-Zip.
    pub fn command(&self, cmd: &str) -> Vec<Piece> {
        let format = self.format();
        let piece = |text: String, role, id| Piece { text, role, id };
        let mut out = vec![piece("7z".into(), Role::Program, None), piece(cmd.into(), Role::Program, None)];
        let (mut list, mut stop) = (Vec::new(), Vec::new());
        for f in FLAGS.iter().filter(|f| f.applies(cmd, &format)) {
            if f.id == "p" {
                // Al crear, `-p` sin texto hace que 7-Zip pida la contraseña. Al abrir significaría
                // «contraseña vacía»: ahí se omite y 7-Zip la pide si le hace falta.
                match (self.wants_password, has("a u", cmd)) {
                    (true, true) => out.push(piece("-p".into(), Role::Flag, Some("p"))),
                    (true, false) => out.push(piece("con contraseña".into(), Role::Note, Some("p"))),
                    _ => {}
                }
                continue;
            }
            let Some(v) = self.values.get(f.id) else { continue };
            let made = tokens(f, v).into_iter().map(|t| piece(t, Role::Flag, Some(f.id)));
            match f.id {
                "lf" => list.extend(made),
                "stop" => stop.extend(made),
                _ => out.extend(made),
            }
        }
        // Lo que la app necesita para leer la salida; se respeta lo que hayas elegido tú.
        if !self.on("ad", cmd) {
            if !self.on("scc", cmd) {
                out.push(piece("-sccUTF-8".into(), Role::Auto, None));
            }
            if !self.on("bsp", cmd) && !self.on("bd", cmd) {
                out.push(piece(if self.on("so", cmd) { "-bsp2" } else { "-bsp1" }.into(), Role::Auto, None));
            }
        }
        let files: Vec<Piece> = if cmd == "i" { vec![] } else { self.lines().into_iter().map(|l| piece(l, Role::Path, None)).collect() };
        if stop.is_empty() && files.iter().any(|f| f.text.starts_with('-')) {
            stop.push(piece("--".into(), Role::Flag, None));
        }
        let mut archive = clean(&self.archive.text);
        if archive.starts_with(['-', '@']) {
            archive.insert_str(0, ".\\");
        }
        let archive = (has_archive(cmd) && !self.on("an", cmd) && !archive.is_empty()).then(|| piece(archive, Role::Path, None));
        // `--` desactiva también las listas, así que la lista va antes; y 7-Zip toma como archivo
        // comprimido lo primero que encuentra, así que ese va antes que la lista.
        if list.is_empty() {
            out.extend(stop);
            out.extend(archive);
        } else {
            out.extend(archive);
            out.extend(list);
            out.extend(stop);
        }
        out.extend(files);
        out
    }

    /// Argumentos que recibe el proceso, sin el nombre del programa.
    pub fn args(&self, cmd: &str) -> Vec<String> {
        self.command(cmd).into_iter().skip(1).filter(|p| p.role != Role::Note).map(|p| p.text).collect()
    }

    /// El comando para pegar en una consola. Nunca lleva la contraseña: 7-Zip la pedirá.
    pub fn shell(&self, cmd: &str) -> String {
        let pieces = self.command(cmd);
        pieces.iter().filter(|p| !matches!(p.role, Role::Note | Role::Auto)).map(|p| quote(&p.text)).collect::<Vec<_>>().join(" ")
    }

    /// Lo primero que impide ejecutar el comando, si hay algo.
    pub fn problem(&self, cmd: &str, password: &str) -> Option<&'static str> {
        if self.on("help", cmd) {
            return None;
        }
        let leaks = |t: &str| t.get(..2).is_some_and(|p| p.eq_ignore_ascii_case("-p")) && t.len() > 2;
        if let Some(Value::List(raw)) = self.values.get("raw")
            && raw.iter().any(|t| leaks(&clean(&t.text)))
        {
            return Some("Escribe la contraseña en su campo: en «Texto adicional» quedaría a la vista.");
        }
        if has_archive(cmd) && clean(&self.archive.text).is_empty() && !self.on("an", cmd) {
            return Some("Falta el archivo comprimido.");
        }
        // Sin nombres, 7-Zip usa todo lo que haya: en Eliminar vaciaría el archivo comprimido.
        let named = !self.files.text.trim().is_empty() || self.on("lf", cmd) || self.on("i", cmd) || self.on("si", cmd);
        if has("a u d rn h", cmd) && !named {
            return Some("Falta indicar los archivos.");
        }
        if cmd == "rn" && !self.on("lf", cmd) && self.lines().len() % 2 == 1 {
            return Some("Cada nombre necesita debajo su nombre nuevo.");
        }
        let encrypts = self.text("mhe") == "on" && self.on("mhe", cmd) || self.on("mem", cmd);
        if has("a u", cmd) && encrypts && !self.wants_password {
            return Some("Para cifrar hace falta una contraseña.");
        }
        if self.on("si", cmd) && clean(&self.input.text).is_empty() {
            return Some("Elige el archivo que se envía por la entrada estándar.");
        }
        if self.on("so", cmd) && clean(&self.output.text).is_empty() {
            return Some("Elige dónde guardar la salida estándar.");
        }
        if !self.wants_password || !find("p").applies(cmd, "") {
            return None;
        }
        if password.is_empty() {
            return Some("Escribe la contraseña o quítala del comando.");
        }
        if password.contains(['\r', '\n', '\0']) {
            return Some("La contraseña no puede tener saltos de línea.");
        }
        if self.on("si", cmd) {
            return Some("-si y la contraseña usan la misma entrada: quita una de las dos.");
        }
        if self.on("ad", cmd) {
            return Some("Con -ad la contraseña se escribe en la ventana de 7-Zip: quítala de aquí.");
        }
        if !password.is_ascii() && self.on("scc", cmd) && self.text("scc") != "UTF-8" {
            return Some("Con acentos en la contraseña, deja -scc en Auto o UTF-8.");
        }
        None
    }

    /// Veces que hay que mandar la contraseña sin esperar a que la pidan: con `-bso0` la
    /// pregunta no se ve.
    pub fn blind(&self, cmd: &str) -> usize {
        match (self.wants_password && self.text("bso") == "0", has(WRITE, cmd)) {
            (false, _) => 0,
            (true, true) => 2,
            (true, false) => 1,
        }
    }

    /// Las rutas relativas, y lo extraído sin carpeta de destino, parten de la carpeta del
    /// archivo comprimido.
    pub fn folder(&self) -> Option<PathBuf> {
        let path = PathBuf::from(clean(&self.archive.text));
        path.parent().filter(|p| p.is_absolute() && p.is_dir()).map(Path::to_owned)
    }

    pub fn redirect(&self, id: &str, cmd: &str) -> Option<PathBuf> {
        let edit = if id == "si" { &self.input } else { &self.output };
        self.on(id, cmd).then(|| {
            let path = PathBuf::from(clean(&edit.text));
            self.folder().map_or(path.clone(), |f| f.join(path))
        })
    }

    pub fn deletes_sources(&self, cmd: &str) -> bool { self.on("sdel", cmd) }

    pub fn dialog(&self, cmd: &str) -> bool { self.on("ad", cmd) }

    pub fn clear(&mut self, id: &'static str) {
        self.values.remove(id);
    }
}

fn quote(text: &str) -> String {
    let plain = |c: char| c.is_alphanumeric() || "-_./\\:=*?!+~#".contains(c);
    if text.chars().all(plain) { text.to_owned() } else { format!("\"{text}\"") }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn form(archive: &str, files: &str, values: Vec<(&'static str, Value)>) -> Form {
        Form { archive: TextEdit::new(archive), files: TextEdit::new(files), values: values.into_iter().collect(), ..Form::default() }
    }
    fn text(t: &str) -> Value { Value::Text(TextEdit::new(t)) }

    #[test]
    fn orden_de_los_argumentos() {
        let f = form(r"D:\a b.7z", "uno\n-dos", vec![("mx", Value::One("9")), ("lf", text("lista.txt"))]);
        assert_eq!(f.args("a"), ["a", "-mx=9", "-sccUTF-8", "-bsp1", r"D:\a b.7z", "@lista.txt", "--", "uno", "-dos"]);
        assert_eq!(f.shell("a"), "7z a -mx=9 \"D:\\a b.7z\" \"@lista.txt\" -- uno -dos");
        let f = form("a.7z", "uno", vec![("stop", Value::On), ("an", Value::On)]);
        assert_eq!(f.args("a"), ["a", "-an", "-sccUTF-8", "-bsp1", "--", "uno"]);
    }

    #[test]
    fn cada_tipo_de_flag() {
        let pattern = Pattern { mods: [1, 2, 0, 0], text: TextEdit::new("*.tmp") };
        let values = vec![
            ("mch", Value::List(vec![TextEdit::new("BCJ2"), TextEdit::new("LZMA2:d=64m")])),
            ("v", Value::List(vec![TextEdit::new("10m"), TextEdit::new(""), TextEdit::new("5m")])),
            ("x", Value::Patterns(vec![pattern])),
            ("snl", Value::One("+")),
            ("snh", Value::One("-")),
            ("sfx", Value::Optional(TextEdit::new(""))),
            ("upd", Value::Update([Some('1'), Some('0'), None, None, None, None, Some('2')])),
        ];
        let args = form("a.7z", "x", values).args("a");
        for t in ["-m0=BCJ2", "-m1=LZMA2:d=64m", "-v10m", "-v5m", "-xrm2!*.tmp", "-snl", "-snh-", "-sfx", "-up1q0w2"] {
            assert!(args.contains(&t.to_owned()), "{t} en {args:?}");
        }
    }

    #[test]
    fn el_catalogo_es_coherente() {
        for (i, f) in FLAGS.iter().enumerate() {
            assert!(FLAGS[..i].iter().all(|o| o.id != f.id), "{} repetida", f.id);
            assert_eq!(matches!(f.kind, Kind::One | Kind::Many), !f.options.is_empty(), "{}", f.id);
        }
        for c in crate::catalog::COMMANDS {
            for id in c.essential.split(' ') {
                assert!(find(id).applies(c.code, "7z") || find(id).applies(c.code, "zip"), "{id} en {}", c.code);
            }
        }
    }

    #[test]
    fn la_contrasena_no_entra_en_ningun_comando() {
        let mut f = form("a.7z", "x", vec![]);
        f.wants_password = true;
        for cmd in ["a", "u", "d", "rn", "x", "e", "l", "t"] {
            assert_eq!(f.args(cmd).contains(&"-p".to_owned()), has("a u", cmd), "{cmd}");
            assert!(f.args(cmd).iter().all(|t| !t.contains("contraseña")));
            assert_eq!(f.problem(cmd, "").is_some(), true, "sin contraseña no se ejecuta {cmd}");
        }
        for leak in ["-pSecreta", "-Psecreta"] {
            let f = form("a.7z", "x", vec![("raw", Value::List(vec![TextEdit::new(leak)]))]);
            assert!(f.problem("a", "").is_some(), "{leak}");
        }
    }

    #[test]
    fn lo_que_no_se_puede_ejecutar() {
        assert!(form("a.7z", "", vec![]).problem("d", "").is_some(), "vaciaría el archivo");
        assert!(form("a.7z", "uno", vec![]).problem("rn", "").is_some());
        assert!(form("a.7z", "uno", vec![("mhe", Value::One("on"))]).problem("a", "").is_some());
        assert!(form("a.zip", "uno", vec![("mem", Value::One("AES256"))]).problem("a", "").is_some());
        assert!(form("a.7z", "uno", vec![]).problem("a", "").is_none());
        assert!(form("a.7z", "", vec![]).problem("x", "").is_none());
        let mut f = form("a.7z", "", vec![("si", Value::Optional(TextEdit::new("n")))]);
        f.input = TextEdit::new("dato");
        assert!(f.problem("a", "").is_none());
        f.wants_password = true;
        assert!(f.problem("a", "clave").is_some());
    }
}
