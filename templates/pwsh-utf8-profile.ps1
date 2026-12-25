# BEGIN:winloom
$utf8NoBom = New-Object System.Text.UTF8Encoding($false)
[Console]::InputEncoding  = $utf8NoBom
[Console]::OutputEncoding = $utf8NoBom
$OutputEncoding           = $utf8NoBom
$env:PYTHONUTF8           = '1'
$env:BAT_PAGING           = 'never'
$env:GIT_PAGER            = 'cat'
$env:PAGER                = 'cat'
if ($env:SCOOP) {
    $scoopShims = Join-Path $env:SCOOP 'shims'
    if ((Test-Path $scoopShims) -and (($env:PATH -split ';') -notcontains $scoopShims)) {
        $env:PATH = "$scoopShims;$env:PATH"
    }
}
foreach ($wlBin in @(
    (Join-Path $env:USERPROFILE '.winloom\bin'),
    (Join-Path $env:USERPROFILE '.better-ai-windows\bin')
)) {
    if ((Test-Path $wlBin) -and (($env:PATH -split ';') -notcontains $wlBin)) {
        $env:PATH = "$wlBin;$env:PATH"
    }
}
# END:winloom
