# Builds the Microsoft Store package for Flanker.
# Fill in the three values Partner Center shows under Product management > Product identity, then run:
#   powershell -ExecutionPolicy Bypass -File store\build-store.ps1 -IdentityName "12345Name.Flanker" -Publisher "CN=XXXXXXXX-..." -PublisherDisplayName "Your Name"
# The result, store\Flanker-<version>.msix, is unsigned on purpose: the Store signs it.
param(
  [Parameter(Mandatory)] [string] $IdentityName,
  [Parameter(Mandatory)] [string] $Publisher,
  [Parameter(Mandatory)] [string] $PublisherDisplayName,
  [string] $Version = '1.0.0.0'
)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
$fl = Join-Path $root 'flanker'
$out = Join-Path $PSScriptRoot 'package'
Remove-Item -Recurse -Force $out -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force $out, "$out\Assets", "$out\ui", "$out\lists" | Out-Null

Push-Location $fl; cargo build --release; if ($LASTEXITCODE) { throw 'build failed' }; Pop-Location
Copy-Item "$fl\target\release\flanker.exe" $out
foreach ($f in 'app.css','app.html','app.js','dock.js','hide.js','icons.js','icons.json','logo.png','day.jpg','night.jpg','home.css','home.js','quotes.js','readability.js','reader.js') { Copy-Item "$fl\ui\$f" "$out\ui\" }
Copy-Item "$root\spike\lists\manifest.json", "$root\spike\lists\resources-full.json" "$out\lists\"
Copy-Item "$root\spike\lists\[0-9][0-9]-*.txt" "$out\lists\"

# icons in every size Windows and the Store ask for, from the 1024 px master
python -I "$PSScriptRoot\make-assets.py" "$root\design\icon\flanker-1024.png" "$out\Assets"
if ($LASTEXITCODE) { throw 'icons failed' }

$types = '.pdf','.html','.htm','.xhtml','.mhtml','.mht','.svg','.webp','.avif' | ForEach-Object { "<uap:FileType>$_</uap:FileType>" }
@"
<?xml version="1.0" encoding="utf-8"?>
<Package xmlns="http://schemas.microsoft.com/appx/manifest/foundation/windows10" xmlns:uap="http://schemas.microsoft.com/appx/manifest/uap/windows10" xmlns:rescap="http://schemas.microsoft.com/appx/manifest/foundation/windows10/restrictedcapabilities" IgnorableNamespaces="uap rescap">
  <Identity Name="$IdentityName" Publisher="$Publisher" Version="$Version" ProcessorArchitecture="x64"/>
  <Properties>
    <DisplayName>Flanker</DisplayName>
    <PublisherDisplayName>$PublisherDisplayName</PublisherDisplayName>
    <Logo>Assets\StoreLogo.png</Logo>
    <Description>A light, fast browser with built-in ad blocking.</Description>
  </Properties>
  <Dependencies><TargetDeviceFamily Name="Windows.Desktop" MinVersion="10.0.17763.0" MaxVersionTested="10.0.26100.0"/></Dependencies>
  <Resources><Resource Language="en-us"/></Resources>
  <Applications>
    <Application Id="Flanker" Executable="flanker.exe" EntryPoint="Windows.FullTrustApplication">
      <uap:VisualElements DisplayName="Flanker" Description="A light, fast browser with built-in ad blocking." BackgroundColor="transparent" Square150x150Logo="Assets\Square150x150Logo.png" Square44x44Logo="Assets\Square44x44Logo.png">
        <uap:DefaultTile Wide310x150Logo="Assets\Wide310x150Logo.png" Square310x310Logo="Assets\Square310x310Logo.png" Square71x71Logo="Assets\Square71x71Logo.png"/>
      </uap:VisualElements>
      <Extensions>
        <uap:Extension Category="windows.protocol"><uap:Protocol Name="http"><uap:DisplayName>Flanker</uap:DisplayName></uap:Protocol></uap:Extension>
        <uap:Extension Category="windows.protocol"><uap:Protocol Name="https"><uap:DisplayName>Flanker</uap:DisplayName></uap:Protocol></uap:Extension>
        <uap:Extension Category="windows.fileTypeAssociation"><uap:FileTypeAssociation Name="flankerpages"><uap:DisplayName>Flanker</uap:DisplayName><uap:SupportedFileTypes>$($types -join '')</uap:SupportedFileTypes></uap:FileTypeAssociation></uap:Extension>
      </Extensions>
    </Application>
  </Applications>
  <Capabilities><rescap:Capability Name="runFullTrust"/></Capabilities>
</Package>
"@ | Set-Content "$out\AppxManifest.xml" -Encoding utf8

$sdk = Get-ChildItem 'C:\Program Files (x86)\Windows Kits\10\bin' -Recurse -Filter makeappx.exe | Where-Object { $_.FullName -like '*\x64\*' } | Select-Object -Last 1
$pkg = Join-Path $PSScriptRoot "Flanker-$Version.msix"
& $sdk.FullName pack /d $out /p $pkg /o | Select-Object -Last 1
"Ready for Partner Center: $pkg"
