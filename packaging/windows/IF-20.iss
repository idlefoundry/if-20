; The IF-20's installer for Windows (Inno Setup 6), made by packaging/windows/package.sh from
; the bundles it stages, as the CA-72's scripts/installer/CA-72.iss: IF-20.vst3 into
; Common Files\VST3, IF-20.clap into Common Files\CLAP, the desktop application IF-20.exe (with
; its icon and a Start menu shortcut) and the licence, notices and uninstaller into
; Program Files\Idle Foundry\IF-20. The licence (GPL-3.0-or-later) is shown before installing.
;
; Defines, from package.sh: Version (Cargo.toml's), NumericVersion (its x.y.z), Stage (the
; staged files), Output (where the installer goes), and Sign when an Authenticode signing
; command named "if20" is given to ISCC (/Sif20=...), which then signs the installer and the
; uninstaller.

#ifndef Version
  #error Run from packaging/windows/package.sh, which defines Version, Stage and Output
#endif
#ifndef NumericVersion
  #define NumericVersion Version
#endif

[Setup]
; Never change the AppId: it is how a later installer finds this one's installation.
AppId={{BB1E8ED1-6A43-4228-A840-870D4C4D2DB7}
AppName=IF-20
AppVersion={#Version}
AppVerName=IF-20 {#Version}
AppPublisher=Idle Foundry Ltd.
AppPublisherURL=https://github.com/idlefoundry/if-20
AppSupportURL=https://github.com/idlefoundry/if-20/issues
AppUpdatesURL=https://github.com/idlefoundry/if-20/releases
AppCopyright=Copyright (C) 2026 Idle Foundry Ltd. GNU GPL version 3 or later.
DefaultDirName={commonpf64}\Idle Foundry\IF-20
DisableDirPage=yes
DisableProgramGroupPage=yes
DisableWelcomePage=no
LicenseFile={#Stage}\LICENSE.txt
PrivilegesRequired=admin
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
OutputDir={#Output}
OutputBaseFilename=IF-20-{#Version}-Windows-setup
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
UninstallDisplayName=IF-20 {#Version}
VersionInfoVersion={#NumericVersion}
VersionInfoProductVersion={#NumericVersion}
VersionInfoProductTextVersion={#Version}
VersionInfoCompany=Idle Foundry Ltd.
VersionInfoDescription=IF-20 installer
#ifdef Sign
SignTool=if20
SignedUninstaller=yes
#endif

[Types]
Name: "full"; Description: "VST3 and CLAP plug-ins and the standalone application"
Name: "custom"; Description: "Choose what to install"; Flags: iscustom

[Components]
Name: "vst3"; Description: "VST3, in C:\Program Files\Common Files\VST3"; Types: full custom
Name: "clap"; Description: "CLAP, in C:\Program Files\Common Files\CLAP"; Types: full custom
Name: "standalone"; Description: "Standalone application (plays without an audio host), with a Start menu shortcut"; Types: full custom

[InstallDelete]
; A bundle from an earlier version goes first, so that none of its files outlive it.
Type: filesandordirs; Name: "{commoncf64}\VST3\IF-20.vst3"; Components: vst3

[Files]
Source: "{#Stage}\IF-20.vst3\*"; DestDir: "{commoncf64}\VST3\IF-20.vst3"; Components: vst3; Flags: ignoreversion recursesubdirs createallsubdirs
Source: "{#Stage}\IF-20.clap"; DestDir: "{commoncf64}\CLAP"; Components: clap; Flags: ignoreversion
Source: "{#Stage}\IF-20.exe"; DestDir: "{app}"; Components: standalone; Flags: ignoreversion
Source: "{#Stage}\if20-mcp.exe"; DestDir: "{app}"; Components: standalone; Flags: ignoreversion
Source: "{#Stage}\IF-20.ico"; DestDir: "{app}"; Components: standalone; Flags: ignoreversion
Source: "{#Stage}\LICENSE.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Stage}\THIRD-PARTY-NOTICES.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Stage}\licenses\*"; DestDir: "{app}\licenses"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\IF-20"; Filename: "{app}\IF-20.exe"; IconFilename: "{app}\IF-20.ico"; Comment: "IF-20 synthesizer, without an audio host"; Components: standalone

[UninstallDelete]
Type: filesandordirs; Name: "{commoncf64}\VST3\IF-20.vst3"; Components: vst3

[Code]
// The maker's folder goes with the last of its programs (RemoveDir leaves it if not empty).
procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usPostUninstall then
    RemoveDir(ExpandConstant('{commonpf64}\Idle Foundry'));
end;
