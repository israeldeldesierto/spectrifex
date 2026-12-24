# Puts the FFmpeg build named in tools/ffmpeg.lock into vendor/ffmpeg: downloads it,
# checks its SHA-256 and unpacks it, and makes the import libraries the program
# links with. Does nothing that is already done.
# Usage: powershell -File tools/get_ffmpeg.ps1 [-Tools]
#   -Tools  the full build of tools/ffmpeg-tools.lock instead, into vendor/ffmpeg-tools:
#           its ffmpeg.exe makes the test clips and the reference colours; never shipped
param([switch]$Tools)
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue' # the progress bar makes the download many times slower
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12

$repo = Split-Path $PSScriptRoot -Parent
$vendor = Join-Path $repo 'vendor'
$build = 'ffmpeg'
if ($Tools) { $build = 'ffmpeg-tools' }
$target = Join-Path $vendor $build
# Written last, so a half unpacked folder never counts as installed.
$marker = Join-Path $target 'installed.sha256'

$lock = @{}
foreach ($line in Get-Content (Join-Path $PSScriptRoot "$build.lock")) {
    $key, $value = $line.Split('=', 2)
    if ($value) { $lock[$key.Trim()] = $value.Trim() }
}
if (-not $lock['url'] -or -not $lock['sha256']) { throw "tools/$build.lock needs url= and sha256=" }

# The import libraries that come with FFmpeg are of the MinGW kind, which the
# Microsoft linker cannot load late (/DELAYLOAD): others are made from the .def
# files with its lib.exe.
function New-ImportLibraries {
    if ($Tools) { return }
    $made = Join-Path $target 'implib'
    if (Test-Path (Join-Path $made 'avfilter.lib')) { return }
    $where = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
    $tool = & $where -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -find 'VC\Tools\MSVC\**\bin\Hostx64\x64\lib.exe' |
        Select-Object -Last 1
    if (-not $tool) { throw 'lib.exe of the Visual C++ build tools was not found' }
    New-Item -ItemType Directory -Force $made | Out-Null
    foreach ($dll in 'avformat-62', 'avcodec-62', 'avutil-60', 'swresample-6', 'avfilter-11') {
        $def = Join-Path $target "lib\$dll.def"
        $out = Join-Path $made "$($dll.Split('-')[0]).lib"
        & $tool /NOLOGO /MACHINE:X64 "/DEF:$def" "/OUT:$out" | Out-Null
        if ($LASTEXITCODE -ne 0) { throw "lib.exe failed for $dll" }
    }
}

if ((Test-Path $marker) -and ((Get-Content $marker -Raw).Trim() -eq $lock['sha256'])) {
    New-ImportLibraries
    Write-Output "FFmpeg is already in $target"
    exit 0
}
if (Test-Path $target) {
    throw "$target exists and is not the build of tools/$build.lock: delete it and run this again"
}

# A new, empty folder for what comes from the network.
$work = Join-Path $vendor ('download-' + [Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Force $work | Out-Null
try {
    $zip = Join-Path $work 'ffmpeg.zip'
    Write-Output "downloading $($lock['url'])"
    Invoke-WebRequest -Uri $lock['url'] -OutFile $zip -UseBasicParsing
    $hash = (Get-FileHash $zip -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($hash -ne $lock['sha256']) {
        throw "SHA-256 does not match: expected $($lock['sha256']), got $hash"
    }
    $unpacked = Join-Path $work 'unpacked'
    Expand-Archive -Path $zip -DestinationPath $unpacked
    # The zip has one folder at its root.
    $roots = @(Get-ChildItem $unpacked -Directory)
    if ($roots.Count -ne 1) { throw "expected one folder in the zip, found $($roots.Count)" }
    Move-Item $roots[0].FullName $target
    Set-Content -Path $marker -Value $lock['sha256'] -Encoding ascii
    New-ImportLibraries
    Write-Output "FFmpeg is in $target"
} finally {
    Remove-Item -Recurse -Force $work
}
