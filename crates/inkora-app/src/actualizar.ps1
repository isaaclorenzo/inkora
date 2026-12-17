# Se incluye en el ejecutable. Las rutas llegan como datos, nunca como código.
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
[Console]::OutputEncoding = [Text.Encoding]::UTF8

function Get-InkoraAsset($release, [version]$current) {
    if ($release.draft -or $release.prerelease -or
        $release.tag_name -cnotmatch '^v(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$') {
        throw 'La publicación no corresponde a una versión estable.'
    }
    $version = [version]$release.tag_name.Substring(1)
    if ($version -le $current) { return }
    $assets = @($release.assets | Where-Object { $_.name -ceq 'inkora.exe' -and $_.state -eq 'uploaded' })
    if ($assets.Count -ne 1 -or $assets[0].digest -notmatch '^sha256:[a-f0-9]{64}$' -or
        $assets[0].size -lt 1 -or $assets[0].size -gt 128MB) {
        throw 'Falta el ejecutable de Inkora o su suma de verificación.'
    }
    return $assets[0]
}

function Test-InkoraFile([string]$path, [string]$hash) {
    if ($hash -notmatch '^[a-f0-9]{64}$' -or
        (Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash -ne $hash) {
        throw 'El archivo no coincide con la suma SHA-256 de GitHub.'
    }
}

function Test-InkoraSignature([string]$original, [string]$nuevo) {
    $actual = Get-AuthenticodeSignature -LiteralPath $original
    $firma = Get-AuthenticodeSignature -LiteralPath $nuevo
    if ($firma.Status -ne 'Valid' -or !$firma.SignerCertificate) {
        throw 'Windows no pudo verificar la firma digital de la nueva versión.'
    }
    if ($actual.Status -ne 'NotSigned' -and
        ($actual.Status -ne 'Valid' -or $actual.SignerCertificate.Subject -cne $firma.SignerCertificate.Subject)) {
        throw 'El editor de la actualización no coincide con el de Inkora.'
    }
}

function Get-InkoraUpdate {
    [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
    $repo = 'isaaclorenzo/inkora'
    try {
        $release = Invoke-RestMethod -Uri "https://api.github.com/repos/$repo/releases/latest" -UserAgent 'Inkora' -TimeoutSec 20
    } catch {
        if ($_.Exception.Response.StatusCode -eq 404) { return 'sin-publicaciones' }
        throw
    }
    $asset = Get-InkoraAsset $release $env:INKORA_VERSION
    if (!$asset) { return 'al-dia' }
    $tag = $release.tag_name
    $hash = $asset.digest.Substring(7)
    $url = "https://github.com/$repo/releases/download/$tag/inkora.exe"
    $path = $env:INKORA_TEMP
    Invoke-WebRequest -UseBasicParsing -Uri $url -OutFile $path -TimeoutSec 120 -UserAgent 'Inkora'
    if ((Get-Item -LiteralPath $path).Length -ne $asset.size) { throw 'Descarga incompleta.' }
    Test-InkoraFile $path $hash
    Test-InkoraSignature $env:INKORA_EXE $path
    return "$tag $hash"
}

function Start-Inkora([string]$exe) {
    [void][Diagnostics.Process]::Start($exe)
}

function Set-InkoraBinary([string]$temp, [string]$exe, [string]$backup, [string]$hash) {
    Test-InkoraFile $temp $hash
    [IO.File]::Replace($temp, $exe, $backup)
    try {
        Test-InkoraFile $exe $hash
        Start-Inkora $exe
    } catch {
        [IO.File]::Replace($backup, $exe, $temp)
        throw
    }
}

function Install-InkoraPackage {
    $exe = $env:INKORA_EXE
    $temp = $env:INKORA_TEMP
    $parent = [Diagnostics.Process]::GetProcessById([int]$env:INKORA_PID)
    $hash = $env:INKORA_HASH
    if ((Get-AuthenticodeSignature -LiteralPath $exe).Status -ne 'Valid') {
        throw 'Se necesita una instalación firmada para comprobar el editor del instalador.'
    }
    if (!$hash) { $hash = (Get-FileHash -LiteralPath $temp -Algorithm SHA256).Hash }
    Test-InkoraFile $temp $hash
    Test-InkoraSignature $exe $temp
    [Console]::WriteLine('OK')
    if (!$parent.WaitForExit(120000)) { throw 'Inkora sigue abierta.' }
    try {
        Test-InkoraFile $temp $hash
        Test-InkoraSignature $exe $temp
        $p = Start-Process -FilePath $temp -ArgumentList '/S','/actualizar' -Wait -PassThru -WindowStyle Hidden
        if ($p.ExitCode -ne 0) { throw 'El instalador no terminó correctamente.' }
    } catch {
        Add-Type -AssemblyName System.Windows.Forms
        [void][Windows.Forms.MessageBox]::Show($_.Exception.Message, 'Inkora')
    } finally {
        Start-Inkora $exe
    }
}

function Install-InkoraUpdate {
    $exe = $env:INKORA_EXE
    $temp = $env:INKORA_TEMP
    $backup = "$exe.$env:INKORA_VERSION.$([guid]::NewGuid().ToString('N')).bak"
    $parent = [Diagnostics.Process]::GetProcessById([int]$env:INKORA_PID)
    Test-InkoraFile $temp $env:INKORA_HASH
    Test-InkoraSignature $exe $temp
    [Console]::WriteLine('OK')
    try {
        if (!$parent.WaitForExit(120000)) { throw 'Inkora sigue abierta.' }
        Set-InkoraBinary $temp $exe $backup $env:INKORA_HASH
    } catch {
        Add-Type -AssemblyName System.Windows.Forms
        [void][Windows.Forms.MessageBox]::Show("No se pudo actualizar Inkora. $($_.Exception.Message)", 'Inkora')
    } finally {
        [IO.File]::Delete($temp)
        [IO.Directory]::Delete([IO.Path]::GetDirectoryName($temp))
    }
}
