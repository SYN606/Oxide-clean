use crate::win_util::run_cmd_hidden;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkAdapterInfo {
    pub name: String,
    pub description: String,
    pub ipv4: String,
    pub gateway: String,
    pub dns_servers: String,
    pub mac: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkToolResult {
    pub action: String,
    pub success: bool,
    pub output: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScheduledTaskEntry {
    pub name: String,
    pub path: String,
    pub state: String,
}

pub fn parse_scheduled_tasks_json(raw: &str) -> Vec<ScheduledTaskEntry> {
    #[derive(Deserialize)]
    struct RawTask {
        #[serde(rename = "TaskName")]
        task_name: Option<String>,
        #[serde(rename = "TaskPath")]
        task_path: Option<String>,
        #[serde(rename = "State")]
        state: Option<serde_json::Value>,
    }

    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return vec![];
    }

    let items: Vec<RawTask> = if trimmed.starts_with('[') {
        serde_json::from_str(trimmed).unwrap_or_default()
    } else if trimmed.starts_with('{') {
        serde_json::from_str::<RawTask>(trimmed)
            .map(|t| vec![t])
            .unwrap_or_default()
    } else {
        vec![]
    };

    items
        .into_iter()
        .filter_map(|t| {
            let name = t.task_name?;
            let path = t.task_path.unwrap_or_else(|| "\\".to_string());
            let state = match t.state {
                Some(serde_json::Value::String(s)) => s,
                Some(serde_json::Value::Number(n)) => match n.as_u64() {
                    Some(1) => "Disabled".to_string(),
                    Some(3) => "Ready".to_string(),
                    Some(4) => "Running".to_string(),
                    _ => n.to_string(),
                },
                _ => "Unknown".to_string(),
            };
            Some(ScheduledTaskEntry { name, path, state })
        })
        .collect()
}

#[cfg(target_os = "windows")]
mod win32_tools {
    use super::*;

    fn non_empty_or_dash(val: Option<String>) -> String {
        val.map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "-".to_string())
    }

    pub fn get_network_adapters() -> Result<Vec<NetworkAdapterInfo>, String> {
        let ps = r#"
Get-NetIPConfiguration | Where-Object { $_.IPv4Address -ne $null -and $_.NetAdapter -ne $null -and $_.NetAdapter.Status -eq 'Up' } | ForEach-Object {
  [PSCustomObject]@{
    name = $_.InterfaceAlias
    description = $_.InterfaceDescription
    ipv4 = ($_.IPv4Address.IPAddress -join ', ')
    gateway = ($_.IPv4DefaultGateway.NextHop -join ', ')
    dns_servers = (($_.DNSServer | Where-Object { $_.AddressFamily -eq 2 } | Select-Object -ExpandProperty ServerAddresses) -join ', ')
    mac = $_.NetAdapter.MacAddress
  }
} | ConvertTo-Json -Compress
"#;
        let out = run_cmd_hidden("powershell", &["-NoProfile", "-NonInteractive", "-Command", ps])?;
        let trimmed = out.trim();
        if trimmed.is_empty() || trimmed == "Command completed successfully." {
            return Ok(vec![]);
        }
        #[derive(Deserialize)]
        struct RawNet {
            name: Option<String>,
            description: Option<String>,
            ipv4: Option<String>,
            gateway: Option<String>,
            dns_servers: Option<String>,
            mac: Option<String>,
        }
        let parsed: Vec<RawNet> = if trimmed.starts_with('[') {
            serde_json::from_str(trimmed).unwrap_or_default()
        } else if trimmed.starts_with('{') {
            serde_json::from_str::<RawNet>(trimmed)
                .map(|r| vec![r])
                .unwrap_or_default()
        } else {
            vec![]
        };

        Ok(parsed
            .into_iter()
            .filter_map(|r| {
                let ipv4 = non_empty_or_dash(r.ipv4);
                // Skip unconfigured APIPA (169.254.x.x) adapters
                if ipv4.starts_with("169.254.") {
                    return None;
                }
                Some(NetworkAdapterInfo {
                    name: r.name.unwrap_or_else(|| "Adapter".to_string()),
                    description: r.description.unwrap_or_default(),
                    ipv4,
                    gateway: non_empty_or_dash(r.gateway),
                    dns_servers: non_empty_or_dash(r.dns_servers),
                    mac: non_empty_or_dash(r.mac),
                })
            })
            .collect())
    }

    pub fn run_network_action(action: &str) -> Result<NetworkToolResult, String> {
        let res = match action {
            "flush_dns" => run_cmd_hidden("ipconfig", &["/flushdns"]),
            "renew_ip" => {
                let rel = run_cmd_hidden("ipconfig", &["/release"]);
                let ren = run_cmd_hidden("ipconfig", &["/renew"]);
                match (rel, ren) {
                    (Ok(r1), Ok(r2)) => Ok(format!("{}\n\n{}", r1, r2)),
                    (Err(e1), Ok(r2)) => Ok(format!("{}\n\n{}", e1, r2)),
                    (Ok(r1), Err(e2)) => {
                        if e2.contains("IPv4 Address") || e2.contains("Subnet Mask") {
                            Ok(format!("{}\n\n{}", r1, e2))
                        } else {
                            Err(format!("{}\n\n{}", r1, e2))
                        }
                    }
                    (Err(e1), Err(e2)) => Err(format!("{}\n\n{}", e1, e2)),
                }
            }
            "reset_winsock" => run_cmd_hidden("netsh", &["winsock", "reset"]),
            "reset_tcpip" => match run_cmd_hidden("netsh", &["int", "ip", "reset"]) {
                Ok(out) => Ok(out),
                Err(err) => {
                    // Windows 10/11 netsh int ip reset exits 1 when one locked subkey fails even though reset succeeded.
                    if err.contains("Resetting") || err.contains("Restart the computer") {
                        Ok(err)
                    } else {
                        Err(err)
                    }
                }
            },
            "clear_arp" => run_cmd_hidden("netsh", &["interface", "ip", "delete", "arpcache"]),
            _ => return Err(format!("Unsupported network action: {}", action)),
        };

        match res {
            Ok(output) => Ok(NetworkToolResult {
                action: action.to_string(),
                success: true,
                output,
            }),
            Err(err) => Ok(NetworkToolResult {
                action: action.to_string(),
                success: false,
                output: err,
            }),
        }
    }

    pub fn run_ssd_trim(drive_letter: &str) -> Result<String, String> {
        let letter = drive_letter
            .chars()
            .find(|c| c.is_ascii_alphabetic())
            .ok_or_else(|| "Invalid drive letter.".to_string())?;
        let ps = format!("Optimize-Volume -DriveLetter {} -ReTrim -Verbose 4>&1 | Out-String", letter);
        run_cmd_hidden("powershell", &["-NoProfile", "-NonInteractive", "-Command", &ps])
    }

    pub fn get_scheduled_tasks() -> Result<Vec<ScheduledTaskEntry>, String> {
        let ps = "Get-ScheduledTask | Where-Object { $_.TaskPath -notlike '\\Microsoft\\*' } | Select-Object TaskName, TaskPath, @{Name='State';Expression={$_.State.ToString()}} | ConvertTo-Json -Compress";
        let out = run_cmd_hidden("powershell", &["-NoProfile", "-NonInteractive", "-Command", ps])?;
        if out == "Command completed successfully." {
            return Ok(vec![]);
        }
        Ok(parse_scheduled_tasks_json(&out))
    }

    pub fn set_scheduled_task(task_path: &str, task_name: &str, enable: bool) -> Result<String, String> {
        let full = format!("{}{}", task_path, task_name);
        let flag = if enable { "/ENABLE" } else { "/DISABLE" };
        run_cmd_hidden("schtasks", &["/Change", "/TN", &full, flag])
    }
}

#[cfg(not(target_os = "windows"))]
mod win32_tools {
    use super::*;
    pub fn get_network_adapters() -> Result<Vec<NetworkAdapterInfo>, String> {
        Ok(vec![])
    }
    pub fn run_network_action(_action: &str) -> Result<NetworkToolResult, String> {
        Err("Only supported on Windows".to_string())
    }
    pub fn run_ssd_trim(_drive_letter: &str) -> Result<String, String> {
        Err("Only supported on Windows".to_string())
    }
    pub fn get_scheduled_tasks() -> Result<Vec<ScheduledTaskEntry>, String> {
        Ok(vec![])
    }
    pub fn set_scheduled_task(_task_path: &str, _task_name: &str, _enable: bool) -> Result<String, String> {
        Err("Only supported on Windows".to_string())
    }
}

pub fn get_network_adapters() -> Result<Vec<NetworkAdapterInfo>, String> {
    win32_tools::get_network_adapters()
}

pub fn run_network_action(action: &str) -> Result<NetworkToolResult, String> {
    win32_tools::run_network_action(action)
}

pub fn run_ssd_trim(drive_letter: &str) -> Result<String, String> {
    win32_tools::run_ssd_trim(drive_letter)
}

pub fn get_scheduled_tasks() -> Result<Vec<ScheduledTaskEntry>, String> {
    win32_tools::get_scheduled_tasks()
}

pub fn set_scheduled_task_enabled(
    task_path: &str,
    task_name: &str,
    enable: bool,
) -> Result<String, String> {
    win32_tools::set_scheduled_task(task_path, task_name, enable)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_scheduled_tasks_json() {
        let sample = r#"[{"TaskName":"Updater","TaskPath":"\\","State":"Ready"},{"TaskName":"Sync","TaskPath":"\\App\\","State":"Disabled"}]"#;
        let tasks = parse_scheduled_tasks_json(sample);
        assert_eq!(tasks.len(), 2);
        assert_eq!(tasks[0].name, "Updater");
        assert_eq!(tasks[1].state, "Disabled");
    }
}
