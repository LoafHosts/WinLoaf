# Builds the Seelen UI notch and its helper. -Install puts them into Seelen UI, which restarts for it.
# -Package makes the one file to give to others.
param([switch]$Install, [switch]$Package)
$ErrorActionPreference = 'Stop'
$notch = (Resolve-Path "$PSScriptRoot\..\notch").Path
$dist = "$notch\dist"

# From inside the project, so its pinned toolchain is used.
Push-Location $notch
try {
    cargo build --release --target wasm32-unknown-unknown
    if ($LASTEXITCODE) { throw 'The build failed.' }
    cargo build --release --manifest-path helper\Cargo.toml
    if ($LASTEXITCODE) { throw 'The build of the helper failed.' }
} finally { Pop-Location }

$code = [IO.File]::ReadAllBytes("$notch\target\wasm32-unknown-unknown\release\winloaf_notch.wasm")
$js = [IO.File]::ReadAllText("$notch\web\loader.js").Replace('__WASM__', [Convert]::ToBase64String($code))
$css = [IO.File]::ReadAllText("$notch\web\notch.css")
$preview = [IO.File]::ReadAllText("$notch\web\preview.html").Replace('/*__CSS__*/', $css).Replace('/*__JS__*/', $js)

New-Item -ItemType Directory -Force $dist | Out-Null
[IO.File]::WriteAllText("$dist\index.js", $js)
[IO.File]::WriteAllText("$dist\index.css", $css)
[IO.File]::WriteAllText("$dist\preview.html", $preview)
Copy-Item "$notch\web\metadata.yml" $dist
"Built notch\dist: {0:N0} KB of Rust, {1:N0} KB in total" -f ($code.Length / 1000), (($js.Length + $css.Length) / 1000)

if ($Package) {
    Push-Location $notch
    try {
        cargo build --release --manifest-path setup\Cargo.toml
        if ($LASTEXITCODE) { throw 'The build of the installer failed.' }
    } finally { Pop-Location }
    Copy-Item "$notch\setup\target\release\winloaf-notch-setup.exe" "$dist\WinLoaf Notch Setup.exe"
    "Made notch\dist\WinLoaf Notch Setup.exe: {0:N1} MB" -f ((Get-Item "$dist\WinLoaf Notch Setup.exe").Length / 1e6)
}

if ($Install) {
    $target = "$env:APPDATA\com.seelen.seelen-ui\widgets\winloaf-notch"
    # When a widget changes while Seelen runs, it reloads all of them and can lose its own dock.
    # Its service ends a moment later than Seelen itself. Started before that, Seelen runs without
    # one, and the Windows key and Alt+Tab fall back to Windows' own menus.
    $running = Get-Process seelen-ui, slu-service -ErrorAction SilentlyContinue
    if ($running) {
        slu quit
        $running | Wait-Process -Timeout 20
    }
    try {
        Get-Process winloaf-helper -ErrorAction SilentlyContinue | Stop-Process -Force -PassThru | Wait-Process -Timeout 5
        New-Item -ItemType Directory -Force $target | Out-Null
        # Windows can hold on to the file of an ended program for a moment.
        for ($try = 1; $true; $try++) {
            try { Copy-Item "$notch\helper\target\release\winloaf-helper.exe" $target; break }
            catch { if ($try -eq 20) { throw }; Start-Sleep -Milliseconds 250 }
        }
        Copy-Item "$dist\index.css", "$dist\metadata.yml" $target
        # A new secret each time. Only the notch and its helper know it.
        $key = [Convert]::ToHexString([Security.Cryptography.RandomNumberGenerator]::GetBytes(16)).ToLower()
        [IO.File]::WriteAllText("$target\index.js", $js.Replace('__KEY__', $key))
        [IO.File]::WriteAllText("$target\helper.key", $key)
    } finally {
        # The desktop comes back, whatever went wrong.
        Start-Process 'shell:AppsFolder\Seelen.SeelenUI_p6yyn03m1894e!App'
    }
    "Installed in $target"
}
