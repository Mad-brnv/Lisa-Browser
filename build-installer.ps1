$ErrorActionPreference = 'Stop'
Set-Location -LiteralPath $PSScriptRoot

function Show-Error([string]$message, [string]$title = 'Lisa Browser — ошибка') {
    Add-Type -AssemblyName PresentationFramework
    [System.Windows.MessageBox]::Show($message, $title, 'OK', 'Error') | Out-Null
}

function Find-InnoCompiler {
    $candidates = [System.Collections.Generic.List[string]]::new()

    # Explicit override is useful for custom installation folders.
    if ($env:ISCC_PATH) { $candidates.Add($env:ISCC_PATH) }

    # Search PATH first.
    foreach ($commandName in @('ISCC.exe', 'ISCC')) {
        $command = Get-Command $commandName -ErrorAction SilentlyContinue | Select-Object -First 1
        if ($command -and $command.Source) { $candidates.Add($command.Source) }
    }

    # Standard per-machine and per-user installation folders (Inno Setup 6 and 7).
    $roots = @(
        $env:ProgramFiles,
        ${env:ProgramFiles(x86)},
        (Join-Path $env:LOCALAPPDATA 'Programs'),
        $env:LOCALAPPDATA
    ) | Where-Object { $_ -and (Test-Path -LiteralPath $_) } | Select-Object -Unique

    foreach ($root in $roots) {
        foreach ($version in @('7', '6')) {
            $candidates.Add((Join-Path $root "Inno Setup $version\ISCC.exe"))
            $candidates.Add((Join-Path $root "JRSoftware\Inno Setup $version\ISCC.exe"))
        }
    }

    # App Paths registration, if present.
    foreach ($key in @(
        'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths\ISCC.exe',
        'HKLM:\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\App Paths\ISCC.exe',
        'HKCU:\SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths\ISCC.exe'
    )) {
        try {
            $item = Get-Item -LiteralPath $key -ErrorAction Stop
            $value = $item.GetValue('')
            if ($value) { $candidates.Add([string]$value) }
        } catch { }
    }

    # Look up the install directory from Windows uninstall records.
    $uninstallRoots = @(
        'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall',
        'HKLM:\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall',
        'HKCU:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall'
    )
    foreach ($root in $uninstallRoots) {
        if (Test-Path -LiteralPath $root) {
            foreach ($app in (Get-ItemProperty -Path (Join-Path $root '*') -ErrorAction SilentlyContinue)) {
                if ($app.DisplayName -match 'Inno Setup') {
                    if ($app.InstallLocation) {
                        $candidates.Add((Join-Path ([string]$app.InstallLocation) 'ISCC.exe'))
                    }
                    if ($app.UninstallString -match '^\s*"?([^" ]+\\unins[^" ]*\.exe)') {
                        $uninstallDir = Split-Path -Parent $Matches[1]
                        $candidates.Add((Join-Path $uninstallDir 'ISCC.exe'))
                    }
                }
            }
        }
    }

    # Last resort: search only likely program directories, not the whole disk.
    foreach ($root in $roots) {
        try {
            $found = Get-ChildItem -LiteralPath $root -Filter 'ISCC.exe' -File -Recurse -ErrorAction SilentlyContinue |
                Where-Object { $_.FullName -match 'Inno Setup' } | Select-Object -First 1
            if ($found) { $candidates.Add($found.FullName) }
        } catch { }
    }

    foreach ($candidate in $candidates) {
        if ($candidate -and (Test-Path -LiteralPath $candidate -PathType Leaf)) {
            return (Resolve-Path -LiteralPath $candidate).Path
        }
    }
    return $null
}

$iss = Join-Path $PSScriptRoot 'packaging\windows\Lisa.iss'
$dist = Join-Path $PSScriptRoot 'dist'
$log = Join-Path $PSScriptRoot 'build-installer.log'
$stdout = Join-Path $env:TEMP ("lisa-build-$PID-out.log")
$stderr = Join-Path $env:TEMP ("lisa-build-$PID-err.log")

try {
    $versionMatch = [regex]::Match((Get-Content -LiteralPath (Join-Path $PSScriptRoot 'Cargo.toml') -Raw), '(?ms)^\[package\].*?^version\s*=\s*"([^"]+)"')
    if (-not $versionMatch.Success) { throw 'Не удалось прочитать версию из Cargo.toml.' }
    $version = $versionMatch.Groups[1].Value

    $iscc = Find-InnoCompiler
    if (-not $iscc) {
        Show-Error "Inno Setup установлен, но я не смог найти ISCC.exe.`n`nПроверь, что установлен именно Inno Setup Compiler, а не только другой компонент.`n`nМожно указать путь вручную в PowerShell:`n`$env:ISCC_PATH = 'C:\путь\к\ISCC.exe'`n`nЧтобы найти файл, выполни:`nGet-ChildItem 'C:\Program Files*','`$env:LOCALAPPDATA\Programs' -Filter ISCC.exe -Recurse -ErrorAction SilentlyContinue`n`nПосле этого снова запусти build-installer-hidden.vbs."
        exit 1
    }

    $cargo = (Get-Command cargo.exe -ErrorAction Stop).Source
    $build = Start-Process -FilePath $cargo `
        -ArgumentList 'build --release --locked --bin lisa' `
        -WorkingDirectory $PSScriptRoot `
        -WindowStyle Hidden -Wait -PassThru `
        -RedirectStandardOutput $stdout -RedirectStandardError $stderr

    $outText = if (Test-Path -LiteralPath $stdout) { Get-Content -LiteralPath $stdout -Raw } else { '' }
    $errText = if (Test-Path -LiteralPath $stderr) { Get-Content -LiteralPath $stderr -Raw } else { '' }
    [IO.File]::WriteAllText($log, "CARGO STDOUT`r`n$outText`r`nCARGO STDERR`r`n$errText", [Text.UTF8Encoding]::new($false))
    Remove-Item $stdout, $stderr -Force -ErrorAction SilentlyContinue
    if ($build.ExitCode -ne 0) {
        Show-Error "Сборка Lisa завершилась с кодом $($build.ExitCode).`nПодробности: $log"
        exit $build.ExitCode
    }

    $exe = Join-Path $PSScriptRoot 'target\release\lisa.exe'
    if (-not (Test-Path -LiteralPath $exe)) { throw "Не найден собранный файл: $exe" }

    New-Item -ItemType Directory -Force -Path $dist | Out-Null
    $env:LISA_VERSION = $version
    $compile = Start-Process -FilePath $iscc `
        -ArgumentList ("/Qp `"$iss`"") `
        -WorkingDirectory $PSScriptRoot `
        -WindowStyle Hidden -Wait -PassThru `
        -RedirectStandardOutput $stdout -RedirectStandardError $stderr
    $outText = if (Test-Path -LiteralPath $stdout) { Get-Content -LiteralPath $stdout -Raw } else { '' }
    $errText = if (Test-Path -LiteralPath $stderr) { Get-Content -LiteralPath $stderr -Raw } else { '' }
    Add-Content -LiteralPath $log -Value "`r`nINNO SETUP STDOUT`r`n$outText`r`nINNO SETUP STDERR`r`n$errText" -Encoding utf8
    Remove-Item $stdout, $stderr -Force -ErrorAction SilentlyContinue
    if ($compile.ExitCode -ne 0) {
        Show-Error "Inno Setup не смог собрать установщик (код $($compile.ExitCode)).`nПодробности: $log"
        exit $compile.ExitCode
    }

    $setup = Join-Path $dist "Lisa-Browser-Setup-$version.exe"
    if (-not (Test-Path -LiteralPath $setup)) { throw "Установщик не найден: $setup`nСм. $log" }
    Add-Type -AssemblyName PresentationFramework
    [System.Windows.MessageBox]::Show(
        "Установщик Lisa готов:`n$setup`n`nОбнаружен компилятор: $iscc`nОн добавит Lisa в список установленных приложений Windows.",
        'Lisa Browser — готово', 'OK', 'Information'
    ) | Out-Null
}
catch {
    $_ | Out-String | Out-File -LiteralPath $log -Append -Encoding utf8
    Show-Error "Не удалось собрать установщик.`nПодробности: $log"
    exit 1
}
