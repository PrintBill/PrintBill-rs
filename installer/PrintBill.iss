; PrintBill Windows installer (Rust edition)
; Build: installer\build_installer.bat
; The app is staged in dist\PrintBillRust\PrintBill.exe.
; Program: Program Files. Data: %LOCALAPPDATA%\PrintBill.
; Uninstaller: user data is kept by default.

#define MyAppName "PrintBill"
#define MyAppVersion "1.0.1"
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
OutputBaseFilename=PrintBill-Setup-1.0.1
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
VersionInfoVersion=1.0.1.0
VersionInfoCompany={#MyAppPublisher}
VersionInfoDescription=PrintBill installatie
VersionInfoProductName={#MyAppName}
VersionInfoProductVersion={#MyAppVersion}
VersionInfoCopyright=Copyright (c) 2026 PrintBill

[Languages]
Name: "dutch"; MessagesFile: "compiler:Languages\Dutch.isl"

[Tasks]
Name: "desktopicon"; Description: "Een pictogram op het bureaublad maken"; GroupDescription: "Extra snelkoppelingen:"; Flags: unchecked

[InstallDelete]
; Bestanden van de oude Python-versie opruimen.
Type: filesandordirs; Name: "{app}\_internal"
Type: files; Name: "{app}\PrintBill.exe"

[Files]
Source: "..\dist\PrintBillRust\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{group}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\{#MyAppExeName}"
Name: "{group}\{#MyAppName} verwijderen"; Filename: "{uninstallexe}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\{#MyAppExeName}"; Tasks: desktopicon

[Run]
; De app maakt bij de eerste start zelf de gegevensmap in %LOCALAPPDATA% aan.
Filename: "{app}\{#MyAppExeName}"; Description: "{#MyAppName} nu starten"; Flags: nowait postinstall skipifsilent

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
    Result := 'Kies een andere installatiemap dan de gegevensmap van PrintBill.';
end;

procedure StopPrintBill;
var
  ResultCode: Integer;
begin
  // Sluit een eventueel draaiende PrintBill vóór het verwijderen van bestanden.
  Exec(ExpandConstant('{sys}\taskkill.exe'), '/F /T /IM PrintBill.exe', '',
       SW_HIDE, ewWaitUntilTerminated, ResultCode);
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
  if CurStep = ssPostInstall then
  begin
    // Laat Windows de nieuwe pictogrammen direct oppikken.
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
    // Voor geautomatiseerd testen/beheer: /REMOVEDATA=1 verwijdert ook de gegevens.
    RemoveUserData := ExpandConstant('{param:REMOVEDATA|0}') = '1';
    Exit;
  end;

  Answer := MsgBox(
    'Wilt u uw PrintBill-gegevens bewaren?' + #13#10 + #13#10 +
    'Ja  - PrintBill verwijderen, gegevens bewaren (aanbevolen)' + #13#10 +
    'Nee - PrintBill volledig verwijderen, inclusief alle gegevens' + #13#10 +
    'Annuleren - verwijderen afbreken',
    mbConfirmation, MB_YESNOCANCEL);

  if Answer = IDCANCEL then
  begin
    Result := False;
    Exit;
  end;

  if Answer = IDNO then
  begin
    Answer := MsgBox(
      'WAARSCHUWING: u staat op het punt de database, alle PDF-afrekeningen, ' +
      'het archief en de logbestanden definitief te verwijderen.' + #13#10 + #13#10 +
      'Deze gegevens kunnen niet worden hersteld. Wilt u echt volledig verwijderen?',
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
