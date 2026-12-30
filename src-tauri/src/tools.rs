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
    pub link_speed: String,
    pub is_virtual: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkToolResult {
    pub action: String,
    pub success: bool,
    pub output: String,
}

fn non_empty_or_dash(val: Option<String>) -> String {
    val.map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "-".to_string())
}

#[cfg(target_os = "windows")]
mod win32_tools {
    use super::*;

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
    link_speed = $_.NetAdapter.LinkSpeed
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
            link_speed: Option<String>,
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

        let mut adapters: Vec<NetworkAdapterInfo> = parsed
            .into_iter()
            .filter_map(|r| {
                let ipv4 = non_empty_or_dash(r.ipv4);
                if ipv4.starts_with("169.254.") {
                    return None;
                }
                let name = r.name.unwrap_or_else(|| "Adapter".to_string());
                let description = r.description.unwrap_or_default();
                let gateway = non_empty_or_dash(r.gateway);
                let hay = format!("{} {}", name, description).to_lowercase();
                let is_virtual = hay.contains("vmware")
                    || hay.contains("virtual")
                    || hay.contains("vethernet")
                    || hay.contains("hyper-v")
                    || hay.contains("loopback")
                    || hay.contains("tap-")
                    || hay.contains("wireguard")
                    || hay.contains("zerotier")
                    || gateway == "-";

                Some(NetworkAdapterInfo {
                    name,
                    description,
                    ipv4,
                    gateway,
                    dns_servers: non_empty_or_dash(r.dns_servers),
                    mac: non_empty_or_dash(r.mac),
                    link_speed: non_empty_or_dash(r.link_speed),
                    is_virtual,
                })
            })
            .collect();

        adapters.sort_by(|a, b| {
            let a_pri = !a.is_virtual && a.gateway != "-";
            let b_pri = !b.is_virtual && b.gateway != "-";
            b_pri.cmp(&a_pri).then_with(|| a.is_virtual.cmp(&b.is_virtual))
        });

        Ok(adapters)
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
                    if err.contains("Resetting") || err.contains("Restart the computer") {
                        Ok(err)
                    } else {
                        Err(err)
                    }
                }
            },
            "clear_arp" => run_cmd_hidden("netsh", &["interface", "ip", "delete", "arpcache"]),
            "test_connectivity" => {
                let cf = run_cmd_hidden("ping", &["-n", "2", "-w", "1500", "1.1.1.1"]);
                let gg = run_cmd_hidden("ping", &["-n", "2", "-w", "1500", "8.8.8.8"]);
                match (cf, gg) {
                    (Ok(o1), Ok(o2)) => Ok(format!("=== Cloudflare DNS (1.1.1.1) ===\n{}\n\n=== Google DNS (8.8.8.8) ===\n{}", o1, o2)),
                    (Ok(o1), Err(e2)) => Ok(format!("=== Cloudflare DNS (1.1.1.1) ===\n{}\n\n=== Google DNS (8.8.8.8) ===\n{}", o1, e2)),
                    (Err(e1), Ok(o2)) => Ok(format!("=== Cloudflare DNS (1.1.1.1) ===\n{}\n\n=== Google DNS (8.8.8.8) ===\n{}", e1, o2)),
                    (Err(e1), Err(e2)) => Err(format!("=== 1.1.1.1 ===\n{}\n\n=== 8.8.8.8 ===\n{}", e1, e2)),
                }
            }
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

    pub fn set_cleanup_schedule(enabled: bool, frequency: &str) -> Result<String, String> {
        let task_name = "OxideClean AutoClean";
        if !enabled {
            let _ = run_cmd_hidden("schtasks", &["/Delete", "/TN", task_name, "/F"]);
            return Ok("Scheduled automatic cleanup disabled.".to_string());
        }

        let exe = std::env::current_exe()
            .map_err(|e| format!("Could not resolve executable path: {}", e))?;
        let tr = format!("\"{}\" --silent-clean", exe.display());
        let freq = if frequency.eq_ignore_ascii_case("DAILY") {
            "DAILY"
        } else {
            "WEEKLY"
        };

        if freq == "DAILY" {
            run_cmd_hidden(
                "schtasks",
                &[
                    "/Create", "/TN", task_name, "/TR", &tr, "/SC", "DAILY", "/ST", "03:00",
                    "/RL", "HIGHEST", "/F",
                ],
            )?;
            Ok("Scheduled daily background cleanup at 03:00 AM.".to_string())
        } else {
            run_cmd_hidden(
                "schtasks",
                &[
                    "/Create", "/TN", task_name, "/TR", &tr, "/SC", "WEEKLY", "/D", "SUN",
                    "/ST", "03:00", "/RL", "HIGHEST", "/F",
                ],
            )?;
            Ok("Scheduled weekly background cleanup (Sundays at 03:00 AM).".to_string())
        }
    }

    pub fn set_launch_at_startup(enabled: bool) -> Result<String, String> {
        let key = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
        if enabled {
            let exe = std::env::current_exe()
                .map_err(|e| format!("Could not resolve executable path: {}", e))?;
            let val = format!("\"{}\"", exe.display());
            run_cmd_hidden("reg", &["add", key, "/v", "OxideClean", "/t", "REG_SZ", "/d", &val, "/f"])?;
            Ok("OxideClean will now start with Windows.".to_string())
        } else {
            let _ = run_cmd_hidden("reg", &["delete", key, "/v", "OxideClean", "/f"]);
            Ok("Removed OxideClean from Windows startup.".to_string())
        }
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
    pub fn set_cleanup_schedule(_enabled: bool, _frequency: &str) -> Result<String, String> {
        Err("Only supported on Windows".to_string())
    }
    pub fn set_launch_at_startup(_enabled: bool) -> Result<String, String> {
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

pub fn set_cleanup_schedule(enabled: bool, frequency: &str) -> Result<String, String> {
    win32_tools::set_cleanup_schedule(enabled, frequency)
}

pub fn set_launch_at_startup(enabled: bool) -> Result<String, String> {
    win32_tools::set_launch_at_startup(enabled)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_network_adapter_struct_defaults() {
        let nic = NetworkAdapterInfo {
            name: "WiFi".to_string(),
            description: "Intel Wi-Fi 6".to_string(),
            ipv4: "192.168.1.7".to_string(),
            gateway: "192.168.1.1".to_string(),
            dns_servers: "192.168.1.1".to_string(),
            mac: "5C-B4-7E-6C-2E-92".to_string(),
            link_speed: "866.7 Mbps".to_string(),
            is_virtual: false,
        };
        assert!(!nic.is_virtual);
        assert_eq!(nic.gateway, "192.168.1.1");
    }

    #[test]
    fn test_non_empty_or_dash() {
        assert_eq!(non_empty_or_dash(None), "-");
        assert_eq!(non_empty_or_dash(Some("   ".to_string())), "-");
        assert_eq!(non_empty_or_dash(Some(" 1.1.1.1 ".to_string())), "1.1.1.1");
    }
}
