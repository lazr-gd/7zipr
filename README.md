<img src="assets/logo.png" width="160" alt="Logo de 7zipr">

# 7zipr

Interfaz para [7-Zip](https://www.7-zip.org) en Windows, hecha con Rust y [Rune](https://github.com/anomalyco/rune). Da acceso a los 11 comandos de `7z.exe` y a todas sus flags, y muestra en todo momento el comando que va a ejecutar.

## Instalar

Hacen falta 7-Zip, [Rust](https://rustup.rs) 1.99 o posterior y las herramientas de C++ de Visual Studio.

```powershell
powershell -ExecutionPolicy Bypass -File .\instalar.ps1
```

Compila el programa (la primera vez tarda varios minutos), lo copia en `%LOCALAPPDATA%\Programs\7zipr` y crea un acceso en el menú Inicio. No pide permisos de administrador. Se quita desde Configuración o con `-Quitar`.

7zipr busca `7z.exe` en `Archivos de programa`, en Scoop y en el `PATH`. La variable `ZIPR_7Z` permite indicar otro.

## Contraseñas

- Llegan a 7-Zip por su entrada estándar: no salen en la línea de comandos, en la salida ni en el comando que se copia.
- El campo no permite copiar ni cortar, tampoco cuando se muestra con el botón de ojo.
- Mientras se muestra, la ventana queda fuera de las capturas de pantalla.
- Se borra al terminar bien, al cambiar de comando y al cerrar.

## Desarrollo

```powershell
cargo test
cargo run
cargo run -- --snap captura.png --scene comprimir --size 1180x800 --settle
```

Las pruebas usan el 7-Zip instalado. El catálogo de flags está en `src/catalog.rs`.

Rune está en desarrollo, así que `Cargo.toml` fija una revisión exacta. Para actualizarla hay que cambiarla en todas las líneas a la vez, también en los parches.
