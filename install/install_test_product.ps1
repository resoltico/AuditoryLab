# SPDX-License-Identifier: AGPL-3.0-only
# Product expectations and smoke inputs for the shared Windows installer harness.
@{
    Command = 'auditorylab'
    Environment = 'AUDITORYLAB'
    Checksums = 'SHA256SUMS'
    BlockingArguments = 'inspect --stdin'
    Smoke = {
        param([string]$Executable, [string]$Workspace)
        $recipe = Join-Path $Workspace 'tone.toml'
        & $Executable new tone --output $recipe | Out-Null
        Check 'installed CLI creates a recipe' ($LASTEXITCODE -eq 0 -and (Test-Path -LiteralPath $recipe))
        & $Executable inspect --file $recipe | Out-Null
        Check 'installed CLI inspects its created recipe without playback' ($LASTEXITCODE -eq 0)
    }
}
