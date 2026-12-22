<#
.SYNOPSIS
  Installs the Word/PowerPoint VBA add-ins and WPS Office (Writer & Presentation) JS add-ins on Windows.
#>

param(
    [switch]$Uninstall
)

$ErrorActionPreference = "Stop"

$ScriptDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$SourceRoot = Split-Path -Parent (Split-Path -Parent $ScriptDir)
if ((Test-Path (Join-Path $SourceRoot 'Cargo.toml')) -and (Test-Path (Join-Path $SourceRoot 'addins'))) {
    $BaseDir = $SourceRoot
    $WpsAddinDir = Join-Path $BaseDir 'addins\wps-docs'
    $WpsSlidesAddinDir = Join-Path $BaseDir 'addins\wps-slides'
    $WordSource = Join-Path $BaseDir 'addins\word\EqnTide.dotm'
    $PowerPointSource = Join-Path $BaseDir 'addins\powerpoint\EqnTide.ppam'
} else {
    if (Test-Path (Join-Path $ScriptDir 'word-template')) {
        $BaseDir = $ScriptDir
    } elseif (Test-Path (Join-Path (Split-Path -Parent $ScriptDir) 'word-template')) {
        $BaseDir = Split-Path -Parent $ScriptDir
    } else {
        $BaseDir = $ScriptDir
    }
    $WpsAddinDir = Join-Path $BaseDir 'wps-addin'
    $WpsSlidesAddinDir = Join-Path $BaseDir 'wps-slides-addin'
    $WordSource = Join-Path $BaseDir 'word-template\EqnTide.dotm'
    $PowerPointSource = Join-Path $BaseDir 'powerpoint-template\EqnTide.ppam'
}

function Remove-AuthAddinSection {
    param(
        [Parameter(Mandatory)]$Auth,
        [Parameter(Mandatory)][string]$SectionName,
        [Parameter(Mandatory)][string[]]$ManagedNames
    )
    $section = $Auth.$SectionName
    if (-not $section) { return }
    foreach ($name in $ManagedNames) {
        $section.PSObject.Properties.Remove($name)
    }
    $names = @(([string]$section.namelist -split '[,; ]+') | Where-Object { $_ -and $_ -notin $ManagedNames })
    $remaining = @($section.PSObject.Properties | Where-Object { $_.Name -ne 'namelist' })
    if ($names.Count -eq 0 -and $remaining.Count -eq 0) {
        $Auth.PSObject.Properties.Remove($SectionName)
    } else {
        $section | Add-Member -NotePropertyName namelist -NotePropertyValue ($names -join ',') -Force
    }
}

function Set-AuthAddinSection {
    param(
        [Parameter(Mandatory)]$Auth,
        [Parameter(Mandatory)][string]$SectionName,
        [Parameter(Mandatory)][string]$AddinName,
        [Parameter(Mandatory)][string]$AddinUrl,
        [Parameter(Mandatory)][string[]]$ManagedNames
    )
    if (-not $Auth.$SectionName) {
        $Auth | Add-Member -NotePropertyName $SectionName -NotePropertyValue ([pscustomobject]@{}) -Force
    }
    $section = $Auth.$SectionName
    foreach ($name in $ManagedNames) {
        $section.PSObject.Properties.Remove($name)
    }
    $names = @(([string]$section.namelist -split '[,; ]+') | Where-Object { $_ -and $_ -notin $ManagedNames }) + @($AddinName)
    $section | Add-Member -NotePropertyName namelist -NotePropertyValue ($names -join ',') -Force
    $section | Add-Member -NotePropertyName $AddinName -NotePropertyValue ([pscustomobject]@{
        name   = $AddinName
        enable = $true
        isload = $true
        path   = $AddinUrl
        md5    = ''
        mode   = 2
    }) -Force
}

Write-Host "==========================================================" -ForegroundColor Cyan
Write-Host " EqnTide Add-in Installer (Windows)" -ForegroundColor Cyan
Write-Host "==========================================================" -ForegroundColor Cyan

# 1. WPS Office JS Add-ins Installation (Writer + Presentation)
$WpsBasePath = Join-Path $env:APPDATA "Kingsoft\wps\jsaddons"
$WpsTargetPath = Join-Path $WpsBasePath "EqnTide"
$WpsVersionPath = Join-Path $WpsBasePath "EqnTide_1.0.0"
$WpsSlidesTargetPath = Join-Path $WpsBasePath "EqnTideSlides"
$WpsSlidesVersionPath = Join-Path $WpsBasePath "EqnTideSlides_1.0.0"
$LegacyWpsTargetPath = Join-Path $WpsBasePath "MathEditor"
$LegacyWpsVersionPath = Join-Path $WpsBasePath "MathEditor_1.0.0"
$ManagedWpsNames = @('EqnTide', 'MathEditor', 'EqnTideSlides')

if ($Uninstall) {
    foreach ($Path in @($WpsTargetPath, $WpsVersionPath, $WpsSlidesTargetPath, $WpsSlidesVersionPath, $LegacyWpsTargetPath, $LegacyWpsVersionPath)) {
        if (Test-Path $Path) {
            Write-Host "--> Removing WPS Office Add-in from $Path..." -ForegroundColor Yellow
            Remove-Item -Recurse -Force $Path
        }
    }
    $PublishXml = Join-Path $WpsBasePath 'publish.xml'
    if (Test-Path $PublishXml) {
        [xml]$config = Get-Content -Raw $PublishXml
        foreach ($Node in @($config.DocumentElement.ChildNodes)) {
            if ($Node.Attributes -and $Node.Attributes['name'] -and $Node.Attributes['name'].Value -in $ManagedWpsNames) { [void]$config.DocumentElement.RemoveChild($Node) }
        }
        if ($config.DocumentElement.ChildNodes.Count -eq 0) {
            Remove-Item -LiteralPath $PublishXml -Force
        } else {
            $config.Save($PublishXml)
        }
    }
    $AuthJson = Join-Path $WpsBasePath 'authaddin.json'
    if (Test-Path $AuthJson) {
        $auth = Get-Content -Raw $AuthJson | ConvertFrom-Json
        Remove-AuthAddinSection -Auth $auth -SectionName 'wps' -ManagedNames $ManagedWpsNames
        Remove-AuthAddinSection -Auth $auth -SectionName 'wpp' -ManagedNames $ManagedWpsNames
        if (@($auth.PSObject.Properties).Count -eq 0) {
            Remove-Item -LiteralPath $AuthJson -Force
        } else {
            [IO.File]::WriteAllText($AuthJson, ($auth | ConvertTo-Json -Depth 20), [Text.UTF8Encoding]::new($false))
        }
    }
    foreach ($EmptyDir in @($WpsBasePath, (Join-Path $env:APPDATA "Kingsoft\wps"), (Join-Path $env:APPDATA "Kingsoft"))) {
        if ((Test-Path -LiteralPath $EmptyDir) -and @(Get-ChildItem -LiteralPath $EmptyDir -Force -ErrorAction SilentlyContinue).Count -eq 0) {
            Remove-Item -LiteralPath $EmptyDir -Force -ErrorAction SilentlyContinue
        } else {
            break
        }
    }
    Write-Host "[+] EqnTide, EqnTideSlides, and legacy MathEditor WPS add-ins removed." -ForegroundColor Green
} else {
    Write-Host "--> Installing WPS Office JS Add-ins (Writer & Presentation)..." -ForegroundColor Yellow
    Remove-Item -Recurse -Force $LegacyWpsTargetPath, $LegacyWpsVersionPath -ErrorAction SilentlyContinue
    foreach ($Path in @($WpsTargetPath, $WpsVersionPath, $WpsSlidesTargetPath, $WpsSlidesVersionPath)) {
        New-Item -ItemType Directory -Path $Path -Force | Out-Null
    }
    Copy-Item -Path (Join-Path $WpsAddinDir "*") -Destination $WpsTargetPath -Recurse -Force
    Copy-Item -Path (Join-Path $WpsAddinDir "*") -Destination $WpsVersionPath -Recurse -Force
    Copy-Item -Path (Join-Path $WpsSlidesAddinDir "*") -Destination $WpsSlidesTargetPath -Recurse -Force
    Copy-Item -Path (Join-Path $WpsSlidesAddinDir "*") -Destination $WpsSlidesVersionPath -Recurse -Force

    $BridgeDataDir = Join-Path $env:LOCALAPPDATA "eqntide\EqnTide\data"
    New-Item -ItemType Directory -Path $BridgeDataDir -Force | Out-Null
    $BridgeTokenFile = Join-Path $BridgeDataDir "bridge.token"
    $BridgeToken = if (Test-Path -LiteralPath $BridgeTokenFile) { (Get-Content -Raw -LiteralPath $BridgeTokenFile).Trim() } else { "" }
    if ($BridgeToken.Length -lt 16) {
        $BridgeToken = [Guid]::NewGuid().ToString("N") + [Guid]::NewGuid().ToString("N")
        [IO.File]::WriteAllText($BridgeTokenFile, ($BridgeToken + "`n"), [Text.UTF8Encoding]::new($false))
    }
    $TokenJs = "// Generated per-user EqnTide bridge token`nwindow.EQNTIDE_BRIDGE_TOKEN = `"$BridgeToken`";`n"
    $UiLanguageFile = Join-Path $BridgeDataDir "ui.language"
    $UiLanguage = if (Test-Path -LiteralPath $UiLanguageFile -PathType Leaf) { ([string](Get-Content -Raw -LiteralPath $UiLanguageFile)).Trim() } else { "" }
    foreach ($DestDir in @($WpsTargetPath, $WpsVersionPath, $WpsSlidesTargetPath, $WpsSlidesVersionPath)) {
        [IO.File]::WriteAllText((Join-Path $DestDir "bridge-token.js"), $TokenJs, [Text.UTF8Encoding]::new($false))
        if ($UiLanguage -cin @("en", "vi", "ru")) {
            $LanguageJs = "// Generated per-user EqnTide UI language`nwindow.EQNTIDE_UI_LANGUAGE = `"$UiLanguage`";`n"
            $LanguageTarget = Join-Path $DestDir "ui-language.js"
            $LanguageStaged = Join-Path $DestDir ([IO.Path]::GetRandomFileName())
            try {
                [IO.File]::WriteAllText($LanguageStaged, $LanguageJs, [Text.UTF8Encoding]::new($false))
                Move-Item -LiteralPath $LanguageStaged -Destination $LanguageTarget -Force
            } finally {
                if (Test-Path -LiteralPath $LanguageStaged) { Remove-Item -LiteralPath $LanguageStaged -Force }
            }
        }
    }

    $PublishXml = Join-Path $WpsBasePath "publish.xml"
    if (Test-Path $PublishXml) { [xml]$config = Get-Content -Raw $PublishXml } else { [xml]$config = '<jsplugins />' }
    foreach ($Node in @($config.DocumentElement.ChildNodes)) {
        if ($Node.Attributes -and $Node.Attributes['name'] -and $Node.Attributes['name'].Value -in $ManagedWpsNames) { [void]$config.DocumentElement.RemoveChild($Node) }
    }
    $wpsPlugins = @(
        [ordered]@{ name = 'EqnTide'; type = 'wps'; version = '1.0.0'; enable = 'enable_dev'; url = 'EqnTide_1.0.0/' },
        [ordered]@{ name = 'EqnTideSlides'; type = 'wpp'; version = '1.0.0'; enable = 'enable_dev'; url = 'EqnTideSlides_1.0.0/' }
    )
    foreach ($plugin in $wpsPlugins) {
        $entry = $config.CreateElement('jsplugin')
        foreach ($pair in $plugin.GetEnumerator()) { $entry.SetAttribute($pair.Key, $pair.Value) }
        [void]$config.DocumentElement.AppendChild($entry)
    }
    $config.Save($PublishXml)

    $AuthJson = Join-Path $WpsBasePath "authaddin.json"
    $auth = if (Test-Path $AuthJson) { Get-Content -Raw $AuthJson | ConvertFrom-Json } else { [pscustomobject]@{} }
    Set-AuthAddinSection -Auth $auth -SectionName 'wps' -AddinName 'EqnTide' -AddinUrl 'EqnTide_1.0.0/' -ManagedNames $ManagedWpsNames
    Set-AuthAddinSection -Auth $auth -SectionName 'wpp' -AddinName 'EqnTideSlides' -AddinUrl 'EqnTideSlides_1.0.0/' -ManagedNames $ManagedWpsNames
    [IO.File]::WriteAllText($AuthJson, ($auth | ConvertTo-Json -Depth 20), [Text.UTF8Encoding]::new($false))

    Write-Host "[+] WPS Writer and Presentation add-ins successfully installed to $WpsBasePath" -ForegroundColor Green
}

# Retire this application's old Word web catalog entry on install AND uninstall.
# Keep unrelated Office add-ins and shared WebView loopback settings untouched.
$RegistryPath = "HKCU:\Software\Microsoft\Office\16.0\WEF\Developer"
if (Test-Path $RegistryPath) {
    Remove-ItemProperty -Path $RegistryPath -Name 'EqnTide' -ErrorAction SilentlyContinue
}
$LegacyWebAssets = Join-Path $BaseDir 'word-addin'
if (Test-Path -LiteralPath $LegacyWebAssets) {
    Remove-Item -LiteralPath $LegacyWebAssets -Recurse -Force
}

# 2. Word global template in STARTUP
Write-Host ""
$WordStartup = Join-Path $env:APPDATA 'Microsoft\Word\STARTUP'
$Template = Join-Path $WordStartup 'EqnTide.dotm'
if ($Uninstall) {
    if (Test-Path -LiteralPath $Template) {
        Remove-Item -LiteralPath $Template -Force -ErrorAction Stop
    }
} else {
    New-Item -ItemType Directory $WordStartup -Force | Out-Null
    Copy-Item $WordSource $Template -Force -ErrorAction Stop
}

# 3. PowerPoint global add-in (.ppam) + AutoLoad registry entry
$PptAddinsDir = Join-Path $env:APPDATA 'Microsoft\AddIns'
$PptTemplate = Join-Path $PptAddinsDir 'EqnTide.ppam'
$PptOfficeVersions = @('14.0', '15.0', '16.0')
if ($Uninstall) {
    if (Test-Path -LiteralPath $PptTemplate) {
        Remove-Item -LiteralPath $PptTemplate -Force -ErrorAction Stop
    }
    foreach ($Ver in $PptOfficeVersions) {
        $PptRegPath = "HKCU:\Software\Microsoft\Office\$Ver\PowerPoint\AddIns\EqnTide"
        if (Test-Path $PptRegPath) {
            Remove-Item -Path $PptRegPath -Recurse -Force -ErrorAction Stop
        }
    }
} else {
    New-Item -ItemType Directory $PptAddinsDir -Force | Out-Null
    Copy-Item $PowerPointSource $PptTemplate -Force -ErrorAction Stop
    foreach ($Ver in $PptOfficeVersions) {
        if ($Ver -eq '16.0' -or (Test-Path "HKCU:\Software\Microsoft\Office\$Ver\PowerPoint")) {
            $PptRegPath = "HKCU:\Software\Microsoft\Office\$Ver\PowerPoint\AddIns\EqnTide"
            New-Item -Path $PptRegPath -Force | Out-Null
            New-ItemProperty -Path $PptRegPath -Name 'Path' -Value $PptTemplate -PropertyType String -Force | Out-Null
            New-ItemProperty -Path $PptRegPath -Name 'AutoLoad' -Value 1 -PropertyType DWord -Force | Out-Null
        }
    }
}

Write-Host "Done! Please restart Microsoft Word, PowerPoint, or WPS Office." -ForegroundColor Cyan
Write-Host "Make sure the desktop editor application is running (listening on port 17890)." -ForegroundColor Cyan
