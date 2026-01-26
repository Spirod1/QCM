# scripts/generate_secrets.ps1
# Génère des secrets cryptographiques si les placeholders sont détectés

$cfg = "config\config.toml"
if (-not (Test-Path $cfg)) {
    Write-Host "[WARN] config\config.toml non trouve"
    exit 0
}

$raw = Get-Content $cfg -Raw

# Patterns pour détecter les placeholders (AAAA...=)
$pattern1 = 'root_secret_b64\s*=\s*"([^"]+)"'
$pattern2 = 'ed25519_seed_b64\s*=\s*"([^"]+)"'

$m1 = [regex]::Match($raw, $pattern1)
$m2 = [regex]::Match($raw, $pattern2)

$root = if ($m1.Success) { $m1.Groups[1].Value } else { "" }
$seed = if ($m2.Success) { $m2.Groups[1].Value } else { "" }

# Vérifie si ce sont des placeholders (AAAA...=)
$needsRoot = $root -match '^A{16,}=?$' -or $root -eq ""
$needsSeed = $seed -match '^A{16,}=?$' -or $seed -eq ""

if ($needsRoot -or $needsSeed) {
    Write-Host "[INFO] Secrets placeholder detectes -> generation..."
    
    function Generate-Secret {
        # Méthode compatible PowerShell 5.1 et 7+
        $rng = [System.Security.Cryptography.RNGCryptoServiceProvider]::new()
        $bytes = New-Object byte[] 32
        $rng.GetBytes($bytes)
        $rng.Dispose()
        return [Convert]::ToBase64String($bytes)
    }
    
    if ($needsRoot) {
        $newRoot = Generate-Secret
        $raw = $raw -replace 'root_secret_b64\s*=\s*"[^"]*"', "root_secret_b64 = `"$newRoot`""
        Write-Host "[OK] root_secret_b64 genere"
    }
    
    if ($needsSeed) {
        $newSeed = Generate-Secret
        $raw = $raw -replace 'ed25519_seed_b64\s*=\s*"[^"]*"', "ed25519_seed_b64 = `"$newSeed`""
        Write-Host "[OK] ed25519_seed_b64 genere"
    }
    
    Set-Content -Path $cfg -Value $raw -NoNewline
    Write-Host "[OK] Secrets mis a jour dans config\config.toml"
} else {
    Write-Host "[OK] Secrets deja configures"
}
