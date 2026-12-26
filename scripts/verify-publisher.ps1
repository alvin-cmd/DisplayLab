# Run on Windows after Authenticode signing, before calculating the release checksums.
param([Parameter(Mandatory)][string]$Path, [string]$ExpectedThumbprint)

$ErrorActionPreference = 'Stop'
$signature = Get-AuthenticodeSignature -LiteralPath $Path
if ($signature.Status -ne 'Valid' -or $signature.SignatureType -ne 'Authenticode') {
    throw "No valid Authenticode signature on $Path ($($signature.Status))."
}
if ($ExpectedThumbprint -and $signature.SignerCertificate.Thumbprint -ne $ExpectedThumbprint) {
    throw 'The signing certificate does not match the release publisher.'
}
if (-not $signature.TimeStamperCertificate) {
    throw 'The publisher signature needs a trusted timestamp.'
}
$signature.SignerCertificate | Select-Object Subject, Thumbprint, NotAfter
