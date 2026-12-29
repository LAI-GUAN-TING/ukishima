# 產生發布用的鑰匙。只需要做一次。
# 私鑰留在這台電腦的 Windows 憑證存放區（目前使用者），備份檔用你設的密碼加密。這個腳本不連網路。
param(
    [string]$Backup = (Join-Path ([Environment]::GetFolderPath('MyDocuments')) 'Ukishima-key-backup.pfx'),
    [string]$Out = (Join-Path $PSScriptRoot 'public-key.txt'),
    [securestring]$Password
)
$ErrorActionPreference = 'Stop'
$Subject = 'CN=Ukishima release key'

function Public-Key($cert) {
    $k = [System.Security.Cryptography.X509Certificates.ECDsaCertificateExtensions]::GetECDsaPublicKey($cert)
    $q = $k.ExportParameters($false).Q
    -join (@($q.X) + @($q.Y) | ForEach-Object { $_.ToString('x2') })
}

$cert = Get-ChildItem Cert:\CurrentUser\My | Where-Object { $_.Subject -eq $Subject -and $_.HasPrivateKey } | Select-Object -First 1
if ($cert) {
    Write-Host '這台電腦已經有鑰匙，沿用原本的，不會重做。'
} else {
    Write-Host '正在產生鑰匙……'
    $cert = New-SelfSignedCertificate -Type Custom -Subject $Subject -FriendlyName 'Ukishima release key' -KeyAlgorithm ECDSA_nistP256 `
        -KeyUsage DigitalSignature -KeyExportPolicy Exportable -CertStoreLocation Cert:\CurrentUser\My -NotAfter (Get-Date).AddYears(30)
}

if (Test-Path -LiteralPath $Backup) {
    Write-Host "備份檔已經存在，沒有更動：$Backup"
} else {
    if (-not $Password) {
        Write-Host ''
        Write-Host '替備份檔設一個密碼（輸入時畫面不會顯示）。忘記密碼就打不開備份，請記好。'
        while ($true) {
            $Password = Read-Host '密碼' -AsSecureString
            $again = Read-Host '再輸入一次' -AsSecureString
            $a = (New-Object System.Net.NetworkCredential('', $Password)).Password
            $b = (New-Object System.Net.NetworkCredential('', $again)).Password
            if ($a -cne $b) { Write-Host '兩次不一樣，再試一次。'; continue }
            if ($a.Length -lt 10) { Write-Host '至少要 10 個字元。'; continue }
            break
        }
        $a = $b = $null
    }
    Export-PfxCertificate -Cert $cert -FilePath $Backup -Password $Password -CryptoAlgorithmOption AES256_SHA256 | Out-Null
}

$public = Public-Key $cert
if ($public.Length -ne 128) { throw '鑰匙的格式不對。' }
[System.IO.File]::WriteAllText($Out, "$public`r`n")

Write-Host ''
Write-Host '完成。'
Write-Host "  公開的那一半（可以給任何人看）：$Out"
Write-Host "  私鑰的備份（加密）：$Backup"
Write-Host '請把備份檔複製到隨身碟或別的安全地方。不要上傳到 GitHub，也不要貼到聊天裡。'
