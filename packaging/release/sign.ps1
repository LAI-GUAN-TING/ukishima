# 替要發布的 ukishima.exe 簽章，並把要上傳的三個檔案放進 upload 資料夾。這個腳本不連網路。
param(
    [string]$Zip = (Join-Path $PSScriptRoot 'Ukishima.zip'),
    [string]$PublicKey = (Join-Path $PSScriptRoot 'public-key.txt'),
    [string]$Out = (Join-Path $PSScriptRoot 'upload'),
    [switch]$Yes
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.IO.Compression.FileSystem

$cert = Get-ChildItem Cert:\CurrentUser\My | Where-Object { $_.Subject -eq 'CN=Ukishima release key' -and $_.HasPrivateKey } | Select-Object -First 1
if (-not $cert) { throw '這台電腦沒有鑰匙。先執行 make-key.bat，或打開備份檔 Ukishima-key-backup.pfx 匯入。' }

if (Test-Path -LiteralPath $Out) { Remove-Item -LiteralPath $Out -Recurse -Force }
New-Item -ItemType Directory -Path $Out | Out-Null
Copy-Item -LiteralPath $Zip -Destination (Join-Path $Out 'Ukishima.zip')
$exe = Join-Path $Out 'ukishima.exe'
$z = [System.IO.Compression.ZipFile]::OpenRead($Zip)
try {
    $e = $z.Entries | Where-Object { $_.FullName -eq 'ukishima.exe' } | Select-Object -First 1
    if (-not $e) { throw 'zip 裡沒有 ukishima.exe。' }
    [System.IO.Compression.ZipFileExtensions]::ExtractToFile($e, $exe)
} finally { $z.Dispose() }

$v = [System.Diagnostics.FileVersionInfo]::GetVersionInfo($exe)
$version = '{0}.{1}.{2}' -f $v.FileMajorPart, $v.FileMinorPart, $v.FileBuildPart
$sum = (Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash.ToLowerInvariant()
Write-Host "版本    $version"
Write-Host "SHA-256 $sum"
if (-not $Yes) {
    Write-Host ''
    Write-Host '簽了之後，已安裝的 Ukishima 就會相信這個檔案。只簽你自己要發布的版本。'
    if ((Read-Host '確定要簽章，輸入 y') -cne 'y') { Remove-Item -LiteralPath $Out -Recurse -Force; Write-Host '沒有簽章。'; return }
}

$text = [System.Text.Encoding]::ASCII.GetBytes("ukishima release`n$version`n$sum`n")
$sha = [System.Security.Cryptography.HashAlgorithmName]::SHA256
$key = [System.Security.Cryptography.X509Certificates.ECDsaCertificateExtensions]::GetECDsaPrivateKey($cert)
$sig = $key.SignData($text, $sha)

# 用程式裡的那把公鑰檢查一次，避免簽了卻沒有人能更新。
$public = [System.Security.Cryptography.X509Certificates.ECDsaCertificateExtensions]::GetECDsaPublicKey($cert)
$q = $public.ExportParameters($false).Q
$mine = -join (@($q.X) + @($q.Y) | ForEach-Object { $_.ToString('x2') })
$known = [System.IO.File]::ReadAllText($PublicKey).Trim()
if ($mine -cne $known -or -not $public.VerifyData($text, $sig, $sha)) {
    Remove-Item -LiteralPath $Out -Recurse -Force
    throw '這把鑰匙和 public-key.txt 不一樣，沒有簽章。'
}
$hex = -join ($sig | ForEach-Object { $_.ToString('x2') })
[System.IO.File]::WriteAllText((Join-Path $Out 'ukishima.sig'), "$version $sum $hex`n")

$tag = if ($v.FileBuildPart -gt 0) { "v$version" } else { 'v{0}.{1}' -f $v.FileMajorPart, $v.FileMinorPart }
Write-Host ''
Write-Host "簽好了。發布時標籤要寫 $tag，並上傳 upload 裡的三個檔案。"
if (-not $Yes) { Start-Process explorer.exe $Out }
