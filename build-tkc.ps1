# Windows x64, PowerShell 7, Rust toolchain from rust-toolchain.toml,
# Visual Studio 2022 C++ tools. No game required. All outputs stay under target.
param([switch]$VerifyOnly)
$ErrorActionPreference = 'Stop'
Push-Location $PSScriptRoot
$priorLink = $env:CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_LINKER
$priorInc = $env:CARGO_INCREMENTAL
try {
    if (!$VerifyOnly) {
        cargo build --offline --locked --release --target x86_64-pc-windows-msvc -p truekeys-runtime --features tkc-standalone
        if ($LASTEXITCODE) {throw 'Build failed'}
        $env:CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_LINKER='link.exe'
        $env:CARGO_INCREMENTAL='0'
        cargo test --offline --locked --target x86_64-pc-windows-msvc -p truekeys-host -p truekeys-controls -p truekeys-runtime --features tkc-standalone
        if ($LASTEXITCODE) {throw 'Tests failed'}
    }
    $dir=Join-Path $PSScriptRoot 'target\TKC-0.3.7-DropIn'
    $zip=Join-Path $PSScriptRoot 'target\tkc-controls-0.3.7-dropin-windows.zip'
    $dll='target\x86_64-pc-windows-msvc\release\truekeys_runtime.dll'
    New-Item -ItemType Directory -Force -Path "$dir\mods" | Out-Null
    Copy-Item -LiteralPath $dll -Destination "$dir\mods\tkc-controls.dll"
    Get-Content -LiteralPath README-TKC.txt,THIRD-PARTY.md,LICENSE | Set-Content -LiteralPath "$dir\README-TKC.txt" -Encoding utf8NoBOM
    $newZip = "$zip.$([Guid]::NewGuid().ToString('N')).tmp"
    $archive=[IO.Compression.ZipFile]::Open($newZip,[IO.Compression.ZipArchiveMode]::Create)
    try{
        foreach ($name in 'mods/tkc-controls.dll','README-TKC.txt'){
            [void][IO.Compression.ZipFileExtensions]::CreateEntryFromFile($archive,"$dir\$name",$name)
        }
    }finally{$archive.Dispose()}
    [IO.File]::Move($newZip,$zip,$true)

    $compiler=Get-Command cl.exe -ErrorAction SilentlyContinue
    if ($compiler) { $cl=$compiler.Source } else {
        $vs = & "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe" -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
        $cl=(Get-ChildItem "$vs\VC\Tools\MSVC\*\bin\Hostx64\x64\cl.exe" | Sort-Object FullName -Descending | Select-Object -First 1).FullName
    }
    & $cl /nologo /c /Zl /Fotarget\fixture.obj fixture.c
    if ($LASTEXITCODE) {throw 'Fixture compilation failed'}
    $lld=Join-Path (rustc --print sysroot) 'lib\rustlib\x86_64-pc-windows-msvc\bin\rust-lld.exe'
    & $lld -flavor link /dll /noentry /machine:x64 /nodefaultlib /include:tkc_test_data /timestamp:1794606036 /out:target\fixture.dll target\fixture.obj
    if ($LASTEXITCODE) {throw 'Fixture link failed'}
    rustc --edition 2021 smoke.rs -o target\smoke.exe
    if ($LASTEXITCODE) {throw 'Host build failed'}
    foreach ($mode in 'default','legacy','off','debug','fixture','disabled','vodka-new','vodka-old','larp-new','larp-old') {
        $d="target\$mode Ларп $([Guid]::NewGuid().ToString('N').Substring(0,8))"
        [IO.Compression.ZipFile]::ExtractToDirectory($zip,(Join-Path $PSScriptRoot $d))
        if ((Get-FileHash "$d\mods\tkc-controls.dll").Hash -ne (Get-FileHash $dll).Hash) {throw 'DLL mismatch'}
        New-Item -ItemType Directory -Path "$d\bin" | Out-Null
        New-Item -ItemType File -Path "$d\tkc-smoke-only" | Out-Null
        if ($mode -in 'legacy','off') {
            New-Item -ItemType File -Path "$d\quiet" | Out-Null
            New-Item -ItemType Directory -Path "$d\logs" | Out-Null
            Set-Content "$d\logs\tkc.log" 'keep previous log'
            Set-Content "$d\tkc.ini" 'toggle = Home'
            if ($mode -eq 'off') {Add-Content "$d\tkc.ini" 'debug = off'}
        }
        if ($mode -in 'debug','fixture') {Set-Content "$d\tkc.ini" 'debug = on'}
        if ($mode -eq 'fixture') {Copy-Item target\fixture.dll "$d\fixture.dll"}
        if ($mode -eq 'disabled') {
            Set-Content -LiteralPath "$d\tkc.ini" -Value @('toggle = F4','enabled = off','debug = on')
            Set-Content -LiteralPath "$d\bin\truekeys.ini" -Value "# preserve me"
            $before=(Get-FileHash "$d\bin\truekeys.ini").Hash
        }
        if ($mode -match '^(vodka|larp)-(new|old)$') {
            $hostName=$Matches[1]
            $vodka=$hostName -eq 'vodka'
            $ini=if ($vodka) {"$d\truekeys.ini"}else{"$d\bin\truekeys.ini"}
            $expected=if ($vodka){'on'}else{'off'}
            $prior=if ($vodka){'off'}else{'on'}
            if ($mode.EndsWith('-old')) {Set-Content -LiteralPath $ini -Value @('[options]',"vodka = $prior",'[native]','Up = PHONE')}
            Copy-Item -LiteralPath 'target\smoke.exe' -Destination "$d\$hostName.exe"
            & "$d\$hostName.exe" $d
            if($LASTEXITCODE){throw "host smoke failed $mode"}
            if(!(Select-String -LiteralPath $ini -Pattern "^vodka = $expected$" -Quiet)){throw "host flag $mode"}
            if($mode.EndsWith('-old') -and !(Select-String -LiteralPath $ini -SimpleMatch 'Up = PHONE' -Quiet)){throw 'lost phone binding'}
            Write-Output "Host test passed $mode"
            continue
        }
        .\target\smoke.exe $d
        if ($LASTEXITCODE) {throw "Load failed $mode $LASTEXITCODE"}
        if ($mode -eq 'disabled' -and (Get-FileHash "$d\bin\truekeys.ini").Hash -ne $before) {throw 'Settings changed'}
        if ($mode -in 'default','legacy','off') {continue}
        Copy-Item -LiteralPath "$d\logs\tkc.log" -Destination "target\smoke-$mode.log"
    }
    Get-FileHash $dll,$zip | Format-List Path,Hash
} finally {
    $env:CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_LINKER=$priorLink
    $env:CARGO_INCREMENTAL=$priorInc
    Pop-Location
}
