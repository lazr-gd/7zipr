//! Catálogo de comandos y flags de 7-Zip 26.02.
//!
//! Sale del manual, de la tabla de flags del código fuente de 7-Zip y de probar cada opción con
//! el programa real. Para añadir una flag basta con una línea en [`FLAGS`].

/// Cómo se edita una flag y cómo se escribe en el comando.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// Interruptor: `-spd`.
    Switch,
    /// Texto pegado al prefijo: `-o{carpeta}`.
    Text,
    /// Una opción de varias: `-mx=9`.
    One,
    /// Varias opciones, cada una repite el prefijo: `-scrcCRC32 -scrcSHA256`.
    Many,
    /// Interruptor con valor opcional: `-sfx` o `-sfx7z.sfx`.
    Optional,
    /// Lista de textos, cada uno repite el prefijo: `-v100m -v50m`.
    List,
    /// Lista de patrones con modificadores: `-xr!*.tmp`.
    Patterns,
    /// Métodos numerados: `-m0=BCJ2 -m1=LZMA2`.
    Chain,
    /// Matriz de estados y acciones: `-up1q0r2x1y2z1w2`.
    Update,
}

pub struct Flag {
    pub id: &'static str,
    pub group: &'static str,
    pub name: &'static str,
    pub prefix: &'static str,
    pub kind: Kind,
    /// Comandos que la admiten, separados por espacios.
    pub cmds: &'static str,
    /// Formatos que la admiten al crear o modificar; vacío, todos.
    pub formats: &'static str,
    pub options: &'static [(&'static str, &'static str)],
    pub hint: &'static str,
    pub help: &'static str,
    /// Funciona, pero no sale en el manual de 7-Zip.
    pub undocumented: bool,
    /// Va detrás del nombre del archivo comprimido, no con las demás flags.
    pub tail: bool,
}

const fn flag(id: &'static str, group: &'static str, name: &'static str, prefix: &'static str, kind: Kind, cmds: &'static str, help: &'static str) -> Flag {
    Flag { id, group, name, prefix, kind, cmds, help, formats: "", options: &[], hint: "", undocumented: false, tail: false }
}

impl Flag {
    const fn formats(mut self, f: &'static str) -> Flag { self.formats = f; self }
    const fn options(mut self, o: &'static [(&'static str, &'static str)]) -> Flag { self.options = o; self }
    const fn hint(mut self, h: &'static str) -> Flag { self.hint = h; self }
    const fn undocumented(mut self) -> Flag { self.undocumented = true; self }
    const fn tail(mut self) -> Flag { self.tail = true; self }

    /// Si 7-Zip la acepta con este comando y, al crear, con este formato.
    pub fn applies(&self, cmd: &str, format: &str) -> bool {
        has(self.cmds, cmd) && (self.formats.is_empty() || !has(WRITE, cmd) || has(self.formats, format))
    }
}

/// Si `word` está en una lista separada por espacios.
pub fn has(list: &str, word: &str) -> bool { list.split(' ').any(|w| w == word) }

pub fn find(id: &str) -> &'static Flag { FLAGS.iter().find(|f| f.id == id).expect("flag del catálogo") }

/// Comandos que crean o modifican un archivo comprimido.
pub const WRITE: &str = "a u d rn";

pub struct Command {
    pub code: &'static str,
    pub name: &'static str,
    pub about: &'static str,
    /// Flags que se muestran en «Esenciales».
    pub essential: &'static str,
}

pub const COMMANDS: &[Command] = &[
    Command { code: "a", name: "Comprimir", about: "Crea un archivo o añade contenido a uno existente", essential: "t mx p mhe v x sdel" },
    Command { code: "u", name: "Actualizar", about: "Añade solo lo nuevo o modificado", essential: "t mx p x upd" },
    Command { code: "d", name: "Eliminar", about: "Borra elementos dentro del archivo", essential: "p r x" },
    Command { code: "rn", name: "Renombrar", about: "Cambia nombres dentro del archivo", essential: "p r stl" },
    Command { code: "x", name: "Extraer", about: "Extrae conservando las carpetas", essential: "o ao spe p x y" },
    Command { code: "e", name: "Extraer sin carpetas", about: "Todo a una sola carpeta", essential: "o ao p r x y" },
    Command { code: "l", name: "Listar", about: "Muestra el contenido", essential: "slt p t slf" },
    Command { code: "t", name: "Probar", about: "Comprueba la integridad", essential: "p t scrc" },
    Command { code: "h", name: "Calcular hash", about: "Sumas de verificación de archivos", essential: "scrc r x" },
    Command { code: "b", name: "Benchmark", about: "Mide CPU y memoria", essential: "mmt md mmb mtime" },
    Command { code: "i", name: "Información", about: "Formatos, códecs y hashes disponibles", essential: "help" },
];

pub const SECTIONS: &[(&str, &[&str])] = &[("Crear y modificar", &["a", "u", "d", "rn"]), ("Abrir y comprobar", &["x", "e", "l", "t", "h"]), ("Sistema", &["b", "i"])];

pub const GROUPS: &[(&str, &str)] = &[("ess", "Esenciales"), ("f", "Formato y método"), ("s", "Seguridad y partes"), ("q", "Selección"), ("u", "Actualización"), ("r", "Rutas y destino"), ("m", "Metadatos y enlaces"), ("p", "Rendimiento"), ("c", "Consola y flujos")];

use Kind::*;

#[rustfmt::skip]
pub const FLAGS: &[Flag] = &[
    flag("t", "f", "Tipo de archivo", "-t", Text, "a u d rn x e l t", "Vacío: se deduce de la extensión. Para crear: 7z, zip, tar, gzip, bzip2, xz, wim, hash.").hint("7z, zip, tar, *:s8m, #"),
    flag("stx", "f", "Excluir tipos", "-stx", List, "a u x e l t", "Tipos que no se deben probar al abrir.").hint("iso"),
    flag("mx", "f", "Nivel de compresión", "-mx=", One, "a u d rn", "0 guarda sin comprimir, 9 es ultra.").formats("7z zip gzip bzip2 xz").options(&[("", "Auto"), ("0", "0"), ("1", "1"), ("2", "2"), ("3", "3"), ("4", "4"), ("5", "5"), ("6", "6"), ("7", "7"), ("8", "8"), ("9", "9")]),
    flag("mch", "f", "Cadena de métodos", "-m", Chain, "a u d rn", "Métodos y filtros en orden, cada uno con sus parámetros.").formats("7z xz").hint("LZMA2:d=64m:fb=273"),
    flag("mm", "f", "Método", "-mm=", One, "a u d rn", "Algoritmo para ZIP.").formats("zip").options(&[("", "Auto"), ("Copy", "Copy"), ("Deflate", "Deflate"), ("Deflate64", "Deflate64"), ("BZip2", "BZip2"), ("LZMA", "LZMA"), ("PPMd", "PPMd")]),
    flag("mmtar", "f", "Variante de TAR", "-mm=", One, "a u d rn", "Formato de las cabeceras.").formats("tar").options(&[("", "Auto"), ("gnu", "gnu"), ("pax", "pax"), ("posix", "posix")]),
    flag("mmb", "f", "Método a medir", "-mm=", Text, "b", "Vacío mide LZMA; * los mide todos.").hint("LZMA, *, SHA256"),
    flag("mtime", "f", "Duración de cada prueba", "-mtime=", Text, "b", "En segundos.").hint("5"),
    flag("md", "f", "Diccionario", "-md=", Text, "a u d rn b", "Más grande comprime mejor y usa más memoria. En ZIP, solo con BZip2 o LZMA.").formats("7z zip bzip2 xz").hint("64m"),
    flag("mfb", "f", "Bytes rápidos", "-mfb=", Text, "a u d rn", "De 5 a 273 en LZMA, de 3 a 258 en Deflate.").formats("7z zip gzip xz").hint("64"),
    flag("mpass", "f", "Pasadas", "-mpass=", Text, "a u d rn", "Para Deflate y BZip2.").formats("7z zip gzip bzip2").hint("1"),
    flag("mmf", "f", "Buscador de coincidencias", "-mmf=", One, "a u d rn", "bt comprime mejor, hc es más rápido.").formats("7z xz").options(&[("", "Auto"), ("bt2", "bt2"), ("bt3", "bt3"), ("bt4", "bt4"), ("bt5", "bt5"), ("hc4", "hc4"), ("hc5", "hc5")]),
    flag("ma", "f", "Modo LZMA", "-ma=", One, "a u d rn", "Estrategia del compresor.").formats("7z xz").options(&[("", "Auto"), ("0", "Rápido"), ("1", "Normal")]),
    flag("mmc", "f", "Ciclos del buscador", "-mmc=", Text, "a u d rn", "0 usa el valor calculado.").formats("7z xz").hint("32"),
    flag("mlc", "f", "Bits de contexto literal", "-mlc=", One, "a u d rn", "Con LZMA2, lc + lp no puede pasar de 4; en XZ siempre es así.").formats("7z xz").options(&[("", "Auto"), ("0", "0"), ("1", "1"), ("2", "2"), ("3", "3"), ("4", "4"), ("5", "5"), ("6", "6"), ("7", "7"), ("8", "8")]),
    flag("mlp", "f", "Bits de posición literal", "-mlp=", One, "a u d rn", "Útil en datos periódicos.").formats("7z xz").options(&[("", "Auto"), ("0", "0"), ("1", "1"), ("2", "2"), ("3", "3"), ("4", "4")]),
    flag("mpb", "f", "Bits de posición", "-mpb=", One, "a u d rn", "Útil en datos periódicos.").formats("7z xz").options(&[("", "Auto"), ("0", "0"), ("1", "1"), ("2", "2"), ("3", "3"), ("4", "4")]),
    flag("mc", "f", "Tamaño de fragmento", "-mc=", Text, "a u d rn", "Bloques independientes de LZMA2.").formats("7z xz").hint("256m"),
    flag("mmem", "f", "Memoria de PPMd", "-mmem=", Text, "a u d rn", "Se usa igual al comprimir y al extraer.").formats("7z zip").hint("64m"),
    flag("mo", "f", "Orden de PPMd", "-mo=", Text, "a u d rn", "De 2 a 32 en 7z, de 2 a 16 en ZIP.").formats("7z zip").hint("6"),
    flag("ms", "f", "Bloques sólidos", "-ms=", Text, "a u d rn", "Agrupa archivos para comprimir mejor.").formats("7z xz").hint("on, off, e, 100f256m"),
    flag("mqs", "f", "Ordenar por tipo", "-mqs=", One, "a u d rn", "Junta extensiones iguales en modo sólido.").formats("7z").options(&[("", "Auto"), ("on", "Sí"), ("off", "No")]),
    flag("mf", "f", "Filtro", "-mf=", Text, "a u d rn", "Conversión previa para ejecutables o audio.").formats("7z xz").hint("off, BCJ2, Delta:4"),
    flag("myx", "f", "Análisis de archivos", "-myx=", One, "a u d rn", "Cuántos archivos se analizan para elegir filtro.").formats("7z").options(&[("", "Auto"), ("0", "0"), ("1", "1"), ("3", "3"), ("5", "5"), ("7", "7"), ("9", "9")]),
    flag("myv", "f", "Compatible con la versión", "-myv=", Text, "a u d rn", "Evita filtros que esa versión no puede leer.").formats("7z").hint("1600"),
    flag("myfa", "f", "Permitir filtros", "-myfa=", Many, "a u d rn", "Habilita filtros concretos.").formats("7z").options(&[("Delta", "Delta"), ("BCJ", "BCJ"), ("BCJ2", "BCJ2"), ("ARM64", "ARM64"), ("ARM", "ARM"), ("ARMT", "ARMT"), ("RISCV", "RISCV"), ("IA64", "IA64"), ("PPC", "PPC"), ("SPARC", "SPARC")]),
    flag("myfd", "f", "Prohibir filtros", "-myfd=", Many, "a u d rn", "Tiene prioridad sobre los permitidos.").formats("7z").options(&[("Delta", "Delta"), ("BCJ", "BCJ"), ("BCJ2", "BCJ2"), ("ARM64", "ARM64"), ("ARM", "ARM"), ("ARMT", "ARMT"), ("RISCV", "RISCV"), ("IA64", "IA64"), ("PPC", "PPC"), ("SPARC", "SPARC")]),
    flag("mb", "f", "Enlaces entre códecs", "-mb", List, "a u d rn", "Une la salida de un códec con la entrada de otro.").formats("7z").hint("0s1:1"),
    flag("mhc", "f", "Comprimir la cabecera", "-mhc=", One, "a u d rn", "Activado de forma predeterminada.").formats("7z").options(&[("", "Auto"), ("on", "Sí"), ("off", "No")]),
    flag("mcu", "f", "Nombres en UTF-8", "-mcu=", One, "a u d rn", "Para nombres con acentos o símbolos.").formats("zip").options(&[("", "Auto"), ("on", "Sí"), ("off", "No")]),
    flag("mcl", "f", "Nombres en página local", "-mcl=", One, "a u d rn", "Usa siempre la codificación de Windows.").formats("zip").options(&[("", "Auto"), ("on", "Sí"), ("off", "No")]),
    flag("mcp", "f", "Página de códigos", "-mcp=", Text, "a u d rn x e", "Corrige nombres ilegibles en ZIP antiguos.").formats("zip").hint("850"),
    flag("mim", "f", "Imagen WIM", "-mim=", Text, "a u d rn x e", "Trabaja solo con esa imagen.").formats("wim").hint("1"),
    flag("mis", "f", "Número de imagen en rutas", "-mis=", One, "x e", "Solo WIM. Lo muestra aunque haya una sola.").options(&[("", "Auto"), ("on", "Sí"), ("off", "No")]),
    flag("mraw", "f", "Otro parámetro de método", "-m", List, "a u d rn x e h b", "Para cualquier -m que no esté arriba.").hint("nombre=valor"),
    flag("p", "s", "Contraseña", "-p", Text, "a u d rn x e l t", "Nunca aparece en el comando, el registro ni el portapapeles.").hint("Sin contraseña"),
    flag("mhe", "s", "Cifrar nombres", "-mhe=", One, "a u d rn", "Sin la contraseña tampoco se ve la lista de archivos.").formats("7z").options(&[("", "Auto"), ("on", "Sí"), ("off", "No")]),
    flag("mem", "s", "Cifrado de ZIP", "-mem=", One, "a u d rn", "ZipCrypto es el más compatible y el más débil.").formats("zip").options(&[("", "Auto"), ("ZipCrypto", "ZipCrypto"), ("AES128", "AES128"), ("AES192", "AES192"), ("AES256", "AES256")]),
    flag("v", "s", "Dividir en partes", "-v", List, "a", "Una medida por parte; la última se repite.").hint("100m"),
    flag("sfx", "s", "Autoextraíble", "-sfx", Optional, "a u", "Crea un .exe. Vacío usa el módulo de consola.").hint("7z.sfx o 7zCon.sfx"),
    flag("sdel", "s", "Borrar originales al terminar", "-sdel", Switch, "a", "Elimina los archivos de origen después de comprimir."),
    flag("seml", "s", "Enviar por correo", "-seml", Optional, "a", "Abre el programa de correo con el archivo.").hint(". borra tras enviar"),
    flag("r", "q", "Buscar en subcarpetas", "-r", One, "a u d rn x e l t h", "Afecta a la búsqueda de nombres.").options(&[("", "Auto"), ("+", "Sí"), ("-", "No"), ("0", "Solo comodines")]),
    flag("i", "q", "Incluir", "-i", Patterns, "a u d rn x e l t h", "Patrones o archivos de lista adicionales.").hint("*.docx"),
    flag("x", "q", "Excluir", "-x", Patterns, "a u d rn x e l t h", "Patrones o archivos de lista que se omiten.").hint("*.tmp"),
    flag("ai", "q", "Incluir archivos comprimidos", "-ai", Patterns, "x e l t", "Procesa varios a la vez.").hint("*.zip"),
    flag("ax", "q", "Excluir archivos comprimidos", "-ax", Patterns, "x e l t", "Los deja fuera.").hint("viejo*.zip"),
    flag("an", "q", "Sin nombre de archivo", "-an", Switch, "a u x e l t", "Para usar con -ai o con flujos."),
    flag("lf", "q", "Archivo de lista", "@", Text, "a u d rn x e l t h", "Lee las rutas desde un archivo de texto.").hint("lista.txt").tail(),
    flag("scs", "q", "Codificación de la lista", "-scs", Text, "a u d rn x e l t h", "UTF-8 de forma predeterminada.").hint("UTF-8, UTF-16LE, WIN, 1252"),
    flag("spm", "q", "Carpetas solo con barra final", "-spm", One, "a u d rn x e l t h", "Distingue carpetas de archivos en los patrones.").options(&[("", "Auto"), ("+", "Sí"), ("2", "Solo comodines"), ("-", "No")]),
    flag("spd", "q", "Sin comodines", "-spd", Switch, "a u d rn x e l t h", "Trata * y ? como texto literal."),
    flag("ssc", "q", "Distinguir mayúsculas", "-ssc", One, "a u d rn x e l t h", "En Windows no se distinguen por defecto.").options(&[("", "Auto"), ("+", "Sí"), ("-", "No")]),
    flag("stop", "q", "Terminar las flags", "--", Switch, "a u d rn x e l t h", "Permite nombres que empiezan por - o @.").tail(),
    flag("upd", "u", "Qué hacer con cada archivo", "-u", Update, "a u d rn", "Sin cambios se aplica la regla propia del comando."),
    flag("unew", "u", "Reglas para otros archivos", "-u", List, "a u d", "Escribe el resultado en un archivo nuevo. Un solo - deja intacto el original.").hint("p0q3r2x2y2z0w2!cambios.7z"),
    flag("stl", "u", "Fecha del más reciente", "-stl", Switch, "a u d rn", "El archivo toma la fecha de su contenido más nuevo."),
    flag("w", "u", "Carpeta de trabajo", "-w", Optional, "a u d rn", "Dónde se construye el archivo temporal.").hint("Carpeta temporal de Windows"),
    flag("ssw", "u", "Incluir archivos en uso", "-ssw", Switch, "a u x e h", "Lee archivos abiertos por otros programas."),
    flag("sse", "u", "Parar si algo no se abre", "-sse", Switch, "a u", "No crea un archivo incompleto."),
    flag("o", "r", "Carpeta de destino", "-o", Text, "x e", "Un * se cambia por el nombre del archivo.").hint("Vacío: junto al archivo"),
    flag("spo", "r", "Modo de la carpeta", "-spo", One, "x e", "Cómo se interpreta la carpeta de destino.").options(&[("", "Auto"), ("d", "Directo"), ("c", "Añadir nombre"), ("r", "Sustituir *")]).undocumented(),
    flag("ao", "r", "Si el archivo ya existe", "-ao", One, "x e", "Se aplica a todos los conflictos.").options(&[("", "Preguntar"), ("a", "Reemplazar"), ("s", "Omitir"), ("u", "Renombrar nuevo"), ("t", "Renombrar viejo")]),
    flag("spe", "r", "Quitar carpeta raíz repetida", "-spe", One, "x e", "Evita fotos\\fotos\\ al extraer.").options(&[("", "Auto"), ("+", "Sí"), ("-", "No")]),
    flag("spf", "r", "Rutas completas", "-spf", One, "a u d x e", "Al extraer puede escribir en cualquier carpeta.").options(&[("", "No"), ("+", "Con unidad"), ("2", "Sin unidad")]),
    flag("sa", "r", "Extensión del nombre", "-sa", One, "a", "Qué hacer con el nombre que escribes.").options(&[("", "Auto"), ("a", "Añadir siempre"), ("e", "Nombre exacto"), ("s", "Si falta")]),
    flag("shd", "r", "Carpeta de los hashes", "-shd", Text, "x e t", "Dónde están los archivos que verifica un archivo de hashes.").hint("D:\\Datos").undocumented(),
    flag("y", "r", "Responder sí a todo", "-y", Switch, "a u d rn x e l t h b i", "No se detiene a preguntar."),
    flag("snh", "m", "Enlaces duros", "-snh", One, "a u x e", "Los guarda y restaura como enlaces.").options(&[("", "Auto"), ("+", "Sí"), ("-", "No")]),
    flag("snl", "m", "Enlaces simbólicos", "-snl", One, "a u x e", "Los guarda y restaura como enlaces.").options(&[("", "Auto"), ("+", "Sí"), ("-", "No")]),
    flag("snld", "m", "Permitir enlaces peligrosos", "-snld", Optional, "x e", "Enlaces que apuntan fuera del destino.").hint("Nivel, p. ej. 20").undocumented(),
    flag("sni", "m", "Permisos NTFS", "-sni", Switch, "a u x e", "Solo en archivos WIM.").formats("wim"),
    flag("sns", "m", "Flujos alternativos NTFS", "-sns", One, "a u d h x e l t", "Se guardan solo en WIM.").formats("wim").options(&[("", "Auto"), ("+", "Sí"), ("-", "No")]),
    flag("snr", "m", "Cambiar : en flujos", "-snr", Switch, "x e", "Sustituye los dos puntos del nombre.").undocumented(),
    flag("snc", "m", "Escribir en el flujo si hay :", "-snc", Switch, "x e", "Usa la parte tras los dos puntos como flujo.").undocumented(),
    flag("snt", "m", "Corregir finales de nombre", "-snt", One, "x e", "Sustituye puntos y espacios finales.").options(&[("", "Auto"), ("+", "Sí"), ("-", "No")]).undocumented(),
    flag("snz", "m", "Marca de origen de internet", "-snz", One, "x e", "Propaga la advertencia de Windows a lo extraído.").options(&[("", "Auto"), ("0", "No"), ("1", "Todos"), ("2", "Solo Office")]).undocumented(),
    flag("snoi", "m", "Guardar ID del dueño", "-snoi", One, "a u x e", "Usuario y grupo numéricos.").options(&[("", "Auto"), ("+", "Sí"), ("-", "No")]).undocumented(),
    flag("snon", "m", "Guardar nombre del dueño", "-snon", One, "a u", "Usuario y grupo por nombre.").options(&[("", "Auto"), ("+", "Sí"), ("-", "No")]).undocumented(),
    flag("mtm", "m", "Fecha de modificación", "-mtm=", One, "a u d rn", "Activada de forma predeterminada.").formats("7z zip tar wim").options(&[("", "Auto"), ("on", "Sí"), ("off", "No")]),
    flag("mtc", "m", "Fecha de creación", "-mtc=", One, "a u d rn", "En TAR requiere la variante pax.").formats("7z zip tar wim").options(&[("", "Auto"), ("on", "Sí"), ("off", "No")]),
    flag("mta", "m", "Fecha de acceso", "-mta=", One, "a u d rn", "En TAR requiere la variante pax.").formats("7z zip tar wim").options(&[("", "Auto"), ("on", "Sí"), ("off", "No")]),
    flag("mtp", "m", "Precisión de las fechas", "-mtp=", One, "a u d rn", "2 s solo en ZIP. El valor 3 equivale a 100 ns en ZIP.").formats("zip tar").options(&[("", "Auto"), ("0", "100 ns"), ("1", "1 s"), ("2", "2 s"), ("3", "1 ns")]),
    flag("mtr", "m", "Atributos", "-mtr=", One, "a u d rn", "Oculto, solo lectura y similares.").formats("7z").options(&[("", "Auto"), ("on", "Sí"), ("off", "No")]),
    flag("ssp", "m", "No alterar la fecha de acceso", "-ssp", Switch, "a u x e h", "Conserva la de los archivos de origen."),
    flag("mmt", "p", "Hilos de CPU", "-mmt=", Text, "a u d rn x e t h b", "Vacío usa todos los disponibles.").hint("on, off, 8"),
    flag("mmtf", "p", "Hilos para filtros", "-mmtf=", One, "a u d rn", "Procesa los filtros en paralelo.").formats("7z").options(&[("", "Auto"), ("on", "Sí"), ("off", "No")]),
    flag("memuse", "p", "Límite de memoria", "-mmemuse=", Text, "a u d rn", "80 % al comprimir de forma predeterminada.").formats("7z").hint("p60 o 14g"),
    flag("smemx", "p", "Límite de memoria al extraer", "-smemx", Text, "x e t", "Máximo permitido para abrir el archivo.").hint("4g").undocumented(),
    flag("stm", "p", "Afinidad de CPU", "-stm", Text, "a u d rn x e l t h b i", "Máscara hexadecimal de núcleos.").hint("FF"),
    flag("slp", "p", "Páginas grandes", "-slp", Optional, "a u d rn x e l t h b i", "Entre 5 y 10 % más rápido si Windows lo permite.").hint("- o :ps21:min20"),
    flag("bb", "c", "Detalle del registro", "-bb", One, "a u d rn x e l t h b i", "3 muestra todo.").options(&[("", "Auto"), ("0", "0"), ("1", "1"), ("2", "2"), ("3", "3")]),
    flag("bso", "c", "Salida normal", "-bso", One, "a u d rn x e l t h b i", "A dónde van los mensajes.").options(&[("", "Auto"), ("0", "Nada"), ("1", "stdout"), ("2", "stderr")]),
    flag("bse", "c", "Salida de errores", "-bse", One, "a u d rn x e l t h b i", "A dónde van los errores.").options(&[("", "Auto"), ("0", "Nada"), ("1", "stdout"), ("2", "stderr")]),
    flag("bsp", "c", "Salida del progreso", "-bsp", One, "a u d rn x e l t h b i", "La barra de progreso de la app lee de aquí; déjalo en Auto para verla.").options(&[("", "Auto"), ("0", "Nada"), ("1", "stdout"), ("2", "stderr")]),
    flag("bd", "c", "Sin indicador de progreso", "-bd", Switch, "a u d rn x e l t h b i", "Con esto la app no puede mostrar porcentaje."),
    flag("bt", "c", "Tiempo de ejecución", "-bt", Switch, "a u d rn x e l t h b i", "Estadísticas de tiempo y memoria al final."),
    flag("ba", "c", "Sin cabeceras", "-ba", Switch, "a u d rn x e l t h b i", "Quita el texto de presentación.").undocumented(),
    flag("scc", "c", "Codificación de la consola", "-scc", One, "a u d rn x e l t h b i", "Para que los acentos se lean bien.").options(&[("", "Auto"), ("UTF-8", "UTF-8"), ("WIN", "WIN"), ("DOS", "DOS")]),
    flag("si", "c", "Leer de la entrada estándar", "-si", Optional, "a u x e t h", "Al abrir: solo xz, lzma, tar, gzip y bzip2.").hint("Nombre dentro del archivo"),
    flag("so", "c", "Escribir en la salida estándar", "-so", Switch, "a u x e", "En lugar de crear archivos. Al comprimir, 7z no lo admite.").formats("zip tar gzip bzip2 xz"),
    flag("scrc", "c", "Funciones hash", "-scrc", Many, "x e t h", "Puedes elegir varias; * las calcula todas.").options(&[("CRC32", "CRC32"), ("CRC64", "CRC64"), ("XXH64", "XXH64"), ("MD5", "MD5"), ("SHA1", "SHA1"), ("SHA256", "SHA256"), ("SHA384", "SHA384"), ("SHA512", "SHA512"), ("SHA3-256", "SHA3-256"), ("BLAKE2sp", "BLAKE2sp"), ("*", "*")]),
    flag("slt", "c", "Información técnica", "-slt", Switch, "l", "Todas las propiedades de cada elemento."),
    flag("slf", "c", "Columnas de la lista", "-slf", Text, "l", "Qué campos se muestran.").hint("Campos").undocumented(),
    flag("slsl", "c", "Rutas con /", "-slsl", One, "l", "Separador de carpetas en la lista.").options(&[("", "Auto"), ("+", "Sí"), ("-", "No")]).undocumented(),
    flag("slmu", "c", "Fechas en UTC", "-slmu", One, "l", "En lugar de la hora local.").options(&[("", "Auto"), ("+", "Sí"), ("-", "No")]).undocumented(),
    flag("ad", "c", "Mostrar diálogo", "-ad", Switch, "a x e", "Solo tiene efecto con 7zG.exe.").undocumented(),
    flag("help", "c", "Ayuda de 7-Zip", "--help", Switch, "a u d rn x e l t h b i", "Muestra la ayuda. También valen -h y -?."),
    flag("raw", "c", "Texto adicional", "", List, "a u d rn x e l t h b i", "Se añade tal cual, por si una versión futura trae más flags.").hint("-flag-nueva"),
];
