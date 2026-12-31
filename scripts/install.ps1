# Install codeagentlog from GitHub Releases (Windows x86_64).
$ErrorActionPreference = "Stop"

$Repo = "lakshyaag/codeagentlog"
$InstallDir = if ($env:CODEAGENTLOG_INSTALL_DIR) { $env:CODEAGENTLOG_INSTALL_DIR } else { Join-Path $HOME ".local\bin" }
$Version = if ($env:CODEAGENTLOG_VERSION) { $env:CODEAGENTLOG_VERSION } else { "latest" }

if ([System.Runtime.InteropServices.RuntimeInformation]::OSArchitecture -ne "X64") {
  throw "codeagentlog installer: only Windows x86_64 is prebuilt. Build from source: https://github.com/$Repo#development"
}

$Archive = "codeagentlog-x86_64-pc-windows-msvc.zip"
$BaseUrl = if ($Version -eq "latest") {
  "https://github.com/$Repo/releases/latest/download"
} else {
  "https://github.com/$Repo/releases/download/$Version"
}

$Tmp = Join-Path ([System.IO.Path]::GetTempPath()) ("codeagentlog-install-" + [System.Guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Force -Path $Tmp | Out-Null

try {
  $ZipPath = Join-Path $Tmp $Archive
  $ShaPath = Join-Path $Tmp "$Archive.sha256"
  Write-Host "Downloading $Archive ($Version)..."
  Invoke-WebRequest -Uri "$BaseUrl/$Archive" -OutFile $ZipPath
  Invoke-WebRequest -Uri "$BaseUrl/$Archive.sha256" -OutFile $ShaPath

  $Expected = ((Get-Content $ShaPath -Raw).Trim() -split "\s+")[0].ToLowerInvariant()
  $Actual = (Get-FileHash -Path $ZipPath -Algorithm SHA256).Hash.ToLowerInvariant()
  if ($Actual -ne $Expected) {
    throw "Checksum mismatch for $Archive (expected $Expected, got $Actual)"
  }

  $ExtractDir = Join-Path $Tmp "extract"
  Expand-Archive -Path $ZipPath -DestinationPath $ExtractDir -Force
  New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null
  $Dest = Join-Path $InstallDir "codeagentlog.exe"
  Copy-Item (Join-Path $ExtractDir "codeagentlog.exe") $Dest -Force

  $VerOut = & $Dest --version
  Write-Host "Installed $VerOut to $Dest"

  $UserPath = [Environment]::GetEnvironmentVariable("Path", "User")
  if (-not $UserPath -or ($UserPath -split ";" | Where-Object { $_ -eq $InstallDir }).Count -eq 0) {
    $NewPath = if ($UserPath) { "$UserPath;$InstallDir" } else { $InstallDir }
    [Environment]::SetEnvironmentVariable("Path", $NewPath, "User")
    Write-Host "Added $InstallDir to user PATH. Restart your terminal to use 'codeagentlog'."
  }
} finally {
  Remove-Item -Recurse -Force $Tmp -ErrorAction SilentlyContinue
}
