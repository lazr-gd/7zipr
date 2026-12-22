# Instala 7zipr solo para tu usuario, sin permisos de administrador.
#   .\instalar.ps1           compila e instala (o actualiza)
#   .\instalar.ps1 -Quitar   lo desinstala
#   .\instalar.ps1 -Desde X  instala un 7zipr.exe ya compilado
param([switch]$Quitar, [string]$Desde)
$ErrorActionPreference = 'Stop'

$carpeta = Join-Path $env:LOCALAPPDATA 'Programs\7zipr'
$programa = Join-Path $carpeta '7zipr.exe'
$acceso = Join-Path ([Environment]::GetFolderPath('Programs')) '7zipr.lnk'
$registro = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\7zipr'

if (Get-Process -Name 7zipr -ErrorAction Ignore | Where-Object Path -eq $programa) {
    throw 'Cierra 7zipr y vuelve a intentarlo.'
}

if ($Quitar) {
    Remove-Item $acceso, $programa, (Join-Path $carpeta 'instalar.ps1') -ErrorAction Ignore
    Remove-Item $registro -Recurse -ErrorAction Ignore
    # Solo se borra si queda vacía.
    if ((Test-Path $carpeta) -and -not (Get-ChildItem $carpeta -Force)) { Remove-Item $carpeta }
    '7zipr desinstalado.'
    return
}

if (-not $Desde) {
    & cargo build --release --locked --manifest-path (Join-Path $PSScriptRoot 'Cargo.toml')
    if ($LASTEXITCODE) { throw 'No se pudo compilar.' }
    $Desde = Join-Path $PSScriptRoot 'target\release\7zipr.exe'
}

New-Item -ItemType Directory -Force $carpeta | Out-Null
Copy-Item $Desde $programa -Force
Copy-Item $PSCommandPath $carpeta -Force

$lnk = (New-Object -ComObject WScript.Shell).CreateShortcut($acceso)
$lnk.TargetPath = $programa
$lnk.WorkingDirectory = $env:USERPROFILE
$lnk.Description = 'Interfaz para 7-Zip'
$lnk.Save()

# Para que salga en Configuración > Aplicaciones instaladas.
New-Item $registro -Force | Out-Null
$quitar = 'powershell.exe -NoProfile -ExecutionPolicy Bypass -File "{0}" -Quitar' -f (Join-Path $carpeta 'instalar.ps1')
@{
    DisplayName = '7zipr'; DisplayVersion = '0.1.0'; DisplayIcon = $programa; InstallLocation = $carpeta
    UninstallString = $quitar; QuietUninstallString = $quitar
}.GetEnumerator() | ForEach-Object { Set-ItemProperty $registro $_.Key $_.Value }
'NoModify', 'NoRepair' | ForEach-Object { Set-ItemProperty $registro $_ 1 -Type DWord }
Set-ItemProperty $registro EstimatedSize ([int]((Get-Item $programa).Length / 1KB)) -Type DWord

"7zipr instalado en $programa"
