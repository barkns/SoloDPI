param(
    [string]$Version = "0.6.0",
    [string]$LockFile = "Cargo.lock",
    [string]$OutFile = "dist\SoloDPI-v0.6.0-sbom.cdx.json"
)

$ErrorActionPreference = "Stop"

if (-not (Test-Path $LockFile)) {
    throw "Cargo.lock not found at: $LockFile"
}

$components = New-Object System.Collections.Generic.List[object]
$current = $null

foreach ($line in Get-Content $LockFile) {
    $trim = $line.Trim()
    if ($trim -eq "[[package]]") {
        if ($null -ne $current -and $current.name -and $current.name -ne "solodpi") {
            $comp = [ordered]@{
                type      = "library"
                "bom-ref" = "pkg:cargo/$($current.name)@$($current.version)"
                name      = $current.name
                version   = $current.version
                purl      = "pkg:cargo/$($current.name)@$($current.version)"
            }
            if ($current.checksum) {
                $comp.hashes = @([ordered]@{ alg = "SHA-256"; content = $current.checksum })
            }
            $components.Add($comp)
        }
        $current = @{ name = ""; version = ""; checksum = "" }
    } elseif ($null -ne $current) {
        if ($trim -match '^name\s*=\s*"([^"]+)"$') {
            $current.name = $Matches[1]
        } elseif ($trim -match '^version\s*=\s*"([^"]+)"$') {
            $current.version = $Matches[1]
        } elseif ($trim -match '^checksum\s*=\s*"([^"]+)"$') {
            $current.checksum = $Matches[1]
        }
    }
}

if ($null -ne $current -and $current.name -and $current.name -ne "solodpi") {
    $comp = [ordered]@{
        type      = "library"
        "bom-ref" = "pkg:cargo/$($current.name)@$($current.version)"
        name      = $current.name
        version   = $current.version
        purl      = "pkg:cargo/$($current.name)@$($current.version)"
    }
    if ($current.checksum) {
        $comp.hashes = @([ordered]@{ alg = "SHA-256"; content = $current.checksum })
    }
    $components.Add($comp)
}

# Upstream signed WinDivert 2.2.2 runtime driver (dynamically loaded, SHA-256 verified in CI)
$components.Add([ordered]@{
    type               = "library"
    "bom-ref"          = "pkg:github/basil00/WinDivert@v2.2.2"
    name               = "WinDivert"
    version            = "2.2.2"
    purl               = "pkg:github/basil00/WinDivert@v2.2.2"
    licenses           = @([ordered]@{ license = [ordered]@{ id = "LGPL-3.0-only" } })
    hashes             = @([ordered]@{ alg = "SHA-256"; content = "63cb41763bb4b20f600b6de04e991a9c2be73279e317d4d82f237b150c5f3f15" })
    externalReferences = @([ordered]@{ type = "website"; url = "https://reqrypt.org/windivert.html" })
})

$sbom = [ordered]@{
    bomFormat    = "CycloneDX"
    specVersion  = "1.5"
    serialNumber = "urn:uuid:$([guid]::NewGuid().ToString())"
    version      = 1
    metadata     = [ordered]@{
        timestamp = (Get-Date).ToUniversalTime().ToString("yyyy-MM-ddTHH:mm:ssZ")
        component = [ordered]@{
            type               = "application"
            "bom-ref"          = "pkg:github/barkns/SoloDPI@$Version"
            name               = "SoloDPI"
            version            = $Version
            licenses           = @([ordered]@{ license = [ordered]@{ id = "MIT" } })
            externalReferences = @([ordered]@{ type = "vcs"; url = "https://github.com/barkns/SoloDPI" })
        }
    }
    components   = $components.ToArray()
}

$outParent = Split-Path -Parent $OutFile
if ($outParent -and -not (Test-Path $outParent)) {
    New-Item -ItemType Directory -Force -Path $outParent | Out-Null
}
$absOut = [System.IO.Path]::GetFullPath($OutFile)
$json = $sbom | ConvertTo-Json -Depth 10
[System.IO.File]::WriteAllText($absOut, $json, [System.Text.UTF8Encoding]::new($false))
Write-Host "Generated CycloneDX 1.5 SBOM ($($components.Count) components): $OutFile"
