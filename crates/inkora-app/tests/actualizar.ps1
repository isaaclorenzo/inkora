# Pruebas sin red ni ejecución de lo descargado, bajo Windows PowerShell 5.1.
. "$PSScriptRoot\..\src\actualizar.ps1"

function Assert-InkoraRejected([scriptblock]$code) {
    try { & $code } catch { return }
    throw 'Se aceptaron datos no válidos.'
}

$env:INKORA_VERSION = '0.9.0'
$env:INKORA_TEMP = Join-Path $PSScriptRoot ([guid]::NewGuid().ToString('N') + '.tmp')
$hash = 'ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad'
$asset = @{ name='inkora.exe'; state='uploaded'; size=3; digest="sha256:$hash" }
$release = @{ tag_name='v0.10.0'; draft=$false; prerelease=$false; assets=@($asset) }

function Invoke-RestMethod($Uri, $UserAgent, $TimeoutSec) {
    if ($Uri -ne 'https://api.github.com/repos/isaaclorenzo/inkora/releases/latest') { throw 'Repositorio incorrecto' }
    return $script:release
}
function Invoke-WebRequest([switch]$UseBasicParsing, $Uri, $OutFile, $TimeoutSec, $UserAgent) {
    if ($Uri -ne 'https://github.com/isaaclorenzo/inkora/releases/download/v0.10.0/inkora.exe') { throw 'URL incorrecta' }
    [IO.File]::WriteAllText($OutFile, 'abc')
}

$env:INKORA_EXE = 'actual.exe'
$editor = 'CN=Inkora'
function Get-AuthenticodeSignature($LiteralPath) {
    if ($LiteralPath -eq 'actual.exe') {
        return @{ Status='Valid'; SignerCertificate=@{ Subject='CN=Inkora' } }
    }
    return @{ Status=$script:estado; SignerCertificate=@{ Subject=$script:editor } }
}
$destino = "$env:INKORA_TEMP.destino"
$copia = "$env:INKORA_TEMP.copia"
function Start-Inkora([string]$exe) {
    if ($script:fallo) { throw 'Error de inicio simulado' }
}
try {
    $estado = 'NotSigned'
    Assert-InkoraRejected { Get-InkoraUpdate }
    $estado = 'Valid'
    $editor = 'CN=Otro editor'
    Assert-InkoraRejected { Get-InkoraUpdate }
    $editor = 'CN=Inkora'
    if ((Get-InkoraUpdate) -ne "v0.10.0 $hash") { throw 'Versión nueva no detectada' }
    [IO.File]::WriteAllText($env:INKORA_TEMP, 'abd')
    Assert-InkoraRejected { Test-InkoraFile $env:INKORA_TEMP $hash }
    $asset.size = 5
    Assert-InkoraRejected { Get-InkoraUpdate }
    $asset.digest = $null
    Assert-InkoraRejected { Get-InkoraUpdate }
    $release.tag_name = 'v0.8.0'
    if ((Get-InkoraUpdate) -ne 'al-dia') { throw 'Se permitió retroceder de versión' }
    $release.tag_name = 'v0.9.0'
    if ((Get-InkoraUpdate) -ne 'al-dia') { throw 'Se permitió reinstalar' }
    $release.tag_name = 'v1.0.0-rc.1'
    Assert-InkoraRejected { Get-InkoraUpdate }
    [IO.File]::WriteAllText($destino, 'anterior')
    [IO.File]::WriteAllText($env:INKORA_TEMP, 'abc')
    $fallo = $true
    Assert-InkoraRejected { Set-InkoraBinary $env:INKORA_TEMP $destino $copia $hash }
    if ([IO.File]::ReadAllText($destino) -ne 'anterior') { throw 'No se restauró el original' }
    $fallo = $false
    Set-InkoraBinary $env:INKORA_TEMP $destino $copia $hash
    if ([IO.File]::ReadAllText($destino) -ne 'abc' -or [IO.File]::ReadAllText($copia) -ne 'anterior') {
        throw 'Reemplazo incorrecto'
    }
    Write-Output 'Actualizador OK'
} finally {
    [IO.File]::Delete($env:INKORA_TEMP)
    [IO.File]::Delete($destino)
    [IO.File]::Delete($copia)
}
