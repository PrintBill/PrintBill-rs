; PrintBill Windows installer (Rust edition)
; Build: installer\build_installer.bat
; The app is staged in dist\PrintBillRust\PrintBill.exe.
; Program: Program Files. Data: %LOCALAPPDATA%\PrintBill.
; Uninstaller: user data is kept by default.

#define MyAppName "PrintBill"
#define MyAppVersion "1.2.2"
#define MyAppPublisher "PrintBill"
#define MyAppExeName "PrintBill.exe"

[Setup]
AppId={{7F3C2A1E-5B4D-4E8A-9C21-3D6F0B7A9E42}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppVerName={#MyAppName} {#MyAppVersion}
AppPublisher={#MyAppPublisher}
DefaultDirName={autopf}\{#MyAppName}
DefaultGroupName={#MyAppName}
DisableProgramGroupPage=yes
OutputDir=..\dist
OutputBaseFilename=PrintBill-Setup-1.2.2
SetupIconFile=..\assets\app.ico
UninstallDisplayIcon={app}\{#MyAppExeName}
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
PrivilegesRequired=admin
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
AppMutex=PrintBill.SingleInstance
CloseApplications=yes
RestartApplications=no
AllowNoIcons=yes
SetupLogging=yes
VersionInfoVersion=1.2.2.0
VersionInfoCompany={#MyAppPublisher}
VersionInfoDescription=PrintBill installer
VersionInfoProductName={#MyAppName}
VersionInfoProductVersion={#MyAppVersion}
VersionInfoCopyright=Copyright (c) 2026 PrintBill

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"; GroupDescription: "Additional shortcuts:"; Flags: unchecked

[InstallDelete]
; Remove files from the old Python edition.
Type: filesandordirs; Name: "{app}\_internal"
Type: files; Name: "{app}\PrintBill.exe"

[Files]
Source: "..\dist\PrintBillRust\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{group}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\{#MyAppExeName}"
Name: "{group}\Uninstall {#MyAppName}"; Filename: "{uninstallexe}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\{#MyAppExeName}"; Tasks: desktopicon

[Run]
; The app creates its data folder in %LOCALAPPDATA% on first start.
Filename: "{app}\{#MyAppExeName}"; Description: "Start {#MyAppName}"; Flags: nowait postinstall skipifsilent

[Code]
var
  RemoveUserData: Boolean;

procedure SHChangeNotify(EventId: LongInt; Flags: Cardinal; Item1: LongInt;
  Item2: LongInt); external 'SHChangeNotify@shell32.dll stdcall';

function PrintBillDataDir(): String;
begin
  Result := ExpandConstant('{localappdata}\PrintBill');
end;

function StripTrailingSlash(Value: String): String;
begin
  Result := Value;
  while (Length(Result) > 3) and (Result[Length(Result)] = '\') do
    Delete(Result, Length(Result), 1);
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  ChosenDir: String;
begin
  Result := '';
  ChosenDir := StripTrailingSlash(ExpandConstant('{app}'));
  if CompareText(ChosenDir, StripTrailingSlash(PrintBillDataDir())) = 0 then
    Result := 'Choose a program folder other than the PrintBill data folder.';
end;

procedure StopPrintBill;
var
  ResultCode: Integer;
begin
  // Close a running PrintBill before files are replaced.
  Exec(ExpandConstant('{sys}\taskkill.exe'), '/F /T /IM PrintBill.exe', '',
       SW_HIDE, ewWaitUntilTerminated, ResultCode);
end;

procedure CleanPreReleaseData;
var
  DataDir: String;
begin
  DataDir := PrintBillDataDir();
  // A real installation writes this marker. Without it the folder is from a
  // development or test build, so the public installer starts with clean data.
  if FileExists(DataDir + '\.printbill_installed') then
    Exit;
  if DirExists(DataDir) then
  begin
    StopPrintBill;
    DelTree(DataDir, True, True, True);
  end;
  ForceDirectories(DataDir);
  // Do not copy old C:\PrintBill data into this fresh installation.
  SaveStringToFile(DataDir + '\.printbill_migrated', '1', False);
  SaveStringToFile(DataDir + '\.printbill_installed', '1', False);
end;

procedure RemoveIfEmpty(const Directory: String);
begin
  if DirExists(Directory) then
    RemoveDir(Directory);
end;

procedure RemoveEmptyDataDirs;
var
  DataDir: String;
begin
  DataDir := PrintBillDataDir();
  RemoveIfEmpty(DataDir + '\Incoming');
  RemoveIfEmpty(DataDir + '\Processed');
  RemoveIfEmpty(DataDir + '\Invoices');
  RemoveIfEmpty(DataDir + '\Archive\Thumbnails');
  RemoveIfEmpty(DataDir + '\Archive');
  RemoveIfEmpty(DataDir + '\Database');
  RemoveIfEmpty(DataDir + '\Logs');
  RemoveIfEmpty(DataDir + '\Backups');
  RemoveIfEmpty(DataDir);
end;

procedure CurStepChanged(CurStep: TSetupStep);
var
  ResultCode: Integer;
begin
  if CurStep = ssInstall then
    CleanPreReleaseData;

  if CurStep = ssPostInstall then
  begin
    // Let Windows pick up the new shortcuts immediately.
    SHChangeNotify($08000000, $0000, 0, 0);
    if FileExists(ExpandConstant('{sys}\ie4uinit.exe')) then
      Exec(ExpandConstant('{sys}\ie4uinit.exe'), '-show', '', SW_HIDE,
           ewWaitUntilTerminated, ResultCode);
  end;
end;

function InitializeUninstall(): Boolean;
var
  Answer: Integer;
begin
  Result := True;
  RemoveUserData := False;

  if UninstallSilent then
  begin
    // For automated testing and management: /REMOVEDATA=1 also removes data.
    RemoveUserData := ExpandConstant('{param:REMOVEDATA|0}') = '1';
    Exit;
  end;

  Answer := MsgBox(
    'Do you want to keep your PrintBill data?' + #13#10 + #13#10 +
    'Yes  - Remove PrintBill and keep my data (recommended)' + #13#10 +
    'No   - Remove PrintBill and delete all my data' + #13#10 +
    'Cancel - Stop the uninstall',
    mbConfirmation, MB_YESNOCANCEL);

  if Answer = IDCANCEL then
  begin
    Result := False;
    Exit;
  end;

  if Answer = IDNO then
  begin
    Answer := MsgBox(
      'WARNING: you are about to permanently delete the database, all PDF ' +
      'statements, the archive and the log files.' + #13#10 + #13#10 +
      'This data cannot be recovered. Do you really want to remove everything?',
      mbError, MB_YESNO);
    if Answer <> IDYES then
    begin
      Result := False;
      Exit;
    end;
    RemoveUserData := True;
  end;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usUninstall then
  begin
    StopPrintBill;
    Exit;
  end;

  if CurUninstallStep = usPostUninstall then
  begin
    if RemoveUserData then
    begin
      if DirExists(PrintBillDataDir()) then
        DelTree(PrintBillDataDir(), True, True, True);
    end
    else
      RemoveEmptyDataDirs;
  end;
end;
