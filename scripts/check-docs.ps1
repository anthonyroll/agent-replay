$ErrorActionPreference = 'Stop'
$logs = git -C "$PSScriptRoot/.." -c core.quotePath=false ls-files -- ':(icase)*.jsonl' ':(icase)*.ndjson' ':(icase)*.log'
if ($LASTEXITCODE -ne 0) { throw 'Liste des journaux indisponible.' }
foreach ($log in $logs) {
    if ($log -cnotlike 'tests/fixtures/*') { throw "Journal versionné hors des données fictives : $log" }
}

$files = git -C "$PSScriptRoot/.." ls-files -- '*.md'
if ($LASTEXITCODE -ne 0 -or !$files) { throw 'Liste des documents indisponible.' }

$index = Get-Content -Encoding utf8 -LiteralPath "$PSScriptRoot/../docs/specs/README.md"
$tasks = @{}
$pending = $false
foreach ($line in $index) {
    if ($line -like '## À réaliser*') { $pending = $true }
    if ($line -like '## Livré*') { $pending = $false }
    if ($line -notmatch '^\|\s*(\d+(?:\.\d+)?)\s*\|[^|]*\.spec\.md') { continue }
    $id = $Matches[1]
    if ($tasks.ContainsKey($id)) { throw "Tâche $id en double." }
    $columns = $line.Split('|').Trim()
    if ($columns[2] -notmatch '\((\d+)-[^)]+\.spec\.md(?:#[^)]+)?\)' -or $Matches[1] -ne $id.Split('.')[0]) {
        throw "Fiche incorrecte pour la tâche $id."
    }
    $tasks[$id] = @{ Pending = $pending; Order = $tasks.Count; Requires = $columns[3] -split ',\s*' }
}
foreach ($id in $tasks.Keys) {
    $task = $tasks[$id]
    foreach ($required in $task.Requires) {
        if ($required -in 'Aucun', '5 bis') { continue }
        $dependency = $tasks[$required]
        if (!$dependency -or ($dependency.Pending -and (!$task.Pending -or $dependency.Order -ge $task.Order))) {
            throw "Prérequis absent ou hors ordre pour $id : $required."
        }
    }
}
foreach ($spec in $files -like 'docs/specs/*.spec.md') {
    $name = Split-Path -Leaf $spec
    if (!($index -like "*]($name)*")) { throw "$name manque au sommaire des fiches." }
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
