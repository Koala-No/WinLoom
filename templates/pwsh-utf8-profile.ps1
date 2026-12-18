# BEGIN:better-ai-windows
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
# END:better-ai-windows
