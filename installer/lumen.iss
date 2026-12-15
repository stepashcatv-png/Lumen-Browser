#define Payload "..\target\setup\"
#define Version GetStringFileInfo(Payload + "Lumen-Browser.exe", "ProductVersion")
#ifdef TestInstall
#define Product "Lumen Installer Test"
#define Identity "LumenBrowser.Test.4096"
#else
#define Product "Lumen Browser"
#define Identity "LumenBrowser.stpqa"
#endif

[Setup]
AppId={#Identity}
AppName={#Product}
AppVersion={#Version}
AppPublisher=Lumen Browser
AppPublisherURL=https://github.com/stepashcatv-png/Lumen-Browser
AppUpdatesURL=https://github.com/stepashcatv-png/Lumen-Browser/releases/latest
DefaultDirName={localappdata}\Programs\{#Product}
DisableDirPage=yes
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.17763
OutputDir=..\target\setup
#ifdef TestInstall
OutputBaseFilename=Test-Setup
#else
OutputBaseFilename=Lumen-Setup
#endif
SetupIconFile={#Payload}Lumen.ico
UninstallDisplayIcon={app}\Lumen-Browser.exe
VersionInfoVersion={#Version}.0
VersionInfoProductName={#Product}
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
CloseApplications=no
RestartApplications=no
ShowLanguageDialog=no
DisableWelcomePage=no

[Languages]
Name: "ru"; MessagesFile: "compiler:Languages\Russian.isl"

[Messages]
WelcomeLabel2=Будет установлен [name/ver] для текущего пользователя Windows.%n%nЗакройте Lumen перед обновлением. Закладки и настройки сохранятся.%n%nЕсли Microsoft Edge WebView2 отсутствует, загрузчик Microsoft установит его через Интернет.

[Tasks]
Name: desktopicon; Description: "Создать ярлык на рабочем столе"

[Files]
Source: "{#Payload}Lumen-Browser.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Payload}MicrosoftEdgeWebview2Setup.exe"; Flags: dontcopy
Source: "..\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"; Flags: ignoreversion
Source: "..\THIRD_PARTY_NOTICES.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\PRIVACY.md"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{userprograms}\{#Product}"; Filename: "{app}\Lumen-Browser.exe"
Name: "{userdesktop}\{#Product}"; Filename: "{app}\Lumen-Browser.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\Lumen-Browser.exe"; Description: "Запустить {#Product}"; Flags: postinstall nowait skipifsilent

[Code]
function Probe(): Integer;
begin
  if not Exec(ExpandConstant('{tmp}\Lumen-Browser.exe'), '--check-runtime',
    ExpandConstant('{tmp}'), SW_HIDE, ewWaitUntilTerminated, Result) then
    Result := -1;
  Log(Format('WebView2 probe: %d', [Result]));
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Code: Integer;
  Current, Target: Int64;
  Exe: String;
  Handle: TFileStream;
begin
  Result := '';
  Exe := ExpandConstant('{app}\Lumen-Browser.exe');
  if GetPackedVersion(Exe, Current) and StrToVersion('{#Version}.0', Target) then
    if ComparePackedVersion(Current, Target) > 0 then begin
      Result := 'Уже установлена более новая версия Lumen.';
      exit;
    end;
  if FileExists(Exe) then begin
    try
      Handle := TFileStream.Create(Exe, fmOpenReadWrite or fmShareExclusive);
      Handle.Free;
    except
      Result := 'Закройте все окна установленного Lumen и повторите попытку. Если ошибка повторится, проверьте доступ к файлу браузера.';
      exit;
    end;
  end;
  WizardForm.PreparingLabel.Caption := 'Проверяем Microsoft Edge WebView2…';
  ExtractTemporaryFile('Lumen-Browser.exe');
  Code := Probe();
  if Code = 0 then exit;
  if Code <> 20 then begin
    Result := Format('Не удалось запустить проверку Lumen. Код %d. Проверьте совместимость Windows и доступ к временной папке.', [Code]);
    exit;
  end;
  WizardForm.PreparingLabel.Caption := 'Устанавливаем Microsoft Edge WebView2. Потребуется Интернет…';
  ExtractTemporaryFile('MicrosoftEdgeWebview2Setup.exe');
  if not Exec(ExpandConstant('{tmp}\MicrosoftEdgeWebview2Setup.exe'), '/silent /install',
    ExpandConstant('{tmp}'), SW_HIDE, ewWaitUntilTerminated, Code) then begin
    Result := Format('Не удалось запустить установщик WebView2. Код %d.', [Code]);
    exit;
  end;
  Log(Format('WebView2 bootstrapper: %d', [Code]));
  if Probe() <> 0 then
    Result := Format('WebView2 недоступен. Код установщика Microsoft %d. Проверьте Интернет или установите Evergreen Runtime с https://developer.microsoft.com/microsoft-edge/webview2/ и повторите попытку.', [Code]);
end;
