//! Lo que se ve. Toda la pantalla sale del estado de [`App`].

use rune::{Color, Cursor, Cx, El, GrowthSpec, ScrollSpec, SurfaceFit, TextEdit, TextStyle, Tx, col, el, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize, IconButton, IconButtonVariant, Kit, Progress, State, Switch, TextArea, TextInput, glyphs};

use crate::app::{App, Browse, PRESETS, Run, Slot};
use crate::catalog::{COMMANDS, FLAGS, Flag, GROUPS, Kind, SECTIONS, has};
use crate::form::{ACTIONS, MODIFIERS, Role, STATES, UPDATE_PRESETS, Value, has_archive};
use crate::runner;

/// Rune trabaja en color lineal. La curva sRGB lleva una potencia de 2,4 y `powf` no se puede usar
/// al compilar: x^2,4 = x² · ⁵√x², y la raíz sale por el método de Newton.
const fn linear(byte: u8) -> f32 {
    let v = byte as f32 / 255.0;
    if v <= 0.04045 {
        return v / 12.92;
    }
    let x = (v + 0.055) / 1.055;
    let (mut root, mut i) = (1.0f32, 0);
    while i < 20 {
        root = (4.0 * root + x * x / (root * root * root * root)) / 5.0;
        i += 1;
    }
    x * x * root
}

const fn rgb(hex: u32) -> Color {
    let [_, r, g, b] = hex.to_be_bytes();
    Color { r: linear(r), g: linear(g), b: linear(b), a: 1.0 }
}

const BACKGROUND: Color = rgb(0x111214);
const PANEL: Color = rgb(0x1c1d20);
const BAR: Color = rgb(0x25262a);
const LINE: Color = rgb(0x3a3b40);
const SELECTED: Color = rgb(0x34353a);
const PRESSED: Color = rgb(0x3f414a);
const INK: Color = rgb(0xf4f4f5);
const SOFT: Color = rgb(0xc0c2c8);
const MUTED: Color = rgb(0xa6a8ae);
const BLUE: Color = rgb(0x8ab0ff);
const CHIP: Color = rgb(0x2d3a5c);
const CHIP_INK: Color = rgb(0xc5d6ff);
const AMBER: Color = rgb(0xf0c274);
const RED: Color = rgb(0xff9a8f);
const GREEN: Color = rgb(0x8fd6a3);

fn kit() -> Kit {
    let mut k = Kit::neutral(true);
    let c = &mut k.c;
    (c.page, c.bg_base, c.bg_deep) = (BACKGROUND, PANEL, BACKGROUND);
    (c.text_base, c.text_muted, c.text_faint) = (INK, MUTED, MUTED);
    (c.border_base, c.border_weak, c.border_strong) = (LINE, LINE, LINE);
    (c.hover, c.pressed) = (BAR, PRESSED);
    k
}

fn label(t: impl Into<String>, style: TextStyle, color: Color) -> El { text(t.into()).font(style).color(color) }

fn line_h() -> El { el().w_full().h(1.0).fill(LINE) }
fn line_v() -> El { el().w(1.0).h_full().fill(LINE) }

/// Compara sin mayúsculas ni acentos: «metodo» encuentra «Método».
fn fold(t: &str) -> String {
    let plain = |c| match c {
        'á' => 'a',
        'é' => 'e',
        'í' => 'i',
        'ó' => 'o',
        'ú' | 'ü' => 'u',
        'ñ' => 'n',
        c => c,
    };
    t.to_lowercase().chars().map(plain).collect()
}

pub fn view(s: &App, _: &mut Cx<App>) -> El {
    let k = &kit();
    let main = col().grow(1.0).shrink().min_w(0.0).h_full()
        .child(header(s, k))
        .child(line_h())
        .child(row().grow(1.0).shrink().min_h(0.0).w_full().items_stretch().child(groups(s, k)).child(line_v()).child(options(s, k)))
        .children(s.run.as_ref().map(|r| output(r, k)))
        .child(line_h())
        .child(command_bar(s, k));
    row().w_full().h_full().items_stretch().fill(BACKGROUND)
        .child(sidebar(s, k))
        .child(line_v())
        .child(main)
        .on_drop_files(move |s: &mut App, files, _| s.dropped(files))
}

fn sidebar(s: &App, k: &Kit) -> El {
    let mut bar = col().w(212.0).h_full().fill(PANEL).px(10.0).py(16.0).gap(2.0)
        .child(
            row().gap(10.0).center_y().ml(6.0).mb(6.0)
                .children(s.logo.as_ref().map(|i| el().size(26.0, 26.0).pixels_fit(i.pixels(), SurfaceFit::Fit).a11y_hidden()))
                .child(label("7zipr", k.ty.body_medium, INK)),
        );
    for (title, codes) in SECTIONS {
        bar = bar.child(label(*title, k.ty.small, MUTED).ml(8.0).mt(12.0).mb(4.0));
        for c in COMMANDS.iter().filter(|c| codes.contains(&c.code)) {
            let on = c.code == s.cmd;
            bar = bar.child(
                nav(&format!("cmd-{}", c.code), on)
                    .label(format!("{}: {}", c.name, c.about))
                    .child(label(c.code, k.ty.mono, if on { BLUE } else { MUTED }).w(26.0))
                    .child(label(c.name, k.ty.ui, if on { INK } else { SOFT }))
                    .on_press(move |s: &mut App| s.select_command(c.code)),
            );
        }
    }
    bar
}

/// Fila que se puede elegir en una lista lateral.
fn nav(key: &str, on: bool) -> El {
    let e = row().key(key).w_full().h(30.0).px(8.0).gap(4.0).center_y().radius(6.0).cursor(Cursor::Pointer).role("button").focusable(true);
    if on { e.fill(SELECTED) } else { e.hover(BAR) }
}

fn small(name: &str, variant: ButtonVariant) -> Button { Button::new(name).variant(variant).control_size(ControlSize::Regular) }

fn header(s: &App, k: &Kit) -> El {
    let command = COMMANDS.iter().find(|c| c.code == s.cmd).expect("comando del catálogo");
    let form = s.form();
    let format = form.format();
    let search = TextInput::new(&s.search).label("Buscar opción o flag").placeholder("Buscar opción o flag").leading_icon(&glyphs::SEARCH)
        .width(Some(260.0)).on_edit(move |s: &mut App| &mut s.search);
    let search = if s.search.text.is_empty() { search } else { search.clear_button() };
    let title = row().w_full().center_y().gap(16.0)
        .child(
            col().grow(1.0).shrink().min_w(0.0).gap(2.0)
                .child(label(command.name, k.ty.body_medium, INK))
                .child(label(command.about, k.ty.ui, MUTED)),
        )
        .child(search.build(k).key("search"));
    let mut top = col().w_full().px(20.0).py(14.0).gap(10.0).child(title);
    let caption = |t: &'static str| label(t, k.ty.ui, SOFT).w(150.0);
    if has_archive(s.cmd) {
        let (name, hint) = if s.cmd == "a" { ("Guardar como", r"D:\Copias\fotos.7z") } else { ("Archivo comprimido", r"D:\Descargas\archivo.7z") };
        top = top.child(path_row(caption(name), name, hint, &form.archive, Browse::Archive, k).key("archive"));
    }
    if s.cmd != "i" {
        let (name, hint) = match s.cmd {
            "a" | "u" => ("Archivos y carpetas", "Una ruta por línea, o arrastra aquí"),
            "d" => ("Elementos que se borran", "Una ruta o patrón por línea"),
            "rn" => ("Pares de nombres", "Nombre actual y, en la línea siguiente, el nuevo"),
            "h" => ("Archivos", "Una ruta por línea, o arrastra aquí"),
            "b" => ("Iteraciones", "Vacío: una"),
            _ => ("Solo estos elementos", "Vacío: todo el contenido"),
        };
        let area = TextArea::new(&form.files).label(name).placeholder(hint).width(None).auto_grow(if s.cmd == "b" { 1 } else { 2 }, 5)
            .return_inserts_newline(true).on_edit(move |s: &mut App| &mut s.form_mut().files).build(k).key("files");
        let mut line = row().w_full().gap(8.0).items_start().child(caption(name).mt(6.0)).child(col().grow(1.0).shrink().min_w(0.0).child(area));
        if has("a u h", s.cmd) {
            line = line.child(
                col().w(96.0).gap(6.0).items_stretch()
                    .child(small("Archivos…", ButtonVariant::Neutral).on_press_tx(move |s: &mut App, tx| s.browse(Browse::Files, tx)).build(k))
                    .child(small("Carpeta…", ButtonVariant::Neutral).on_press_tx(move |s: &mut App, tx| s.browse(Browse::Folder, tx)).build(k)),
            );
        }
        top = top.child(line);
    }
    let on = |id: &str| FLAGS.iter().any(|f| f.id == id && f.applies(s.cmd, &format) && form.used(f) > 0);
    if on("si") {
        top = top.child(path_row(caption("Entrada (-si)"), "Entrada", "Archivo que recibe 7-Zip", &form.input, Browse::Input, k).key("input"));
    }
    if on("so") {
        top = top.child(path_row(caption("Salida (-so)"), "Salida", "Archivo nuevo con lo que escribe 7-Zip", &form.output, Browse::Output, k).key("output"));
    }
    top
}

fn path_row(caption: El, name: &str, hint: &str, edit: &TextEdit, what: Browse, k: &Kit) -> El {
    let input = TextInput::new(edit).label(name).placeholder(hint).width(None).on_edit(move |s: &mut App| {
        let form = s.form_mut();
        match what {
            Browse::Input => &mut form.input,
            Browse::Output => &mut form.output,
            _ => &mut form.archive,
        }
    });
    row().w_full().gap(8.0).center_y().child(caption)
        .child(col().grow(1.0).shrink().min_w(0.0).child(input.build(k)))
        .child(small("Examinar…", ButtonVariant::Neutral).on_press_tx(move |s: &mut App, tx| s.browse(what, tx)).build(k).w(96.0))
}

fn in_group(f: &Flag, group: &str, cmd: &str) -> bool {
    if group == "ess" { COMMANDS.iter().any(|c| c.code == cmd && has(c.essential, f.id)) } else { f.group == group }
}

fn groups(s: &App, k: &Kit) -> El {
    let (form, format) = (s.form(), s.form().format());
    let searching = !s.search.text.trim().is_empty();
    let mut list = col().key("groups").w_full().px(10.0).py(12.0).gap(2.0);
    for (id, name) in GROUPS {
        let members = || FLAGS.iter().filter(|f| in_group(f, id, s.cmd) && f.applies(s.cmd, &format));
        if members().next().is_none() {
            continue;
        }
        let on = !searching && *id == s.group;
        let used = if *id == "ess" { 0 } else { members().filter(|f| form.used(f) > 0).count() };
        let mut item = nav(&format!("group-{id}"), on).label(*name)
            .child(label(*name, k.ty.ui, if on { INK } else { SOFT }).grow(1.0))
            .on_press(move |s: &mut App| {
                s.group = id;
                s.search = TextEdit::new("");
            });
        if used > 0 {
            item = item.child(label(used.to_string(), k.ty.small_medium, BLUE));
        }
        list = list.child(item);
    }
    if s.cmd == "a" {
        list = list.child(label("Perfiles", k.ty.small, MUTED).ml(8.0).mt(16.0).mb(4.0));
        for name in PRESETS {
            list = list.child(nav(&format!("preset-{name}"), false).label(name).child(label(name, k.ty.ui, SOFT)).on_press(move |s: &mut App| s.preset(name)));
        }
    }
    let area = col().key("groups-scroll").w_full().h_full().scroll(ScrollSpec::default()).child(list);
    col().w(196.0).h_full().child(k.scroll_bar(area).grow(1.0).shrink().min_h(0.0))
}

fn options(s: &App, k: &Kit) -> El {
    let format = s.form().format();
    let query = fold(s.search.text.trim());
    let hit = |f: &&Flag| if query.is_empty() { in_group(f, s.group, s.cmd) } else { fold(&format!("{} {} {}", f.name, f.help, f.prefix)).contains(&query) };
    let (shown, hidden): (Vec<_>, Vec<_>) = FLAGS.iter().filter(hit).partition(|f| f.applies(s.cmd, &format));
    let mut list = col().key("options").w_full().px(20.0).py(8.0);
    if shown.is_empty() {
        list = list.child(label("Ninguna opción de este comando coincide con la búsqueda.", k.ty.ui, MUTED).py(16.0));
    }
    for (i, f) in shown.into_iter().enumerate() {
        if i > 0 {
            list = list.child(el().w_full().h(1.0).fill(BAR));
        }
        list = list.child(option(s, f, k));
    }
    if !hidden.is_empty() {
        let mut names: Vec<_> = hidden.iter().map(|f| f.prefix.trim_end_matches('=')).filter(|p| !p.is_empty()).collect();
        names.dedup();
        list = list.child(label(format!("No se usan con este comando o formato: {}", names.join("  ")), k.ty.small, MUTED).wrap().w_full().py(14.0));
    }
    // La identidad incluye el grupo para que cada uno empiece arriba.
    let area = col().key(format!("options-{}-{}", s.cmd, s.group)).w_full().h_full().scroll(ScrollSpec::default()).child(list);
    col().grow(1.0).shrink().min_w(0.0).h_full().child(k.scroll_bar(area).grow(1.0).shrink().min_h(0.0))
}

fn syntax(f: &Flag) -> String {
    let tail = match f.kind {
        _ if f.id == "raw" => return String::new(),
        Kind::Switch => "",
        Kind::Optional => "[…]",
        Kind::Chain => "{N}=…",
        _ => "…",
    };
    format!("{}{tail}", f.prefix)
}

fn option(s: &App, f: &'static Flag, k: &Kit) -> El {
    let form = s.form();
    let value = form.values.get(f.id);
    let slot = |index| Slot { cmd: s.cmd, id: f.id, index };
    let mut name = row().gap(8.0).center_y().child(label(f.name, k.ty.ui_medium, INK)).child(label(syntax(f), k.ty.mono, BLUE));
    if f.undocumented {
        name = name.child(label("no documentada", k.ty.small, AMBER));
    }
    let about = col().grow(1.0).shrink().min_w(200.0).gap(3.0).child(name).child(label(f.help, k.ty.ui, MUTED).wrap().w_full());
    let pick = |on: bool, name: &str| small(name, ButtonVariant::GhostMuted).pressed(on);
    let field = |edit, index| {
        let slot = slot(index);
        TextInput::new(edit).label(f.name).placeholder(f.hint).on_edit(move |s: &mut App| s.edit(slot))
    };
    let line = |control: El| row().w_full().gap(20.0).center_y().child(about).child(control);
    let body = match f.kind {
        _ if f.id == "p" => line(password(s, k)),
        Kind::Switch | Kind::Optional => {
            let mut side = row().gap(10.0).center_y();
            if let Some(Value::Optional(t)) = value {
                side = side.child(field(t, 0).width(Some(220.0)).build(k));
            }
            line(side.child(Switch::new(value.is_some()).label(f.name).hide_label().on_toggle(move |s: &mut App| s.toggle(f)).build(k).key(format!("switch-{}", f.id))))
        }
        Kind::Text => {
            let edit = if let Some(Value::Text(t)) = value { t } else { &s.blank };
            let mut side = row().gap(8.0).center_y().child(field(edit, 0).width(Some(260.0)).build(k).key(format!("text-{}", f.id)));
            if f.id == "o" {
                side = side.child(small("Examinar…", ButtonVariant::Neutral).on_press_tx(move |s: &mut App, tx| s.browse(Browse::Destination, tx)).build(k));
            }
            line(side)
        }
        Kind::One | Kind::Many => {
            let on = |o: &str| match value {
                Some(Value::One(v)) => *v == o,
                Some(Value::Many(v)) => v.contains(&o),
                _ => o.is_empty(),
            };
            let buttons = f.options.iter().map(|(v, name)| {
                pick(on(v), name).on_press(move |s: &mut App| s.choose(f, v)).build(k).key(format!("{}-{v}", f.id))
            });
            line(row().max_w(515.0).shrink().flex_wrap().justify_end().gaps(4.0, 2.0).children(buttons))
        }
        Kind::List | Kind::Chain | Kind::Patterns => {
            let add = small("Añadir", ButtonVariant::Neutral).icon(&glyphs::PLUS).on_press(move |s: &mut App| s.add_item(f)).build(k).key(format!("add-{}", f.id));
            let mut body = col().w_full().gap(6.0).child(line(add));
            let count = match value {
                Some(Value::List(v)) => v.len(),
                Some(Value::Patterns(v)) => v.len(),
                _ => 0,
            };
            for i in 0..count {
                let prefix = if f.kind == Kind::Chain { format!("{}{i}=", f.prefix) } else { f.prefix.to_owned() };
                let mut item = row().key(format!("item-{}-{i}", f.id)).w_full().gap(8.0).center_y().child(label(prefix, k.ty.mono, BLUE).w(44.0));
                match value {
                    Some(Value::Patterns(v)) => {
                        let mut parts = row().grow(1.0).shrink().min_w(0.0).flex_wrap().gaps(4.0, 4.0).center_y();
                        for (m, options) in MODIFIERS.iter().enumerate() {
                            parts = parts.child(pick(v[i].mods[m] != 0, options[v[i].mods[m]].1).help("Clic para cambiar").on_press(move |s: &mut App| s.cycle_modifier(f.id, i, m)).build(k));
                        }
                        item = item.child(parts.child(col().grow(1.0).shrink().min_w(150.0).child(field(&v[i].text, i).width(None).build(k))));
                    }
                    Some(Value::List(v)) => item = item.child(col().grow(1.0).shrink().min_w(90.0).child(field(&v[i], i).width(None).build(k))),
                    _ => {}
                }
                let remove = IconButton::new(&glyphs::CLOSE).variant(IconButtonVariant::GhostMuted).label("Quitar").on_press(move |s: &mut App| s.remove_item(f.id, i));
                body = body.child(item.child(remove.build(k)));
            }
            body
        }
        Kind::Update => {
            let set = if let Some(Value::Update(v)) = value { *v } else { [None; STATES.len()] };
            let current: String = set.iter().flatten().collect();
            let presets = UPDATE_PRESETS.iter().map(|(name, code)| pick(current == *code, name).on_press(move |s: &mut App| s.set_update(code)).build(k));
            let mut body = col().w_full().gap(6.0).child(line(el())).child(row().w_full().flex_wrap().gaps(4.0, 2.0).children(presets));
            for (i, (state, name)) in STATES.iter().enumerate() {
                let actions = ACTIONS.iter().map(|(a, name)| pick(set[i] == Some(*a), name).on_press(move |s: &mut App| s.toggle_update(i, *a)).build(k));
                body = body.child(
                    row().w_full().gap(10.0).center_y()
                        .child(label(state.to_string(), k.ty.mono, BLUE).w(14.0))
                        .child(label(*name, k.ty.ui, SOFT).grow(1.0).shrink().min_w(0.0).truncate())
                        .child(row().gap(2.0).children(actions)),
                );
            }
            body
        }
    };
    el().key(format!("flag-{}", f.id)).w_full().py(12.0).child(body)
}

fn password(s: &App, k: &Kit) -> El {
    let (glyph, name) = if s.revealed { (&glyphs::EYE_OFF, "Ocultar contraseña") } else { (&glyphs::EYE, "Mostrar contraseña") };
    let eye = IconButton::new(glyph).variant(IconButtonVariant::GhostMuted).label(name).help(name).pressed(s.revealed)
        .on_press(move |s: &mut App| s.reveal(!s.revealed)).build(k).key("reveal");
    TextInput::new(&s.password).secure().revealed(s.revealed).label("Contraseña")
        .placeholder(if s.form().wants_password { "Escríbela para continuar" } else { "Sin contraseña" })
        .spellcheck(false).width(Some(300.0)).trailing(eye)
        .on_edit(move |s: &mut App| &mut s.password)
        .on_change(move |s: &mut App, _: &mut Tx| s.password_changed())
        .build(k)
        .key("password")
}

fn output(r: &Run, k: &Kit) -> El {
    let working = r.finished.is_none();
    let (state, color) = match r.finished {
        None if r.cancelled => ("Deteniendo…", AMBER),
        None if r.question.is_some() => ("Esperando tu respuesta", AMBER),
        None => ("En ejecución", BLUE),
        Some(_) if r.cancelled => ("Cancelado", AMBER),
        Some(_) if r.needs_password => ("Pide una contraseña: escríbela en Contraseña y vuelve a ejecutar", AMBER),
        Some(code) => (runner::meaning(code), match code { Some(0) => GREEN, Some(1) => AMBER, _ => RED }),
    };
    let mut top = row().w_full().gap(12.0).center_y()
        .child(label(r.title.clone(), k.ty.ui_medium, INK))
        .child(label(state, k.ty.ui, color).key("run-state"));
    let now = r.progress.as_ref().filter(|_| working);
    top = top.child(label(now.map_or("", |p| p.1.as_str()), k.ty.ui, MUTED).grow(1.0).shrink().min_w(0.0).truncate());
    if !r.lines.is_empty() {
        top = top.child(small("Copiar salida", ButtonVariant::Ghost).on_press_tx(move |s: &mut App, tx| {
            if let Some(r) = &s.run {
                tx.copy(r.lines.iter().map(String::as_str).collect::<Vec<_>>().join("\r\n"));
            }
        }).build(k));
    }
    if !working {
        top = top.child(IconButton::new(&glyphs::CLOSE).variant(IconButtonVariant::GhostMuted).label("Cerrar la salida").on_press(move |s: &mut App| s.run = None).build(k));
    }
    let mut panel = col().w_full().px(20.0).py(12.0).gap(10.0).fill(PANEL).child(top);
    if working && r.question.is_none() {
        panel = panel.child(Progress::new(now.map(|p| p.0 as f32 / 100.0)).label("Progreso").show_value().build(k));
    }
    if let Some(lines) = &r.question {
        const ANSWERS: [(char, &str); 6] = [('y', "Reemplazar"), ('n', "Omitir"), ('a', "Reemplazar todos"), ('s', "Omitir todos"), ('u', "Renombrar los nuevos"), ('q', "Detener")];
        let buttons = ANSWERS.iter().map(|(key, name)| small(name, ButtonVariant::Neutral).on_press(move |s: &mut App| s.answer(*key)).build(k).key(format!("answer-{key}")));
        panel = panel.child(label("Ese archivo ya existe. ¿Qué hago?", k.ty.ui_medium, INK))
            .child(col().w_full().children(lines.iter().map(|l| label(l.clone(), k.ty.mono, SOFT))))
            .child(row().w_full().flex_wrap().gaps(6.0, 6.0).children(buttons));
    } else if !r.lines.is_empty() {
        let style = k.ty.mono;
        let lines = col().key("lines").w_full().growth(GrowthSpec::default()).virtual_rows(
            r.lines.len(),
            18.0,
            |s: &App, i| s.run.as_ref().map_or(i, |r| r.dropped + i).to_string().into(),
            move |s: &App, i| {
                let t = s.run.as_ref().and_then(|r| r.lines.get(i)).cloned().unwrap_or_default();
                label(t, style, SOFT).selectable(true).wrap().w_full()
            },
        );
        let area = col().key("log").w_full().h_full().scroll(ScrollSpec::stick_bottom()).child(lines);
        panel = panel.child(col().w_full().h(170.0).child(k.scroll_bar(area).grow(1.0).shrink().min_h(0.0)));
    }
    col().w_full().child(line_h()).child(panel)
}

fn command_bar(s: &App, k: &Kit) -> El {
    let pieces = s.form().command(s.cmd);
    let mut last = None;
    let mut repeated = 0;
    let chips = pieces.into_iter().map(|p| {
        repeated = if p.id == last { repeated + 1 } else { 0 };
        last = p.id;
        let ink = match p.role {
            Role::Program => INK,
            Role::Flag => CHIP_INK,
            Role::Path => SOFT,
            Role::Auto | Role::Note => MUTED,
        };
        let chip = row().max_w(420.0).child(label(p.text, k.ty.mono, ink).truncate().shrink().min_w(0.0));
        match p.id {
            Some(id) => chip.key(if repeated == 0 { format!("chip-{id}") } else { format!("chip-{id}-{repeated}") }).px(6.0).radius(4.0).fill(CHIP).cursor(Cursor::Pointer).role("button").help("Quitar del comando")
                .on_press(move |s: &mut App| s.clear_flag(id)),
            None if p.role == Role::Auto => chip.help("La añade la app para leer el progreso y los acentos"),
            None => chip,
        }
    });
    let (running, problem) = (s.running(), s.problem());
    let copied = s.copied.as_ref().is_some_and(|c| *c == s.form().shell(s.cmd));
    let mut side = row().gap(8.0).center_y();
    if s.program.is_none() {
        side = side.child(small("Buscar 7z.exe…", ButtonVariant::Neutral).on_press_tx(move |s: &mut App, tx| s.browse(Browse::Program, tx)).build(k));
    }
    side = side.child(small(if copied { "Copiado" } else { "Copiar" }, ButtonVariant::Neutral).on_press_tx(move |s: &mut App, tx| s.copy_command(tx)).build(k).key("copy"));
    side = side.child(if running {
        small("Cancelar", ButtonVariant::Danger).on_press(move |s: &mut App| s.cancel()).build(k).key("cancel")
    } else {
        let button = small("Ejecutar", ButtonVariant::Contrast);
        if problem.is_some() { button.state(State::Disabled) } else { button }.on_press(move |s: &mut App| s.execute(false)).build(k).key("run")
    });
    let mut bar = col().w_full().px(20.0).py(12.0).gap(8.0).fill(BAR);
    if s.closing && running {
        bar = bar.child(ask("7-Zip sigue trabajando.", "Seguir", "Detener y cerrar", |s| s.closing = false, App::cancel, k));
    } else if s.confirm_delete {
        bar = bar.child(ask("Al terminar se borrarán los archivos originales (-sdel).", "No ejecutar", "Ejecutar y borrar", |s| s.confirm_delete = false, |s| s.execute(true), k));
    }
    bar = bar.child(row().w_full().gap(16.0).center_y().child(row().grow(1.0).shrink().min_w(0.0).flex_wrap().gaps(6.0, 8.0).center_y().children(chips)).child(side));
    let note = s.error.as_deref().map(|e| (e, RED)).or(problem.filter(|_| !running).map(|p| (p, AMBER)));
    bar.children(note.map(|(t, c)| label(t, k.ty.ui, c).wrap().w_full().key("note")))
}

fn ask(question: &str, no: &str, yes: &str, on_no: fn(&mut App), on_yes: fn(&mut App), k: &Kit) -> El {
    row().key("ask").w_full().gap(8.0).center_y()
        .child(label(question, k.ty.ui_medium, AMBER).grow(1.0).shrink().min_w(0.0))
        .child(small(no, ButtonVariant::Neutral).on_press(on_no).build(k).key("ask-no"))
        .child(small(yes, ButtonVariant::Danger).on_press(on_yes).build(k).key("ask-yes"))
}
