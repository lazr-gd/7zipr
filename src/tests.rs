//! Pruebas de la app completa: la pantalla sin ventana y 7-Zip de verdad.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use rune::{Env, Key, KeyEvent, Mods, Runtime, TextEdit};

use crate::app::{App, Slot};
use crate::catalog::{COMMANDS, FLAGS, GROUPS, find};
use crate::form::Value;
use crate::view::view;

const SECRET: &str = "Cláve ñ-1 secreta";

fn window(app: App) -> Runtime<App> {
    let mut rt = Runtime::new(app, view, (1180.0, 2400.0), Env::new(true, 1.0));
    rt.frame(0.0);
    rt
}

fn press(rt: &mut Runtime<App>, key: Key, mods: Mods) {
    rt.key(KeyEvent { key, mods });
    rt.frame(0.0);
    rt.frame(0.0);
}

/// Con el portapapeles de prueba de Rune, que recibe lo mismo que recibiría el de Windows.
#[test]
fn la_contrasena_no_llega_al_portapapeles() {
    let ctrl = Mods { cmd: true, ctrl: true, ..Mods::default() };
    for revealed in [false, true] {
        let clipboard = rune::clipboard::memory();
        clipboard.set_text("lo de antes");
        let mut rt = window(App::default());
        rt.use_clipboard(&clipboard);
        rt.click("password");
        rt.frame(0.0);
        for c in ["C", "l", "a", "v", "e"] {
            rt.key(KeyEvent { key: Key::Text(c.into()), mods: Mods::default() });
            rt.frame(0.0);
        }
        assert_eq!(rt.state.password.text, "Clave", "el campo recibe lo que se escribe");
        assert!(rt.state.form().wants_password);
        if revealed {
            rt.click("reveal");
            rt.frame(0.0);
            assert!(rt.state.revealed);
            rt.click("password");
            rt.frame(0.0);
        }
        for key in ['a', 'c', 'x', 'a', 'c'] {
            press(&mut rt, Key::Command(key), ctrl);
            assert_eq!(clipboard.text().as_deref().map(String::as_str), Some("lo de antes"), "Ctrl+{key}, visible: {revealed}");
        }
        press(&mut rt, Key::Insert, ctrl);
        assert_eq!(clipboard.text().as_deref().map(String::as_str), Some("lo de antes"), "Ctrl+Insert, visible: {revealed}");
        assert_eq!(rt.state.password.text, "Clave", "cortar tampoco la borra");
        // Tampoco la lee un lector de pantalla ni otra app por accesibilidad.
        assert!(!rt.accessibility_json().to_string().contains("Clave"), "visible: {revealed}");
        // Y copiar el comando tampoco la lleva.
        rt.update(|s, _| s.form_mut().archive = TextEdit::new("a.7z"));
        rt.frame(0.0);
        rt.click("copy");
        rt.frame(0.0);
        assert_eq!(clipboard.text().as_deref().map(String::as_str), Some("7z a -p a.7z"));
    }
}

#[test]
fn la_contrasena_se_tapa_y_se_olvida() {
    let mut s = App::default();
    s.password = TextEdit::new(SECRET).secure();
    s.password_changed();
    s.reveal(true);
    s.select_command("x");
    assert!(s.password.text.is_empty() && !s.revealed, "no pasa a otro comando");
    s.select_command("a");
    s.form_mut().archive = TextEdit::new("a.7z");
    s.form_mut().files = TextEdit::new("x");
    assert!(s.problem().is_some(), "sin ella no se comprime por descuido sin cifrar");
    s.clear_flag("p");
    assert!(s.program.is_none() || s.problem().is_none());
}

/// Cada flag del catálogo tiene su control en la pantalla de algún comando.
#[test]
fn todas_las_flags_estan_en_pantalla() {
    let mut missing: Vec<&str> = FLAGS.iter().map(|f| f.id).collect();
    let mut rt = window(App::default());
    for c in COMMANDS {
        for format in ["7z", "zip", "tar", "wim"] {
            for (group, _) in GROUPS {
                if missing.is_empty() || !FLAGS.iter().any(|f| f.group == *group && missing.contains(&f.id) && f.applies(c.code, format)) {
                    continue;
                }
                rt.update(|s, _| {
                    s.select_command(c.code);
                    *s.edit(Slot { cmd: c.code, id: "t", index: 0 }) = TextEdit::new(format);
                    s.group = group;
                });
                rt.frame(0.0);
                missing.retain(|id| rt.find(&format!("flag-{id}")).is_none());
            }
        }
    }
    assert!(missing.is_empty(), "sin control: {missing:?}");
}

#[test]
fn se_quita_una_flag_desde_el_comando() {
    let mut rt = window(App::default());
    rt.update(|s, _| s.choose(find("mx"), "9"));
    rt.frame(0.0);
    rt.click("chip-mx");
    rt.frame(0.0);
    assert!(rt.state.form().values.is_empty());
}

struct Folder(PathBuf);
impl Folder {
    fn new(name: &str) -> Folder {
        let p = std::env::temp_dir().join(format!("7zipr prueba {name} {}", std::process::id()));
        std::fs::create_dir_all(&p).unwrap();
        Folder(p)
    }
    fn path(&self, name: &str) -> String { self.0.join(name).display().to_string() }
}
impl Drop for Folder {
    fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); }
}

fn app(cmd: &'static str, archive: &str, files: &str, password: &str) -> App {
    let mut s = App::default();
    s.select_command(cmd);
    s.form_mut().archive = TextEdit::new(archive);
    s.form_mut().files = TextEdit::new(files);
    s.password = TextEdit::new(password).secure();
    s.password_changed();
    s
}

/// Espera a que se cumpla algo, recogiendo lo que diga 7-Zip.
fn until(s: &mut App, done: impl Fn(&App) -> bool) {
    let end = Instant::now() + Duration::from_secs(30);
    while !done(s) {
        assert!(Instant::now() < end, "7-Zip no respondió: {:?}", s.run.as_ref().map(|r| &r.lines));
        s.poll();
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn run(s: &mut App) -> Option<i32> {
    assert_eq!(s.problem(), None);
    s.execute(true);
    assert_eq!(s.error, None);
    until(s, |s| !s.running());
    s.run.as_ref().unwrap().finished.unwrap()
}

fn log(s: &App) -> String { s.run.as_ref().unwrap().lines.iter().cloned().collect::<Vec<_>>().join("\n") }

#[test]
fn ciclo_con_contrasena() {
    let dir = Folder::new("ciclo");
    let (archive, source) = (dir.path("copia ñ.7z"), dir.path("uno.txt"));
    std::fs::write(&source, "hola").unwrap();

    let mut s = app("a", &archive, &source, SECRET);
    s.choose(find("mhe"), "on");
    assert_eq!(run(&mut s), Some(0), "{}", log(&s));
    assert!(s.password.text.is_empty(), "se olvida al terminar");
    assert!(!log(&s).contains(SECRET));

    let mut s = app("t", &archive, "", "otra");
    assert_eq!(run(&mut s), Some(2), "una clave incorrecta no abre");
    assert_eq!(s.password.text, "otra", "se conserva para corregirla");

    let mut s = app("l", &archive, "", "");
    s.execute(true);
    until(&mut s, |s| !s.running());
    assert!(s.run.as_ref().unwrap().needs_password && !log(&s).contains("uno.txt"));

    // Añadir a un archivo ya cifrado hace que 7-Zip pregunte dos veces.
    let second = dir.path("dos.txt");
    std::fs::write(&second, "adiós").unwrap();
    assert_eq!(run(&mut app("a", &archive, &second, SECRET)), Some(0));
    for (cmd, files) in [("rn", "dos.txt\ntres.txt"), ("d", "uno.txt"), ("t", ""), ("l", "")] {
        let mut s = app(cmd, &archive, files, SECRET);
        assert_eq!(run(&mut s), Some(0), "{cmd}: {}", log(&s));
        assert!(cmd != "l" || log(&s).contains("tres.txt") && !log(&s).contains("uno.txt"));
    }

    // Sin salida normal la pregunta no se ve; la contraseña llega igual.
    let mut s = app("x", &archive, "", SECRET);
    s.form_mut().values.insert("bso", Value::One("0"));
    s.form_mut().values.insert("o", Value::Text(TextEdit::new(dir.path("salida con espacio\\"))));
    assert_eq!(run(&mut s), Some(0), "{}", log(&s));
    assert_eq!(std::fs::read_to_string(dir.0.join("salida con espacio/tres.txt")).unwrap(), "adiós");
}

#[test]
fn entrada_y_salida_estandar() {
    let dir = Folder::new("flujos");
    std::fs::write(dir.path("origen"), "contenido").unwrap();
    let mut s = app("a", &dir.path("f.7z"), "", "");
    s.toggle(find("si"));
    *s.edit(Slot { cmd: "a", id: "si", index: 0 }) = TextEdit::new("dentro.txt");
    s.form_mut().input = TextEdit::new(dir.path("origen"));
    assert_eq!(run(&mut s), Some(0), "{}", log(&s));
    let mut s = app("x", &dir.path("f.7z"), "", "");
    s.toggle(find("so"));
    s.form_mut().output = TextEdit::new("copia.txt");
    assert_eq!(run(&mut s), Some(0), "{}", log(&s));
    assert_eq!(std::fs::read_to_string(dir.path("copia.txt")).unwrap(), "contenido");
    s.execute(true);
    assert!(s.error.is_some(), "no pisa un archivo que ya existe");
}

#[test]
fn pregunta_antes_de_reemplazar() {
    let dir = Folder::new("pregunta");
    let source = dir.path("a.txt");
    std::fs::write(&source, "viejo").unwrap();
    assert_eq!(run(&mut app("a", &dir.path("p.7z"), &source, "")), Some(0));
    for (key, expected) in [('n', "nuevo"), ('y', "viejo")] {
        std::fs::write(&source, "nuevo").unwrap();
        // Extrae junto al archivo comprimido, donde ya hay un a.txt.
        let mut s = app("x", &dir.path("p.7z"), "", "");
        s.execute(false);
        until(&mut s, |s| s.run.as_ref().unwrap().question.is_some());
        assert!(s.run.as_ref().unwrap().question.as_ref().unwrap().iter().any(|l| l.contains("a.txt")));
        s.answer(key);
        until(&mut s, |s| !s.running());
        assert_eq!(std::fs::read_to_string(&source).unwrap(), expected);
    }
}

#[test]
fn borrar_originales_pide_confirmacion() {
    let dir = Folder::new("borrar");
    let source = dir.path("a.txt");
    std::fs::write(&source, "x").unwrap();
    let mut s = app("a", &dir.path("b.7z"), &source, "");
    s.toggle(find("sdel"));
    s.execute(false);
    assert!(s.confirm_delete && s.run.is_none() && Path::new(&source).exists());
    assert_eq!(run(&mut s), Some(0));
    assert!(!Path::new(&source).exists());
}
