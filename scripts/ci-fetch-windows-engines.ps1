param(
  [string]$OutDir = ".pare-ci-engines"
)

$ErrorActionPreference = "Stop"
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
$Work = Join-Path ([System.IO.Path]::GetTempPath()) ("pare-win-engines-" + [System.Guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Force -Path $Work | Out-Null

function Copy-IfExists($Path, $Name) {
  if (Test-Path $Path) {
    Copy-Item $Path (Join-Path $OutDir $Name) -Force
    Write-Host "Collected $Name from $Path"
    return $true
  }
  return $false
}

try {
  # 1. libwebp (cwebp, gif2webp) from Google official releases
  $webpZip = Join-Path $Work "libwebp.zip"
  $webpUrl = "https://storage.googleapis.com/downloads.webmproject.org/releases/webp/libwebp-1.5.0-windows-x64.zip"
  try {
    Invoke-WebRequest -Uri $webpUrl -OutFile $webpZip -UseBasicParsing
    Expand-Archive -Path $webpZip -DestinationPath (Join-Path $Work "webp") -Force
    Get-ChildItem -Path (Join-Path $Work "webp") -Recurse -Include "cwebp.exe","gif2webp.exe","*.dll" | ForEach-Object {
      Copy-Item $_.FullName (Join-Path $OutDir $_.Name) -Force
    }
  } catch {
    Write-Warning "Failed to download libwebp prebuilt archive: $_"
  }

  # 2. oxipng from GitHub Releases (fallback to cargo install)
  if (-not (Test-Path (Join-Path $OutDir "oxipng.exe"))) {
    try {
      cargo install oxipng --root (Join-Path $Work "cargo-oxi")
      Copy-IfExists (Join-Path $Work "cargo-oxi\bin\oxipng.exe") "oxipng.exe" | Out-Null
    } catch {
      Write-Warning "oxipng install failed: $_"
    }
  }

  # 3. gifsicle via Chocolatey
  if (-not (Test-Path (Join-Path $OutDir "gifsicle.exe"))) {
    try {
      choco install gifsicle -y --no-progress
      $gs = Get-Command gifsicle -ErrorAction SilentlyContinue
      $copied = $false
      if ($gs) { $copied = Copy-IfExists $gs.Source "gifsicle.exe" }
      if (-not $copied) {
        $chocoRoot = if ($env:ChocolateyInstall) { $env:ChocolateyInstall } else { "C:\ProgramData\chocolatey" }
        $copied = Copy-IfExists (Join-Path $chocoRoot "bin\gifsicle.exe") "gifsicle.exe"
      }
      if (-not $copied) {
        $chocoRoot = if ($env:ChocolateyInstall) { $env:ChocolateyInstall } else { "C:\ProgramData\chocolatey" }
        $foundGs = Get-ChildItem -Path (Join-Path $chocoRoot "lib\gifsicle") -Recurse -Filter "gifsicle.exe" -ErrorAction SilentlyContinue | Select-Object -First 1
        if ($foundGs) { Copy-IfExists $foundGs.FullName "gifsicle.exe" | Out-Null }
      }
    } catch {
      Write-Warning "gifsicle install failed: $_"
    }
  }

  # 4. mozjpeg (cjpeg, jpegtran) & zopflipng via vcpkg if available, else CMake from source
  $mozDir = Join-Path $Work "mozjpeg"
  if (-not (Test-Path (Join-Path $OutDir "cjpeg.exe")) -or -not (Test-Path (Join-Path $OutDir "jpegtran.exe"))) {
    try {
      git clone --depth 1 https://github.com/mozilla/mozjpeg.git $mozDir
      cmake -S $mozDir -B (Join-Path $mozDir "build") -DCMAKE_POLICY_VERSION_MINIMUM=3.5 -DENABLE_SHARED=OFF -DWITH_TURBOJPEG=OFF -DPNG_SUPPORTED=OFF
      cmake --build (Join-Path $mozDir "build") --config Release --target cjpeg-static jpegtran-static
      Copy-IfExists (Join-Path $mozDir "build\Release\cjpeg-static.exe") "cjpeg.exe" | Out-Null
      Copy-IfExists (Join-Path $mozDir "build\Release\jpegtran-static.exe") "jpegtran.exe" | Out-Null
    } catch {
      Write-Warning "mozjpeg build failed: $_"
    }
  }

  if (-not (Test-Path (Join-Path $OutDir "zopflipng.exe"))) {
    try {
      $zopDir = Join-Path $Work "zopfli"
      git clone --depth 1 https://github.com/google/zopfli.git $zopDir
      cmake -S $zopDir -B (Join-Path $zopDir "build") -DCMAKE_POLICY_VERSION_MINIMUM=3.5 -DZOPFLI_BUILD_INSTALL=OFF
      cmake --build (Join-Path $zopDir "build") --config Release --target zopflipng
      Copy-IfExists (Join-Path $zopDir "build\Release\zopflipng.exe") "zopflipng.exe" | Out-Null
    } catch {
      Write-Warning "zopflipng build failed: $_"
    }
  }

  # 5. pngquant via cargo install
  if (-not (Test-Path (Join-Path $OutDir "pngquant.exe"))) {
    try {
      cargo install pngquant --root (Join-Path $Work "cargo-pq")
      Copy-IfExists (Join-Path $Work "cargo-pq\bin\pngquant.exe") "pngquant.exe" | Out-Null
    } catch {
      Write-Warning "pngquant build failed: $_"
    }
  }

  # 6. svgcleaner via cargo install
  if (-not (Test-Path (Join-Path $OutDir "svgcleaner.exe"))) {
    try {
      cargo install svgcleaner --root (Join-Path $Work "cargo-svg")
      Copy-IfExists (Join-Path $Work "cargo-svg\bin\svgcleaner.exe") "svgcleaner.exe" | Out-Null
    } catch {
      Write-Warning "svgcleaner build failed: $_"
    }
  }

  # 7. jpegoptim via XhmikosR prebuilt Windows release or warning
  if (-not (Test-Path (Join-Path $OutDir "jpegoptim.exe"))) {
    try {
      $rel = Invoke-RestMethod -Uri "https://api.github.com/repos/XhmikosR/jpegoptim-windows/releases/latest" -UseBasicParsing
      $asset = $rel.assets | Where-Object { $_.name -match "x64.*\.zip$" } | Select-Object -First 1
      if ($asset) {
        $joZip = Join-Path $Work "jpegoptim.zip"
        Invoke-WebRequest -Uri $asset.browser_download_url -OutFile $joZip -UseBasicParsing
        Expand-Archive -Path $joZip -DestinationPath (Join-Path $Work "jo") -Force
        Get-ChildItem -Path (Join-Path $Work "jo") -Recurse -Include "jpegoptim.exe","*.dll" | ForEach-Object {
          Copy-Item $_.FullName (Join-Path $OutDir $_.Name) -Force
        }
      }
    } catch {
      Write-Warning "jpegoptim fetch failed: $_"
    }
  }

  Write-Host "Windows engines prepared in ${OutDir}:"
  Get-ChildItem $OutDir | Select-Object Name, Length | Format-Table -AutoSize
}
finally {
  Remove-Item -Recurse -Force $Work -ErrorAction SilentlyContinue
}
