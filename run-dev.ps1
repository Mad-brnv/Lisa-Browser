$ErrorActionPreference = 'Stop'
Set-Location -LiteralPath $PSScriptRoot

# Development profile is deliberately separate from the installed Lisa profile.
Remove-Item Env:AXIOM_PROFILE -ErrorAction SilentlyContinue
Remove-Item Env:AXIOM_NO_HANDOFF -ErrorAction SilentlyContinue
Remove-Item Env:LISA_PROFILE -ErrorAction SilentlyContinue
$env:LISA_PROFILE = Join-Path $env:LOCALAPPDATA 'LisaBrowser-Dev'
$env:LISA_NO_HANDOFF = '1'

$log = Join-Path $PSScriptRoot 'run-dev-build.log'
$stdout = Join-Path $env:TEMP ("lisa-cargo-$PID-out.log")
$stderr = Join-Path $env:TEMP ("lisa-cargo-$PID-err.log")

try {
    $cargo = (Get-Command cargo.exe -ErrorAction Stop).Source
    $build = Start-Process -FilePath $cargo `
        -ArgumentList 'build --release --locked --bin lisa' `
        -WorkingDirectory $PSScriptRoot `
        -WindowStyle Hidden -Wait -PassThru `
        -RedirectStandardOutput $stdout -RedirectStandardError $stderr

    $outText = if (Test-Path -LiteralPath $stdout) { Get-Content -LiteralPath $stdout -Raw } else { '' }
    $errText = if (Test-Path -LiteralPath $stderr) { Get-Content -LiteralPath $stderr -Raw } else { '' }
    [IO.File]::WriteAllText($log, "STDOUT`r`n$outText`r`nSTDERR`r`n$errText", [Text.UTF8Encoding]::new($false))
    Remove-Item $stdout, $stderr -Force -ErrorAction SilentlyContinue

    if ($build.ExitCode -ne 0) {
        Add-Type -AssemblyName PresentationFramework
        [System.Windows.MessageBox]::Show(
            "Lisa не собралась (код $($build.ExitCode)). Подробности в файле:`n$log",
            'Lisa Browser — ошибка сборки', 'OK', 'Error'
        ) | Out-Null
        exit $build.ExitCode
    }

    $exe = Join-Path $PSScriptRoot 'target\release\lisa.exe'
    if (-not (Test-Path -LiteralPath $exe)) {
        throw "Не найден файл: $exe"
    }

    # Release GUI binary: no console window; stderr is redirected by the app to lisa.log.
    Start-Process -FilePath $exe -WorkingDirectory $PSScriptRoot | Out-Null
}
catch {
    $_ | Out-String | Out-File -LiteralPath $log -Append -Encoding utf8
    Add-Type -AssemblyName PresentationFramework
    [System.Windows.MessageBox]::Show(
        "Не удалось запустить Lisa. Подробности в файле:`n$log",
        'Lisa Browser — ошибка запуска', 'OK', 'Error'
    ) | Out-Null
    exit 1
}
