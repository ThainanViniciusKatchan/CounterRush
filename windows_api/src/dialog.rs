use std::path::{Path, PathBuf};
use crate::WindowsApiError;

#[cfg(windows)]
fn escape_ps_single_quoted(value: &str) -> String {
    value.replace('\'', "''")
}

#[cfg(windows)]
pub fn pick_folder_dialog(
    initial_dir: Option<&Path>,
    title: &str,
) -> Result<Option<PathBuf>, WindowsApiError> {
    use std::os::windows::process::CommandExt;
    use std::process::Command;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let initial_line = initial_dir
        .filter(|p| !p.as_os_str().is_empty())
        .map(|p| {
            format!(
                "$dlg.SelectedPath = '{}'",
                escape_ps_single_quoted(&p.to_string_lossy())
            )
        })
        .unwrap_or_default();
    let escaped_title = escape_ps_single_quoted(title);

    let script = format!(
        r#"
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8
Add-Type -AssemblyName System.Windows.Forms
$owner = New-Object System.Windows.Forms.Form
$owner.TopMost = $true
$owner.StartPosition = 'Manual'
$owner.Location = New-Object System.Drawing.Point(-32000, -32000)
$owner.Size = New-Object System.Drawing.Size(1, 1)
$owner.ShowInTaskbar = $false
$dlg = New-Object System.Windows.Forms.FolderBrowserDialog
$dlg.Description = '{escaped_title}'
$dlg.ShowNewFolderButton = $true
{initial_line}
try {{
    $result = $dlg.ShowDialog($owner)
    if ($result -eq [System.Windows.Forms.DialogResult]::OK) {{
        Write-Output $dlg.SelectedPath
    }}
}} finally {{
    $dlg.Dispose()
    $owner.Dispose()
}}
"#
    );

    let output = Command::new("powershell")
        .creation_flags(CREATE_NO_WINDOW)
        .args(["-NoProfile", "-STA", "-Command", &script])
        .output()
        .map_err(WindowsApiError::Io)?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(WindowsApiError::ExecutionFailed(stderr));
    }

    let selected = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if selected.is_empty() {
        Ok(None)
    } else {
        Ok(Some(PathBuf::from(selected)))
    }
}

#[cfg(not(windows))]
pub fn pick_folder_dialog(
    _initial_dir: Option<&Path>,
    _title: &str,
) -> Result<Option<PathBuf>, WindowsApiError> {
    Ok(None)
}

pub fn open_folder(path: &Path) -> Result<(), WindowsApiError> {
    if !path.exists() {
        std::fs::create_dir_all(path)?;
    }
    crate::shell_execute(&path.to_string_lossy(), None)
}

#[cfg(windows)]
pub fn open_folder_and_select_file(path: &Path) -> Result<(), WindowsApiError> {
    use std::process::Command;

    if path.exists() {
        let arg = format!("/select,{}", path.to_string_lossy());
        Command::new("explorer.exe")
            .arg(arg)
            .spawn()
            .map_err(WindowsApiError::Io)?;
        Ok(())
    } else if let Some(parent) = path.parent() {
        open_folder(parent)
    } else {
        Err(WindowsApiError::ExecutionFailed(
            "Arquivo não encontrado.".to_string(),
        ))
    }
}

#[cfg(not(windows))]
pub fn open_folder_and_select_file(path: &Path) -> Result<(), WindowsApiError> {
    if let Some(parent) = path.parent() {
        open_folder(parent)
    } else {
        Ok(())
    }
}
