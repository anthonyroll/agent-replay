$ErrorActionPreference = 'Stop'
$files = git -C "$PSScriptRoot/.." ls-files -- '*.md'
if ($LASTEXITCODE -ne 0 -or !$files) { throw 'Liste des documents indisponible.' }

$index = Get-Content -Raw -Encoding utf8 -LiteralPath "$PSScriptRoot/../docs/specs/README.md"
foreach ($spec in $files -like 'docs/specs/*.spec.md') {
    $name = Split-Path -Leaf $spec
    if (!$index.Contains("]($name)")) { throw "$name manque au sommaire des fiches." }
}

$count = 0
foreach ($file in $files) {
    $source = Join-Path "$PSScriptRoot/.." $file
    $body = Get-Content -Raw -Encoding utf8 -LiteralPath $source
    foreach ($link in [regex]::Matches($body, '\[[^\]]+\]\(([^)]+)\)')) {
        $href = $link.Groups[1].Value
        if ($href -match '^[a-z]+:') { continue }
        $path, $anchor = $href -split '#', 2
        $target = if ($path) { Join-Path (Split-Path $source) $path } else { $source }
        if (!(Test-Path -LiteralPath $target)) { throw "$file -> $href" }
        if ($anchor) {
            $headings = Get-Content -Encoding utf8 -LiteralPath $target |
                Where-Object { $_ -match '^#+ ' } |
                ForEach-Object {
                    ($_.TrimStart('#').Trim().ToLowerInvariant() -replace '[^\p{L}\p{N} _-]', '') -replace ' ', '-'
                }
            if ($anchor -notin $headings) { throw "$file -> $href" }
        }
        $count++
    }
}
Write-Output "$count liens locaux et ancres valides."
