# Firma de Inkora para Windows

## Compilaciones de desarrollo

Un certificado autofirmado sirve para identificar una copia de prueba. La
clave privada se conserva en el almacén personal de Windows. No se exporta,
no se envía a GitHub y no se instala como autoridad de confianza.
El [Control inteligente de aplicaciones](https://learn.microsoft.com/es-es/windows/apps/develop/smart-app-control/code-signing-for-smart-app-control)
puede bloquear esa copia aunque la firma sea criptográficamente correcta.
El artefacto `inkora` de Actions es una compilación de prueba.

## Publicación estable

El flujo `compilar.yml` usa [Microsoft Artifact Signing](https://github.com/Azure/artifact-signing-action)
con OpenID Connect para las etiquetas de versión. La cuenta del editor necesita
un perfil **Public Trust** con [identidad validada](https://learn.microsoft.com/en-us/azure/artifact-signing/quickstart).
La disponibilidad depende del país y del tipo de cuenta.

1. Configura el entorno protegido `firma-inkora` en GitHub con aprobadores
   y acceso limitado a las etiquetas de publicación. Vincula la identidad
   federada al sujeto `repo:isaaclorenzo/inkora:environment:firma-inkora`.
   Limita el permiso de firma al perfil de publicación.
2. Define en ese entorno los secretos `AZURE_CLIENT_ID`, `AZURE_TENANT_ID`
   y `AZURE_SUBSCRIPTION_ID`, y las variables `INKORA_SIGN_ENDPOINT`,
   `INKORA_SIGN_ACCOUNT` e `INKORA_SIGN_PROFILE`.
3. Comprueba que la versión de Cargo, los recursos de Windows, las notas y
   la etiqueta coinciden. La etiqueta debe tener la forma `v0.3.0`.

Tras las pruebas, el flujo firma `inkora.exe`, lo empaqueta con las fuentes
y firma el instalador NSIS. Una tarea independiente exige dos firmas válidas,
el mismo editor y sellos de tiempo antes de publicar en GitHub Releases.
Sin perfil configurado se detiene la publicación. Las pruebas siguen disponibles.

Para revisar una descarga en Windows usa PowerShell.

```powershell
Get-FileHash -LiteralPath .\inkora.exe -Algorithm SHA256
Get-AuthenticodeSignature -LiteralPath .\inkora.exe |
    Format-List Status, StatusMessage, SignerCertificate, TimeStamperCertificate
```

Compara el hash con el del archivo publicado en GitHub y revisa que el estado
sea `Valid`. La suma identifica los bytes de la descarga. La firma acredita
la identidad del editor.
