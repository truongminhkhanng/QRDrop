#ifndef AppArch
  #define AppArch "x64"
#endif
#if AppArch == "x64"
  #define AllowedArch "x64compatible"
#elif AppArch == "arm64"
  #define AllowedArch "arm64"
#else
  #error Unsupported Windows architecture
#endif

[Setup]
AppId=com.qrdrop.app.v2
AppName=QRDrop
AppVersion={#AppSemVer}
DefaultDirName={localappdata}\Programs\QRDrop
DefaultGroupName=QRDrop
UninstallDisplayIcon={app}\QRDrop.exe
PrivilegesRequired=lowest
ArchitecturesAllowed={#AllowedArch}
ArchitecturesInstallIn64BitMode={#AllowedArch}
OutputBaseFilename=QRDrop-Windows-{#AppArch}
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
SetupIconFile=..\crates\qrdrop-desktop\assets\QRDrop.ico

[Tasks]
Name: "lanfirewall"; Description: "Allow file transfers on private networks (requires administrator approval)"; Check: ShowLanTask

[Files]
Source: "..\crates\qrdrop-desktop\assets\QRDrop.ico"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Binary}"; DestDir: "{app}"; DestName: "QRDrop.exe"; Flags: ignoreversion
Source: "..\crates\qrdrop-desktop\assets\NotoSans-OFL.txt"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\QRDrop"; Filename: "{app}\QRDrop.exe"; IconFilename: "{app}\QRDrop.ico"

[InstallDelete]
Type: files; Name: "{autoprograms}\QRDrop V2.lnk"

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Code]
// Silent deployments must opt in with /ALLOWLAN=1.
function ShowLanTask: Boolean;
begin
  Result := not WizardSilent or (ExpandConstant('{param:ALLOWLAN|0}') = '1');
end;

function LanRuleName: String;
begin
  Result := 'QRDrop LAN TCP (' +
    Copy(GetSHA256OfUnicodeString(Uppercase(ExpandConstant('{app}\QRDrop.exe'))), 1, 16) + ')';
end;

function LanRuleExists: Boolean;
var
  Policy, Rule: Variant;
begin
  Result := False;
  try
    Policy := CreateOleObject('HNetCfg.FwPolicy2');
    Rule := Policy.Rules.Item(LanRuleName);
    Result := CompareText(Rule.ApplicationName, ExpandConstant('{app}\QRDrop.exe')) = 0;
  except
    Log('QRDrop LAN rule was not found or could not be read.');
  end;
end;

function ChangeLanRule(const Add: Boolean): Boolean;
var
  Args, SystemDir: String;
  ExitCode: Integer;
begin
  Args := 'name="' + LanRuleName + '" dir=in program="' +
    ExpandConstant('{app}\QRDrop.exe') + '" protocol=TCP';
  if Add then
    Args := 'add rule ' + Args + ' action=allow profile=private remoteip=localsubnet enable=yes'
  else
    Args := 'delete rule ' + Args;
  SystemDir := ExpandConstant('{sys}');
  Result := ShellExec('runas', SystemDir + '\netsh.exe', 'advfirewall firewall ' + Args,
    SystemDir, SW_HIDE, ewWaitUntilTerminated, ExitCode) and (ExitCode = 0);
  if not Result then
    Log(Format('QRDrop firewall request failed (%d).', [ExitCode]));
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if (CurStep = ssPostInstall) and WizardIsTaskSelected('lanfirewall') then
    if not LanRuleExists then
      if not ChangeLanRule(True) then
        SuppressibleMsgBox('QRDrop was installed. To receive files, run Setup again and allow private network access.',
          mbInformation, MB_OK, IDOK);
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usUninstall then
    if LanRuleExists then
      if not ChangeLanRule(False) then
        SuppressibleMsgBox('The QRDrop firewall rule could not be removed. You can remove it in Windows Defender Firewall with Advanced Security.',
          mbInformation, MB_OK, IDOK);
end;
